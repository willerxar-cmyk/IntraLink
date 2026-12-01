# SUPER PROMPT INTRALINK — CANONICAL CONTINUATION
Updated 2026-12-01. Continue the existing Rust project; do not restart.

## Mission and authority
Build a universal secure P2P KVM for Windows/Linux first, Android when
available, eventually macOS/iOS where supported. Aim for sustained adaptive
1080p60, low latency, fidelity, asynchronous multi-channel reconstruction,
selective recovery and up to eight independently authorized devices.
Measure rather than assume throughput, frame age, CPU/GPU/RSS and loss.

Repository https://github.com/willerxar-cmyk/IntraLink
Branch qualification/tile-recycle-20261130. Latest published integrated
Compact runtime candidate: 1766ff4f8d84d0c004d3b493d5627fab5c404409.
Subsequent test-only/evidence checkpoints follow; verify actual HEAD and
origin before continuing. Aligned-run integration remains held as a patch,
not applied in the published runtime. Active scope: local generated RGB
codec qualification, tests, benchmarks and documentation only. Historical
transport and product references are not active execution instructions.
Windows i9 RDC af27c91c-6f94-4f61-a934-0c3dc3c2c0a6,
D:\IntraLink-tile-recycle-qualification-20261130.
Linux ProLiant RDC 35d2c0ff-211b-412e-ac91-6829d0083f96,
~/IntraLink-tile-recycle-qualification-20261130.
Windows Xeon RTX3090 RDC 36e9979f-ec21-4842-8a40-7aaf5d702737;
inspect concurrent builds before use. Main D:\IntraLink at
47823624a906719ce049e00065ad2f95502223fa; preserve existing dirty
crates/intralink-core/src/media/compact.rs. No new checkout, reset/clean/stash,
main merge, force-push, other project interference, network/firewall/VPN,
service/privilege/credential modifications or third-party process termination.
Inspect devices, Git status/HEAD/worktrees/ls-remote, Cargo/rustc/FFmpeg
processes and locks first. Real capture/presentation/input only with
separate owner-local consent. Use Remote Desktop Commander and Superpowers,
real independent agents when available, disjoint tasks and verified review.
Codex gpt-6.2-astra and gpt-5.3-codex unavailable in recent attempts;
zero completed independent agents this cycle. Coordinator self-reviewed.

## Permanent document policy
This is the sole active super prompt. Update this exact file in place, never
generate dated copies or restore obsolete prompt files to the working tree.
45 obsolete prompts were removed from the qualification branch in d8e9e86.
All historical versions, including the former 813-line master, remain in Git
at 8458148a045df089ec3d3a3aa76f53e2512c8f96. Retrieve with
git show 8458148a045df089ec3d3a3aa76f53e2512c8f96:docs/<filename>.
References in historical reports point to that historical source; do not
follow obsolete main-branch instructions. Preserve benchmarks, raw logs,
release artifacts, prior commits and other worktrees. Read current
HANDOFF.md, SECURITY.md, STRIPED-TRANSPORT.md, BUILD-VALIDATION.md,
PARALLEL-MEDIA.md, KVM-EXPERIENCE.md, INPUT-SHARING.md, ENROLLMENT.md,
ANDROID.md, WORKSPACE.md, DISPLAY-BINDING.md, APP-VALIDATION.md, README.md
and CHANGELOG.md, plus relevant benchmarks; AGENTS.md if present.

## Current evidence
d1878b3: 14 independent malformed responder replies/bindings/FIN rejected
before any credit/receipts/copies/jobs/repair. Six admitted replay cases
(Admit, primary Fragment, SecondaryFragment, Receipt, Retirement, Repair)
reuse actual first-session bytes on a second live authenticated connection
with identical pins and distinct exporter context. Rejected session retains
1 or 7 valid earlier receipts, no invalid ACK/repair; original progresses
after rejection to 3 or 9 receipts, two repairs32785B in retirement/repair
cases. Both release authority/copies and join workers. Secondary worker
abort can surface as lane cancellation, not its internal decoder error.
Test-only characterization; no runtime, ALPN, dependencies, Cargo.lock,
or default feature changes. 71 adversarial scenarios in 11 Rust tests per
OS (not extra Rust test counts). Windows PID14340 targeted 3/3, PID25032
remaining61/61 (262.27s); Linux PID1168651 targeted3/3, PID1173492
remaining61/61 (396.61s). Exact disjoint filters: 64/64 each OS, 128 instances.
Both strict transport Clippy, rustfmt, no-default check and Release pass.
Patch SHA256 048fbfec91dc0126ea1e638583a47b97d75760ebe427a95e39d1738b3aec0624.
Release SHA256 unchanged Windows d1e89cec7e42f21bc0cc2fffb7832af489a0f631e97f71d01abf15535a66fb53;
Linux 224c59c3df835b4491d0ad54e8ec17e17ef2ddf00bd15c650ade54e60470c59b.
STOP loopback101/601/1195 Windows3562/2874/3029ms, Linux10366/10329/9991ms;
1200 receipts,65570B repair,1097/597/3 refills each. Local elapsed, not RTT.
Earlier f7f1c23 terminal matrix: 20 clean/recovered cases with 1200 exact
records each; recovered STOP9/retirement8 before12/four repairs65570B/1189
primary refills; no successful invalid termination, released resources.
Ordinary cc97670 workspace: Windows356 passed/8 ignored, Linux364 passed/15
ignored, zero failures; not rerun at new test-only source. Previous exact
f7f1c23 CI 46488513418 all16 jobs success incl macOS. New exact d1878b3
CI 46492148662 dispatched, 2 successful and 14 incomplete at observation.
Package run 46492154757 in progress, legacy job skipped. Recheck both.

Package verifier tools/verify_wan_v15_fixture.py and ten tests per OS pass.
Exact prior f7f1c23 Windows exe verified 10279424B, SHA above. Workflow
paired-network-fixture.yml supports manual fixture=wan_v15; legacy default
unchanged. Exact Git revision, SHA manifest, bounded regular 3-file package,
verification before upload, 7-day retention. Artifact not yet confirmed.
Integrity alone is not publisher authenticity; pin revision and trusted hash.
Reports: benchmarks/wan-v15-admitted-replay-report-20261130.txt;
benchmarks/wan-v15-admitted-replay-raw-20261130.txt; earlier terminal reports.
No independent reviewer completed; coordinator self-reviewed.

Historical security/WAN: observed profile 0x152c, ALPN test-only
intralink/test/recovery-v15-async-observed-stop/1, opt-in wan-v15-fixture.
Pinned TLS exporter context, actual QUIC STOP0x1530, four global credits
131140 logical bytes, copied cap196608B per authority, scratch32768B separate,
2s per-admission/15s session, zero retained. Prior a4b8a89 direct WAN STOP101
Linux->Windows 9221/9218ms; reverse STOP1195 11199/11198ms; 2400 exact records,
78684000 logical bytes and 131140 repair bytes; copied peak<=65570B, Linux RSS
14400KiB, Windows RSS not measured. Synthetic, one connection/two streams,
not video, spontaneous physical failure or zero-relay-byte proof.
Compact historical synthetic dense59.176/58.639, mixed59.440/58.550 FPS,
worst seconds56/58/58/58; reverse startup3.29–6.26s; palette possible +3.6%
median regression. No sustained60/scanout/capture/production certification.
No new WAN or real media this cycle.

## P0 next in dependency order
1. Sender-side admission and admitted control/data/retirement/repair replay
   gates above passed. Remaining: bounded reproducible extent/mask/epoch/order
   and parser/property coverage, terminal-control cross-session replay and
   any additional uncovered lane cases. Do not repeat qualified scenarios
   without changed evidence or regression purpose. Independent raw vectors,
   no invalid publication/ACK, no new repair after terminal, release/join
   and healthy-session survival. If defect found, show RED then GREEN.
2. Multipath: separate identity/auth from route admission. Use existing
   striped_fixture.rs, stripe_adaptive.rs, stripe_path_metrics.rs and
   native_peer.rs as grounded references. New experimental independent
   connection/path profile, distinct authenticated bindings, global credit
   authority, bounded reorder, adaptive selection, selective failover;
   fail closed, no replay/overlap. Measure actual memory incl QUIC/OS/headers/
   allocator/RSS on both OS, not just logical credits.
3. Physical environment prior inventory: i9 only Wi-Fi up 576 Mbps link,
   ProLiant only eno3 carrier/default, Xeon only Ethernet up 100 Mbps.
   No second verified independent physical uplink; no network changes to
   manufacture one. Test logical separate connections transparently if
   necessary; actual physical multipath requires measured distinct routes,
   owner-approved isolated route failure, simultaneous use and reconstruction.
   Never describe two streams or same-uplink connections as physical multipath.
4. Three-device WAN cohort: query exact package run 46492154757 first.
   On success retrieve trusted hash from verification step log, confirm
   head d1878b3ad34eef20872956ebfb3e13b8f6dd9b59 and download artifact
   wan-v15-fixture-windows-d1878b3ad34eef20872956ebfb3e13b8f6dd9b59
   on both authorized Windows machines using gh run download 46492154757
   --name <artifact-name> --dir <fresh-approved-dir>. Transfer the exact
   verifier source via authorized RDC if unavailable on Xeon, verify source
   against commit. Run python -B tools/verify_wan_v15_fixture.py <dir>
   --revision <trusted-commit> --sha256 <trusted-hash> on each. Match both
   Windows hashes, Linux source and locally verified fixture. No execution
   until verification. Use separate ephemeral IDs and fresh peer files;
   two concurrently active sessions across three machines (Linux hub with
   independent endpoints), one clean and one bounded STOP/repair. Record
   exact receipt/repair/exit status, overlapping intervals and RSS separately,
   preserve 15s/2s budgets; no assertion of one identity or physical multipath.
   Public Iroh relay bootstrap allowed only generated fixture with ephemeral
   IDs; operator sees metadata. Owner-controlled trusted rendezvous is a
   production gate. No silent relay fallback or network changes.

## Local Compact decode qualification (2026-11-30)
Test-only local generated RGB diagnostic in compact_encode_qualification.rs. Linux repeat 122400-tile banded encoder median reference/optimized 1104.811/287.535 ms; palette 1523.822/1518.783 ms; exact bytes. Six decode workloads (runs, 2/3/4/8/16 colors), 30600 tiles each, three trials, 555143850 exact pixel comparisons. Median decode times 10.164/72.526/95.638/95.754/104.054/104.326 ms. Palette8 validation 26.313 ms; comparison ~15 ms. Sentinel clearing measured separately. Core 174 passed/3 ignored both platforms, fmt and strict Clippy passed. Windows performance not compared during unrelated builds. No runtime/wire/dependencies or WAN/physical claims. Report benchmarks/compact-decode-phases-20261130.txt. Next compare a single safe local palette decode optimization against identical generated input, retain byte/pixel parity and full validation, repeat both platforms under controlled load.

## Compact palette decoder optimization (2026-11-30)
Safe fixed-size pixel arrays replace per-byte variable group loops for palette expansion; separate partial tail. Validation, encoder, wire, dependencies unchanged. Same-process Release A/B on 2/3/4/8/16-color generated tiles (122400 tiles per trial, 3 trials each implementation): Windows reference/optimized ms 72.001/26.922, 98.154/28.474, 97.773/28.164, 97.054/27.206, 95.699/26.574; Linux 284.554/104.438, 384.556/101.414, 386.966/101.479, 306.315/84.352, 305.151/85.294. 7,401,948,780 repeated exact pixel comparisons across both OS, no mismatch. Core175 passed/4 ignored each, strict Clippy/fmt/explicit Release benchmark pass. No runtime network/physical or full product proof, no independent reviewer. Report benchmarks/compact-palette-decode-ab-20261130.txt. Next isolate and optimize local palette index validation only if exact scalar parity and reproducible A/B support it; then qualify full-frame codec performance. Prior CI 46492148662 completed failure, 14 successful and two cancelled macOS jobs, reason unknown.

## Compact palette validation optimization (2026-11-30)
Eight-byte portable word validation with independent scalar tail; special 3/8-color masks and general byte-lane range checks. Length, count, padding, encoder, decoder, wire and dependencies unchanged. 1,152,000 scalar parity cases plus 375 zero checks per OS; complete Core176 passed/5 ignored each, strict Clippy/fmt/explicit Release A/B pass. Nine palette workloads (122400 tiles per trial, three per implementation) gave 13,219,200 timed validations across both OS, all exact lengths. Linux incomplete palettes 3/5/7/8/9/15 reference/optimized ms 45.320/10.308, 101.065/22.468, 103.835/24.239, 101.588/14.684, 101.146/23.615, 101.012/23.408. Windows 13.801/2.691, 34.199/6.433, 35.575/6.652, 37.461/6.604, 43.898/6.937, 33.588/6.538. Complete 2/4/16-color controls logically unchanged, some slightly slower (max absolute 0.293ms per 122400); no universal speedup claim. Report benchmarks/compact-palette-validation-ab-20261130.txt. Next qualify whole generated Full HD Compact frames (encode, validate, decode, compare, exact parity and phase timings), include varied entropy and small edge tiles, then repeat platform/physical gates with owner-local consent. No independent reviewer, full workspace/product or new WAN result.

## Local Full HD Compact qualification (2026-11-30)
Test-only full_hd_qualification.rs exercises actual keyframe/delta APIs and exact independent RGB-to-canvas comparisons. 120 generated deltas in each of five scenes per OS (UI 12 tiles, mixed240, dense runs2040, dense 2-color palette2040, high-cardinality96). Across both OS 1200 deltas, 10 keyframes, 2,509,056,000 pixel comparisons, no divergence. Delta payload bytes per OS 96,915,144; exact lengths across platforms, no cross-platform payload hash assertion. Observed local unpaced loop FPS (includes source, encode, apply, verification and extra warm-cache validation) Windows487.941/324.464/127.519/105.242/452.859, Linux148.036/111.044/42.196/28.812/132.200. Serial source+codec FPS excluding verification and extra diagnostic: Windows1055.852/559.364/156.787/118.931/891.051; Linux254.714/163.001/47.773/31.532/212.817. Linux dense palette source/encode/apply p50 11.982/10.699/7.282ms; dense runs11.644/4.690/4.801ms. Existing full high-cardinality frame budget rejection verified for keyframe and delta, no partial output, not counted as delivered. Core178 passed/6 ignored per OS, strict Core Clippy/fmt/explicit Release benchmark pass. Report benchmarks/compact-full-hd-pipeline-20261130.txt. No production change, new WAN, capture, GPU, native presentation, resource measurement, independent review or sustained60 certification. Next repeat controlled local dense measurements, isolate source-generation cost from codec, optimize actual palette encoder and canvas application only with exact output and same-input A/B evidence; keep diagnostic costs separate and unchanged budgets. Prior CI46499406958 for 493f40e still incomplete at query (7 successful jobs); recheck before release.

