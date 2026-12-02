//! Local generated-data comparison of initialization and steady canvas writes.
use super::*;

const ARMS: usize = 4;
const VALUE: u32 = 0x005A_C173;

// The exact earlier double-fill constructor remains a benchmark reference.
impl AlignedCanvas {
    fn frozen_new(len: usize, value: u32) -> Option<Self> {
        let words = len.checked_add(PAD_WORDS)?;
        let mut storage = Vec::new();
        storage.try_reserve_exact(words).ok()?;
        storage.resize(words, GUARD);
        let misalignment = storage.as_ptr() as usize % ALIGNMENT;
        let start = ((ALIGNMENT - misalignment) % ALIGNMENT) / std::mem::size_of::<u32>();
        storage[start..start + len].fill(value);
        let canvas = Self {
            storage,
            start,
            len,
        };
        canvas.check();
        Some(canvas)
    }

    fn frozen_copy(pixels: &[u32]) -> Option<Self> {
        let mut canvas = Self::frozen_new(pixels.len(), 0)?;
        canvas.as_mut_slice().copy_from_slice(pixels);
        Some(canvas)
    }
}

fn previous(source: &[u32], copy: bool) -> Option<AlignedCanvas> {
    if copy {
        AlignedCanvas::frozen_copy(source)
    } else {
        AlignedCanvas::frozen_new(source.len(), VALUE)
    }
}

fn single_fill(source: &[u32], copy: bool) -> Option<AlignedCanvas> {
    if copy {
        AlignedCanvas::try_from_pixels(source)
    } else {
        AlignedCanvas::try_new(source.len(), VALUE)
    }
}

#[test]
fn aligned_single_fill_preserves_reference_capacity_content_and_guards() {
    for len in [
        0,
        1,
        15,
        16,
        17,
        63,
        64,
        65,
        1023,
        1024,
        960 * 540,
        1920 * 1080,
    ] {
        let source: Vec<_> = (0..len as u32)
            .map(|n| n.wrapping_mul(0x9E37_79B9))
            .collect();
        for copy in [false, true] {
            let a = previous(&source, copy).unwrap();
            let b = single_fill(&source, copy).unwrap();
            a.check();
            b.check();
            assert_eq!(a.as_slice(), b.as_slice());
            assert_eq!(a.capacity(), b.capacity());
            assert_eq!(b.storage.len(), len + PAD_WORDS);
        }
    }
    assert!(AlignedCanvas::try_new(usize::MAX, VALUE).is_none());
}

#[test]
#[ignore = "explicit local generated single-fill allocation matrix"]
fn compact_aligned_single_fill_matrix() {
    type Constructor = fn(&[u32], bool) -> Option<AlignedCanvas>;
    let methods: [Constructor; ARMS] = [previous, previous, single_fill, single_fill];
    for len in [1024, 960 * 540, 1920 * 1080] {
        let source: Vec<_> = (0..len as u32)
            .map(|n| n.wrapping_mul(0x9E37_79B9))
            .collect();
        for copy in [false, true] {
            let expected = if copy {
                source.clone()
            } else {
                vec![VALUE; len]
            };
            let mut samples: [Vec<Duration>; ARMS] =
                std::array::from_fn(|_| Vec::with_capacity(24));
            let mut balance = [[0usize; ARMS]; ARMS];
            let mut capacity = [0usize; ARMS];
            for round in 0..24 {
                for (position, at_position) in balance.iter_mut().enumerate() {
                    let arm = (round + position) % ARMS;
                    at_position[arm] += 1;
                    let make = black_box(methods[arm]);
                    let clock = Instant::now();
                    let canvas = make(black_box(&source), copy).unwrap();
                    samples[arm].push(clock.elapsed());
                    assert_eq!(canvas.as_slice(), expected);
                    canvas.check();
                    capacity[arm] = canvas.capacity() * std::mem::size_of::<u32>();
                }
            }
            assert_eq!(balance, [[6; ARMS]; ARMS]);
            for (arm, times) in samples.iter_mut().enumerate() {
                let total: Duration = times.iter().sum();
                times.sort_unstable();
                println!(
                    "COMPACT_ALIGNED_SINGLE_FILL pixels={len} copy={copy} arm={arm} samples={} capacity_bytes={} total_ms={:.3} median_ms={:.3} max_ms={:.3} checked_pixels={} exact_pixels=true",
                    times.len(),
                    capacity[arm],
                    millis(total),
                    (millis(times[11]) + millis(times[12])) / 2.0,
                    millis(*times.last().unwrap()),
                    len * times.len()
                );
            }
        }
    }
}

const MODES: [CanvasMode; ARMS] = [
    CanvasMode::CopyAligned,
    CanvasMode::CopyAligned,
    CanvasMode::DirectAligned,
    CanvasMode::DirectAligned,
];

