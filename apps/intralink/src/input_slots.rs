//! Shared bounded QUIC controller workers; never capture local input.
use crate::{
    discovery::{self, Hints, Protocol},
    input_host::private_lan,
    local::prompt_password,
    routing,
};
use anyhow::{Context, Result, ensure};
#[cfg(target_os = "windows")]
use intralink_core::display_geometry::Display;
use intralink_core::input::{Event, MAX_SLOTS};
use intralink_transport::{
    input::InputConnection,
    input_queue::{self, INTERACTIVE_BUDGET},
};
use intralink_vault::{Direction, Route, SessionKind, SessionVault};
use iroh::{Endpoint, EndpointId, SecretKey};
use std::{
    collections::BTreeSet,
    net::SocketAddr,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{sync::oneshot, task::JoinHandle, time::MissedTickBehavior};

const HEARTBEAT: Duration = Duration::from_millis(500);
const UI_LEASE: Duration = Duration::from_secs(1);
#[cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(
        target_os = "linux",
        feature = "input-x11-preview",
        feature = "desktop-preview"
    )
))]
#[derive(Default)]
struct AckHealth(Mutex<Option<(Instant, Duration)>>);
#[cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(
        target_os = "linux",
        feature = "input-x11-preview",
        feature = "desktop-preview"
    )
))]
impl AckHealth {
    fn record(&self, started: Instant) -> Result<()> {
        let now = Instant::now();
        *self
            .0
            .lock()
            .map_err(|_| anyhow::anyhow!("Input ACK health poisoned"))? =
            Some((now, now.saturating_duration_since(started)));
        Ok(())
    }
    fn ready(&self, now: Instant) -> bool {
        self.0.lock().is_ok_and(|value| {
            value.is_some_and(|(at, elapsed)| {
                now.saturating_duration_since(at) <= Duration::from_millis(1500)
                    && elapsed <= Duration::from_millis(200)
            })
        })
    }
}

type Target = (String, EndpointId, Route, Vec<SocketAddr>);

pub(super) async fn load_targets(
    path: &Path,
    names: &[String],
    #[cfg(target_os = "windows")] choose: bool,
    #[cfg(target_os = "windows")] geometry: bool,
    lan: bool,
    input_port: Option<u16>,
) -> Result<(SessionVault, SecretKey, Vec<Target>)> {
    #[cfg(target_os = "windows")]
    let explicit = !choose;
    #[cfg(target_os = "linux")]
    let explicit = true;
    if explicit {
        ensure!(
            (1..=MAX_SLOTS).contains(&names.len()),
            "Select 1-8 distinct input hosts"
        );
    }
    let vault = SessionVault::lock(path, SessionKind::Input)?;
    let password = prompt_password()?;
    let profile = vault.load(password.as_bytes())?;
    drop(password);
    ensure!(
        profile.role().can_initiate(),
        "Profile cannot initiate input"
    );
    #[cfg(target_os = "windows")]
    let protocol = if geometry {
        Protocol::InputGeometry
    } else {
        Protocol::Input
    };
    #[cfg(target_os = "linux")]
    let protocol = Protocol::Input;
    let mut hints = Hints::new();
    #[cfg(target_os = "windows")]
    let chosen_names;
    #[cfg(target_os = "windows")]
    let names = if choose {
        let (selected, found) = crate::desktop::device_picker::choose(
            &profile,
            crate::desktop::device_picker::Kind::Input(protocol),
        )
        .await?;
        chosen_names = selected;
        hints = found;
        chosen_names.as_slice()
    } else {
        names
    };
    ensure!(
        (1..=MAX_SLOTS).contains(&names.len()),
        "Select 1-8 distinct input hosts"
    );
    let mut identities = BTreeSet::new();
    let mut targets = Vec::new();
    for name in names {
        let peer = profile.peer(name, Direction::Outbound)?;
        let identity = peer.identity()?;
        ensure!(identities.insert(identity), "Duplicate input host identity");
        let saved = peer.route().context("Outbound route missing")?;
        let route = input_route(saved, input_port)?;
        targets.push((
            name.clone(),
            identity,
            route,
            hints.remove(&identity).unwrap_or_default(),
        ));
    }
    #[cfg(target_os = "windows")]
    let lan = lan && !choose;
    if lan {
        let expected: Vec<_> = targets.iter().map(|(_, id, _, _)| *id).collect();
        println!("Looking for approved input announcements on the private LAN (hints only).");
        match discovery::find_many(&expected, protocol).await {
            Ok(mut found) => {
                for (_, id, _, hints) in &mut targets {
                    *hints = found.remove(id).unwrap_or_default();
                }
            }
            Err(error) => eprintln!("LAN discovery failed: {error:#}. Using saved routes."),
        }
    }
    if let Some(port) = input_port {
        for (_, _, _, hints) in &mut targets {
            hints.retain(|address| address.port() == port);
        }
        println!("Session-only input port: {port}; saved peer routes and identities unchanged.");
    }
    let secret = profile.secret_key();
    drop(profile);
    Ok((vault, secret, targets))
}