## Guarded Compact two-color palette encoder (2026-11-30)
Rejected broad builder variant due to Linux 3/4/8-color regressions. Final narrowly gated alternating eight-pixel prefix and exact full-tile two-color scan; any third color falls back to original general builder. Unchanged format, selection, budget, decoder and validation; no unsafe/dependency. Independent frozen builder in exact-byte test oracle; late new color and budget coverage. Same-process A/B 30600 tiles/trial, 3 repetitions per implementation: two-color Windows60.128->29.103ms (2.07x), Linux151.224->97.715ms (1.55x); other measured Linux counts near parity (16 colors +0.12%). Both Core179 passed/7 ignored, fmt/strict Clippy/Release A/B pass. Final local Full HD rerun five scenes, 120 deltas each + initial keyframes, 2,509,056,000 exact repeated pixel comparisons both OS; unchanged lengths. Observed loop FPS Windows552.209/446.196/167.324/135.793/524.007 and Linux93.264/71.579/37.915/35.043/132.746 (UI/mixed/dense runs/dense palette/high-cardinality sparse). Dense palette encode p50 Windows2.467ms/Linux6.098ms. Different runs, not controlled full-frame A/B; no sustained60 claim, no physical/WAN result or independent review. Previous CI46499406958 for 493f40e 16/16 success; current CI not yet complete. Report benchmarks/compact-palette-builder-ab-20261130.txt. Next optimize dense canvas application using exact same-input A/B; independently assess synthetic generator overhead. Preserve 512 KiB payload cap and validation.

## Guarded Compact canvas row reuse (2026-11-30)
Rejected direct row decode and unguarded repeated-row candidates (Linux mixed regressions 46.509->75.555ms and48.613->53.975ms). Final complete-grid Compact only, full-width palette tiles, at least eight rows, exact alternating two-row packed pattern checked before writes; original scratch fallback, unchanged format/budgets/two validation passes. Same-input A/B over five scenes, three trials, 60 deltas each implementation per trial per OS; 7,464,960,000 repeated pixel comparisons, zero mismatches. Dense palette Linux601.967->507.182ms (1.19x), Windows52.879->29.082ms (1.82x); Linux mixed55.886->55.931ms. Windows UI small absolute +0.029ms per 60 frames, other controls vary. Core181 passed/8 ignored each, strict Clippy/fmt/explicit Release A/B pass. Separate final 120-delta per scene Full HD rerun 2,509,056,000 repeated pixel comparisons, exact lengths. Observed loop FPS Windows535.412/398.095/141.340/118.899/456.117; Linux102.765/79.455/28.449/34.467/92.420 (UI/mixed/dense runs/dense palette/high-cardinality sparse). Dense palette Linux source16.101ms/encode6.180ms/apply2.409ms p50, Windows apply0.462ms; comparisons with prior full runs not controlled. No WAN, physical capture/input/presentation, resource measurement or independent review. Previous CI46503805345 at f51248c incomplete 11/16 success. Report benchmarks/compact-canvas-apply-ab-20261130.txt. Next isolate synthetic source generation and exact codec-only cost using identical varied frames, improve generator only as diagnostic, then remeasure actual real media with owner-local consent. Do not equate synthetic FPS with sustained remote presentation.

## Prepared-source Compact codec qualification (2026-11-30)
Test-only fixed four-frame batch, generation and independent pixel verification outside encode/apply timers; six scenes, including new deterministic non-repeating two-color dense scene. Three 120-delta trials each scene/OS: 4320 deltas+36 initial keyframes, 9,032,601,600 repeated pixel comparisons, no mismatch. Matching diagnostic payload fingerprints and lengths across both OS (not cryptographic proof). 39,922,688 bytes allocated buffer capacity, not RSS. Median codec-only FPS Linux360.248/221.528/101.697/73.381/31.112/350.572; Windows1126.988/797.061/328.087/300.454/57.989/1115.818 (UI/mixed/dense runs/repeated palette/varied palette/high-cardinality sparse). Dense varied palette median encode p50 Linux24.509ms/Windows15.593ms; median codec p99 36.296/23.571ms; frames within16.67ms 0/360 and171/360. Repeated palette within budget359/360 Linux and360/360 Windows; dense runs357/360 and360/360. Both Release Core182 passed/9 ignored, strict Clippy/fmt/explicit Release benchmark pass. No production changes, no independent review, no new WAN, capture, input or physical presentation proof; not sustained60. Prior CI46505985355 incomplete at query. Report benchmarks/compact-prepared-codec-20261130.txt. Next optimize non-repeating palette encoding against a frozen independent reference, preserve exact mode/bytes/pixels and existing payload bounds, compare all controls with same-input A/B, add varied pattern coverage and measure real resource budgets. No universal speed claim from synthetic scenes.

## Varied two-color encoder experiments (2026-11-30)
Frozen 1083b11 independent palette, index writer, run selection and encoder in compact_varied_qualification.rs; added two ordinary exact mode/byte/budget/pixel tests, 16 A/B controls, and isolated build/write/run phase timings. A/A baseline reproduced 31.194 Linux/73.984 Windows median codec FPS for dense varied Full HD (0/360 and 350/360 deadline passes). Three runtime candidates were rejected on unresolved control regressions. V3 two-color tile A/B Linux 389.578->113.341 ms, Windows 212.328->35.713 ms for 30,600 tiles; Linux varied16 805.782->962.011 ms, Windows alternating257 24.321->27.878 ms, runs4 23.594->25.991 ms. V3 separate full-frame test 51.247 Linux/234.480 Windows median isolated codec FPS, 0/360 and 360/360 deadline passes, exact lengths/pixels/fingerprints. Load differed and A/A shows compiler/layout variance; no controlled frame speedup or sustained60 claim. Direct v3 Linux peak RSS 41280 KiB; Windows sampled peak working set 44441600 bytes. Runtime restored; only cfg(test) module added. Final Core Release 184 passed/10 ignored per OS, strict Clippy/fmt pass, archived patch applicability checked. No independent reviewer, full workspace, physical capture/input/presentation, WAN, GPU or product qualification. See benchmarks/compact-varied-encoder-ab-20261130.txt and explicitly unqualified benchmarks/compact-varied-encoder-v3-experimental.patch. Next: reduce measurement variance with repeated balanced A/A and A/B, separate compiler layout effects, profile general palette fallback and independently optimize local nonrepeating palette application without weakening validation; qualify both OS before accepting any runtime change. Maintain only docs/SUPER_PROMPT_INTRALINK.md.

## Guarded Compact one-bit nibble expansion (2026-11-30)
Local safe contiguous two-color palette decode uses sixteen four-pixel entries (256-byte stack table) for tiles with >=256 pixels, exact tail; small tiles, repeated-row reuse, multi-color, run, raw, solid, both validation passes, encoder, wire and budgets unchanged. Initial arithmetic candidate slower than nibble; separate-surface A/A discarded for Linux variance. Final micro A/A/A/B with balanced order, 30,720 tiles per trial, four trials per arm: varied original/reference duplicate/arithmetic/nibble Linux21.150/21.144/15.750/7.667ms, Windows6.876/6.873/6.337/2.605ms. Final shared-canvas warmed-buffer comparison restores the exact preceding state in the same allocation outside timers, same generated record/traversal/two validation passes, frozen decoder twice and runtime decoder via same test caller. Three trials x60 deltas per arm, six 1080p scenes and 540p 3/4/8/16-color controls, exact pixels; dense varied Linux508.177/507.439/452.036ms, Windows51.614/51.936/36.078ms. No material control regression observed; do not infer universal speedup. Actual prepared Full HD rerun 4320 deltas+36 initial keyframes across both OS, 9,032,601,600 exact repeated pixel comparisons, matching diagnostic payload lengths/fingerprints. Varied median codec FPS Linux24.685 (0/360 within16.67ms), Windows74.754 (360/360); Linux higher load and encoder p50 median31.816ms, apply8.925ms. Distinct runs, no controlled overall FPS improvement or sustained60 claim. Direct Linux test peak RSS41376KiB, CPU55.07s user+0.69s system; Windows sampled peak working set44441600B, sampled CPU15s, exit0. Both Core Release187 passed/12 ignored, strict Clippy/fmt and explicit local expansion/canvas/Full HD diagnostics pass. No independent review, whole-workspace, native capture, input, GPU, WAN or product qualification. Report benchmarks/compact-one-bit-nibble-ab-20261130.txt. Next: retain guarded decoder; prioritize the two-color arbitrary encoder under balanced A/A/A/B with matched code layout, identical buffer, warmed and cold-cache controls and late cardinality fallback; previous rejected v3 patch remains unqualified. Maintain canonical prompt only.

## Staged Compact palette encoder with exact prefix resumption (2026-11-30)
Safe 16-pixel probe (second first-occurrence color within first eight) and 32-pixel grouped membership/indices classification. On failed group, retain only previously verified groups and resume scalar palette construction from first failed group; seeded colors retain first-occurrence ordering, speculative indices overwritten. Probe failure uses original builder. No encoder selection/tie, bytes, bounds, decoder, validation, wire or dependency changes. Initial shared-caller A/A/restart/resume 23 controls, four balanced repetitions x10240 tiles per arm; varied2 Linux130.922/130.824/37.360/37.392ms and Windows57.763/56.927/10.502/10.243ms. Restart rejected for late-color regressions. Integrated actual encoder A/A/B/B 23 controls and three 8192-tile (24MiB RGB) rotating-corpus workloads, same reused output allocations and exact mode/byte check after every timed batch. Varied2 Linux104.427/104.421/29.973/29.496ms, Windows59.777/58.972/12.151/11.323ms; large corpus Linux86.469/86.301/25.060/24.933ms, Windows48.018/47.526/10.205/9.549ms. Small17 Windows timing variation 3.790/3.557/4.070/3.812ms per10240 tiles, tiny absolute control cost; no universal speedup or cold-cache claim. New ordinary test covers byte/mode/budget/late cardinality/group and edge boundaries against independent frozen encoder. Both Core Release188 passed/14 ignored, fmt/strict Clippy and explicit runtime A/B pass. Actual prepared Full HD rerun 4320 deltas+36 initial keyframes, 9032601600 exact repeated pixel comparisons, matching diagnostic payload lengths/fingerprints. All 2160 deltas per OS within16.67ms isolated codec deadline. Varied median codec FPS Linux74.341/Windows289.323, median encode p50 7.391/2.848ms, apply5.978/0.609ms, codec p99 15.431/3.876ms, maximum16.350/6.816ms. Linux peak RSS41204KiB, CPU40.24s+0.37s; Windows sampled peak working set44466176B, sampled CPU12s, exit0. Separate runs not controlled full-frame speedup. Local generated unpaced codec milestone achieved, not sustained capture/network/physical presentation. No independent review, whole-workspace, GPU, WAN or product qualification. Report benchmarks/compact-staged-palette-ab-20261130.txt. Next: preserve qualified encoder/decoder; repeat longer generated 1200-frame local deadline/CPU/RSS runs including diverse and mixed scenes, separate generation from codec, reduce Linux varied apply/encode tail with controlled A/B, then separately qualify actual capture/presentation under explicit owner-local consent and existing authorization. Keep canonical prompt only.

## Generated Compact Full HD endurance (2026-12-01)
Test-only endurance implementation found identically in both existing qualification worktrees (untracked module and three-line linkage), reviewed and preserved. Runtime encoder/decoder unchanged at c823cc5. Fresh fmt --check, strict Core Clippy and Core Release 191 passed/0 failed/15 ignored per OS. Three ordinary tests verify fixed-window/streak accounting, generation across phase wrap and batch-size evidence parity. Explicit compact_generated_endurance_release ran seven scenes (UI/mixed/dense runs/repeated palette/temporally varied palette/high-cardinality sparse/transition), 1200 deltas plus initial keyframe each scene/OS, four-frame bounded prepared batches. Both direct processes exited0. Across OS: 16800 deltas+14 keyframes, 34865510400 repeated exact pixel comparisons, zero mismatches; all seven summary rows match diagnostic fingerprints, changed tile counts, payload lengths and maxima. 1511214376 payload bytes per OS; maximum 294435B below 512KiB, buffer capacity39922688B (not RSS). Codec FPS Linux407.279/300.664/123.721/78.354/73.329/353.642/150.256; Windows1478.726/1101.482/404.391/393.102/271.091/966.793/547.986. Deadline16.666667ms: Linux8371/8400; Windows8400/8400; Linux misses3 runs/7 repeated/15 varied/4 transition, all-on-time fixed60-frame windows123/140 vs140/140. Varied Linux codec p50/p95/p99/p999/max13.606/15.302/16.882/22.481/23.246ms, Windows3.637/4.082/4.926/8.131/8.697ms. Linux varied encode p50/p99 7.455/9.459ms; apply6.149/8.107ms. Source+codec deadlines4260/8400 Linux,8399/8400 Windows; synthetic generator not OS capture. Linux wall152.82s, user152.57s system0.22s, CPU99%, peak RSS41616KiB; Windows wall45.95s, sampled CPU46s and sampled peak working set44584960B, not exact peak CPU utilization. Fixed windows are 60 consecutive records, not paced one-second presentation. Full evidence benchmarks/compact-endurance-20261201.txt. CI c823cc5 run46518016317 completed failure with14/16 success; macOS media-core and resource-monitor cancelled before steps reported, cause unestablished. Earlier7593a7f run46514905603 completed failure15/16 success, macOS resource-monitor cancelled. No macOS validation claim. No independent reviewer available; Core only, no full-workspace, physical capture/input/presentation, GPU/WAN qualification. Next P0: remove Linux local codec tail misses, use phase-resolved matched-input repeated balanced A/A/B and identical allocations, compare all controls and re-run endurance including transitions. Do not treat 60+ mean codec capacity as sustained60; do not extend deadlines or payload limits. Qualify on both OS before accepting runtime changes. Investigate macOS runner cancellations separately without weakening gates. Preserve the canonical prompt and existing worktrees.

