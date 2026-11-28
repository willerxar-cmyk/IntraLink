//! Separate, explicitly enabled software-KVM ALPN. Input is never granted by
//! a video session or a diagnostic probe. The local consumer owns permission.
use std::{net::SocketAddr, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use intralink_core::{
    display_binding::{self, BINDING_BYTES, DisplayBinding},
    display_geometry::{DISPLAY_BYTES, Display},
    input::{
        ALPN, Event, GEOMETRY_ALPN, GEOMETRY_HELLO, GEOMETRY_READY, HELLO, MAX_EVENTS_PER_SECOND,
        MAX_SECONDS, READY, RECORD_BYTES, Record, State,
    },
};
use iroh::{
    Endpoint, EndpointAddr, EndpointId, SecretKey,
    endpoint::{Connection, RecvStream, SendStream},
};
use tokio::{
    sync::{mpsc, oneshot},
    time::{Instant, timeout},
};

use crate::{HANDSHAKE_LIMIT, bind_for_protocol, direct_target};

/// Dedicated app-only normalized canvas protocol, never physical display input.
pub const CANVAS_ALPN: &[u8] = b"intralink/native-canvas/1";
const CANVAS_HELLO: &[u8; 8] = b"ILCANV1\0";
const CANVAS_READY: &[u8; 8] = b"ILCANOK1";
pub const CANVAS_SECONDS: u16 = 60;

const ACCEPT_LIMIT: Duration = Duration::from_secs(120);
const IO_LIMIT: Duration = Duration::from_secs(3);

/// A verified, ordered event awaiting the explicitly authorized local sink.
/// An acknowledgment means local acceptance, never an on-screen guarantee.
pub struct Delivery {
    pub record: Record,
    pub accepted: oneshot::Sender<Result<()>>,
}

pub async fn bind_input(secret: SecretKey, address: SocketAddr) -> Result<Endpoint> {
    bind_for_protocol(secret, address, Some(ALPN)).await
}

pub async fn bind_input_geometry(secret: SecretKey, address: SocketAddr) -> Result<Endpoint> {
    bind_for_protocol(secret, address, Some(GEOMETRY_ALPN)).await
}

pub async fn bind_input_bound(secret: SecretKey, address: SocketAddr) -> Result<Endpoint> {
    bind_for_protocol(secret, address, Some(display_binding::INPUT_ALPN)).await
}

#[derive(Clone, Copy)]
enum Version {
    Legacy,
    Canvas,
    Geometry,
    Bound,
}
impl Version {
    fn wire(self) -> (&'static [u8], &'static [u8; 8], &'static [u8; 8]) {
        match self {
            Self::Legacy => (ALPN, HELLO, READY),
            Self::Canvas => (CANVAS_ALPN, CANVAS_HELLO, CANVAS_READY),
            Self::Geometry => (GEOMETRY_ALPN, GEOMETRY_HELLO, GEOMETRY_READY),
            Self::Bound => (
                display_binding::INPUT_ALPN,
                display_binding::INPUT_HELLO,
                display_binding::INPUT_READY,
            ),
        }
    }
}
#[derive(Clone, Copy)]
enum Metadata {
    Legacy,
    Canvas,
    Geometry(Display),
    Bound(DisplayBinding),
}
impl Metadata {
    fn version(self) -> Version {
        match self {
            Self::Legacy => Version::Legacy,
            Self::Canvas => Version::Canvas,
            Self::Geometry(_) => Version::Geometry,
            Self::Bound(_) => Version::Bound,
        }
    }
}

fn remaining(deadline: Instant) -> Result<Duration> {
    let left = deadline.saturating_duration_since(Instant::now());
    ensure!(!left.is_zero(), "Input session expired");
    Ok(left.min(IO_LIMIT))
}

/// One authenticated controller, one local input approval, one bounded session.
/// The caller must display consent and a visible local stop affordance before
/// calling this function. The receiver must release its held state on all exits.
pub async fn serve_input(
    endpoint: &Endpoint,
    approved: EndpointId,
    seconds: u16,
    sink: mpsc::Sender<Delivery>,
) -> Result<u32> {
    serve(endpoint, approved, seconds, sink, Metadata::Legacy).await
}

/// The host must obtain and approve its current display metadata locally.
/// Authentication is the same pinned QUIC identity, not the metadata itself.
pub async fn serve_input_geometry(
    endpoint: &Endpoint,
    approved: EndpointId,
    seconds: u16,
    sink: mpsc::Sender<Delivery>,
    display: Display,
) -> Result<u32> {
    ensure!(display.encode().is_some(), "Invalid local display geometry");
    serve(
        endpoint,
        approved,
        seconds,
        sink,
        Metadata::Geometry(display),
    )
    .await
}

/// Accept one pinned app-canvas session over an admitted direct path.
pub async fn serve_native_canvas(
    endpoint: &Endpoint,
    approved: EndpointId,
    sink: mpsc::Sender<Delivery>,
) -> Result<u32> {
    use crate::online::{NativeAppScopes, dispatch_native_app};
    let (mut lanes, routing) = dispatch_native_app(
        endpoint.clone(),
        approved,
        NativeAppScopes {
            screen: false,
            canvas: true,
        },
    );
    let canvas = lanes.canvas.take().context("Missing canvas scope")?;
    let ((), count) = tokio::try_join!(routing, async {
        serve_native_canvas_connection(canvas.await?, approved, sink).await
    })?;
    Ok(count)
}

/// A consumed app-canvas scope from the native router. Never accept an
/// unguarded relay connection or infer permission from screen metadata.
pub async fn serve_native_canvas_connection(
    routed: crate::online::RoutedConnection,
    approved: EndpointId,
    sink: mpsc::Sender<Delivery>,
) -> Result<u32> {
    let (connection, admission) = routed.into_parts();
    if admission.is_none() || connection.alpn() != CANVAS_ALPN {
        connection.close(1u32.into(), b"native canvas scope required");
        bail!("Native canvas requires a direct admitted canvas connection");
    }
    serve_connection(
        (connection, admission),
        approved,
        CANVAS_SECONDS,
        sink,
        Metadata::Canvas,
    )
    .await
}

pub async fn serve_input_bound(
    endpoint: &Endpoint,
    approved: EndpointId,
    seconds: u16,
    sink: mpsc::Sender<Delivery>,
    binding: DisplayBinding,
) -> Result<u32> {
    serve(endpoint, approved, seconds, sink, Metadata::Bound(binding)).await
}

async fn serve(
    endpoint: &Endpoint,
    approved: EndpointId,
    seconds: u16,
    sink: mpsc::Sender<Delivery>,
    metadata: Metadata,
) -> Result<u32> {
    ensure!(
        (1..=MAX_SECONDS).contains(&seconds),
        "Invalid input session duration"
    );
    let incoming = timeout(ACCEPT_LIMIT, endpoint.accept())
        .await?
        .context("Input listener closed")?;
    let connection = timeout(HANDSHAKE_LIMIT, async { incoming.await }).await??;
    serve_connection((connection, None), approved, seconds, sink, metadata).await
}
pub async fn serve_bound_connection(
    connection: crate::online::RoutedConnection,
    approved: EndpointId,
    seconds: u16,
    sink: mpsc::Sender<Delivery>,
    binding: DisplayBinding,
) -> Result<u32> {
    serve_connection(
        connection.into_parts(),
        approved,
        seconds,
        sink,
        Metadata::Bound(binding),
    )
    .await
}
async fn serve_connection(
    routed: (Connection, Option<crate::native_peer::DirectAdmission>),
    approved: EndpointId,
    seconds: u16,
    sink: mpsc::Sender<Delivery>,
    metadata: Metadata,
) -> Result<u32> {
    let (connection, admission) = routed;
    struct Guard<'a>(&'a Connection);
    impl Drop for Guard<'_> {
        fn drop(&mut self) {
            self.0.close(0u32.into(), b"input lane closed");
        }
    }
    let _guard = Guard(&connection);
    ensure!(
        (1..=MAX_SECONDS).contains(&seconds),
        "Invalid input duration"
    );
    if connection.remote_id() != approved {
        connection.close(1u32.into(), b"input peer not approved");
        bail!("Input peer not approved");
    }
    let result = async {
        ensure!(
            connection.alpn() == metadata.version().wire().0,
            "Unexpected input ALPN"
        );
        receive(&connection, admission.as_ref(), seconds, sink, metadata).await
    }
    .await;
    if result.is_err() {
        connection.close(2u32.into(), b"input session stopped");
    }
    result
}

