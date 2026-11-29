//! Real JPEG codec over the existing authenticated bounded desktop protocol.
//! Generated images only: no native capture, input or presentation authority.
use super::{Decoder, Encoder};
use anyhow::{Context, Result, ensure};
use image::{Rgba, RgbaImage};
use intralink_core::{
    adaptive::{ViewProtocol, config_at_height},
    desktop::{CodecMode, VideoConfig, ViewPriority},
    display_binding::DisplayBinding,
    display_geometry::Display,
    media::JPEG_TAG,
};
use intralink_transport::{
    bind,
    desktop::{
        Capture, CaptureRequest, ViewMode, bind_parallel_bound_view, bind_view_with_protocol,
        serve_parallel_bound_view, serve_view_with_protocol, view_with_observations,
    },
};
use iroh::SecretKey;
use std::{future::ready, net::SocketAddr, time::Duration};
use tokio::{sync::mpsc, time::timeout};

const PROTOCOL: ViewProtocol = ViewProtocol::Bounded;
const HEIGHTS: [u16; 3] = [1080, 720, 1080];
const RECORDS: usize = 33;

fn color(tier: usize, phase: usize) -> [u8; 3] {
    [40 + tier as u8 * 45, 90 + phase as u8 * 35, 160]
}

#[tokio::test]
async fn authenticated_jpeg_profile_transitions_decode_before_receipt() -> Result<()> {
    jpeg_transitions(false).await
}

#[tokio::test]
async fn parallel_bound_jpeg_profile_transitions_decode_before_receipt() -> Result<()> {
    jpeg_transitions(true).await
}

async fn jpeg_transitions(parallel: bool) -> Result<()> {
    let binding = DisplayBinding::new(
        [13; 32],
        1,
        Display {
            width: 1920,
            height: 1080,
            scale: 100,
            rotation: 0,
        },
    )
    .context("Test binding")?;
    let ceiling = VideoConfig::new(1080, 60, 75, 60).context("JPEG test profile")?;
    let mut encoder = Encoder::new(ceiling);
    let mut tiers = Vec::new();
    for (tier, height) in HEIGHTS.into_iter().enumerate() {
        let config = config_at_height(ceiling, height).context("JPEG test geometry")?;
        encoder.reconfigure(config)?;
        let mut frames = Vec::new();
        for phase in 0..2 {
            let [r, g, b] = color(tier, phase);
            let frame =
                RgbaImage::from_pixel(config.width(), config.height(), Rgba([r, g, b, 255]));
            let Capture::Frame(payload) = encoder.encode(&frame, Vec::new())? else {
                anyhow::bail!("JPEG transition failed to produce a keyframe");
            };
            ensure!(payload[0] == JPEG_TAG, "Expected real JPEG keyframe");
            frames.push(payload);
        }
        tiers.push(frames);
    }
    let host = if parallel {
        bind_parallel_bound_view(SecretKey::generate(), "127.0.0.1:0".parse()?).await?
    } else {
        bind_view_with_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, PROTOCOL).await?
    };
    let mode = ViewMode::new(CodecMode::Jpeg, PROTOCOL);
    let mode = if parallel {
        mode.with_display_binding().with_parallel_media()
    } else {
        mode
    };
    let viewer = bind(SecretKey::generate(), "127.0.0.1:0".parse()?, false).await?;
    let address = host
        .bound_sockets()
        .into_iter()
        .find(SocketAddr::is_ipv4)
        .context("Missing loopback address")?;
    let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
    let producer = async {
        for index in 0..RECORDS {
            let request = requests.recv().await.context("Missing JPEG demand")?;
            ensure!(
                request.desktop_config == Some(ceiling),
                "Negotiation changed"
            );
            let tier = index / 16;
            let mut payload = request.buffer;
            payload.clear();
            payload.extend_from_slice(&tiers[tier][index % 2]);
            ensure!(
                request
                    .reply
                    .send(Ok(Capture::AdaptiveFrame {
                        height: HEIGHTS[tier],
                        data: payload,
                    }))
                    .is_ok(),
                "JPEG demand canceled"
            );
        }
        let request = requests.recv().await.context("Missing End demand")?;
        ensure!(request.reply.send(Ok(Capture::End)).is_ok(), "End canceled");
        Ok::<(), anyhow::Error>(())
    };
    let mut decoder = Decoder::default();
    let mut pixels = Vec::new();
    let mut decoded = 0;
    let receiver = view_with_observations(
        &viewer,
        host.id(),
        std::slice::from_ref(&address),
        mode,
        Vec::new,
        |frame| {
            let result = (|| -> Result<()> {
                let tier = decoded / 16;
                let config =
                    config_at_height(ceiling, HEIGHTS[tier]).context("Expected profile")?;
                ensure!(
                    frame.sequence == decoded + 1 && frame.config == config,
                    "JPEG sequence/profile mismatch"
                );
                ensure!(
                    frame.binding == parallel.then_some(binding),
                    "JPEG display binding mismatch"
                );
                decoder.decode_into_protocol(config, &frame.payload, &mut pixels, PROTOCOL)?;
                ensure!(
                    pixels.len() == (config.width() * config.height()) as usize,
                    "JPEG canvas extent mismatch"
                );
                let expected = color(tier, decoded % 2);
                // JPEG is lossy. Independently check generated colors with a
                // small channel tolerance instead of exact byte comparison.
                for pixel in [
                    pixels[0],
                    pixels[pixels.len() / 2],
                    pixels[pixels.len() - 1],
                ] {
                    for (shift, channel) in [16, 8, 0].into_iter().zip(expected) {
                        ensure!(
                            (((pixel >> shift) & 255) as u8).abs_diff(channel) <= 4,
                            "JPEG color mismatch"
                        );
                    }
                }
                decoded += 1;
                Ok(())
            })();
            ready(result)
        },
        |_| ViewPriority::Foreground,
    );
    let result = timeout(Duration::from_secs(80), async {
        tokio::try_join!(
            async {
                if parallel {
                    serve_parallel_bound_view(&host, viewer.id(), ceiling, source, binding).await
                } else {
                    serve_view_with_protocol(&host, viewer.id(), ceiling, source, PROTOCOL).await
                }
            },
            receiver,
            producer,
        )
    })
    .await;
    viewer.close().await;
    host.close().await;
    let (sent, received, ()) = result??;
    assert_eq!(sent, received);
    assert_eq!(received.frames, RECORDS);
    assert_eq!(decoded, RECORDS);
    Ok(())
}