## Same-frame Compact deadline diagnosis (2026-12-01)
Base dc6baaf, production Compact runtime unchanged at c823cc5. Test-only
endurance_qualification.rs now reports the exact paired encode/apply times
for every missed deadline, original one-based frame, active scene, source,
compare and limit in nanoseconds, after timed work; count reconciles against
deadline accounting. New boundary test observed RED (missing pairs) then
GREEN. Identical source Git blob 94f635c855abc8ce8966f4e8091e484b64dbfbdf
on Linux and Windows. Fresh fmt, strict Core Clippy and Core Release
192 passed/0 failed/15 ignored per OS. Two complete runs per OS: 33600 deltas,
28 keyframes, 69731020800 repeated exact pixel comparisons, identical
per-scene lengths, diagnostic fingerprints and maxima; no mismatch.
Linux baseline 8370/8400 on time, 125/140 fixed windows, 153.23s,
peak RSS41616KiB; instrumented 7760/8400, 111/140, 174.82s,
peak RSS41456KiB. Instrumented misses runs62/repeated palette560/varied12/
transition6, longest streak22/264/2/5. Linux load snapshots rose from
1.32/1.62/1.77 preflight to 5.68/3.14/2.33 during the instrumented run,
then 4.08/3.27/2.44. No causal A/B comparison. DenseVariedPalette all 12
misses had both phase durations above their respective rounded p95;
worst frame1068 encode13.787309ms apply8.777154ms total22.564463ms.
DensePalette worst frame236 encode15.986663ms apply10.860205ms total26.846868ms.
Windows both 8400/8400 and 140/140; direct diagnostic exit0 in40.99s;
baseline sampling wrapper exit0 and test success but child ExitCode field
was not retained. Linux both direct exit0. Preserve all misses and logs in
benchmarks/compact-endurance-phase-pairs-20261201.txt. CI base run46609711122
14/16 succeeded at last observation (including macOS media/resource),
Windows/macOS workspace still running. No independent reviewer available;
coordinator self-review. No runtime candidate accepted, no new balanced
A/B, whole-workspace, GPU, WAN, capture, input or presentation certification.
Next: repeat under comparable load, capture per-frame scheduling/frequency
evidence where available without host changes, and use matched-input
balanced A/A/B to isolate each phase before accepting a runtime optimization.

## Guarded Compact one-bit word writer (2026-12-01)
Base 84016eb. The production palette writer now gathers eight binary indices
with a safe little-endian 64-bit multiplication and emits a bounded packed
buffer in one extension, only for two-color tiles with at least 256 pixels.
The previous generic writer handles other palettes and smaller tiles.
Preserve first-occurrence order, selection, padding, mode, bytes, budget,
decoder, all validation, 512 KiB limit and dependency lock.
Three new regular tests cover all 256 byte patterns, all lengths and
palette cardinalities 2..16, candidate/actual mode and exact byte parity,
budget failure without mutation, and decoded RGB. Experimental RED then
GREEN observed for word packing. Core Release 195 passed/0 failed/17
ignored on each OS at integrated source; strict Clippy and fmt pass.
Generated writer A/A/fixed/word study (10,240 tiles per trial, four trials
per arm): varied2 word versus mean reference medians -85.47% Linux/-83.43%
Windows; shared encoder varied2 -25.18%/-22.34%, alternating2 -31.52%/
-29.89%. Integrated shared writer/encoder and actual encoder A/A/B/B
passed exact output on both OS. A distinct caller comparison showed
Linux varied17 +6.52%; identical-source before/after module snapshots
using the same executor and 23 controls measured +0.71% for varied17,
largest control increase +1.72% varied257, varied2 -25.46%, alternating2
-32.58%. These are descriptive timing results, not universal speedups
or Cargo link-layout equivalence. Windows standalone snapshot deferred
because of unrelated builds; Windows integrated actual varied2 -16.98%,
alternating2 -30.27%, largest actual control increase +1.85% small17.
Shared Windows small2 +5.12% (~0.061ms per 10240 tiles).
Integrated full generated endurance: 16800 deltas, 14 keyframes,
34865510400 repeated pixel comparisons, zero mismatches; all fourteen
summaries match prior lengths/counts/fingerprints/maxima. Linux 8386/8400
within16.666667ms, 131/140 complete fixed windows, misses runs4/repeated6/
varied4, max streak3; 150.01s, RSS41632KiB, CPU149.83s user+0.13s system.
DenseVariedPalette 84.090 codec FPS, p50/p95/p99/p999/max
11.886/13.484/14.155/19.217/20.178ms; baseline 74.093 FPS, 16 misses.
Separate endurances under different loads are not causal A/B. Windows
8400/8400, 140/140 windows, exit0, wall48.86s, resource peak not sampled.
Source+codec within4260/8400 Linux and8400/8400 Windows. Maximum payload
294435B, buffer capacity39922688B. Baseline CI dc6baaf run46609711122
16/16 success; not CI for this runtime. Source blobs and all raw evidence:
benchmarks/compact-one-bit-writer-ab-20261201.txt. Standalone reproducible
harness tools/compact_writer_compare.rs, compiled strict; formatted after
measurement and recompiled. Self-review only, no independent agent tool.
Accepted on qualification branch, not main or product certification.
Next: repeat under comparable load, resolve residual Linux deadline misses
with same-frame phase and scheduling evidence; compare apply path candidates
without changing bounds, validation or corpus. Repeat all controls and
qualify CI. No GPU/WAN/capture/presentation or full product claims.

## Guarded direct one-bit canvas experiment (2026-12-01)
Base fa1c762. TEST ONLY: production media.rs and compact.rs unchanged.
The candidate directly expands one-bit palette indices into strided canvas
rows instead of decoding to a contiguous tile and copying each row. Guard:
full-grid update, full tile width, at least eight rows, two colors; existing
repeated-row reuse attempted first. Both validation passes retained.
New regular tests check all 32 tile heights, neighbor preservation,
unsupported widths/cardinalities, exact generated application and preservation
of the prior canvas on truncated/overlong records. First direct-row test
observed RED then GREEN. Final Linux fmt, strict Core Clippy and Core Release
199 passed/0 failed/18 ignored. Balanced same-allocation warmed-canvas
A/A/B/B experiment: six Full HD scenes and five 540p palette controls,
three trials x60 frames, exact independent RGB comparison and actual
application comparison outside timers. 13,530,240,000 repeated exact
pixel comparisons, zero mismatches; direct process exit0, wall82.63s,
RSS39504KiB. DenseVariedPalette 1080p reference A/A 452.194/446.575ms,
candidate B/B 116.859/117.154ms per60 frames (mean arm medians -73.96%,
3.84x); 540p two colors -41.35%. Maximum control increase +1.27% (16
colors), mixed +0.98%, repeated palette +0.44%. Not a full-codec gain,
cold-cache result or physical frame rate. A/B measured source blob
895d8c99eb221d59bfd216063beba36417e8b8ae; two guard/atomicity tests then
added, final source 4c53a6256faf7c44cf596575b358707595210803.
Windows source copied, but final gates and A/B deferred due concurrent
builds; no interruption of other workloads. No runtime promotion before
Windows matched A/B, exact parity and integrated endurance on both OS.
Report benchmarks/compact-direct-canvas-ab-20261201.txt; no new
endurance/CI/physical/WAN/product qualification. Next: finish Windows
qualification, integrate only if controls pass, retain both validation
passes and compare actual full-frame p99 and deadline misses on both OS.

## Integrated guarded one-bit canvas qualification (2026-12-01)
Base 2c7ac74. Integrated runtime and additional tests were found already
modified identically on both worktrees; preserved and reviewed. Production
media.rs blob fdb265f60493328b3a948380c007a27eae7fb51a, compact.rs
b7dcc574e5a0818824dbfb23ea45e1db5f0adde7. Full-grid, full-width, two-color
tiles with at least eight rows use direct strided expansion after existing
repeated-row reuse; sparse, other palettes, runs and edge fallback retained.
Both validation passes remain. Exact keyframe, malformed atomicity and
neighbor tests pass. Added encoder-conditioned balanced A/A/B/B test:
same restored canvas allocation, exact same input and encoder before each
apply, per-arm bytes/pixels and paired timing; not a cold-cache guarantee.
Final test source edf6570c58bc508b6ef9a9d839dc9948215d1292. Both Core
Release 202 passed/0 failed/20 ignored; fmt and strict Clippy pass.
Windows dependency-free media harness178 passed/0 failed/20 ignored.
Original candidate repeated warmed-canvas tests recovered on both OS.
Fresh integrated warmed-canvas A/B varied Full HD mean arm medians
Linux458.9885->119.1415ms, Windows33.729->20.918ms per60 frames.
Encoder-conditioned A/B six Full HD scenes, three trials x60 frames/arm:
17,915,904,000 repeated exact pixel comparisons across OS. Varied palette
apply Linux580.403->521.1135ms (-10.22%), Windows36.936->21.008ms
(-43.12%); combined codec Linux1080.0085->1013.332ms (-6.17%),
Windows178.6055->158.8425ms (-11.07%). Within16.666667ms for target
Linux72->187/360, Windows360->359/360. Linux dense runs combined +2.38%,
Windows mixed +5.33% (~0.031ms/frame); neither universally regressed nor
universally accelerated. Repeat controls before release promotion.
Fresh Windows endurance 8400/8400 on time, 140/140 windows, varied400.177
codec FPS, exit0, wall39.00s. Linux earlier integrated 8322/8400 and
fresh8104/8400, windows121/140 and92/140; fresh misses36 runs/49 repeated/
170 varied/41 transition, varied62.909 codec FPS p99 21.527ms max30.140ms.
Linux post-run load6.26/4.25/2.99; fresh RSS41600KiB and wall186.90s.
All 21 endurance scene summaries match prior corpus evidence, 25200 deltas,
21 keyframes, 52,298,265,600 repeated pixel comparisons, zero mismatches;
payload cap, lengths and diagnostic fingerprints unchanged. Separate runs
not causal A/B; zero-delay qualification remains failed. Source+codec
4260/8400 on Linux,8400/8400 Windows. No physical/WAN/GPU/product claim.
Fixed E0432 in standalone snapshot comparators with optional geometry
adapter and explicit flags, both tools compiled strict and ran on both OS
using unchanged frozen blobs. Direct-row checks cover all32 heights and
neighbors. Report benchmarks/compact-direct-runtime-20261201.txt.
Preserve the runtime as a qualification candidate only; no main merge,
production certification or claim of eliminating misses. No independent
agent tool available; coordinator review. Next: isolate encoder-conditioned
memory pressure and scheduling tails, compare dense runs and mixed controls
under comparable load; repeat endurance with exact deadline and phase pairs.

## Guarded direct aligned-run canvas experiment (2026-12-01)
Base 1766ff4. Both worktrees synchronized to that checkpoint; Windows local
sources verified and preserved before fast-forward. TEST ONLY: production
media.rs and compact.rs unchanged. Candidate fills full-width canvas rows
directly for complete-grid RUNS tiles with at least eight rows, after
proving every run length is divisible by 32. Existing scratch fallback
and both validation passes retained; late misalignment cannot write.
Four new ordinary tests cover all32 heights x8 run grouping sizes,
neighbors, 31 final-row misalignments, narrow width, actual generated
application and truncated/overlong record atomicity. Initial test RED
then GREEN. Linux fmt, strict Core Clippy, Core Release206 passed/0
failed/22 ignored. Sources direct_canvas_qualification.rs
7cbf5e5f5f8d5e38d5c8977df80276987b07ab99 and direct_runs_qualification.rs
83b51157b1e0270449999521db9ffc3067e86ca2 match on both OS.
Balanced shared-caller A/A/B/B, three trials x30 frames per arm, six
Full HD scenes plus five540p palette controls in warmed canvas, six Full
HD scenes in encoder-conditioned pipeline. Exact RGB and actual application
parity; 6,765,120,000 canvas and 4,478,976,000 pipeline repeated pixel
comparisons, 11,244,096,000 total, no mismatches. DenseRuns canvas mean
arm medians115.233->99.880ms (-13.32%); encoder-conditioned apply
136.6765->58.781ms (-56.99%), combined codec382.838->301.249ms (-21.31%),
within deadline176->178/180; mean arm median trial maxima18.142->14.536ms.
Not a cold-cache guarantee or physical presentation measure. Unresolved
controls: warmed540p two-color +14.34%, encoder-conditioned dense
palette180->178/180 within deadline. Linux host load6.68/7.18/6.14
before benchmark,6.48/6.87/6.16 after; no changes to host configuration.
Both explicit tests exit0, wall94.81s, peak RSS39460KiB. Windows source
copied, gates and benchmarks deferred due unrelated active builds.
Report benchmarks/compact-aligned-runs-ab-20261201.txt. No independent
agent tool available; coordinator review. Do not promote candidate until
matched control repetition, Windows results, integrated A/B and full
endurance qualify. No new runtime, CI, physical, WAN, GPU or product claim.

