//! Explicit owner-selected relay bootstrap and bound v13/input/3 transport.
//! Relay-only remains default. Explicit native peer mode enables UDP path
//! negotiation with the same pinned identity and independently approved scopes.
use crate::HANDSHAKE_LIMIT;
use anyhow::{Context, Result, ensure};
use intralink_core::display_binding::{INPUT_ALPN, VIEW_ALPN};
use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl, SecretKey,
    endpoint::{Connection, presets},
};
use std::{fmt, str::FromStr, time::Duration};
use tokio::{
    sync::oneshot,
    time::{Instant, timeout},
};

const REGISTRATION: Duration = Duration::from_secs(20);
const ACCEPT: Duration = Duration::from_secs(120);
const ATTEMPTS: usize = 8;

/// A single explicit HTTPS relay origin, no credentials or URL parameters.
/// Identifies a route, not a trusted peer or permission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelayRoute {
    origin: RelayUrl,
    native: bool,
}
impl FromStr for RelayRoute {
    type Err = anyhow::Error;
    fn from_str(value: &str) -> Result<Self> {
        ensure!(
            value.len() <= 512
                && value.is_ascii()
                && !value.bytes().any(|b| b.is_ascii_whitespace()),
            "Invalid relay origin"
        );
        let url: RelayUrl = value
            .parse()
            .map_err(|_| anyhow::anyhow!("Invalid relay origin"))?;
        ensure!(
            url.scheme() == "https"
                && url.host_str().is_some()
                && url.username().is_empty()
                && url.password().is_none()
                && url.path() == "/"
                && url.query().is_none()
                && url.fragment().is_none(),
            "Use an explicit HTTPS relay origin without credentials, path or query"
        );
        Ok(Self {
            origin: url,
            native: false,
        })
    }
}
impl fmt::Display for RelayRoute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.origin.fmt(f)
    }
}
impl RelayRoute {
    /// Use only this explicit origin for bootstrap, then require a selected
    /// direct IP path before opening either application stream.
    pub fn native_peer(mut self) -> Self {
        self.native = true;
        self
    }
    pub fn is_native(&self) -> bool {
        self.native
    }
    pub(crate) fn target(&self, peer: EndpointId) -> EndpointAddr {
        EndpointAddr::new(peer).with_relay_url(self.origin.clone())
    }
    pub async fn bind(&self, secret: SecretKey, scopes: Scopes) -> Result<Endpoint> {
        self.bind_with_ca(secret, scopes, None).await
    }

    // Test-only callers can supply a disposable private lab CA. Production
    // always uses the default trusted TLS verifier; never skip verification.
    pub(crate) async fn bind_with_ca(
        &self,
        secret: SecretKey,
        scopes: Scopes,
        ca: Option<iroh::tls::CaTlsConfig>,
    ) -> Result<Endpoint> {
        self.bind_alpns(secret, scopes.alpns(), ca).await
    }

    // This separate registration exposes only the fixed diagnostic ALPN.
    pub(crate) async fn bind_native_probe(
        &self,
        secret: SecretKey,
        receive: bool,
        ca: Option<iroh::tls::CaTlsConfig>,
    ) -> Result<Endpoint> {
        ensure!(
            self.is_native(),
            "Native probe requires an explicit native route"
        );
        let alpns = receive
            .then(|| crate::native_probe::ALPN.to_vec())
            .into_iter()
            .collect();
        self.bind_alpns(secret, alpns, ca).await
    }

    /// Explicit app-canvas endpoint; never register physical input or video.
    pub async fn bind_native_canvas(&self, secret: SecretKey, receive: bool) -> Result<Endpoint> {
        self.bind_native_canvas_with_ca(secret, receive, None).await
    }

    pub(crate) async fn bind_native_canvas_with_ca(
        &self,
        secret: SecretKey,
        receive: bool,
        ca: Option<iroh::tls::CaTlsConfig>,
    ) -> Result<Endpoint> {
        self.bind_native_app_with_ca(
            secret,
            NativeAppScopes {
                screen: false,
                canvas: receive,
            },
            ca,
        )
        .await
    }

    /// Register only explicitly approved read-only screen and app canvas
    /// capabilities. Physical input is deliberately not part of this API.
    pub async fn bind_native_app(
        &self,
        secret: SecretKey,
        scopes: NativeAppScopes,
    ) -> Result<Endpoint> {
        self.bind_native_app_with_ca(secret, scopes, None).await
    }

