//! Explicit generated-data Android combined JNI fixture. No OS capture/input.
use anyhow::{Context, Result, ensure};
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, ViewPriority},
    input::{Event, Key},
    media::{LOSSLESS_KEYFRAME_TAG, TILE_TAG, apply_delta, apply_keyframe},
    profile_limits::ReceiverLimits,
};
use intralink_transport::{
    desktop::{ViewMode, view_bound_online},
    input::InputConnection,
    online::{NativeAppScopes, RelayRoute},
};
use iroh::{EndpointId, SecretKey};
use std::{
    io::{self, Write},
    time::Duration,
};
use tokio::{sync::oneshot, time::timeout};

fn fixture_pixels(pixels: &[u32], marker: bool) -> bool {
    pixels.len() == 960 * 540
        && pixels.iter().enumerate().all(|(i, pixel)| {
            let wanted = if marker && i / 960 < 32 && i % 960 < 32 {
                0x535353
            } else {
                0x2a2a2a
            };
            *pixel == wanted
        })
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [flag, origin] = args.as_slice() else {
        anyhow::bail!("Supply --native HTTPS_ORIGIN for an explicitly approved fixture");
    };
    ensure!(flag == "--native", "Native route required");
    let origin: RelayRoute = origin.parse()?;
    let origin = origin.native_peer();
    let endpoint = origin
        .bind_native_app(SecretKey::generate(), NativeAppScopes::default())
        .await?;
    println!("SHARED_BASE_ID {}", endpoint.id());
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    let peer: EndpointId = line.trim().parse()?;
    ensure!(
        peer != endpoint.id() && peer.to_string() == line.trim(),
        "Invalid fixture peer"
    );
    let (first, first_frame) = oneshot::channel();
    let mut first = Some(first);
    let mut pixels = Vec::new();
    let mut binding = None;
    let mut changed = false;
    let mut verified = 0u32;
    let mode = ViewMode::new(CodecMode::Compact, ViewProtocol::Bounded)
        .with_limits(ReceiverLimits::new(540, 10).context("Fixture limits")?)
        .with_display_binding();
    let screen = view_bound_online(
        &endpoint,
        peer,
        &origin,
        mode,
        Vec::new,
        |frame| {
            let result = (|| {
                ensure!(
                    frame.config.width() == 960 && frame.config.height() == 540,
                    "Wrong fixture size"
                );
                let current = frame.binding.context("Missing screen binding")?;
                ensure!(
                    current.display().width == 960 && current.display().height == 540,
                    "Wrong fixture binding"
                );
                if let Some(previous) = binding {
                    ensure!(previous == current, "Screen binding changed");
                }
                binding = Some(current);
                match frame.payload.first().copied() {
                    Some(LOSSLESS_KEYFRAME_TAG) => {
                        apply_keyframe(frame.config, &frame.payload, &mut pixels)
                    }
                    Some(TILE_TAG) => apply_delta(frame.config, &frame.payload, &mut pixels),
                    _ => anyhow::bail!(
                        "Generated low-complexity fixture requires exact lossless media"
                    ),
                }
                .map_err(|e| anyhow::anyhow!("Fixture decode: {e:?}"))?;
                ensure!(pixels.len() == 960 * 540, "Wrong pixel count");
                let marker = pixels[0] == 0x535353;
                ensure!(!changed || marker, "Screen regressed after canvas closure");
                ensure!(fixture_pixels(&pixels, marker), "Generated screen mismatch");
                if let Some(first) = first.take() {
                    ensure!(!marker, "Unexpected early completion marker");
                    first
                        .send(())
                        .map_err(|_| anyhow::anyhow!("Canvas witness dropped"))?;
                }
                changed |= marker;
                verified += 1;
                Ok(())
            })();
            std::future::ready(result)
        },
        |_| ViewPriority::Foreground,
    );
    let canvas = async {
        // Do not leave the input connection idle while the screen is still
        // negotiating. The first exact frame witnesses concurrent readiness.
        timeout(Duration::from_secs(12), first_frame).await??;
        let mut conn = InputConnection::connect_native_canvas(&endpoint, peer, &origin).await?;
        ensure!(
            conn.binding().is_none() && conn.display().is_none(),
            "Physical input binding forbidden"
        );
        let key = Key::new(4).context("Fixture key")?;
        for event in [
            Event::Activate,
            Event::Move { x: 48000, y: 41000 },
            Event::Key { key, down: true },
            Event::Key { key, down: false },
            Event::Wheel {
                horizontal: true,
                steps: -2,
            },
            Event::Heartbeat,
            Event::Deactivate,
            Event::End,
        ] {
            conn.send_with_budget(event, Duration::from_millis(500))
                .await?;
        }
        ensure!(!conn.active(), "Input remained active");
        Ok::<(), anyhow::Error>(())
    };
    let result = timeout(Duration::from_secs(35), async {
        tokio::try_join!(screen, canvas)
    })
    .await;
    endpoint.close().await;
    let (stats, ()) = result.context("Shared fixture deadline")??;
    ensure!(
        changed && verified >= 2 && stats.frames == verified as usize,
        "No verified screen update following canvas End"
    );
    println!(
        "SHARED_BASE_PASSED frames={} records=8 canvas_then_screen=true exact_pixels=true",
        stats.frames
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::{
        desktop::VideoConfig,
        portable_capture::{Decision, Encoder},
        quality::ReceiptPressure,
    };

    #[test]
    fn exact_fixture_uses_production_compact_encoder() -> Result<()> {
        let config = VideoConfig::new(540, 10, 75, 15)
            .context("Fixture config")?
            .with_mode(CodecMode::Compact);
        let mut encoder = Encoder::new(config);
        let mut rgba = [42, 42, 42, 255].repeat(960 * 540);
        let mut payload = Vec::new();
        let mut pixels = Vec::new();
        for marker in [false, true] {
            if marker {
                for row in 0..32 {
                    for col in 0..32 {
                        let i = (row * 960 + col) * 4;
                        rgba[i..i + 4].copy_from_slice(&[83, 83, 83, 255]);
                    }
                }
            }
            let decision = encoder
                .prepare(&rgba, ReceiptPressure::Low, &mut payload)
                .map_err(|error| anyhow::anyhow!("{error:?}"))?;
            assert_eq!(decision, Decision::Encoded);
            encoder
                .commit(decision, &mut payload, None)
                .map_err(|error| anyhow::anyhow!("{error:?}"))?;
            match payload[0] {
                LOSSLESS_KEYFRAME_TAG => apply_keyframe(config, &payload, &mut pixels),
                TILE_TAG => apply_delta(config, &payload, &mut pixels),
                _ => anyhow::bail!("Fixture must be lossless"),
            }
            .map_err(|error| anyhow::anyhow!("{error:?}"))?;
            assert!(fixture_pixels(&pixels, marker));
            assert!(!fixture_pixels(&pixels, !marker));
        }
        assert_eq!(
            encoder.prepare(&rgba, ReceiptPressure::Low, &mut payload),
            Ok(Decision::Repeat)
        );
        pixels[959] ^= 1;
        assert!(!fixture_pixels(&pixels, true));
        Ok(())
    }
}