## Aligned-run control repeat and bounded row-color candidate (2026-12-01)
Base 5aceb4c. Recovered identical test-only extension 1afd73d on both
worktrees, including eligibility counters and balanced A/A/A/A, A/A/B/B
and B/B/A/A controls. Preserved recovered work. Windows fast-forwarded
to base after saving copies and reapplying matching extension.
Production media.rs, compact.rs and Cargo.lock unchanged.
540p two-color control: 16320 entries, zero RUNS and eligible; DenseRuns
65280/65280 eligible over32 frames on both OS. Prior +14.34% canvas
control did not reproduce consistently. Recovered Linux identical-arm
spread +1.95%, A/A/B/B -3.56%, reversed B/B/A/A second/first -2.40%;
Windows +0.78%, +1.31%, reversed -1.01%. No causal attribution.
Recovered Linux DenseRuns pipeline apply -12.43%, codec -6.17%,
189->192/192 within; DensePalette codec +1.35%,186->182/192 within.
Added test-only row-color alternative: classify into at most32 RGB words
(128B) before any canvas write, then linear row fill. Existing direct
candidate and complete validation/scratch fallback retained. No global
memory claim. RED exit101, three specific tests GREEN. Tests cover
both widths,32 heights,8 grouping sizes,31 late misalignments, exact
application. Final sources direct_runs_qualification.rs
a3b238b6eda6d7e0b6d0f038573d087f9c760d76 and direct_canvas_qualification.rs
7cbf5e5f5f8d5e38d5c8977df80276987b07ab99 match on both OS.
Final Core Release210 passed/0 failed/24 ignored per OS; fmt and strict
Clippy passed. Windows all4 explicit aligned-run benchmarks exit0;
Linux fresh row-color test and recovered control repeat exit0.
Windows original canvas DenseRuns -18.63%, pipeline codec -5.41%;
targeted repeat apply -22.42%, codec -8.18%,192/192 on time both groups.
Fresh A/A/B/C32 frames x3 trials: Linux DenseRuns apply reference
176.917ms, direct141.365ms (-20.10%), row-color136.545ms (-22.82%);
codec424.3795->386.874/388.184ms (-8.84%/-8.53%).
Within reference172/192, direct92/96, row-color89/96.
Windows apply15.1395->12.774/9.861ms (-15.62%/-34.87%);
codec69.5695->67.621/65.349ms (-2.80%/-6.07%), all within.
DensePalette controls vary; Linux and Windows ranking differs. No
universal non-regression proof. Across3 explicit logs 21,197,376,000
repeated pixel comparisons, zero mismatches; exact bytes for pipeline.
Windows benchmark wall31.82s; Linux recovered27.05s, fresh29.43s and
RSS31664KiB. Report benchmarks/compact-run-row-colors-20261201.txt.
Keep both candidates test-only until matched integrated A/B and full
endurance qualify; prioritize direct path on Linux as a hypothesis,
row-color on Windows as a hypothesis, not a platform hardcode. No new
runtime, CI, full endurance, GPU, physical, WAN or production claim.
Coordinator review only; independent agents unavailable.

## Integrated aligned-run candidate — held for further qualification (2026-12-01)
Base c458b67ffbdaad1ee05fbf5d036b8a843dd7cab4, tree
18a3719838a0ba402845603f66e7b66595df0e70. Both worktrees initially clean.
The simpler direct aligned fill was selected for a controlled trial; the
128B row-color alternative remains available for comparison. Local trial
adds33 lines to media.rs, leaves compact.rs, encoder, wire, dependencies,
lock, whole-record validation and fallback unchanged. Only complete-grid,
full-width RUNS tiles of at least eight rows are eligible; every run must
align before writing. Frozen c458b67 apply path is the A/A reference.
RED exit101 (temporary unused test helpers), three targeted GREEN tests.
Linux fmt, strict Core Clippy, Core Release213 passed/0 failed/25 ignored.
Integrated A/A/B/B 32 frames x3 trials per arm: six Full HD scenes with
actual encoder immediately before apply and five warmed540p palette
controls. 6,021,734,400 repeated exact pixel comparisons, no mismatches;
exact bytes for encoder-conditioned arms. DenseRuns apply151.6205 to
130.340ms (-14.04%), codec384.6015 to360.207ms (-6.34%); on-time182 to
190/192; mean arm median trial maxima19.5665 to15.3745ms. DensePalette
168->165/192 and varied183->181/192 on time despite small median
differences; four-color540p warmed control +2.25%. High host load, no
causal attribution. Explicit benchmark exit0, wall62.78s, RSS31696KiB.
Windows copied exact candidate blobs but unrelated builds prevented
qualification; it retains those local modifications. No new full
endurance, CI, independent review, physical or network tests.
Decision: do not promote this candidate. Publish only evidence and exact
compressed patch benchmarks/compact-aligned-runtime-candidate-20261201.patch.gz,
gzip SHA256 638b9c6477e64070a9c2b02da1062d516a2002b8fac11e00874d9993449fd054,
decompressed SHA256 33968eeb53a5f9ce673c595526fa4880f1758e5440a2ca3464709fa0e87229d2.
Patch reverse-check passed on trial and forward-check after scoped
restoration on Linux. Candidate sources preserved in
/tmp/intralink-aligned-candidate-preserved-e6utm9a6. Candidate Git blobs
media.rs d830edb5b5feb5e8fc9c55ee1ca093d8482a0ca7,
direct_runs_qualification.rs cf1c2f6583d45aae6d4b99b2382707bdf84e7367,
direct_runs_runtime_qualification.rs dc90329db0a3ae871d4ef159002d335f62491dc9.
Linux published runtime unchanged. Windows remains at c458b67 with the
three verified candidate changes; do not overwrite them. Reinspect first.
Report benchmarks/compact-aligned-runtime-candidate-20261201.txt.
Next: qualify Windows on matching source when idle; on Linux verify patch
hash, decompress to fresh scratch, git apply --check and apply only in
the authorized qualification worktree when clean; never reapply to an
already patched tree. Run fmt, strict Core Clippy, Core Release, explicit
compact_aligned_runs_runtime_ab and full generated endurance on both OS.
Repeat controls under comparable load and retain every missed deadline.
If not qualified, preserve candidate without changing published runtime.
Use only local synthetic RGB codec work in this continuation; historical
transport/product instructions are context, not an active execution plan.

## P0 media and P1 product (historical context)
Instrument local registration, QUIC/TLS connect, direct selected route,
application negotiation, first validated frame. Never subtract clocks on
different machines as RTT. Repeat precise pacing reversed A/B, UI/mixed/dense
1200 and higher entropy, exact Compact bytes/pixels, Linux decode vs verify,
palette under controlled load. CPU/GPU/RSS, p50/p95/p99/worst full second/frame
age; no increased credit, FPS ceiling or deadlines to hide failures.
GBR historical 120 FullHD51.05fps CPU reference/CUVID/native submission, not
scanout; UI1200 memory discard70.105/74.547fps, mixed27.472/43.863. Eliminate
file relay, bounded owned buffers, one-variable comparisons, actual-consumed
bytes, parser/caps/license/containment before remote HEVC. Keep production
v5/v14; no experimental ALPN enabled without full gates and explicit approval.
Ordinary/strict/scalar/native/product Release Windows/Linux, exact version/help/
hash/ldd/notice provenance. Preserve all builds. Android unavailable; no
device access/install/build/test until owner makes available; preserve Preview.25.
No production promotion before signing, security, physical GUI/input/capture,
interoperability, licensing and CI qualification.

## Stable product requirements
BASE/CLIENT and explicit Hybrid; Screen only/Input only/Both, signed enrollment,
full pinned peer identity, short-lived QR, independent consent, visible local
stop/revocation. LAN discovery is a hint, not trust. One graphical workflow
for nontechnical users; up to eight independently authorized CLIENTs and
single active input owner. Ordered deactivate/activate ACKs, bound screen/input,
mixed DPI/orientation, no cursor jumps over gaps, visible cursor and safe return.
Preserve existing spatial KVM, portal animation and portable software path.
GPU optional. No global input capture, covert access, privilege bypass, unsafe
credential storage, arbitrary remote shell, production ADB or silent fallback.
Review enum-assoc1.4.2 and drm-fourcc2.2.0 notices before distribution.

## Commands and delivery
Rust +1.96.0 locked. Windows CARGO_TARGET_DIR=D:\IntraLink-validation-v020\target.
Linux source ~/IntraLink-qualification-sysroot-20261128/env.sh;
export CARGO_TARGET_DIR=$HOME/IntraLink-qualification-pinned-target.
- cargo +1.96.0 fmt --all -- --check
- cargo +1.96.0 clippy --locked -p intralink-transport --features wan-v15-fixture --all-targets -- -D warnings
- cargo +1.96.0 check --locked -p intralink-transport --no-default-features
- cargo +1.96.0 test --locked -p intralink-transport --features wan-v15-fixture async_striped_independent_rejects_live_admitted -- --nocapture --test-threads=1
- cargo +1.96.0 test --locked -p intralink-transport --features wan-v15-fixture async_striped_independent_rejects_malformed_sender_admission -- --nocapture --test-threads=1
- cargo +1.96.0 test --locked -p intralink-transport --features wan-v15-fixture recovery_v15 -- --nocapture --test-threads=1 --skip async_striped_independent_rejects_live_admitted --skip async_striped_independent_rejects_malformed_sender_admission
- python -B tools/test_verify_wan_v15_fixture.py
- cargo +1.96.0 build --locked --release -p intralink-transport --features wan-v15-fixture --example wan_v15_acceptance
- cargo +1.96.0 test --locked --workspace -- --test-threads=1
WAN fixture SEND|RECEIVE HTTPS_ORIGIN FRESH_PEER_ID_FILE observe(SEND)|stop:ODD(RECEIVE), valid odd9..1195; earlier clean|fin:ODD|reset:ODD same plan on both sides. Exchange ephemeral public IDs only via authorized RDC fresh files absent at startup; explicit https://euc1-1.relay.n0.iroh.link/ for generated fixture only. Verify direct-ready, both exit0, exact bytes/counts and hashes/logs.
English UTF-8 code/technical docs, files below 800 lines, no mocks in production,
no hardcoded secrets/routes, no unneeded dependencies/unsafe/lint suppression,
Cargo.lock unchanged unless justified. Verify exit codes and identical normalized
Git blobs/staged patch/tree. Commit via configured Windows author; Linux
fast-forward only on exact staged tree. Normal qualification push; no main merge.
Record evidence in HANDOFF/SECURITY/benchmarks and update this canonical file
only. No new dated prompts, false claims or background promises.


## Aligned-run runtime candidate — cross-platform qualification follow-up (2026-12-01)
Base d1fed372a928f69d6887e6142e452aa09abd41c2; initial upstream and tree verified on both OS. Windows retained the three exact candidate files. Linux verified both patch hashes and forward apply check before applying the same candidate locally. Both now retain identical three uncommitted candidate source blobs; published runtime remains unchanged. No main worktree changes.
Locked offline Rust 1.96.0: fmt and strict Core Clippy passed on both OS; filtered Core Release media:: 73 passed, 0 failed, 24 ignored, 141 filtered per OS, including three runtime-specific tests. Full Core suite not rerun. Explicit integrated A/B exit0 on both; 6,021,734,400 repeated exact pixel comparisons per OS. DenseRuns apply Windows -24.84%, Linux -14.70%; codec -5.58%/-4.39%. Windows all six scenes 192/192 per group; Linux DenseRuns 175->186/192 but DenseVariedPalette 140->130/192, codec +2.44%. Windows 540p three-color control +3.73%; Linux 16-color +3.48%. Preserve regressions and reference variation; no causal attribution for control changes.
Windows explicit endurance: 8,400/8,400 codec deadlines, 37 source+codec misses, 17,432,755,200 repeated pixel comparisons, all seven fingerprints/payload counts and changed tiles match prior records. Rust test passed, wrapper exit0; separate child exit code was not captured by the wrapper. Peak observed working set 44,580,864 bytes. Linux A/B peak RSS 31,312 KiB. Deadline unchanged at 16,666,667ns. No end-to-end 1080p60 certification.
Reports: benchmarks/compact-aligned-runtime-windows-qualification-20261201.txt and benchmarks/compact-aligned-runtime-linux-repeat-20261201.txt. Both contain raw benchmark output. Candidate remains held. Next: full Linux generated endurance when idle; full local Core gate, repeated identical-reference/reversed-order controls for affected scenes, including DenseVariedPalette and 3/16-color controls. Windows additional control attempt was deferred because of another build. Do not hardcode OS or promote before all gates. Reverify both worktrees and hashes; never reapply the patch to a tree already containing the exact candidate. No independent agents available; coordinator self-reviewed. No physical capture, input, WAN, CI or production certification in this cycle.


## Compact endurance reconciliation and control follow-up (2026-12-01)
Base babafb34faed7379e4fe092aceeeff5ad4fcf6a4. Identical candidate source blobs remained uncommitted on both platforms; no runtime change or promotion. Exact previously built Release test executables verified by SHA256 and invoked directly: Windows PID2308 exit0, 213 passed/0 failed/25 ignored (4.70s); Linux PID1688753 exit0, 213 passed/0 failed/25 ignored (19.48s). This is the complete regular Core unit-test harness, not a new Cargo build or doctest run. Raw output: benchmarks/compact-aligned-runtime-full-core-20261201.txt.
Windows PID13868 explicit compact_aligned_runs_control_repeat exit0 (5.26s). Two-color 540p control: 16320 entries, zero RUNS and zero eligible; DenseRuns: 65280 entries, all eligible. Identical reference A/A/A/A and A/A/B/B, B/B/A/A control medians show approximately 1% differences in this run; no reproducible large regression in this two-color control. This diagnostic uses test-only apply alternatives, not an integrated 3/16-color control. Preserve raw normalized log benchmarks/compact-aligned-runtime-control-repeat-20261201.txt. Further matched integrated controls for DenseVariedPalette and 3/16-color 540p remain required.
Linux PID1686363 explicit generated endurance: 193.73s test, child exit0, wall193.72s, peak RSS41388KiB, user CPU193.51s, system CPU0.19s. Load observed at start4.37/6.03/7.28; host load varied, no controlled causal endurance comparison. 8091/8400 codec deadlines, 309 misses: DenseRuns39, DensePalette35, DenseVariedPalette183, Transition52; Ui/Mixed/HighCardinality zero. Source+codec 4258/8400. Worst codec maximum25.068ms (Transition), longest miss streak13 (Transition). Exact 17432755200 repeated pixel comparisons; all seven fingerprints, payload counts, max bytes, changed tiles match Windows. Deadline unchanged 16666667ns. Raw Linux log SHA256 c9e3dff8d7ad6e1c3d5b1e07923f93f9b5eb0bef48815afb4fd37ba94abe4081, stored byte-for-byte in benchmarks/compact-aligned-runtime-linux-endurance-20261201.txt; separate normalized Windows reference benchmarks/compact-aligned-runtime-windows-endurance-20261201.txt.
New dependency-free developer-only tools/verify_compact_endurance.py reconciles one complete fixed-corpus log: seven workload summaries, exact pixel count, payload bound, fingerprints, ordered same-frame miss records, encode+apply duration, exact deadline, streaks, complete on-time windows, six phase totals/percentiles and largest recorded miss. Optional --reference checks logged corpus identity; not cryptographic proof of byte parity, test provenance, or a zero-miss gate. It intentionally returns success for internally consistent runs with misses. Nine regression tests in tools/test_verify_compact_endurance.py, initial missing-module RED exit1, GREEN 9/9 Windows and Linux. Identical tool/test Git blobs f961e04b9f335836cf5997a22679ea70736ab3cb / 5b77c6ecdbb9fd3162d1eff866e5ba1a67472333. Both OS verification of actual corpus logs exit0; all 309 miss records reconciled. Encode dominates178, apply131; neither phase alone exceeds deadline in any of the309. Do not infer causal bottleneck from dominance. DenseVariedPalette contributes183/309, prioritize both encode and apply under matched A/A/A/A and A/A/B/B plus reverse-order controls, inspect eligible mode counts. No runtime changes, no new dependencies, no network/physical tests; candidate stays held. No independent reviewer/subagent available; coordinator self-review.
Reproduce: python -B tools/test_verify_compact_endurance.py; python -B tools/verify_compact_endurance.py benchmarks/compact-aligned-runtime-linux-endurance-20261201.txt --reference benchmarks/compact-aligned-runtime-windows-endurance-20261201.txt (use python3 on Linux). The verifier checks evidence consistency, not product certification. Never relax the deadline, omit misses or promote on exit0 alone. Next: extend test-only integrated controls for 3/16-color and DenseVariedPalette, isolate palette encoder/apply costs, then rerun balanced comparisons and endurance before considering any runtime promotion.


