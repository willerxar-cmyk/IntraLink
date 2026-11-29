# Bounded staged D3D11 readback experiment

## Scope and invariants

The normal Host retains the existing synchronous WGC readback and portable software codec. The explicit Windows WGC diagnostic `desktop-profile-check --staged-readback` compares a staged GPU copy with that synchronous path. It uses only an owned, labeled calm generated window, fresh authenticated loopback identities, fixed v8 Compact at 1080p60/quality 75, and the existing ordered encoder lane. No new remote mode, capture permission, wire field, NVIDIA codec, dependency, driver or global timer configuration is introduced.

The native Readback adapter separates copy submission from completion, retaining at most one pending staging resource and the exact immediate context. Geometry, format, device and context are validated before submission. The experimental path calls CopyResource and Flush once, then checks Map with D3D11_MAP_FLAG_DO_NOT_WAIT. Only DXGI_ERROR_WAS_STILL_DRAWING is treated as not ready; other errors fail closed. The synchronous path uses the same validated native boundary with blocking Map and without the experimental Flush. Successful Map is scoped by the existing Unmap guard. A second copy, retargeting or duplicate completion is rejected while appropriate; incomplete polls do not mutate the CPU destination. Driver errors after submission are terminal for that capture session.

The callback lock protects generation selection, scale submission, copy submission and each completion poll. Between polls the lock is released, permitting WGC updates to the separate latest surface. The retained generation and output dimensions describe the original submitted copy, not a newer callback; immediate-context command ordering preserves its pixels. The foreground diagnostic starts staging only after an actual authenticated demand and its capture-start grant. It owns that request until a matching result, never speculatively reading a new generation. At most one staging copy is pending, and it reserves an existing local demand; the transport's existing two-demand FIFO window and eight-record credit remain unchanged.

The foreground select loop can publish a preceding completed encoder result while the GPU copy is pending. Polls have a nominal minimum spacing of 1 ms, using the existing portable absolute-deadline wait. Windows scheduling may delay the wake; there is no busy spin or claim of microsecond scheduling. Source identity, local cancellation and known capture liveness are checked on every poll and again before publication. Generation search retains a 2 s initial/17 ms subsequent budget; after submission, completion has a separate 100 ms bound. A timed-out submitted copy fails the diagnostic, never masquerading as a no-update. The stop path drops the pending request and stops the capture session; synchronous native driver calls still have no proven hard preemption guarantee. The staged path remains diagnostic-only.

## Measurement methodology

The new command compares blocking/staged/staged/blocking, 180 records per run, same transport and calm fixture, followed by a separate full-pixel visual test of staged mode with 60 records. Normal pipeline, visual and capture-lock diagnostics retain their existing 60-record scopes. The existing full-pixel regression compares decoded RGB against each actual captured reference; the additional native geometry diagnostic checks exact synthetic RGBA bytes, rejects pending overwrite/retarget and duplicate completion, verifies staging reuse, and drops an outstanding copy before verifying recovery with a fresh native readback.

Staged interpoll wait includes wall time spent elsewhere in the foreground event loop, including potential publication of preceding results. Staged Map time is the sum of native Map call durations, not the total GPU completion delay; copy submission includes the experimental Flush. Neither is isolated GPU execution time. The staged diagnostic adds poll counts, staged interpoll timing and preserves timing sample/interval consistency checks. Compare changed frames, repeats, no-updates, total wall time and stage tails; do not infer a throughput gain merely from a lower Map call time. Record actual exit codes and repeat measurements without concurrent compilation. Do not promote the experimental path without reproducible benefit, physical authorization tests and cancellation qualification. No capture-to-photon or physical network throughput claim.


### Staged D3D11 readback qualification (2026-11-27)

Implementation 507afc0. Build/automated gate PID 18660 exited 2 (300.83 s) ONLY at the concurrent-build guard after successful locked portable Release; 98 standalone, 219 CPU workspace, 232 NVIDIA workspace, 61 scalar app tests, fmt and four strict Clippy configurations all passed. WGC dependency tree excludes mini-cuda/mini-nvcodec. No Rust warning or error. After confirming the competing Rust build ended and verifying the exact Release hash, native gate PID 7624 exited 0 (33.58 s): geometry including exact synthetic staged RGBA/pending overwrite/reset/duplicate completion/reuse/cancel-drop and fresh recovery, pipeline, visual, capture-lock, staged-readback, retarget 30/30, diff check and unchanged Cargo.lock all passed. Repeat PID 20252 exited 0 (17.15 s); no cargo/rustc detected at native-run boundaries. Evidence benchmarks/staged-readback-validation-20261127.txt, staged-readback-native-20261127.txt and staged-readback-repeat-20261127.txt. Preserve the initial exit 2 as a real guard outcome, not a failed Rust test.

