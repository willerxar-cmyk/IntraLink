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
use record::{Completion, ODD, Pair, Record, SECONDARY_BUDGET};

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
    pub ack_samples: usize,
    pub ack_p50_us: u64,
    pub ack_p95_us: u64,
    pub ack_max_us: u64,
}

impl Stats {
    pub fn report(&self, role: &str) {
        println!(
            "STRIPE_SLIDING role={role} refills_while_pending={} reused_payload_buffers={} out_of_order_worker_results={} peak_owned_payload_capacity={} primary_record_streams={} secondary_record_streams={} ack_samples={} ack_p50_us={} ack_p95_us={} ack_max_us={} scope=local_admission_to_ack_not_network_rtt_or_rss",
            self.refills,
            self.reused,
            self.out_of_order,
            self.peak_capacity,
            self.primary_streams,
            self.secondary_streams,
            self.ack_samples,
            self.ack_p50_us,
            self.ack_p95_us,
            self.ack_max_us
        );
    }
}

fn admission(manifest: Manifest, active: bool) -> [u8; ADMISSION_BYTES] {
    let mut wire = [0; ADMISSION_BYTES];
    wire[..MANIFEST_BYTES].copy_from_slice(&manifest_wire(manifest));
    wire[MANIFEST_BYTES] = u8::from(active);
    wire
}

fn end_marker(sequence: u32) -> [u8; ADMISSION_BYTES] {
    let mut wire = [0; ADMISSION_BYTES];
    wire[..4].copy_from_slice(&sequence.to_be_bytes());
    wire
}

fn receipt(sequence: u32, retired: bool) -> [u8; RECEIPT_BYTES] {
    let mut wire = [0; RECEIPT_BYTES];
    wire[..8].copy_from_slice(&ack(sequence));
    wire[8] = u8::from(retired);
    wire
}

fn is_retired(connection: &Connection) -> bool {
    connection.close_reason().is_some()
}

fn retire(connection: &Connection) {
    if !is_retired(connection) {
        connection.close(0u32.into(), b"sliding secondary retired");
    }
}

struct Driver<'a> {
    primary: &'a Connection,
    secondary: Connection,
    tx: SendStream,
    rx: RecvStream,
    config: Config,
    peer_retired: bool,
}

