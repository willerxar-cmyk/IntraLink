//! Opt-in paired or two-CLIENT generated media + in-memory input diagnostic.
//! This executable is not a distribution candidate. No user vault, real
//! desktop capture, native input injection, discovery or persistent keys.
use anyhow::{Context, Result, ensure};
use intralink_core::{
    display_binding::DisplayBinding,
    display_geometry::Display,
    input::{Button, Event, Key, State},
};
use intralink_transport::{
    input::{Delivery, InputConnection, serve_bound_connection},
    media_fixture::{self, FixtureRoute},
    online::{RelayRoute, Scopes, bind_fixture_lan, bind_tailnet, dispatch},
};
use iroh::{Endpoint, EndpointId, SecretKey};
use std::{
    io::{self, Write},
    net::SocketAddr,
    path::Path,
    time::{Duration, Instant},
};
use tokio::{
    sync::{mpsc, oneshot},
    time::{sleep, timeout},
};
const LIMIT: Duration = Duration::from_secs(90);

fn private(address: SocketAddr) -> bool {
    address.port() != 0
        && matches!(address.ip(),std::net::IpAddr::V4(ip) if ip.is_private()||ip.is_loopback())
}
#[derive(Clone)]
enum Route {
    Lan {
        local: SocketAddr,
        remote: SocketAddr,
    },
    Tailnet {
        local: std::net::SocketAddrV4,
        remote: std::net::SocketAddrV4,
    },
    Relay(RelayRoute),
}
impl Route {
    async fn bind(&self, secret: SecretKey, client: bool) -> Result<Endpoint> {
        let scopes = Scopes {
            screen: client,
            input: client,
        };
        match self {
            Self::Lan { local, .. } => bind_fixture_lan(secret, *local, scopes).await,
            Self::Tailnet { local, .. } => bind_tailnet(secret, *local, scopes).await,
            Self::Relay(relay) => relay.bind(secret, scopes).await,
        }
    }
    async fn input(&self, endpoint: &Endpoint, peer: EndpointId) -> Result<InputConnection> {
        match self {
            Self::Lan { remote, .. } => {
                InputConnection::connect_bound(endpoint, peer, &[*remote]).await
            }
            Self::Tailnet { remote, .. } => {
                InputConnection::connect_bound(endpoint, peer, &[SocketAddr::V4(*remote)]).await
            }
            Self::Relay(relay) => {
                InputConnection::connect_bound_online(endpoint, peer, relay).await
            }
        }
    }
    fn view(&self) -> FixtureRoute<'_> {
        match self {
            Self::Lan { remote, .. } => FixtureRoute::Direct(*remote),
            Self::Tailnet { remote, .. } => FixtureRoute::Direct(SocketAddr::V4(*remote)),
            Self::Relay(relay) => FixtureRoute::Relay(relay),
        }
    }
}
async fn peer_file(path: &Path, local: EndpointId) -> Result<EndpointId> {
    let deadline = Instant::now() + Duration::from_secs(45);
    loop {
        if path.is_file() {
            let meta = std::fs::metadata(path)?;
            ensure!(meta.len() <= 128, "Oversized public ID file");
            let id = std::fs::read_to_string(path)?;
            let peer: EndpointId = id.trim().parse()?;
            ensure!(
                peer != local && peer.to_string() == id.trim(),
                "Invalid pinned peer public ID"
            );
            return Ok(peer);
        }
        ensure!(Instant::now() < deadline, "Peer public ID exchange expired");
        sleep(Duration::from_millis(100)).await;
    }
}
fn binding() -> DisplayBinding {
    // A synthetic fixture display assertion, never a real display grant.
    DisplayBinding::new(
        [42; 32],
        1,
        Display {
            width: 1920,
            height: 1080,
            scale: 100,
            rotation: 0,
        },
    )
    .unwrap()
}
fn events() -> Vec<Event> {
    let key = Key::new(4).unwrap();
    vec![
        Event::Activate,
        Event::Move { x: 500, y: 30000 },
        Event::Key { key, down: true },
        Event::Key { key, down: false },
        Event::Button {
            button: Button::Left,
            down: true,
        },
        Event::Button {
            button: Button::Left,
            down: false,
        },
        Event::Wheel {
            horizontal: false,
            steps: 1,
        },
        Event::Move { x: 65000, y: 30000 },
        Event::Deactivate,
        Event::Activate,
        Event::Move { x: 1000, y: 1000 },
        Event::Deactivate,
    ]
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scenario {
    Normal,
    ScreenFirst,
    InputDrop,
    Cohort,
    SpatialRight,
    SpatialLeft,
}
impl Scenario {
    fn parse(value: Option<&str>) -> Result<Self> {
        match value {
            None | Some("normal") => Ok(Self::Normal),
            Some("screen-first") => Ok(Self::ScreenFirst),
            Some("input-drop") => Ok(Self::InputDrop),
            Some("cohort") => Ok(Self::Cohort),
            Some("spatial-right") => Ok(Self::SpatialRight),
            Some("spatial-left") => Ok(Self::SpatialLeft),
            _ => anyhow::bail!(
                "Expected normal, screen-first, input-drop, cohort or spatial-right/left"
            ),
        }
    }
    fn cohort(self) -> bool {
        matches!(self, Self::Cohort | Self::SpatialRight | Self::SpatialLeft)
    }
    fn events(self) -> Result<Vec<Event>> {
        match self {
            Self::SpatialRight => spatial_events(true),
            Self::SpatialLeft => spatial_events(false),
            _ => Ok(events()),
        }
    }
    fn after_video(self) -> Vec<Event> {
        if self == Self::ScreenFirst {
            vec![
                Event::Activate,
                Event::Move { x: 32000, y: 42000 },
                Event::Deactivate,
            ]
        } else {
            Vec::new()
        }
    }
    fn held_events(self) -> Vec<Event> {
        if self == Self::InputDrop {
            vec![
                Event::Activate,
                Event::Key {
                    key: Key::new(4).unwrap(),
                    down: true,
                },
                Event::Button {
                    button: Button::Left,
                    down: true,
                },
            ]
        } else {
            Vec::new()
        }
    }
}

fn cohort_binding(host: EndpointId) -> DisplayBinding {
    // Distinct fixture-only assertions derived from ephemeral public IDs.
    // Never use this deterministic nonce in an actual local approval.
    DisplayBinding::new(*host.as_bytes(), binding().monitor(), binding().display()).unwrap()
}

async fn client(endpoint: &Endpoint, peer: EndpointId, scenario: Scenario) -> Result<()> {
    let display_binding = if scenario.cohort() {
        cohort_binding(endpoint.id())
    } else {
        binding()
    };
    let approved = Scopes {
        screen: true,
        input: true,
    };
    let (mut incoming, router) = dispatch(endpoint.clone(), peer, approved);
    let video = async {
        let connection = incoming
            .screen
            .take()
            .context("Missing screen approval")?
            .await?;
        media_fixture::serve_bound(connection, peer, display_binding).await
    };
    let (tx, mut rx) = mpsc::channel::<Delivery>(1);
    let input = async {
        let connection = incoming
            .input
            .take()
            .context("Missing input approval")?
            .await?;
        let result = serve_bound_connection(connection, peer, 30, tx, display_binding).await;
        if scenario == Scenario::InputDrop {
            ensure!(result.is_err(), "Disconnected input unexpectedly completed");
            Ok(0)
        } else {
            result
        }
    };
    let consume = async {
        let mut state = State::default();
        let mut observed = Vec::new();
        let mut records = 0u32;
        while let Some(delivery) = rx.recv().await {
            let event = delivery.record.event;
            state.commit(delivery.record)?;
            records += 1;
            if event != Event::Heartbeat {
                observed.push(event);
            }
            delivery
                .accepted
                .send(Ok(()))
                .map_err(|_| anyhow::anyhow!("Input ACK canceled"))?;
            if event == Event::End {
                break;
            }
        }
        let mut expected = scenario.events()?;
        expected.extend(scenario.held_events());
        expected.extend(scenario.after_video());
        if scenario == Scenario::InputDrop {
            ensure!(
                observed == expected && state.active(),
                "Disconnected held-input sequence mismatch"
            );
            let releases = state.releases();
            ensure!(
                releases
                    == vec![
                        Event::Key {
                            key: Key::new(4).unwrap(),
                            down: false
                        },
                        Event::Button {
                            button: Button::Left,
                            down: false
                        },
                    ],
                "Wrong owned-input release plan"
            );
            // This is a memory sink. Commit a local cleanup transition, not
            // a wire record or native keyboard/mouse injection.
            state.commit(state.next_record(Event::Deactivate)?)?;
            ensure!(
                !state.active() && state.releases().is_empty(),
                "Memory cleanup failed"
            );
            println!(
                "CLIENT_DISCONNECT_RELEASE_PASS owned_releases={}",
                releases.len()
            );
        } else {
            expected.push(Event::End);
            ensure!(
                observed == expected && !state.active() && state.releases().is_empty(),
                "Ordered input mismatch: {observed:?}"
            );
        }
        Ok::<u32, anyhow::Error>(records)
    };
    let (video, sent, records, ()) = tokio::try_join!(video, input, consume, router)?;
    ensure!(
        scenario == Scenario::InputDrop || sent == records,
        "Input transport and sink counts differ"
    );
    println!(
        "CLIENT_PASS changed_frames={} bytes={} ordered_input_records={records} memory_sink_only=true",
        video.frames, video.media_bytes
    );
    Ok(())
}
async fn base(
    endpoint: &Endpoint,
    peer: EndpointId,
    route: &Route,
    scenario: Scenario,
) -> Result<()> {
    let (video_done, mut video_finished) = oneshot::channel();
    let video = async {
        let stats = media_fixture::view_bound(endpoint, peer, route.view(), binding()).await?;
        let _ = video_done.send(());
        Ok::<_, anyhow::Error>(stats)
    };
    let input = async {
        let mut connection = route.input(endpoint, peer).await?;
        ensure!(
            connection.binding() == Some(binding()),
            "Input binding mismatch"
        );
        let mut samples = Vec::new();
        for event in events() {
            let start = Instant::now();
            connection
                .send_with_budget(event, Duration::from_millis(500))
                .await?;
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
            sleep(Duration::from_millis(30)).await;
        }
        match scenario {
            Scenario::Normal => {
                // Hold input alive while the independent media stream continues.
                for _ in 0..12 {
                    connection.send(Event::Heartbeat).await?;
                    sleep(Duration::from_millis(150)).await;
                }
                connection.send(Event::End).await?;
            }
            Scenario::ScreenFirst => {
                // Wait for the exact screen FIN and continue the independent
                // input lane without reconnecting the shared endpoint.
                loop {
                    tokio::select! {
                        result=&mut video_finished=>{result?;break;}
                        _=sleep(Duration::from_millis(250))=>connection.send(Event::Heartbeat).await?,
                    }
                }
                for event in scenario.after_video() {
                    connection
                        .send_with_budget(event, Duration::from_millis(500))
                        .await?;
                }
                connection.send(Event::End).await?;
                println!("BASE_SCREEN_FIRST_PASS input_ack_after_video_end=true");
            }
            Scenario::InputDrop => {
                for event in scenario.held_events() {
                    connection
                        .send_with_budget(event, Duration::from_millis(500))
                        .await?;
                }
                // Drop without End while owning one key and button. The
                // memory sink must see cancellation and release only those.
                drop(connection);
                ensure!(
                    matches!(
                        video_finished.try_recv(),
                        Err(oneshot::error::TryRecvError::Empty)
                    ),
                    "Input disconnect did not occur before media completion"
                );
                println!("BASE_INPUT_DROP_SENT");
            }
            Scenario::Cohort | Scenario::SpatialRight | Scenario::SpatialLeft => {
                anyhow::bail!("Use BASE_MULTI for a cohort")
            }
        }
        samples.sort_by(f64::total_cmp);
        let percentile = |p: usize| samples[(samples.len() * p).div_ceil(100).saturating_sub(1)];
        println!(
            "INPUT_ACK_MS samples={} p50={:.3} p95={:.3} p99={:.3}",
            samples.len(),
            percentile(50),
            percentile(95),
            percentile(99)
        );
        Ok::<(), anyhow::Error>(())
    };
    let start = Instant::now();
    let (video, ()) = tokio::try_join!(video, input)?;
    println!(
        "BASE_PASS changed_frames={} bytes={} checked_pixels={} elapsed_s={:.3} memory_input_only=true",
        video.frames,
        video.media_bytes,
        video.frames * 1920 * 1080,
        start.elapsed().as_secs_f64()
    );
    Ok(())
}
/// Remain passive and send independent heartbeats while another peer
/// connects or releases ownership. The existing wire budgets are unchanged.
async fn wait_for_peer(
    connection: &mut InputConnection,
    mut signal: oneshot::Receiver<()>,
) -> Result<()> {
    ensure!(!connection.active(), "Cannot wait while owning input");
    loop {
        connection
            .send_with_budget(Event::Heartbeat, Duration::from_millis(500))
            .await?;
        tokio::select! {
            biased;
            result=&mut signal=>{result?;return Ok(());}
            _=sleep(Duration::from_millis(300))=>{}
        }
    }
}

/// Exercise production topology and relative pointer math; the native UI
/// is deliberately absent in this generated network-only test.
fn spatial_events(right: bool) -> Result<Vec<Event>> {
    use intralink_core::{
        screen_topology::{Edge, Screen, Topology},
        virtual_pointer::{Motion, VirtualPointer},
    };
    let display = binding().display();
    let t = Topology::new(&[
        Screen {
            id: 0,
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        Screen {
            id: 1,
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
        },
        Screen {
            id: 2,
            x: -1920,
            y: 0,
            width: 1920,
            height: 1080,
        },
    ])
    .context("Invalid spatial fixture topology")?;
    ensure!(t.connected(), "Fixture topology disconnected");
    let (edge, id, dx) = if right {
        (Edge::Right, 1, 64)
    } else {
        (Edge::Left, 2, -64)
    };
    let entry = t.cross(0, edge, 540).context("Missing shared edge")?;
    ensure!(entry.target == id, "Wrong spatial fixture destination");
    let mut pointer = VirtualPointer::enter(&t, entry, Duration::ZERO)
        .context("Invalid spatial fixture entry")?;
    let Some(Motion::Move { x, y }) =
        pointer.motion(&t, display, (dx, 0), true, Duration::from_millis(100))
    else {
        anyhow::bail!("Expected in-screen relative movement");
    };
    let Some(Motion::Cross(returned)) =
        pointer.motion(&t, display, (-dx * 2, 0), true, Duration::from_millis(200))
    else {
        anyhow::bail!("Expected return to BASE");
    };
    ensure!(
        returned.target == 0 && pointer.id() == id,
        "Crossing proposal must not commit ownership"
    );
    Ok(vec![
        Event::Activate,
        Event::Move {
            x: entry.x,
            y: entry.y,
        },
        Event::Move { x, y },
        Event::Deactivate,
    ])
}

/// Use exactly one BASE endpoint for two simultaneously pinned
/// generated video sessions and two independent input lanes. Only one lane
/// owns input at a time; all transitions use the acknowledged wire events.
async fn base_multi(
    endpoint: &Endpoint,
    peers: [EndpointId; 2],
    routes: [&Route; 2],
    spatial: bool,
) -> Result<()> {
    let sockets = endpoint.bound_sockets();
    let shared = match (routes[0], routes[1]) {
        (Route::Relay(a), Route::Relay(b)) => a == b && sockets.is_empty(),
        (
            Route::Tailnet {
                local: a,
                remote: first,
            },
            Route::Tailnet {
                local: b,
                remote: second,
            },
        ) => {
            a == b
                && first.ip() != second.ip()
                && matches!(sockets.as_slice(), [SocketAddr::V4(s)] if s.ip()==a.ip() && s.port()!=0 && (a.port()==0 || s.port()==a.port()))
        }
        _ => false,
    };
    ensure!(
        peers[0] != peers[1] && shared,
        "Distinct peers and one explicit shared endpoint required"
    );
    let bindings = peers.map(cohort_binding);
    ensure!(bindings[0] != bindings[1], "Fixture bindings must differ");
    let started = Instant::now();
    // Each checked decoder runs as an independent task so CPU pixel
    // comparison cannot hold the same future as a pending input heartbeat.
    let videos = async {
        let mut tasks = tokio::task::JoinSet::new();
        for ((peer, binding), route) in peers.into_iter().zip(bindings).zip(routes) {
            let route = route.clone();
            let endpoint = endpoint.clone();
            tasks.spawn(async move {
                media_fixture::view_bound(&endpoint, peer, route.view(), binding).await
            });
        }
        let first = tasks
            .join_next()
            .await
            .context("Missing first video task")???;
        let second = tasks
            .join_next()
            .await
            .context("Missing second video task")???;
        Ok::<_, anyhow::Error>((first, second))
    };
    let (second_ready, ready) = oneshot::channel();
    let (released, release) = oneshot::channel();
    let budget = Duration::from_millis(500);
    // Connection establishment is independent. A faster peer stays alive
    // while the other negotiates; no active input is sent until both agree
    // on their own fresh fixture assertion.
    let first_lane = async {
        let mut first = routes[0]
            .input(endpoint, peers[0])
            .await
            .context("First input handshake")?;
        ensure!(
            first.binding() == Some(bindings[0]),
            "First input binding mismatch"
        );
        wait_for_peer(&mut first, ready)
            .await
            .context("Wait for second ready")?;
        println!("COHORT_INPUT_READY both_bindings_verified=true");
        for event in if spatial {
            spatial_events(true)?
        } else {
            events()
        } {
            first
                .send_with_budget(event, budget)
                .await
                .context("First peer input event")?;
        }
        ensure!(!first.active(), "First peer release was not acknowledged");
        first
            .send_with_budget(Event::End, budget)
            .await
            .context("First peer End")?;
        released
            .send(())
            .map_err(|_| anyhow::anyhow!("Second lane canceled"))?;
        Ok::<(), anyhow::Error>(())
    };
    let second_lane = async {
        let mut second = routes[1]
            .input(endpoint, peers[1])
            .await
            .context("Second input handshake")?;
        ensure!(
            second.binding() == Some(bindings[1]),
            "Second input binding mismatch"
        );
        second_ready
            .send(())
            .map_err(|_| anyhow::anyhow!("First lane canceled"))?;
        wait_for_peer(&mut second, release)
            .await
            .context("Wait for first acknowledged release")?;
        ensure!(!second.active(), "Passive second peer owns input");
        // Prove the sibling can still acknowledge over the same endpoint.
        second
            .send_with_budget(Event::Heartbeat, budget)
            .await
            .context("Sibling ACK after first End")?;
        for event in if spatial {
            spatial_events(false)?
        } else {
            events()
        } {
            second
                .send_with_budget(event, budget)
                .await
                .context("Second peer input event")?;
        }
        ensure!(!second.active(), "Second peer release was not acknowledged");
        second
            .send_with_budget(Event::End, budget)
            .await
            .context("Second peer End")?;
        println!(
            "COHORT_OWNER_BARRIER_PASS first_released_and_ended_before_second_activation=true sibling_ack_after_end=true"
        );
        Ok::<(), anyhow::Error>(())
    };
    let ((first, second), (), ()) = tokio::try_join!(videos, first_lane, second_lane)?;
    if spatial {
        println!(
            "SPATIAL_COHORT_PASS exact_entry_coordinates=true return_to_base=true previous_owner_released=true memory_sink_only=true"
        );
    }
    println!(
        "BASE_MULTI_PASS peers=2 endpoints=1 changed_frames={} bytes={} checked_pixels={} elapsed_s={:.3} memory_input_only=true",
        first.frames + second.frames,
        first.media_bytes + second.media_bytes,
        (first.frames + second.frames) * 1920 * 1080,
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let role=args.next().context("Usage: paired_network_acceptance BASE|CLIENT lan|tailnet LOCAL REMOTE PEER_FILE | relay HTTPS_ORIGIN PEER_FILE; BASE_MULTI relay HTTPS_ORIGIN PEER_FILE PEER_FILE | tailnet LOCAL REMOTE1 PEER_FILE1 REMOTE2 PEER_FILE2")?;
    ensure!(
        matches!(role.as_str(), "BASE" | "CLIENT" | "BASE_MULTI"),
        "Invalid fixture role"
    );
    let is_client = role == "CLIENT";
    let mode = args
        .next()
        .context("Select lan, tailnet or relay explicitly")?;
    let route = match mode.as_str() {
        "lan" => {
            let local: SocketAddr = args.next().context("Local private socket")?.parse()?;
            let remote: SocketAddr = args.next().context("Peer private socket")?.parse()?;
            ensure!(
                private(local) && private(remote),
                "Only private or loopback fixture addresses"
            );
            Route::Lan { local, remote }
        }
        "tailnet" => {
            let local: std::net::SocketAddrV4 =
                args.next().context("Local overlay socket")?.parse()?;
            let remote: std::net::SocketAddrV4 =
                args.next().context("Remote overlay socket")?.parse()?;
            ensure!(
                intralink_core::network::is_tailnet_v4(*local.ip())
                    && intralink_core::network::is_tailnet_v4(*remote.ip())
                    && local.ip() != remote.ip()
                    && remote.port() != 0
                    && (!is_client || local.port() != 0),
                "Explicit distinct overlay IPv4 and nonzero peer port required"
            );
            Route::Tailnet { local, remote }
        }
        "relay" => Route::Relay(args.next().context("Explicit relay origin")?.parse()?),
        _ => anyhow::bail!("No automatic fallback"),
    };
    let peer_path = std::path::PathBuf::from(args.next().context("Public peer ID file")?);
    let second_route = if role == "BASE_MULTI" {
        Some(match &route {
            Route::Relay(_) => route.clone(),
            Route::Tailnet { local, remote } => {
                let second: std::net::SocketAddrV4 =
                    args.next().context("Second overlay peer socket")?.parse()?;
                ensure!(
                    intralink_core::network::is_tailnet_v4(*second.ip())
                        && second.port() != 0
                        && second.ip() != local.ip()
                        && second.ip() != remote.ip(),
                    "Second peer must have a distinct Tailnet IPv4 and nonzero port"
                );
                Route::Tailnet {
                    local: *local,
                    remote: second,
                }
            }
            _ => anyhow::bail!("Multi-peer fixture requires explicit relay or Tailnet"),
        })
    } else {
        None
    };
    let second_path = if second_route.is_some() {
        let path = std::path::PathBuf::from(args.next().context("Second public peer ID file")?);
        ensure!(
            path != peer_path && !path.exists(),
            "Use a fresh distinct second peer ID file"
        );
        Some(path)
    } else {
        None
    };
    let spatial = if second_path.is_some() {
        match args.next().as_deref() {
            None => false,
            Some("spatial") if mode == "tailnet" => true,
            _ => anyhow::bail!("Spatial fixture requires BASE_MULTI tailnet and explicit spatial"),
        }
    } else {
        false
    };
    let scenario = if second_path.is_some() {
        Scenario::Cohort
    } else {
        Scenario::parse(args.next().as_deref())?
    };
    ensure!(
        !scenario.cohort() || is_client || second_path.is_some(),
        "Use BASE_MULTI for cohort"
    );
    ensure!(
        !matches!(scenario, Scenario::SpatialRight | Scenario::SpatialLeft) || mode == "tailnet",
        "Spatial client fixture requires Tailnet"
    );
    ensure!(
        args.next().is_none() && !peer_path.exists(),
        "Use a fresh peer ID file"
    );
    let secret = SecretKey::generate();
    // Exchange the ephemeral public IDs before registering any relay or
    // opening an authenticated listener; no secret ever leaves memory.
    let id = secret.public();
    println!("FIXTURE_ID {id} ROLE={role} MODE={mode}");
    io::stdout().flush()?;
    let peer = peer_file(&peer_path, id).await?;
    let second = if let Some(path) = &second_path {
        let second = peer_file(path, id).await?;
        ensure!(peer != second, "Duplicate cohort peer");
        Some(second)
    } else {
        None
    };
    let endpoint = route.bind(secret, is_client).await?;
    println!("FIXTURE_READY {role} {mode} {scenario:?}");
    io::stdout().flush()?;
    let result = timeout(LIMIT, async {
        if is_client {
            client(&endpoint, peer, scenario).await
        } else if let Some(second) = second {
            base_multi(
                &endpoint,
                [peer, second],
                [
                    &route,
                    second_route.as_ref().context("Missing second route")?,
                ],
                spatial,
            )
            .await
        } else {
            base(&endpoint, peer, &route, scenario).await
        }
    })
    .await;
    endpoint.close().await;
    result??;
    Ok(())
}