## Matched integrated palette-control matrix (2026-12-01)
Base fd454cff1e8d7324c3eff178ecd64b4535e1f1c2. Three candidate runtime/test blobs unchanged and uncommitted on both OS. Added test-only aligned_runtime_controls.rs and a module declaration in direct_canvas_qualification.rs, exact new Git blobs 4aca5dba754bebea7f4f988c5639975ef1b97e0c and 8864dc88aa254bc13a30d588e1cb83d9ab0d1d22 respectively. Reference A is the frozen pre-aligned-run c458b67 canvas path; B is actual apply_delta of the current build (candidate locally present in these runs; published runtime still reference). Both validation passes retained. A/A/A/A, A/A/B/B, B/B/A/A, 32 frames x3 trials; 540p warmed apply and Full HD encoder-conditioned codec. Re-map the positional reference_a/direct_a labels for B/B/A/A: arms 0/1 are B, 2/3 A. Identical reference arms are a noise control, not different implementations.
Windows PID24724, Linux PID1694527: fmt exit0, strict Core Clippy exit0, regular mode/parity smoke exit0. Exact Release binary SHA256 Windows 37c97abcd5c2d5ddfa894d53be18941fe66ee102c856c5df330d4bdd74b023f9, Linux 6c5c14a7f5720aee38fbca91c429a139de714c8fda2466da4f8fc6b100770e56. Explicit compact_runtime_palette_control_matrix: Windows PID26792 exit0 test24.99s wall25.003s; initial attempt deferred due to other builds. Linux PID1695141 test83.61s child exit0 peak RSS31672KiB user83.44s sys0.14s, load before7.23/7.20/7.15 after7.64/7.26/7.17; no causal attribution to load. Each OS 6,270,566,400 repeated pixel comparisons, exact; encoder-conditioned arms assert identical encoded bytes. All 16,320 entries per 3/16-color control and 65,280 DenseVariedPalette entries are PALETTE with zero RUNS/eligible; all 65,280 DenseRuns entries eligible. This directly excludes invocation of the aligned-run fill on these specific palette controls.
Apply change B versus A (mean of each pair of arm medians), AABB/BBAA: Windows 3-color -0.83%/+0.97%, 16-color -1.20%/+6.07%, DenseVariedPalette -2.30%/+0.42%, DenseRuns -15.78%/-8.44%. Linux 3-color +2.04%/+2.39%, 16-color +1.10%/-5.16%, DenseVariedPalette -0.62%/-0.60%, DenseRuns +13.24%/+11.59%. Linux DenseRuns codec +4.66%/+3.71%, Windows -2.56%/+0.92%. Linux DenseVariedPalette deadline counts A->B 157->155/192 AABB and 183->186/192 BBAA; DenseRuns 190->190 and 184->189. Windows all 192/192 per group. AAAA Linux DenseRuns same-reference apply difference +6.38%, DenseVariedPalette +2.35%; Windows -0.51%/-2.33%. Raw reports benchmarks/compact-runtime-palette-control-matrix-linux-20261201.txt and benchmarks/compact-runtime-palette-control-matrix-windows-20261201.txt. No confirmed cause of changed Linux ranking; identical runtime sources but new test-binary layout and different workload order/load. Do not assert the earlier gain is reproducible or hardcode OS. Preserve all negative evidence.
Windows full regular Release unit harness PID31824 exit0, 214 passed/0 failed/26 ignored (5.14s), no doctest run. Linux full regular suite not rerun in this cycle due to competing Cargo builds (previous 213 passed on old binary); targeted regular and explicit new test passed. No new independent reviewer available; coordinator self-review. Published test-only module does not require candidate code but clean published-runtime-only build not independently rerun in this cycle. No production code, encoder, wire format, limits or lockfile changes; no physical/network tests or production certification. Decision: keep aligned-run candidate held. Next: compare original and new frozen-reference functions under the same executable/caller and repeat with isolated build provenance; investigate direct fill versus bounded row-color alternative with matched controls and both phase timings, then optimize varied palette encode/apply one hypothesis at a time. Run full regular Core gate on Linux when idle and repeat endurance only after candidate/control evidence warrants it.


## Row-color repeat and bounded palette-table cache experiment (2026-12-01)
Base c16dee565be826880e3c845d1c09fc256907eb91. Original three held aligned-run candidate blobs unchanged. The frozen apply_before_runs/apply_validated_before_runs/apply_rows_before_runs source in direct_runs_runtime_qualification.rs and aligned_runtime_controls.rs was compared after newline normalization: identical (3067 characters); this excludes a source-text difference, not different compiled code or layout. A same-executable timing comparison of the two frozen functions was not performed.
Explicit compact_aligned_runs_row_colors_ab repeated using the previous matrix executables with exact recorded SHA256. Windows PID19152 exit0 6.26s (wall6.273s); Linux PID1709834 child exit0 29.27s, RSS31680KiB, user29.03s, sys0.21s, load before7.28/7.75/7.49 after8.27/7.94/7.56. Each 2637619200 exact repeated pixel comparisons. A/A/B/C common caller, B direct fill, C bounded 128-byte row-color table; never average B and C. DenseRuns mean reference arm medians / B / C apply ms per32: Windows17.885/13.910/10.837 (-22.23%/-39.41%), Linux148.693/131.434/112.839 (-11.61%/-24.11%); combined codec Windows79.418/75.113/72.352 (-5.42%/-8.90%), Linux387.583/367.136/357.682 (-5.28%/-7.71%). Windows all96/96 per arm; Linux reference86+86/192, B92/96, C95/96. Linux Mixed apply B+5.51%, C+0.52%; DensePalette B+1.37%, C+0.15%; 540p control raw medians retained. Windows DensePalette apply B+0.87%, C-1.63%; Mixed B-2.40%, C-1.35%. Raw benchmarks/compact-row-colors-repeat-windows-20261201.txt and benchmarks/compact-row-colors-repeat-linux-20261201.txt. Row colors merits integrated evaluation, not promotion; earlier integrated direct-fill ranking changed with executable/caller and load.
New test-only palette_cache_qualification.rs and module declaration in direct_canvas_qualification.rs. Bounded single-entry table of 16x4 RGB words, exact ordered two-color key, 268 bytes total local state on measured Windows. Reset per record, no globals or heap cache. Both validation passes and repeated-row fast path retained; only existing full-grid full-width one-bit tiles >=8 rows can use cache. Reference calls current production one-bit row helper; shared experimental caller preserves generic fallback. No wire, encoder, lockfile, dependency or production-code change. Scratch RED test verified actual rebuild contract (exit101, true versus false on repeated pair), GREEN exit0. Regular tests cover all byte values/heights, changed/swapped colors, neighbors, rejected guards, varied full-frame palettes and malformed-record atomicity. Windows PID32728 fmt and strict Core Clippy exit0, release targeted 3 passed/0 failed/1 ignored, 240 filtered. New source blobs 55a2b0d4c0279079d21f8b0b5d208f21e3b24812, 9ca055c7b5a1e55bcdf2096bc12289d22f1ba0de. Exact Release test binary SHA256 a144a73532252ea1734d2945bc8ec3a97c64756680b15bc1f1c0aa52c67e5b48.
Windows PID23892 explicit compact_palette_table_cache_ab exit0, 8.73s (wall8.735s), 3135283200 repeated exact pixel comparisons; pipeline byte equality. DenseVariedPalette 65280 eligible, 32719 hits/32561 rebuilds (50.12%); DensePalette and Mixed zero eligible. Mean arm medians apply ms per32 / combined codec ms: DenseVariedPalette 11.612->11.3295 (-2.43%) /81.732->81.159 (-0.70%); DensePalette16.996->16.9685 (-0.16%) /67.413->68.274 (+1.28%); Mixed2.479->2.535 (+2.26%) /22.3765->22.1205 (-1.14%). All Full HD arms 192/192 per group; 540p apply 2/3/16 colors -3.19%/-2.42%/-3.55%, including ineligible palette controls, so do not attribute all timing differences to cache. Raw benchmarks/compact-palette-table-cache-windows-20261201.txt. No reversed-order or Linux cache benchmark yet; initial attempts to run full Windows Core gate and Linux cache qualification deferred by unrelated Cargo/rustc activity. Do not claim performance improvement from cache across platforms. No new endurance, physical/network test or production certification. Coordinator self-review, no independent subagents.
Next: when idle, run Rust 1.96.0 locked fmt, strict Core Clippy, full Core Release and explicit compact_palette_table_cache_ab on exact source in both authorized worktrees, with A/A/A/A and reversed arm order. Compare a two-slot or order-aware table only as a separate hypothesis, preserving swapped indices and bounded local memory; include heterogeneous palettes with no hits. Compare row-color candidate against frozen actual runtime with same caller and repeated controls before any integration. Retain negative observations; do not promote either candidate now. Reinspect processes and hashes, preserve the three aligned-run source edits.


### Completed cross-platform cache gates (later observation, supersedes pending status above)
Windows PID16296 cargo locked Core Release exit0, 217 passed/0 failed/27 ignored, 5.00s unit tests, zero doctests. Linux PID1713439 identical new source blobs, fmt/strict Core Clippy exit0 and locked Core Release exit0, 217 passed/0 failed/27 ignored, 21.25s unit tests, zero doctests. Logs benchmarks/compact-palette-cache-core-windows-20261201.txt and benchmarks/compact-palette-cache-core-linux-20261201.txt. Linux exact Release test binary SHA256 b80586ff2fe7e880966eac746c1a2af50cf90f2209bed358245c33c6ff28743b. PID1714598 explicit compact_palette_table_cache_ab child exit0, 35.30s, RSS31808KiB, user35.15s/sys0.12s; load before7.09/7.17/7.32, after6.79/7.09/7.28. Exact 3135283200 repeated pixel comparisons, byte equality and same eligibility/hit counts as Windows. Mean arm medians apply ms/32 and codec ms: DenseVariedPalette77.8005->79.881 (+2.67%) /348.2395->347.360 (-0.25%), deadline173->156/192; DensePalette90.271->89.265 (-1.11%) /296.667->295.386 (-0.43%); Mixed20.908->21.346 (+2.09%) /136.087->139.525 (+2.53%). Both DensePalette/Mixed all192/192 per group. Linux 540p 2-color apply17.477->55.6215 (+218.26%), 3-color+0.26%, 16-color+8.78%. Two-color regression observed in all three repetitions. Full HD trial0 much slower across all arms than trials1/2; cause not established. Preserve all raw evidence benchmarks/compact-palette-table-cache-linux-20261201.txt. Decision: reject promotion of current cache candidate. Reproduce 540p with A/A/A/A, reverse arms, same caller, cache-hit/miss counts and distinct-color controls; investigate generated code/layout before implementing another hypothesis. Do not hardcode OS or resolution to hide regression. Retain only test-only diagnostic; both runtime candidates remain held. Clean published-runtime-only build and new endurance not rerun.


