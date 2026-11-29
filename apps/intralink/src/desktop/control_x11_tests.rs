//! Generated native Xvfb UI, pinned QUIC and memory input only. The fixture
//! driver is not part of the production controller or a product dependency.
use super::*;
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, VideoConfig},
    display_binding::DisplayBinding,
    input::{Key, State},
    media::{MAX_DELTA_BYTES, encode_keyframe},
};
use intralink_transport::{
    desktop::{Capture, CaptureRequest, ViewMode, bind_bound_view, serve_bound_view},
    input::{Delivery, bind_input_bound, serve_input_bound},
};
use std::{
    net::SocketAddr,
    process::Command,
    sync::{Arc, Mutex},
};
use tokio::{sync::mpsc, task::JoinHandle};

type History = Arc<Mutex<Vec<(usize, Event)>>>;
struct Hosts {
    screen: Endpoint,
    input: Endpoint,
    screen_task: JoinHandle<Result<intralink_transport::desktop::Stats>>,
    input_task: JoinHandle<Result<u32>>,
    producer: JoinHandle<Result<()>>,
    consumer: JoinHandle<Result<()>>,
}
fn address(endpoint: &Endpoint) -> Result<SocketAddr> {
    endpoint
        .bound_sockets()
        .into_iter()
        .find(SocketAddr::is_ipv4)
        .context("Fixture IPv4")
}
async fn fixture(
    index: usize,
    base: &SecretKey,
    history: History,
    color: [u8; 3],
    fail_release: bool,
    matched: bool,
) -> Result<(Entry, Hosts)> {
    fixture_with_ack_loss(
        index,
        base,
        history,
        color,
        fail_release.then_some(Event::Deactivate),
        matched,
    )
    .await
}

