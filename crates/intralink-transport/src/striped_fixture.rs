//! Bounded generated-record striping laboratory. No production view ALPN,
//! native capture, persistent credentials, or input operations are exposed.
use crate::{bind_for_protocol, direct_target};
use anyhow::{Context, Result, ensure};
use intralink_core::desktop::MAX_FRAME_BYTES;
use iroh::{
    Endpoint, EndpointId, SecretKey,
    endpoint::{Connection, RecvStream, SendStream},
};
use std::{
    net::SocketAddr,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};
use tokio::time::timeout;

#[path = "stripe_path_metrics.rs"]
mod path_metrics;
#[path = "stripe_repair.rs"]
mod repair;
#[path = "stripe_window_wire.rs"]
mod window_wire;

const ALPN: &[u8] = b"intralink/fixture/stripe/1";
const WINDOW_ALPN: &[u8] = b"intralink/fixture/stripe-window/2";
const HELLO_BYTES: usize = 43;
const IO: Duration = Duration::from_secs(5);
const STARTUP: Duration = Duration::from_secs(20);
const SESSION: Duration = Duration::from_secs(45);
const MAX_RECORDS: u16 = 1200;
const MAX_BYTES: usize = 256 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Single,
    Streams,
    Connections,
    Repair,
    RepairCutover,
    Window,
    WindowCutover,
    WindowCompact,
    WindowCompactCutover,
}
impl Mode {
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "single" => Ok(Self::Single),
            "streams" => Ok(Self::Streams),
            "connections" => Ok(Self::Connections),
            "repair" => Ok(Self::Repair),
            "repair-cutover" => Ok(Self::RepairCutover),
            "window" => Ok(Self::Window),
            "window-cutover" => Ok(Self::WindowCutover),
            "window-compact" => Ok(Self::WindowCompact),
            "window-compact-cutover" => Ok(Self::WindowCompactCutover),
            _ => anyhow::bail!(
                "Expected single, streams, connections, repair, repair-cutover, window, window-cutover, window-compact or window-compact-cutover"
            ),
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Single => 1,
            Self::Streams => 2,
            Self::Connections => 3,
            Self::Repair => 4,
            Self::RepairCutover => 5,
            Self::Window => 6,
            Self::WindowCutover => 7,
            Self::WindowCompact => 8,
            Self::WindowCompactCutover => 9,
        }
    }

    fn repair(self) -> bool {
        matches!(self, Self::Repair | Self::RepairCutover)
    }

    fn window(self) -> bool {
        matches!(
            self,
            Self::Window | Self::WindowCutover | Self::WindowCompact | Self::WindowCompactCutover
        )
    }

    fn compact(self) -> bool {
        matches!(self, Self::WindowCompact | Self::WindowCompactCutover)
    }
    fn window_cutover(self) -> bool {
        matches!(self, Self::WindowCutover | Self::WindowCompactCutover)
    }

    fn alpn(self) -> &'static [u8] {
        if self.window() { WINDOW_ALPN } else { ALPN }
    }

    fn connections(self) -> bool {
        self == Self::Connections || self.repair() || self.window()
    }

    fn lanes(self) -> usize {
        if self == Self::Single { 1 } else { 2 }
    }
}

#[derive(Clone, Copy)]
pub struct Config {
    mode: Mode,
    records: u16,
    bytes: usize,
}
impl Config {
    pub fn new(mode: Mode, records: u16, bytes: usize) -> Result<Self> {
        ensure!(
            (1..=MAX_RECORDS).contains(&records)
                && (mode.lanes()..=MAX_FRAME_BYTES).contains(&bytes)
                && (!mode.window() || bytes > window_wire::FRAGMENT)
                && (!mode.compact() || (bytes == window_wire::COMPACT_LIMIT && records <= 120))
                && bytes
                    .checked_mul(usize::from(records))
                    .is_some_and(|n| n <= MAX_BYTES),
            "Striping fixture outside record, frame or total-byte budget"
        );
        Ok(Self {
            mode,
            records,
            bytes,
        })
    }

    fn hello(self, group: [u8; 32]) -> [u8; HELLO_BYTES] {
        let mut out = [0; HELLO_BYTES];
        out[..4].copy_from_slice(if self.mode.window() { b"ILW2" } else { b"ILS1" });
        out[4] = self.mode.tag();
        out[5..7].copy_from_slice(&self.records.to_be_bytes());
        out[7..11].copy_from_slice(&(self.bytes as u32).to_be_bytes());
        out[11..].copy_from_slice(&group);
        out
    }

