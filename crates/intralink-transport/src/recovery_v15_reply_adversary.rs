//! Independently serialized malformed responder admission for the observed profile.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReplyAttack {
    WrongIdentity,
    WrongProfile,
    WrongDirection,
    WrongFirstNonce,
    ZeroSecondNonce,
    RepeatedNonce,
    PartialReply,
    WrongPrimaryContext,
    PartialPrimaryBinding,
    WrongSecondaryContext,
    WrongSecondaryLane,
    PartialSecondaryBinding,
    TrailingSecondaryByte,
    MissingSecondaryFin,
}

pub(super) async fn hostile_reply(
    conn: &Connection,
    local: EndpointId,
    remote: EndpointId,
    attack: ReplyAttack,
) -> Result<()> {
    let (mut tx, mut rx) = conn.accept_bi().await?;
    let ids = [remote, local];
    let mut offer = [0; 176];
    rx.read_exact(&mut offer).await?;
    let first: [u8; 32] = offer[80..112].try_into()?;
    ensure!(
        first != [0; 32] && offer == open_bytes(ids, first, [0; 32]),
        "Independent responder offer"
    );
    let nonce = *SecretKey::generate().public().as_bytes();
    ensure!(nonce != first && nonce != [0; 32], "Independent nonce");
    let mut answer = open_bytes(ids, first, nonce);
    match attack {
        ReplyAttack::WrongIdentity => answer[48] ^= 1,
        ReplyAttack::WrongProfile => answer[147] ^= 1,
        ReplyAttack::WrongDirection => answer[9] = 2,
        ReplyAttack::WrongFirstNonce => answer[80] ^= 1,
        ReplyAttack::ZeroSecondNonce => answer[112..144].fill(0),
        ReplyAttack::RepeatedNonce => answer[112..144].copy_from_slice(&first),
        ReplyAttack::PartialReply => {
            tx.write_all(&answer[..100]).await?;
            tx.finish()?;
            conn.closed().await;
            return Ok(());
        }
        _ => {}
    }
    tx.write_all(&answer).await?;
    if matches!(
        attack,
        ReplyAttack::WrongIdentity
            | ReplyAttack::WrongProfile
            | ReplyAttack::WrongDirection
            | ReplyAttack::WrongFirstNonce
            | ReplyAttack::ZeroSecondNonce
            | ReplyAttack::RepeatedNonce
    ) {
        conn.closed().await;
        return Ok(());
    }

    read_eq(&mut rx, answer).await?;
    let mut session = [0; 16];
    conn.export_keying_material(
        &mut session,
        b"intralink-test-v15-continuous-session",
        &answer,
    )
    .map_err(|error| anyhow::anyhow!("Independent responder exporter: {error:?}"))?;
    let mut primary = binding(session, 0);
    if attack == ReplyAttack::WrongPrimaryContext {
        primary[8] ^= 1;
    }
    if attack == ReplyAttack::PartialPrimaryBinding {
        tx.write_all(&primary[..17]).await?;
        tx.finish()?;
        conn.closed().await;
        return Ok(());
    }
    tx.write_all(&primary).await?;
    if attack == ReplyAttack::WrongPrimaryContext {
        conn.closed().await;
        return Ok(());
    }
    read_eq(&mut rx, primary).await?;

    let (mut sec_tx, mut sec_rx) = conn.accept_bi().await?;
    read_eq(&mut sec_rx, binding(session, 4)).await?;
    let mut secondary = binding(session, 4);
    match attack {
        ReplyAttack::WrongSecondaryContext => secondary[8] ^= 1,
        ReplyAttack::WrongSecondaryLane => secondary[31] = 8,
        ReplyAttack::PartialSecondaryBinding => {
            sec_tx.write_all(&secondary[..17]).await?;
            sec_tx.finish()?;
            conn.closed().await;
            return Ok(());
        }
        _ => {}
    }
    sec_tx.write_all(&secondary).await?;
    if attack == ReplyAttack::TrailingSecondaryByte {
        sec_tx.write_all(&[0x5a]).await?;
    }
    if attack != ReplyAttack::MissingSecondaryFin {
        sec_tx.finish()?;
    }
    // Preserve the live primary and secondary streams until the real
    // controller rejects. Dropping the stream would manufacture a FIN.
    conn.closed().await;
    Ok(())
}

#[tokio::test]
async fn async_striped_independent_rejects_malformed_sender_admission() -> Result<()> {
    for attack in [
        ReplyAttack::WrongIdentity,
        ReplyAttack::WrongProfile,
        ReplyAttack::WrongDirection,
        ReplyAttack::WrongFirstNonce,
        ReplyAttack::ZeroSecondNonce,
        ReplyAttack::RepeatedNonce,
        ReplyAttack::PartialReply,
        ReplyAttack::WrongPrimaryContext,
        ReplyAttack::PartialPrimaryBinding,
        ReplyAttack::WrongSecondaryContext,
        ReplyAttack::WrongSecondaryLane,
        ReplyAttack::PartialSecondaryBinding,
        ReplyAttack::TrailingSecondaryByte,
        ReplyAttack::MissingSecondaryFin,
    ] {
        let (error, p) = run(Attack::SenderHandshake(attack)).await?;
        let message = format!("{error:#}");
        match attack {
            ReplyAttack::WrongIdentity
            | ReplyAttack::WrongProfile
            | ReplyAttack::WrongDirection
            | ReplyAttack::WrongFirstNonce
            | ReplyAttack::ZeroSecondNonce
            | ReplyAttack::RepeatedNonce => {
                assert!(message.contains("Exact SessionOpen reply"), "{message}")
            }
            ReplyAttack::WrongPrimaryContext => {
                assert!(message.contains("Exact primary binding"), "{message}")
            }
            ReplyAttack::WrongSecondaryContext | ReplyAttack::WrongSecondaryLane => {
                assert!(message.contains("Wrong async lane echo"), "{message}")
            }
            ReplyAttack::PartialReply
            | ReplyAttack::PartialPrimaryBinding
            | ReplyAttack::PartialSecondaryBinding => assert!(
                message.contains("early")
                    || message.contains("finished")
                    || message.contains("end of stream"),
                "{message}"
            ),
            ReplyAttack::TrailingSecondaryByte => {
                assert!(message.contains("Trailing byte before FIN"), "{message}")
            }
            ReplyAttack::MissingSecondaryFin => assert!(
                message.contains("deadline") || message.contains("elapsed"),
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
            "ASYNC_RAW_REPLY_REJECT {attack:?} receipts=0 credits=0 copies=0 reason={message}"
        );
    }
    Ok(())
}