    pub(crate) async fn bind_native_app_with_ca(
        &self,
        secret: SecretKey,
        scopes: NativeAppScopes,
        ca: Option<iroh::tls::CaTlsConfig>,
    ) -> Result<Endpoint> {
        ensure!(
            self.is_native(),
            "App capabilities require an explicit native route"
        );
        self.bind_alpns(secret, scopes.alpns(), ca).await
    }

    #[cfg(feature = "wan-v15-fixture")]
    pub(crate) async fn bind_native_v15_fixture(
        &self,
        secret: SecretKey,
        receive: bool,
        observed: bool,
    ) -> Result<Endpoint> {
        ensure!(
            self.is_native(),
            "Generated WAN v15 requires direct admission"
        );
        let alpn = if observed {
            crate::recovery_v15::wan::OBSERVED_ALPN
        } else {
            crate::recovery_v15::wan::ALPN
        };
        let alpns = receive.then(|| alpn.to_vec()).into_iter().collect();
        self.bind_alpns(secret, alpns, None).await
    }

    async fn bind_alpns(
        &self,
        secret: SecretKey,
        alpns: Vec<Vec<u8>>,
        ca: Option<iroh::tls::CaTlsConfig>,
    ) -> Result<Endpoint> {
        let mut builder = Endpoint::builder(presets::Minimal)
            .clear_ip_transports()
            .clear_address_lookup()
            .clear_relay_transports()
            .relay_mode(RelayMode::custom([self.origin.clone()]))
            .secret_key(secret)
            .alpns(alpns);
        if self.native {
            use iroh::endpoint::BindOpts;
            // These ephemeral UDP sockets exist only after explicit local
            // route/capability review. No system VPN or privileged operation.
            builder = builder
                .bind_addr_with_opts("0.0.0.0:0", BindOpts::default().set_is_required(false))?
                .bind_addr_with_opts("[::]:0", BindOpts::default().set_is_required(false))?;
        }
        if let Some(ca) = ca {
            builder = builder.ca_tls_config(ca);
        }
        let endpoint = builder.bind().await?;
        // The caller may keep its visible approval surface responsive while
        // this registration is pending. No IP socket or alternate relay.
        if let Err(error) = async {
            ensure!(
                endpoint.bound_sockets().is_empty() != self.native,
                "Unexpected IP transport availability for selected online mode"
            );
            timeout(REGISTRATION, endpoint.online())
                .await
                .context("Relay registration timed out")?;
            ensure!(
                endpoint.addr().relay_urls().any(|r| r == &self.origin),
                "Selected relay not registered"
            );
            Ok::<(), anyhow::Error>(())
        }
        .await
        {
            endpoint.close().await;
            return Err(error);
        }
        Ok(endpoint)
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Scopes {
    pub screen: bool,
    pub input: bool,
}
impl Scopes {
    fn alpns(self) -> Vec<Vec<u8>> {
        [(self.screen, VIEW_ALPN), (self.input, INPUT_ALPN)]
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, alpn)| alpn.to_vec())
            .collect()
    }
}

/// App-specific native capabilities; intentionally cannot register input/3.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct NativeAppScopes {
    pub screen: bool,
    pub canvas: bool,
}
impl NativeAppScopes {
    pub(crate) fn alpns(self) -> Vec<Vec<u8>> {
        [
            (self.screen, VIEW_ALPN),
            (self.canvas, crate::input::CANVAS_ALPN),
        ]
        .into_iter()
        .filter(|(enabled, _)| *enabled)
        .map(|(_, alpn)| alpn.to_vec())
        .collect()
    }
}

/// Direct private route for a shared bound listener. Existing distinct-port
/// LAN listeners are unchanged. This is never chosen as an online fallback.
#[cfg(feature = "lan-fixture")]
pub async fn bind_fixture_lan(
    secret: SecretKey,
    address: std::net::SocketAddr,
    scopes: Scopes,
) -> Result<Endpoint> {
    ensure!(
        matches!(address.ip(),std::net::IpAddr::V4(ip) if ip.is_private()||ip.is_loopback()),
        "Fixture requires private IPv4 or loopback"
    );
    Ok(Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .clear_relay_transports()
        .clear_address_lookup()
        .clear_ip_transports()
        .secret_key(secret)
        .alpns(scopes.alpns())
        .bind_addr(address)?
        .bind()
        .await?)
}

