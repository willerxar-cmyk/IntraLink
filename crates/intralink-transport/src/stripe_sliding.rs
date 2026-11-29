//! Explicit v4 continuous record credits. Two pinned connections, one owner,
//! per-record independent streams, ordered commits and bounded task lifetime.
use super::*;
use crate::stripe_window::{Manifest, Window};
use std::collections::{BTreeMap, VecDeque};
use tokio::{
    task::JoinSet,
    time::{Instant as Clock, timeout_at},
};
use window_wire::{FRAGMENT, MANIFEST_BYTES, Metrics, ack, manifest_wire, parse_manifest};

#[path = "stripe_sliding_record.rs"]
mod record;
use adaptive::Share;
use record::{Completion, Pair, Record, SECONDARY_BUDGET};
#[path = "stripe_sliding_policy.rs"]
mod policy;
use policy::{Assignment, Sampler};

const WIDTH: usize = 4;
const ADMISSION_BYTES: usize = MANIFEST_BYTES + 1;
const RECEIPT_BYTES: usize = 9;

#[derive(Clone, Debug, Default)]
pub(super) struct Stats {
    pub refills: usize,
    pub reused: usize,
    pub out_of_order: usize,
    pub peak_capacity: usize,
    pub primary_streams: usize,
    pub secondary_streams: usize,
    pub admission_samples: usize,
    pub admission_p50_us: u64,
    pub admission_p95_us: u64,
    pub admission_p99_us: u64,
    pub admission_max_us: u64,
    pub ack_samples: usize,
    pub ack_p50_us: u64,
    pub ack_p95_us: u64,
    pub ack_p99_us: u64,
    pub ack_max_us: u64,
    pub assignment: Option<Assignment>,
    pub confidence: Option<adaptive::Confidence>,
}

impl Stats {
    pub fn report(&self, role: &str) {
        println!(
            "STRIPE_SLIDING role={role} refills_while_pending={} reused_payload_buffers={} out_of_order_worker_results={} peak_owned_payload_capacity={} primary_record_streams={} secondary_record_streams={} ack_samples={} ack_p50_us={} ack_p95_us={} ack_p99_us={} ack_max_us={} scope=local_admission_to_ack_not_network_rtt_or_rss",
            self.refills,
            self.reused,
            self.out_of_order,
            self.peak_capacity,
            self.primary_streams,
            self.secondary_streams,
            self.ack_samples,
            self.ack_p50_us,
            self.ack_p95_us,
            self.ack_p99_us,
            self.ack_max_us
        );
        println!(
            "STRIPE_ADMISSION role={role} samples={} p50_us={} p95_us={} p99_us={} max_us={} scope=local_manifest_echo_and_lane_binding_not_network_rtt",
            self.admission_samples,
            self.admission_p50_us,
            self.admission_p95_us,
            self.admission_p99_us,
            self.admission_max_us,
        );
        if let Some(assignment) = &self.assignment {
            assignment.report(role);
        }
        if let Some(confidence) = &self.confidence {
            println!(
                "STRIPE_CONTINUOUS_CONFIDENCE role={role} valid_intervals={} uncertain_intervals={} decisions={} confidence_fallbacks={} scope=nonoverlapping_quic_intervals_advisory_service_cost",
                confidence.valid, confidence.uncertain, confidence.decisions, confidence.fallbacks
            );
        }
    }
}

#[path = "stripe_sliding_driver.rs"]
mod driver;
use driver::{Driver, is_retired, receipt};

#[derive(Clone, Copy)]
struct Credit {
    manifest: Manifest,
    capacity: usize,
    deadline: Clock,
    share: Option<Share>,
}

// All in-flight and completed-but-uncommitted buffers share these credits.
// JoinSet aborts every remaining worker on failure or owner cancellation.
#[derive(Default)]
struct Jobs {
    pending: VecDeque<Credit>,
    ready: BTreeMap<usize, Completion>,
    workers: JoinSet<Result<(usize, Completion)>>,
    stats: Stats,
    admission_samples: Vec<u64>,
    ack_samples: Vec<u64>,
    sampler: Option<Sampler>,
}

