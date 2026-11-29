//! Native window + real pinned QUIC loopback, generated RGB and memory input.
//! No screen capture or OS input injection.
use super::*;
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, VideoConfig},
    input::State,
    media::{MAX_DELTA_BYTES, encode_keyframe},
};
use intralink_transport::{
    desktop::{Capture, CaptureRequest, bind_bound_view, serve_bound_view},
    input::{Delivery, bind_input_bound, serve_input_bound},
};
use std::{
    net::SocketAddr,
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
) -> Result<(Entry, Hosts)> {
    fixture_with_ack_loss(
        index,
        base,
        history,
        color,
        fail_release.then_some(Event::Deactivate),
    )
    .await
}

async fn fixture_with_ack_loss(
    index: usize,
    base: &SecretKey,
    history: History,
    color: [u8; 3],
    fail_ack: Option<Event>,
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
    let route = Route::new("127.0.0.1", ia.port())?;
    let mut entry = Entry::new(
        target,
        Some(route),
        if index == 0 {
            Canvas::new()
        } else {
            Canvas::empty()
        },
    );
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let listener = screen.clone();
    let screen_task = tokio::spawn(async move {
        serve_bound_view(&listener, approved, config, source, binding).await
    });
    let producer = tokio::spawn(async move {
        let mut previous = None;
        while let Some(request) = requests.recv().await {
            let selected = request.desktop_config.context("Missing fixture profile")?;
            let mut data = request.buffer;
            let response = if previous != Some(selected) {
                let rgb = color.repeat(selected.width() as usize * selected.height() as usize);
                assert!(
                    encode_keyframe(selected, &rgb, &mut data, MAX_DELTA_BYTES)
                        .map_err(|e| anyhow::anyhow!("{e:?}"))?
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
    let input_task =
        tokio::spawn(
            async move { serve_input_bound(&listener, approved, 30, sink, binding).await },
        );
    let consumer = tokio::spawn(async move {
        let mut state = State::default();
        while let Some(d) = deliveries.recv().await {
            state.commit(d.record)?;
            if d.record.event != Event::Heartbeat {
                history.lock().unwrap().push((index, d.record.event));
            }
            if fail_ack == Some(d.record.event) {
                // The host applied the event but intentionally loses the ACK.
                drop(d.accepted);
                break;
            }
            ensure!(d.accepted.send(Ok(())).is_ok(), "Fixture ACK dropped");
        }
        assert!(!state.active());
        Ok::<(), anyhow::Error>(())
    });
    entry.viewer.screen.start(&entry.target, base).await?;
    if index != 0 {
        entry.priority(ViewPriority::Background);
    }
    let endpoint = bind_workspace_controller(base.clone()).await?;
    entry.viewer.input.slot = Some(crate::input_slots::fixture_slot(
        &endpoint,
        entry.target.name.clone(),
        entry.target.identity,
        ia,
        true,
    ));
    entry.viewer.input.endpoint = Some(endpoint);
    entry.viewer.input.status = Lane::Connecting;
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

async fn event(slot: &Slot, event: Event) -> Result<()> {
    let (ack, accepted) = oneshot::channel();
    slot.pulse()?;
    slot.queue(event, Some(ack))?;
    timeout(Duration::from_secs(2), accepted).await??;
    Ok(())
}

async fn activate_generated(entry: &mut Entry, window: &Window) -> Result<()> {
    let region = entry
        .viewer
        .region(window)
        .context("Missing presented bound region")?;
    assert!(entry.viewer.gate.arm(region));
    let slot = entry
        .viewer
        .input
        .slot
        .as_ref()
        .context("Missing input fixture")?;
    event(slot, Event::Activate).await?;
    event(slot, Event::Move { x: 1234, y: 5678 }).await?;
    assert!(entry.viewer.gate.acknowledge(region));
    Ok(())
}

fn assert_color(entry: &Entry, color: u32) -> Result<()> {
    let image = canvas::image_rect(entry.viewer.frame.context("Missing frame")?).unwrap();
    assert_eq!(
        entry.viewer.canvas.pixels[image.y * canvas::WIDTH + image.x],
        color
    );
    Ok(())
}

async fn await_workspace(entries: &mut [Entry], overview: &mut Overview) -> Result<()> {
    timeout(Duration::from_secs(5), async {
        loop {
            for entry in entries.iter_mut() {
                entry.reap_passive().await;
            }
            render(overview, entries, 0);
            if entries
                .iter()
                .all(|e| e.viewer.matched() && !e.viewer.screen.stale())
            {
                break;
            }
            sleep(TICK).await;
        }
    })
    .await?;
    Ok(())
}

async fn scenario(window: &mut Window, fail_release: bool) -> Result<()> {
    let base = SecretKey::generate();
    let history = History::default();
    let (a, ha) = fixture(0, &base, history.clone(), [19, 31, 71], fail_release).await?;
    let (b, hb) = fixture(1, &base, history.clone(), [71, 29, 13], false).await?;
    let mut entries = vec![a, b];
    let mut selection = Selection::new(2).unwrap();
    let mut overview = Overview::new(2).unwrap();
    await_workspace(&mut entries, &mut overview).await?;
    let directory = tempfile::tempdir()?;
    let mut panel = Panel::default();
    let before = panel.sync(&entries);
    assert!(before.ready && !before.reviewed && !before.map);
    panel.review_fixture(&directory.path().join("fixture.vault"), &base, &entries)?;
    let reviewed = panel.sync(&entries);
    assert!(reviewed.ready && reviewed.reviewed && reviewed.map);
    overview.clear();
    overview.begin_control();
    panel.paint(&mut overview, &entries, 0, reviewed);
    window
        .update_with_buffer(overview.pixels(), overview::WIDTH, overview::HEIGHT)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    choose_slot(&mut entries, &mut selection, 0, window)?;
    assert_color(&entries[0], 0x131f47)?;
    assert!(entries[1].viewer.canvas.pixels.is_empty());
    activate_generated(&mut entries[0], window).await?;
    assert!(!selection.open(entries[0].viewer.gate.state(), false));
    // Actual production admission must reject the physical phase while
    // the visual gate owns input, before any native source is opened.
    assert!(
        panel
            .physical(&mut entries, &mut overview, window)
            .await
            .is_err()
    );
    assert!(entries.iter().all(|e| e.viewer.input.slot.is_some()));
    entries[0].viewer.disarm(window).await;
    assert_eq!(entries[0].viewer.unsafe_input, fail_release);
    let after = panel.sync(&entries);
    assert_eq!(after.ready, !fail_release);
    assert_eq!(after.reviewed, !fail_release);
    if fail_release {
        assert!(!selection.open(entries[0].viewer.gate.state(), true));
        assert!(choose_slot(&mut entries, &mut selection, 1, window).is_err());
        assert_eq!(selection.selected, 0);
    } else {
        assert!(selection.open(entries[0].viewer.gate.state(), false));
        entries[0].priority(ViewPriority::Background);
        choose_slot(&mut entries, &mut selection, 1, window)?;
        assert_color(&entries[1], 0x471d0d)?;
        assert!(entries[0].viewer.canvas.pixels.is_empty());
        assert_eq!(entries[1].viewer.gate.state(), InputState::Safe);
        assert!(entries[1].viewer.matched());
        assert_eq!(
            history.lock().unwrap().as_slice(),
            &[
                (0, Event::Activate),
                (0, Event::Move { x: 1234, y: 5678 }),
                (0, Event::Deactivate)
            ]
        );
        activate_generated(&mut entries[1], window).await?;
        entries[1].viewer.disarm(window).await;
        assert!(panel.sync(&entries).reviewed);
        // Disconnect only this input lane; geometry review becomes stale
        // even though the other pinned input and video workers still exist.
        entries[1].viewer.input.end(window).await?;
        let stale = panel.sync(&entries);
        assert!(!stale.ready && !stale.reviewed && !stale.map);
        assert!(entries[0].viewer.input.display().is_some());
        assert!(entries[0].viewer.screen.worker.is_some());
    }
    for entry in &mut entries {
        entry.viewer.screen.stop();
    }
    for entry in &mut entries {
        entry.viewer.input.end(window).await?;
        entry.viewer.screen.close().await;
    }
    for (i, h) in [ha, hb].into_iter().enumerate() {
        let _ = h.screen_task.await?;
        if fail_release && i == 0 {
            assert!(h.input_task.await?.is_err());
        } else {
            h.input_task.await??;
        }
        h.consumer.await??;
        h.producer.await??;
        h.screen.close().await;
        h.input.close().await;
    }
    let records = history.lock().unwrap();
    let activation: Vec<_> = records
        .iter()
        .filter(|(_, e)| *e == Event::Activate)
        .map(|(i, _)| *i)
        .collect();
    assert_eq!(activation, if fail_release { vec![0] } else { vec![0, 1] });
    if !fail_release {
        let released = records
            .iter()
            .position(|x| *x == (0, Event::Deactivate))
            .unwrap();
        let next = records
            .iter()
            .position(|x| *x == (1, Event::Activate))
            .unwrap();
        assert!(released < next);
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires local native graphical desktop; generated loopback media and memory input only"]
async fn native_multi_client_workspace_releases_before_switch_and_blocks_lost_ack() -> Result<()> {
    let mut window = Window::new(
        "IntraLink | Generated workspace fixture",
        960,
        540,
        WindowOptions {
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    window.set_target_fps(0);
    for fail_release in [false, true] {
        timeout(Duration::from_secs(20), scenario(&mut window, fail_release)).await??;
    }
    println!(
        "NATIVE_MULTI_CLIENT_PASS distinct bound pixels; saved spatial map; physical admission blocked with visual owner; acknowledged release; lost ACK and disconnect invalidate review; no native input"
    );
    Ok(())
}

/// A later selected slot must release before the first passive End.
#[tokio::test]
#[ignore = "requires local native graphical desktop; generated loopback media and memory input only"]
async fn native_workspace_shutdown_releases_selected_owner_first() -> Result<()> {
    let mut window = Window::new(
        "IntraLink | Generated shutdown fixture",
        960,
        540,
        WindowOptions {
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    window.set_target_fps(0);
    timeout(Duration::from_secs(20), async {
        let base = SecretKey::generate();
        let history = History::default();
        let (a,ha) = fixture(0,&base,history.clone(),[19,31,71],false).await?;
        let (b,hb) = fixture(1,&base,history.clone(),[71,29,13],false).await?;
        let mut entries = vec![a,b];
        let mut overview = Overview::new(2).unwrap();
        await_workspace(&mut entries,&mut overview).await?;
        let mut selection = Selection::new(2).unwrap();
        choose_slot(&mut entries,&mut selection,1,&mut window)?;
        activate_generated(&mut entries[1],&window).await?;
        shutdown(&mut entries,1,&mut window,false).await?;
        for h in [ha,hb] {
            let _ = h.screen_task.await?;
            h.input_task.await??;
            h.consumer.await??;
            h.producer.await??;
            h.screen.close().await;
            h.input.close().await;
        }
        let records = history.lock().unwrap();
        let release = records.iter().position(|e| *e == (1,Event::Deactivate)).context("No owner release")?;
        let passive = records.iter().position(|e| *e == (0,Event::End)).context("No passive End")?;
        assert!(release < passive);
        assert_eq!(records.iter().filter(|(_,e)| *e==Event::Activate).count(),1);
        println!("NATIVE_SHUTDOWN_OWNER_FIRST_PASS selected slot released before passive End; no native injection");
        Ok::<(),anyhow::Error>(())
    }).await??;
    Ok(())
}

#[tokio::test]
#[ignore = "requires local native graphical desktop; generated loopback media and memory input only"]
async fn native_workspace_end_ack_loss_is_terminal() -> Result<()> {
    let mut window = Window::new(
        "IntraLink | Generated End ACK fixture",
        960,
        540,
        WindowOptions {
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    window.set_target_fps(0);
    timeout(Duration::from_secs(20), async {
        let base = SecretKey::generate();
        let history = History::default();
        let (a, ha) = fixture_with_ack_loss(0, &base, history.clone(), [19, 31, 71], Some(Event::End)).await?;
        let (b, hb) = fixture(1, &base, history.clone(), [71, 29, 13], false).await?;
        let mut entries = vec![a,b];
        let mut overview = Overview::new(2).unwrap();
        await_workspace(&mut entries, &mut overview).await?;
        let mut selection = Selection::new(2).unwrap();
        choose_slot(&mut entries, &mut selection, 0, &mut window)?;
        let entry = &mut entries[0];
        let error = entry.viewer.handle(Action::Input, &mut window, &entry.target, entry.route.as_ref(), &base).await.expect_err("End ACK loss must terminate viewer");
        assert!(format!("{error:#}").contains("Input end not acknowledged"));
        assert!(error.is::<crate::desktop::session_notice::InputUnconfirmed>());
        assert!(entry.viewer.unsafe_input);
        assert_eq!(entry.viewer.input.status, Lane::Failed);
        assert!(entry.viewer.input.slot.is_none());
        assert!(entry.viewer.handle(Action::Arm, &mut window, &entry.target, entry.route.as_ref(), &base).await.is_err());
        assert!(shutdown(&mut entries, 0, &mut window, true).await.is_err());
        assert!(entries.iter().all(|e| e.viewer.input.slot.is_none()));
        for h in [ha,hb] {
            h.screen.close().await;
            h.input.close().await;
            let _ = h.screen_task.await?;
            let _ = h.input_task.await?;
            h.consumer.await??;
            h.producer.await??;
        }
        assert!(history.lock().unwrap().contains(&(0, Event::End)));
        assert!(!history.lock().unwrap().iter().any(|(_, e)| *e == Event::Activate));
        println!("NATIVE_WINDOWS_END_ACK_LOSS_PASS failed_end_not_success=true rearm_blocked=true all_lanes_closed=true");
        Ok::<(), anyhow::Error>(())
    }).await??;
    Ok(())
}
