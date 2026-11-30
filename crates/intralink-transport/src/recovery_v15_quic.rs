//! Test-only, generated exact-byte v15 laboratory; register under #[cfg(test)].
//! One pinned ephemeral connection, two bound bidirectional streams, no media.
//! Primary multiplexes control/original/repair bytes in a fixed lockstep grammar.
//! The fixed one-record credit deliberately does not qualify sliding throughput.
#![cfg(test)]

use super::{
    SendWindow,
    receive::{Lane, ReceiveWindow},
    wire::{Control, FragmentHeader, WireContext},
};
use crate::stripe_window::{FrameKind, Insertion, Manifest};
use anyhow::{Context, Result, bail, ensure};
use intralink_core::desktop::MAX_FRAME_BYTES;
use iroh::{
    Endpoint, EndpointAddr, SecretKey,
    endpoint::{Connection, RecvStream, SendStream},
};
use std::time::Duration;
use tokio::time::{Instant, timeout_at};

#[path = "recovery_v15_quic_io.rs"]
mod io;
use io::*;
#[path = "recovery_v15_quic_session.rs"]
mod session;
use session::*;
#[path = "recovery_v15_quic_tests.rs"]
mod tests;

const ALPN: &[u8] = b"intralink/test/recovery-v15/1";
const F: usize = MAX_FRAME_BYTES.div_ceil(64);
const LENGTH: usize = 2 * F + 17;
const RECORDS: usize = 3;
const LIFE: Duration = Duration::from_secs(3);
const SESSION: Duration = Duration::from_secs(10);
const CLOSE: Duration = Duration::from_millis(750);
const PROFILE: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    None,
    SecondaryFin,
    SecondaryReset,
    PrimaryReset,
    ConnectionLoss,
    WrongSession,
    WrongProfile,
    WrongIdentity,
    WrongRole,
    OldHandshake,
    ZeroNonce,
    WrongNonceEcho,
    WrongConfirmation,
    ReplayHandshake,
    LostHandshakeAck,
    WrongPin,
    WrongSide,
    BadRetirement,
    BadRetirementEcho,
    ReplayRetirement,
    RepairBeforeRetirement,
    LostRetirementAck,
    PrimaryLossDuringRetirement,
    WrongEcho,
    WrongSecondaryBinding,
    WrongFragmentSession,
    WrongSecondaryFragmentSession,
    OversizedFragment,
    Corrupt,
    BadEnd,
    BadEndReceipt,
    MissingFin,
    MissingSecondaryFin,
    MissingReceiptFin,
    ExtraPrimaryByte,
}

impl Fault {
    fn secondary_fin(self) -> bool {
        matches!(
            self,
            Self::SecondaryFin
                | Self::BadRetirement
                | Self::BadRetirementEcho
                | Self::ReplayRetirement
                | Self::RepairBeforeRetirement
                | Self::LostRetirementAck
                | Self::PrimaryLossDuringRetirement
        )
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Progress {
    records: usize,
    repair_mask: u64,
    repaired_bytes: usize,
    primary_only: usize,
    retired: bool,
    complete: bool,
}

// Declare after stream handles so cancellation closes the connection BEFORE
// SendStream::drop can implicitly finish a deliberately unfinished stream.
struct FailClosed<'a> {
    conn: &'a Connection,
    armed: bool,
}

impl Drop for FailClosed<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.conn.close(1u32.into(), b"v15 incomplete session");
        }
    }
}

fn manifest(sequence: usize) -> Manifest {
    Manifest {
        sequence,
        epoch: if sequence == 3 { 2 } else { 1 },
        length: LENGTH,
        kind: if sequence == 2 {
            FrameKind::Delta { base: 1 }
        } else {
            FrameKind::Keyframe
        },
    }
}

fn generated(sequence: usize, index: usize) -> u8 {
    ((index.wrapping_mul(31) ^ (index >> 8) ^ sequence.wrapping_mul(73)) & 255) as u8
}

// A stateful generated-byte codec oracle: verify the ordered base and every byte
// before moving the published sequence. There is no real media decode claim.
#[derive(Default)]
struct Codec {
    last: usize,
}

impl Codec {
    fn apply(&mut self, m: Manifest, bytes: &[u8]) -> Result<()> {
        ensure!(
            m.sequence == self.last + 1 && m == manifest(m.sequence),
            "Codec order/profile"
        );
        ensure!(
            bytes.len() == LENGTH
                && bytes
                    .iter()
                    .enumerate()
                    .all(|(i, &b)| b == generated(m.sequence, i)),
            "Generated codec bytes differ"
        );
        self.last = m.sequence;
        Ok(())
    }
}