impl Driver<'_> {
    async fn host_admit(
        &mut self,
        manifest: Manifest,
        active: bool,
        cut: bool,
        fault: Fault,
    ) -> Result<Pair<SendStream>> {
        let wire = admission(manifest, active);
        self.tx.write_all(&wire).await?;
        let mut echoed = [0; ADMISSION_BYTES];
        self.rx.read_exact(&mut echoed).await?;
        ensure!(echoed == wire, "Sliding admission confirmation mismatch");
        let (mut tx, rx) = self.primary.open_bi().await?;
        let binding = wire;
        #[cfg(test)]
        let binding = if fault == Fault::BadRecordBinding {
            let mut wrong = wire;
            wrong[0] ^= 1;
            wrong
        } else {
            binding
        };
        #[cfg(not(test))]
        let _ = fault;
        tx.write_all(&binding).await?;
        if cut {
            retire(&self.secondary);
        }
        let secondary = if active && !is_retired(&self.secondary) {
            match timeout(SECONDARY_BUDGET, async {
                let mut stream = self.secondary.open_uni().await?;
                let binding = wire;
                #[cfg(test)]
                let binding = if fault == Fault::BadSecondaryBinding {
                    let mut wrong = wire;
                    wrong[0] ^= 1;
                    wrong
                } else {
                    binding
                };
                stream.write_all(&binding).await?;
                Ok::<_, anyhow::Error>(stream)
            })
            .await
            {
                Ok(Ok(stream)) => Some(stream),
                _ => {
                    retire(&self.secondary);
                    None
                }
            }
        } else {
            None
        };
        Ok(Pair {
            primary: (tx, rx),
            secondary,
            secondary_connection: self.secondary.clone(),
            #[cfg(test)]
            primary_connection: self.primary.clone(),
        })
    }

    async fn viewer_admit(
        &mut self,
        sequence: u32,
        window: &mut Window,
        announced_retired: &mut bool,
        fault: Fault,
    ) -> Result<(Manifest, bool, Pair<RecvStream>)> {
        let mut wire = [0; ADMISSION_BYTES];
        self.rx.read_exact(&mut wire).await?;
        let active = wire[MANIFEST_BYTES] == 1;
        ensure!(
            wire[MANIFEST_BYTES] <= 1 && (!active || !*announced_retired),
            "Invalid sliding lane state or reactivation"
        );
        let manifest = parse_manifest(wire[..MANIFEST_BYTES].try_into()?, sequence, self.config)?;
        window.reserve_detached(manifest, Clock::now())?;
        if !active {
            *announced_retired = true;
            retire(&self.secondary);
        }
        let echoed = wire;
        #[cfg(test)]
        let echoed = if fault == Fault::BadAdmission {
            let mut wrong = wire;
            wrong[0] ^= 1;
            wrong
        } else {
            echoed
        };
        #[cfg(not(test))]
        let _ = fault;
        self.tx.write_all(&echoed).await?;
        let (tx, mut rx) = self.primary.accept_bi().await?;
        let mut binding = [0; ADMISSION_BYTES];
        rx.read_exact(&mut binding).await?;
        ensure!(binding == wire, "Sliding primary binding mismatch");
        let secondary = if active && !is_retired(&self.secondary) {
            match timeout(SECONDARY_BUDGET, async {
                let Ok(mut stream) = self.secondary.accept_uni().await else {
                    return Ok(None);
                };
                let mut binding = [0; ADMISSION_BYTES];
                if stream.read_exact(&mut binding).await.is_err() {
                    return Ok(None);
                }
                ensure!(binding == wire, "Sliding secondary binding mismatch");
                Ok::<_, anyhow::Error>(Some(stream))
            })
            .await
            {
                Ok(Ok(Some(stream))) => Some(stream),
                Ok(Err(error)) => return Err(error),
                _ => {
                    retire(&self.secondary);
                    None
                }
            }
        } else {
            None
        };
        Ok((
            manifest,
            active,
            Pair {
                primary: (tx, rx),
                secondary,
                secondary_connection: self.secondary.clone(),
                #[cfg(test)]
                primary_connection: self.primary.clone(),
            },
        ))
    }

    async fn read_receipt(&mut self, sequence: u32) -> Result<()> {
        let mut wire = [0; RECEIPT_BYTES];
        self.rx.read_exact(&mut wire).await?;
        let retired = wire[8] == 1;
        ensure!(
            wire == receipt(sequence, retired) && (!self.peer_retired || retired),
            "Invalid sliding ordered receipt"
        );
        if retired {
            self.peer_retired = true;
            retire(&self.secondary);
        }
        Ok(())
    }

    async fn host_end(&mut self, fault: Fault) -> Result<()> {
        let sequence = u32::from(self.config.records) + 1;
        let wire = end_marker(sequence);
        #[cfg(test)]
        let wire = if fault == Fault::BadEnd {
            end_marker(sequence + 1)
        } else {
            wire
        };
        #[cfg(not(test))]
        let _ = fault;
        self.tx.write_all(&wire).await?;
        self.read_receipt(sequence).await?;
        self.rx.read_to_end(0).await?;
        self.tx.finish()?;
        ensure!(
            self.tx.stopped().await?.is_none(),
            "Sliding End control reset"
        );
        Ok(())
    }

    async fn viewer_end(&mut self, window: &mut Window) -> Result<()> {
        let sequence = u32::from(self.config.records) + 1;
        let mut wire = [0; ADMISSION_BYTES];
        self.rx.read_exact(&mut wire).await?;
        ensure!(wire == end_marker(sequence), "Invalid sliding End");
        window.finish((sequence - 1) as usize, Clock::now())?;
        self.tx
            .write_all(&receipt(sequence, is_retired(&self.secondary)))
            .await?;
        self.tx.finish()?;
        self.rx.read_to_end(0).await?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Credit {
    manifest: Manifest,
    capacity: usize,
    deadline: Clock,
    active: bool,
}

// All in-flight and completed-but-uncommitted buffers share these credits.
// JoinSet aborts every remaining worker on failure or owner cancellation.
#[derive(Default)]
struct Jobs {
    pending: VecDeque<Credit>,
    ready: BTreeMap<usize, Completion>,
    workers: JoinSet<Result<(usize, Completion)>>,
    stats: Stats,
    ack_samples: Vec<u64>,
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
        metrics.recovery.primary_only_records += usize::from(!credit.active);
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
        self.ack_samples.sort_unstable();
        let count = self.ack_samples.len();
        self.stats.ack_samples = count;
        if count != 0 {
            self.stats.ack_p50_us = self.ack_samples[count.div_ceil(2) - 1];
            self.stats.ack_p95_us = self.ack_samples[(count * 95).div_ceil(100) - 1];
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
        let selection = if active { ODD } else { 0 };
        let cut = active
            && config.mode.window_cutover()
            && sequence == (u32::from(config.records) / 2).max(1);
        #[cfg(test)]
        let cut = cut
            || (sequence == 1
                && matches!(fault, Fault::PrimaryDuringRepair | Fault::RepeatedRepair));
        let current_fault = if sequence == 1 { fault } else { Fault::None };
        let streams = timeout_at(
            deadline,
            driver.host_admit(manifest, active, cut, current_fault),
        )
        .await
        .context("Sliding sender admission deadline")??;
        jobs.stats.primary_streams += 1;
        jobs.stats.secondary_streams += usize::from(streams.secondary.is_some());
        let credit = Credit {
            manifest,
            capacity: payload.capacity(),
            deadline,
            active,
        };
        jobs.push(
            credit,
            record::send(
                streams,
                Record {
                    manifest,
                    selection,
                    payload,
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
        let (manifest, active, streams) = timeout_at(
            deadline,
            driver.viewer_admit(sequence, &mut window, &mut announced_retired, current_fault),
        )
        .await
        .context("Sliding receiver admission deadline")??;
        let reused = payload.capacity() >= manifest.length;
        // Keep initialized capacity from the previous committed record.
        // Every canonical byte is overwritten and coverage checked before
        // publication; no old byte can satisfy a missing fragment.
        if !reused {
            payload.reserve_exact(manifest.length - payload.len());
        }
        payload.resize(manifest.length, 0);
        let selection = if active { ODD } else { 0 };
        jobs.stats.primary_streams += 1;
        jobs.stats.secondary_streams += usize::from(streams.secondary.is_some());
        let credit = Credit {
            manifest,
            capacity: payload.capacity(),
            deadline,
            active,
        };
        jobs.push(
            credit,
            record::receive(
                streams,
                Record {
                    manifest,
                    selection,
                    payload,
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
mod tests {
    use super::*;
    use crate::stripe_window::FrameKind;
    use std::sync::Arc;

    struct DropProbe(Arc<AtomicUsize>);
    impl Drop for DropProbe {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::AcqRel);
        }
    }

    fn credit(sequence: usize, life: Duration) -> Credit {
        Credit {
            manifest: Manifest {
                sequence,
                epoch: 1,
                length: 1,
                kind: FrameKind::Keyframe,
            },
            capacity: 1,
            deadline: Clock::now() + life,
            active: true,
        }
    }

    #[tokio::test]
    async fn striped_fixture_sliding_global_worker_bound_and_cancellation() -> Result<()> {
        let drops = Arc::new(AtomicUsize::new(0));
        let mut jobs = Jobs::default();
        let mut metrics = Metrics::default();
        for sequence in 1..=WIDTH {
            let probe = DropProbe(drops.clone());
            jobs.push(
                credit(sequence, IO),
                async move {
                    let _probe = probe;
                    std::future::pending::<Result<Completion>>().await
                },
                &mut metrics,
                false,
            )?;
        }
        let extra = DropProbe(drops.clone());
        assert!(
            jobs.push(
                credit(WIDTH + 1, IO),
                async move {
                    let _probe = extra;
                    std::future::pending::<Result<Completion>>().await
                },
                &mut metrics,
                false
            )
            .is_err()
        );
        assert_eq!(metrics.peak_records, WIDTH);
        assert_eq!(jobs.workers.len(), WIDTH);
        drop(jobs);
        timeout(Duration::from_secs(2), async {
            while drops.load(Ordering::Acquire) != WIDTH + 1 {
                tokio::task::yield_now().await;
            }
        })
        .await?;
        Ok(())
    }

    #[tokio::test]
    async fn striped_fixture_sliding_silent_worker_expires() -> Result<()> {
        let mut jobs = Jobs::default();
        let mut metrics = Metrics::default();
        let probe_count = Arc::new(AtomicUsize::new(0));
        let probe = DropProbe(probe_count.clone());
        jobs.push(
            credit(1, Duration::from_millis(40)),
            async move {
                let _probe = probe;
                std::future::pending::<Result<Completion>>().await
            },
            &mut metrics,
            false,
        )?;
        assert!(jobs.pop().await.is_err());
        assert_eq!(jobs.ack_samples.len(), 0);
        drop(jobs);
        timeout(Duration::from_secs(2), async {
            while probe_count.load(Ordering::Acquire) != 1 {
                tokio::task::yield_now().await;
            }
        })
        .await?;
        Ok(())
    }
}