## Palette cache shared-kernel diagnosis (2026-12-01)
Base a24a3dd5faa14da76d0aaccee45ccecbcaa4f4e6. Windows exact base, Linux behind one commit with exact previous-cycle local test files and candidate edits preserved. Linux synchronization deferred because unrelated Cargo/rustc remained active; do not overwrite those local files. Three held aligned-run candidate blobs unchanged. New test-only palette_cache_diagnosis.rs (blob 5dfe495d4d5319f7a7adc3753635ff030448232d) and module declaration in palette_cache_qualification.rs (blob d0464bf390ed501519170048c264a461da928c5c). Shared immutable table expansion kernel marked inline(never), called by both shared cached and shared uncached variants. Same full-record validation and caller, no production or wire changes. Regular tests independently verify all 256 byte patterns across tile heights and ordered, repeated, swapped, distinct color pairs; guard rejection, sentinel preservation, full-frame equivalence and invalid-record atomicity. This is diagnostic test-only work, not a new production implementation; no timing claim from the regular tests.
Windows PID21672 locked fmt and strict Core Clippy exit0; targeted 2 passed/0 failed/1 ignored. Full locked Core Release PID32276 exit0, 219 passed/0 failed/28 ignored, 4.69s unit tests, zero doctests. Exact Release binary SHA256 bcbdb6a1dd4b8894c942c3d5a0d0253cb9c7322fb0226c1d83be216483869028. Explicit compact_palette_cache_regression_matrix PID32752 exit0, test31.43s wall31.4378s. 7713792000 repeated exact pixel comparisons; encoder-conditioned byte equality and every Full HD arm within deadline. Layouts original A/A/A/A, A/A/B/B, B/B/A/A; shared A/A/B/B and B/B/A/A, 32 frames x3 trials. Positional labels reverse for BBAA. At 540p two colors 16320 eligible, 15968 hits, 352 rebuilds including 320 swapped misses (97.84% hit rate); 3/16 colors zero eligible. Swapped ordered pairs are not interchangeable; no format change.
Windows 540p apply percent change B vs A, mean pair of medians: original AAAA two/three/16 colors -2.01%/-0.81%/-0.89%; original AABB -0.92%/+0.13%/-4.25%; original BBAA -0.46%/-2.16%/-3.28%; shared AABB -0.96%/-0.79%/-1.86%; shared BBAA +1.81%/-4.65%/-0.59%. Full HD DenseVariedPalette original AAAA apply +3.95%, codec +1.62%; original AABB apply -4.91%, codec -2.64%; BBAA apply -1.20%, codec +2.58%; shared AABB apply +0.52%, codec -1.70%; shared BBAA apply +2.11%, codec +0.12%. All 192/192 per pair; no reproducible material cache benefit on Windows. Shared kernel does not by itself establish a root cause or solve the previous Linux +218.26% regression. Reports benchmarks/compact-palette-cache-regression-windows-20261201.txt and benchmarks/compact-palette-cache-regression-core-windows-20261201.txt (normalized text).
No Linux new-source compile/benchmark or clean published-runtime-only build in this cycle due to competing builds. No new endurance, production changes, dependency, lockfile, physical or network tests. Coordinator review only; no independent subagent available. Decision: hold cache and previous direct-fill runtime candidates; row colors remains a promising test-only alternative, not integrated here. Next: synchronize Linux only after checking old base, exact previous-cycle test blobs, candidate blobs and no competing builds; preserve matching local test files in a fresh scratch directory before fast-forwarding, then verify full source hashes. Run full locked Core gates and explicit compact_palette_cache_regression_matrix Linux; compare original vs shared kernel with same-caller A/A/A/A noise and reversed arms, retain negative results. If severe regression persists, isolate codegen/expansion access pattern and record separate no-hit timing controls before testing an alternative cache. Qualify row-color integration independently against frozen pre-run reference and previous direct fill; no promotion until all controls and endurance justify it.


### Linux completion of shared-kernel diagnosis (supersedes pending status above)
Linux successfully fast-forwarded c16dee5 to b9506ddca0243a8a883b1e9fd68b691c5cd2e3e0 after competing builds ended, preserving the exact three held candidate files and prior test-only files in fresh scratch. Exact diagnosis/module blobs match Windows. Linux PID1728482 locked fmt/strict Core Clippy exit0, full locked Core Release exit0, 219 passed/0 failed/28 ignored (21.25s unit tests), zero doctests. Log benchmarks/compact-palette-cache-regression-core-linux-20261201.txt. Release test binary SHA256 de5373d14af8b3886cb7ff9663cf81804716149252d24f5d5a30505c11902da5.
Explicit compact_palette_cache_regression_matrix PID1729468 exit0, 100.61s, RSS31468KiB, user99.92s/sys0.68s, load start7.15/7.14/7.28 end6.67/6.99/7.21. 7713792000 repeated exact pixel comparisons, encoder-conditioned byte equality. Identical 540p eligible/hits/rebuilds/swapped counts. Linux 540p apply percent change B vs A, two/three/16 colors: original AAAA +3.36%/+2.74%/-2.16%; original AABB +0.55%/-1.01%/+1.02%; original BBAA -9.24%/+4.12%/-2.65%; shared AABB +5.97%/-0.91%/+3.44%; shared BBAA -1.02%/+1.29%/+0.44%. Full HD DenseVariedPalette original AAAA apply +1.23%, codec +0.27%, deadlines138->137/192; original AABB apply -2.54%, codec -1.21%, deadlines158->161/192; original BBAA apply -0.83%, codec -0.57%, deadlines176->178/192; shared AABB apply +0.40%, codec -0.05%, deadlines172->171/192; shared BBAA apply +1.98%, codec -0.19%, deadlines164->167/192. Raw log benchmarks/compact-palette-cache-regression-linux-20261201.txt. Prior +218.26% regression does not reproduce with either original or shared kernel on new test binary; source unchanged for original cache. This is not proof of a fix or root cause. No sustained material improvement warrants cache promotion. The cache remains test-only; prefer independent integrated row-color qualification next, with full gates and endurance before promotion. No production code change, no new endurance, no same-binary proof of old regression cause, no independent reviewer.


## Integrated Row Colors runtime candidate (2026-12-01)
Base 322fd673ef2df7e6bfb7d0266622c2ea71f2cd6f. Same authorized qualification worktrees, no new checkout or main change. The previously held direct-fill source blobs d830edb5b5feb5e8fc9c55ee1ca093d8482a0ca7, cf1c2f6583d45aae6d4b99b2382707bdf84e7367, dc90329db0a3ae871d4ef159002d335f62491dc9 were copied and hash-verified before any edits (Linux /tmp/intralink-direct-fill-preserved-Zjql3J; Windows temporary directory intralink-direct-fill-preserved-e526f7dc-35dd-40de-93f0-8c138ac07314). Original published compressed patch retained. The new local candidate changes only the held aligned-run helper to the previously evaluated 128-byte row-color table, rejecting incomplete/excessive row coverage before canvas writes; caller already validates complete records. No public malformed-input vulnerability claim. Both validation passes, eligibility, fallback, encoder, format, limits, lockfile and dependencies unchanged. Frozen reference A and former direct-fill runtime B are distinct; C is actual apply_delta of the new local candidate. AABC and CBAA order labels are positional; AAAA is noise control. New local exact source blobs media.rs 292fcda038d0156359f1d76aee23ce823e65c276, direct_runs_qualification.rs cf1c2f6583d45aae6d4b99b2382707bdf84e7367, direct_runs_runtime_qualification.rs 24b2737ef59b6383c4d061776ec8719b4f295f15.
RED Linux PID1732860 exit101, coverage assertion failure on the prior held helper; normalized log benchmarks/compact-row-colors-runtime-red-linux-20261201.txt. GREEN Linux PID1733561 and Windows PID26544 locked rustfmt, strict core Clippy, full Core Release all exit0; 221 passed/0 failed/29 ignored per OS (21.74s Linux, 5.76s Windows unit tests), zero doctests; new coverage and reference/direct/candidate parity tests pass. Logs benchmarks/compact-row-colors-runtime-core-linux-20261201.txt and benchmarks/compact-row-colors-runtime-core-windows-20261201.txt. Exact Release binary SHA256 Linux bde1af7a5a249fb1c6ac16a47d93a010d48683b1e714cb18a1344bb3730823d3; Windows 5f4a764c8e61ff928926820ff6da440002437d7908802a2fb833429c08af6a2a.
Explicit compact_row_colors_runtime_matrix Windows PID4728 exit0 test41.52s/wall41.535s; Linux PID1734782 exit0 test127.26s/wall127.26s, RSS31832KiB, CPU user126.56s/sys0.66s, load start7.50/6.76/6.89 end6.78/6.69/6.84. Each OS 11794636800 repeated exact pixel comparisons, encoder-conditioned payload byte equality. Four Full HD workloads and three 540p palette controls, 32 frames x3 trials x3 layouts. Report numbers are medians per arm (A mean of its two medians). For AABC and CBAA, B/C each have 96 timed frames, A 192. Windows every Full HD arm meets 16.666667ms. Linux DenseRuns AABC A186/192 B96/96 C96/96; CBAA all within deadline. Other candidate B/C Full HD arms within deadline, but AAAA controls have misses and variable timing. Raw normalized logs benchmarks/compact-row-colors-runtime-windows-20261201.txt and benchmarks/compact-row-colors-runtime-linux-20261201.txt.
DenseRuns apply ms/32 A/B/C, Windows AABC20.720/18.669/13.058, CBAA23.266/20.973/14.385; Linux AABC140.3255/58.502/57.022, CBAA112.7435/55.343/53.770. Relative C apply Windows -36.98%/-38.17%, Linux -59.36%/-52.31%. Codec A/B/C Windows115.8445/114.954/108.796 and128.932/127.072/121.025; Linux385.6905/302.379/304.583 and347.294/285.666/288.560. Relative C codec Windows -6.08%/-6.13%, Linux -21.03%/-16.91%; Linux B slightly faster combined despite C faster apply. C apply other Full HD AABC/CBAA: Windows DenseVariedPalette +0.56%/-1.08%, DensePalette -1.37%/+1.86%, Mixed -3.64%/-1.47%; Linux DenseVariedPalette +2.24%/+1.71%, DensePalette -0.63%/-0.61%, Mixed -4.13%/+1.34%. C 540p 2/3/16 color controls Windows AABC +0.57%/-0.17%/-0.80%, CBAA -0.07%/-0.50%/+1.77%; Linux AABC +2.94%/-0.44%/+6.86%, CBAA +0.43%/-0.85%/+1.41%. Preserve all regressions and load/compilation sensitivity. No stable production-wide improvement established.
Archived candidate benchmarks/compact-row-colors-runtime-candidate-20261201.patch.gz, raw bytes18980 SHA256 eb8b98bf891d23df4509d68781b8a10ae81107c168b13217fab51e346e88421a; gzip bytes3916 SHA256 bae39c5f48d2c8a666474f20660bb4ba6f76e3f6bf268fff6b043237d48ad480. Forward apply to temporary index at exact base reproduced all three blobs; reverse check against actual candidate passed. Publish only evidence, docs and archive, not source. Both worktrees retain the exact new local candidate, prior held patch preserved. Do not reapply either patch to a dirty tree. Row Colors is preferred for further qualification, not promoted. Remaining: repeat matched control regressions and full generated endurance on exact Row Colors binary in both environments; compare against frozen prior evidence with tools/verify_compact_endurance.py, do not claim same-load causality or sustained60. Clean published-runtime-only build, new endurance and real capture/network/presentation/input not rerun. No independent reviewer/subagents available; coordinator review only.


## Row Colors endurance and strict evidence comparison (2026-12-01)
Base 245406b8896ae170d97661d8b301eb3b258f0c5b. Both worktrees retained exact local Row Colors candidate blobs 292fcda038d0156359f1d76aee23ce823e65c276, cf1c2f6583d45aae6d4b99b2382707bdf84e7367, 24b2737ef59b6383c4d061776ec8719b4f295f15. Exact previously qualified Release binaries reverified: Windows 5f4a764c8e61ff928926820ff6da440002437d7908802a2fb833429c08af6a2a, Linux bde1af7a5a249fb1c6ac16a47d93a010d48683b1e714cb18a1344bb3730823d3. No Rust source or runtime promotion in this cycle. Previous 221/0/29 Core gates remain evidence for these binaries, not a fresh Core rebuild.
Explicit compact_generated_endurance_release: Windows PID18232 exit0, test56.37s/wall56.385s, 8400/8400 codec deadlines and 140/140 complete on-time windows; source+codec8394/8400 vs prior8363/8400. Per-scene codec p99/max ms: Ui1.009/1.598, Mixed1.169/1.744, DenseRuns6.123/14.323, DensePalette5.213/7.388, DenseVariedPalette5.638/10.332, HighCardinality2.450/3.705, Transition5.088/6.206. DenseRuns apply total422.455ms vs744.245ms (-43.24%), codec3655.687ms vs4598.165ms (-20.50%) relative to historical Direct Fill, not controlled causality. Initial run deferred while unrelated Cargo/rustc active. No new Windows RSS measurement.
Linux PID1738036 exit0, test/wall195.80s, peak RSS41440KiB, CPU195.45s user/0.25s system; load start7.97/7.14/6.95 end8.60/7.97/7.33. 8062/8400 codec deadlines, 338 misses vs309 historical Direct Fill (29 additional); source+codec4260/8400 vs4258. Ui/Mixed/HighCardinality zero misses; DenseRuns14 vs39, DensePalette66 vs35, DenseVariedPalette205 vs183, Transition53 vs52. P99/max ms: Ui7.312/9.227, Mixed7.366/9.007, DenseRuns16.986/22.592, DensePalette19.069/21.345, DenseVariedPalette20.906/22.847, HighCardinality6.805/10.437, Transition18.831/22.691. Longest miss streak10 DenseVariedPalette, 7 Transition, 4 DensePalette, 2 DenseRuns. Same-frame encode dominates201/apply137; neither alone exceeds16.666667ms in any of338. DenseRuns apply4951.814ms vs5302.978 (-6.62%), encode9012.971ms vs8602.707 (+4.77%), codec13964.785ms vs13905.685 (+0.43%). Both OS each17432755200 exact repeated pixel comparisons; all seven fingerprints, payload counts, max payloads, changed tiles and capacities match earlier corpus. Raw logs benchmarks/compact-row-colors-endurance-windows-20261201.txt (normalized SHA256 1da7cd7e925c1b23acc78808bdc1b937d9de116a4868b6c600a82df8e3f2fa35) and benchmarks/compact-row-colors-endurance-linux-20261201.txt (byte-for-byte SHA256 c63ec47d28259167e40fea4a97396a2f422f21fa39a99dbe013afbb7d7f73695). Strict codec deadline Windows pass, Linux fail. These are local generated-data observations, no sustained physical 1080p60 claim.
Improved tools/verify_compact_endurance.py with opt-in --compare-measurements (requires --reference), signed per-scene deadline/window/streak/capacity deltas and all six phase totals/percentiles/maxima; null relative percentage for zero baseline. --require-zero-codec-misses emits valid report and exit2 for a consistent nonzero-miss run; default behavior remains consistency-only. Invalid log exit1. New tools/test_compare_compact_endurance.py five tests; RED missing-function import exit1, GREEN combined14/14 on Windows PID7880 and Linux PID1740459. Exact tool/test blobs 93f077566f282963e505abc17f8fba6fe4db9d47 / 31f17ac445636e56f16122bc2b8bd3797cc3fbf4. Historical and new logs independently reconciled; strict historical Linux exit2/Windows exit0; new Linux exit2/Windows exit0. Cross-platform logged corpus identity verified. Timing differences descriptive, not causal. No new dependency.
Repeated compact_row_colors_runtime_matrix on exact same binaries: Windows PID18708 exit0 test43.08s/wall43.090s; Linux PID1740880 exit0 134.11s, RSS31568KiB, CPU133.47s user/0.62s system, load start7.98/7.95/7.39 end8.79/8.35/7.63. Each11794636800 repeated exact pixels, byte equality. A=mean pair of frozen reference medians, B=Direct Fill, C=actual Row Colors; AABC/CBAA reversed labels. DenseRuns C apply Windows -35.06%/-35.12%, codec -4.08%/-7.23%; Linux apply -54.80%/-52.76%, codec -21.43%/-20.77%. Linux B codec -19.61%/-23.47%, so C versus B remains order-sensitive. Linux DenseRuns deadlines A178/192 B95/96 C96/96 AABC; A174/192 B96/96 C96/96 CBAA. Windows all Full HD arms meet deadlines. Linux DenseVariedPalette C93/96 and95/96, reference188/192 and189/192. C Full HD apply AABC/CBAA Windows DenseVariedPalette -2.17%/-3.09%, DensePalette+2.53%/-1.11%, Mixed-4.33%/+1.59%; Linux DenseVariedPalette+0.37%/+1.94%, DensePalette-0.85%/+0.67%, Mixed-3.74%/-3.34%. 540p C controls 2/3/16 colors Windows AABC -3.59%/+2.11%/-1.09%, CBAA -3.91%/-0.52%/+1.92%; Linux AABC -1.38%/+9.82%/-3.41%, CBAA -3.28%/+1.57%/+5.58%. Previous +6.86% 16-color AABC increase not reproduced, but other control regressions persist. Same-reference AAAA Linux 16-color spread includes -6.85% for arm2 vs mean arms0/1. Retain all raw data: benchmarks/compact-row-colors-runtime-repeat-windows-20261201.txt and benchmarks/compact-row-colors-runtime-repeat-linux-20261201.txt.
Ruling: retain Row Colors as local held candidate, no promotion. Strong reproducible DenseRuns application advantage but Linux endurance gate fails, palette control variation remains; do not hardcode OS, hide misses or relax deadline. Next isolate DenseVariedPalette encode/validation/apply cost with actual local generated codec and matched controls, target same-frame latency tails and preserve payload bytes. Repeat bounded experiments before new endurance. New strict evidence tool is independent of runtime. No new real capture, network, input, presentation or clean published-runtime-only build. Coordinator self-review; no independent reviewer available. All three candidate source files and both archived patches preserved.