async fn sender(
    conn: &Connection,
    pins: Pins,
    fault: Fault,
    deadline: Instant,
    stats: &mut Progress,
) -> Result<()> {
    let mut window = SendWindow::new(1, LENGTH, F, LIFE)?;
    let result = timeout_at(
        deadline,
        send_inner(conn, pins, fault, deadline, stats, &mut window),
    )
    .await
    .context("Sender absolute session deadline")
    .and_then(|r| r);
    if result.is_err() {
        window.abort();
        conn.close(1u32.into(), b"v15 sender failed closed");
    }
    ensure!(
        window.is_closed() && window.retained_bytes() == 0,
        "Sender did not drain"
    );
    result
}

async fn send_inner(
    conn: &Connection,
    pins: Pins,
    fault: Fault,
    deadline: Instant,
    stats: &mut Progress,
    window: &mut SendWindow,
) -> Result<()> {
    let pins = if fault == Fault::WrongPin {
        Pins {
            remote: SecretKey::generate().public(),
            ..pins
        }
    } else {
        pins
    };
    let (binding, mut tx, mut rx) = negotiate(conn, pins, fault != Fault::WrongSide, fault).await?;
    let mut handshake_guard = FailClosed { conn, armed: true };
    let wire = binding.wire;
    let (mut secondary, mut secondary_reply) = open_bound(conn, binding, 1, fault).await?;
    let mut guard = FailClosed { conn, armed: true };
    handshake_guard.armed = false;
    eof(&mut secondary_reply)
        .await
        .context("Secondary binding FIN")?;
    for sequence in 1..=RECORDS {
        // This one absolute deadline covers admission, writes, repair and receipt.
        let until = deadline.min(Instant::now() + LIFE);
        timeout_at(until, async {
            let expected = manifest(sequence);
            if sequence == 3 {
                window.advance_epoch(2, Instant::now())?;
                control(&mut tx, wire, Control::EpochOpen { last: 2, epoch: 2 }).await?;
            }
            let mask = if window.secondary_retired() { 0 } else { 0b110 };
            stats.primary_only += usize::from(mask == 0);
            let payload = (0..LENGTH).map(|i| generated(sequence, i)).collect();
            let admitted = window.admit(expected.kind, payload, mask, Instant::now())?;
            ensure!(admitted == expected, "Sender manifest/profile");
            control(
                &mut tx,
                wire,
                Control::Admit {
                    manifest: admitted,
                    secondary_mask: mask,
                },
            )
            .await?;
            if sequence == 1 && fault == Fault::ConnectionLoss {
                conn.close(17u32.into(), b"injected primary connection loss");
                bail!("Primary connection lost");
            }
            if sequence == 1 && fault == Fault::PrimaryReset {
                tx.reset(17u32.into())?;
                // Keep the endpoint live until the receiver observes the real reset.
                let _ = read_control(&mut rx, wire).await?;
                bail!("Primary reset unexpectedly acknowledged");
            }
            for (index, bytes) in window
                .payload(sequence, expected.epoch, Instant::now())?
                .chunks(F)
                .enumerate()
            {
                if mask & (1 << index) == 0 {
                    fragment(&mut tx, wire, expected, index, bytes, fault).await?;
                }
            }
            if mask != 0 {
                if sequence == 1 && fault == Fault::SecondaryReset {
                    secondary.reset(19u32.into())?;
                } else {
                    let payload = window.payload(sequence, expected.epoch, Instant::now())?;
                    for index in 1..3 {
                        if sequence == 1 && index == 2 && fault.secondary_fin() {
                            secondary.finish()?;
                            break;
                        }
                        let end = ((index + 1) * F).min(LENGTH);
                        fragment(
                            &mut secondary,
                            wire,
                            expected,
                            index,
                            &payload[index * F..end],
                            fault,
                        )
                        .await?;
                    }
                }
            }
            let mut reply = read_reply(&mut rx, binding, expected).await?;
            if reply.is_none() {
                ensure!(!window.secondary_retired(), "Repeated secondary retirement");
                echo_retirement(&mut tx, binding, expected, fault).await?;
                window.retire_secondary(Instant::now())?;
                stats.retired = true;
                let Control::Repair {
                    sequence: repair_sequence,
                    epoch,
                    mask,
                } = read_control(&mut rx, wire).await?
                else {
                    bail!("Expected separate Repair after retirement echo");
                };
                ensure!(
                    repair_sequence == sequence && epoch == expected.epoch,
                    "Repair context"
                );
                let repair = window.request_repair(sequence, epoch, mask, Instant::now())?;
                stats.repair_mask = mask;
                for (index, bytes) in repair.fragments() {
                    fragment(&mut tx, wire, expected, index, bytes, Fault::None).await?;
                    stats.repaired_bytes += bytes.len();
                }
                reply = Some(read_control(&mut rx, wire).await?);
            }
            ensure!(
                reply
                    == Some(Control::Receipt {
                        sequence,
                        epoch: expected.epoch
                    }),
                "Exact ordered receipt"
            );
            window.acknowledge(sequence, expected.epoch, Instant::now())?;
            stats.records += 1;
            Ok::<_, anyhow::Error>(())
        })
        .await
        .context("Sender absolute record deadline")??;
    }
    let until = deadline.min(Instant::now() + CLOSE);
    timeout_at(until, async {
        if !window.secondary_retired() && fault != Fault::MissingSecondaryFin {
            secondary.finish()?;
        }
        control(
            &mut tx,
            wire,
            Control::End {
                last: if fault == Fault::BadEnd {
                    RECORDS - 1
                } else {
                    RECORDS
                },
                epoch: 2,
            },
        )
        .await?;
        if fault == Fault::ExtraPrimaryByte {
            tx.write_all(&[1]).await?;
        }
        if fault != Fault::MissingFin {
            tx.finish()?;
        }
        ensure!(
            read_control(&mut rx, wire).await?
                == Control::EndReceipt {
                    last: RECORDS,
                    epoch: 2,
                },
            "Exact EndReceipt"
        );
        eof(&mut rx).await.context("EndReceipt FIN")?;
        ensure!(
            tx.stopped().await?.is_none(),
            "Primary stopped instead of FIN acknowledgment"
        );
        if !window.secondary_retired() {
            ensure!(
                secondary.stopped().await?.is_none(),
                "Secondary stopped instead of FIN acknowledgment"
            );
        }
        window.finish(RECORDS, Instant::now())?;
        stats.complete = true;
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Sender absolute completion/FIN deadline")??;
    guard.armed = false;
    Ok(())
}

async fn receiver(
    conn: &Connection,
    pins: Pins,
    fault: Fault,
    deadline: Instant,
    stats: &mut Progress,
) -> Result<()> {
    let mut window = ReceiveWindow::new(1, LENGTH, F, LIFE)?;
    let result = timeout_at(
        deadline,
        receive_inner(conn, pins, fault, deadline, stats, &mut window),
    )
    .await
    .context("Receiver absolute session deadline")
    .and_then(|r| r);
    if result.is_err() {
        window.abort();
        conn.close(1u32.into(), b"v15 receiver failed closed");
    }
    ensure!(
        window.is_closed() && window.reserved_bytes() == 0,
        "Receiver did not drain"
    );
    result
}

async fn receive_inner(
    conn: &Connection,
    pins: Pins,
    fault: Fault,
    deadline: Instant,
    stats: &mut Progress,
    window: &mut ReceiveWindow,
) -> Result<()> {
    let (binding, mut tx, mut rx) = negotiate(conn, pins, false, fault).await?;
    let mut handshake_guard = FailClosed { conn, armed: true };
    let wire = binding.wire;
    let (mut secondary_reply, mut secondary) = accept_bound(conn, binding, 1, fault).await?;
    let mut guard = FailClosed { conn, armed: true };
    handshake_guard.armed = false;
    secondary_reply.finish()?;
    let mut codec = Codec::default();
    for sequence in 1..=RECORDS {
        let until = deadline.min(Instant::now() + LIFE);
        timeout_at(until, async {
            let expected = manifest(sequence);
            if sequence == 3 {
                ensure!(
                    read_control(&mut rx, wire).await? == Control::EpochOpen { last: 2, epoch: 2 },
                    "Exact drained epoch barrier"
                );
                window.advance_epoch(2, 2, Instant::now())?;
            }
            let mask = if window.secondary_retired() { 0 } else { 0b110 };
            // Compare the fixed profile BEFORE ReceiveWindow allocates a record.
            ensure!(
                read_control(&mut rx, wire).await?
                    == Control::Admit {
                        manifest: expected,
                        secondary_mask: mask,
                    },
                "Exact generated admission"
            );
            window.reserve(expected, mask, Instant::now())?;
            stats.primary_only += usize::from(mask == 0);
            for index in 0..3 {
                if mask & (1 << index) == 0 {
                    receive_fragment(&mut rx, wire, expected, index, Lane::Primary, window).await?;
                }
            }
            if mask != 0 {
                for index in 1..3 {
                    if !receive_fragment(
                        &mut secondary,
                        wire,
                        expected,
                        index,
                        Lane::Secondary,
                        window,
                    )
                    .await?
                    {
                        // Stop delivery before retirement; no other reader owns this stream.
                        let _ = secondary.stop(19u32.into());
                        retire_exchange(&mut tx, &mut rx, binding, expected, fault).await?;
                        window.retire_secondary(Instant::now())?;
                        let missing = window.request_repair(sequence, Instant::now())?;
                        stats.retired = true;
                        stats.repair_mask = missing;
                        control(
                            &mut tx,
                            wire,
                            Control::Repair {
                                sequence,
                                epoch: expected.epoch,
                                mask: missing,
                            },
                        )
                        .await?;
                        for repair_index in 0..3 {
                            if missing & (1 << repair_index) != 0 {
                                receive_fragment(
                                    &mut rx,
                                    wire,
                                    expected,
                                    repair_index,
                                    Lane::Repair,
                                    window,
                                )
                                .await?;
                                stats.repaired_bytes += fragment_length(repair_index);
                            }
                        }
                        break;
                    }
                }
            }
            let committed = window.commit_next(Instant::now(), |m, bytes| codec.apply(m, bytes))?;
            ensure!(
                committed == Some(expected),
                "Incomplete generated codec record"
            );
            stats.records += 1;
            control(
                &mut tx,
                wire,
                Control::Receipt {
                    sequence,
                    epoch: expected.epoch,
                },
            )
            .await?;
            Ok::<_, anyhow::Error>(())
        })
        .await
        .context("Receiver absolute record deadline")??;
    }
    let until = deadline.min(Instant::now() + CLOSE);
    timeout_at(until, async {
        ensure!(
            read_control(&mut rx, wire).await?
                == Control::End {
                    last: RECORDS,
                    epoch: 2
                },
            "Exact End"
        );
        if !window.secondary_retired() {
            eof(&mut secondary).await.context("Secondary FIN")?;
        }
        eof(&mut rx).await.context("Primary FIN")?;
        window.finish(RECORDS, 2, Instant::now())?;
        control(
            &mut tx,
            wire,
            Control::EndReceipt {
                last: if fault == Fault::BadEndReceipt {
                    RECORDS - 1
                } else {
                    RECORDS
                },
                epoch: 2,
            },
        )
        .await?;
        if fault == Fault::MissingReceiptFin {
            // Keep the send half open; dropping it would synthesize a FIN.
            std::future::pending::<()>().await;
        }
        tx.finish()?;
        ensure!(
            tx.stopped().await?.is_none(),
            "EndReceipt FIN was not acknowledged"
        );
        ensure!(
            secondary_reply.stopped().await?.is_none(),
            "Binding FIN was not acknowledged"
        );
        stats.complete = true;
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Receiver absolute completion/FIN deadline")??;
    guard.armed = false;
    Ok(())
}

struct Outcome {
    sender: Result<()>,
    receiver: Result<()>,
    sent: Progress,
    received: Progress,
}

async fn laboratory(fault: Fault) -> Result<Outcome> {
    let deadline = Instant::now() + SESSION;
    // Reuse the Minimal builder: no relay transports, lookup or default sockets.
    let host = timeout_at(
        deadline,
        crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, Some(ALPN)),
    )
    .await??;
    let result = async {
        let client = timeout_at(
            deadline,
            crate::bind_for_protocol(SecretKey::generate(), "127.0.0.1:0".parse()?, None),
        )
        .await??;
        let result = async {
            let (outgoing, incoming) = timeout_at(deadline, connect_pair(&host, &client))
                .await
                .context("Pinned QUIC handshake deadline")??;
            let mut sent = Progress::default();
            let mut received = Progress::default();
            let result = async {
                ensure!(
                    outgoing.remote_id() == host.id()
                        && incoming.remote_id() == client.id()
                        && outgoing.alpn() == ALPN
                        && incoming.alpn() == ALPN,
                    "Pinned identity/ALPN"
                );
                // Both lanes are opened/accepted only through these same handles.
                let (sender, receiver) = tokio::join!(
                    sender(
                        &outgoing,
                        Pins {
                            local: client.id(),
                            remote: host.id()
                        },
                        fault,
                        deadline,
                        &mut sent
                    ),
                    receiver(
                        &incoming,
                        Pins {
                            local: host.id(),
                            remote: client.id()
                        },
                        fault,
                        deadline,
                        &mut received
                    ),
                );
                Ok::<_, anyhow::Error>(Outcome {
                    sender,
                    receiver,
                    sent,
                    received,
                })
            }
            .await;
            outgoing.close(0u32.into(), b"laboratory done");
            incoming.close(0u32.into(), b"laboratory done");
            result
        }
        .await;
        timeout_at(Instant::now() + LIFE, client.close())
            .await
            .context("Client shutdown deadline")?;
        result
    }
    .await;
    timeout_at(Instant::now() + LIFE, host.close())
        .await
        .context("Host shutdown deadline")?;
    result
}