/// One separately reviewed app-only native peer. No saved address or LAN hints.
pub(super) fn load_canvas_target(
    path: &Path,
    name: &str,
) -> Result<(SessionVault, SecretKey, EndpointId)> {
    let vault = SessionVault::lock(path, SessionKind::Input)?;
    let password = prompt_password()?;
    let profile = vault.load(password.as_bytes())?;
    drop(password);
    ensure!(
        profile.role().can_initiate(),
        "Profile cannot initiate input"
    );
    let peer = profile.peer(name, Direction::Outbound)?;
    let identity = peer.identity()?;
    ensure!(
        peer.pairing_route().is_some_and(|route| route.is_native()),
        "App canvas requires signed native identity-only pairing"
    );
    Ok((vault, profile.secret_key(), identity))
}

pub(super) struct Slot {
    pub(super) name: String,
    sender: input_queue::Sender,
    ready: Arc<AtomicBool>,
    last_ui: Arc<Mutex<Instant>>,
    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(
            target_os = "linux",
            feature = "input-x11-preview",
            feature = "desktop-preview"
        )
    ))]
    ack_health: Arc<AckHealth>,
    pub(super) task: JoinHandle<Result<()>>,
    #[cfg(target_os = "windows")]
    display: Arc<std::sync::OnceLock<Display>>,
    binding: Arc<std::sync::OnceLock<intralink_core::display_binding::DisplayBinding>>,
}

impl Slot {
    pub(super) fn connected(&self) -> bool {
        self.ready.load(Ordering::Acquire) && !self.task.is_finished()
    }

    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(
            target_os = "linux",
            feature = "input-x11-preview",
            feature = "desktop-preview"
        )
    ))]
    pub(crate) fn recent_spatial_ack(&self) -> bool {
        self.connected() && self.ack_health.ready(Instant::now())
    }

    #[cfg(target_os = "windows")]
    pub(super) fn display(&self) -> Option<Display> {
        self.connected()
            .then(|| self.display.get().copied())
            .flatten()
    }

    #[cfg(all(target_os = "linux", feature = "desktop-preview"))]
    pub(super) fn display(&self) -> Option<intralink_core::display_geometry::Display> {
        self.binding().map(|binding| binding.display())
    }

    pub(crate) fn binding(&self) -> Option<intralink_core::display_binding::DisplayBinding> {
        self.connected()
            .then(|| self.binding.get().copied())
            .flatten()
    }

    pub(super) fn pulse(&self) -> Result<()> {
        *self
            .last_ui
            .lock()
            .map_err(|_| anyhow::anyhow!("Input UI lease poisoned"))? = Instant::now();
        Ok(())
    }

    pub(super) fn queue(
        &self,
        event: Event,
        acknowledgment: Option<oneshot::Sender<()>>,
    ) -> Result<()> {
        ensure!(self.connected(), "Selected input host is not connected");
        self.sender.push(event, acknowledgment).map(|_| ())
    }
}