/// Opt-in real local QUIC fixture, without a rendezvous or OS input.
#[cfg(feature = "lan-fixture")]
pub async fn bind_fixture_native_app(
    secret: SecretKey,
    address: std::net::SocketAddr,
    scopes: NativeAppScopes,
) -> Result<Endpoint> {
    ensure!(
        matches!(address.ip(), std::net::IpAddr::V4(ip) if ip.is_private() || ip.is_loopback()),
        "Fixture requires private IPv4 or loopback"
    );
    Ok(Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .clear_relay_transports()
        .clear_address_lookup()
        .clear_ip_transports()
        .secret_key(secret)
        .alpns(scopes.alpns())
        .bind_addr(address)?
        .bind()
        .await?)
}

/// Bind one explicit overlay socket. The app verifies Tailscale state,
/// paired identity and independent local approval before calling this.
pub async fn bind_tailnet(
    secret: SecretKey,
    address: std::net::SocketAddrV4,
    scopes: Scopes,
) -> Result<Endpoint> {
    ensure!(
        intralink_core::network::is_tailnet_v4(*address.ip())
            && (address.port() != 0 || scopes == Scopes::default()),
        "Tailnet requires a non-reserved overlay IPv4 and a nonzero listener port"
    );
    let endpoint = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .clear_relay_transports()
        .clear_address_lookup()
        .clear_ip_transports()
        .secret_key(secret)
        .alpns(scopes.alpns())
        .bind_addr(std::net::SocketAddr::V4(address))?
        .bind()
        .await?;
    let sockets = endpoint.bound_sockets();
    if sockets.len() != 1
        || !matches!(sockets[0], std::net::SocketAddr::V4(actual)
        if actual.ip() == address.ip() && actual.port() != 0 && (address.port() == 0 || actual.port() == address.port()))
    {
        endpoint.close().await;
        anyhow::bail!("Tailnet endpoint did not bind only the approved address");
    }
    Ok(endpoint)
}

/// A routed connection owns the admission issued for this exact lane.
/// No public constructor permits accidentally dropping a native policy
/// when forwarding the connection into the screen/input worker.
pub struct RoutedConnection {
    connection: Connection,
    admission: Option<crate::native_peer::DirectAdmission>,
}

impl RoutedConnection {
    pub fn remote_id(&self) -> EndpointId {
        self.connection.remote_id()
    }

    pub(crate) fn into_parts(self) -> (Connection, Option<crate::native_peer::DirectAdmission>) {
        (self.connection, self.admission)
    }
}

pub struct Receivers {
    pub screen: Option<oneshot::Receiver<RoutedConnection>>,
    pub input: Option<oneshot::Receiver<RoutedConnection>>,
}

/// Route at most one connection to each independently approved capability.
/// A receiver dropping (local stop) permanently removes that capability.
/// The caller owns the endpoint and must cancel this future on session stop.
pub fn dispatch(
    endpoint: Endpoint,
    approved: EndpointId,
    scopes: Scopes,
) -> (
    Receivers,
    impl std::future::Future<Output = Result<()>> + Send + 'static,
) {
    dispatch_with_policy(endpoint, approved, scopes, false)
}

/// Native peer routes wait for a direct selected path on each locally
/// approved, pinned connection before dispatching the application lane.
pub fn dispatch_with_policy(
    endpoint: Endpoint,
    approved: EndpointId,
    scopes: Scopes,
    native: bool,
) -> (
    Receivers,
    impl std::future::Future<Output = Result<()>> + Send + 'static,
) {
    let (screen, screen_rx) = lane(scopes.screen);
    let (input, input_rx) = lane(scopes.input);
    (
        Receivers {
            screen: screen_rx,
            input: input_rx,
        },
        route(
            endpoint,
            approved,
            screen,
            input,
            Family::Physical { native },
        ),
    )
}

pub struct NativeAppReceivers {
    pub screen: Option<oneshot::Receiver<RoutedConnection>>,
    pub canvas: Option<oneshot::Receiver<RoutedConnection>>,
}

/// Native-only app capability router. The owner must independently approve
/// each selected scope and own each worker's cancellation. Pending scopes
/// expire independently; an unused scope cannot abort a consumed sibling.
pub fn dispatch_native_app(
    endpoint: Endpoint,
    approved: EndpointId,
    scopes: NativeAppScopes,
) -> (
    NativeAppReceivers,
    impl std::future::Future<Output = Result<()>> + Send + 'static,
) {
    let (screen, screen_rx) = lane(scopes.screen);
    let (canvas, canvas_rx) = lane(scopes.canvas);
    (
        NativeAppReceivers {
            screen: screen_rx,
            canvas: canvas_rx,
        },
        route(endpoint, approved, screen, canvas, Family::App),
    )
}

