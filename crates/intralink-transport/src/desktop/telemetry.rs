//! Bounded local measurements for explicitly observed direct bound sessions.
//! Never changes wire messages, admission, receipt credit or route selection.
use super::*;
use iroh::endpoint::{PathId, PathStats};
use std::collections::VecDeque;

const SAMPLES: usize = 512;

/// Percentiles describe the latest at most 512 samples. Count, total and
/// maximum describe all valid samples in the session.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TimingSummary {
    pub count: u64,
    pub sampled: usize,
    pub total_us: u64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
}

#[derive(Default)]
struct Timing {
    recent: VecDeque<u64>,
    count: u64,
    total_us: u64,
    max_us: u64,
}

impl Timing {
    fn observe(&mut self, duration: Duration) {
        let us = duration.as_micros().min(u64::MAX as u128) as u64;
        if self.recent.len() == SAMPLES {
            self.recent.pop_front();
        }
        self.recent.push_back(us);
        self.count += 1;
        self.total_us = self.total_us.saturating_add(us);
        self.max_us = self.max_us.max(us);
    }

    fn summary(self) -> TimingSummary {
        let mut values: Vec<_> = self.recent.into_iter().collect();
        values.sort_unstable();
        let n = values.len();
        let at = |p: usize| {
            if n == 0 {
                0
            } else {
                values[(n * p).div_ceil(100) - 1]
            }
        };
        TimingSummary {
            count: self.count,
            sampled: n,
            total_us: self.total_us,
            p50_us: at(50),
            p95_us: at(95),
            p99_us: at(99),
            max_us: self.max_us,
        }
    }
}

/// No remote timestamps, identifiers, addresses or image content.
/// ACK timing is measured at the local application reader, not packet arrival
/// or physical rendering. QUIC RTT is sampled separately.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HostMediaTelemetry {
    pub adaptive: Option<AdaptiveCreditSummary>,
    pub records: usize,
    pub acknowledgments: usize,
    pub peak_outstanding_records: usize,
    pub peak_outstanding_payload_bytes: usize,
    pub capture_wait: TimingSummary,
    pub write: TimingSummary,
    pub issue_to_ack_read: TimingSummary,
    pub write_start_to_ack_read: TimingSummary,
    pub ack_queue: TimingSummary,
    pub credit_wait: TimingSummary,
    pub quic_rtt: TimingSummary,
    pub quic_sent_packets_delta: u64,
    pub quic_lost_packets_delta: u64,
    pub quic_sent_bytes_delta: u64,
    pub quic_lost_bytes_delta: u64,
    pub path_changes: u64,
    pub path_gaps: u64,
    pub counter_resets: u64,
    pub timing_anomalies: u64,
}

struct Pending {
    issued: Instant,
    writing: Instant,
    bytes: usize,
}

#[derive(Default)]
pub(super) struct Monitor {
    adaptive: Option<adaptive_credit::Controller>,
    pending: VecDeque<Pending>,
    bytes: usize,
    records: usize,
    acks: usize,
    peak_records: usize,
    peak_bytes: usize,
    capture_wait: Timing,
    write: Timing,
    issue_to_ack: Timing,
    write_to_ack: Timing,
    ack_queue: Timing,
    credit_wait: Timing,
    rtt: Timing,
    previous_path: Option<(PathId, PathStats)>,
    path_changes: u64,
    path_gaps: u64,
    counter_resets: u64,
    anomalies: u64,
    counters: [u64; 4],
}

impl Monitor {
    pub(super) fn enable_adaptive(&mut self, approved: usize, fps: u32) -> Result<()> {
        ensure!(
            self.records == 0 && self.adaptive.is_none(),
            "Adaptive policy must start before capture"
        );
        self.adaptive = Some(
            adaptive_credit::Controller::new(
                approved,
                fps,
                intralink_core::desktop::MAX_FRAME_BYTES,
            )
            .context("Invalid adaptive media window")?,
        );
        Ok(())
    }

    pub(super) fn adaptive_enabled(&self) -> bool {
        self.adaptive.is_some()
    }

