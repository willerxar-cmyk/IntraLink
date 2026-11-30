//! Fixed-size framing and authenticated stream binding for the test laboratory.
use super::*;
use crate::recovery_v15::wire::{CONTROL_BYTES, FRAGMENT_HEADER_BYTES};
use iroh::endpoint::{ReadError, ReadExactError};
use std::net::SocketAddr;

pub(super) fn loopback_address(endpoint: &Endpoint) -> Result<SocketAddr> {
    let sockets = endpoint.bound_sockets();
    ensure!(
        !sockets.is_empty() && sockets.iter().all(|a| a.ip().is_loopback()),
        "Loopback sockets only"
    );
    sockets
        .into_iter()
        .find(SocketAddr::is_ipv4)
        .context("Missing IPv4 loopback socket")
}

pub(super) async fn open_bound(
    conn: &Connection,
    binding: Binding,
    lane: u8,
    fault: Fault,
) -> Result<(SendStream, RecvStream)> {
    let (mut tx, mut rx) = conn.open_bi().await?;
    let expected = binding.hello(lane);
    let mut sent = expected;
    if (lane == 0 && fault == Fault::WrongSession)
        || (lane == 1 && fault == Fault::WrongSecondaryBinding)
    {
        sent[8] ^= 1;
    }
    if lane == 0 && fault == Fault::WrongProfile {
        sent[27] ^= 1;
    }
    tx.write_all(&sent).await?;
    let mut echo = [0; 64];
    rx.read_exact(&mut echo).await?;
    ensure!(echo == expected, "Exact session/profile/lane echo");
    Ok((tx, rx))
}

pub(super) async fn accept_bound(
    conn: &Connection,
    binding: Binding,
    lane: u8,
    fault: Fault,
) -> Result<(SendStream, RecvStream)> {
    let (mut tx, mut rx) = conn.accept_bi().await?;
    let mut raw = [0; 64];
    rx.read_exact(&mut raw).await?;
    ensure!(
        raw == binding.hello(lane),
        "Exact session/profile/lane binding"
    );
    if lane == 0 && fault == Fault::WrongEcho {
        raw[8] ^= 1;
    }
    tx.write_all(&raw).await?;
    Ok((tx, rx))
}

pub(super) async fn control(tx: &mut SendStream, wire: WireContext, value: Control) -> Result<()> {
    tx.write_all(&wire.encode_control(value)?).await?;
    Ok(())
}

pub(super) async fn read_control(rx: &mut RecvStream, wire: WireContext) -> Result<Control> {
    let mut raw = [0; CONTROL_BYTES];
    rx.read_exact(&mut raw).await?;
    wire.decode_control(&raw)
}

pub(super) fn fragment_length(index: usize) -> usize {
    F.min(LENGTH - index * F)
}

pub(super) async fn fragment(
    tx: &mut SendStream,
    wire: WireContext,
    m: Manifest,
    index: usize,
    bytes: &[u8],
    fault: Fault,
) -> Result<()> {
    let mut header = wire.encode_fragment(FragmentHeader {
        sequence: m.sequence,
        epoch: m.epoch,
        index,
        length: bytes.len(),
    })?;
    if m.sequence == 1
        && ((index == 0 && fault == Fault::WrongFragmentSession)
            || (index == 1 && fault == Fault::WrongSecondaryFragmentSession))
    {
        header[8] ^= 1;
    }
    if m.sequence == 1 && index == 0 && fault == Fault::OversizedFragment {
        header[36..40].copy_from_slice(&u32::MAX.to_be_bytes());
    }
    tx.write_all(&header).await?;
    if m.sequence == 1 && index == 0 && fault == Fault::Corrupt {
        tx.write_all(&[bytes[0] ^ 1]).await?;
        tx.write_all(&bytes[1..]).await?;
    } else {
        tx.write_all(bytes).await?;
    }
    Ok(())
}

// Only an actual secondary FIN/reset permits repair. Connection failure,
// timeout, wrong session, malformed framing and codec errors remain terminal.
async fn exact(rx: &mut RecvStream, bytes: &mut [u8], lane: Lane) -> Result<bool> {
    match rx.read_exact(bytes).await {
        Ok(()) => Ok(true),
        Err(ReadExactError::FinishedEarly(_) | ReadExactError::ReadError(ReadError::Reset(_)))
            if lane == Lane::Secondary =>
        {
            Ok(false)
        }
        Err(error) => Err(error.into()),
    }
}

pub(super) async fn receive_fragment(
    rx: &mut RecvStream,
    wire: WireContext,
    m: Manifest,
    index: usize,
    lane: Lane,
    window: &mut ReceiveWindow,
) -> Result<bool> {
    let mut raw = [0; FRAGMENT_HEADER_BYTES];
    if !exact(rx, &mut raw, lane).await? {
        return Ok(false);
    }
    let header = wire.decode_fragment(&raw)?;
    ensure!(
        index < 3
            && header
                == FragmentHeader {
                    sequence: m.sequence,
                    epoch: m.epoch,
                    index,
                    length: fragment_length(index),
                },
        "Exact fragment extent/context before allocation"
    );
    // At most F scratch bytes, in addition to the single LENGTH reassembly.
    let mut bytes = vec![0; header.length];
    if !exact(rx, &mut bytes, lane).await? {
        return Ok(false);
    }
    ensure!(
        window.insert(
            lane,
            header.sequence,
            header.epoch,
            header.index,
            &bytes,
            Instant::now()
        )? == Insertion::Accepted,
        "Unexpected fragment replay"
    );
    Ok(true)
}

pub(super) async fn eof(rx: &mut RecvStream) -> Result<()> {
    let mut extra = [0; 1];
    ensure!(
        rx.read(&mut extra).await?.is_none(),
        "Trailing byte instead of FIN"
    );
    Ok(())
}
