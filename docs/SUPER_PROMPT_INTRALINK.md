# SUPER PROMPT INTRALINK — CANONICAL CONTINUATION
Updated 2026-11-30. Continue the existing Rust project; do not restart.

## Mission and authority
Build a universal secure P2P KVM for Windows/Linux first, Android when
available, eventually macOS/iOS where supported. Aim for sustained adaptive
1080p60, low latency, fidelity, asynchronous multi-channel reconstruction,
selective recovery and up to eight independently authorized devices.
Measure rather than assume throughput, frame age, CPU/GPU/RSS and loss.

Repository https://github.com/willerxar-cmyk/IntraLink
Branch qualification/tile-recycle-20261130. Latest qualified code:
f7f1c232511fa25cb1fe1f5351d9a82d1507c0a1, tree
be0f5ffb35a3670e2524bddfbc01c87c0ec936f5. A documentation commit may follow.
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
f7f1c23 test-only: 20 independently serialized terminal cases in both roles
(clean and recovered), 12 new since cc97670. Wrong sequence, partial terminal
envelope, trailing byte, missing FIN and wholly silent control. Every case
confirms 1200 valid ordered records. Recovered cases: actual STOP9, retirement
oldest8 before12, four exact repairs65570B, 1189 primary refills, peak credit4.
No successful terminal completion, no invalid terminal feedback byte accepted
by raw sender, workers joined, authority/copies released. Peer kept alive for
silence. This verifies existing behavior; no runtime defect fix/RED-GREEN claim.
51 adversarial scenarios in eight Rust tests per OS; not extra test counts.
Windows PID8844 4/4 targeted (161.98s), PID20524 57/57 remaining (99.67s).
Linux PID1156911 4/4 targeted (222.90s), PID1165570 57/57 remaining (157.29s).
Disjoint filters, exact identical source: 61/61 V15 per OS, 122 instances.
Both platforms fmt, strict transport clippy all-targets wan-v15-fixture,
no-default check, Release fixture all exit0. No runtime, ALPN, dependency,
Cargo.lock or default-feature change. Staged patch SHA256 identical:
fb934d48a518179b15a8bb392d4af3839ae591ab830cc63f944837fff0e7bf79.
Release SHA256 unchanged Windows
d1e89cec7e42f21bc0cc2fffb7832af489a0f631e97f71d01abf15535a66fb53;
Linux 224c59c3df835b4491d0ad54e8ec17e17ef2ddf00bd15c650ade54e60470c59b.
Positive STOP loopback 101/601/1195 Windows 4323/4268/2856ms, Linux
10394/8296/9089ms, each 1200 records, 65570B repair, refills 1097/597/3.
These are local fixture durations, not WAN latency. Raw logs and report:
benchmarks/wan-v15-recovered-terminal-raw-20261130.txt;
benchmarks/wan-v15-recovered-terminal-report-20261130.txt.
Earlier ordinary cc97670 workspace: Windows PID21908 exit0 356 passed/8 ignored;
Linux PID1140833 exit0 364 passed/15 ignored. No failures; not rerun at new
test-only source. CI 46485452300 completed failure (14 success; macOS workspace/resource-monitor cancelled). New exact code CI
46488513418 in progress (4 success, 12 incomplete at observation). Query jobs; do not assume green. Earlier a4b8a89/fef3952
runs 46476259712/46479962857: 15 success, macOS media-core cancelled, overall
failure, cause unresolved.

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
1. Sender-side malformed opening/echo/secondary binding/FIN; independently
   serialized control, data and retirement replay between already admitted
   live connections with same pins and distinct exporter context. Verify no
   invalid publication/ACK, no new repair after terminal, no leaked credit,
   copies or workers; healthy connection remains usable. Add bounded,
   reproducible extent/mask/epoch/order/parser/property coverage. Do not
   manufacture vectors with tested encoders. If defect found, show RED then
   GREEN and regression; do not alter runtime merely to add coverage.
2. Multipath: separate identity/auth from route admission. Use existing
   striped_fixture.rs, stripe_adaptive.rs, stripe_path_metrics.rs and
   native_peer.rs as grounded references. New experimental independent
   connection/path profile, distinct authenticated bindings, global credit
   authority, bounded reorder, adaptive selection, selective failover;
   fail closed, no replay/overlap. Measure actual memory incl QUIC/OS/headers/
   allocator/RSS on both OS, not just logical credits.
3. Physical environment prior inventory: i9 only Wi-Fi up 408 Mbps link,
   ProLiant only eno3 carrier/default, Xeon only Ethernet up 100 Mbps.
   No second verified independent physical uplink; no network changes to
   manufacture one. Test logical separate connections transparently if
   necessary; actual physical multipath requires measured distinct routes,
   owner-approved isolated route failure, simultaneous use and reconstruction.
   Never describe two streams or same-uplink connections as physical multipath.
4. Three-device WAN cohort with compatible same-source fixture hashes,
   independent concurrent sessions, isolation and local stop. Verify Xeon
   artifact and concurrent jobs without touching unrelated projects. Then
   qualify up to eight devices. Public Iroh relay bootstrap allowed only for
   generated fixture with ephemeral IDs; operator sees metadata. Owner-
   controlled trusted rendezvous is a production gate. No silent relay fallback.

## P0 media and P1 product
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
- cargo +1.96.0 test --locked -p intralink-transport --features wan-v15-fixture async_striped_independent_terminal -- --nocapture --test-threads=1
- cargo +1.96.0 test --locked -p intralink-transport --features wan-v15-fixture recovery_v15 -- --nocapture --test-threads=1 --skip async_striped_independent_terminal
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