    fn split(self) -> usize {
        if self.mode == Mode::Single {
            self.bytes
        } else {
            self.bytes.div_ceil(2)
        }
    }
}

#[derive(Debug)]
pub struct Summary {
    pub records: usize,
    pub bytes: u64,
    pub elapsed: Duration,
    pub connections: usize,
    pub data_streams: usize,
    pub repaired_records: usize,
    pub repaired_bytes: u64,
    pub primary_only_records: usize,
    pub window_peak_records: usize,
    pub window_peak_payload_bytes: usize,
    pub window_repair_us: u64,
    pub window_codec_records: usize,
    window_paths: Option<(path_metrics::Monitor, path_metrics::Monitor)>,
}
impl Summary {
    fn new(config: Config, started: Instant, connections: usize) -> Self {
        Self {
            records: usize::from(config.records),
            bytes: config.bytes as u64 * u64::from(config.records),
            elapsed: started.elapsed(),
            connections,
            data_streams: config.mode.lanes(),
            repaired_records: 0,
            repaired_bytes: 0,
            primary_only_records: 0,
            window_peak_records: 0,
            window_peak_payload_bytes: 0,
            window_repair_us: 0,
            window_codec_records: 0,
            window_paths: None,
        }
    }

    fn with_recovery(mut self, recovery: repair::Recovery) -> Self {
        self.repaired_records = recovery.repaired_records;
        self.repaired_bytes = recovery.repaired_bytes;
        self.primary_only_records = recovery.primary_only_records;
        self
    }

    fn with_window(mut self, metrics: window_wire::Metrics) -> Self {
        self.window_peak_records = metrics.peak_records;
        self.window_peak_payload_bytes = metrics.peak_bytes;
        self.window_repair_us = metrics.repair_us;
        self.window_codec_records = metrics.codec_records;
        self.bytes = metrics.logical_bytes;
        self.window_paths = Some((metrics.primary_paths, metrics.secondary_paths));
        self.with_recovery(metrics.recovery)
    }

