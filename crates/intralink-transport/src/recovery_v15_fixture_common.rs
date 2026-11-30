//! Shared generated-only v15 profile negotiation and fragment framing.
use super::{
    receive::ReceiveWindow,
    wire::{CONTROL_BYTES, Control, FRAGMENT_HEADER_BYTES, FragmentHeader, WireContext},
};
use crate::stripe_window::{FrameKind, Manifest};
#[cfg(test)]
use anyhow::Context;
use anyhow::{Result, ensure};
use intralink_core::desktop::MAX_FRAME_BYTES;
#[cfg(test)]
use iroh::Endpoint;
use iroh::{
    SecretKey,
    endpoint::{Connection, ReadError, ReadExactError, RecvStream, SendStream, Side},
};
use std::{collections::VecDeque, time::Duration};
use tokio::time::Instant;

pub(super) const F: usize = MAX_FRAME_BYTES.div_ceil(64);
pub(super) const LENGTH: usize = F + 17;
pub(super) const WINDOW: usize = 4;
#[cfg(test)]
pub(super) const LAST: usize = 24;
pub(super) const LIFE: Duration = Duration::from_secs(2);
pub(super) const SESSION: Duration = Duration::from_secs(15);
const OPEN: usize = 176;

#[derive(Clone, Copy)]
pub(super) struct SessionProfile {
    pub(super) alpn: &'static [u8],
    pub(super) id: u32,
    pub(super) lanes: u32,
    pub(super) records: usize,
}

#[derive(Default, Debug)]
pub(super) struct Evidence {
    pub(super) receipts: usize,
    pub(super) peak: usize,
    pub(super) peak_bytes: usize,
    pub(super) refills_while_outstanding: usize,
    pub(super) complete: bool,
}

pub(super) struct Guard<'a> {
    pub(super) conn: &'a Connection,
    pub(super) armed: bool,
}
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.conn.close(1u32.into(), b"continuous lab failed");
        }
    }
}

pub(super) fn manifest(sequence: usize) -> Manifest {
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
pub(super) fn byte(sequence: usize, index: usize) -> u8 {
    ((sequence.wrapping_mul(73) ^ index.wrapping_mul(31) ^ (index >> 8)) & 255) as u8
}
pub(super) fn payload(sequence: usize) -> Vec<u8> {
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
pub(super) async fn negotiate_profile(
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

pub(super) async fn send_control(
    tx: &mut SendStream,
    wire: WireContext,
    control: Control,
) -> Result<()> {
    tx.write_all(&wire.encode_control(control)?).await?;
    Ok(())
}
pub(super) async fn read_control(rx: &mut RecvStream, wire: WireContext) -> Result<Control> {
    let mut raw = [0; CONTROL_BYTES];
    rx.read_exact(&mut raw).await?;
    wire.decode_control(&raw)
}
pub(super) fn peak(ev: &mut Evidence, records: usize, bytes: usize) -> Result<()> {
    ensure!(
        records <= WINDOW && bytes <= WINDOW * LENGTH,
        "Global credit bound"
    );
    ev.peak = ev.peak.max(records);
    ev.peak_bytes = ev.peak_bytes.max(bytes);
    Ok(())
}
#[cfg(test)]
pub(super) fn address(endpoint: &Endpoint) -> Result<std::net::SocketAddr> {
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
pub(super) const SECONDARY_ID: u32 = 4;
pub(super) const TAIL: usize = LENGTH - F;
pub(super) const INITIAL_LAST: usize = WINDOW + 1;

pub(super) fn oldest(deadlines: &VecDeque<Instant>, session_end: Instant) -> Instant {
    deadlines
        .front()
        .copied()
        .unwrap_or(session_end)
        .min(session_end)
}

pub(super) async fn fragment(
    tx: &mut SendStream,
    wire: WireContext,
    sequence: usize,
    index: usize,
    bytes: &[u8],
) -> Result<()> {
    tx.write_all(&wire.encode_fragment(FragmentHeader {
        sequence,
        epoch: 1,
        index,
        length: bytes.len(),
    })?)
    .await?;
    tx.write_all(bytes).await?;
    Ok(())
}

pub(super) async fn expect_fin(rx: &mut RecvStream) -> Result<()> {
    let mut raw = [0; 1];
    ensure!(
        rx.read(&mut raw).await?.is_none(),
        "Trailing byte before FIN"
    );
    Ok(())
}

pub(super) fn publish(window: &mut ReceiveWindow, sequence: usize) -> Result<()> {
    ensure!(
        window.commit_next(Instant::now(), |m, data| {
            ensure!(
                m == manifest(sequence)
                    && data.len() == LENGTH
                    && data
                        .iter()
                        .enumerate()
                        .all(|(i, &b)| b == byte(sequence, i)),
                "Exact ordered codec fixture validation"
            );
            Ok(())
        })? == Some(manifest(sequence)),
        "Missing ordered publication"
    );
    Ok(())
}

pub(super) fn assignment(sequence: usize, retired: bool) -> u64 {
    if sequence == 1 || retired {
        0
    } else if sequence.is_multiple_of(2) {
        1
    } else {
        2
    }
}

pub(super) fn piece(data: &[u8], index: usize) -> &[u8] {
    if index == 0 { &data[..F] } else { &data[F..] }
}
pub(super) fn extent(index: usize) -> usize {
    if index == 0 { F } else { TAIL }
}

// The first-byte read distinguishes a boundary FIN/reset from a partial
// header/payload. Only an authenticated secondary boundary failure repairs.
pub(super) async fn read_piece(
    rx: &mut RecvStream,
    wire: WireContext,
    sequence: usize,
    index: usize,
    scratch: &mut [u8],
    allow_loss: bool,
) -> Result<bool> {
    let mut raw = [0; FRAGMENT_HEADER_BYTES];
    match rx.read_exact(&mut raw[..1]).await {
        Ok(()) => {}
        Err(ReadExactError::FinishedEarly(0))
        | Err(ReadExactError::ReadError(ReadError::Reset(_)))
            if allow_loss =>
        {
            return Ok(false);
        }
        Err(error) => return Err(error.into()),
    }
    rx.read_exact(&mut raw[1..]).await?;
    let length = extent(index);
    ensure!(
        wire.decode_fragment(&raw)?
            == FragmentHeader {
                sequence,
                epoch: 1,
                index,
                length
            },
        "Wrong steady fragment header"
    );
    rx.read_exact(&mut scratch[..length]).await?;
    Ok(true)
}

#[derive(Clone, Copy)]
pub(super) struct Peer<'a> {
    pub(super) conn: &'a Connection,
    pub(super) local: iroh::EndpointId,
    pub(super) remote: iroh::EndpointId,
    pub(super) deadline: Instant,
    pub(super) profile: SessionProfile,
    pub(super) admission: Option<&'a crate::native_peer::DirectAdmission>,
}
impl Peer<'_> {
    pub(super) fn check(&self) -> Result<()> {
        crate::native_peer::check(self.admission, self.conn)
    }
}
