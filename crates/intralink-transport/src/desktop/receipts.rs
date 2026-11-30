//! Ordered receipt feedback shared by desktop capture paths.
use super::*;

pub(super) struct Receipt {
    pub bytes: [u8; 4],
    pub arrived: Option<Instant>,
}

impl Receipt {
    pub(super) fn new(bytes: [u8; 4], observed: bool) -> Self {
        Self {
            bytes,
            arrived: observed.then(Instant::now),
        }
    }
}

pub(super) fn acknowledge(
    credit: &mut CreditWindow,
    receipt: Receipt,
    monitor: Option<&mut telemetry::Monitor>,
) -> Result<()> {
    ensure!(
        credit.acknowledge(receipt.bytes),
        "Invalid frame acknowledgment"
    );
    if let Some(monitor) = monitor {
        monitor.received(receipt.arrived, credit)?;
    }
    Ok(())
}

pub(super) fn drain(
    credit: &mut CreditWindow,
    receipts: &mut mpsc::Receiver<Receipt>,
    mut monitor: Option<&mut telemetry::Monitor>,
) -> Result<()> {
    loop {
        match receipts.try_recv() {
            Ok(receipt) => acknowledge(credit, receipt, monitor.as_deref_mut())?,
            Err(mpsc::error::TryRecvError::Empty) => return Ok(()),
            Err(mpsc::error::TryRecvError::Disconnected) => {
                bail!("Desktop receipt stream closed")
            }
        }
    }
}

pub(super) fn pressure(credit: &CreditWindow, credit_wait: bool) -> ReceiptPressure {
    // Preserve foreground congestion evidence across a credit wait,
    // but never train quality on intentional background throttling.
    if credit.limit().get() < MAX_IN_FLIGHT_RECORDS {
        // A deliberately small local window is not evidence of congestion.
        // Never lower fidelity just because its configured ceiling was reached.
        return if credit.priority() == ViewPriority::Foreground
            && !credit_wait
            && credit.outstanding() == 0
        {
            ReceiptPressure::Low
        } else {
            ReceiptPressure::Neutral
        };
    }
    let outstanding = if credit_wait {
        MAX_IN_FLIGHT_RECORDS
    } else {
        credit.outstanding()
    };
    ReceiptPressure::from_backlog(outstanding, credit.priority())
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::desktop::ack;

    #[test]
    fn queued_priority_overrides_full_window_pressure() {
        let mut credit = CreditWindow::default();
        for _ in 0..MAX_IN_FLIGHT_RECORDS {
            assert!(credit.record_sent());
        }
        let (tx, mut rx) = mpsc::channel(MAX_IN_FLIGHT_RECORDS);
        tx.try_send(Receipt::new(ack(1).unwrap(), false)).unwrap();
        tx.try_send(Receipt::new(
            ack_with_priority(2, ViewPriority::Background).unwrap(),
            false,
        ))
        .unwrap();
        drain(&mut credit, &mut rx, None).unwrap();
        assert_eq!(credit.outstanding(), MAX_IN_FLIGHT_RECORDS - 2);
        assert_eq!(pressure(&credit, true), ReceiptPressure::Neutral);
        tx.try_send(Receipt::new(ack(3).unwrap(), false)).unwrap();
        drain(&mut credit, &mut rx, None).unwrap();
        assert_eq!(pressure(&credit, true), ReceiptPressure::High);
    }

    #[test]
    fn small_local_window_does_not_train_quality_on_intentional_backpressure() {
        use intralink_core::desktop::LocalCreditLimit;
        for cap in 1..MAX_IN_FLIGHT_RECORDS {
            let mut credit = CreditWindow::with_limit(LocalCreditLimit::new(cap as u8).unwrap());
            assert_eq!(pressure(&credit, false), ReceiptPressure::Low);
            for _ in 0..cap {
                assert!(credit.record_sent());
            }
            assert_eq!(pressure(&credit, false), ReceiptPressure::Neutral);
            assert!(credit.acknowledge(ack(1).unwrap()));
            assert_eq!(pressure(&credit, true), ReceiptPressure::Neutral);
            if cap > 1 {
                assert!(
                    credit.acknowledge(ack_with_priority(2, ViewPriority::Background).unwrap())
                );
                assert_eq!(pressure(&credit, false), ReceiptPressure::Neutral);
            }
        }
    }

    #[test]
    fn closed_or_invalid_receipts_are_terminal() {
        let (tx, mut rx) = mpsc::channel(1);
        let mut credit = CreditWindow::default();
        assert!(credit.record_sent());
        tx.try_send(Receipt::new(ack(2).unwrap(), false)).unwrap();
        assert!(drain(&mut credit, &mut rx, None).is_err());
        assert_eq!(credit.outstanding(), 1);
        drop(tx);
        assert!(drain(&mut credit, &mut rx, None).is_err());
    }
}
