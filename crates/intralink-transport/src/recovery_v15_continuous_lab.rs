//! Generated-only authenticated continuous credit/refill laboratory.
//! A distinct test ALPN and profile; no product routing or codec support.
use super::{
    SendWindow,
    receive::{Lane, ReceiveWindow},
    wire::{CONTROL_BYTES, Control, FRAGMENT_HEADER_BYTES, FragmentHeader, WireContext},
};
use crate::stripe_window::{FrameKind, Insertion, Manifest};
use anyhow::{Context, Result, ensure};
use intralink_core::desktop::MAX_FRAME_BYTES;
use iroh::{
    Endpoint, EndpointAddr, SecretKey,
    endpoint::{Connection, RecvStream, SendStream, Side},
};
use std::{collections::VecDeque, time::Duration};
use tokio::time::{Instant, timeout_at};

const ALPN: &[u8] = b"intralink/test/recovery-v15-continuous/1";
const F: usize = MAX_FRAME_BYTES.div_ceil(64);
const LENGTH: usize = F + 17;
const WINDOW: usize = 4;
const LAST: usize = 24;
const PROFILE: u32 = 0x1524;
const LIFE: Duration = Duration::from_secs(2);
const SESSION: Duration = Duration::from_secs(15);
const OPEN: usize = 176;

#[path = "recovery_v15_continuous_striped.rs"]
mod striped;

#[derive(Clone, Copy)]
struct SessionProfile {
    alpn: &'static [u8],
    id: u32,
    lanes: u32,
    records: usize,
}

const PRIMARY_PROFILE: SessionProfile = SessionProfile {
    alpn: ALPN,
    id: PROFILE,
    lanes: 1,
    records: LAST,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    InvalidReceipt,
    SilentReceipt,
}

#[derive(Default, Debug)]
struct Evidence {
    receipts: usize,
    peak: usize,
    peak_bytes: usize,
    refills_while_outstanding: usize,
    complete: bool,
}

struct Guard<'a> {
    conn: &'a Connection,
    armed: bool,
}
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.conn.close(1u32.into(), b"continuous lab failed");
        }
    }
}

fn manifest(sequence: usize) -> Manifest {
    Manifest {
        sequence,
        epoch: 1,
        length: LENGTH,
        kind: if sequence == 1 {
            FrameKind::Keyframe
        } else {
            FrameKind::Delta { base: sequence - 1 }
        },
    }
}
fn byte(sequence: usize, index: usize) -> u8 {
    ((sequence.wrapping_mul(73) ^ index.wrapping_mul(31) ^ (index >> 8)) & 255) as u8
}
fn payload(sequence: usize) -> Vec<u8> {
    (0..LENGTH).map(|i| byte(sequence, i)).collect()
}

fn opening(
    profile: SessionProfile,
    ids: [iroh::EndpointId; 2],
    first: [u8; 32],
    second: [u8; 32],
) -> [u8; OPEN] {
    let mut raw = [0; OPEN];
    raw[..8].copy_from_slice(b"IL15CON1");
    raw[8] = if second == [0; 32] { 1 } else { 2 };
    raw[9] = 1; // client -> server data
    raw[16..48].copy_from_slice(ids[0].as_bytes());
    raw[48..80].copy_from_slice(ids[1].as_bytes());
    raw[80..112].copy_from_slice(&first);
    raw[112..144].copy_from_slice(&second);
    for (slot, value) in raw[144..].chunks_exact_mut(4).zip([
        profile.id,
        F as u32,
        LENGTH as u32,
        WINDOW as u32,
        (WINDOW * LENGTH) as u32,
        profile.records as u32,
        LIFE.as_millis() as u32,
        profile.lanes,
    ]) {
        slot.copy_from_slice(&value.to_be_bytes());
    }
    raw
}
async fn negotiate(
    conn: &Connection,
    local: iroh::EndpointId,
    remote: iroh::EndpointId,
    initiator: bool,
) -> Result<(WireContext, SendStream, RecvStream)> {
    let (wire, _, tx, rx) =
        negotiate_profile(conn, local, remote, initiator, PRIMARY_PROFILE).await?;
    Ok((wire, tx, rx))
}

