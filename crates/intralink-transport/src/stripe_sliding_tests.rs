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
        share: Some(Share::Equal),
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