Same 1080p60 Compact quality75 calm window, ordered two-demand pipeline, real authenticated local QUIC. First ABBA 180 records each: blocking changed FPS 51.56/47.41, staged 48.73/45.81; repeat blocking 48.10/45.14, staged 48.09/49.76. Across both comparisons blocking 708 changed frames over 14.766 s (~47.95 FPS), staged 712 over 14.816 s (~48.06 FPS). Staged delivered 7 repeats and 1 no-update, blocking 12 repeats. Not a reproducible throughput gain. Four staged runs performed 946 Map polls. Map CPU-call p50 blocking 3.849–7.121 ms vs staged 0.032–0.051 ms; publication delay p95 blocking 0.089–8.413 ms vs staged 0.077–0.147 ms. The improvement is in foreground blocking/publication tails, not elimination of GPU work; staged interpoll p50 7.690–9.227 ms, full capture p50 staged 9.107–10.917 ms vs blocking 5.218–8.462 ms. Timer granularity, scheduling and other foreground work remain confounded. Keep experimental policy disabled for ordinary Host; compare explicit high-resolution wait next. Normal 60-record pipeline changed FPS 50.52/47.50.

Full-pixel visual checks across ordinary, bounded-lock and staged runs compared 609638400 pixels in 294 changed frames, including 116 staged frames/240537600 pixels. Max channel MAE 1.1542, max block MAE 5.2227, large-error fraction 0 for every run; no evidence of arbitrary-content or physical presentation certification. Native geometry/retarget gates passed. Application-level cancellation during a pending GPU readback is not separately fault-injected; native dropped-copy recovery is verified. No physical 1080p60 proof, no mandatory GPU/NVIDIA, no wire or credit change.

Artifact dist/intralink-windows-x64-staged-readback-wgc-portable-preview.exe, 15313408 bytes, SHA256 989a1fdb2a8181cc5a7784dcad32ad9e2f2902d01e3c8dd729aafd2cfdb83b8f.

Next: implement optional CUDA-independent Windows high-resolution absolute-deadline waiting with request-specific replies and safe cancellation. Preserve portable Tokio as default; measure both capture grant and staged poll lateness independently (do not infer timer granularity from interpoll wall time alone). Prefer bounded event/readiness notifications when supported by the actual driver; compare same-scene longer ABBA including no-update, true ACK arrival, CPU/RAM and actual publication metrics. No global timer changes or busy spin. Before enabling staged Host, exercise cancel/timeout/closure/geometry change while staging is pending, verify exact generation and authorization, and establish reproducible benefit. Adaptive pipeline barriers, physical sessions and decoder containment remain pending.

## Extended native pacing diagnostic (2026-11-29)

The same generated-window, fixed v8, authenticated QUIC loopback can
now run 60-1200 records with explicit --pipeline-staged:

    intralink desktop-profile-check --pipeline --pipeline-records 1200 --pipeline-staged --precise-pacing

Omit --pipeline-staged for the synchronous baseline, or omit
--precise-pacing to compare staged Tokio waits. These flags never change
production host defaults. The short --staged-readback comparison remains.

One absolute deadline is eligible at a time: a pending staged capture
owns the existing authenticated demand and its poll deadline; otherwise
the next eligible capture-start grant supplies the deadline. Precise
mode reuses the same private cancellation-safe deadline worker for
both, without an additional timer or busy spin. A pending grant or
staging reply cancellation is observed before the ordered publication
branch. Preserve the existing generation and submitted-copy deadlines,
one staging allocation owner, source/health rechecks and ordered encoder
base. Staging cancellation drops the owned request and joins cleanup;
a driver call already in progress cannot be forcibly preempted.

Measure staged_wake_lateness independently of staged_interpoll_wait
(which includes useful foreground work) and Map CPU-call wall time.
No isolated GPU execution duration is inferred. For a separate visual
run use exactly 60 records and --pipeline-verify, with the same staging
and pacing options. The full-pixel check is not a throughput benchmark.
Both modes must preserve exact geometry and existing fidelity thresholds.
Do not enable staging in ordinary sharing or propagate precise pacing
to combined/adaptive producers until native cancellation, actual
owner-authorized physical presentation and repeatable performance gates pass.