async fn negotiate_profile(
    conn: &Connection,
    local: iroh::EndpointId,
    remote: iroh::EndpointId,
    initiator: bool,
    profile: SessionProfile,
) -> Result<(WireContext, [u8; 16], SendStream, RecvStream)> {
    ensure!(
        conn.remote_id() == remote
            && local != remote
            && conn.alpn() == profile.alpn
            && conn.side()
                == if initiator {
                    Side::Client
                } else {
                    Side::Server
                },
        "Continuous pins, ALPN and role"
    );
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
    let mut guard = Guard { conn, armed: true };
    ensure!(
        tx.id() == rx.id() && u64::from(tx.id()) == 0,
        "Primary stream identity"
    );
    let nonce = *SecretKey::generate().public().as_bytes();
    ensure!(nonce != [0; 32], "Zero nonce");
    let mut raw = [0; OPEN];
    let transcript = if initiator {
        tx.write_all(&opening(profile, ids, nonce, [0; 32])).await?;
        rx.read_exact(&mut raw).await?;
        let second: [u8; 32] = raw[112..144].try_into()?;
        ensure!(
            second != [0; 32] && second != nonce && raw == opening(profile, ids, nonce, second),
            "Exact SessionOpen reply"
        );
        tx.write_all(&raw).await?;
        raw
    } else {
        rx.read_exact(&mut raw).await?;
        let first: [u8; 32] = raw[80..112].try_into()?;
        ensure!(
            first != [0; 32] && first != nonce && raw == opening(profile, ids, first, [0; 32]),
            "Exact SessionOpen offer"
        );
        let answer = opening(profile, ids, first, nonce);
        tx.write_all(&answer).await?;
        rx.read_exact(&mut raw).await?;
        ensure!(raw == answer, "Exact SessionOpen echo");
        answer
    };
    let mut session = [0; 16];
    conn.export_keying_material(
        &mut session,
        b"intralink-test-v15-continuous-session",
        &transcript,
    )
    .map_err(|error| anyhow::anyhow!("TLS exporter: {error:?}"))?;
    let wire = WireContext::new(session, profile.id, F)?;
    let mut bind = [0; 32];
    bind[..8].copy_from_slice(b"IL15CBN1");
    bind[8..24].copy_from_slice(&session);
    bind[24..28].copy_from_slice(&profile.id.to_be_bytes());
    let mut echo = [0; 32];
    if initiator {
        rx.read_exact(&mut echo).await?;
        ensure!(echo == bind, "Exact primary binding");
        tx.write_all(&bind).await?;
    } else {
        tx.write_all(&bind).await?;
        rx.read_exact(&mut echo).await?;
        ensure!(echo == bind, "Exact primary binding echo");
    }
    guard.armed = false;
    Ok((wire, session, tx, rx))
}

