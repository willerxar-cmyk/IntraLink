//! Independent malformed opening and binding cases for observed STOP.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HandshakeAttack {
    WrongIdentity,
    WrongProfile,
    ZeroNonce,
    PartialOffer,
    WrongEcho,
    WrongPrimaryBinding,
    WrongSecondaryLane,
    PartialSecondaryBinding,
}

pub(super) async fn hostile_handshake(
    conn: &Connection,
    local: EndpointId,
    remote: EndpointId,
    attack: HandshakeAttack,
) -> Result<()> {
    let (mut tx, mut rx) = conn.open_bi().await?;
    let nonce = *SecretKey::generate().public().as_bytes();
    let ids = [local, remote];
    let mut offer = open_bytes(ids, nonce, [0; 32]);
    match attack {
        HandshakeAttack::WrongIdentity => offer[16] ^= 1,
        HandshakeAttack::WrongProfile => offer[147] ^= 1,
        HandshakeAttack::ZeroNonce => offer[80..112].fill(0),
        _ => {}
    }
    if attack == HandshakeAttack::PartialOffer {
        tx.write_all(&offer[..80]).await?;
        tx.finish()?;
    } else {
        tx.write_all(&offer).await?;
        if !matches!(
            attack,
            HandshakeAttack::WrongIdentity
                | HandshakeAttack::WrongProfile
                | HandshakeAttack::ZeroNonce
        ) {
            let mut reply = [0; 176];
            rx.read_exact(&mut reply).await?;
            let second: [u8; 32] = reply[112..144].try_into()?;
            ensure!(
                second != [0; 32] && second != nonce && reply == open_bytes(ids, nonce, second),
                "Independent opening reply mismatch"
            );
            if attack == HandshakeAttack::WrongEcho {
                reply[9] ^= 1;
            }
            tx.write_all(&reply).await?;
            if attack != HandshakeAttack::WrongEcho {
                let mut session = [0; 16];
                conn.export_keying_material(
                    &mut session,
                    b"intralink-test-v15-continuous-session",
                    &reply,
                )
                .map_err(|e| anyhow::anyhow!("Independent exporter: {e:?}"))?;
                let mut primary = binding(session, 0);
                read_eq(&mut rx, primary).await?;
                if attack == HandshakeAttack::WrongPrimaryBinding {
                    primary[8] ^= 1;
                }
                tx.write_all(&primary).await?;
                if attack != HandshakeAttack::WrongPrimaryBinding {
                    let (mut secondary_tx, _secondary_rx) = conn.open_bi().await?;
                    let secondary = binding(
                        session,
                        if attack == HandshakeAttack::WrongSecondaryLane {
                            8
                        } else {
                            4
                        },
                    );
                    if attack == HandshakeAttack::PartialSecondaryBinding {
                        secondary_tx.write_all(&secondary[..17]).await?;
                        secondary_tx.finish()?;
                    } else {
                        secondary_tx.write_all(&secondary).await?;
                    }
                    // Do not drop the lane before the controller rejects it.
                    conn.closed().await;
                    return Ok(());
                }
            }
        }
    }
    conn.closed().await;
    Ok(())
}

#[tokio::test]
async fn async_striped_independent_rejects_malformed_admission() -> Result<()> {
    for attack in [
        HandshakeAttack::WrongIdentity,
        HandshakeAttack::WrongProfile,
        HandshakeAttack::ZeroNonce,
        HandshakeAttack::PartialOffer,
        HandshakeAttack::WrongEcho,
        HandshakeAttack::WrongPrimaryBinding,
        HandshakeAttack::WrongSecondaryLane,
        HandshakeAttack::PartialSecondaryBinding,
    ] {
        let (error, p) = run(Attack::Handshake(attack)).await?;
        let message = format!("{error:#}");
        match attack {
            HandshakeAttack::WrongIdentity
            | HandshakeAttack::WrongProfile
            | HandshakeAttack::ZeroNonce => {
                assert!(message.contains("Exact SessionOpen offer"), "{message}")
            }
            HandshakeAttack::WrongEcho => {
                assert!(message.contains("Exact SessionOpen echo"), "{message}")
            }
            HandshakeAttack::WrongPrimaryBinding => {
                assert!(message.contains("Exact primary binding echo"), "{message}")
            }
            HandshakeAttack::WrongSecondaryLane => assert!(
                message.contains("Wrong async secondary binding"),
                "{message}"
            ),
            HandshakeAttack::PartialOffer | HandshakeAttack::PartialSecondaryBinding => assert!(
                message.contains("early")
                    || message.contains("finished")
                    || message.contains("end of stream"),
                "{message}"
            ),
        }
        assert_eq!(p.credit.receipts, 0);
        assert_eq!(p.credit.peak, 0);
        assert_eq!(p.copy_peak, 0);
        assert_eq!(p.jobs, 0);
        assert_eq!(p.retired_at, None);
        assert_eq!(p.repaired, 0);
        println!(
            "ASYNC_RAW_ADMISSION_REJECT {attack:?} receipts=0 credits=0 copies=0 reason={message}"
        );
    }
    Ok(())
}

