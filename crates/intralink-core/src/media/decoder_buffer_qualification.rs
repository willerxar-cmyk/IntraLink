//! Generated local decoder experiment: cross input allocation and canvas offsets.
use super::*;
use std::hint::black_box;

const SLOTS: usize = 4;
const CYCLE: usize = SLOTS * SLOTS;
const ALIGN: usize = 64;
const MARKER: u32 = 0xA5A5_A5A5;

#[derive(Clone, Copy, Debug)]
enum Layout {
    Independent,
    SharedRecord,
}

fn slots(layout: Layout, frame: usize, position: usize) -> (usize, usize) {
    let record = match layout {
        Layout::Independent => (position + frame % SLOTS) % SLOTS,
        Layout::SharedRecord => frame % SLOTS,
    };
    let canvas = (position + frame / SLOTS) % SLOTS;
    (record, canvas)
}

fn offset<T>(storage: &[T], desired: usize) -> usize {
    let size = std::mem::size_of::<T>();
    let current = storage.as_ptr() as usize % ALIGN;
    let shift = (desired + ALIGN - current) % ALIGN;
    assert!(shift.is_multiple_of(size));
    shift / size
}

#[test]
fn decoder_buffer_schedule_balances_record_canvas_position() {
    for layout in [Layout::Independent, Layout::SharedRecord] {
        let mut counts = [[[0usize; SLOTS]; SLOTS]; SLOTS];
        for frame in 0..CYCLE {
            let mut used = [false; SLOTS];
            for (position, at_position) in counts.iter_mut().enumerate() {
                let (record, canvas) = slots(layout, frame, position);
                assert!(!used[canvas]);
                used[canvas] = true;
                at_position[record][canvas] += 1;
            }
        }
        assert_eq!(counts, [[[1; SLOTS]; SLOTS]; SLOTS]);
    }
}

fn run_layout(scene: Scene, layout: Layout, cycles: usize) {
    let cfg = config();
    let grid = Grid::new(cfg);
    let n = grid.pixels();
    let mut source = vec![0u8; n * 3];
    let mut next = source.clone();
    let mut payload = Vec::with_capacity(MAX_DELTA_BYTES);
    let mut records: [Vec<u8>; SLOTS] = std::array::from_fn(|_| vec![0; MAX_DELTA_BYTES + ALIGN]);
    let mut canvases: [Vec<u32>; SLOTS] = std::array::from_fn(|_| vec![MARKER; n + ALIGN / 4]);

    // The same allocations are reused across trials. Rotate requested
    // alignments independently so identity and offset are not confounded.
    for trial in 0..cycles {
        let record_alignment: [usize; SLOTS] =
            std::array::from_fn(|slot| ((slot + trial) % SLOTS) * 16);
        let canvas_alignment: [usize; SLOTS] =
            std::array::from_fn(|slot| ((slot + trial * 3) % SLOTS) * 16);
        let rs: [usize; SLOTS] =
            std::array::from_fn(|slot| offset(&records[slot], record_alignment[slot]));
        let cs: [usize; SLOTS] =
            std::array::from_fn(|slot| offset(&canvases[slot], canvas_alignment[slot]));
        source.fill(0);
        next.fill(0);
        for (canvas, &start) in canvases.iter_mut().zip(&cs) {
            canvas.fill(MARKER);
            canvas[start..start + n].fill(0);
        }
        let mut times: [[Vec<Duration>; SLOTS]; SLOTS] =
            std::array::from_fn(|_| std::array::from_fn(|_| Vec::with_capacity(SLOTS)));
        let mut positions = [[[0usize; SLOTS]; SLOTS]; SLOTS];
        let mut bytes = 0usize;
        for frame in 0..CYCLE {
            generate(grid, &source, &mut next, scene, (frame + 1) as u8);
            assert_eq!(
                encode_delta(cfg, &source, &next, &mut payload, MAX_DELTA_BYTES),
                Ok(Delta::Encoded)
            );
            assert!(payload.len() <= MAX_DELTA_BYTES);
            bytes += payload.len();
            // Copy identical payloads outside the measured decoder phase.
            for (record, &start) in records.iter_mut().zip(&rs) {
                record[start..start + payload.len()].copy_from_slice(&payload);
            }
            for (position, at_position) in positions.iter_mut().enumerate() {
                let (r, c) = slots(layout, frame, position);
                at_position[r][c] += 1;
                let data = &records[r][rs[r]..rs[r] + payload.len()];
                let canvas = &mut canvases[c][cs[c]..cs[c] + n];
                assert_eq!(data, payload);
                assert_eq!(data.as_ptr() as usize % ALIGN, record_alignment[r]);
                assert_eq!(canvas.as_ptr() as usize % ALIGN, canvas_alignment[c]);
                let start = Instant::now();
                apply_delta(cfg, black_box(data), black_box(canvas)).unwrap();
                let elapsed = start.elapsed();
                times[r][c].push(elapsed);
                exact_pixels(&next, canvas);
            }
            for (canvas, &start) in canvases.iter().zip(&cs) {
                assert!(canvas[..start].iter().all(|&p| p == MARKER));
                assert!(canvas[start + n..].iter().all(|&p| p == MARKER));
            }
            std::mem::swap(&mut source, &mut next);
        }
        assert_eq!(positions, [[[1; SLOTS]; SLOTS]; SLOTS]);
        for (r, row) in times.iter_mut().enumerate() {
            for (c, samples) in row.iter_mut().enumerate() {
                assert_eq!(samples.len(), SLOTS);
                let total: Duration = samples.iter().sum();
                samples.sort_unstable();
                let median = (millis(samples[1]) + millis(samples[2])) / 2.0;
                println!(
                    "COMPACT_DECODER_OFFSET scene={scene:?} layout={layout:?} trial={trial} record_slot={r} canvas_slot={c} record_align={} canvas_align={} samples={} total_ms={:.3} median_ms={median:.3} max_ms={:.3}",
                    record_alignment[r],
                    canvas_alignment[c],
                    samples.len(),
                    millis(total),
                    millis(*samples.last().unwrap())
                );
            }
        }
        println!(
            "COMPACT_DECODER_OFFSET_CHECK scene={scene:?} layout={layout:?} trial={trial} frames={CYCLE} applies={} checked_pixels={} payload_bytes={bytes} exact_pixels=true exact_bytes=true guards=true",
            CYCLE * SLOTS,
            CYCLE * SLOTS * n
        );
    }
}

#[test]
fn decoder_buffer_offsets_preserve_generated_history_and_guards() {
    for layout in [Layout::Independent, Layout::SharedRecord] {
        run_layout(Scene::DensePalette, layout, 1);
        run_layout(Scene::Mixed, layout, 1);
    }
}

#[test]
#[ignore = "explicit local generated decoder allocation and offset comparison"]
fn compact_decoder_buffer_offset_matrix() {
    for scene in [
        Scene::DensePalette,
        Scene::DenseVariedPalette,
        Scene::DenseRuns,
        Scene::Mixed,
    ] {
        for layout in [Layout::Independent, Layout::SharedRecord] {
            run_layout(scene, layout, SLOTS);
        }
    }
}
