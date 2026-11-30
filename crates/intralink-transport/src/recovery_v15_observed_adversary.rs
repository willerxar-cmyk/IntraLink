//! Independently serialized hostile peers for the observed-stop fixture.
//! No calls to the tested wire encoders, negotiation or assignment helpers.
use super::*;
use iroh::{EndpointAddr, EndpointId, SecretKey};

#[path = "recovery_v15_admission_adversary.rs"]
mod admission;
use admission::{HandshakeAttack, hostile_handshake};
#[path = "recovery_v15_reply_adversary.rs"]
mod reply;
use reply::{ReplyAttack, hostile_reply};
#[path = "recovery_v15_live_replay_adversary.rs"]
mod live_replay;
#[path = "recovery_v15_terminal_adversary.rs"]
mod terminal;
use terminal::{TerminalAttack, hostile_terminal};

const RAW_PROFILE: u32 = 0x152c;
const RAW_STOP: u32 = 0x1530;
const RAW_F: usize = 32768;
const RAW_TAIL: usize = 17;
const RAW_LENGTH: usize = 32785;
const RAW_ALPN: &[u8] = b"intralink/test/recovery-v15-async-observed-stop/1";

fn open_bytes(ids: [EndpointId; 2], first: [u8; 32], second: [u8; 32]) -> [u8; 176] {
    let mut b = [0; 176];
    b[..8].copy_from_slice(b"IL15CON1");
    b[8] = if second == [0; 32] { 1 } else { 2 };
    b[9] = 1;
    b[16..48].copy_from_slice(ids[0].as_bytes());
    b[48..80].copy_from_slice(ids[1].as_bytes());
    b[80..112].copy_from_slice(&first);
    b[112..144].copy_from_slice(&second);
    for (slot, value) in
        b[144..]
            .chunks_exact_mut(4)
            .zip([RAW_PROFILE, 32768, 32785, 4, 131140, 1200, 2000, 2])
    {
        slot.copy_from_slice(&value.to_be_bytes());
    }
    b
}
fn binding(session: [u8; 16], lane: u32) -> [u8; 32] {
    let mut b = [0; 32];
    b[..8].copy_from_slice(b"IL15CBN1");
    b[8..24].copy_from_slice(&session);
    b[24..28].copy_from_slice(&RAW_PROFILE.to_be_bytes());
    b[28..32].copy_from_slice(&lane.to_be_bytes());
    b
}
fn retirement(session: [u8; 16], oldest: u32) -> [u8; 52] {
    let mut b = [0; 52];
    b[..8].copy_from_slice(b"IL15RET1");
    b[8..24].copy_from_slice(&session);
    b[24..28].copy_from_slice(&RAW_PROFILE.to_be_bytes());
    b[28..32].copy_from_slice(&oldest.to_be_bytes());
    b[32..36].copy_from_slice(&1u32.to_be_bytes());
    b[36..40].copy_from_slice(&4u32.to_be_bytes());
    b
}
fn control(session: [u8; 16], tag: u8, sequence: u32, mask: u64) -> [u8; 52] {
    let mut b = [0; 52];
    b[..4].copy_from_slice(b"IR15");
    b[4] = 1;
    b[5] = tag;
    b[8..24].copy_from_slice(&session);
    b[24..28].copy_from_slice(&RAW_PROFILE.to_be_bytes());
    b[28..32].copy_from_slice(&sequence.to_be_bytes());
    b[32..36].copy_from_slice(&1u32.to_be_bytes());
    if tag == 1 || tag == 2 {
        b[36..40].copy_from_slice(&(RAW_LENGTH as u32).to_be_bytes());
        b[40..44].copy_from_slice(&(sequence - 1).to_be_bytes());
    }
    b[44..52].copy_from_slice(&mask.to_be_bytes());
    b
}
fn header(session: [u8; 16], sequence: u32, index: u8) -> [u8; 40] {
    let mut b = [0; 40];
    b[..4].copy_from_slice(b"IF15");
    b[4] = 1;
    b[5] = index;
    b[8..24].copy_from_slice(&session);
    b[24..28].copy_from_slice(&RAW_PROFILE.to_be_bytes());
    b[28..32].copy_from_slice(&sequence.to_be_bytes());
    b[32..36].copy_from_slice(&1u32.to_be_bytes());
    b[36..40].copy_from_slice(&(if index == 0 { RAW_F } else { RAW_TAIL } as u32).to_be_bytes());
    b
}
fn data(sequence: u32, index: u8) -> Vec<u8> {
    let start = if index == 0 { 0 } else { RAW_F };
    let size = if index == 0 { RAW_F } else { RAW_TAIL };
    (start..start + size)
        .map(|i| (((sequence as usize * 73) ^ (i * 31) ^ (i >> 8)) & 255) as u8)
        .collect()
}
async fn read_eq<const N: usize>(rx: &mut RecvStream, expected: [u8; N]) -> Result<()> {
    let mut b = [0; N];
    rx.read_exact(&mut b).await?;
    ensure!(
        b == expected,
        "Independent peer received wrong {N}-byte envelope"
    );
    Ok(())
}
async fn read_data(rx: &mut RecvStream, session: [u8; 16], sequence: u32, index: u8) -> Result<()> {
    read_eq(rx, header(session, sequence, index)).await?;
    let expected = data(sequence, index);
    let mut received = vec![0; expected.len()];
    rx.read_exact(&mut received).await?;
    ensure!(received == expected, "Independent peer payload mismatch");
    Ok(())
}
async fn write_data(
    tx: &mut SendStream,
    session: [u8; 16],
    sequence: u32,
    index: u8,
) -> Result<()> {
    tx.write_all(&header(session, sequence, index)).await?;
    tx.write_all(&data(sequence, index)).await?;
    Ok(())
}
struct RawPeer {
    session: [u8; 16],
    tx: SendStream,
    rx: RecvStream,
    secondary_tx: SendStream,
    secondary_rx: RecvStream,
}
async fn negotiate_raw(
    conn: &Connection,
    local: EndpointId,
    remote: EndpointId,
    initiator: bool,
) -> Result<RawPeer> {
    let ids = if initiator {
        [local, remote]
    } else {
        [remote, local]
    };
    let (mut tx, mut rx) = if initiator {
        conn.open_bi().await?
    } else {
        conn.accept_bi().await?
    };
    let nonce = *SecretKey::generate().public().as_bytes();
    let mut transcript = [0; 176];
    if initiator {
        tx.write_all(&open_bytes(ids, nonce, [0; 32])).await?;
        rx.read_exact(&mut transcript).await?;
        let second: [u8; 32] = transcript[112..144].try_into()?;
        ensure!(
            second != [0; 32] && second != nonce && transcript == open_bytes(ids, nonce, second),
            "Independent SessionOpen reply"
        );
        tx.write_all(&transcript).await?;
    } else {
        rx.read_exact(&mut transcript).await?;
        let first: [u8; 32] = transcript[80..112].try_into()?;
        ensure!(
            first != [0; 32] && first != nonce && transcript == open_bytes(ids, first, [0; 32]),
            "Independent SessionOpen offer"
        );
        transcript = open_bytes(ids, first, nonce);
        tx.write_all(&transcript).await?;
        read_eq(&mut rx, transcript).await?;
    }
    let mut session = [0; 16];
    conn.export_keying_material(
        &mut session,
        b"intralink-test-v15-continuous-session",
        &transcript,
    )
    .map_err(|e| anyhow::anyhow!("Independent exporter: {e:?}"))?;
    if initiator {
        read_eq(&mut rx, binding(session, 0)).await?;
        tx.write_all(&binding(session, 0)).await?;
    } else {
        tx.write_all(&binding(session, 0)).await?;
        read_eq(&mut rx, binding(session, 0)).await?;
    }
    let (mut secondary_tx, mut secondary_rx) = if initiator {
        conn.open_bi().await?
    } else {
        conn.accept_bi().await?
    };
    if initiator {
        secondary_tx.write_all(&binding(session, 4)).await?;
        read_eq(&mut secondary_rx, binding(session, 4)).await?;
        let mut b = [0; 1];
        ensure!(
            secondary_rx.read(&mut b).await?.is_none(),
            "Expected reverse secondary FIN"
        );
    } else {
        read_eq(&mut secondary_rx, binding(session, 4)).await?;
        secondary_tx.write_all(&binding(session, 4)).await?;
        secondary_tx.finish()?;
    }
    Ok(RawPeer {
        session,
        tx,
        rx,
        secondary_tx,
        secondary_rx,
    })
}
fn mask(seq: u32) -> u64 {
    if seq == 1 {
        0
    } else if seq.is_multiple_of(2) {
        1
    } else {
        2
    }
}
impl RawPeer {
    async fn read_primary(&mut self, seq: u32) -> Result<()> {
        let mask = mask(seq);
        read_eq(
            &mut self.rx,
            control(self.session, if seq == 1 { 1 } else { 2 }, seq, mask),
        )
        .await?;
        for i in 0..2 {
            if mask & (1 << i) == 0 {
                read_data(&mut self.rx, self.session, seq, i).await?;
            }
        }
        Ok(())
    }
    async fn write_primary(&mut self, seq: u32) -> Result<()> {
        let mask = mask(seq);
        self.tx
            .write_all(&control(
                self.session,
                if seq == 1 { 1 } else { 2 },
                seq,
                mask,
            ))
            .await?;
        for i in 0..2 {
            if mask & (1 << i) == 0 {
                write_data(&mut self.tx, self.session, seq, i).await?;
            }
        }
        Ok(())
    }
    async fn receipt(&mut self, seq: u32) -> Result<()> {
        self.tx.write_all(&control(self.session, 3, seq, 0)).await?;
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FeedbackAttack {
    EarlyStop,
    WrongReceipt,
    PartialReceipt,
    SilentReceipt,
    WrongContext,
    WrongOldest,
    WrongLane,
    WrongMask,
    WrongEpoch,
    DuplicateRepair,
    RepeatedRetirement,
    RepairBeforeRetirement,
    StopWithoutRetirement,
}
async fn hostile_receiver(
    conn: &Connection,
    local: EndpointId,
    remote: EndpointId,
    attack: FeedbackAttack,
) -> Result<()> {
    let mut p = negotiate_raw(conn, local, remote, false).await?;
    p.read_primary(1).await?;
    match attack {
        FeedbackAttack::EarlyStop => {
            p.secondary_rx.stop(RAW_STOP.into())?;
            p.tx.write_all(&retirement(p.session, 1)).await?;
        }
        FeedbackAttack::WrongReceipt => p.receipt(2).await?,
        FeedbackAttack::RepairBeforeRetirement => {
            p.tx.write_all(&control(p.session, 4, 1, 1)).await?;
        }
        FeedbackAttack::PartialReceipt => {
            p.tx.write_all(&control(p.session, 3, 1, 0)[..17]).await?;
            p.tx.finish()?;
        }
        FeedbackAttack::SilentReceipt => {}
        _ => {
            p.receipt(1).await?;
            // Follow independent four-credit pair schedule up to oldest 8.
            // Stop only after all prior secondary fragments have been checked.
            let mut next = 2;
            for oldest in 2..=8 {
                while next < oldest + 4 {
                    p.read_primary(next).await?;
                    if next == 9 {
                        p.secondary_rx.stop(RAW_STOP.into())?;
                    } else if next < 9 && next % 2 == 1 {
                        read_data(&mut p.secondary_rx, p.session, next, 1).await?;
                        read_data(&mut p.secondary_rx, p.session, next - 1, 0).await?;
                    }
                    next += 1;
                }
                if oldest < 8 {
                    p.receipt(oldest).await?;
                }
            }
            if attack == FeedbackAttack::StopWithoutRetirement {
                conn.closed().await;
                return Ok(());
            }
            let mut retire = retirement(p.session, 8);
            match attack {
                FeedbackAttack::WrongContext => retire[8] ^= 1,
                FeedbackAttack::WrongOldest => retire[31] = 9,
                FeedbackAttack::WrongLane => retire[39] = 8,
                _ => {}
            }
            p.tx.write_all(&retire).await?;
            if !matches!(
                attack,
                FeedbackAttack::WrongContext
                    | FeedbackAttack::WrongOldest
                    | FeedbackAttack::WrongLane
            ) {
                read_eq(&mut p.rx, retire).await?;
                if attack == FeedbackAttack::RepeatedRetirement {
                    p.tx.write_all(&retire).await?;
                } else {
                    let mut repair = control(p.session, 4, 8, 1);
                    if attack == FeedbackAttack::WrongMask {
                        repair[51] = 2;
                    }
                    if attack == FeedbackAttack::WrongEpoch {
                        repair[35] = 2;
                    }
                    p.tx.write_all(&repair).await?;
                    if attack == FeedbackAttack::DuplicateRepair {
                        read_data(&mut p.rx, p.session, 8, 0).await?;
                        p.tx.write_all(&repair).await?;
                    }
                }
            }
        }
    }
    // Keep streams and connection alive; only the real controller may
    // terminate the session. A premature peer drop cannot make the test pass.
    conn.closed().await;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DataAttack {
    WrongPrimaryContext,
    PrimaryReset,
    WrongSecondaryIndex,
    PartialSecondaryHeader,
    PartialSecondaryPayload,
    WrongRetirementEcho,
    WrongRepairPayload,
    SilentRepair,
    PrimaryResetOutstanding,
}
async fn hostile_sender(
    conn: &Connection,
    local: EndpointId,
    remote: EndpointId,
    attack: DataAttack,
) -> Result<()> {
    let mut p = negotiate_raw(conn, local, remote, true).await?;
    if attack == DataAttack::WrongPrimaryContext {
        p.tx.write_all(&control(p.session, 1, 1, 0)).await?;
        let mut bad = header(p.session, 1, 0);
        bad[8] ^= 1;
        p.tx.write_all(&bad).await?;
    } else if attack == DataAttack::PrimaryReset {
        p.tx.write_all(&control(p.session, 1, 1, 0)).await?;
        p.tx.reset(19u32.into())?;
    } else {
        p.write_primary(1).await?;
        read_eq(&mut p.rx, control(p.session, 3, 1, 0)).await?;
        let mut next = 2;
        if matches!(
            attack,
            DataAttack::WrongRetirementEcho
                | DataAttack::WrongRepairPayload
                | DataAttack::SilentRepair
        ) {
            for oldest in 2..=8 {
                while next < oldest + 4 {
                    p.write_primary(next).await?;
                    if next < 9 && next % 2 == 1 {
                        write_data(&mut p.secondary_tx, p.session, next, 1).await?;
                        write_data(&mut p.secondary_tx, p.session, next - 1, 0).await?;
                    }
                    next += 1;
                }
                if oldest < 8 {
                    read_eq(&mut p.rx, control(p.session, 3, oldest, 0)).await?;
                }
            }
            ensure!(
                p.secondary_tx.stopped().await? == Some(RAW_STOP.into()),
                "Independent peer did not observe actual STOP"
            );
            let mut echo = retirement(p.session, 8);
            read_eq(&mut p.rx, echo).await?;
            if attack == DataAttack::WrongRetirementEcho {
                echo[8] ^= 1;
            }
            p.tx.write_all(&echo).await?;
            if matches!(
                attack,
                DataAttack::WrongRepairPayload | DataAttack::SilentRepair
            ) {
                read_eq(&mut p.rx, control(p.session, 4, 8, 1)).await?;
                if attack == DataAttack::WrongRepairPayload {
                    p.tx.write_all(&header(p.session, 8, 0)).await?;
                    let mut bad = data(8, 0);
                    bad[0] ^= 1;
                    p.tx.write_all(&bad).await?;
                }
            }
        } else {
            for seq in 2..=5 {
                p.write_primary(seq).await?;
            }
            match attack {
                DataAttack::PrimaryResetOutstanding => {
                    write_data(&mut p.secondary_tx, p.session, 3, 1).await?;
                    write_data(&mut p.secondary_tx, p.session, 2, 0).await?;
                    read_eq(&mut p.rx, control(p.session, 3, 2, 0)).await?;
                    p.tx.reset(19u32.into())?;
                }
                DataAttack::WrongSecondaryIndex => {
                    p.secondary_tx.write_all(&header(p.session, 3, 0)).await?
                }
                DataAttack::PartialSecondaryHeader => {
                    p.secondary_tx
                        .write_all(&header(p.session, 3, 1)[..5])
                        .await?;
                    p.secondary_tx.finish()?;
                }
                DataAttack::PartialSecondaryPayload => {
                    p.secondary_tx.write_all(&header(p.session, 3, 1)).await?;
                    p.secondary_tx.write_all(&[1]).await?;
                    p.secondary_tx.finish()?;
                }
                _ => unreachable!(),
            }
        }
    }
    conn.closed().await;
    Ok(())
}
#[derive(Clone, Copy, Debug)]
enum Attack {
    Feedback(FeedbackAttack),
    Data(DataAttack),
    Handshake(HandshakeAttack),
    SenderHandshake(ReplyAttack),
    Terminal(TerminalAttack),
}

async fn run(attack: Attack) -> Result<(anyhow::Error, Proof)> {
    let deadline = Instant::now() + SESSION;
    let host = crate::bind_for_protocol(
        SecretKey::generate(),
        "127.0.0.1:0".parse()?,
        Some(RAW_ALPN),
    )
    .await?;
    let client =
        crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, None).await?;
    let result = async {
        let addr = address(&host)?;
        let (out, inc) = timeout_at(deadline, async {
            tokio::try_join!(
                async {
                    Ok::<_, anyhow::Error>(
                        client
                            .connect(EndpointAddr::new(host.id()).with_ip_addr(addr), RAW_ALPN)
                            .await?,
                    )
                },
                async {
                    Ok::<_, anyhow::Error>(
                        host.accept().await.context("Missing hostile peer")?.await?,
                    )
                }
            )
        })
        .await??;
        let mut proof = Proof::default();
        let send = Peer {
            conn: &out,
            local: client.id(),
            remote: host.id(),
            deadline,
            profile: OBSERVE_STOP,
            admission: None,
        };
        let receive = Peer {
            conn: &inc,
            local: host.id(),
            remote: client.id(),
            deadline,
            profile: OBSERVE_STOP,
            admission: None,
        };
        let (actual, hostile) = match attack {
            Attack::Terminal(a @ TerminalAttack::Feedback(..)) => tokio::join!(
                sender(send, Fault::None, &mut proof),
                timeout_at(
                    deadline + LIFE,
                    hostile_terminal(&inc, host.id(), client.id(), a)
                )
            ),
            Attack::Terminal(a @ TerminalAttack::Data(_, recovered)) => tokio::join!(
                receiver(
                    receive,
                    if recovered {
                        ReceiverAction::StopAt(9)
                    } else {
                        ReceiverAction::None
                    },
                    &mut proof
                ),
                timeout_at(
                    deadline + LIFE,
                    hostile_terminal(&out, client.id(), host.id(), a)
                )
            ),
            Attack::Feedback(a) => tokio::join!(
                sender(send, Fault::None, &mut proof),
                timeout_at(
                    deadline + LIFE,
                    hostile_receiver(&inc, host.id(), client.id(), a)
                )
            ),
            Attack::SenderHandshake(a) => tokio::join!(
                sender(send, Fault::None, &mut proof),
                timeout_at(
                    deadline + LIFE,
                    hostile_reply(&inc, host.id(), client.id(), a)
                )
            ),
            Attack::Handshake(a) => tokio::join!(
                receiver(receive, ReceiverAction::None, &mut proof),
                timeout_at(
                    deadline + LIFE,
                    hostile_handshake(&out, client.id(), host.id(), a)
                )
            ),
            Attack::Data(a) => {
                let action = if matches!(
                    a,
                    DataAttack::WrongRetirementEcho
                        | DataAttack::WrongRepairPayload
                        | DataAttack::SilentRepair
                ) {
                    ReceiverAction::StopAt(9)
                } else {
                    ReceiverAction::None
                };
                tokio::join!(
                    receiver(receive, action, &mut proof),
                    timeout_at(
                        deadline + LIFE,
                        hostile_sender(&out, client.id(), host.id(), a)
                    )
                )
            }
        };
        hostile.context("Independent peer did not complete its attack")??;
        let error = actual.expect_err("Hostile peer was accepted");
        assert!(
            !proof.credit.complete
                && proof.joined
                && proof.authority_released
                && proof.copies_released
        );
        Ok((error, proof))
    }
    .await;
    timeout_at(Instant::now() + LIFE, client.close()).await?;
    timeout_at(Instant::now() + LIFE, host.close()).await?;
    result
}
#[tokio::test]
async fn async_striped_independent_receiver_rejects_hostile_feedback() -> Result<()> {
    for attack in [
        FeedbackAttack::EarlyStop,
        FeedbackAttack::WrongReceipt,
        FeedbackAttack::PartialReceipt,
        FeedbackAttack::SilentReceipt,
        FeedbackAttack::WrongContext,
        FeedbackAttack::WrongOldest,
        FeedbackAttack::WrongLane,
        FeedbackAttack::WrongMask,
        FeedbackAttack::WrongEpoch,
        FeedbackAttack::DuplicateRepair,
        FeedbackAttack::RepeatedRetirement,
        FeedbackAttack::RepairBeforeRetirement,
        FeedbackAttack::StopWithoutRetirement,
    ] {
        let (error, p) = run(Attack::Feedback(attack)).await?;
        let message = format!("{error:#}");
        match attack {
            FeedbackAttack::EarlyStop => assert!(
                message.contains("outside admitted pair boundary"),
                "{message}"
            ),
            FeedbackAttack::WrongReceipt => {
                assert!(message.contains("Wrong async ordered receipt"), "{message}")
            }
            FeedbackAttack::WrongContext
            | FeedbackAttack::WrongOldest
            | FeedbackAttack::WrongLane => {
                assert!(message.contains("Invalid v15 wire envelope"), "{message}")
            }
            FeedbackAttack::WrongMask | FeedbackAttack::WrongEpoch => assert!(
                message.contains("Wrong asynchronous selective repair request"),
                "{message}"
            ),
            FeedbackAttack::DuplicateRepair => assert!(
                message.contains("Invalid or repeated v15 repair request"),
                "{message}"
            ),
            FeedbackAttack::RepeatedRetirement => assert!(
                message.contains("Unexpected or repeated asynchronous retirement"),
                "{message}"
            ),
            FeedbackAttack::RepairBeforeRetirement => assert!(
                message.contains("Wrong asynchronous selective repair request"),
                "{message}"
            ),
            FeedbackAttack::SilentReceipt | FeedbackAttack::StopWithoutRetirement => {
                assert!(message.contains("deadline"), "{message}")
            }
            FeedbackAttack::PartialReceipt => assert!(
                message.contains("early")
                    || message.contains("finished")
                    || message.contains("end of stream"),
                "{message}"
            ),
        }
        if attack == FeedbackAttack::StopWithoutRetirement {
            assert!(
                p.peer_stop_observed,
                "STOP must actually reach the sender worker"
            );
        }
        let retired = matches!(
            attack,
            FeedbackAttack::WrongMask
                | FeedbackAttack::WrongEpoch
                | FeedbackAttack::DuplicateRepair
                | FeedbackAttack::RepeatedRetirement
        );
        assert_eq!(p.retired_at, retired.then_some(8));
        assert_eq!(
            p.repaired,
            usize::from(attack == FeedbackAttack::DuplicateRepair)
        );
        assert_eq!(
            p.repair_bytes,
            if attack == FeedbackAttack::DuplicateRepair {
                RAW_F
            } else {
                0
            }
        );
        assert_eq!(
            p.credit.receipts,
            if matches!(
                attack,
                FeedbackAttack::EarlyStop
                    | FeedbackAttack::WrongReceipt
                    | FeedbackAttack::PartialReceipt
                    | FeedbackAttack::SilentReceipt
                    | FeedbackAttack::RepairBeforeRetirement
            ) {
                0
            } else {
                7
            }
        );
        println!(
            "ASYNC_RAW_FEEDBACK_REJECT {attack:?} receipts={} repairs={} reason={message}",
            p.credit.receipts, p.repaired
        );
    }
    Ok(())
}
#[tokio::test]
async fn async_striped_independent_sender_rejects_hostile_data() -> Result<()> {
    for attack in [
        DataAttack::WrongPrimaryContext,
        DataAttack::PrimaryReset,
        DataAttack::WrongSecondaryIndex,
        DataAttack::PartialSecondaryHeader,
        DataAttack::PartialSecondaryPayload,
        DataAttack::WrongRetirementEcho,
        DataAttack::WrongRepairPayload,
        DataAttack::SilentRepair,
        DataAttack::PrimaryResetOutstanding,
    ] {
        let (error, p) = run(Attack::Data(attack)).await?;
        let message = format!("{error:#}");
        let receipts = match attack {
            DataAttack::WrongPrimaryContext | DataAttack::PrimaryReset => 0,
            DataAttack::WrongRetirementEcho
            | DataAttack::WrongRepairPayload
            | DataAttack::SilentRepair => 7,
            DataAttack::PrimaryResetOutstanding => 2,
            _ => 1,
        };
        assert_eq!(p.credit.receipts, receipts);
        assert_eq!(
            p.retired_at,
            matches!(
                attack,
                DataAttack::WrongRepairPayload | DataAttack::SilentRepair
            )
            .then_some(8)
        );
        assert_eq!(
            p.repaired,
            usize::from(attack == DataAttack::WrongRepairPayload)
        );
        if attack == DataAttack::PrimaryResetOutstanding {
            assert!(
                message.contains("stream reset by peer") && message.contains("19"),
                "{message}"
            );
            assert!(
                p.credit.peak >= 4,
                "Reset must follow a full outstanding window"
            );
        }
        assert_eq!(
            p.repair_bytes,
            if attack == DataAttack::WrongRepairPayload {
                RAW_F
            } else {
                0
            }
        );
        if attack == DataAttack::SilentRepair {
            assert!(
                message.contains("deadline") || message.contains("elapsed"),
                "{message}"
            );
        }
        if attack == DataAttack::WrongRetirementEcho {
            assert!(
                message.contains("Wrong asynchronous retirement echo"),
                "{message}"
            );
        }
        if attack == DataAttack::WrongRepairPayload {
            assert!(
                message.contains("Exact ordered codec fixture validation"),
                "{message}"
            );
        }
        println!(
            "ASYNC_RAW_DATA_REJECT {attack:?} receipts={} repairs={} reason={message}",
            p.credit.receipts, p.repaired
        );
    }
    Ok(())
}
