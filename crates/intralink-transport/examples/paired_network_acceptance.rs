//! Opt-in two-device generated media + in-memory input diagnostic.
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
    online::{RelayRoute, Scopes, bind_fixture_lan, dispatch},
};
use iroh::{Endpoint, EndpointId, SecretKey};
use std::{
    io::{self, Write},
    net::SocketAddr,
    path::Path,
    time::{Duration, Instant},
};
use tokio::{
    sync::mpsc,
    time::{sleep, timeout},
};
const LIMIT: Duration = Duration::from_secs(90);

fn private(address: SocketAddr) -> bool {
    address.port() != 0
        && matches!(address.ip(),std::net::IpAddr::V4(ip) if ip.is_private()||ip.is_loopback())
}
enum Route {
    Lan {
        local: SocketAddr,
        remote: SocketAddr,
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
            Self::Relay(relay) => relay.bind(secret, scopes).await,
        }
    }
    async fn input(&self, endpoint: &Endpoint, peer: EndpointId) -> Result<InputConnection> {
        match self {
            Self::Lan { remote, .. } => {
                InputConnection::connect_bound(endpoint, peer, &[*remote]).await
            }
            Self::Relay(relay) => {
                InputConnection::connect_bound_online(endpoint, peer, relay).await
            }
        }
    }
    fn view(&self) -> FixtureRoute<'_> {
        match self {
            Self::Lan { remote, .. } => FixtureRoute::Direct(*remote),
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
async fn client(endpoint: &Endpoint, peer: EndpointId) -> Result<()> {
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
        media_fixture::serve_bound(connection, peer, binding()).await
    };
    let (tx, mut rx) = mpsc::channel::<Delivery>(1);
    let input = async {
        let connection = incoming
            .input
            .take()
            .context("Missing input approval")?
            .await?;
        serve_bound_connection(connection, peer, 30, tx, binding()).await
    };
    let consume = async {
        let mut state = State::default();
        let mut observed = Vec::new();
        while let Some(delivery) = rx.recv().await {
            let event = delivery.record.event;
            state.commit(delivery.record)?;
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
        let mut expected = events();
        expected.push(Event::End);
        ensure!(
            observed == expected && !state.active(),
            "Ordered input mismatch: {observed:?}"
        );
        Ok::<(), anyhow::Error>(())
    };
    let (video, records, (), ()) = tokio::try_join!(video, input, consume, router)?;
    println!(
        "CLIENT_PASS changed_frames={} bytes={} ordered_input_records={records} memory_sink_only=true",
        video.frames, video.media_bytes
    );
    Ok(())
}
async fn base(endpoint: &Endpoint, peer: EndpointId, route: &Route) -> Result<()> {
    let video = media_fixture::view_bound(endpoint, peer, route.view(), binding());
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
        // Hold input lane alive while media is still streaming, without
        // holding remote keys/buttons or an active owner.
        for _ in 0..12 {
            connection.send(Event::Heartbeat).await?;
            sleep(Duration::from_millis(150)).await;
        }
        connection.send(Event::End).await?;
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
#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let role=args.next().context("Usage: paired_network_acceptance BASE|CLIENT lan LOCAL REMOTE PEER_FILE | relay HTTPS_ORIGIN PEER_FILE")?;
    ensure!(
        matches!(role.as_str(), "BASE" | "CLIENT"),
        "Invalid fixture role"
    );
    let is_client = role == "CLIENT";
    let mode = args.next().context("Select lan or relay explicitly")?;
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
        "relay" => Route::Relay(args.next().context("Explicit relay origin")?.parse()?),
        _ => anyhow::bail!("No automatic fallback"),
    };
    let peer_path = std::path::PathBuf::from(args.next().context("Public peer ID file")?);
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
    let endpoint = route.bind(secret, is_client).await?;
    println!("FIXTURE_READY {role} {mode}");
    io::stdout().flush()?;
    let result = timeout(LIMIT, async {
        if is_client {
            client(&endpoint, peer).await
        } else {
            base(&endpoint, peer, &route).await
        }
    })
    .await;
    endpoint.close().await;
    result??;
    Ok(())
}