pub(super) fn start_slot(
    endpoint: &Endpoint,
    name: String,
    identity: EndpointId,
    route: Route,
    hints: Vec<SocketAddr>,
    #[cfg(target_os = "windows")] geometry: bool,
) -> Slot {
    let endpoint = endpoint.clone();
    spawn_slot(name, async move {
        let candidates = match routing::resolve(&route).await {
            Ok(saved) => input_candidates(&hints, &saved),
            Err(error) if !hints.is_empty() => {
                eprintln!("Saved route resolution failed: {error:#}. Trying pinned LAN hints.");
                input_candidates(&hints, &[])
            }
            Err(error) => return Err(error),
        };
        ensure!(
            !candidates.is_empty(),
            "Input preview requires a private IPv4 route"
        );
        #[cfg(target_os = "windows")]
        if geometry {
            return InputConnection::connect_geometry(&endpoint, identity, &candidates).await;
        }
        InputConnection::connect(&endpoint, identity, &candidates).await
    })
}

pub(super) fn start_canvas_slot(
    endpoint: &Endpoint,
    name: String,
    identity: EndpointId,
    relay: intralink_transport::online::RelayRoute,
) -> Slot {
    let endpoint = endpoint.clone();
    spawn_slot(name, async move {
        InputConnection::connect_native_canvas(&endpoint, identity, &relay).await
    })
}

pub(crate) fn start_bound_slot(
    endpoint: &Endpoint,
    name: String,
    identity: EndpointId,
    route: Route,
) -> Slot {
    let endpoint = endpoint.clone();
    spawn_slot(name, async move {
        let saved = routing::resolve(&route).await?;
        let candidates = input_candidates(&[], &saved);
        ensure!(
            !candidates.is_empty(),
            "Bound input requires a private IPv4 route"
        );
        InputConnection::connect_bound(&endpoint, identity, &candidates).await
    })
}

#[cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(
        target_os = "linux",
        feature = "input-x11-preview",
        feature = "desktop-preview"
    )
))]
pub(crate) fn start_bound_slot_online(
    endpoint: &Endpoint,
    name: String,
    identity: EndpointId,
    relay: intralink_transport::online::RelayRoute,
) -> Slot {
    let endpoint = endpoint.clone();
    spawn_slot(name, async move {
        InputConnection::connect_bound_online(&endpoint, identity, &relay).await
    })
}

#[cfg(any(
    all(target_os = "windows", feature = "input-preview"),
    all(
        target_os = "linux",
        feature = "input-x11-preview",
        feature = "desktop-preview"
    )
))]
pub(crate) fn start_bound_slot_tailnet(
    endpoint: &Endpoint,
    name: String,
    identity: EndpointId,
    address: SocketAddr,
) -> Slot {
    let endpoint = endpoint.clone();
    spawn_slot(name, async move {
        crate::desktop::tailnet::verify_peer(&endpoint, address).await?;
        InputConnection::connect_bound(&endpoint, identity, &[address]).await
    })
}