async fn fixture_with_ack_loss(
    index: usize,
    base: &SecretKey,
    history: History,
    color: [u8; 3],
    fail_ack: Option<Event>,
    matched: bool,
) -> Result<(Entry, Hosts)> {
    let host = SecretKey::generate();
    let screen = bind_bound_view(host.clone(), "127.0.0.1:0".parse()?).await?;
    let input = bind_input_bound(host, "127.0.0.1:0".parse()?).await?;
    let sa = address(&screen)?;
    let ia = address(&input)?;
    let display = Display {
        width: 1920,
        height: 1080,
        scale: 100,
        rotation: 0,
    };
    let binding = DisplayBinding::new([index as u8 + 1; 32], 42, display).unwrap();
    let input_binding = if matched {
        binding
    } else {
        DisplayBinding::new([99; 32], 42, display).unwrap()
    };
    let config = VideoConfig::new(540, 30, 75, 30)
        .unwrap()
        .with_mode(CodecMode::Compact);
    let approved = base.public();
    let target = Target {
        name: format!("generated-{index}"),
        identity: screen.id(),
        route: Some(Route::new("127.0.0.1", sa.port())?),
        mode: ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded).with_display_binding(),
    };
    let mut entry = Entry::new(target, Some(Route::new("127.0.0.1", ia.port())?));
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let listener = screen.clone();
    let screen_task = tokio::spawn(async move {
        serve_bound_view(&listener, approved, config, source, binding).await
    });
    let producer = tokio::spawn(async move {
        let mut previous = None;
        while let Some(request) = requests.recv().await {
            let selected = request.desktop_config.context("Fixture profile")?;
            let mut data = request.buffer;
            let response = if previous != Some(selected) {
                let rgb = color.repeat(selected.width() as usize * selected.height() as usize);
                ensure!(
                    encode_keyframe(selected, &rgb, &mut data, MAX_DELTA_BYTES)
                        .map_err(|e| anyhow::anyhow!("{e:?}"))?,
                    "Fixture frame overflow"
                );
                previous = Some(selected);
                Capture::AdaptiveFrame {
                    height: selected.height() as u16,
                    data,
                }
            } else {
                Capture::Repeat(data)
            };
            if request.reply.send(Ok(response)).is_err() {
                break;
            }
        }
        Ok::<(), anyhow::Error>(())
    });
    let (sink, mut deliveries) = mpsc::channel::<Delivery>(1);
    let listener = input.clone();
    let input_task = tokio::spawn(async move {
        serve_input_bound(&listener, approved, 30, sink, input_binding).await
    });
    let consumer = tokio::spawn(async move {
        let mut state = State::default();
        while let Some(d) = deliveries.recv().await {
            state.commit(d.record)?;
            if d.record.event != Event::Heartbeat {
                history.lock().unwrap().push((index, d.record.event));
            }
            if fail_ack == Some(d.record.event) {
                drop(d.accepted);
                break;
            }
            ensure!(d.accepted.send(Ok(())).is_ok(), "Fixture ACK canceled");
        }
        Ok::<(), anyhow::Error>(())
    });
    entry.screen.start(&entry.target, base).await?;
    entry.priority(ViewPriority::Background);
    let endpoint = bind_workspace_controller(base.clone()).await?;
    entry.input.slot = Some(crate::input_slots::fixture_slot(
        &endpoint,
        entry.target.name.clone(),
        entry.target.identity,
        ia,
        true,
    ));
    entry.input.endpoint = Some(endpoint);
    entry.input.status = Lane::Connecting;
    Ok((
        entry,
        Hosts {
            screen,
            input,
            screen_task,
            input_task,
            producer,
            consumer,
        },
    ))
}
impl Hosts {
    async fn close(self) -> Result<()> {
        self.screen.close().await;
        self.input.close().await;
        let _ = timeout(Duration::from_secs(5), self.screen_task).await??;
        let _ = timeout(Duration::from_secs(5), self.input_task).await??;
        timeout(Duration::from_secs(5), self.producer).await???;
        timeout(Duration::from_secs(5), self.consumer).await???;
        Ok(())
    }
}
fn xdo(args: &[&str]) -> Result<String> {
    let output = Command::new("xdotool").args(args).output()?;
    ensure!(
        output.status.success(),
        "Fixture native driver {:?}: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}
fn mouse(window: &str, p: (usize, usize)) -> Result<()> {
    xdo(&[
        "mousemove",
        "--window",
        window,
        &p.0.to_string(),
        &p.1.to_string(),
    ])?;
    Ok(())
}
async fn until(
    c: &mut Control,
    w: &mut Window,
    base: &SecretKey,
    done: impl Fn(&Control) -> bool,
) -> Result<()> {
    timeout(Duration::from_secs(8), async {
        while !done(c) {
            ensure!(c.tick(w, base).await?, "Generated controller closed");
            sleep(TICK).await;
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    Ok(())
}
async fn click(
    c: &mut Control,
    w: &mut Window,
    base: &SecretKey,
    window: &str,
    p: (usize, usize),
) -> Result<()> {
    mouse(window, p)?;
    for _ in 0..3 {
        ensure!(c.tick(w, base).await?, "Fixture closed");
        sleep(TICK).await;
    }
    xdo(&["click", "1"])?;
    ensure!(c.tick(w, base).await?, "Fixture closed after click");
    Ok(())
}
async fn arm(c: &mut Control, w: &mut Window, base: &SecretKey, window: &str) -> Result<()> {
    let region = c.painted.context("No painted bound control region")?;
    click(c, w, base, window, (700, 72)).await?;
    assert_eq!(c.gate.state(), InputState::Waiting);
    mouse(
        window,
        (
            region.rect.x + region.rect.w / 2,
            region.rect.y + region.rect.h / 2,
        ),
    )?;
    until(c, w, base, |c| c.gate.state() == InputState::Active).await
}
fn assert_color(c: &Control, color: u32) -> Result<()> {
    let image = canvas::image_rect(c.current().frame.context("No fixture frame")?)
        .context("Missing image")?;
    assert_eq!(c.canvas.pixels[image.y * canvas::WIDTH + image.x], color);
    Ok(())
}
async fn scenario(fail_release: bool, second_matches: bool) -> Result<()> {
    let base = SecretKey::generate();
    let history = History::default();
    let (a, ha) = fixture(0, &base, history.clone(), [19, 31, 71], fail_release, true).await?;
    let (b, hb) = fixture(
        1,
        &base,
        history.clone(),
        [71, 29, 13],
        false,
        second_matches,
    )
    .await?;
    let mut c = Control::new(vec![a, b])?;
    let mut w = Window::open_visual()?;
    let window = xdo(&[
        "search",
        "--onlyvisible",
        "--name",
        r"^IntraLink CONTROL \| SAFE$",
    ])?;
    ensure!(
        window.lines().count() == 1 && !window.is_empty(),
        "Missing unique generated visual window"
    );
    xdo(&["windowfocus", "--sync", &window])?;
    c.present(&mut w).await?;
    let result = async {
        until(&mut c, &mut w, &base, |c| {
            c.entries
                .iter()
                .all(|e| e.screen.live() && e.input.binding().is_some())
        })
        .await?;
        assert!(c.in_overview && c.gate.state() == InputState::Safe);
        let card = c.overview.layout.card(0).unwrap().preview;
        click(&mut c, &mut w, &base, &window, (card.x + 10, card.y + 10)).await?;
        until(&mut c, &mut w, &base, |c| {
            !c.in_overview && c.painted.is_some()
        })
        .await?;
        assert_color(&c, 0x131f47)?;
        arm(&mut c, &mut w, &base, &window).await?;
        let key = Key::new(4).unwrap();
        xdo(&["key", "a"])?;
        until(&mut c, &mut w, &base, |_| {
            history
                .lock()
                .unwrap()
                .contains(&(0, Event::Key { key, down: false }))
        })
        .await?;
        {
            let h = history.lock().unwrap();
            let down = h
                .iter()
                .position(|e| *e == (0, Event::Key { key, down: true }))
                .context("Missing ordered down")?;
            let up = h
                .iter()
                .position(|e| *e == (0, Event::Key { key, down: false }))
                .context("Missing ordered up")?;
            assert!(down < up);
        }
        let region = c.painted.context("Missing active region")?;
        // Leave the content and return before the next native event pump.
        mouse(&window, (20, 30))?;
        mouse(&window, (region.rect.x + 10, region.rect.y + 10))?;
        xdo(&["key", "b"])?;
        let tick = c.tick(&mut w, &base).await;
        if fail_release {
            assert!(tick.is_err(), "Lost release ACK should fail closed");
            assert!(c.shutdown(&mut w, true).await.is_err());
            assert!(
                !history
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|(i, e)| *i == 1 && *e == Event::Activate)
            );
            return Ok::<(), anyhow::Error>(());
        }
        ensure!(tick?, "Fixture stopped");
        assert_eq!(c.gate.state(), InputState::Safe);
        assert!(
            !history
                .lock()
                .unwrap()
                .iter()
                .any(|(_, e)| matches!(e,Event::Key{key,..} if key.usage()==5))
        );
        click(&mut c, &mut w, &base, &window, (865, 525)).await?;
        until(&mut c, &mut w, &base, |c| c.in_overview).await?;
        let card = c.overview.layout.card(1).unwrap().preview;
        click(&mut c, &mut w, &base, &window, (card.x + 10, card.y + 10)).await?;
        until(&mut c, &mut w, &base, |c| {
            !c.in_overview && c.selected == 1 && c.current().frame.is_some()
        })
        .await?;
        assert_color(&c, 0x471d0d)?;
        if !second_matches {
            assert!(c.painted.is_none() && !c.current().matched());
            click(&mut c, &mut w, &base, &window, (700, 72)).await?;
            assert_eq!(c.gate.state(), InputState::Safe);
        } else {
            arm(&mut c, &mut w, &base, &window).await?;
            xdo(&["key", "F12"])?;
            ensure!(c.tick(&mut w, &base).await?, "F12 should release only");
            assert_eq!(c.gate.state(), InputState::Safe);
            {
                let h = history.lock().unwrap();
                let release = h
                    .iter()
                    .position(|e| *e == (0, Event::Deactivate))
                    .context("Missing owner release")?;
                let activation = h
                    .iter()
                    .position(|e| *e == (1, Event::Activate))
                    .context("Missing new owner activation")?;
                assert!(release < activation);
            }
            click(&mut c, &mut w, &base, &window, (95, 72)).await?;
            until(&mut c, &mut w, &base, |c| {
                c.current().screen.status.can_start() && c.painted.is_some()
            })
            .await?;
            assert!(c.current().input.binding().is_some());
            assert!(c.painted.unwrap().video.is_none());
        }
        c.shutdown(&mut w, false).await?;
        Ok(())
    }
    .await;
    if result.is_err() {
        let _ = c.shutdown(&mut w, true).await;
    }
    drop(w);
    let ca = ha.close().await;
    let cb = hb.close().await;
    result.and(ca).and(cb)
}

#[tokio::test]
#[ignore = "requires a dedicated authenticated Xvfb display and fixture xdotool"]
async fn native_xvfb_combined_base_ordered_owner_and_binding() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Dedicated Xvfb display required"
    );
    for (lost, matched) in [(false, true), (false, false), (true, true)] {
        timeout(Duration::from_secs(35), scenario(lost, matched)).await??;
    }
    println!(
        "NATIVE_X11_COMBINED_BASE_PASS two generated clients; native ordered input; release before promotion; mismatch/lost ACK fail closed; no physical desktop"
    );
    Ok(())
}

#[test]
fn overview_only_selects_real_cards_or_back() {
    let layout = overview::Layout::new(8).unwrap();
    for i in 0..8 {
        let p = layout.card(i).unwrap().preview;
        assert_eq!(
            overview_action(layout, (p.x, p.y), 0),
            Some(Action::Select(i))
        );
    }
    assert_eq!(
        overview_action(layout, (overview::MODE.x, overview::MODE.y), 0),
        None
    );
}

/// Exercise the actual local editor and reviewed map, using pinned QUIC
/// fixtures rather than physical desktop input/capture on other devices.
#[tokio::test]
#[ignore = "requires a dedicated authenticated Xvfb display and fixture xdotool"]
async fn native_xvfb_combined_base_spatial_review() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Dedicated Xvfb display required"
    );
    let base = SecretKey::generate();
    let history = History::default();
    let (a, ha) = fixture(0, &base, history.clone(), [19, 31, 71], false, true).await?;
    let (b, hb) = fixture(1, &base, history.clone(), [71, 29, 13], false, true).await?;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("fixture.vault");
    let saved = directory.path().join("fixture.vault.kvm-topology");
    let mut c = Control::new(vec![a, b])?;
    c.spatial.set_path(&path);
    let mut w = Window::open_visual()?;
    let window = xdo(&[
        "search",
        "--onlyvisible",
        "--name",
        r"^IntraLink CONTROL \| SAFE$",
    ])?;
    ensure!(
        window.lines().count() == 1 && !window.is_empty(),
        "Missing visual window"
    );
    xdo(&["windowfocus", "--sync", &window])?;
    c.present(&mut w).await?;
    let result = async {
        until(&mut c, &mut w, &base, |c| {
            c.entries.iter().all(|e| e.input.status == Lane::Live)
        })
        .await?;
        click(&mut c, &mut w, &base, &window, (600, 26)).await?;
        assert!(c.spatial.editing() && c.gate.state() == InputState::Safe);
        assert!(!saved.exists());
        let before = c.spatial.fixture_rect(1).context("Missing draft CLIENT")?;
        let origin = (before.x + before.w / 2, before.y + before.h / 2);
        mouse(&window, origin)?;
        for _ in 0..3 {
            ensure!(c.tick(&mut w, &base).await?, "Editor closed");
            sleep(TICK).await;
        }
        xdo(&["mousedown", "1"])?;
        ensure!(c.tick(&mut w, &base).await?, "Editor closed while pressed");
        mouse(&window, (origin.0, origin.1 + 18))?;
        xdo(&["mouseup", "1"])?;
        ensure!(c.tick(&mut w, &base).await?, "Editor closed after drop");
        assert_ne!(
            c.spatial.fixture_rect(1).context("Missing moved CLIENT")?,
            before
        );
        click(&mut c, &mut w, &base, &window, (220, 506)).await?;
        assert!(!saved.exists(), "Editing must not write the preference");
        click(&mut c, &mut w, &base, &window, (865, 506)).await?;
        assert!(c.spatial.is_spatial() && !c.spatial.editing() && saved.is_file());
        let bytes = std::fs::read(&saved)?;
        assert!(std::str::from_utf8(&bytes)?.contains("\nREDUCED\n"));
        let local = c.spatial.fixture_rect(0).context("Missing BASE map")?;
        click(&mut c, &mut w, &base, &window, (local.x + 1, local.y + 1)).await?;
        assert!(c.in_overview && c.gate.state() == InputState::Safe);
        let peer = c
            .spatial
            .fixture_rect(2)
            .context("Missing reviewed CLIENT")?;
        click(&mut c, &mut w, &base, &window, (peer.x + 1, peer.y + 1)).await?;
        assert!(!c.in_overview && c.selected == 1 && c.gate.state() == InputState::Safe);
        until(&mut c, &mut w, &base, |c| c.current().frame.is_some()).await?;
        click(&mut c, &mut w, &base, &window, (865, 525)).await?;
        assert!(c.in_overview && c.spatial.is_spatial());
        // A stopped lane invalidates the in-memory review, not the saved preference.
        c.entries[1].input.end(&mut w).await?;
        ensure!(
            c.tick(&mut w, &base).await?,
            "Controller stopped after passive lane ended"
        );
        assert!(!c.spatial.is_spatial() && c.spatial.fixture_rect(2).is_none());
        assert_eq!(std::fs::read(&saved)?, bytes);
        assert!(
            !history
                .lock()
                .unwrap()
                .iter()
                .any(|(_, e)| *e == Event::Activate)
        );
        c.shutdown(&mut w, false).await?;
        Ok::<(), anyhow::Error>(())
    }
    .await;
    if result.is_err() {
        let _ = c.shutdown(&mut w, true).await;
    }
    drop(w);
    let ca = ha.close().await;
    let cb = hb.close().await;
    result.and(ca).and(cb)?;
    println!(
        "NATIVE_X11_SPATIAL_REVIEW_PASS drag, save, map selection, invalidation and no activation"
    );
    Ok(())
}