    pub fn report(&self, role: &str) {
        println!(
            "STRIPE_PASS role={role} records={} exact_bytes={} connections={} data_streams={} elapsed_s={:.6} goodput_mib_s={:.3} repaired_records={} repaired_bytes={} primary_only_records={} window_peak_records={} window_peak_payload_bytes={} window_repair_us={} window_codec_records={} scope={}",
            self.records,
            self.bytes,
            self.connections,
            self.data_streams,
            self.elapsed.as_secs_f64(),
            self.bytes as f64 / (1024.0 * 1024.0) / self.elapsed.as_secs_f64(),
            self.repaired_records,
            self.repaired_bytes,
            self.primary_only_records,
            self.window_peak_records,
            self.window_peak_payload_bytes,
            self.window_repair_us,
            self.window_codec_records,
            if self.window_codec_records > 0 {
                "generated_rgb_compact_codec_window_not_video_fps"
            } else if self.window_peak_records > 0 {
                "generated_records_window_not_video_fps"
            } else {
                "generated_records_one_credit_not_video_fps"
            }
        );
        if let Some((primary, secondary)) = &self.window_paths {
            primary.report(role, "primary");
            secondary.report(role, "secondary");
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fault {
    None,
    #[cfg(test)]
    WrongGroup,
    #[cfg(test)]
    WrongPeer,
    #[cfg(test)]
    WrongRecord,
    #[cfg(test)]
    Truncated,
    #[cfg(test)]
    Corrupt,
    #[cfg(test)]
    Delayed,
    #[cfg(test)]
    PrimaryDuringRepair,
    #[cfg(test)]
    LostAck,
    #[cfg(test)]
    RepeatedRepair,
}
impl Fault {
    fn wrong_group(self) -> bool {
        #[cfg(test)]
        if self == Self::WrongGroup {
            return true;
        }
        false
    }
    fn wrong_record(self) -> bool {
        #[cfg(test)]
        if self == Self::WrongRecord {
            return true;
        }
        false
    }
    fn truncated(self) -> bool {
        #[cfg(test)]
        if self == Self::Truncated {
            return true;
        }
        false
    }
    fn corrupt(self) -> bool {
        #[cfg(test)]
        if self == Self::Corrupt {
            return true;
        }
        false
    }
}

async fn accept(endpoint: &Endpoint, peer: EndpointId) -> Result<Connection> {
    let incoming = endpoint.accept().await.context("Stripe listener closed")?;
    let connection = incoming.await?;
    if connection.remote_id() != peer {
        connection.close(1u32.into(), b"unrecognized fixture peer");
        anyhow::bail!("Stripe peer identity mismatch");
    }
    Ok(connection)
}
async fn connect(
    endpoint: &Endpoint,
    peer: EndpointId,
    remote: SocketAddr,
    mode: Mode,
) -> Result<Connection> {
    let connection = endpoint
        .connect(direct_target(peer, &[remote])?, mode.alpn())
        .await?;
    ensure!(
        connection.remote_id() == peer,
        "Stripe peer identity mismatch"
    );
    Ok(connection)
}

fn lane_hello(group: [u8; 32], lane: usize) -> [u8; 33] {
    let mut hello = [0; 33];
    hello[..32].copy_from_slice(&group);
    hello[32] = lane as u8;
    hello
}

async fn accept_lane(connection: &Connection, expected: [u8; 33]) -> Result<SendStream> {
    let (mut tx, mut rx) = connection.accept_bi().await?;
    let mut hello = [0; 33];
    rx.read_exact(&mut hello).await?;
    ensure!(hello == expected, "Stripe group/lane mismatch");
    rx.read_to_end(0).await?;
    tx.write_all(&hello).await?;
    Ok(tx)
}
async fn open_lane(connection: &Connection, hello: [u8; 33]) -> Result<RecvStream> {
    let (mut tx, mut rx) = connection.open_bi().await?;
    tx.write_all(&hello).await?;
    tx.finish()?;
    let mut echoed = [0; 33];
    rx.read_exact(&mut echoed).await?;
    ensure!(echoed == hello, "Stripe lane confirmation mismatch");
    Ok(rx)
}

fn record_header(sequence: u32, bytes: usize) -> [u8; 8] {
    let mut header = [0; 8];
    header[..4].copy_from_slice(&sequence.to_be_bytes());
    header[4..].copy_from_slice(&(bytes as u32).to_be_bytes());
    header
}
fn piece_header(sequence: u32, total: usize, lane: u8, length: usize) -> [u8; 13] {
    let mut header = [0; 13];
    header[..8].copy_from_slice(&record_header(sequence, total));
    header[8] = lane;
    header[9..].copy_from_slice(&(length as u32).to_be_bytes());
    header
}

async fn write_piece(
    tx: &mut SendStream,
    sequence: u32,
    total: usize,
    lane: u8,
    data: &[u8],
    fault: Fault,
) -> Result<()> {
    let sequence = if fault.wrong_record() {
        sequence + 1
    } else {
        sequence
    };
    tx.write_all(&piece_header(sequence, total, lane, data.len()))
        .await?;
    if fault.truncated() {
        tx.write_all(&data[..data.len() / 2]).await?;
        tx.finish()?;
    } else if fault.corrupt() {
        let (last, prefix) = data.split_last().context("Missing fixture byte")?;
        tx.write_all(prefix).await?;
        tx.write_all(&[last ^ 1]).await?;
    } else {
        tx.write_all(data).await?;
    }
    Ok(())
}

async fn read_piece(
    rx: &mut RecvStream,
    sequence: u32,
    total: usize,
    lane: u8,
    destination: &mut [u8],
) -> Result<()> {
    let mut header = [0; 13];
    rx.read_exact(&mut header).await?;
    ensure!(
        header == piece_header(sequence, total, lane, destination.len()),
        "Invalid stripe sequence, lane or extent"
    );
    // The approved layout determines both the allocation and the exact
    // destination slice. A received length never determines allocation.
    rx.read_exact(destination).await?;
    Ok(())
}

fn byte(sequence: u32, index: usize) -> u8 {
    let i = index as u32;
    (i.wrapping_mul(31) ^ (i >> 7) ^ sequence.wrapping_mul(131) ^ (sequence >> 8)) as u8
}

async fn sender(
    endpoint: &Endpoint,
    peer: EndpointId,
    config: Config,
    fault: Fault,
    acknowledged: &AtomicUsize,
) -> Result<Summary> {
    let first = timeout(STARTUP, accept(endpoint, peer))
        .await
        .context("Stripe host primary accept deadline")?
        .context("Stripe host primary authentication")?;
    let (mut control_tx, mut control_rx) = timeout(IO, first.accept_bi())
        .await
        .context("Stripe host control stream deadline")??;
    control_tx.set_priority(1)?;
    let mut hello = [0; HELLO_BYTES];
    timeout(IO, control_rx.read_exact(&mut hello))
        .await
        .context("Stripe host profile deadline")??;
    let group: [u8; 32] = hello[11..].try_into()?;
    ensure!(
        group != [0; 32] && hello == config.hello(group),
        "Stripe profile mismatch"
    );
    timeout(IO, control_tx.write_all(&hello))
        .await
        .context("Stripe profile send deadline")??;
    let mut lane0 = timeout(IO, accept_lane(&first, lane_hello(group, 0)))
        .await
        .context("Stripe host primary lane deadline")??;
    let mut second = None;
    let mut lane1 = None;
    if config.mode != Mode::Single {
        if config.mode.connections() {
            let connection = timeout(IO, accept(endpoint, peer))
                .await
                .context("Stripe host secondary accept deadline")?
                .context("Stripe host secondary authentication")?;
            ensure!(
                connection.stable_id() != first.stable_id(),
                "Expected distinct QUIC connection"
            );
            second = Some(connection);
        }
        lane1 = Some(
            timeout(
                IO,
                accept_lane(second.as_ref().unwrap_or(&first), lane_hello(group, 1)),
            )
            .await
            .context("Stripe host secondary lane deadline")??,
        );
    }
    let connections = 1 + usize::from(second.is_some());
    let started = Instant::now();
    if config.mode.window() {
        let metrics = window_wire::send(
            repair::Lanes {
                control_tx,
                control_rx,
                primary: lane0,
                secondary: lane1,
                #[cfg(test)]
                primary_connection: first.clone(),
                secondary_connection: second.context("Window requires a separate connection")?,
            },
            &first,
            config,
            fault,
            acknowledged,
        )
        .await?;
        return Ok(Summary::new(config, started, connections).with_window(metrics));
    }
    if config.mode.repair() {
        let recovery = repair::send(
            repair::Lanes {
                control_tx,
                control_rx,
                primary: lane0,
                secondary: lane1,
                #[cfg(test)]
                primary_connection: first.clone(),
                secondary_connection: second.context("Repair requires a separate connection")?,
            },
            config,
            fault,
            acknowledged,
        )
        .await?;
        return Ok(Summary::new(config, started, connections).with_recovery(recovery));
    }
    let mut payload = vec![0; config.bytes];
    for sequence in 1..=u32::from(config.records) {
        for (i, value) in payload.iter_mut().enumerate() {
            *value = byte(sequence, i);
        }
        let (left, right) = payload.split_at(config.split());
        let current_fault = if sequence == 1 { fault } else { Fault::None };
        timeout(IO, async {
            control_tx
                .write_all(&record_header(sequence, config.bytes))
                .await?;
            if let Some(lane1) = lane1.as_mut() {
                tokio::try_join!(
                    write_piece(&mut lane0, sequence, config.bytes, 0, left, Fault::None),
                    write_piece(lane1, sequence, config.bytes, 1, right, current_fault),
                )?;
            } else {
                write_piece(&mut lane0, sequence, config.bytes, 0, left, current_fault).await?;
            }
            let mut receipt = [0; 4];
            control_rx.read_exact(&mut receipt).await?;
            ensure!(
                receipt == sequence.to_be_bytes(),
                "Unexpected complete-record ACK"
            );
            acknowledged.fetch_add(1, Ordering::Release);
            Ok::<(), anyhow::Error>(())
        })
        .await
        .context("Stripe send/receipt deadline")??;
    }
    timeout(IO, async {
        lane0.finish()?;
        if let Some(lane1) = lane1.as_mut() {
            lane1.finish()?;
        }
        let end = u32::from(config.records) + 1;
        control_tx.write_all(&record_header(end, 0)).await?;
        let mut receipt = [0; 4];
        control_rx.read_exact(&mut receipt).await?;
        ensure!(receipt == end.to_be_bytes(), "Missing complete-session ACK");
        control_rx.read_to_end(0).await?;
        control_tx.finish()?;
        // Wait for QUIC acknowledgment of the final FIN, not a sleep.
        ensure!(
            control_tx.stopped().await?.is_none(),
            "Control stream reset"
        );
        Ok::<(), anyhow::Error>(())
    })
    .await
    .context("Stripe sender close deadline")??;
    Ok(Summary::new(config, started, connections))
}

async fn receiver(
    endpoint: &Endpoint,
    peer: EndpointId,
    remote: SocketAddr,
    config: Config,
    fault: Fault,
    wrong_endpoint: Option<&Endpoint>,
    published: &AtomicUsize,
) -> Result<Summary> {
    let first = timeout(STARTUP, connect(endpoint, peer, remote, config.mode))
        .await
        .context("Stripe viewer primary connect deadline")?
        .context("Stripe viewer primary authentication")?;
    let (mut control_tx, mut control_rx) = timeout(IO, first.open_bi())
        .await
        .context("Stripe viewer control stream deadline")??;
    control_tx.set_priority(1)?;
    let group = *SecretKey::generate().public().as_bytes();
    let hello = config.hello(group);
    timeout(IO, control_tx.write_all(&hello))
        .await
        .context("Stripe profile send deadline")??;
    let mut echoed = [0; HELLO_BYTES];
    timeout(IO, control_rx.read_exact(&mut echoed))
        .await
        .context("Stripe viewer profile confirmation deadline")??;
    ensure!(echoed == hello, "Stripe profile confirmation mismatch");
    let mut lane0 = timeout(IO, open_lane(&first, lane_hello(group, 0)))
        .await
        .context("Stripe viewer primary lane deadline")??;
    let mut second = None;
    let mut lane1 = None;
    if config.mode != Mode::Single {
        if config.mode.connections() {
            let connection = timeout(
                IO,
                connect(
                    wrong_endpoint.unwrap_or(endpoint),
                    peer,
                    remote,
                    config.mode,
                ),
            )
            .await
            .context("Stripe viewer secondary connect deadline")?
            .context("Stripe viewer secondary authentication")?;
            ensure!(
                connection.stable_id() != first.stable_id(),
                "Expected distinct QUIC connection"
            );
            second = Some(connection);
        }
        let mut expected = lane_hello(group, 1);
        if fault.wrong_group() {
            expected[0] ^= 1;
        }
        lane1 = Some(
            timeout(IO, open_lane(second.as_ref().unwrap_or(&first), expected))
                .await
                .context("Stripe viewer secondary lane deadline")??,
        );
    }
    let connections = 1 + usize::from(second.is_some());
    let started = Instant::now();
    if config.mode.window() {
        let metrics = window_wire::receive(
            repair::Lanes {
                control_tx,
                control_rx,
                primary: lane0,
                secondary: lane1,
                #[cfg(test)]
                primary_connection: first.clone(),
                secondary_connection: second.context("Window requires a separate connection")?,
            },
            &first,
            config,
            #[cfg(test)]
            fault,
            published,
        )
        .await?;
        return Ok(Summary::new(config, started, connections).with_window(metrics));
    }
    if config.mode.repair() {
        let recovery = repair::receive(
            repair::Lanes {
                control_tx,
                control_rx,
                primary: lane0,
                secondary: lane1,
                #[cfg(test)]
                primary_connection: first.clone(),
                secondary_connection: second.context("Repair requires a separate connection")?,
            },
            config,
            #[cfg(test)]
            fault,
            published,
        )
        .await?;
        return Ok(Summary::new(config, started, connections).with_recovery(recovery));
    }
    let mut payload = vec![0; config.bytes];
    for sequence in 1..=u32::from(config.records) {
        timeout(IO, async {
            let mut header = [0; 8];
            control_rx.read_exact(&mut header).await?;
            ensure!(
                header == record_header(sequence, config.bytes),
                "Unexpected stripe record"
            );
            let (left, right) = payload.split_at_mut(config.split());
            if let Some(lane1) = lane1.as_mut() {
                tokio::try_join!(
                    read_piece(&mut lane0, sequence, config.bytes, 0, left),
                    read_piece(lane1, sequence, config.bytes, 1, right),
                )?;
            } else {
                read_piece(&mut lane0, sequence, config.bytes, 0, left).await?;
            }
            // This is the only commit point. No partial canvas is exposed,
            // no ACK for a fragment, no next-record credit before this point.
            ensure!(
                payload
                    .iter()
                    .enumerate()
                    .all(|(i, &b)| b == byte(sequence, i)),
                "Reconstructed bytes differ"
            );
            published.fetch_add(1, Ordering::Release);
            control_tx.write_all(&sequence.to_be_bytes()).await?;
            Ok::<(), anyhow::Error>(())
        })
        .await
        .context("Stripe receive/reassembly deadline")??;
    }
    timeout(IO, async {
        let end = u32::from(config.records) + 1;
        let mut header = [0; 8];
        control_rx.read_exact(&mut header).await?;
        ensure!(header == record_header(end, 0), "Invalid stripe end");
        lane0.read_to_end(0).await?;
        if let Some(lane1) = lane1.as_mut() {
            lane1.read_to_end(0).await?;
        }
        control_tx.write_all(&end.to_be_bytes()).await?;
        control_tx.finish()?;
        control_rx.read_to_end(0).await?;
        Ok::<(), anyhow::Error>(())
    })
    .await
    .context("Stripe receiver close deadline")??;
    Ok(Summary::new(config, started, connections))
}

fn loopback_address(endpoint: &Endpoint) -> Result<SocketAddr> {
    let address = endpoint
        .bound_sockets()
        .into_iter()
        .find(SocketAddr::is_ipv4)
        .context("Missing fixture socket")?;
    ensure!(address.ip().is_loopback(), "Fixture must bind loopback");
    Ok(address)
}

async fn loopback(
    config: Config,
    fault: Fault,
    published: &AtomicUsize,
    acknowledged: &AtomicUsize,
) -> Result<(Summary, Summary)> {
    let host = bind_for_protocol(
        SecretKey::generate(),
        "127.0.0.1:0".parse()?,
        Some(config.mode.alpn()),
    )
    .await?;
    let viewer = bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, None).await?;
    let wrong = {
        #[cfg(test)]
        if fault == Fault::WrongPeer {
            Some(bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, None).await?)
        } else {
            None
        }
        #[cfg(not(test))]
        None
    };
    let remote = loopback_address(&host)?;
    loopback_address(&viewer)?;
    let result = timeout(SESSION, async {
        tokio::try_join!(
            sender(&host, viewer.id(), config, fault, acknowledged),
            receiver(
                &viewer,
                host.id(),
                remote,
                config,
                fault,
                wrong.as_ref(),
                published
            ),
        )
    })
    .await;
    if let Some(wrong) = wrong {
        wrong.close().await;
    }
    viewer.close().await;
    host.close().await;
    result.context("Stripe fixture session deadline")?
}

/// Generated local data only; one credit per logical record, regardless of lanes.
pub async fn run_loopback(config: Config) -> Result<(Summary, Summary)> {
    let published = AtomicUsize::new(0);
    let acknowledged = AtomicUsize::new(0);
    let (sent, received) = loopback(config, Fault::None, &published, &acknowledged).await?;
    ensure!(
        published.load(Ordering::Acquire) == received.records
            && acknowledged.load(Ordering::Acquire) == sent.records
            && sent.records == received.records
            && sent.bytes == received.bytes
            && sent.repaired_records == received.repaired_records
            && sent.repaired_bytes == received.repaired_bytes
            && sent.primary_only_records == received.primary_only_records
            && sent.window_peak_records == received.window_peak_records
            && sent.window_peak_payload_bytes == received.window_peak_payload_bytes
            && sent.window_codec_records == received.window_codec_records,
        "Stripe record/ACK counts differ"
    );
    Ok((sent, received))
}

/// An explicit private-LAN generated fixture, with independently exchanged
/// ephemeral pinned identity. Never accepts public routes or real media.
pub async fn run_lan(
    host: bool,
    secret: SecretKey,
    peer: EndpointId,
    local: SocketAddr,
    remote: SocketAddr,
    config: Config,
) -> Result<Summary> {
    let private = |address: SocketAddr| {
        address.port() != 0 && matches!(address.ip(),std::net::IpAddr::V4(ip) if ip.is_private())
    };
    ensure!(
        private(local) && private(remote) && local != remote && secret.public() != peer,
        "Expected distinct approved private fixture endpoints and identities"
    );
    let endpoint = bind_for_protocol(secret, local, host.then_some(config.mode.alpn()))
        .await
        .context("Stripe private endpoint bind")?;
    // The caller exchanges the host pin only after this marker. All paths
    // and identities were explicitly supplied before binding.
    println!("STRIPE_READY role={}", if host { "HOST" } else { "VIEWER" });
    std::io::Write::flush(&mut std::io::stdout())?;
    let count = AtomicUsize::new(0);
    let result = timeout(SESSION, async {
        if host {
            sender(&endpoint, peer, config, Fault::None, &count).await
        } else {
            receiver(&endpoint, peer, remote, config, Fault::None, None, &count).await
        }
    })
    .await;
    endpoint.close().await;
    let summary = result.context("Private stripe fixture deadline")??;
    ensure!(
        count.load(Ordering::Acquire) == summary.records,
        "Incomplete stripe fixture"
    );
    Ok(summary)
}

#[cfg(test)]
#[path = "striped_fixture_tests.rs"]
mod tests;
