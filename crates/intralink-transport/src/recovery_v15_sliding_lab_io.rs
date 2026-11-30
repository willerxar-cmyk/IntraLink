use super::{Binding, F, LAST, LENGTH};
use crate::{
    recovery_v15::{
        receive::{Lane, ReceiveWindow},
        wire::{CONTROL_BYTES, Control, FRAGMENT_HEADER_BYTES, FragmentHeader, WireContext},
    },
    stripe_window::{Insertion, Manifest},
};
use anyhow::{Context, Result, ensure};
use iroh::{
    Endpoint,
    endpoint::{Connection, ReadError, ReadExactError, RecvStream, SendStream},
};
use std::net::SocketAddr;
use tokio::time::Instant;

pub(super) fn loopback_address(endpoint: &Endpoint) -> Result<SocketAddr> {
    let sockets = endpoint.bound_sockets();
    ensure!(
        !sockets.is_empty() && sockets.iter().all(|address| address.ip().is_loopback()),
        "Sliding laboratory is loopback only"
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
) -> Result<(SendStream, RecvStream)> {
    let (mut tx, mut rx) = conn.open_bi().await?;
    let exact = binding.hello(lane);
    tx.write_all(&exact).await?;
    let mut echo = [0; 64];
    rx.read_exact(&mut echo).await?;
    ensure!(echo == exact, "Sliding context/lane echo");
    Ok((tx, rx))
}

pub(super) async fn accept_bound(
    conn: &Connection,
    binding: Binding,
    lane: u8,
) -> Result<(SendStream, RecvStream)> {
    let (mut tx, mut rx) = conn.accept_bi().await?;
    let mut raw = [0; 64];
    rx.read_exact(&mut raw).await?;
    ensure!(raw == binding.hello(lane), "Sliding context/lane binding");
    tx.write_all(&raw).await?;
    Ok((tx, rx))
}

pub(super) async fn send_control(
    tx: &mut SendStream,
    wire: WireContext,
    value: Control,
) -> Result<()> {
    tx.write_all(&wire.encode_control(value)?).await?;
    Ok(())
}

pub(super) async fn read_control(rx: &mut RecvStream, wire: WireContext) -> Result<Control> {
    let mut raw = [0; CONTROL_BYTES];
    rx.read_exact(&mut raw).await?;
    wire.decode_control(&raw)
}

pub(super) async fn send_fragment(
    tx: &mut SendStream,
    wire: WireContext,
    record: Manifest,
    index: usize,
    bytes: &[u8],
) -> Result<()> {
    tx.write_all(&wire.encode_fragment(FragmentHeader {
        sequence: record.sequence,
        epoch: record.epoch,
        index,
        length: bytes.len(),
    })?)
    .await?;
    tx.write_all(bytes).await?;
    Ok(())
}

fn fragment_length(index: usize) -> usize {
    F.min(LENGTH - index * F)
}

pub(super) async fn receive_fragment(
    rx: &mut RecvStream,
    wire: WireContext,
    lane: Lane,
    window: &mut ReceiveWindow,
) -> Result<FragmentHeader> {
    let mut raw = [0; FRAGMENT_HEADER_BYTES];
    rx.read_exact(&mut raw).await?;
    let header = wire.decode_fragment(&raw)?;
    ensure!(
        (1..=LAST).contains(&header.sequence)
            && header.epoch == 1
            && header.index < 3
            && header.length == fragment_length(header.index),
        "Sliding fragment context/extent"
    );
    let mut bytes = vec![0; header.length];
    rx.read_exact(&mut bytes).await?;
    ensure!(
        window.insert(
            lane,
            header.sequence,
            header.epoch,
            header.index,
            &bytes,
            Instant::now(),
        )? == Insertion::Accepted,
        "Sliding fragment replay"
    );
    Ok(header)
}

// A recoverable secondary loss is recognized only before a new header. A
// partial header or payload remains terminal and cannot broaden repair.
pub(super) async fn receive_secondary(
    rx: &mut RecvStream,
    wire: WireContext,
    window: &mut ReceiveWindow,
) -> Result<Option<FragmentHeader>> {
    let mut raw = [0; FRAGMENT_HEADER_BYTES];
    match rx.read_exact(&mut raw).await {
        Ok(()) => {}
        Err(ReadExactError::FinishedEarly(0))
        | Err(ReadExactError::ReadError(ReadError::Reset(_))) => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    let header = wire.decode_fragment(&raw)?;
    ensure!(
        (2..=5).contains(&header.sequence)
            && (1..=2).contains(&header.index)
            && header.epoch == 1
            && header.length == fragment_length(header.index),
        "Sliding secondary context/extent"
    );
    let mut bytes = vec![0; header.length];
    rx.read_exact(&mut bytes).await?;
    ensure!(
        window.insert(
            Lane::Secondary,
            header.sequence,
            header.epoch,
            header.index,
            &bytes,
            Instant::now(),
        )? == Insertion::Accepted,
        "Sliding secondary replay"
    );
    Ok(Some(header))
}

pub(super) async fn eof(rx: &mut RecvStream) -> Result<()> {
    let mut byte = [0; 1];
    ensure!(
        rx.read(&mut byte).await?.is_none(),
        "Trailing byte before FIN"
    );
    Ok(())
}