impl Jobs {
    fn push(
        &mut self,
        credit: Credit,
        worker: impl std::future::Future<Output = Result<Completion>> + Send + 'static,
        metrics: &mut Metrics,
        reuse: bool,
    ) -> Result<()> {
        ensure!(self.pending.len() < WIDTH, "Sliding credit exceeded");
        ensure!(
            credit.capacity >= credit.manifest.length && credit.capacity <= MAX_FRAME_BYTES,
            "Invalid sliding buffer capacity"
        );
        if credit.manifest.sequence > WIDTH && !self.pending.is_empty() {
            self.stats.refills += 1;
        }
        self.stats.reused += usize::from(reuse);
        self.pending.push_back(credit);
        self.stats.peak_capacity = self
            .stats
            .peak_capacity
            .max(self.pending.iter().map(|c| c.capacity).sum());
        metrics.peak_records = metrics.peak_records.max(self.pending.len());
        metrics.peak_bytes = metrics
            .peak_bytes
            .max(self.pending.iter().map(|c| c.manifest.length).sum());
        metrics.logical_bytes += credit.manifest.length as u64;
        metrics.recovery.primary_only_records += usize::from(credit.share.is_none());
        if let Some(assignment) = &mut self.stats.assignment {
            assignment.record(credit.manifest.length, credit.share);
        }
        self.workers.spawn(async move {
            let result = timeout_at(credit.deadline, worker)
                .await
                .context("Sliding record deadline")??;
            Ok((credit.manifest.sequence, result))
        });
        Ok(())
    }

    async fn pop(&mut self) -> Result<(Credit, Completion)> {
        let credit = *self.pending.front().context("No sliding credit")?;
        let sequence = credit.manifest.sequence;
        ensure!(
            Clock::now() < credit.deadline,
            "Sliding ordered commit deadline"
        );
        while !self.ready.contains_key(&sequence) {
            let (finished, result) = timeout_at(credit.deadline, self.workers.join_next())
                .await
                .context("Sliding ordered worker deadline")?
                .context("Missing sliding worker")???;
            ensure!(
                self.pending.iter().any(|c| c.manifest.sequence == finished),
                "Unknown sliding worker result"
            );
            ensure!(
                self.ready.insert(finished, result).is_none(),
                "Duplicate sliding completion"
            );
            self.stats.out_of_order += usize::from(finished != sequence);
        }
        ensure!(Clock::now() < credit.deadline, "Sliding completion expired");
        let result = self
            .ready
            .remove(&sequence)
            .context("Missing ordered completion")?;
        self.pending.pop_front();
        Ok((credit, result))
    }

    fn observe_admission(&mut self, started: Clock) {
        self.admission_samples
            .push(Clock::now().saturating_duration_since(started).as_micros() as u64);
    }

    fn observe_ack(&mut self, credit: Credit) {
        let started = credit.deadline - IO;
        self.ack_samples
            .push(Clock::now().saturating_duration_since(started).as_micros() as u64);
    }

    fn finish(mut self) -> Result<Stats> {
        ensure!(
            self.pending.is_empty() && self.ready.is_empty() && self.workers.is_empty(),
            "Undrained sliding jobs"
        );
        if let Some(sampler) = &self.sampler {
            self.stats.confidence = Some(sampler.confidence());
        }
        self.admission_samples.sort_unstable();
        let count = self.admission_samples.len();
        self.stats.admission_samples = count;
        if count != 0 {
            self.stats.admission_p50_us = self.admission_samples[count.div_ceil(2) - 1];
            self.stats.admission_p95_us = self.admission_samples[(count * 95).div_ceil(100) - 1];
            self.stats.admission_p99_us = self.admission_samples[(count * 99).div_ceil(100) - 1];
            self.stats.admission_max_us = self.admission_samples[count - 1];
        }
        self.ack_samples.sort_unstable();
        let count = self.ack_samples.len();
        self.stats.ack_samples = count;
        if count != 0 {
            self.stats.ack_p50_us = self.ack_samples[count.div_ceil(2) - 1];
            self.stats.ack_p95_us = self.ack_samples[(count * 95).div_ceil(100) - 1];
            self.stats.ack_p99_us = self.ack_samples[(count * 99).div_ceil(100) - 1];
            self.stats.ack_max_us = self.ack_samples[count - 1];
        }
        Ok(self.stats)
    }
}

fn measure_paths(metrics: &mut Metrics, driver: &Driver<'_>) {
    metrics.primary_paths.sample(driver.primary);
    if is_retired(&driver.secondary) {
        metrics.secondary_paths.retire(&driver.secondary);
    } else {
        metrics.secondary_paths.sample(&driver.secondary);
    }
}

fn record_completed(metrics: &mut Metrics, config: Config, result: &Completion) {
    if result.repaired_bytes != 0 {
        metrics.recovery.repaired_records += 1;
        metrics.recovery.repaired_bytes += result.repaired_bytes;
        metrics.repair_us += result.repair_us;
    }
    metrics.codec_records += usize::from(config.mode.compact());
}