async fn send_control(tx: &mut SendStream, wire: WireContext, control: Control) -> Result<()> {
    tx.write_all(&wire.encode_control(control)?).await?;
    Ok(())
}
async fn read_control(rx: &mut RecvStream, wire: WireContext) -> Result<Control> {
    let mut raw = [0; CONTROL_BYTES];
    rx.read_exact(&mut raw).await?;
    wire.decode_control(&raw)
}
async fn send_record(
    tx: &mut SendStream,
    wire: WireContext,
    window: &mut SendWindow,
    sequence: usize,
) -> Result<()> {
    let m = manifest(sequence);
    send_control(
        tx,
        wire,
        Control::Admit {
            manifest: m,
            secondary_mask: 0,
        },
    )
    .await?;
    let bytes = window.payload(sequence, 1, Instant::now())?;
    for (index, data) in bytes.chunks(F).enumerate() {
        tx.write_all(&wire.encode_fragment(FragmentHeader {
            sequence,
            epoch: 1,
            index,
            length: data.len(),
        })?)
        .await?;
        tx.write_all(data).await?;
    }
    Ok(())
}
async fn receive_record(
    rx: &mut RecvStream,
    wire: WireContext,
    window: &mut ReceiveWindow,
    sequence: usize,
    deadlines: &mut VecDeque<Instant>,
    session_end: Instant,
) -> Result<()> {
    let m = manifest(sequence);
    let deadline = deadlines
        .front()
        .copied()
        .unwrap_or(session_end)
        .min(session_end);
    timeout_at(deadline, async {
        ensure!(
            read_control(rx, wire).await?
                == Control::Admit {
                    manifest: m,
                    secondary_mask: 0
                },
            "Exact continuous admission"
        );
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Continuous admission wait")??;
    let now = Instant::now();
    window.reserve(m, 0, now)?;
    deadlines.push_back(now + LIFE);
    let deadline = deadlines[0].min(session_end);
    let mut scratch = vec![0; F];
    timeout_at(deadline, async {
        for index in 0..2 {
            let mut raw = [0; FRAGMENT_HEADER_BYTES];
            rx.read_exact(&mut raw).await?;
            let header = wire.decode_fragment(&raw)?;
            let length = if index == 0 { F } else { 17 };
            ensure!(
                header
                    == FragmentHeader {
                        sequence,
                        epoch: 1,
                        index,
                        length
                    },
                "Exact fragment extent/order"
            );
            rx.read_exact(&mut scratch[..length]).await?;
            ensure!(
                window.insert(
                    Lane::Primary,
                    sequence,
                    1,
                    index,
                    &scratch[..length],
                    Instant::now()
                )? == Insertion::Accepted,
                "Fragment replay"
            );
        }
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Continuous fragment deadline")??;
    Ok(())
}

fn peak(ev: &mut Evidence, records: usize, bytes: usize) -> Result<()> {
    ensure!(
        records <= WINDOW && bytes <= WINDOW * LENGTH,
        "Global credit bound"
    );
    ev.peak = ev.peak.max(records);
    ev.peak_bytes = ev.peak_bytes.max(bytes);
    Ok(())
}
async fn sender(
    conn: &Connection,
    local: iroh::EndpointId,
    remote: iroh::EndpointId,
    deadline: Instant,
    ev: &mut Evidence,
) -> Result<()> {
    let mut window = SendWindow::new(WINDOW, WINDOW * LENGTH, F, LIFE)?;
    let result = timeout_at(deadline, async {
        let (wire, mut tx, mut rx) = negotiate(conn, local, remote, true).await?;
        let mut guard = Guard { conn, armed: true };
        let mut admitted = VecDeque::with_capacity(WINDOW);
        let mut next = 1;
        for receipt in 1..=LAST {
            let limit = if receipt == 1 { 1 } else { WINDOW };
            while next <= LAST && window.outstanding() < limit {
                let now = Instant::now();
                let m = manifest(next);
                if window.outstanding() > 0 && next > WINDOW + 1 {
                    ev.refills_while_outstanding += 1;
                }
                ensure!(
                    window.admit(m.kind, payload(next), 0, now)? == m,
                    "Sender manifest"
                );
                admitted.push_back(now + LIFE);
                peak(ev, window.outstanding(), window.retained_bytes())?;
                timeout_at(
                    admitted[0].min(deadline),
                    send_record(&mut tx, wire, &mut window, next),
                )
                .await
                .context("Continuous send deadline")??;
                next += 1;
            }
            let actual = timeout_at(admitted[0].min(deadline), read_control(&mut rx, wire))
                .await
                .context("Continuous receipt deadline")??;
            let Control::Receipt { sequence, epoch } = actual else {
                anyhow::bail!("Expected ordered receipt");
            };
            window.acknowledge(sequence, epoch, Instant::now())?;
            ensure!(sequence == receipt && epoch == 1, "Unexpected receipt");
            admitted.pop_front();
            ev.receipts += 1;
        }
        ensure!(
            window.outstanding() == 0 && window.retained_bytes() == 0 && admitted.is_empty(),
            "Sender final credit"
        );
        send_control(
            &mut tx,
            wire,
            Control::End {
                last: LAST,
                epoch: 1,
            },
        )
        .await?;
        tx.finish()?;
        ensure!(
            read_control(&mut rx, wire).await?
                == Control::EndReceipt {
                    last: LAST,
                    epoch: 1
                },
            "Final receipt"
        );
        let mut byte = [0];
        ensure!(rx.read(&mut byte).await?.is_none(), "Receipt FIN");
        ensure!(tx.stopped().await?.is_none(), "Primary FIN acknowledgement");
        window.finish(LAST, Instant::now())?;
        guard.armed = false;
        ev.complete = true;
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Continuous sender session deadline")
    .and_then(|v| v);
    if result.is_err() {
        window.abort();
        conn.close(1u32.into(), b"continuous sender abort");
    }
    ensure!(
        window.is_closed() && window.retained_bytes() == 0,
        "Sender leaked credit"
    );
    result
}
async fn receiver(
    conn: &Connection,
    local: iroh::EndpointId,
    remote: iroh::EndpointId,
    deadline: Instant,
    fault: Fault,
    ev: &mut Evidence,
) -> Result<()> {
    let mut window = ReceiveWindow::new(WINDOW, WINDOW * LENGTH, F, LIFE)?;
    let result = timeout_at(deadline, async {
        let (wire, mut tx, mut rx) = negotiate(conn, local, remote, false).await?;
        let mut guard = Guard { conn, armed: true };
        let mut admitted = VecDeque::with_capacity(WINDOW);
        let mut next = 1;
        for receipt in 1..=LAST {
            let limit = if receipt == 1 { 1 } else { WINDOW };
            while next <= LAST && window.outstanding() < limit {
                if window.outstanding() > 0 && next > WINDOW + 1 {
                    ev.refills_while_outstanding += 1;
                }
                receive_record(&mut rx, wire, &mut window, next, &mut admitted, deadline).await?;
                peak(ev, window.outstanding(), window.reserved_bytes())?;
                next += 1;
            }
            if receipt == 2 && fault == Fault::SilentReceipt {
                timeout_at(admitted[0].min(deadline), std::future::pending::<()>())
                    .await
                    .context("Injected receipt deadline")?;
            }
            ensure!(
                window.commit_next(Instant::now(), |m, data| {
                    ensure!(
                        m == manifest(receipt)
                            && data.len() == LENGTH
                            && data.iter().enumerate().all(|(i, &b)| b == byte(receipt, i)),
                        "Exact ordered generated codec"
                    );
                    Ok(())
                })? == Some(manifest(receipt)),
                "Missing ordered publication"
            );
            let ack = if receipt == 2 && fault == Fault::InvalidReceipt {
                3
            } else {
                receipt
            };
            let expiry = admitted.pop_front().context("Missing admitted deadline")?;
            timeout_at(
                expiry.min(deadline),
                send_control(
                    &mut tx,
                    wire,
                    Control::Receipt {
                        sequence: ack,
                        epoch: 1,
                    },
                ),
            )
            .await
            .context("Continuous acknowledgement deadline")??;
            ev.receipts += 1;
        }
        ensure!(
            window.outstanding() == 0 && window.reserved_bytes() == 0,
            "Receiver final credit"
        );
        ensure!(
            read_control(&mut rx, wire).await?
                == Control::End {
                    last: LAST,
                    epoch: 1
                },
            "Exact End"
        );
        let mut byte = [0];
        ensure!(rx.read(&mut byte).await?.is_none(), "Primary FIN");
        window.finish(LAST, 1, Instant::now())?;
        send_control(
            &mut tx,
            wire,
            Control::EndReceipt {
                last: LAST,
                epoch: 1,
            },
        )
        .await?;
        tx.finish()?;
        ensure!(tx.stopped().await?.is_none(), "Receipt FIN acknowledgement");
        guard.armed = false;
        ev.complete = true;
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Continuous receiver session deadline")
    .and_then(|v| v);
    if result.is_err() {
        window.abort();
        conn.close(1u32.into(), b"continuous receiver abort");
    }
    ensure!(
        window.is_closed() && window.reserved_bytes() == 0,
        "Receiver leaked credit"
    );
    result
}
fn address(endpoint: &Endpoint) -> Result<std::net::SocketAddr> {
    let sockets = endpoint.bound_sockets();
    ensure!(
        sockets.iter().all(|x| x.ip().is_loopback()),
        "Loopback only"
    );
    sockets
        .into_iter()
        .find(|x| x.is_ipv4())
        .context("Missing IPv4")
}
async fn run(fault: Fault) -> Result<(Result<()>, Result<()>, Evidence, Evidence)> {
    let deadline = Instant::now() + SESSION;
    let host = timeout_at(
        deadline,
        crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, Some(ALPN)),
    )
    .await??;
    let result = async {
        let client = timeout_at(
            deadline,
            crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, None),
        )
        .await??;
        let result = async {
            let addr = address(&host)?;
            address(&client)?;
            let (out, inc) = timeout_at(deadline, async {
                tokio::try_join!(
                    async {
                        Ok::<_, anyhow::Error>(
                            client
                                .connect(EndpointAddr::new(host.id()).with_ip_addr(addr), ALPN)
                                .await?,
                        )
                    },
                    async {
                        Ok::<_, anyhow::Error>(
                            host.accept().await.context("Listener closed")?.await?,
                        )
                    }
                )
            })
            .await??;
            let mut sent = Evidence::default();
            let mut received = Evidence::default();
            let (a, b) = tokio::join!(
                sender(&out, client.id(), host.id(), deadline, &mut sent),
                receiver(&inc, host.id(), client.id(), deadline, fault, &mut received)
            );
            out.close(0u32.into(), b"continuous lab done");
            inc.close(0u32.into(), b"continuous lab done");
            Ok::<_, anyhow::Error>((a, b, sent, received))
        }
        .await;
        timeout_at(Instant::now() + LIFE, client.close()).await?;
        result
    }
    .await;
    timeout_at(Instant::now() + LIFE, host.close()).await?;
    result
}

#[tokio::test]
async fn continuous_refills_four_record_credit_across_twenty_four_records() -> Result<()> {
    let (sender, receiver, sent, received) = run(Fault::None).await?;
    sender?;
    receiver?;
    for ev in [&sent, &received] {
        assert_eq!(ev.receipts, LAST);
        assert_eq!((ev.peak, ev.peak_bytes), (WINDOW, WINDOW * LENGTH));
        assert_eq!(ev.refills_while_outstanding, LAST - WINDOW - 1);
        assert!(ev.complete);
    }
    Ok(())
}
#[tokio::test]
async fn continuous_reordered_receipt_and_silent_peer_fail_closed() -> Result<()> {
    for fault in [Fault::InvalidReceipt, Fault::SilentReceipt] {
        let (a, b, sent, received) = run(fault).await?;
        assert!(a.is_err() && b.is_err());
        assert_eq!(sent.receipts, 1);
        assert!(!sent.complete && !received.complete);
        assert_eq!(sent.peak, WINDOW);
    }
    Ok(())
}