async fn receive(
    connection: &Connection,
    admission: Option<&crate::native_peer::DirectAdmission>,
    seconds: u16,
    sink: mpsc::Sender<Delivery>,
    metadata: Metadata,
) -> Result<u32> {
    crate::native_peer::check(admission, connection)?;
    let (mut tx, mut rx) = timeout(IO_LIMIT, connection.accept_bi()).await??;
    timeout(IO_LIMIT, async {
        let mut hello = [0; HELLO.len()];
        rx.read_exact(&mut hello).await?;
        crate::native_peer::check(admission, connection)?;
        let (_, expected, ready) = metadata.version().wire();
        ensure!(&hello == expected, "Invalid input handshake");
        tx.write_all(ready).await?;
        tx.write_all(&seconds.to_be_bytes()).await?;
        match metadata {
            Metadata::Legacy | Metadata::Canvas => {}
            Metadata::Geometry(display) => {
                tx.write_all(&display.encode().context("Invalid display geometry")?)
                    .await?
            }
            Metadata::Bound(binding) => {
                let bytes = binding.encode();
                tx.write_all(&bytes).await?;
                let mut echoed = [0; BINDING_BYTES];
                rx.read_exact(&mut echoed).await?;
                ensure!(
                    echoed == bytes,
                    "Input display binding confirmation mismatch"
                );
            }
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    let deadline = Instant::now() + Duration::from_secs(u64::from(seconds));
    let mut state = State::default();
    let mut count = 0;
    let mut rate_start = Instant::now();
    let mut rate_count = 0u32;
    loop {
        let mut bytes = [0; RECORD_BYTES];
        timeout(remaining(deadline)?, rx.read_exact(&mut bytes))
            .await
            .context("Input idle/session deadline exceeded")??;
        crate::native_peer::check(admission, connection)?;
        let record = Record::decode(bytes)?;
        state.validate(record)?;
        if rate_start.elapsed() >= Duration::from_secs(1) {
            rate_start = Instant::now();
            rate_count = 0;
        }
        rate_count += 1;
        ensure!(
            rate_count <= MAX_EVENTS_PER_SECOND,
            "Input event rate exceeded"
        );
        // One outstanding event only; no remote-controlled queue, resource
        // expansion, or acknowledgment before the local sink accepts it.
        let (accepted, result) = oneshot::channel();
        // A lost controller cancels the acceptance handle immediately rather
        // than leaving the native sink with an apparently live stale event.
        // Bound the complete delivery/acceptance/ACK phase, not each substep.
        timeout(remaining(deadline)?, async {
            tokio::select! {
                biased;
                _ = connection.closed() => bail!("Controller disconnected during input acceptance"),
                result = async {
                    crate::native_peer::check(admission, connection)?;
                    sink.send(Delivery { record, accepted }).await
                        .map_err(|_| anyhow::anyhow!("Local input sink closed"))?;
                    result.await.context("Local input acceptance dropped")?
                        .context("Local input rejected")?;
                    crate::native_peer::check(admission, connection)?;
                    state.commit(record)?;
                    tx.write_all(&record.sequence.to_be_bytes()).await?;
                    Ok::<(), anyhow::Error>(())
                } => result,
            }
        })
        .await
        .context("Input delivery/acceptance deadline exceeded")??;
        count += 1;
        if record.event == Event::End {
            tx.finish()?;
            let _ = timeout(IO_LIMIT, connection.closed()).await;
            return Ok(count);
        }
    }
}

/// A pending wire command is not retryable. Dropping its future, including
/// external cancellation, fences the lane and closes the transport promptly.
struct PendingSend<'a> {
    connection: &'a Connection,
    admission: Option<&'a crate::native_peer::DirectAdmission>,
    complete: bool,
}

impl Drop for PendingSend<'_> {
    fn drop(&mut self) {
        if !self.complete {
            if let Some(admission) = self.admission {
                admission.invalidate();
            }
            self.connection
                .close(2u32.into(), b"input command unconfirmed");
        }
    }
}

pub struct InputConnection {
    connection: Connection,
    tx: SendStream,
    rx: RecvStream,
    state: State,
    deadline: Instant,
    closed: bool,
    admission: Option<crate::native_peer::DirectAdmission>,
    display: Option<Display>,
    binding: Option<DisplayBinding>,
}

impl InputConnection {
    pub async fn connect(
        endpoint: &Endpoint,
        expected: EndpointId,
        candidates: &[SocketAddr],
    ) -> Result<Self> {
        Self::connect_mode(endpoint, expected, candidates, Version::Legacy).await
    }

    pub async fn connect_geometry(
        endpoint: &Endpoint,
        expected: EndpointId,
        candidates: &[SocketAddr],
    ) -> Result<Self> {
        Self::connect_mode(endpoint, expected, candidates, Version::Geometry).await
    }

    pub async fn connect_bound(
        endpoint: &Endpoint,
        expected: EndpointId,
        candidates: &[SocketAddr],
    ) -> Result<Self> {
        Self::connect_mode(endpoint, expected, candidates, Version::Bound).await
    }

    async fn connect_mode(
        endpoint: &Endpoint,
        expected: EndpointId,
        candidates: &[SocketAddr],
        version: Version,
    ) -> Result<Self> {
        Self::connect_target(
            endpoint,
            expected,
            direct_target(expected, candidates)?,
            version,
            false,
        )
        .await
    }

    pub async fn connect_bound_online(
        endpoint: &Endpoint,
        expected: EndpointId,
        relay: &crate::online::RelayRoute,
    ) -> Result<Self> {
        Self::connect_target(
            endpoint,
            expected,
            relay.target(expected),
            Version::Bound,
            relay.is_native(),
        )
        .await
    }

    /// A distinct, direct-only app canvas; no physical display metadata.
    pub async fn connect_native_canvas(
        endpoint: &Endpoint,
        expected: EndpointId,
        relay: &crate::online::RelayRoute,
    ) -> Result<Self> {
        ensure!(
            relay.is_native(),
            "Canvas requires an explicit native route"
        );
        Self::connect_target(
            endpoint,
            expected,
            relay.target(expected),
            Version::Canvas,
            true,
        )
        .await
    }

    /// Explicit generated-data fixture only; direct admission remains mandatory.
    #[cfg(feature = "lan-fixture")]
    pub async fn connect_native_canvas_fixture(
        endpoint: &Endpoint,
        expected: EndpointId,
        address: SocketAddr,
    ) -> Result<Self> {
        ensure!(
            matches!(address.ip(), std::net::IpAddr::V4(ip) if ip.is_private() || ip.is_loopback()),
            "Fixture requires private IPv4 or loopback"
        );
        let target = EndpointAddr::new(expected).with_ip_addr(address);
        Self::connect_target(endpoint, expected, target, Version::Canvas, true).await
    }

    async fn connect_target(
        endpoint: &Endpoint,
        expected: EndpointId,
        target: EndpointAddr,
        version: Version,
        native: bool,
    ) -> Result<Self> {
        ensure!(target.id == expected, "Input target identity mismatch");
        ensure!(
            !matches!(version, Version::Canvas) || native,
            "Canvas requires direct admission"
        );
        let (alpn, hello, ready) = version.wire();
        let connection = timeout(HANDSHAKE_LIMIT, endpoint.connect(target, alpn)).await??;
        ensure!(
            connection.remote_id() == expected,
            "Input host identity mismatch"
        );
        let admission = if native {
            match crate::native_peer::admit(&connection).await {
                Ok(admission) => Some(admission),
                Err(error) => {
                    connection.close(2u32.into(), b"direct input unavailable");
                    return Err(error);
                }
            }
        } else {
            None
        };
        let handshake = timeout(IO_LIMIT, async {
            crate::native_peer::check(admission.as_ref(), &connection)?;
            let (mut tx, mut rx) = connection.open_bi().await?;
            tx.write_all(hello).await?;
            let mut response = [0; READY.len()];
            rx.read_exact(&mut response).await?;
            ensure!(&response == ready, "Invalid input acceptance");
            let mut seconds = [0; 2];
            rx.read_exact(&mut seconds).await?;
            let seconds = u16::from_be_bytes(seconds);
            ensure!(
                !matches!(version, Version::Canvas) || seconds == CANVAS_SECONDS,
                "Invalid app canvas duration"
            );
            ensure!(
                (1..=MAX_SECONDS).contains(&seconds),
                "Invalid host input duration"
            );
            let (display, binding) = match version {
                Version::Legacy | Version::Canvas => (None, None),
                Version::Geometry => {
                    let mut bytes = [0; DISPLAY_BYTES];
                    rx.read_exact(&mut bytes).await?;
                    (
                        Some(
                            Display::decode(&bytes)
                                .context("Invalid authenticated display geometry")?,
                        ),
                        None,
                    )
                }
                Version::Bound => {
                    let mut bytes = [0; BINDING_BYTES];
                    rx.read_exact(&mut bytes).await?;
                    let binding = DisplayBinding::decode(&bytes)
                        .context("Invalid authenticated input display binding")?;
                    tx.write_all(&bytes).await?;
                    (Some(binding.display()), Some(binding))
                }
            };
            crate::native_peer::check(admission.as_ref(), &connection)?;
            Ok::<_, anyhow::Error>((tx, rx, seconds, display, binding))
        })
        .await;
        let (tx, rx, seconds, display, binding) = match handshake {
            Ok(Ok(result)) => result,
            Ok(Err(error)) => {
                connection.close(2u32.into(), b"input handshake failed");
                return Err(error);
            }
            Err(error) => {
                connection.close(2u32.into(), b"input handshake timed out");
                return Err(error.into());
            }
        };
        Ok(Self {
            connection,
            tx,
            rx,
            state: State::default(),
            deadline: Instant::now() + Duration::from_secs(u64::from(seconds)),
            closed: false,
            admission,
            display,
            binding,
        })
    }

    /// Session-scoped metadata from the pinned host; not a reusable grant.
    pub fn display(&self) -> Option<Display> {
        self.display
    }

    pub fn binding(&self) -> Option<DisplayBinding> {
        self.binding
    }

    /// Locally acknowledged ownership only. A failed or canceled send
    /// permanently fences this controller; it cannot report active again.
    pub fn active(&self) -> bool {
        !self.closed && self.state.active()
    }

    /// A canceled future may leave bytes in flight. The pending send guard
    /// closes the connection; an unconfirmed event can never be retried.
    pub async fn send(&mut self, event: Event) -> Result<()> {
        self.send_with_budget(event, IO_LIMIT).await
    }

    /// Limit a caller's remaining local event budget without changing the
    /// negotiated input/1 protocol. A failed acceptance is never retried.
    pub async fn send_with_budget(&mut self, event: Event, budget: Duration) -> Result<()> {
        ensure!(!self.closed, "Input connection closed");
        ensure!(!budget.is_zero(), "Input send budget expired");
        if let Err(error) = crate::native_peer::check(self.admission.as_ref(), &self.connection) {
            self.closed = true;
            return Err(error);
        }
        let record = self.state.next_record(event)?;
        let bytes = record.encode()?;
        let limit = remaining(self.deadline)?.min(budget);
        self.closed = true;
        let mut pending = PendingSend {
            connection: &self.connection,
            admission: self.admission.as_ref(),
            complete: false,
        };
        let result = timeout(limit, async {
            self.tx.write_all(&bytes).await?;
            let mut acknowledgment = [0; 4];
            self.rx.read_exact(&mut acknowledgment).await?;
            ensure!(
                u32::from_be_bytes(acknowledgment) == record.sequence,
                "Input acknowledgment mismatch"
            );
            Ok::<(), anyhow::Error>(())
        })
        .await;
        match result {
            Ok(Ok(())) => {
                if event != Event::End {
                    crate::native_peer::check(self.admission.as_ref(), &self.connection)?;
                }
                self.state.commit(record)?;
                if event == Event::End {
                    self.tx.finish()?;
                    self.connection.close(0u32.into(), b"input completed");
                } else {
                    self.closed = false;
                }
                pending.complete = true;
                Ok(())
            }
            Ok(Err(error)) => Err(error),
            Err(error) => Err(error.into()),
        }
    }
}

impl Drop for InputConnection {
    fn drop(&mut self) {
        self.connection
            .close(0u32.into(), b"input controller stopped");
    }
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "input_native_app_tests.rs"]
mod native_app_tests;