    pub(super) fn allows(&self, credit: &CreditWindow) -> bool {
        self.adaptive
            .as_ref()
            .is_none_or(|policy| policy.allows(credit.outstanding(), self.bytes))
    }

    pub(super) fn freeze_adaptive(&mut self) {
        if let Some(policy) = &mut self.adaptive {
            policy.freeze();
        }
    }

    pub(super) fn sent(
        &mut self,
        issued: Instant,
        captured: Instant,
        writing: Instant,
        written: Instant,
        bytes: usize,
        credit: &CreditWindow,
    ) -> Result<()> {
        ensure!(
            self.pending.len() < MAX_IN_FLIGHT_RECORDS,
            "Receipt telemetry window exceeded"
        );
        ensure!(
            self.pending.len() + 1 == credit.outstanding(),
            "Receipt telemetry sequence mismatch"
        );
        self.capture_wait
            .observe(captured.saturating_duration_since(issued));
        self.write
            .observe(written.saturating_duration_since(writing));
        if let Some(policy) = &self.adaptive {
            ensure!(
                policy.allows(self.pending.len(), self.bytes),
                "Adaptive admission exceeded"
            );
            ensure!(
                bytes <= intralink_core::desktop::MAX_FRAME_BYTES,
                "Adaptive payload reservation exceeded"
            );
        }
        self.bytes += bytes;
        self.pending.push_back(Pending {
            issued,
            writing,
            bytes,
        });
        self.records += 1;
        self.peak_records = self.peak_records.max(self.pending.len());
        self.peak_bytes = self.peak_bytes.max(self.bytes);
        Ok(())
    }

    pub(super) fn received(
        &mut self,
        arrived: Option<Instant>,
        credit: &CreditWindow,
    ) -> Result<()> {
        let pending = self
            .pending
            .pop_front()
            .context("Missing observed receipt")?;
        ensure!(
            self.pending.len() == credit.outstanding(),
            "Receipt telemetry sequence mismatch"
        );
        self.bytes -= pending.bytes;
        self.acks += 1;
        if let Some(policy) = &mut self.adaptive {
            let age = arrived
                .and_then(|t| t.checked_duration_since(pending.writing))
                .map(|d| d.as_micros().min(u64::MAX as u128) as u64);
            policy.ack(
                credit.priority() == ViewPriority::Foreground,
                pending.bytes != 0,
                age,
            );
        }
        let Some(arrived) = arrived else {
            self.anomalies += 1;
            return Ok(());
        };
        if let Some(elapsed) = arrived.checked_duration_since(pending.issued) {
            self.issue_to_ack.observe(elapsed);
        } else {
            self.anomalies += 1;
        }
        if let Some(elapsed) = arrived.checked_duration_since(pending.writing) {
            self.write_to_ack.observe(elapsed);
        } else {
            self.anomalies += 1;
        }
        self.ack_queue
            .observe(Instant::now().saturating_duration_since(arrived));
        Ok(())
    }

    pub(super) fn waited(&mut self, start: Instant) {
        let elapsed = start.elapsed();
        self.credit_wait.observe(elapsed);
        if let Some(policy) = &mut self.adaptive
            && policy.record_limited(self.pending.len(), self.bytes)
        {
            policy.waited(elapsed.as_micros().min(u64::MAX as u128) as u64);
        }
    }

    /// Only the unique selected IP path contributes. Never infer counter
    /// deltas across migration, disappearance, ambiguity or counter resets.
    pub(super) fn sample_path(&mut self, connection: &Connection) {
        let paths = connection.paths();
        let mut selected = paths.iter().filter(|p| p.is_ip() && p.is_selected());
        let sample = selected.next().and_then(|path| {
            if selected.next().is_none() {
                Some((path.id(), path.stats()))
            } else {
                None
            }
        });
        if let Some(policy) = &mut self.adaptive {
            let changed = self
                .previous_path
                .is_some_and(|(old, _)| sample.is_none_or(|(id, _)| id != old));
            policy.path(
                sample.map(|(_, stats)| stats.rtt.as_micros().min(u64::MAX as u128) as u64),
                changed,
            );
        }
        if let Some((id, stats)) = sample {
            self.rtt.observe(stats.rtt);
            if let Some((previous_id, old)) = self.previous_path {
                if id == previous_id {
                    let deltas = [
                        stats.sent_packets.checked_sub(old.sent_packets),
                        stats.lost_packets.checked_sub(old.lost_packets),
                        stats.sent_bytes.checked_sub(old.sent_bytes),
                        stats.lost_bytes.checked_sub(old.lost_bytes),
                    ];
                    if let [Some(a), Some(b), Some(c), Some(d)] = deltas {
                        for (total, delta) in self.counters.iter_mut().zip([a, b, c, d]) {
                            *total = total.saturating_add(delta);
                        }
                    } else {
                        self.counter_resets += 1;
                    }
                } else {
                    self.path_changes += 1;
                }
            }
        } else {
            self.path_gaps += 1;
        }
        self.previous_path = sample;
    }