fn spawn_slot(
    name: String,
    connect: impl std::future::Future<Output = Result<InputConnection>> + Send + 'static,
) -> Slot {
    let (sender, mut receiver) = input_queue::channel();
    let ready = Arc::new(AtomicBool::new(false));
    let worker_ready = ready.clone();
    #[cfg(target_os = "windows")]
    let display = Arc::new(std::sync::OnceLock::new());
    #[cfg(target_os = "windows")]
    let worker_display = display.clone();
    let binding = Arc::new(std::sync::OnceLock::new());
    let worker_binding = binding.clone();
    let last_ui = Arc::new(Mutex::new(Instant::now()));
    let worker_ui = last_ui.clone();
    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(
            target_os = "linux",
            feature = "input-x11-preview",
            feature = "desktop-preview"
        )
    ))]
    let ack_health = Arc::new(AckHealth::default());
    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(
            target_os = "linux",
            feature = "input-x11-preview",
            feature = "desktop-preview"
        )
    ))]
    let worker_ack = ack_health.clone();
    let task = tokio::spawn(async move {
        let result = async {
            let mut connection = connect.await?;
            #[cfg(target_os = "windows")]
            if let Some(display)=connection.display(){
                worker_display.set(display).map_err(|_|anyhow::anyhow!("Duplicate display metadata"))?;
            }
            if let Some(binding)=connection.binding(){
                worker_binding.set(binding).map_err(|_|anyhow::anyhow!("Duplicate input display binding"))?;
            }
            worker_ready.store(true, Ordering::Release);
            let mut heartbeat = tokio::time::interval(HEARTBEAT);
            heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                tokio::select! {
                    biased;
                    command = receiver.recv() => {
                        let Some(command) = command? else { break; };
                        if connection.active() || command.event == Event::Activate {
                            verify_ui_lease(&worker_ui)?;
                        }
                        #[cfg(any(all(target_os = "windows", feature = "input-preview"), all(target_os = "linux", feature = "input-x11-preview", feature = "desktop-preview")))]
                        let started = Instant::now();
                        connection.send_with_budget(command.event, command.remaining()?).await?;
                        #[cfg(any(all(target_os = "windows", feature = "input-preview"), all(target_os = "linux", feature = "input-x11-preview", feature = "desktop-preview")))]
                        worker_ack.record(started)?;
                        if let Some(acknowledgment) = command.acknowledgment {
                            // A canceled switch must not leave an active host.
                            acknowledgment.send(()).map_err(|_| anyhow::anyhow!("Input switch canceled"))?;
                        }
                        if command.event == Event::End { break; }
                    }
                    _ = heartbeat.tick() => {
                        #[cfg(any(all(target_os = "windows", feature = "input-preview"), all(target_os = "linux", feature = "input-x11-preview", feature = "desktop-preview")))]
                        let started = Instant::now();
                        if connection.active() {
                            verify_ui_lease(&worker_ui)?;
                            connection.send_with_budget(Event::Heartbeat, INTERACTIVE_BUDGET).await?;
                        } else {
                            connection.send(Event::Heartbeat).await?;
                        }
                        #[cfg(any(all(target_os = "windows", feature = "input-preview"), all(target_os = "linux", feature = "input-x11-preview", feature = "desktop-preview")))]
                        worker_ack.record(started)?;
                    }
                }
            }
            Ok::<(), anyhow::Error>(())
        }.await;
        worker_ready.store(false, Ordering::Release);
        result
    });
    Slot {
        name,
        sender,
        ready,
        last_ui,
        #[cfg(any(
            all(target_os = "windows", feature = "input-preview"),
            all(
                target_os = "linux",
                feature = "input-x11-preview",
                feature = "desktop-preview"
            )
        ))]
        ack_health,
        task,
        #[cfg(target_os = "windows")]
        display,
        binding,
    }
}

// Only the test executable may open this generated loopback transport.
// The production entry point above always resolves and filters private LAN.
#[cfg(all(
    test,
    any(
        target_os = "windows",
        all(target_os = "linux", feature = "desktop-preview")
    )
))]
pub(crate) fn fixture_slot(
    endpoint: &Endpoint,
    name: String,
    identity: EndpointId,
    address: SocketAddr,
    bound: bool,
) -> Slot {
    assert!(address.ip().is_loopback());
    let endpoint = endpoint.clone();
    spawn_slot(name, async move {
        if bound {
            InputConnection::connect_bound(&endpoint, identity, &[address]).await
        } else {
            InputConnection::connect_geometry(&endpoint, identity, &[address]).await
        }
    })
}