fn steady_trial(workload: Workload, frames: usize, trial: usize) -> CorpusEvidence {
    assert!(frames > 0 && frames.is_multiple_of(ARMS));
    let cfg = config();
    let grid = Grid::new(cfg);
    let n = grid.pixels();
    let mut prior = vec![0; n * 3];
    let mut current = prior.clone();
    let mut payload = Vec::with_capacity(MAX_DELTA_BYTES);
    assert!(encode_keyframe(cfg, &prior, &mut payload, MAX_DELTA_BYTES).unwrap());

    // Rotate initialization order independently of application position.
    // Each arm owns its allocation for the entire generated sequence.
    let mut canvases: [Option<EnduranceCanvas>; ARMS] = std::array::from_fn(|_| None);
    let mut init_positions = [0usize; ARMS];
    let mut init_times = [Duration::ZERO; ARMS];
    for position in 0..ARMS {
        let arm = (position + trial) % ARMS;
        let clock = Instant::now();
        let canvas = EnduranceCanvas::decode_initial_keyframe(cfg, &payload, MODES[arm]);
        init_times[arm] = clock.elapsed();
        exact_pixels(&prior, canvas.as_slice());
        canvas.check();
        init_positions[arm] = position;
        canvases[arm] = Some(canvas);
    }
    let mut canvases = canvases.map(Option::unwrap);
    let pointers = canvases.each_ref().map(|c| c.as_slice().as_ptr());
    assert!(
        pointers
            .iter()
            .all(|&p| (p as usize).is_multiple_of(ALIGNMENT))
    );
    let mut samples: [Vec<Duration>; ARMS] = std::array::from_fn(|_| Vec::with_capacity(frames));
    let mut positions = [[0usize; ARMS]; ARMS];
    let mut evidence = CorpusEvidence::new();
    let mut shared_encode = Duration::ZERO;
    let deadline = Duration::from_nanos(16_666_667);
    for frame in 1..=frames {
        let changed = generate_long(grid, &prior, &mut current, workload, frame);
        let clock = Instant::now();
        let result = encode_delta(
            cfg,
            black_box(&prior),
            black_box(&current),
            &mut payload,
            MAX_DELTA_BYTES,
        );
        shared_encode += clock.elapsed();
        assert_eq!(result, Ok(Delta::Encoded));
        assert_eq!(
            usize::from(u16::from_be_bytes([payload[1], payload[2]])),
            changed
        );
        for (position, at_position) in positions.iter_mut().enumerate() {
            let arm = (position + frame + trial) % ARMS;
            at_position[arm] += 1;
            let target = canvases[arm].as_mut_slice();
            let clock = Instant::now();
            apply_delta(cfg, black_box(&payload), black_box(target)).unwrap();
            samples[arm].push(clock.elapsed());
            exact_pixels(&current, canvases[arm].as_slice());
        }
        evidence.record(&payload);
        std::mem::swap(&mut prior, &mut current);
    }
    assert_eq!(positions, [[frames / ARMS; ARMS]; ARMS]);
    assert_eq!(pointers, canvases.each_ref().map(|c| c.as_slice().as_ptr()));
    assert_eq!(evidence.frames, frames);
    for (arm, times) in samples.iter_mut().enumerate() {
        canvases[arm].check();
        let total: Duration = times.iter().sum();
        let within = times.iter().filter(|&&d| d <= deadline).count();
        times.sort_unstable();
        let median = (millis(times[frames / 2 - 1]) + millis(times[frames / 2])) / 2.0;
        println!(
            "COMPACT_ALIGNED_STEADY scene={workload:?} trial={trial} arm={arm} mode={:?} init_position={} frames={frames} init_ms={:.3} apply_total_ms={:.3} apply_median_ms={median:.3} apply_p99_ms={:.3} apply_max_ms={:.3} apply_within={} shared_encode_ms={:.3} canvas_capacity_bytes={} payload_bytes={} fingerprint={:016x} checked_pixels={} shared_payload=true exact_pixels=true",
            MODES[arm],
            init_positions[arm],
            millis(init_times[arm]),
            millis(total),
            millis(times[(frames * 99).div_ceil(100) - 1]),
            millis(*times.last().unwrap()),
            within,
            millis(shared_encode),
            canvases[arm].capacity() * std::mem::size_of::<u32>(),
            evidence.payload_bytes,
            evidence.fingerprint,
            frames * n
        );
    }
    evidence
}

#[test]
fn aligned_initialization_methods_preserve_same_payload_and_history() {
    for workload in [Workload::DensePalette, Workload::Mixed] {
        assert_eq!(steady_trial(workload, 4, 0), steady_trial(workload, 4, 3));
    }
}

#[test]
#[ignore = "explicit local generated same-binary initialization crossover"]
fn compact_aligned_steady_state_matrix() {
    for workload in [
        Workload::Ui,
        Workload::Mixed,
        Workload::DenseRuns,
        Workload::DensePalette,
        Workload::DenseVariedPalette,
    ] {
        let first = steady_trial(workload, 16, 0);
        for trial in 1..ARMS {
            assert_eq!(first, steady_trial(workload, 16, trial));
        }
    }
}
