//! Production workspace worker, real JPEG and authenticated v14; no OS IO.
use super::*;
use crate::desktop::codec::Encoder;
use intralink_core::{
    adaptive::ViewProtocol,
    desktop::{CodecMode, REQUEST_BYTES, VideoConfig, ack, frame_header},
    display_binding::{BINDING_BYTES, DisplayBinding},
    display_geometry::Display,
    media::JPEG_TAG,
    profile_limits::{self, LIMIT_BYTES, ReceiverLimits, SELECTION_BYTES},
};
use intralink_transport::desktop::{Capture, bind_parallel_bound_view};
use iroh::SecretKey;
use tokio::time::timeout;

#[tokio::test]
async fn parallel_workspace_ack_follows_decode_and_rejects_malformed_jpeg() -> Result<()> {
    let host = bind_parallel_bound_view(SecretKey::generate(), "127.0.0.1:0".parse()?).await?;
    let endpoint = bind_workspace_controller(SecretKey::generate()).await?;
    let address = host
        .bound_sockets()
        .into_iter()
        .find(std::net::SocketAddr::is_ipv4)
        .context("Missing generated IPv4 socket")?;
    let config = VideoConfig::new(540, 30, 75, 10)
        .context("JPEG profile")?
        .with_mode(CodecMode::Jpeg);
    let binding = DisplayBinding::new(
        [15; 32],
        3,
        Display {
            width: 1920,
            height: 1080,
            scale: 100,
            rotation: 0,
        },
    )
    .context("Fixture binding")?;
    let target = Target {
        name: "generated v14".into(),
        identity: host.id(),
        route: Some(Route::new("127.0.0.1", address.port())?),
        mode: ViewMode::new(CodecMode::Jpeg, ViewProtocol::Bounded)
            .with_display_binding()
            .with_parallel_media(),
    };
    let session = start(
        &target,
        endpoint.clone(),
        ViewPriority::Foreground,
        None,
        None,
    );
    let surface = session.surface.clone();
    let view = session.task;
    let mut previous = None;
    let peer = async {
        let connection = host.accept().await.context("Missing peer")?.await?;
        ensure!(
            connection.remote_id() == endpoint.id(),
            "Wrong pinned viewer"
        );
        let (mut tx, mut rx) = connection.accept_bi().await?;
        let mut request = [0; REQUEST_BYTES];
        rx.read_exact(&mut request).await?;
        assert_eq!(request, ViewProtocol::Bounded.request(CodecMode::Jpeg));
        let mut limits = [0; LIMIT_BYTES];
        rx.read_exact(&mut limits).await?;
        assert_eq!(ReceiverLimits::decode(limits), Some(ReceiverLimits::MAX));
        let selected = profile_limits::selection(config, config);
        tx.write_all(&selected).await?;
        let mut confirmation = [0; SELECTION_BYTES];
        rx.read_exact(&mut confirmation).await?;
        assert_eq!(confirmation, selected);
        tx.write_all(&binding.encode()).await?;
        let mut echoed = [0; BINDING_BYTES];
        rx.read_exact(&mut echoed).await?;
        assert_eq!(echoed, binding.encode());
        let mut lane = connection.open_uni().await?;
        lane.write_all(b"ILVIEW14").await?;
        lane.write_all(&binding.encode()).await?;
        let mut encoder = Encoder::new(config);
        let image = image::RgbaImage::from_pixel(
            config.width(),
            config.height(),
            image::Rgba([40, 90, 160, 255]),
        );
        let Capture::Frame(valid) = encoder.encode(&image, Vec::new())? else {
            anyhow::bail!("Missing JPEG");
        };
        assert_eq!(valid[0], JPEG_TAG);
        let malformed = vec![JPEG_TAG, 0xff, 0xd8, 0xff, 0xd9];
        for (sequence, data) in [(1u32, valid), (2, malformed)] {
            let first = data.len().div_ceil(2);
            tx.write_all(&frame_header(data.len()).unwrap()).await?;
            tx.write_all(&540u16.to_be_bytes()).await?;
            tx.write_all(&data[..first]).await?;
            lane.write_all(&sequence.to_be_bytes()).await?;
            lane.write_all(&(first as u32).to_be_bytes()).await?;
            lane.write_all(&((data.len() - first) as u32).to_be_bytes())
                .await?;
            lane.write_all(&data[first..]).await?;
            let mut received = [0; 4];
            if sequence == 1 {
                timeout(Duration::from_secs(5), rx.read_exact(&mut received)).await??;
                assert_eq!(received, ack(1).unwrap());
                // The first receipt must follow decoder publication, not queue admission.
                let image = surface
                    .lock()
                    .unwrap()
                    .snapshot_after(0)
                    .context("ACK preceded decode")?;
                assert_eq!(image.sequence(), 1);
                assert_eq!(image.dimensions(), (960, 540));
                previous = Some(image);
            } else {
                assert!(
                    timeout(Duration::from_secs(5), rx.read_exact(&mut received))
                        .await?
                        .is_err()
                );
            }
        }
        Ok::<_, anyhow::Error>(())
    };
    let result = timeout(Duration::from_secs(20), async { tokio::join!(peer, view) }).await;
    endpoint.close().await;
    host.close().await;
    let (sent, received) = result?;
    sent?;
    assert!(received?.is_err());
    let surface = surface.lock().unwrap();
    assert!(surface.is_invalidated());
    assert!(surface.snapshot_after(0).is_none());
    let previous = previous.context("Missing previously published snapshot")?;
    assert_eq!(previous.sequence(), 1);
    assert_eq!(previous.dimensions(), (960, 540));
    assert_eq!(previous.pixels().len(), 960 * 540);
    for pixel in [
        previous.pixels()[0],
        previous.pixels()[previous.pixels().len() - 1],
    ] {
        for (shift, channel) in [16, 8, 0].into_iter().zip([40u8, 90, 160]) {
            assert!((((pixel >> shift) & 255) as u8).abs_diff(channel) <= 4);
        }
    }
    Ok(())
}