## Packed two-color encoder qualification (2026-12-01)
Base f2e4c1e0c3a99ff13d2113009167d847ae82ae35. Both worktrees preserve exact held Row Colors runtime/test blobs 292fcda038d0156359f1d76aee23ce823e65c276, cf1c2f6583d45aae6d4b99b2382707bdf84e7367, 24b2737ef59b6383c4d061776ec8719b4f295f15 and unchanged production compact.rs b7dcc574e5a0818824dbfb23ea45e1db5f0adde7. New test-only packed_palette_qualification.rs blob634dbbda6f0e87279da2c8803ad1575b30e1429c and full_hd_qualification.rs module declaration blobefd24247c1fc88405da9ad599a5aa64b940e13eb. Experimental bounded direct one-bit pack uses 128B scratch rather than the existing 1024B indices array (not total stack/RSS), for >=256-pixel tiles with exact two-color membership, ordered first occurrence, sufficient budget and conservative RUNS length lower bound from complete-byte transitions. Ignores tail transitions and 256-pixel run splits for the lower bound, PALETTE wins equal-size ties; rejects before output and uses actual compact::encode otherwise. No production encoder, wire, dependency, lockfile or public runtime change.
RED Linux PID1746839 exit101 on unimplemented test-only fast path; log benchmarks/compact-packed-palette-red-linux-20261201.txt. GREEN Linux PID1751891 and Windows PID28020 locked rustfmt/strict Core Clippy/full Core Release exit0; 225 passed/0 failed/30 ignored (24.68s Linux and5.43s Windows unit tests), zero doctests. Four new regular tests: positive eligibility and atomic fallback, exact-size tie, 12 tile lengths x7 color counts x5 patterns x3 seeds x8 budgets (10080 cases), full frame comparison with actual public delta/keyframe API and budget failure. Functional build Linux limited Cargo jobs to2 after confirming a separate active ReFlow process; no changes to other projects. Performance run started after Cargo/rustc/FFmpeg absent. Windows initially busy, gates completed when idle. Logs benchmarks/compact-packed-palette-core-linux-20261201.txt and benchmarks/compact-packed-palette-core-windows-20261201.txt. Release binary SHA256 Linux23b1115a803110f0480550198e9f841bf665f7185088f6f61011db8eb9b531f4; Windows21e9171bff156e6868c83ecea2cece72facc38a11de69c19153b2a2b87a23f80.
Explicit compact_packed_palette_runtime_matrix: Linux PID1753197 exit0 55.08s, RSS48912KiB, CPU54.67s user/0.38s system, load start9.15/9.54/8.70 end9.23/9.50/8.74; Windows PID2556 exit0 13.09s/wall13.10s. Both each5971968000 repeated exact pixel comparisons, every arm payload compared to actual public encode_delta bytes. Shared frozen frame traversal with tile-encoder callback, actual current local apply_delta common to all arms, 16 frames x3 trials x3 layouts AAAA/AABB/BBAA x5 scenarios, separate extra warmed walk timing outside codec; not integrated candidate production runtime and not cold-validation timing. Separate first generated frame eligibility identical across OS: DenseVariedPalette2026/2040, DensePalette2040/2040, DenseRuns0/2040, HighCardinality0/96, Mixed60/180 nonuniform changed tiles. Raw logs benchmarks/compact-packed-palette-matrix-linux-20261201.txt and benchmarks/compact-packed-palette-matrix-windows-20261201.txt.
Mean pair of arm medians, B relative A signed encoder total changes AABB/BBAA: Linux DenseVariedPalette +35.26%/+39.98%, DensePalette +73.56%/+68.12%, DenseRuns +0.05%/+0.09%, HighCardinality +3.68%/-2.50%, Mixed +1.74%/-1.35%; Windows DenseVariedPalette +6.76%/+9.49%, DensePalette +60.04%/+48.82%, DenseRuns -4.27%/-1.89%, HighCardinality -12.25%/-0.93%, Mixed -3.56%/+6.74%. Same-reference AAAA encoder variation Linux -4.27%/+3.09%/-2.21%/+8.18%/+2.43%, Windows -2.21%/-3.92%/-3.39%/-9.38%/-9.15% in that scene order. Linux apply times heavily order-sensitive even identical references (DensePalette AAAA +53.41%); no causal attribution of combined codec to packing alone. Combined codec AABB/BBAA DenseVariedPalette Linux+46.25%/+1.25%, Windows+5.53%/+9.45%; DensePalette Linux+62.73%/+6.59%, Windows+42.72%/+32.18%. Linux DenseVariedPalette deadlines A85/96 B6/96 and A86/96 B55/96; DensePalette A90/96 B0/96 and A93/96 B45/96. Windows palette arms all within deadline; one DenseRuns BBAA candidate miss. Separate warmed validation median per16 DenseVariedPalette Linux0.698/0.679ms, Windows0.266/0.255ms AABB/BBAA; DensePalette Linux0.687/0.694ms Windows0.253/0.268ms. Not a causal claim about validation cost under real traffic.
Ruling: reject this packed direct-path promotion; smaller scratch is not evidence of higher throughput. Retain test-only source and all evidence. The existing staged classifier and binary packer remain the runtime reference. Next isolate staged 32-pixel classification, word packing and run selection separately; investigate a grouped/vectorizable classifier with exact byte ordering rather than repeating scalar per-eight lane fusion. Use same-caller, balanced position controls and per-phase measurement, no relaxed deadline or OS special casing. Row Colors remains held, no fresh endurance (previous Linux338 misses) or clean published-runtime-only build. No new capture/network/control/presentation tests. Coordinator self-review, no independent subagent available.


## Fixed-group RGB classifier qualification (2026-12-01)
Base ee8aeb6a57caec2c1559a1f7deb4b7b7abf58172. Both qualification worktrees preserve held Row Colors source/test blobs 292fcda038d0156359f1d76aee23ce823e65c276, cf1c2f6583d45aae6d4b99b2382707bdf84e7367, 24b2737ef59b6383c4d061776ec8719b4f295f15 and unchanged compact.rs b7dcc574e5a0818824dbfb23ea45e1db5f0adde7. New test-only compact_grouped_qualification.rs blob 6e119298adf18c0a9e57841173f26c9ff5fb1b5c, module declaration in compact_staged_qualification.rs blob d6391c4668deef80779331d702c5faf97252dcf4. Alternatives fixed full 32-pixel array groups and compile-time single-channel comparison selected only when two colors share both other channels. Both preserve identical speculative failed-group indices, accepted prefix, partial tails, color order and resumed generic fallback. Existing binary writer and selection retained through shared test-only encoder. No production source or wire change.
RED Linux PID1756639 exit101, expected prefix assertion n=1 failed on unimplemented candidate. GREEN Linux PID1757256 and Windows PID19704 locked fmt, strict Core Clippy and full Core Release exit0; 227 passed/0 failed/31 ignored, unit tests24.03s Linux/5.66s Windows, zero doctests. New tests cover every length1..1024 across four pair geometries and valid/late-third cases; 24576 candidate prefix/index comparisons, plus 690 tile variants x8 budgets x4 encoder arms (22080 comparisons) against actual public tile encoder, including exact decoded pixels. Windows PowerShell formatted native compilation stderr in log, but cargo exit0 and Rust strict Clippy exit0 confirmed. Normalized logs benchmarks/compact-grouped-classifier-core-windows-20261201.txt, benchmarks/compact-grouped-classifier-core-linux-20261201.txt, benchmarks/compact-grouped-classifier-red-linux-20261201.txt. Exact Release binaries SHA256 Windows a8097d127502fd66d19c703547100408b947ed088dc0503380dc6822a878900c; Linux ebec794d89c1729ee930b29049ce47e584a38051d13f6205d442f17fe65c4a66.
Explicit compact_grouped_classifier_balanced_ab Windows PID26728 exit0 test2.30s/wall2.309s; Linux PID1758379 exit0 test6.41s/RSS3696KiB/user6.38s/sys0.01s, load start8.55/8.53/8.50 end8.35/8.49/8.49. Rotating four arms A/A/B/C (actual reference prefix twice, fixed groups B, channel-specialized C) for classifier and shared encoder; 4096 tiles per trial, four trials, each arm occupies each position; six paired classifier corpora, eleven shared encoder corpora. Each OS394244096 repeated accepted-pixel indices and365798400 repeated output bytes checked, exact. Not full-frame or actual integrated candidate measurements. Raw logs benchmarks/compact-grouped-classifier-windows-20261201.txt and benchmarks/compact-grouped-classifier-linux-20261201.txt.
Fixed groups classifier change vs mean of reference medians (red/green/blue/all channels/alternating/late third): Windows -10.45/-7.11/-10.12/-9.84/-9.83/-9.81%; Linux -20.36/-22.45/-22.04/-22.66/-22.11/-21.72%. Shared tile encoder B change same order: Windows -0.92/-1.42/-1.63/-1.76/-7.88/+0.38%; Linux -12.53/-12.69/-11.60/-12.96/-18.76/-4.62%. Single-channel C classifier Windows +77..80% for varied single-channel pairs, +67.95% alternating, +78.35% late-third, Linux +4..6.31%; C encoder single-channel Windows +54.63..66.65%, late third+24.89%; Linux +5.31..6.17%, late third+1.25%. Multi-channel C falls back B, not independent specialization. B control encoder Windows varied3/+0.23%,16/-0.21%,17/+3.49%,runs4/-0.24%,mixed257/-2.39%; Linux +6.12%,+1.31%,+0.19%,-2.11%,-2.83%. Preserve Linux 3-color increase and Windows reference/reference variations up to5.19% on paired encoder corpus. Shared encoder uses different builder wrappers, so do not causally attribute all timings to classifier alone.
Isolated phase timings per4096 complete two-color tiles: green Windows classify A1.9195ms B1.783ms, existing writer0.171ms, run counting0.879ms; Linux A7.5825 B5.880, writer0.628, runs2.587. Alternating Windows writer0.161/runs0.129; Linux0.591/0.530. Separate warmed phase measurements are descriptive, cannot be summed into actual pipeline or used as proof of compiler SIMD. Late-third corpus has no complete two-color tiles; writer/run measurements there are loop overhead only.
Ruling: hold fixed-group classifier as a test-only candidate for actual integrated comparison, reject single-channel specialization. Next qualify minimal fixed-group runtime change against exact frozen classifier and same-caller control, use full-HD generated DenseVariedPalette/DensePalette and 3/16/17-color controls before endurance. Investigate existing run counting separately (reuse fully classified indices only if exact selection and budget/tie semantics remain identical); keep writer and fallback unchanged. No new endurance, production promotion, capture/network/control tests or clean published-runtime-only build. Row Colors remains held, historical Linux338 deadline misses. Coordinator self-review; no independent reviewer/subagents available.


