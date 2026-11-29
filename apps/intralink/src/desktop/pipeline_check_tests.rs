use super::*;

#[test]
fn diagnostic_wire_deadline_covers_extended_records_and_preserves_short_run() -> Result<()> {
    let short = CapturePolicy {
        bounded_lock_wait: false,
        staged_readback: false,
        samples: SAMPLES,
        limit: LIMIT,
        precise_pacing: false,
    };
    assert_eq!(diagnostic_config(short)?.seconds(), 12);
    assert!(
        diagnostic_config(CapturePolicy {
            samples: MAX_EXTENDED_RECORDS,
            ..short
        })
        .is_err()
    );
    let extended = CapturePolicy {
        samples: MAX_EXTENDED_RECORDS,
        limit: EXTENDED_LIMIT,
        ..short
    };
    let config = diagnostic_config(extended)?;
    assert_eq!(config.seconds(), 42);
    assert!(config.max_frames() > extended.samples);
    assert!(Duration::from_secs(config.seconds()) > extended.limit);
    assert!(config.seconds() < 45);
    Ok(())
}
