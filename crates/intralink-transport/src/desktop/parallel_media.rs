//! Direct v14: one pinned QUIC connection, two persistent ordered media
//! streams and the existing control/receipt window. No extra per-frame
//! round trip, no extra credit, no repair or fallback on lane failure.
use super::*;
use intralink_core::{display_binding::BINDING_BYTES, media::JPEG_TAG};
use iroh::endpoint::{RecvStream, SendStream};

pub const PARALLEL_VIEW_ALPN: &[u8] = b"intralink/view/14-bound-streams";
const LANE_MAGIC: &[u8; 8] = b"ILVIEW14";
const SETUP_BYTES: usize = LANE_MAGIC.len() + BINDING_BYTES;
const HEADER_BYTES: usize = 12;

// Loopback is used only for explicit local diagnostics; production KVM
// additionally requires an assigned private IPv4 address and nonzero port.
pub(super) fn allowed_address(address: SocketAddr) -> bool {
    matches!(address.ip(), std::net::IpAddr::V4(ip) if ip.is_private() || ip.is_loopback())
}

fn setup(binding: DisplayBinding) -> [u8; SETUP_BYTES] {
    let mut out = [0; SETUP_BYTES];
    out[..LANE_MAGIC.len()].copy_from_slice(LANE_MAGIC);
    out[LANE_MAGIC.len()..].copy_from_slice(&binding.encode());
    out
}

// The ordered primary header determines the only valid secondary extent.
// Sequence includes repeat/no-update records, so stale lane data is rejected.
fn extent(sequence: usize, total: usize) -> Result<(usize, [u8; HEADER_BYTES])> {
    ensure!(
        sequence > 0
            && sequence <= intralink_core::desktop::MAX_FRAMES
            && (2..=intralink_core::desktop::MAX_FRAME_BYTES).contains(&total),
        "Invalid parallel media record"
    );
    let first = total.div_ceil(2);
    let mut header = [0; HEADER_BYTES];
    header[..4].copy_from_slice(&(sequence as u32).to_be_bytes());
    header[4..8].copy_from_slice(&(first as u32).to_be_bytes());
    header[8..].copy_from_slice(&((total - first) as u32).to_be_bytes());
    Ok((first, header))
}

// Only the negotiated persistent streams belong to v14. Extra peer
// streams are not another media lane or a grant. The normal IO loop owns
// connection-close handling, including a successful End race.
pub(super) async fn guard_streams<T>(
    enabled: bool,
    connection: &Connection,
    work: impl std::future::Future<Output = Result<T>>,
) -> Result<T> {
    if !enabled {
        return work.await;
    }
    let unexpected = async {
        tokio::select! {
            stream = connection.accept_uni() => {
                ensure!(stream.is_err(), "Unexpected v14 unidirectional stream");
            }
            stream = connection.accept_bi() => {
                ensure!(stream.is_err(), "Unexpected v14 bidirectional stream");
            }
        }
        // A normal connection close is not an extra-stream violation.
        std::future::pending::<Result<T>>().await
    };
    tokio::select! {
        biased;
        result = unexpected => result,
        result = work => result,
    }
}

pub(super) struct Sender(SendStream);

impl Sender {
    pub(super) async fn open(connection: &Connection, binding: DisplayBinding) -> Result<Self> {
        let stream = timeout(IO_LIMIT, async {
            let mut stream = connection.open_uni().await?;
            stream.write_all(&setup(binding)).await?;
            Ok::<_, anyhow::Error>(stream)
        })
        .await
        .context("Parallel media setup timed out")??;
        Ok(Self(stream))
    }

    /// Caller owns the complete payload and one reserved existing credit.
    /// The primary control stream carries the first canonical extent.
    pub(super) async fn write(
        &mut self,
        primary: &mut SendStream,
        sequence: usize,
        data: &[u8],
    ) -> Result<()> {
        let (first, header) = extent(sequence, data.len())?;
        ensure!(data[0] == JPEG_TAG, "Parallel media requires JPEG keyframe");
        let (left, right) = data.split_at(first);
        tokio::try_join!(
            async {
                primary.write_all(left).await?;
                Ok::<_, anyhow::Error>(())
            },
            async {
                self.0.write_all(&header).await?;
                self.0.write_all(right).await?;
                Ok::<_, anyhow::Error>(())
            },
        )?;
        Ok(())
    }

    pub(super) fn finish(mut self) -> Result<()> {
        self.0.finish()?;
        Ok(())
    }
}

pub(super) struct Receiver(RecvStream);

impl Receiver {
    pub(super) async fn accept(connection: &Connection, binding: DisplayBinding) -> Result<Self> {
        let stream = timeout(IO_LIMIT, async {
            let mut stream = connection.accept_uni().await?;
            let mut actual = [0; SETUP_BYTES];
            stream.read_exact(&mut actual).await?;
            ensure!(
                actual == setup(binding),
                "Parallel media lane binding mismatch"
            );
            Ok::<_, anyhow::Error>(stream)
        })
        .await
        .context("Parallel media setup timed out")??;
        Ok(Self(stream))
    }

    // One bounded allocation owned by the existing ordered receive loop.
    // No part is handed to the codec or acknowledged on a lane failure.
    pub(super) async fn read(
        &mut self,
        primary: &mut RecvStream,
        sequence: usize,
        data: &mut [u8],
    ) -> Result<()> {
        let (first, expected) = extent(sequence, data.len())?;
        let (left, right) = data.split_at_mut(first);
        tokio::try_join!(
            async {
                primary.read_exact(left).await?;
                Ok::<_, anyhow::Error>(())
            },
            async {
                let mut header = [0; HEADER_BYTES];
                self.0.read_exact(&mut header).await?;
                ensure!(
                    header == expected,
                    "Parallel media secondary record mismatch"
                );
                self.0.read_exact(right).await?;
                Ok::<_, anyhow::Error>(())
            },
        )?;
        ensure!(data[0] == JPEG_TAG, "Parallel media requires JPEG keyframe");
        Ok(())
    }

    pub(super) async fn finish(mut self) -> Result<()> {
        timeout(IO_LIMIT, self.0.read_to_end(0)).await??;
        Ok(())
    }
}

#[cfg(test)]
#[path = "parallel_media_tests.rs"]
mod tests;