async fn host_commit(
    driver: &mut Driver<'_>,
    jobs: &mut Jobs,
    metrics: &mut Metrics,
    acknowledged: &AtomicUsize,
) -> Result<Vec<u8>> {
    let (credit, completion) = jobs.pop().await?;
    timeout_at(
        credit.deadline,
        driver.read_receipt(credit.manifest.sequence as u32),
    )
    .await
    .context("Sliding receipt deadline")??;
    ensure!(Clock::now() < credit.deadline, "Sliding receipt expired");
    record_completed(metrics, driver.config, &completion);
    acknowledged.fetch_add(1, Ordering::Release);
    if !is_retired(&driver.secondary)
        && completion.repaired_bytes == 0
        && let (Some(sampler), Some(share), Some(timing)) =
            (&mut jobs.sampler, credit.share, completion.timing)
    {
        sampler.observe(
            driver.primary,
            &driver.secondary,
            share,
            credit.manifest.length,
            timing,
        );
    }
    jobs.observe_ack(credit);
    measure_paths(metrics, driver);
    Ok(completion.payload)
}

async fn viewer_commit(
    driver: &mut Driver<'_>,
    jobs: &mut Jobs,
    metrics: &mut Metrics,
    window: &mut Window,
    sink: &mut codec::Sink,
    published: &AtomicUsize,
    fault: Fault,
) -> Result<(Vec<u8>, bool)> {
    let (credit, completion) = jobs.pop().await?;
    record_completed(metrics, driver.config, &completion);
    window.restore_complete(
        credit.manifest,
        completion.payload,
        completion.present,
        Clock::now(),
    )?;
    let (manifest, payload) = window
        .commit_next_recycled(Clock::now(), |manifest, payload| {
            sink.apply(manifest, payload)
        })?
        .context("Incomplete sliding ordered commit")?;
    ensure!(
        manifest == credit.manifest && Clock::now() < credit.deadline,
        "Sliding validation deadline"
    );
    published.fetch_add(1, Ordering::Release);
    #[cfg(test)]
    if manifest.sequence == 1 && fault == Fault::LostAck {
        driver
            .primary
            .close(9u32.into(), b"fixture sliding lost ACK");
        anyhow::bail!("Fixture sliding lost ACK");
    }
    #[cfg(not(test))]
    let _ = fault;
    let retired = is_retired(&driver.secondary);
    let sequence = manifest.sequence as u32;
    #[cfg(test)]
    let sequence = if fault == Fault::BadOrderedReceipt && sequence == 1 {
        sequence + 1
    } else {
        sequence
    };
    timeout_at(
        credit.deadline,
        driver.tx.write_all(&receipt(sequence, retired)),
    )
    .await
    .context("Sliding ACK deadline")??;
    jobs.observe_ack(credit);
    measure_paths(metrics, driver);
    Ok((payload, retired))
}

pub(super) async fn send(
    mut lanes: repair::Lanes<SendStream>,
    primary: &Connection,
    config: Config,
    fault: Fault,
    acknowledged: &AtomicUsize,
) -> Result<Metrics> {
    // Complete the original authenticated group/lane handshake streams.
    // No record data is ever placed on these setup streams in v4.
    lanes.primary.finish()?;
    lanes
        .secondary
        .as_mut()
        .context("Missing sliding secondary setup")?
        .finish()?;
    let mut driver = Driver {
        primary,
        secondary: lanes.secondary_connection,
        tx: lanes.control_tx,
        rx: lanes.control_rx,
        config,
        peer_retired: false,
    };
    let mut jobs = Jobs::default();
    let adaptive = config.mode.continuous_adaptive();
    if adaptive {
        jobs.stats.assignment = Some(Assignment::default());
        jobs.sampler = Some(Sampler::new(driver.primary, &driver.secondary));
    }
    let mut metrics = Metrics::default();
    measure_paths(&mut metrics, &driver);
    let mut source = codec::Source::new(config.mode.compact());
    for sequence in 1..=u32::from(config.records) {
        let recycled = if jobs.pending.len() == WIDTH {
            host_commit(&mut driver, &mut jobs, &mut metrics, acknowledged).await?
        } else {
            Vec::new()
        };
        let reused = recycled.capacity() >= config.bytes;
        let deadline = Clock::now() + IO;
        let (manifest, payload) = source.encode_reusing(sequence, config.bytes, recycled)?;
        ensure!(Clock::now() < deadline, "Sliding encoding deadline");
        let active = !is_retired(&driver.secondary);
        let share = active.then(|| jobs.sampler.as_ref().map_or(Share::Equal, Sampler::share));
        let selection = share.map_or(0, Share::mask);
        let cut = active
            && config.mode.window_cutover()
            && sequence == (u32::from(config.records) / 2).max(1);
        #[cfg(test)]
        let cut = cut
            || (sequence == 1
                && matches!(fault, Fault::PrimaryDuringRepair | Fault::RepeatedRepair));
        let current_fault = if sequence == 1 { fault } else { Fault::None };
        #[cfg(test)]
        let current_fault = if adaptive {
            match fault {
                Fault::SlowPrimary | Fault::SlowSecondary => fault,
                Fault::SlidingReverseAsymmetry if sequence <= u32::from(config.records) / 2 => {
                    Fault::SlowSecondary
                }
                Fault::SlidingReverseAsymmetry => Fault::SlowPrimary,
                _ => current_fault,
            }
        } else {
            current_fault
        };
        let admission_started = Clock::now();
        let streams = timeout_at(
            deadline,
            driver.host_admit(manifest, share, cut, current_fault),
        )
        .await
        .context("Sliding sender admission deadline")??;
        jobs.observe_admission(admission_started);
        jobs.stats.primary_streams += 1;
        jobs.stats.secondary_streams += usize::from(streams.secondary.is_some());
        let credit = Credit {
            manifest,
            capacity: payload.capacity(),
            deadline,
            share,
        };
        jobs.push(
            credit,
            record::send(
                streams,
                Record {
                    manifest,
                    selection,
                    payload,
                    adaptive,
                },
                current_fault,
            ),
            &mut metrics,
            reused,
        )?;
    }
    while !jobs.pending.is_empty() {
        host_commit(&mut driver, &mut jobs, &mut metrics, acknowledged).await?;
    }
    timeout(IO, driver.host_end(fault))
        .await
        .context("Sliding sender End deadline")??;
    measure_paths(&mut metrics, &driver);
    metrics.sliding = Some(jobs.finish()?);
    Ok(metrics)
}