    pub(super) fn finish(self) -> Result<HostMediaTelemetry> {
        ensure!(
            self.pending.is_empty() && self.bytes == 0 && self.records == self.acks,
            "Observed receipts were not fully drained"
        );
        Ok(HostMediaTelemetry {
            adaptive: self
                .adaptive
                .as_ref()
                .map(adaptive_credit::Controller::summary),
            records: self.records,
            acknowledgments: self.acks,
            peak_outstanding_records: self.peak_records,
            peak_outstanding_payload_bytes: self.peak_bytes,
            capture_wait: self.capture_wait.summary(),
            write: self.write.summary(),
            issue_to_ack_read: self.issue_to_ack.summary(),
            write_start_to_ack_read: self.write_to_ack.summary(),
            ack_queue: self.ack_queue.summary(),
            credit_wait: self.credit_wait.summary(),
            quic_rtt: self.rtt.summary(),
            quic_sent_packets_delta: self.counters[0],
            quic_lost_packets_delta: self.counters[1],
            quic_sent_bytes_delta: self.counters[2],
            quic_lost_bytes_delta: self.counters[3],
            path_changes: self.path_changes,
            path_gaps: self.path_gaps,
            counter_resets: self.counter_resets,
            timing_anomalies: self.anomalies,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::desktop::{LocalCreditLimit, ack};

    #[test]
    fn timing_is_bounded_and_percentiles_are_labeled() {
        let mut timing = Timing::default();
        for n in 1..=700 {
            timing.observe(Duration::from_micros(n));
        }
        let summary = timing.summary();
        assert_eq!(summary.count, 700);
        assert_eq!(summary.sampled, 512);
        assert_eq!(summary.p50_us, 444);
        assert_eq!(summary.p95_us, 675);
        assert_eq!(summary.p99_us, 695);
        assert_eq!(summary.max_us, 700);
        assert_eq!(summary.total_us, 245350);
    }

    #[test]
    fn ordered_receipts_account_payload_and_reject_unexpected_sequences() -> Result<()> {
        let mut credit = CreditWindow::with_limit(LocalCreditLimit::new(2).unwrap());
        let mut monitor = Monitor::default();
        let issued = Instant::now();
        let written = issued + Duration::from_millis(3);
        for bytes in [100, 0] {
            assert!(credit.record_sent());
            monitor.sent(
                issued,
                issued + Duration::from_millis(1),
                issued + Duration::from_millis(2),
                written,
                bytes,
                &credit,
            )?;
        }
        // Invalid ACK never consumes a pending observation.
        let received = receipts::Receipt {
            bytes: ack(2).unwrap(),
            arrived: Some(written),
        };
        assert!(receipts::acknowledge(&mut credit, received, Some(&mut monitor)).is_err());
        assert_eq!(credit.outstanding(), 2);
        for sequence in 1..=2 {
            receipts::acknowledge(
                &mut credit,
                receipts::Receipt {
                    bytes: ack(sequence).unwrap(),
                    arrived: Some(written + Duration::from_millis(2)),
                },
                Some(&mut monitor),
            )?;
        }
        let report = monitor.finish()?;
        assert_eq!(report.records, 2);
        assert_eq!(report.acknowledgments, 2);
        assert_eq!(report.peak_outstanding_records, 2);
        assert_eq!(report.peak_outstanding_payload_bytes, 100);
        assert_eq!(report.issue_to_ack_read.p50_us, 5000);
        assert_eq!(report.write_start_to_ack_read.p50_us, 3000);
        assert_eq!(report.timing_anomalies, 0);
        Ok(())
    }

    #[test]
    fn impossible_ack_timestamp_is_not_reported_as_zero_latency() -> Result<()> {
        let mut credit = CreditWindow::default();
        let mut monitor = Monitor::default();
        let now = Instant::now();
        let issued = now + Duration::from_millis(1);
        assert!(credit.record_sent());
        monitor.sent(issued, issued, issued, issued, 7, &credit)?;
        receipts::acknowledge(
            &mut credit,
            receipts::Receipt {
                bytes: ack(1).unwrap(),
                arrived: Some(now),
            },
            Some(&mut monitor),
        )?;
        let report = monitor.finish()?;
        assert_eq!(report.issue_to_ack_read.count, 0);
        assert_eq!(report.write_start_to_ack_read.count, 0);
        assert_eq!(report.timing_anomalies, 2);
        Ok(())
    }

    #[tokio::test]
    async fn observed_bound_sessions_report_actual_receipts_and_preserve_wire_stats() -> Result<()>
    {
        use intralink_core::display_geometry::Display;
        use intralink_core::media::JPEG_TAG;
        for (parallel, adaptive) in [(false, false), (true, false), (true, true)] {
            let host_key = SecretKey::generate();
            let viewer_key = SecretKey::generate();
            let host = if parallel {
                bind_parallel_bound_view(host_key, "127.0.0.1:0".parse()?).await?
            } else {
                bind_bound_view(host_key, "127.0.0.1:0".parse()?).await?
            };
            let viewer = crate::bind(viewer_key, "127.0.0.1:0".parse()?, false).await?;
            let address = host
                .bound_sockets()
                .into_iter()
                .find(SocketAddr::is_ipv4)
                .context("Missing fixture address")?;
            let config = VideoConfig::new(540, 60, 75, 10).unwrap();
            let binding = DisplayBinding::new(
                *SecretKey::generate().public().as_bytes(),
                1,
                Display {
                    width: 960,
                    height: 540,
                    scale: 100,
                    rotation: 0,
                },
            )
            .unwrap();
            let limit = if parallel && !adaptive {
                LocalCreditLimit::new(2).unwrap()
            } else {
                LocalCreditLimit::MAX
            };
            let policy = BoundHostPolicy {
                binding,
                parallel,
                limit,
                adaptive,
            };
            let (source, mut requests) = mpsc::channel::<CaptureRequest>(1);
            let producer = async {
                for seq in 1..=12 {
                    let request = requests.recv().await.context("Missing capture")?;
                    if adaptive {
                        assert_eq!(request.receipt_pressure, ReceiptPressure::Neutral);
                    }
                    let capture = if seq == 2 {
                        Capture::Repeat(Vec::new())
                    } else if seq == 3 {
                        Capture::NoUpdate(Vec::new())
                    } else {
                        Capture::AdaptiveFrame {
                            height: 540,
                            data: vec![JPEG_TAG, seq as u8, 0xff, 0xd9],
                        }
                    };
                    ensure!(request.reply.send(Ok(capture)).is_ok(), "Capture canceled");
                }
                let end = requests.recv().await.context("Missing End")?;
                ensure!(end.reply.send(Ok(Capture::End)).is_ok(), "End canceled");
                Ok::<_, anyhow::Error>(())
            };
            let mut mode =
                ViewMode::new(CodecMode::Jpeg, ViewProtocol::Bounded).with_display_binding();
            if parallel {
                mode = mode.with_parallel_media();
            }
            let receive = view_with_observations(
                &viewer,
                host.id(),
                std::slice::from_ref(&address),
                mode,
                Vec::new,
                |frame| async move {
                    assert_eq!(frame.binding, Some(binding));
                    assert_eq!(frame.payload, [JPEG_TAG, frame.sequence as u8, 0xff, 0xd9]);
                    if frame.sequence == 1 {
                        sleep(Duration::from_millis(120)).await;
                    }
                    Ok(())
                },
                |_| ViewPriority::Foreground,
            );
            let result = timeout(Duration::from_secs(15), async {
                tokio::try_join!(
                    serve_bound_view_observed(&host, viewer.id(), config, source, policy),
                    receive,
                    producer
                )
            })
            .await;
            viewer.close().await;
            host.close().await;
            let ((sent, report), received, ()) = result??;
            assert_eq!(sent, received);
            assert_eq!(sent.records(), 12);
            assert_eq!(sent.frames, 10);
            assert_eq!(sent.media_bytes, 40);
            assert_eq!(report.records, 12);
            assert_eq!(report.acknowledgments, 12);
            assert_eq!(report.issue_to_ack_read.count, 12);
            assert_eq!(report.write_start_to_ack_read.count, 12);
            assert_eq!(report.capture_wait.count, 12);
            assert_eq!(report.write.count, 12);
            assert_eq!(report.ack_queue.count, 12);
            assert!(report.peak_outstanding_records <= limit.get());
            assert!(report.peak_outstanding_payload_bytes <= limit.get() * 4);
            assert!(report.issue_to_ack_read.max_us >= 100_000);
            assert!(report.quic_rtt.count > 0);
            assert_eq!(report.timing_anomalies, 0);
            if adaptive {
                let policy = report.adaptive.context("Missing adaptive result")?;
                assert_eq!(policy.approved, 8);
                assert_eq!(policy.final_limit, 2);
                assert_eq!(policy.increases, 0);
                assert_eq!(report.peak_outstanding_records, 2);
                assert!(report.peak_outstanding_payload_bytes <= policy.byte_ceiling);
            } else {
                assert!(report.adaptive.is_none());
            }
            if parallel {
                assert_eq!(report.peak_outstanding_records, 2);
                assert!(report.credit_wait.count > 0);
            }
        }
        Ok(())
    }
    #[test]
    fn adaptive_reduction_preserves_valid_outstanding_receipts() -> Result<()> {
        let mut credit = CreditWindow::default();
        let mut monitor = Monitor::default();
        monitor.enable_adaptive(8, 60)?;
        let policy = monitor.adaptive.as_mut().unwrap();
        policy.path(Some(10_000), false);
        for _ in 0..32 {
            policy.waited(6_000);
            policy.ack(true, true, Some(20_000));
        }
        assert_eq!(policy.summary().final_limit, 3);
        let now = Instant::now();
        for _ in 0..3 {
            assert!(monitor.allows(&credit));
            assert!(credit.record_sent());
            monitor.sent(now, now, now, now, 100, &credit)?;
        }
        assert!(!monitor.allows(&credit));
        monitor.adaptive.as_mut().unwrap().path(None, true);
        assert_eq!(credit.outstanding(), 3);
        assert!(!monitor.allows(&credit));
        assert!(
            receipts::acknowledge(
                &mut credit,
                receipts::Receipt {
                    bytes: ack(2).unwrap(),
                    arrived: Some(now),
                },
                Some(&mut monitor)
            )
            .is_err()
        );
        assert_eq!(credit.outstanding(), 3);
        receipts::acknowledge(
            &mut credit,
            receipts::Receipt {
                bytes: ack(1).unwrap(),
                arrived: Some(now),
            },
            Some(&mut monitor),
        )?;
        assert_eq!(credit.outstanding(), 2);
        assert!(!monitor.allows(&credit));
        receipts::acknowledge(
            &mut credit,
            receipts::Receipt {
                bytes: ack(2).unwrap(),
                arrived: Some(now),
            },
            Some(&mut monitor),
        )?;
        assert!(monitor.allows(&credit));
        receipts::acknowledge(
            &mut credit,
            receipts::Receipt {
                bytes: ack(3).unwrap(),
                arrived: Some(now),
            },
            Some(&mut monitor),
        )?;
        let report = monitor.finish()?;
        assert_eq!(report.records, 3);
        assert_eq!(report.acknowledgments, 3);
        assert_eq!(report.peak_outstanding_payload_bytes, 300);
        assert_eq!(report.adaptive.unwrap().path_resets, 1);
        Ok(())
    }
}