pub(super) async fn connect_pair(
    client: &iroh::Endpoint,
    host: &iroh::Endpoint,
    deadline: Instant,
) -> Result<(Connection, Connection)> {
    let addr = address(host)?;
    timeout_at(deadline, async {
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
                    host.accept()
                        .await
                        .context("Missing replay connection")?
                        .await?,
                )
            }
        )
    })
    .await?
}

async fn replay_secondary(conn: &Connection, ids: [EndpointId; 2], stale: [u8; 16]) -> Result<()> {
    let (mut tx, mut rx) = conn.open_bi().await?;
    let nonce = *SecretKey::generate().public().as_bytes();
    tx.write_all(&open_bytes(ids, nonce, [0; 32])).await?;
    let mut reply = [0; 176];
    rx.read_exact(&mut reply).await?;
    let second: [u8; 32] = reply[112..144].try_into()?;
    ensure!(
        second != nonce && second != [0; 32] && reply == open_bytes(ids, nonce, second),
        "Independent replay-session opening"
    );
    tx.write_all(&reply).await?;
    let mut fresh = [0; 16];
    conn.export_keying_material(&mut fresh, b"intralink-test-v15-continuous-session", &reply)
        .map_err(|e| anyhow::anyhow!("Independent replay exporter: {e:?}"))?;
    ensure!(
        fresh != stale,
        "Distinct authenticated connections reused a context"
    );
    read_eq(&mut rx, binding(fresh, 0)).await?;
    tx.write_all(&binding(fresh, 0)).await?;
    let (mut secondary, _reply) = conn.open_bi().await?;
    // The bytes are from the still-live first session with the same pins,
    // not a fabricated context or a mutation of the second session.
    secondary.write_all(&binding(stale, 4)).await?;
    conn.closed().await;
    Ok(())
}

#[tokio::test]
async fn async_striped_independent_rejects_live_cross_session_binding() -> Result<()> {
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
        let (first_out, first_in) = connect_pair(&client, &host, deadline).await?;
        let (second_out, second_in) = connect_pair(&client, &host, deadline).await?;
        let mut first_proof = Proof::default();
        let mut second_proof = Proof::default();
        let peer = |conn| Peer {
            conn,
            local: host.id(),
            remote: client.id(),
            deadline,
            profile: OBSERVE_STOP,
            admission: None,
        };
        let raw = async {
            let mut first = negotiate_raw(&first_out, client.id(), host.id(), true).await?;
            first.write_primary(1).await?;
            read_eq(&mut first.rx, control(first.session, 3, 1, 0)).await?;
            let (rejected, replay) = tokio::join!(
                receiver(peer(&second_in), ReceiverAction::None, &mut second_proof),
                replay_secondary(&second_out, [client.id(), host.id()], first.session),
            );
            replay?;
            let error = rejected.expect_err("Live cross-session binding accepted");
            assert!(format!("{error:#}").contains("Wrong async secondary binding"), "{error:#}");
            assert!(!second_proof.credit.complete && second_proof.joined
                && second_proof.authority_released && second_proof.copies_released);
            assert_eq!(second_proof.credit.receipts, 0);
            assert_eq!(second_proof.credit.peak, 0);
            assert_eq!(second_proof.copy_peak, 0);
            assert_eq!(second_proof.repaired, 0);
            // The first connection remains usable after the second rejects.
            for seq in 2..=5 {
                first.write_primary(seq).await?;
            }
            write_data(&mut first.secondary_tx, first.session, 3, 1).await?;
            write_data(&mut first.secondary_tx, first.session, 2, 0).await?;
            read_eq(&mut first.rx, control(first.session, 3, 2, 0)).await?;
            first.tx.reset(19u32.into())?;
            first_out.closed().await;
            Ok::<_, anyhow::Error>(())
        };
        let (actual, raw) = tokio::join!(
            receiver(peer(&first_in), ReceiverAction::None, &mut first_proof),
            timeout_at(deadline + LIFE, raw),
        );
        raw??;
        let error = actual.expect_err("First session did not observe its deliberate reset");
        assert!(format!("{error:#}").contains("stream reset by peer"), "{error:#}");
        assert_eq!(first_proof.credit.receipts, 2);
        assert!(!first_proof.credit.complete && first_proof.joined
            && first_proof.authority_released && first_proof.copies_released);
        assert_eq!(first_proof.repaired, 0);
        println!("ASYNC_RAW_LIVE_REPLAY_REJECT same_pins=true distinct_contexts=true rejected_receipts=0 surviving_receipts=2 released=true");
        Ok::<_, anyhow::Error>(())
    }.await;
    timeout_at(Instant::now() + LIFE, client.close()).await?;
    timeout_at(Instant::now() + LIFE, host.close()).await?;
    result
}
