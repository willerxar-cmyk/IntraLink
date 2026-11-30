use super::{
    ALPN, BIND_BYTES, EndpointAddr, F, FailClosed, Fault, LAST, LENGTH, Session, check_stream,
};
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
    binding: Session,
    lane: u8,
    fault: Fault,
) -> Result<(SendStream, RecvStream)> {
    let (mut tx, mut rx) = conn.open_bi().await?;
    let mut guard = FailClosed { conn, armed: true };
    check_stream(&tx, &rx, lane)?;
    let expected = binding.hello(lane);
    let mut sent = expected;
    if fault == Fault::WrongSecondaryBinding {
        sent[208] ^= 1;
    }
    tx.write_all(&sent).await?;
    let mut echo = [0; BIND_BYTES];
    rx.read_exact(&mut echo).await?;
    ensure!(echo == expected, "Exact session/profile/lane echo");
    guard.armed = false;
    Ok((tx, rx))
}

pub(super) async fn accept_bound(
    conn: &Connection,
    binding: Session,
    lane: u8,
) -> Result<(SendStream, RecvStream)> {
    let (mut tx, mut rx) = conn.accept_bi().await?;
    let mut guard = FailClosed { conn, armed: true };
    check_stream(&tx, &rx, lane)?;
    let mut raw = [0; BIND_BYTES];
    rx.read_exact(&mut raw).await?;
    binding.check_lane(&raw, lane)?;
    tx.write_all(&raw).await?;
    guard.armed = false;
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
    match rx.read_exact(&mut raw[..1]).await {
        Ok(()) => {}
        Err(ReadExactError::FinishedEarly(0))
        | Err(ReadExactError::ReadError(ReadError::Reset(_))) => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    rx.read_exact(&mut raw[1..]).await?;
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

pub(super) async fn echo_retirement(
    tx: &mut SendStream,
    binding: Session,
    expected: Manifest,
    fault: Fault,
) -> Result<()> {
    if fault == Fault::PrimaryLossDuringRetirement {
        tx.reset(17u32.into())?;
        std::future::pending::<()>().await;
    }
    if fault == Fault::LostRetirementAck {
        std::future::pending::<()>().await;
    }
    let mut raw = binding.retirement(expected);
    if fault == Fault::BadRetirementEcho {
        raw[8] ^= 1;
    }
    tx.write_all(&raw).await?;
    Ok(())
}

pub(super) async fn retire_exchange(
    tx: &mut SendStream,
    rx: &mut RecvStream,
    binding: Session,
    expected: Manifest,
    fault: Fault,
) -> Result<()> {
    if fault == Fault::LostRetirement {
        std::future::pending::<()>().await;
    }
    let mut raw = binding.retirement(expected);
    match fault {
        Fault::BadRetirement => raw[43] = 0, // Primary stream cannot retire as secondary.
        Fault::RepairBeforeRetirement => {
            raw = binding.wire.encode_control(Control::Repair {
                sequence: expected.sequence,
                epoch: expected.epoch,
                mask: 0b100,
            })?;
        }
        _ => {}
    }
    tx.write_all(&raw).await?;
    if fault == Fault::ReplayRetirement {
        tx.write_all(&raw).await?;
    }
    let mut echo = [0; CONTROL_BYTES];
    rx.read_exact(&mut echo).await?;
    binding.check_retirement(&echo, expected)?;
    Ok(())
}

pub(super) async fn connect_pair(
    host: &Endpoint,
    client: &Endpoint,
) -> Result<(Connection, Connection)> {
    let remote = loopback_address(host)?;
    loopback_address(client)?;
    tokio::try_join!(
        async {
            Ok::<_, anyhow::Error>(
                client
                    .connect(EndpointAddr::new(host.id()).with_ip_addr(remote), ALPN)
                    .await?,
            )
        },
        async {
            let config = host
                .create_server_config_builder(vec![ALPN.to_vec()])
                .set_transport_config(
                    iroh::endpoint::QuicTransportConfig::builder()
                        .stream_receive_window(16_384u32.into())
                        .receive_window(32_768u32.into())
                        .build(),
                )
                .build();
            Ok::<_, anyhow::Error>(
                host.accept()
                    .await
                    .context("Listener closed")?
                    .accept_with(std::sync::Arc::new(config))?
                    .await?,
            )
        },
    )
}