/// An explicit input listener port is a temporary route hint, never
/// a persisted grant or a change to the expected endpoint identity.
pub(crate) fn input_route(saved: &Route, port: Option<u16>) -> Result<Route> {
    match port {
        Some(port) => Route::new(saved.host(), port),
        None => Ok(saved.clone()),
    }
}

/// Keep at least one valid saved route when discovered hints are available.
fn input_candidates(hints: &[SocketAddr], saved: &[SocketAddr]) -> Vec<SocketAddr> {
    let mut candidates = Vec::with_capacity(4);
    let first_hint = hints.iter().copied().find(|address| private_lan(*address));
    let first_saved = saved.iter().copied().find(|address| private_lan(*address));
    for address in first_hint
        .into_iter()
        .chain(first_saved)
        .chain(hints.iter().copied())
        .chain(saved.iter().copied())
    {
        if private_lan(address) && !candidates.contains(&address) {
            candidates.push(address);
            if candidates.len() == 4 {
                break;
            }
        }
    }
    candidates
}

fn verify_ui_lease(last_ui: &Mutex<Instant>) -> Result<()> {
    let elapsed = last_ui
        .lock()
        .map_err(|_| anyhow::anyhow!("Input UI lease poisoned"))?
        .elapsed();
    ensure!(
        elapsed <= UI_LEASE,
        "Input UI lease expired; closing active host"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovered_routes_never_remove_all_saved_routes_or_allow_public_input() {
        let hints = [
            "8.8.8.8:45100",
            "10.1.1.1:45100",
            "10.1.1.2:45100",
            "10.1.1.3:45100",
            "10.1.1.4:45100",
        ]
        .map(|a| a.parse().unwrap());
        let saved =
            ["127.0.0.1:45100", "192.168.5.2:45100", "10.1.1.1:45100"].map(|a| a.parse().unwrap());
        let actual = input_candidates(&hints, &saved);
        assert_eq!(actual.len(), 4);
        assert_eq!(actual[0], hints[1]);
        assert_eq!(actual[1], saved[1]);
        assert!(actual.iter().all(|a| private_lan(*a)));
        assert_eq!(input_candidates(&[], &saved), vec![saved[1], saved[2]]);
        assert!(input_candidates(&hints[..1], &saved[..1]).is_empty());
    }

    #[test]
    fn alternate_input_port_preserves_saved_host_and_does_not_mutate_route() -> Result<()> {
        for host in ["192.168.1.20", "fixture.local"] {
            let saved = Route::new(host, 45100)?;
            let alternate = input_route(&saved, Some(45101))?;
            assert_eq!(alternate.host(), saved.host());
            assert_eq!(alternate.port(), 45101);
            assert_eq!(saved.port(), 45100);
            assert_eq!(input_route(&saved, None)?, saved);
            assert!(input_route(&saved, Some(0)).is_err());
        }
        Ok(())
    }

    #[test]
    fn input_worker_requires_recent_ui_lease_for_active_session() {
        let current = Mutex::new(Instant::now());
        assert!(verify_ui_lease(&current).is_ok());
        let expired = Mutex::new(Instant::now() - UI_LEASE - Duration::from_secs(1));
        assert!(verify_ui_lease(&expired).is_err());
    }
}

#[cfg(all(
    test,
    any(
        all(target_os = "windows", feature = "input-preview"),
        all(
            target_os = "linux",
            feature = "input-x11-preview",
            feature = "desktop-preview"
        )
    )
))]
mod spatial_ack_tests {
    use super::*;
    #[test]
    fn physical_preview_requires_fresh_bounded_ack_observation() {
        let health = AckHealth::default();
        let now = Instant::now();
        assert!(!health.ready(now));
        *health.0.lock().unwrap() = Some((now, Duration::from_millis(200)));
        assert!(health.ready(now));
        assert!(!health.ready(now + Duration::from_millis(1501)));
        *health.0.lock().unwrap() = Some((now, Duration::from_millis(201)));
        assert!(!health.ready(now));
    }
}