type PendingLane = Option<oneshot::Sender<RoutedConnection>>;
type IncomingLane = Option<oneshot::Receiver<RoutedConnection>>;

fn lane(enabled: bool) -> (PendingLane, IncomingLane) {
    if enabled {
        let (tx, rx) = oneshot::channel();
        (Some(tx), Some(rx))
    } else {
        (None, None)
    }
}

#[derive(Clone, Copy)]
enum Family {
    Physical { native: bool },
    App,
}
impl Family {
    fn native(self) -> bool {
        match self {
            Self::Physical { native } => native,
            Self::App => true,
        }
    }
    fn secondary(self) -> &'static [u8] {
        match self {
            Self::Physical { .. } => INPUT_ALPN,
            Self::App => crate::input::CANVAS_ALPN,
        }
    }
}

async fn route(
    endpoint: Endpoint,
    approved: EndpointId,
    mut screen: Option<oneshot::Sender<RoutedConnection>>,
    mut input: Option<oneshot::Sender<RoutedConnection>>,
    family: Family,
) -> Result<()> {
    let deadline = Instant::now() + ACCEPT;
    let mut attempts = 0;
    let mut admissions = tokio::task::JoinSet::new();
    while attempts < ATTEMPTS {
        if screen.as_ref().is_some_and(oneshot::Sender::is_closed) {
            screen = None;
        }
        if input.as_ref().is_some_and(oneshot::Sender::is_closed) {
            input = None;
        }
        if screen.is_none() && input.is_none() {
            break;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            if matches!(family, Family::App) {
                break;
            }
            anyhow::bail!("Online approval expired");
        }
        // Wake promptly on local revocation even when no peer is dialing.
        // A closed receiver can never consume an acceptance attempt or
        // resurrect its capability on the shared registration.
        let incoming = tokio::select! {
            biased;
            _=receiver_closed(&mut screen)=>{screen=None;continue;}
            _=receiver_closed(&mut input)=>{input=None;continue;}
            result=admissions.join_next(), if !admissions.is_empty()=>{result.context("Missing admission worker")??;continue;}
            result=timeout(remaining,endpoint.accept())=>match result {
                Ok(Some(incoming)) => incoming,
                Err(_) if matches!(family, Family::App) => break,
                Ok(None) => anyhow::bail!("Online endpoint closed"),
                Err(error) => return Err(error).context("No approved online connection before deadline"),
            },
        };
        attempts += 1;
        let connection = match timeout(remaining.min(HANDSHAKE_LIMIT), incoming).await {
            Ok(Ok(connection)) => connection,
            _ => continue,
        };
        if connection.remote_id() != approved {
            connection.close(1u32.into(), b"unapproved peer");
            continue;
        }
        let destination = match connection.alpn() {
            VIEW_ALPN => screen.take(),
            alpn if alpn == family.secondary() => input.take(),
            _ => None,
        };
        if let Some(tx) = destination {
            if family.native() {
                admissions.spawn(deliver_direct(connection, tx, deadline));
            } else if let Err(routed) = tx.send(RoutedConnection {
                connection,
                admission: None,
            }) {
                routed.connection.close(2u32.into(), b"local scope stopped");
            }
        } else {
            connection.close(1u32.into(), b"scope unavailable");
        }
    }
    if matches!(family, Family::App) {
        // Drop only unconsumed scopes at the acceptance limit. A consumed
        // scope still owns its direct-admission deadline and worker.
        drop(screen);
        drop(input);
    } else {
        ensure!(
            screen.is_none() && input.is_none(),
            "Online acceptance attempt budget exhausted"
        );
    }
    while let Some(result) = admissions.join_next().await {
        result?;
    }
    Ok(())
}

/// Each consumed scope owns one cancellable admission, without delaying
/// the other scope. No new scope can be created from a failed admission.
async fn deliver_direct(
    connection: Connection,
    mut tx: oneshot::Sender<RoutedConnection>,
    deadline: Instant,
) {
    // Aborting a router/admission task must also close its owned QUIC
    // connection, including while it is waiting for direct selection.
    struct PendingAdmission(Option<Connection>);
    impl Drop for PendingAdmission {
        fn drop(&mut self) {
            if let Some(connection) = self.0.take() {
                connection.close(2u32.into(), b"pending admission canceled");
            }
        }
    }
    let mut owned = PendingAdmission(Some(connection.clone()));
    let admission = tokio::select! {
        biased;
        _=tx.closed()=>None,
        result=tokio::time::timeout_at(deadline,crate::native_peer::admit(&connection))=>result.ok().and_then(Result::ok),
    };
    let Some(admission) = admission else {
        connection.close(
            2u32.into(),
            b"direct path unavailable or local scope stopped",
        );
        return;
    };
    if admission.check(&connection).is_err() {
        return;
    }
    if let Err(routed) = tx.send(RoutedConnection {
        connection,
        admission: Some(admission),
    }) {
        routed.connection.close(2u32.into(), b"local scope stopped");
    } else {
        // Ownership transferred to the independent lane worker.
        owned.0.take();
    }
}