fn wait_history(history: &History, entry: (usize, Event), seconds: u64) -> Result<()> {
    let start = Instant::now();
    loop {
        if history.lock().unwrap().contains(&entry) {
            return Ok(());
        }
        ensure!(
            start.elapsed() < Duration::from_secs(seconds),
            "Missing physical fixture event: {entry:?}"
        );
        std::thread::sleep(Duration::from_millis(12));
    }
}

fn physical_fixture_driver(history: &History) -> Result<()> {
    let started = Instant::now();
    let window = loop {
        if let Ok(found) = xdo(&[
            "search",
            "--onlyvisible",
            "--name",
            r"^IntraLink PHYSICAL X11 \| SAFE$",
        ]) && found.lines().count() == 1
            && !found.is_empty()
        {
            break found;
        }
        ensure!(
            started.elapsed() < Duration::from_secs(4),
            "Physical fixture window absent"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    xdo(&["windowfocus", "--sync", &window])?;
    // Native physical fullscreen fixture: root 1024x768, centered 960x540 panel.
    mouse(&window, (132, 620))?;
    std::thread::sleep(Duration::from_millis(90));
    xdo(&["click", "1"])?;
    std::thread::sleep(Duration::from_millis(100));
    // Fresh interior approach, exact right edge, then native dwell.
    mouse(&window, (900, 384))?;
    std::thread::sleep(Duration::from_millis(35));
    mouse(&window, (1023, 384))?;
    wait_history(history, (0, Event::Activate), 4)?;
    std::thread::sleep(Duration::from_millis(180));
    // Root cursor is recentered by the source after the first ACK; return
    // across CLIENT 0's left shared edge. Both acts must be acknowledged.
    mouse(&window, (470, 384))?;
    wait_history(history, (0, Event::Deactivate), 4)?;
    std::thread::sleep(Duration::from_millis(170));
    mouse(&window, (80, 384))?;
    std::thread::sleep(Duration::from_millis(35));
    mouse(&window, (0, 384))?;
    wait_history(history, (1, Event::Activate), 4)?;
    std::thread::sleep(Duration::from_millis(180));
    xdo(&["key", "F12"])?;
    wait_history(history, (1, Event::Deactivate), 4)?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires a dedicated authenticated Xvfb display and fixture xdotool"]
async fn native_xvfb_combined_base_physical_edges() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Dedicated Xvfb required"
    );
    let base = SecretKey::generate();
    let history = History::default();
    let (a, ha) = fixture(0, &base, history.clone(), [19, 31, 71], false, true).await?;
    let (b, hb) = fixture(1, &base, history.clone(), [71, 29, 13], false, true).await?;
    let directory = tempfile::tempdir()?;
    let mut c = Control::new(vec![a, b])?;
    c.spatial.set_path(&directory.path().join("physical.vault"));
    let mut w = Window::open_visual()?;
    let window = xdo(&[
        "search",
        "--onlyvisible",
        "--name",
        r"^IntraLink CONTROL \| SAFE$",
    ])?;
    ensure!(
        window.lines().count() == 1 && !window.is_empty(),
        "Missing visual fixture"
    );
    xdo(&["windowfocus", "--sync", &window])?;
    c.present(&mut w).await?;
    let result = async {
        until(&mut c, &mut w, &base, |c| {
            c.entries.iter().all(|e| e.input.status == Lane::Live)
        })
        .await?;
        click(&mut c, &mut w, &base, &window, (600, 26)).await?;
        ensure!(c.spatial.editing(), "Physical layout editor did not open");
        click(&mut c, &mut w, &base, &window, (865, 506)).await?;
        ensure!(
            c.spatial.is_spatial() && !c.spatial.editing(),
            "Physical layout not reviewed"
        );
        assert_eq!(c.gate.state(), InputState::Safe);
        assert!(
            !history
                .lock()
                .unwrap()
                .iter()
                .any(|(_, e)| *e == Event::Activate)
        );
        let reviewed = c.spatial.physical_review(&c.entries)?;
        let topology =
            intralink_core::display_geometry::topology(&reviewed.layout.config.placements)
                .context("Missing fixture topology")?;
        use intralink_core::screen_topology::Edge;
        let right = topology
            .cross(0, Edge::Right, 384)
            .context("Missing right entry")?;
        let left = topology
            .cross(0, Edge::Left, 384)
            .context("Missing left entry")?;
        assert_eq!((right.target, left.target), (1, 2));
        let seen = history.clone();
        let driver = tokio::task::spawn_blocking(move || {
            let result = physical_fixture_driver(&seen);
            if result.is_err() {
                let _ = xdo(&["key", "F12"]);
            }
            result
        });
        // The same SAFE action and native run loop as production.
        let run = timeout(
            Duration::from_secs(24),
            c.action(Action::Physical, &mut w, &base),
        )
        .await;
        let driven = driver.await?;
        ensure!(run??, "Physical phase ended workspace unexpectedly");
        driven?;
        assert_eq!(c.gate.state(), InputState::Safe);
        {
            let events = history.lock().unwrap();
            let transitions = events
                .iter()
                .copied()
                .filter(|(_, e)| matches!(e, Event::Activate | Event::Deactivate))
                .collect::<Vec<_>>();
            assert_eq!(
                transitions,
                vec![
                    (0, Event::Activate),
                    (0, Event::Deactivate),
                    (1, Event::Activate),
                    (1, Event::Deactivate)
                ]
            );
            // Topology::cross deliberately enters one logical pixel inside
            // the destination. Require the exact first acknowledged Move,
            // not an extreme coordinate and not merely any later Move.
            for (index, entry) in [(0, right), (1, left)] {
                let start = events
                    .iter()
                    .position(|e| *e == (index, Event::Activate))
                    .context("Missing activation")?;
                assert_eq!(
                    events.get(start + 1),
                    Some(&(
                        index,
                        Event::Move {
                            x: entry.x,
                            y: entry.y
                        }
                    ))
                );
                let end = events
                    .iter()
                    .position(|e| *e == (index, Event::Deactivate))
                    .context("Missing release")?;
                assert!(start + 1 < end);
            }
        }
        c.shutdown(&mut w, false).await?;
        Ok::<(), anyhow::Error>(())
    }
    .await;
    if result.is_err() {
        let _ = c.shutdown(&mut w, true).await;
    }
    drop(w);
    let ca = ha.close().await;
    let cb = hb.close().await;
    result.and(ca).and(cb)?;
    println!(
        "NATIVE_X11_PHYSICAL_EDGE_PASS reviewed BASE/right CLIENT/BASE/left CLIENT, confirmed ownership, native Xvfb only"
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires dedicated authenticated Xvfb; generated loopback media and memory input only"]
async fn native_xvfb_combined_base_end_ack_loss_closes_workspace() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Dedicated Xvfb required"
    );
    let base = SecretKey::generate();
    let history = History::default();
    let (a, ha) = fixture_with_ack_loss(
        0,
        &base,
        history.clone(),
        [19, 31, 71],
        Some(Event::End),
        true,
    )
    .await?;
    let (b, hb) = fixture(1, &base, history.clone(), [71, 29, 13], false, true).await?;
    let mut c = Control::new(vec![a, b])?;
    let mut w = Window::open_visual()?;
    c.present(&mut w).await?;
    let result = async {
        until(&mut c, &mut w, &base, |c| {
            c.entries.iter().all(|e| e.input.status == Lane::Live)
        })
        .await?;
        c.action(Action::Select(0), &mut w, &base).await?;
        let error = c
            .action(Action::Input, &mut w, &base)
            .await
            .expect_err("End ACK loss must terminate workspace");
        assert!(format!("{error:#}").contains("Input end not acknowledged"));
        assert!(error.is::<crate::desktop::session_notice::InputUnconfirmed>());
        assert_eq!(c.entries[0].input.status, Lane::Failed);
        assert!(c.entries[0].input.slot.is_none());
        assert!(c.shutdown(&mut w, true).await.is_err());
        assert!(c.entries.iter().all(|e| e.input.slot.is_none()));
        assert!(history.lock().unwrap().contains(&(0, Event::End)));
        assert!(
            !history
                .lock()
                .unwrap()
                .iter()
                .any(|(_, e)| *e == Event::Activate)
        );
        Ok::<(), anyhow::Error>(())
    }
    .await;
    if result.is_err() {
        let _ = c.shutdown(&mut w, true).await;
    }
    drop(w);
    for h in [ha, hb] {
        h.screen.close().await;
        h.input.close().await;
        let _ = timeout(Duration::from_secs(5), h.screen_task).await??;
        let _ = timeout(Duration::from_secs(5), h.input_task).await??;
        timeout(Duration::from_secs(5), h.producer).await???;
        timeout(Duration::from_secs(5), h.consumer).await???;
    }
    result?;
    println!(
        "NATIVE_X11_END_ACK_LOSS_PASS failed_end_not_success=true all_lanes_closed=true no_activation=true"
    );
    Ok(())
}