pub(super) async fn receive(
    mut lanes: repair::Lanes<RecvStream>,
    primary: &Connection,
    config: Config,
    fault: Fault,
    published: &AtomicUsize,
) -> Result<Metrics> {
    timeout(IO, async {
        tokio::try_join!(
            lanes.primary.read_to_end(0),
            lanes
                .secondary
                .as_mut()
                .context("Missing sliding secondary setup")?
                .read_to_end(0)
        )?;
        Ok::<(), anyhow::Error>(())
    })
    .await
    .context("Sliding setup FIN deadline")??;
    let mut driver = Driver {
        primary,
        secondary: lanes.secondary_connection,
        tx: lanes.control_tx,
        rx: lanes.control_rx,
        config,
        peer_retired: false,
    };
    let mut jobs = Jobs::default();
    let adaptive = config.mode.continuous_adaptive();
    if adaptive {
        jobs.stats.assignment = Some(Assignment::default());
    }
    let mut metrics = Metrics::default();
    measure_paths(&mut metrics, &driver);
    let mut window = Window::new(WIDTH, WIDTH * config.bytes, FRAGMENT, IO)?;
    let mut sink = codec::Sink::new(config.mode.compact());
    let mut announced_retired = false;
    for sequence in 1..=u32::from(config.records) {
        let mut payload = if jobs.pending.len() == WIDTH {
            let (payload, retired) = viewer_commit(
                &mut driver,
                &mut jobs,
                &mut metrics,
                &mut window,
                &mut sink,
                published,
                fault,
            )
            .await?;
            announced_retired |= retired;
            payload
        } else {
            Vec::new()
        };
        let deadline = Clock::now() + IO;
        let current_fault = if sequence == 1 { fault } else { Fault::None };
        let admission_started = Clock::now();
        let (manifest, share, streams) = timeout_at(
            deadline,
            driver.viewer_admit(sequence, &mut window, &mut announced_retired, current_fault),
        )
        .await
        .context("Sliding receiver admission deadline")??;
        jobs.observe_admission(admission_started);
        let reused = payload.capacity() >= manifest.length;
        // Keep initialized capacity from the previous committed record.
        // Every canonical byte is overwritten and coverage checked before
        // publication; no old byte can satisfy a missing fragment.
        if !reused {
            payload.reserve_exact(manifest.length - payload.len());
        }
        payload.resize(manifest.length, 0);
        let selection = share.map_or(0, Share::mask);
        jobs.stats.primary_streams += 1;
        jobs.stats.secondary_streams += usize::from(streams.secondary.is_some());
        let credit = Credit {
            manifest,
            capacity: payload.capacity(),
            deadline,
            share,
        };
        jobs.push(
            credit,
            record::receive(
                streams,
                Record {
                    manifest,
                    selection,
                    payload,
                    adaptive,
                },
                current_fault,
            ),
            &mut metrics,
            reused,
        )?;
    }
    while !jobs.pending.is_empty() {
        viewer_commit(
            &mut driver,
            &mut jobs,
            &mut metrics,
            &mut window,
            &mut sink,
            published,
            fault,
        )
        .await?;
    }
    timeout(IO, driver.viewer_end(&mut window))
        .await
        .context("Sliding receiver End deadline")??;
    measure_paths(&mut metrics, &driver);
    metrics.sliding = Some(jobs.finish()?);
    Ok(metrics)
}

#[cfg(test)]
#[path = "stripe_sliding_tests.rs"]
mod tests;