async fn receiver_closed(sender: &mut Option<oneshot::Sender<RoutedConnection>>) {
    match sender {
        Some(sender) => sender.closed().await,
        None => std::future::pending::<()>().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_https_origin_and_bound_scopes() {
        assert!("https://relay.example.net".parse::<RelayRoute>().is_ok());
        for invalid in [
            "",
            "http://relay.example.net",
            "https://user:pass@relay.example.net",
            "https://relay.example.net/path",
            "https://relay.example.net/?token=x",
            "https://relay.example.net/#x",
            "https://relay.example.net \n",
        ] {
            assert!(invalid.parse::<RelayRoute>().is_err(), "{invalid:?}");
        }
        let relay: RelayRoute = "https://relay.example.net".parse().unwrap();
        let peer = SecretKey::generate().public();
        assert!(!relay.is_native());
        assert!(relay.clone().native_peer().is_native());
        let target = relay.target(peer);
        assert_eq!(target.id, peer);
        assert_eq!(target.relay_urls().count(), 1);
        assert_eq!(target.ip_addrs().count(), 0);
        assert!(Scopes::default().alpns().is_empty());
        assert_eq!(
            Scopes {
                screen: true,
                input: true
            }
            .alpns(),
            vec![VIEW_ALPN.to_vec(), INPUT_ALPN.to_vec()]
        );
    }
    #[tokio::test]
    async fn tailnet_bind_rejects_other_interfaces_and_zero_listener_port() {
        let scopes = Scopes {
            screen: true,
            input: true,
        };
        for addr in [
            "127.0.0.1:45100",
            "192.168.1.1:45100",
            "0.0.0.0:45100",
            "100.100.100.100:45100",
            "100.64.0.1:0",
        ] {
            let err = bind_tailnet(SecretKey::generate(), addr.parse().unwrap(), scopes)
                .await
                .unwrap_err();
            assert!(
                err.to_string().contains("Tailnet requires"),
                "{addr}: {err}"
            );
        }
    }
    #[tokio::test]
    async fn revoked_pending_scopes_wake_router_without_peer_or_timeout() -> Result<()> {
        let host = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Disabled)
            .clear_relay_transports()
            .clear_address_lookup()
            .clear_ip_transports()
            .secret_key(SecretKey::generate())
            .alpns(
                Scopes {
                    screen: true,
                    input: true,
                }
                .alpns(),
            )
            .bind_addr("127.0.0.1:0")?
            .bind()
            .await?;
        let (mut receivers, routing) = dispatch(
            host.clone(),
            SecretKey::generate().public(),
            Scopes {
                screen: true,
                input: true,
            },
        );
        let task = tokio::spawn(routing);
        tokio::task::yield_now().await;
        drop(receivers.screen.take());
        tokio::task::yield_now().await;
        assert!(!task.is_finished(), "Sibling scope must remain available");
        drop(receivers.input.take());
        timeout(Duration::from_secs(1), task).await???;
        host.close().await;
        Ok(())
    }
    #[tokio::test]
    async fn native_router_dispatches_independent_direct_scopes_and_never_restores_revoked_scope()
    -> Result<()> {
        let host = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Disabled)
            .clear_relay_transports()
            .clear_address_lookup()
            .clear_ip_transports()
            .secret_key(SecretKey::generate())
            .alpns(
                Scopes {
                    screen: true,
                    input: true,
                }
                .alpns(),
            )
            .bind_addr("127.0.0.1:0")?
            .bind()
            .await?;
        let base = crate::bind(SecretKey::generate(), "127.0.0.1:0".parse()?, false).await?;
        let target = EndpointAddr::new(host.id()).with_ip_addr(host.bound_sockets()[0]);
        let (mut receivers, routing) = dispatch_with_policy(
            host.clone(),
            base.id(),
            Scopes {
                screen: true,
                input: true,
            },
            true,
        );
        let router = tokio::spawn(routing);
        let (view, input) = tokio::try_join!(
            base.connect(target.clone(), VIEW_ALPN),
            base.connect(target.clone(), INPUT_ALPN)
        )?;
        let (screen, keys) = tokio::try_join!(
            timeout(HANDSHAKE_LIMIT, receivers.screen.take().unwrap()),
            timeout(HANDSHAKE_LIMIT, receivers.input.take().unwrap())
        )?;
        let (screen, keys) = (screen?, keys?);
        assert_eq!(screen.remote_id(), base.id());
        assert_eq!(keys.remote_id(), base.id());
        assert!(
            crate::native_peer::selected_direct(&screen.connection)
                && crate::native_peer::selected_direct(&keys.connection)
        );
        assert!(screen.admission.is_some() && keys.admission.is_some());
        timeout(HANDSHAKE_LIMIT, router).await???;
        view.close(0u32.into(), b"fixture screen stopped");
        // The other admitted connection is independent and still direct.
        let (mut tx, mut rx) = input.open_bi().await?;
        tx.write_all(b"x").await?;
        tx.finish()?;
        let (mut reply, mut incoming) =
            timeout(HANDSHAKE_LIMIT, keys.connection.accept_bi()).await??;
        assert_eq!(incoming.read_to_end(1).await?, b"x");
        reply.write_all(b"y").await?;
        reply.finish()?;
        assert_eq!(rx.read_to_end(1).await?, b"y");
        input.close(0u32.into(), b"fixture done");
        // A fresh local approval is required, not automatic revival.
        let (mut receivers, routing) = dispatch_with_policy(
            host.clone(),
            base.id(),
            Scopes {
                screen: true,
                input: true,
            },
            true,
        );
        drop(receivers.screen.take());
        let router = tokio::spawn(routing);
        let wrong = base.connect(target.clone(), VIEW_ALPN).await?;
        timeout(HANDSHAKE_LIMIT, wrong.closed()).await?;
        let live = base.connect(target, INPUT_ALPN).await?;
        let admitted = timeout(HANDSHAKE_LIMIT, receivers.input.take().unwrap()).await??;
        assert_eq!(admitted.remote_id(), base.id());
        timeout(HANDSHAKE_LIMIT, router).await???;
        live.close(0u32.into(), b"fixture complete");
        base.close().await;
        host.close().await;
        Ok(())
    }

    #[tokio::test]
    async fn router_rejects_unpinned_and_dispatches_each_scope_once() -> Result<()> {
        let host = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::Disabled)
            .clear_relay_transports()
            .clear_address_lookup()
            .clear_ip_transports()
            .secret_key(SecretKey::generate())
            .alpns(
                Scopes {
                    screen: true,
                    input: true,
                }
                .alpns(),
            )
            .bind_addr("127.0.0.1:0")?
            .bind()
            .await?;
        let address = host.bound_sockets()[0];
        let base = crate::bind(SecretKey::generate(), "127.0.0.1:0".parse()?, false).await?;
        let other = crate::bind(SecretKey::generate(), "127.0.0.1:0".parse()?, false).await?;
        let (mut receivers, routing) = dispatch(
            host.clone(),
            base.id(),
            Scopes {
                screen: true,
                input: true,
            },
        );
        let router = tokio::spawn(routing);
        let target = EndpointAddr::new(host.id()).with_ip_addr(address);
        let wrong = other.connect(target.clone(), INPUT_ALPN).await?;
        timeout(HANDSHAKE_LIMIT, wrong.closed()).await?;
        let view = base.connect(target.clone(), VIEW_ALPN).await?;
        let accepted = timeout(HANDSHAKE_LIMIT, receivers.screen.take().unwrap()).await??;
        assert_eq!(accepted.remote_id(), base.id());
        assert!(accepted.admission.is_none());
        let duplicate = base.connect(target.clone(), VIEW_ALPN).await?;
        timeout(HANDSHAKE_LIMIT, duplicate.closed()).await?;
        let input = base.connect(target, INPUT_ALPN).await?;
        let accepted_input = timeout(HANDSHAKE_LIMIT, receivers.input.take().unwrap()).await??;
        assert_eq!(accepted_input.remote_id(), base.id());
        router.await??;
        view.close(0u32.into(), b"fixture");
        input.close(0u32.into(), b"fixture");
        base.close().await;
        other.close().await;
        host.close().await;
        Ok(())
    }
}

#[cfg(test)]
#[path = "online_guard_tests.rs"]
mod guard_tests;