## Integrated fixed-group classifier qualification (2026-12-01)
Base ff8945d3e4689560f7d822d4cc57e1a7d91dcae6. Retain existing held Row Colors source/test blobs 292fcda038d0156359f1d76aee23ce823e65c276, cf1c2f6583d45aae6d4b99b2382707bdf84e7367, 24b2737ef59b6383c4d061776ec8719b4f295f15. New incremental held candidate changes only classify_two_color_prefix in compact.rs (fixed 32-element arrays, equivalent partial tail and failed-group behavior), adds test-only frozen reference module and frame harness. Exact local blobs compact.rs 006437fd53d1dc174199471fb028e566b303475f, compact_fixed_reference.rs 679f7f6c5004087ccede376d930cd1ca9ba95b70, packed_palette_qualification.rs 8a29686517281ea567ff877fd5af7ccd70d6140d, fixed_runtime_qualification.rs ba786f89b591f7a08894ee046680e60328f0c932. No wire, selection, budget, writer, dependencies, or lockfile change. Frozen A uses pre-change classifier/build/encoder with common unchanged helpers and callback frame traversal; B actual candidate tile encode through same traversal; C actual encode_delta API. All use same actual Row Colors apply_delta; distinct reused buffers per arm; every position occupied equally per four frames. AAAA all frozen reference, AABC actual comparison. Prior grouped RED evidence retained; new integration equivalence tests not claimed as fresh RED/GREEN. Initial Windows strict Clippy caught needless_range_loop in benchmark position counter, corrected without suppression.
Windows PID12512 locked fmt, strict Core Clippy and full Core Release exit0, 229 passed/0 failed/32 ignored, unit6.20s, zero doctests; Linux PID1767113 same gates exit0, 229 passed/0 failed/32 ignored, unit27.25s, zero doctests. Functional Linux build limited jobs2 with separately identified ReFlow Cargo activity; benchmark starts after cargo/rustc/ffmpeg absent. All lengths1..1024, four pair geometries, three late-color cases compared against frozen prefix and speculative indices; full frame delta/keyframe and exact budget boundaries checked for eight workloads. Raw logs benchmarks/compact-fixed-runtime-core-windows-20261201.txt and benchmarks/compact-fixed-runtime-core-linux-20261201.txt. Exact Release binaries SHA256 Windows a9271cbad2855c73c41cdffcd0367ff202d43e3cbbd55b5a76aff99995a68f22; Linux db306034e95b24d77f8044961cd4c72ca7a0e2728dd89164f610b4e131ba273f.
Explicit compact_fixed_groups_runtime_matrix: Windows PID32428 exit0 10.36s/wall10.371s; Linux PID1768860 exit0 43.13s RSS57628KiB CPU42.88s user/0.24s system, load start7.95/8.00/8.06 end8.00/7.97/8.04. Same binary repeats Windows PID31512 exit0 11.38s/wall11.390s; Linux PID1770079 exit0 43.06s RSS57624KiB CPU42.76s user/0.28s system, load start6.65/7.62/7.92 end7.28/7.68/7.92. Each of four runs4578508800 repeated exact pixel comparisons, per-frame identical payload bytes, total18314035200 repeated pixels. Five Full HD scenes, 540p full-grid 3/16-color controls and 96-tile sparse17-color RAW control,16 frames x3 trials x2 layouts. Raw normalized benchmarks/compact-fixed-runtime-matrix-windows-20261201.txt, benchmarks/compact-fixed-runtime-matrix-linux-20261201.txt, benchmarks/compact-fixed-runtime-repeat-windows-20261201.txt, benchmarks/compact-fixed-runtime-repeat-linux-20261201.txt.
AABC signed encode change B/C vs mean frozen arm medians, first/repeat: DenseVariedPalette Windows -6.99/-8.37% and -3.26/-4.83%; Linux -9.32/-8.70% and -12.50/-10.97%. DensePalette Windows -8.34/-6.21% and -9.09/-10.24%; Linux -12.22/-13.53% and -15.81/-16.14%. C controls3/16/17 colors Windows first -2.67/+1.49/+0.84%, repeat +3.29/-1.82/+0.37%; Linux first -8.26/+0.64/-5.51%, repeat +1.19/+1.46/-4.36%. C DenseRuns encode Windows -2.69/-1.71%, Linux -0.32/+4.83%; Mixed Windows -1.25/+1.40%, Linux -2.05/-0.02%; HighCardinality Windows -4.32/+3.02%, Linux +0.44/-3.17%. Small controls remain variable.
Combined codec C DenseVariedPalette Windows -6.99/-5.36%, Linux -4.88/-5.07%; DensePalette Windows -4.82/-8.66%, Linux -4.80/-6.64%. All Windows timed arms within deadline. Linux DenseVariedPalette A81/96 B46/48 C46/48 first; A74/96 B46/48 C46/48 repeat. DensePalette A89/96 B47/48 C47/48 first; A14/96 B39/48 C9/48 repeat. Linux same actual decoder produces large persistent apply-time differences even in AAAA: arm2 vs mean arms0/1 DenseVariedPalette -66.94/-65.80%, DensePalette -67.32/-69.82%, DenseRuns -57.87/-53.99% first/repeat. In AABC DensePalette B apply -67.36/-68.69%, C +3.58/+0.52%, while encoder improvements in both B and C are consistent. C DenseRuns combined codec +8.43/+9.72% Linux; no causal attribution to classifier from apply timing. Rotating position alone does not balance buffer identity. Need common-buffer or buffer-crossover control, assert state/bytes/pixels, randomize or rotate allocation assignment and position independently; inspect benign local buffer alignment and cache effects before concluding.
Archive benchmarks/compact-fixed-runtime-candidate-20261201.patch.gz, raw17162B SHA256 74767c3432921c739fab953b98a5c6cd4a49efc71f3a092eae9915a3a9d0fbf8, gzip4769B SHA256 8035f36ff97000df7f40b6e145a8169aab46ca214e1bd88cd4920b0c5e81f746; forward temporary index at base reproduced all four exact source blobs; reverse check against local candidate passed. Incremental patch independent of previously archived Row Colors patch; both remain held locally, do not apply to dirty candidate trees. Publish evidence/docs/patch only. Ruling: prefer fixed-group encoder candidate for next qualification, not promoted. Repeat balanced buffer-crossover, then investigate run count from classified indices with unchanged tie/budget/splitting semantics, qualify separate changes; new endurance only when controls justify. No new endurance, clean published-runtime-only build, real capture/network/control/presentation tests or production claim. Coordinator review only, no independent agents available.


## Buffer crossover and capped palette-index run counting (2026-12-01)
Base d92be28e050ecee4ca06f55d24aede7fcdac573f. Both qualification worktrees retained held Row Colors blobs 292fcda038d0156359f1d76aee23ce823e65c276, cf1c2f6583d45aae6d4b99b2382707bdf84e7367, 24b2737ef59b6383c4d061776ec8719b4f295f15, and fixed-group candidate compact.rs 006437fd53d1dc174199471fb028e566b303475f, compact_fixed_reference.rs 679f7f6c5004087ccede376d930cd1ca9ba95b70, packed_palette_qualification.rs 8a29686517281ea567ff877fd5af7ccd70d6140d. Fixed runtime harness extends its previous archived version only by a module declaration; new fixed_runtime_qualification.rs blob 8d5fec5983b890bd556c2600e504fe62058f494a and fixed_buffer_crossover.rs blob 178c8aa1775adfb960fb0fc7c603f2ce53ca2d89. Every cycle of16 frames assigns all64 arm/slot/position combinations exactly once, all four distinct reused buffers advance identical delta history on each frame, byte and pixel equality checked; arm timings and slot timings logged separately along with local page offsets (not absolute addresses). AAAA controls and AABC actual candidate comparison retained. Initial Linux Clippy rejected two indexed loops; corrected iterator-based position counters, no suppression.
Independent test-only index run-count module compact_index_runs_qualification.rs blob 3857bf4f9411c99f7ce04699c430d13bef10664b, declaration in compact_staged_qualification.rs blob 705412e92305b9b48b75023612a965d4e7127ac3. Shared tile encoder keeps probe, short-runs, palette construction, writer and RAW/RUNS emission unchanged. A/A RGB count, B exact scalar capped index count, C binary adjacent-index XOR/popcount lower bound over complete eight-index blocks, conservative omission of final partial blocks and forced run splits; scalar exact fallback if threshold not proved. No palette uses existing RGB count. Strictly smaller representation and budget cutoffs preserved, mandatory256-pixel splits preserved, no change to production code or wire. Functional coverage: all lengths1..1024 x9 color/run patterns x8 size/budget pairs x2 candidate counters (147456 comparisons), ten generated128-tile corpora x11 budgets x4 encoder arms (56320 exact mode/byte comparisons, decoded pixel verification); crossover joint balance across8 trial offsets and smoke with three full/sparse workloads. New experiments were written then validated, not claimed as a RED/GREEN cycle.
Linux PID1784102 locked fmt, strict Core Clippy and full Core Release exit0; 233 passed/0 failed/34 ignored, 29.77s unit tests, zero doctests. Windows PID9372 same gates exit0; 233 passed/0 failed/34 ignored, 6.76s unit tests, zero doctests. Limited build jobs2 on both after identifying concurrent unrelated project process trees; no interference with them. Exact Release test binaries SHA256 Linux181754f0f19a686e4527c0cefce978836f77659bd82f30da97e3666a51b43a87, Windows2fdd10d1d63eef303f1c64bb6659fed73532fbba7519545c6031ea06f8830ef0. Normalized reports benchmarks/compact-crossover-index-core-linux-20261201.txt and benchmarks/compact-crossover-index-core-windows-20261201.txt. Both new explicit benchmarks deferred because concurrent Cargo/rustc activity remained; Windows preflight PID32520 returned BUSY. Do not claim speedup from either counter or diagnosis of buffer effect; functional crossover only, no fresh timed matrix or endurance.
Superseding fixed-group candidate plus crossover archive benchmarks/compact-fixed-runtime-crossover-candidate-20261201.patch.gz, raw23533B SHA256 fb01685865c9919dec7a3ac1bd404bd1b0690fcda2e0d8fefc5e3c30265792db, gzip5745B SHA256 289afa109da80c825b3984cf7096884e61522f03091530dbff7f54920d559ae8. Forward temporary index at exact base reproduced all five blobs; reverse check against local candidate passed. Original fixed-group and Row Colors archives retained. Publish independent index experiments, logs, docs and compressed candidate only; all runtime candidates held locally. Do not apply patches to dirty candidate trees. Next run exact verified binaries with compact_index_run_count_balanced_ab and compact_fixed_buffer_crossover_matrix --ignored --nocapture --test-threads=1 when no competing compilers; record count/encoder and slot/arm medians, exact bytes and deadlines; if strong slot effect persists investigate common-buffer control. Only then consider a minimal separately qualified counter integration. New endurance, clean published-runtime-only build and real capture/network/control/presentation tests not performed. Coordinator self-review, no independent subagents available.


## Completed crossover and index-count timings (2026-12-01)
Supersedes the pending performance status in the preceding section. After synchronization at 657ca813f0b10019a799f46ef321c047c7ef1eac, both environments had no competing Cargo/rustc/FFmpeg at each benchmark start; exact previously qualified binaries were verified, no Rust changes or rebuild. Windows PID16360 count2.19s/wall2.200s, crossover10.79s/wall10.798s, both exit0. Linux PID1787106 count6.42s/RSS4224KiB/user6.42s, load5.88/6.75/7.38 ->6.05/6.77/7.39; crossover42.10s/RSS48768KiB/user41.18s/sys0.89s, load6.05/6.77/7.39 ->6.21/6.71/7.34; both exit0. No claim that all other CPU activity was absent.
Index run-count explicit A/A/B/C balanced experiment (A RGB, B scalar indices, C binary lower bound with scalar fallback), each OS655360 exact capped counts and574059520 exact repeated output bytes across10 corpora. Varied two-color count median ms per4096 A/B/C Windows0.246/0.672/0.055, Linux2.1105/1.796/0.277. C count -77.64%/-86.88%, shared total tile encoder -20.14%/-21.33% (Windows/Linux); scalar B Windows count+173.17%, encoder+8.16%, Linux count-14.90%, encoder-2.13%. Alternating2 C count -72.52%/-67.57%, total -3.53%/-3.53%. C shared encoder for varied3/16/17/257 colors, runs4, mixed257, late3/16 Windows -0.49/-0.33/-0.38/+1.01/+0.43/-1.59/+0.28/-8.50%; Linux -0.97/-0.77/+1.10/-0.01/-1.20/+0.22/-3.53/-5.59%. Windows varied3 isolated count C+90.92%, reference-reference noise -18.31%, despite negligible total encoder difference; retain negative evidence. Raw benchmarks/compact-index-run-count-windows-20261201.txt and benchmarks/compact-index-run-count-linux-20261201.txt. Test-only microbench, not integrated binary count runtime or Full HD improvement. Next isolate binary-only fast rejection (complete two-color palettes, bounded cutoff, preserve RGB count for other cases and uncertain long-run fallback) before any candidate integration; do not promote scalar generally.
Full-frame crossover exact byte/pixel parity, each OS4578508800 repeated pixel comparisons. Linux identical-reference AAAA arm2 apply vs mean arms0/1 DenseVariedPalette +0.79%, DensePalette -0.29%, DenseRuns +4.31%, compared with historical large arm2 advantages under fixed allocation. Yet slot2 remains fast: DenseVariedPalette AAAA slot medians apply ms per16 130.172/127.667/44.352/130.689, DensePalette 139.959/149.269/45.617/144.731. Effect follows buffer-pair identity after crossing arm and position; exact underlying cause not established (page offsets are descriptive, not proof of alignment causality; record and canvas are still paired). AABC C apply Linux DenseVariedPalette +1.31%, DensePalette -0.13%, DenseRuns -4.67%; C encoder -12.99%/-12.89%/-0.74%, total codec -6.66%/-5.21%/-1.36%. Windows C encoder -5.03%/-8.86%/+1.76%, total -4.27%/-7.44%/+2.35% respectively. Linux DenseVariedPalette deadlines A81/96 B46/48 C45/48, DensePalette A95/96 B48/48 C46/48, DenseRuns A93/96 B48/48 C48/48. Windows all within codec deadline. C encode controls3/16/17 Windows -1.12/+0.32/+2.74%; Linux +0.21/-0.23/+3.67%; do not hide regressions. Raw benchmarks/compact-fixed-buffer-crossover-windows-20261201.txt and benchmarks/compact-fixed-buffer-crossover-linux-20261201.txt.
Ruling: crossover removes large systematic implementation-arm advantage in the measured decoder while exposing buffer-pair-dependent cost; no proven hardware root cause. Fixed-group encoder gains confirmed under crossed assignment. Binary count is promising independent tile-only candidate; next qualify limited binary-only selection optimization with public local generated codec, separately compare common-buffer and independently crossed record/canvas identities, then endurance of held candidates before promotion. No production changes, fresh endurance or independent reviewers.
