# Reproducible validation from a Rust-equipped machine

The source archive does not contain a fabricated Cargo.lock or build artifacts. Install the official Rust stable toolchain with Cargo, rustfmt and Clippy on a development machine. Resolve the first dependency graph, review it and commit Cargo.lock. Existing optional native desktop/VA-API prerequisites are documented in [DESKTOP.md](DESKTOP.md) and [HARDWARE.md](HARDWARE.md). Review dependencies before executing. No remote operation or privileged service is started by the validation runner.

From the extracted repository root:

```sh
rustc --edition=2024 -D warnings tools/validate.rs -o intralink-validate.exe
./intralink-validate.exe --resolve --resources
```

The executable extension works on Unix and Windows; PowerShell may also use `.\intralink-validate.exe`. For Windows/Linux add `--desktop` after installing native build requirements. Add `--vaapi` on Linux only with libva development dependencies. Omit `--resolve` after committing the reviewed Cargo.lock. The runner does not automatically install dependencies, alter rustfmt configuration or overwrite an existing lockfile. Cargo may fetch dependencies required by its normal operations.

The runner checks compiler and Cargo versions, compiles and executes the actual registry-independent Rust test harness, checks formatting, resolves only a missing lockfile when explicitly allowed, checks locked dependency metadata, runs workspace Clippy with `-D warnings`, tests and release builds. Requested optional feature gates run independently. No stale test executable is run if compilation fails. A failure in formatting or Clippy does not hide subsequent diagnostics. Any failed or blocked gate returns a nonzero exit. Preserve terminal output for review; redirect it to a local log if desired.

Once local automated checks succeed, execute the security, native consent, direct-network, GPU, cancellation, throughput and platform tests in [VALIDATION.md](VALIDATION.md). The runner does not establish device compatibility, audit cryptography, test real capture or prove a GPU encoder works. Hosted CI is defined, not executed by this source archive.

When multiple supported feature flags are requested, the runner also checks them together. CI adds combined Windows desktop/resource and Linux desktop/resource/VA-API builds, tests and Clippy gates. The individual feature gates remain in place to isolate failures. No CI run or lockfile resolution was performed here.

### Isolate build outputs on a shared development machine

PowerShell: set `$env:CARGO_TARGET_DIR = Join-Path (Get-Location) "target"` before running Cargo or the validation runner. This avoids waiting on another project using a globally configured target directory. The v0.19 Windows validation was limited to an isolated workspace containing `intralink-core` and the actual overview renderer used by the portable harness. Its dependency resolution cannot substitute for the complete workspace lockfile.


### Mandatory independent software media gate (2026-11-26)

Run the Windows/Linux `desktop-preview,resource-monitor` build, Clippy with `-D warnings` and workspace tests without `nvenc-preview`; inspect `cargo tree --locked -p intralink --no-default-features --features desktop-preview,resource-monitor -e normal` to ensure no mini-cuda or mini-nvcodec dependencies. On Windows execute the actual generated-window `desktop-media-check --height 1080 --samples 60 --codec compact` and lower-resolution alternative with the CPU-only codec executable. The native OS capture path may still use platform graphics APIs; no NVIDIA codec runtime is required. Preserve a separately named portable Release artifact, and validate optional accelerated builds separately. The dependency-free media harness now includes the H.264 protocol and portable quality policy modules; the local overview banner uses a standard-library error instead of a registry dependency, preserving actual source coverage.


### Adaptive geometry (v10)
Include `adaptive` and `presentation` in the dependency-free media harness and execute both CPU-only and optional NVIDIA-feature workspace suites. Run strict Clippy for CPU, WGC and NVENC feature combinations. Check the independent `wgc-preview,resource-monitor` dependency graph for absence of mini-cuda/mini-nvcodec before native generated-window diagnostics. Preserve the actual v8/v9 tests. v10 tests must cover resolution transitions, full-keyframe reset, old immutable snapshot lifetime, malformed initial/transition records, raw invalid peer geometry before ACK, wrong identity and incompatible ALPN. Keep physical multi-device sustained performance as a separate gate. See [ADAPTIVE-MEDIA.md](ADAPTIVE-MEDIA.md).


### Negotiation and retargeting validation

The mandatory independent harness includes capabilities mask and deterministic intersection tests. Run authenticated v11 loopback and adversarial handshake tests, CPU and NVIDIA-feature workspace suites, strict CPU/WGC/NVENC Clippy, and locked WGC Release without CUDA dependencies. On Windows, run `desktop-retarget-check`, `desktop-geometry-check`, and `desktop-static-check --height 1080 --gpu-scale`. Preserve native output transition, capture identity, teardown and strict readback geometry checks. Physical remote sessions remain separate.


### Bounded v12 validation

Run the portable harness and locked CPU/NVENC workspace tests with strict CPU/WGC/NVENC Clippy. Include exact profile intersections, hostile limit/selection cases, per-slot override and CLI tests, and three independently paired loopback hosts using different negotiated resolution/FPS ceilings. Validate WGC Release without NVIDIA dependencies and retain existing protocol/security regressions. Physical sessions are a separate gate.


### Runtime capability gate

Run calibration pure-policy and generated-codec tests, actual CLI validation, independent CPU/NVENC workspace suites and strict CPU/WGC/NVENC Clippy. Build locked independent WGC Release; run `desktop-profile-check --slots 1`, `--slots 3`, `--slots 8`, and `--hardware`. Record actual timings, observed recommended ceilings, per-adapter configuration and conversion outcomes separately. No timing-sensitive unit test assertions; physical streaming remains separate. Concurrent calibration additionally requires complete worker/sample counts, real mixed-resolution decode tests, malformed warm-up cancellation without a rendezvous hang, and 1/3/8-worker Release measurements.


### Host calibration gate

Qualify the pure selection policy (manual ceilings, duplicate/invalid measurements, CPU-only candidate), actual dense encoding/decoding, cancellation and explicit CLI opt-in. Run strict Clippy, portable and NVIDIA feature suites, locked WGC Release without NVIDIA dependencies, `desktop-profile-check --host` and owned-window retarget/geometry regression. Record actual candidate results and selected profile; do not imply physical monitor/network qualification.


### JPEG optimization gate

Run the standalone media harness, locked workspace CPU/NVENC tests, independent no-default-features scalar app tests, and strict CPU/WGC/NVENC/scalar Clippy. Verify identical baseline 4:4:4 sampling and quantization tables and bounded decoded error at qualities 35/75/90. Check partial-record rejection, buffer reuse, lossless budget subset and smallest-representation invariants. Build independent scalar and SIMD WGC Releases; run `desktop-profile-check --encoder` on each, then the SIMD Host calibration and native retarget diagnostic. Preserve existing artifacts and record separate encoder-only and local full-pipeline measurements. No sustained network claim.


### Parallel JPEG gate

Run the standalone harness, strict CPU/WGC/NVENC parallel and independent scalar Clippy, full parallel CPU and NVENC workspace tests, and scalar app tests. Verify exact serial/parallel decoded pixels at every supported tier and three qualities, bounded strip-buffer reuse, generated-header validation and atomic oversize rejection. Build locked WGC SIMD parallel Release; execute encoder comparison and stage profiling, Host calibration and native retarget diagnostics. No change to network ordering or claims of sustained physical FPS.


### Ordered Host pipeline gate

Validate FIFO pending requests, shared credit reservation and record budget, initial-frame and priority constraints, authenticated QUIC ordering and saturated credit, unauthorized identity, local two-frame lane and exact delta base, cancellation/join and CLI restrictions. Run locked CPU/NVENC parallel workspace and scalar app suites, four strict Clippy configurations, standalone harness, WGC portable Release and owned-window native pipeline, retarget and geometry checks. No physical network or sustained FPS claim. See [ORDERED-PIPELINE.md](ORDERED-PIPELINE.md).


### Visual fidelity gate

Run generated visual scene/marker, deliberate RGB swap/local block corruption/lossless mismatch, real software codec and CLI conflict tests. Qualify strict CPU/WGC/NVENC/scalar builds and locked portable WGC Release. Run `desktop-profile-check --visual` (full-canvas reference comparison) and separately `--pipeline` (calm scene performance), with no high-entropy visible pattern. Regress native retarget/geometry checks. Record actual decoded pixel counts and errors; do not compare old dense and new calm FPS directly. See [VISUAL-FIDELITY.md](VISUAL-FIDELITY.md).


### Capture-start grant gate

Test early, duplicate, canceled and missing capture-start reports, actual delayed start driving the next absolute deadline, one pending local grant, independent FPS cap, FIFO ordering and saturated credit. Qualify locked CPU/NVENC workspaces, independent scalar application, strict four Clippy configurations, portable WGC Release. Compare preserved baseline and new calm-scene runs, new ABBA stage traces and separate full-pixel visual/retarget/geometry diagnostics. See [CAPTURE-GRANTS.md](CAPTURE-GRANTS.md).


### WGC capture timing and lock experiment gate

Retain every capture-start grant gate. Add `desktop-profile-check --capture-lock` to run the controlled same-pipeline ABBA lock-policy comparison and separate full-pixel regression of the experimental policy. Verify the command is explicit and conflicts with other diagnostic selectors, timing counts agree with actual attempts/readbacks, and disjoint timing intervals fit inside their enclosing stage. Native `Map` timings include synchronization; no isolated GPU execution claim. Do not adopt the experimental wait automatically. See [WGC-CAPTURE-TIMING.md](WGC-CAPTURE-TIMING.md).


### Bounded staged readback experiment (2026-11-27)

Run the full previous gate, including capture-lock, plus `desktop-profile-check --staged-readback`. The native geometry check now exercises staged exact RGBA, pending overwrite/reset rejection, duplicate completion, staging reuse and fresh readback after dropping a pending copy. The comparison uses four 180-record runs and separate staged full-pixel visual validation. Record nonblocking Map polling and interpoll delay separately. Keep the Host synchronous until experimental behavior is separately qualified. See [STAGED-READBACK.md](STAGED-READBACK.md).

## Input preview build gates

The opt-in Windows input-preview crate must pass strict Clippy and actual workspace tests including input-preview,wgc-preview,jpeg-parallel,resource-monitor. Standalone core tests include input protocol/state/layout; actual QUIC tests cover independently authenticated three/eight hosts, release ordering, wrong peer, malformed sequence, rejection and disconnect release plan. Native scan mapping unit tests construct INPUT values without injecting into the developer desktop. Preserve CPU, NVIDIA, WGC and scalar gates; check that the portable input Release dependency graph contains neither mini-cuda nor mini-nvcodec. Run input --help, input host --help and input workspace --help on the exact Release binary. Physical input acceptance is not inferred from these tests. Preserve native video regressions and benchmark logs.


### Input motion queue gate

Run `cargo test --locked -p intralink-transport input -- --nocapture` in addition to affected workspace and strict Clippy gates. Require exact retained input order, no drag/chord coalescing, bounded saturation, expiry, canceled receive, actual QUIC acceptance cancellation and the three/eight-host regression. Local ACK timing is not physical input-to-display latency. Do not benchmark during concurrent builds. See INPUT-QUEUE.md.


### Preview 3 final native gate (2026-11-27)

The preserved Windows x64 binary (SHA-256 `6a655a71b34b514c81f610f25a80ee5edd63f3141ef8175023b9313ffa233dc0`, 15,633,408 bytes) passed all six native gates without concurrent Rust builds at the gate boundaries. PID 20060 exit 0, diagnostic time 34.00 s. Evidence: `benchmarks/input-motion-queue-native-final-20261127.txt`. Pipeline, visual, capture-lock, staged-readback, retarget (30 samples) and geometry all exited 0. Four visual checks compared 491,443,200 pixels in 237 changed frames; maximum channel MAE 1.1696, maximum block MAE 5.2227, zero large-error fraction. Generated owned test window and authenticated local QUIC only. Ordinary serial changed FPS 40.31/44.77, overlap 44.09/43.06; bounded lock 47.63/49.94 versus ordinary 41.56/45.57; staged 46.43/45.84 versus blocking 47.48/49.35. No reproducible promotion evidence, no sustained physical 1080p60 or physical KVM qualification. Prior automated results are unchanged; no rebuild. Preserve blocked attempts and earlier releases. Windows unsigned private-LAN development pre-release is eligible for publication after archive and remote checks.

Next: Windows/Linux/Android release matrix. Use BASE (Controller) and CLIENT (Host) as simple user-facing roles; preserve durable vault identity and explicit independent grants, and do not enable global hooks or unattended control. Linux X11 native desktop build remains unqualified; Android application is absent. Qualify physical two-device KVM before global edges. No simultaneous Hybrid multiplexing yet. Only one Desktop Commander machine was available. Maintain the portable software video path and existing timer/adaptive-media gates.

### Portable candidate CI checkpoint (2026-11-27)

Preview 3 Windows publication verified at https://github.com/willerxar-cmyk/IntraLink/releases/tag/v0.22.0-preview.3 (tag source 6f6ae57; five remote asset digests matched the local manifest and files). Previous hosted CI run 45999798075 used Rust 1.100.0 and failed strict Clippy on the new chunks_exact_to_as_chunks lint; the Linux desktop link also failed with missing -lgbm. Local qualification used rustc/Clippy 1.96.0. Pin CI to the verified 1.96.0 toolchain and add libgbm-dev to the two Linux desktop dependency gates. Keep warnings denied; adaptation to newer Rust/Clippy is still open and must be tested rather than suppressed. Restrict automatic push CI to main to avoid duplicate tag-triggered builds; PR and manual dispatch stay available.

Manual Portable desktop candidates workflow uses independent Windows x64 (WGC/input) and Linux x86_64 (desktop-preview) jobs. Each checks locked portable dependency graph, strict Clippy, tests, release, actual CLI version, per-platform Cargo notice inventory, package integrity and SHA-256. Linux also checks dynamic library resolution. No automatic public release, native capture or physical KVM assertion from hosted CI. The Windows packager was exercised against the existing qualified binary and notice archive; YAML parsed locally. Linux packaging and dependency inventory require actual hosted execution. Android SDK/NDK are installed on Windows, but no Android application source exists and signing has not been qualified. Ubuntu 24.04 WSL lacks Rust and pkg-config; local sudo is blocked by Desktop Commander policy. No local privilege changes or other-project builds interrupted. Keep Windows preview.3 assets unchanged.

Next: inspect candidate workflow outcomes, resolve any actual Linux build or notice failures, test Linux X11 and Wayland on real authorized devices; implement genuine Android Kotlin integration backed by Rust, and persistent graphical BASE/CLIENT onboarding without granting reciprocal permissions. Existing profile save deliberately rejects role replacement; design explicit authenticated role migration preserving identity, compatible grants, replay receipts and invitation revocation before permitting changes. The current release still has CLI-only setup.

### Desktop onboarding and Linux candidate checkpoint (2026-11-27)

Previous main CI run 46020301355 passed. Portable run 46020325529: Windows candidate complete; Linux strict lint, tests, native Release, actual CLI version and ldd all passed. Linux packaging failed only on missing cookie-factory-0.3.3 notice; fixed exact upstream tree traversal for LICENSES and REUSE metadata, repository subdirectory provenance and cross-host Cargo metadata. Local cross-host Linux dependency inventory succeeded with 375 packages and 672 notice files (not native-host inventory). drm-fourcc 2.2.0 original crate/commit lacks a separate MIT file; preserve original manifest and README and the exact later upstream MIT permission blob with explicit independent-review marker. Do not claim original copyright was present. Final native Linux package must use native Linux build-host inventory; preserve build-only CI artifacts before packaging.

Desktop onboarding implements BASE/CLIENT chooser for desktop-preview and interactive terminal-only fallback; named identity stored inside encrypted vault. Explicit authenticated role migration preserves identity, name, compatible grants and replay receipts, revokes incompatible grants and cancels pending invites; no automatic authority. Old readers may reject changed vaults; no downgrade. CLI and in-memory render tests passed. Standalone vault 13/13 passed; first strict Clippy caught three style diagnostics, fixed with no suppressions. Retry PID 20644 exit 0 (285.25 s): portable strict Clippy, workspace 248 tests, CLI-only strict Clippy and 11 tests, locked Release, fmt all passed. Cargo.lock unchanged for this desktop checkpoint. Logs benchmarks/onboarding-validation-20261127.txt and onboarding-validation-retry-20261127.txt. Preserved Windows binary dist/intralink-windows-x64-onboarding-portable-preview.exe, 15,684,096 bytes, SHA256 d36ec2be1c3ee02f2d3e12dac2bdb947a843017ef024837138102d10d602885f. Exact setup/set-role/rename-device help passed. Native video regression not yet run; concurrent external Rust builds detected (2 cargo, 15 rustc). Do not publish this candidate until six native video gates pass and preserve old preview.3. Physical KVM and interactive role chooser qualification pending. See ONBOARDING.md.

### Preview.4 desktop native and packaging checkpoint (2026-11-27)

Windows source checkpoint 3b62c17 (unchanged desktop code and lockfile at build time). Preserved onboarding executable SHA256 d36ec2be1c3ee02f2d3e12dac2bdb947a843017ef024837138102d10d602885f, 15,684,096 bytes. Native gate PID 14376 exited 0, 35.31 s diagnostics; pipeline, visual, capture-lock, staged-readback, retarget (30/30) and geometry passed. Evidence benchmarks/onboarding-native-20261127.txt. Four full-pixel comparisons: 236 frames / 489,369,600 pixels; max channel MAE 1.1551, max block MAE 5.2227, no channel-error fraction above the defined large-error threshold. Local generated-window authenticated loopback only. Ordinary serial changed FPS 31.62/43.68, overlap 44.33/44.96; bounded lock 45.44/47.42 versus ordinary 42.06/44.98; staged 46.94/44.48 versus blocking 49.16/48.69. No sustained 1080p60 proof or policy promotion. Prior 248 workspace tests, 13 vault tests, 11 CLI-only tests and strict Clippy remain valid.

Linux CI job 140591810705 of run 46024361648 passed strict lint, tests, native release, CLI version, ldd, native-host license inventory, archive creation and integrity. Downloaded artifact dist/preview4-linux-ci-46024361648/intralink-0.22.0-linux-x64-3b62c172e502-candidate.tar.gz, 7,898,745 bytes, SHA256 b930ed269cbc3b33f2c7a9f85a8052c27cf5dddc41450f71c326812e024b1db7. All 687 archive entries checked against internal manifest; binary 18,947,136 bytes, SHA256 075261f0c04d10391088d010cd64ddb2f31be9f655760a8a539102c25c8c23ad. Inventory 374 dependencies / 670 original notice and supporting files. Preserve provenance-review markers for drm-fourcc 2.2.0 and enum-assoc 1.4.2; no independent compliance certification. Physical capture/input and Wayland are not qualified; Linux has no KVM input adapter.

Preview.4 desktop public packaging may use these exact qualified binaries, with the final documentation/source archive and updated manifest. Source tags must exclude unvalidated local Android changes. Keep preview.3 assets and tags intact. Windows chooser rendering/CLI/vault tests passed, but actual interactive setup and physical KVM remain unqualified. No new video-path change. Next: finish Android local setup packaging, strict target lint, license inventory and physical runtime validation, then implement permissioned Linux input adapters and device dashboard. Android signed release remains conditional on authorized signing and actual qualification.

### Preview.4 publication and Android local onboarding checkpoint (2026-11-27)

Public preview.4 Windows/Linux release verified at https://github.com/willerxar-cmyk/IntraLink/releases/tag/v0.22.0-preview.4 (tag commit 07302ef, native desktop source 3b62c17). Six uploaded assets and remote digests verified; Windows portable ZIP SHA256 b32ca36122c7407dd51a4cbb1e4e1119d7bc5b4e0311cdd064226f21d50e77b4; Linux TAR.GZ SHA256 3e5e9cb40cacc7bc22150ce2c23c8d0b9bf9a8dd2433fb243bc633bc333557a9. Final packages carry updated docs and notices. Keep all releases immutable; Android source not in the desktop tag.

Android module apps/android and crates/intralink-android use Kotlin + real shared Rust vault JNI. BASE/CLIENT selection, peripheral detection/recommendation, named persistent identity, unlock, explicit role migration and rename. Local only: no network permission or remote session. App-private encrypted vault, bounded passphrase handling, FLAG_SECURE, explicit backup/transfer exclusions, resource-based UI strings, safe window insets and native vector icon. Optional existing-keystore signing through four INTRALINK_ANDROID_* environment variables; no release key created or used. Cargo.lock only adds the internal Android bridge package, using existing jni 0.21.1; no existing registry version changed.

Initial native ARM64/x86_64 builds succeeded (android-native-onboarding-20261127.txt); Kotlin primitive-array conversion failure fixed (android-gradle-onboarding-20261127.txt). Debug/Release Kotlin, APK Debug, unsigned APK Release and unsigned AAB Release passed (android-gradle-onboarding-retry-20261127.txt). Hardened UI/backup plus actual JNI instrumentation APK built (android-onboarding-hardening-20261127.txt). Strict target Clippy and Release both ABIs exit 0, PID 24944 (167.14 s), android-strict-native-20261127.txt. Final Gradle + validator PID 24400 exit 0, android-final-candidate-20261127.txt: both packaged ABI ELFs and generated-library JNI exports, 16 KiB LOAD alignment, archive integrity, zipalign, actual package/version, no Android permissions, debug/test signatures passed. Release APK/AAB unsigned; lint retains one unsuppressed AndroidGradlePluginVersion advisory (9.3.1 pinned). Original notice provenance review remains open. ARM64 263 native dependencies / 476 notice files; x86_64 264 / 478; JVM exact two Maven artifacts, Kotlin stdlib 2.2.10 and annotations 13.0 (annotations provenance review marker). No connected Android device/AVD/system image found; JNI instrumentation compiles, has not run. No APK/AAB public distribution. Candidate directory dist/android-onboarding-candidate-20261127; SHA256SUMS.txt verified.

- intralink-android-onboarding-debug.apk: 2518901 bytes, SHA256 57a64a9beda286d0fdf48072432706bad06b7b948ed39f1f3f57ff312999e401.
- intralink-android-onboarding-instrumentation.apk: 13894 bytes, SHA256 919a9551613f14ea6eb50f350496013933f1eef2325a0bc1f3c64e17610950c6.
- intralink-android-onboarding-release-unsigned.aab: 2276254 bytes, SHA256 3a5e34af91dd9ef852dc0015fbc704479884af81c76ec047ca979b0adbebb610.
- intralink-android-onboarding-release-unsigned.apk: 2309441 bytes, SHA256 9f04f33bed777bcf3c12c115d239d40b10cbd4a1cd91a0c1bd68b1532586e934.

Next: execute real Android instrumentation and first-run UI on a consented device/emulator; configure an authorized distribution key and resolve the Gradle advisory and license review before public Android release. Implement explicit Android pairing and shared QUIC transport, independent capability sessions and dashboard; then MediaProjection/MediaCodec and permissioned input. Implement Linux X11 input source/sink with visible consent and fail-closed release, then Wayland via compositor portals. Qualify two real machines before physical monitor edges and expand to eight; preserve CPU video path and existing adaptive/timing gates. See ANDROID.md, ONBOARDING.md and INPUT-SHARING.md.

### Android manual pairing and foreground diagnostic implementation (2026-11-27)

Source extends Android preview.5 (versionCode 220005). New portable session.rs implements strict JSON requests (4096 bytes), explicit canonical peer public identity, encrypted directional grants, private numeric IPv4 routes only, local revoke, and existing intralink/probe/1 authenticated direct QUIC. BASE uses the saved outbound route; CLIENT binds its explicitly supplied private address/port and accepts one pinned BASE. No DNS route, public relay, discovery, background listener, automatic reconnect, screen or input authority. Fresh local UI approval and passphrase per diagnostic. Process-wide unique reservation before queuing the worker, stale-ID isolation, cancellation before claim/bind and cooperative cancellation during accept/exchange, explicit endpoint close and vault lock held until completion. Android Activity pause stops active/reserved diagnostic and locks on return; Stop remains available during the worker. One-time process-lifetime Iroh application JNI context installed through the documented API. Manifest requests only INTERNET and ACCESS_NETWORK_STATE. New UI saved-peer dashboard, full ID review, manual pairing and revocation.

Host gate PID 9780 exit 0 (81.12 s): strict Clippy and 3/3 actual Rust tests including encrypted persistent pairing and invalid routes/role checks, reservation isolation, real authenticated loopback QUIC and cancellation of an actual listener. Evidence benchmarks/android-pair-probe-host-20261127.txt. Kotlin and instrumentation compilation PID 23364 exit 0 (12.11 s), benchmarks/android-pair-probe-kotlin-20261127.txt; instrumentation additionally exercises pair/revoke and canceled reservation through JNI but not run on device. Native build/strict Clippy PID 1572 in progress at this source checkpoint; do not confuse host loopback with actual Android networking. New native notice archives dist/android-pairing-arm64-notices-20261127.zip and android-pairing-x86_64-notices-20261127.zip passed CRC; same package/version/license graphs as prior candidate (263 ARM64 / 264 x86_64). Gradle release runtime artifacts and POM hashes match prior exact two-package JVM archive. Cargo.lock changes only the internal Android bridge dependency list. Android validator now checks both generated and packaged JNI exports and exact two APK permissions. Existing signed/unsigned artifacts remain preserved; no release signed or published.

Hosted Android workflow 46027401383 previously failed before SDK install (sdkmanager missing, exit 127). Add pinned android-actions/setup-android v3 commit 9fc6c4e9069bf8d3d10b2204b1fb8f6ef7065407 and explicit host test step. CI correction not yet verified remotely. Next complete native ABI gates and new APK/AAB/test/lint/manifest verification, then run physical authorized diagnostic in both directions with Android/desktop, including cancellation and wrong peer. Maintain previous preview.4 desktop release unchanged. Linux X11/Wayland input adapter, signed offline invitation UI, media/input capabilities and simultaneous multi-device manager remain open. See ANDROID.md and SECURITY.md.

### Android CI provisioning and UI lint correction

Hosted run 46029179375 reached the pinned setup-android action and installed command-line tools, but failed on its obsolete default additional package 'tools' (sdkmanager exit 1); set action input packages: platform-tools, while retaining explicit SDK 36/build-tools 36.0.0/NDK 28.2.13676358 installation. This is an infrastructure failure, not a Rust/Android application failure. Android lint found a new SetTextI18n warning on the default port; fixed by using an explicit nontranslatable decimal protocol resource. Lint retry PID 25464 passed (5.51 s), only existing AndroidGradlePluginVersion advisory remains unsuppressed. Preserve lint initial/retry logs. No change to the native transport or its host test results.

### Android preview.5 local candidate qualified for build/package (2026-11-27)

Native gate PID 1572 exit 0 (394.11 s): strict target Clippy and Release for both Android ABIs passed. Native libraries 9,686,504 bytes ARM64 and 11,018,424 bytes x86_64 with the actual QUIC transport. Evidence benchmarks/android-pair-probe-native-20261127.txt. Final Gradle and validator PID 6000 exit 0 (54.31 s), benchmarks/android-pair-probe-final-20261127.txt: APK Debug, instrumentation APK, unsigned Release APK/AAB, lint and runtime inventory all passed. Both generated and packaged JNI export sets exactly 10 methods, ELF architecture and 16 KiB segment/ZIP alignment checked, exact package org.intralink.android version 0.22.0-preview.5 (220005), only INTERNET and ACCESS_NETWORK_STATE permissions in main APKs. Debug/instrumentation signatures verified; release unsigned. One unsuppressed Gradle version advisory remains. Prior 3/3 host tests valid. Native and JVM license graphs unchanged and notices retained (independent provenance review still open). Candidate directory dist/android-pairing-candidate-20261127; all 10 file digests verified; older onboarding candidate preserved.

Source commits 9d32f31 and eff679b are on origin/main. Corrected hosted Android CI run 46029423784 queued at last observation; no remote pass claim. No Android device connected; physical JNI/network/cancellation/UI acceptance not performed. No signed Android public release, no video/keyboard capabilities, no new desktop source changes; published Windows/Linux preview.4 remains latest public release. Do not overwrite previous release assets. Next qualify actual Android diagnostics in both directions, then implement Linux consented input adapter and independent Android media/input capability sessions, signed offline invitations and full workspace dashboard.

- intralink-android-pairing-debug.apk: 21597815 bytes; SHA256 8f1c732b7e659bdeeffbeff544ade603e5f15b92682f4c1ebbff291c39c6d89d.
- intralink-android-pairing-instrumentation.apk: 15508 bytes; SHA256 161fb07c395901bc63cfe900e08fd7ef0f1fadf7290d9a9344f5268fddc079db.
- intralink-android-pairing-release-unsigned.aab: 9638291 bytes; SHA256 6361a8577f78e8e4d13caa1ae8abc43fe0b7d140e8734e3a1199749ae38f9ad6.
- intralink-android-pairing-release-unsigned.apk: 21380501 bytes; SHA256 900de33ba98428136a4ce8d753d8eb9e74cf943f9d531dee94373856671ab025.

### Linux native X11 receiving-host source checkpoint (2026-11-27)

Added opt-in input-x11-preview with new workspace crate intralink-input-x11 (safe XCB 1.7.1 already locked, features randr/xkb/xtest; no new external registry version). Native sink uses physical XKB names, checked XTEST 2.2 requests, RandR 1.5 single-monitor geometry, exact standard pointer mapping, ordered input state, locally held key/button down rejection, owned release with original X11 codes and nonmodifiers before modifiers. Red managed local stop window must be fully visible before listening; click/key in window, close/unmap/obscure, mapping/geometry changes or request failure stop the session. Explicit local X11 login and private IPv4, local terminal approval and independently pinned inbound grant; no background listener, privilege escalation, global capture, XWayland, SSH, public route, multi-monitor or guessed keycode fallback. X11 compatibility guards are not an OS security boundary; cleanup best effort on crash/server failure/local concurrent input. Linux CLIENT only; Windows BASE focused pad remains. Shared input_host.rs/input_command.rs extract existing host approval/transport/cleanup with separate Windows and Linux native boundary. No change to input wire format or video code.

Cross Clippy Linux x86_64 initial PID 29764 found three generated API/import errors, fixed; retry PID 30052 exit 0. Final cross Clippy after release-order improvements exit 0. Windows app strict Clippy exit 0 and 67 existing tests (58 unit + 9 CLI) passed, PID 32704 (143.53 s). New explicit/noninteractive CLI test passed separately, PID 30480 exit 0; final cross Clippy and CLI log benchmarks/linux-x11-final-cross-and-cli-20261127.txt. Preserve initial/retry cross logs and shared Windows test log. Cross check compiles adapter/test source for Linux, not native link/runtime qualification. No physical input injection performed on Windows. WSL lacks Rust, cargo and Xvfb; native hosted qualification is separate.

Manual linux-x11-candidate.yml runs strict native adapter lint/tests, ignored actual XTEST input/release/stop test only in a dedicated authenticated Xvfb display, CPU-only receiving CLI lint/tests, combined portable desktop+input-x11 feature strict lint/tests/Release/help/ldd, exact native-host Cargo inventory and TAR.GZ candidate packaging. Existing portable workflow defaults unchanged; tools accept explicit --x11-input-preview; old release tags/assets untouched. Workspace CI installs Linux XCB development libraries. No hosted X11 gate pass or public release claim yet. Android CI 46029423784 last observed SDK provisioning and host tests passed; target native build underway. Next inspect isolated Xvfb/native CI results, fix real failures, then qualify two physical Linux/Windows devices with visible stop and varied layouts before promoting. Linux BASE native focused input and Wayland compositor portal support, Android physical/MediaProjection/MediaCodec/input, capability multiplexing and physical edges remain open.

### Linux BASE source and hosted Android candidate checkpoint (2026-11-27)

Android hosted run 46029423784 completed SUCCESS for eff679b90bf37a1419daf51dbd245303acf375c8. SDK provisioning, host tests, both ABI strict native builds, Gradle APK/AAB/test, notices and validator all passed. Downloaded exact artifact into dist/android-pairing-ci-46029423784 (hosted archive digest cd349351be52770e9bcafd01834605ad3766b6a2788e116b50dad8d45ec246fd); verified all 10 SHA256 entries and ZIP/APK/AAB CRC. Candidate JSON explicitly reports debug/test signed, release unsigned, one Gradle advisory, no physical runtime qualification. Preserve local Windows-built Android candidate separately; hosted AAB size differs, not a reproducibility claim. No new Android binary source changes or public release.

Linux initial run 46031196903: native strict adapter Clippy and ordinary tests passed, actual receiving Xvfb test failed with X11 BadAtom (ChangeProperty, bad_value 0). XCB atoms_struct defaults only_if_exists=true; now explicitly create required WM_PROTOCOLS/WM_DELETE_WINDOW/_NET_WM_STATE/_NET_WM_STATE_ABOVE atoms on isolated and real servers. Added native focused XCB Linux BASE (source.rs), input_x11_ui.rs, and extracted common input_slots.rs from Windows. Both Linux host and manual workspace enabled by existing opt-in input-x11-preview; no external dependency or wire changes. XKB physical position reverse mapping and per-client detectable auto-repeat, exact window-scoped ordered input events (fast press/release retained), local reserved F1-F8 select on release, F12 local and Escape close. Neutral held-state check, one active focus, old-release/new-activate ACK and post-ACK check, latched focus/leave/visibility/resize interruption, bounded event poll, pipelined local focus/pointer/map queries. Managed startup waits for visibility before opening transport. No global hooks/grabs/root input subscription or automated physical desktop injection. No Linux spatial zones, Wayland or physical edges yet. Source native Xvfb test added; both ignored native tests run only on the dedicated isolated authenticated Xvfb server. Initial native source cross-Clippy error unused import fixed; final target cross-Clippy passed (benchmarks/linux-x11-base-cross-20261127.txt). Windows strict Clippy and 68 tests (58 unit + 10 CLI) passed after shared worker extraction, PID 21280 exit 0, 32.88 s (benchmarks/linux-x11-base-windows-20261127.txt). This is cross-source and Windows host evidence, not Linux runtime qualification. Corrected native CI pending; do not promote a release until actual native gates and candidate archive verification. No physical Android or Linux/Windows pair connected. See INPUT-SHARING.md.

### X11 native regression correction (2026-11-27)

Hosted run 46032192257 passed native lint and ordinary tests, but the two isolated Xvfb tests failed: receiving adapter reported stop window/display changed; source did not observe the F1 selection. The prior BadAtom error did not recur. Preserve these failures. This change compares physical names, complete core keysyms, modifier and pointer maps when a keyboard/mapping notification arrives, rather than treating every identical notification as a topology change. A real mapping change, RandR topology event or local stop still closes the session. Added non-sensitive stop reason labels and record-specific context in the native test, explicit test-only root focus in the disposable Xvfb host, and receiver-side round-trip fences after checked requests from the test driver. No assertions removed and no real desktop injection. Linux target strict Clippy passed (PID 5532 exit 0). Root cause of the remaining Xvfb failures is not fully proven; new CI is required to confirm the correction.

### X11 receiving runtime passed; source branch correction

Hosted run 46033111814: native receiving Xvfb test passed (movement, key and button state, deactivation release, unmapped stop). Native source failed before F1 selection, closed=true. Inspection revealed that the previous automated source edit did not match the formatted match branch; its MappingNotify/Xkb handler still unconditionally closed the pad. Replace that exact branch, batch mapping notifications and compare the complete snapshot before returning events. Add specific generic stop reasons, recognize only WM_PROTOCOLS/WM_DELETE_WINDOW close messages, verify reverse F1 mapping and retain all existing Xvfb assertions. Final target Clippy PID 27544 passed. New hosted validation is still required; no claim of source native success yet.

### Android preview.6 local MediaProjection/AVC diagnostic checkpoint (2026-11-27)

Added non-exported CaptureActivity with generated motion fixture, fresh Android system consent, notification permission/visible Stop and focus/pause cancellation. Non-exported non-sticky CaptureService declares mediaProjection type and enters foreground before obtaining the token; one token/one VirtualDisplay. EncoderDiagnostic owns MediaCodec, input Surface, VirtualDisplay and MediaProjection callback on a single HandlerThread; bounded 15 s capture duration and setup deadline checked between native calls. Stops on local/system request, content resize/visibility change or codec failure. No reading, storing or networking captured output; only counts and timing. Main vault UI remains FLAG_SECURE. CaptureProfiles uses advertised AVC Surface encoder capabilities, portrait/landscape alignment, 1080/720/540 envelopes and configured 60/30/24 fps; hardware preferred, software allowed; not sustained FPS proof. Local diagnostic only, not remote media or control. API 26-32 compatibility keeps narrow Kotlin deprecation annotations on legacy framework consent-result/request and Parcelable accessor paths, not a Lint suppression. No new external registry/JVM dependency. Android version 0.22.0-preview.6, versionCode 220006.

Local Kotlin/Lint PID 1572 exit 0 (24.12 s). Final Gradle Debug/Release/Instrumentation/APK/AAB/runtime graph PID 24452 exit 0 (11.39 s). Actual compiled Kotlin host JVM tests PID 2368 passed 6 geometry and 8 lifecycle checks; included in CI. Instrumentation additionally compiles lease/profile assertions but not run. Final package validator PID 25008 exit 0: exact 10 JNI exports in both generated/packaged ABIs, unchanged native binary hashes ARM64 9131050ff720127ca3a97b1a05589697c52c83929a55d9db65a15a9afa9bc7f4 and x86_64 bbf4293ddeafb20000890f2f945e89233ecd9ee8ab7f0c8d5ee11a4fb2c97149, 16 KiB ELF/ZIP alignment, exact package/version, non-exported capture Activity/service and service type 0x20, exact five permissions (INTERNET, ACCESS_NETWORK_STATE, FOREGROUND_SERVICE, FOREGROUND_SERVICE_MEDIA_PROJECTION, POST_NOTIFICATIONS), debug/test signatures valid, release APK/AAB unsigned. Lint only previous unsuppressed AndroidGradlePluginVersion advisory. PID 30732 verified all ten candidate file digests and same exact registry package/version/license sets (263/264), same Maven artifact/POM hashes; old notice archives valid for unchanged graphs, independent provenance review still open. Evidence benchmarks/android-capture-kotlin-20261127.txt, android-capture-package-20261127.txt, android-capture-final-validation-20261127.txt.

Candidate directory dist/android-capture-candidate-20261127; retain prior preview.5 local and hosted candidates. No connected Android device/AVD; actual OS projection, codec output, stop/rotation/visibility/resource cleanup and cross-device network runtime not exercised. New hosted Android CI is to be dispatched for this source. Existing public desktop preview.4 unchanged. Linux native receiving test passed in 46033111814; source still failed because previous automated edit left unconditional mapping closure in source.rs. Commit 3f01ac0 replaces exact branch and passes target Clippy; corrected run 46033717616 queued at last observation. No physical KVM or release promotion claim.

- intralink-android-capture-debug.apk: 21616463 bytes; SHA256 8ffa9b953a700e9c71b0ff8ee070bcde9f1e786a3ab050ec196d7546db430ae9.
- intralink-android-capture-instrumentation.apk: 16729 bytes; SHA256 18ee543f02634f4b80467f8227303b65b756708c96c9aa7b9fb07cdc8fb1e332.
- intralink-android-capture-release-unsigned.aab: 9656665 bytes; SHA256 935a899dcf324bf885f2555de02e6d03f33a4ca3fc7299e1239a07668a561b1a.
- intralink-android-capture-release-unsigned.apk: 21415541 bytes; SHA256 a3defec86f03b7c6c516d433052db66d11b3b11a66b55b76a9c88595baf4d072.

## Independent desktop candidate verifier (2026-11-27)

`python -B tools/verify_desktop_candidate.py PATH --platform linux --revision FULL_SHA --x11-input-preview` verifies the downloaded archive and sibling SHA256SUMS.txt without extraction/execution. Omit X11 for the old portable Linux candidates; select windows for ZIP. Verify all archive entries, exact source revision and Git documentation blobs (Windows newline normalization only), native target/feature graph, license markers, executable header/mode and Linux runtime library evidence. This checks integrity/source documentation, not reproducible binary builds or physical KVM. Four isolated policy tests passed; historical Linux candidate 3b62c17 independently verified 686 payload entries (687 including manifest), same archive/binary SHA-256 and 374 packages. Old Windows local packaging-validation-preview3 predates the committed packager and cannot satisfy strict source-doc proof; prior release untouched. Future portable and X11 workflows run independent verification. See benchmarks/candidate-verifier-validation-20261127.txt.

## Android preview.7 build checkpoint (2026-11-27)

Strict native Clippy/Release both ABIs, Gradle Debug/Release/Instrumentation, APK/AAB and compiled Kotlin host policy passed (PID 30956). Initial UI concatenation triggered two SetTextI18n lint diagnostics; corrected with localized format resources and rebuilt (PID 6872 exit 0), no suppression. Final package validator PID 31408 exit 0: 11 exact JNI exports, both packaged/generated native ABI sets and 16 KiB alignment, exact manifest permissions/components, version 220007, signed debug/test and unsigned Release APK/AAB. No registry dependency change; Cargo.lock unchanged; existing native notices preserved, exact previous JVM artifact/POM hashes matched. Only prior AndroidGradlePluginVersion advisory remains. Candidate dist/android-avc-observation-preview7-20261127, manifest verified by validator. Release APK SHA256 47d590b11997353a8931300f9f7f382e2d2bae4c54d25826c02d79312f859afb; AAB b69fa1fd5482cf1fd8d8b73c513c0be7c933faedd0a469616ee735989ec20e73. Not public or physically qualified.

## Android preview.7 exact final emulator and package checkpoint (2026-11-27)

Source c8e407beb6a5593845de09fb348b28c50482bc46. Previous Rust checks 46036114826 SUCCESS at 561fd34. Installed official Android 36 default x86_64 image, WHPX usable, dedicated AVD IntraLink_API36_Test at D:\IntraLink-validation-v020\avd; explicit emulator-5562 only. Preview.6 hosted APK/test instrumentation ran successfully. Native system consent refusal and 15 s local capture: software c2.android.avc.encoder 1080x1920, configured 30 FPS, 373 buffers/15006 ms, 3357725 bytes, no active projection/service after finish.

Preview.7: shared Rust bounded NAL type inspection, exact sliced direct MediaCodec JNI buffer, numeric metadata only, no content retention or network access. 107 core tests, strict Clippy both Android ABIs, Gradle APK/AAB/instrumentation and host JVM policy passed. Fixed two SetTextI18n lint diagnostics with localized format placeholders; previous Gradle version advisory remains. First native AVC capture 690 VCL-containing buffers/15001 ms (46.0/s), 23 IDR, zero partial/unparsed/key mismatch/non-increasing PTS. Initial early Stop check timed out on live UI; changed test to verify actual OS projection/foreground Activity and tap anchored Stop. Exact final APK/test reinstallation and full acceptance PID 27644 exit 0: real JNI onboarding/direct buffer bounds, denial and no projection, actual consented capture, 743 VCL-containing buffers/15006 ms (49.5/s), 6874332 bytes, 25 IDR, 1 config, 0 partial/unparsed/key flag difference/non-increasing PTS; fresh consent and explicit Stop; projection null, services empty. Observed picture-buffer rate exceeds configured rate; not proof of actual decoded/presented FPS, encoder pacing or physical sustained 60 FPS. Preserve initial failure and final evidence at benchmarks/android-emulator-preview7-20261127.txt.

Final candidate dist/android-avc-observation-preview7-final-20261127: exact same binaries as tested local candidate, 10 SHA256 entries, exact Git ANDROID.md and preserved notices independently verified, 11 JNI exports, both ARM64/x86_64 and 16 KiB alignments. VersionCode 220007. Debug APK SHA256 a1912edcf409506773dded0d6406f684fae81be833107a77bcd7a0bd0b83e81f; test APK 1f235963d4d10e0f3d073c8d6a57341147015192dc49b3daf1e37a8c2a949028; unsigned Release APK 47d590b11997353a8931300f9f7f382e2d2bae4c54d25826c02d79312f859afb; unsigned AAB b69fa1fd5482cf1fd8d8b73c513c0be7c933faedd0a469616ee735989ec20e73. No dependency/permission/wire changes. No release signing or public promotion. Preserve earlier Linux and Windows candidates and public preview.4.

Next: measure actual encoder format/CSD/PTS pacing and implement bounded producer epoch/IDR recovery and independent receiver profile negotiation. Use safe isolated CPU-capable decoder for generated local fixtures first, validate color/geometry and actual presentation, then explicitly approved private-LAN media sessions using existing Rust transport. v9 stays restricted to loopback; do not equate NAL-type observation with complete AVC validation. ARM64 physical, system-stop/rotation/background/notification cancellation, real two-device probe/KVM, Wayland, independent license/security review and distribution signature remain open. Reuse dedicated AVD with explicit owner-authorized disposable profile; never automate consent on real/personal devices.

## AVC producer and Android preview.8 checkpoint (2026-11-27)

Previous preview.7 Android workflow 46038397574 and Rust checks 46038368103 both succeeded at c6551b3. Downloaded exact prior hosted candidate to dist/android-avc-observation-ci-46038397574; all ten hashes and Git ANDROID.md matched. Preserve prior releases and candidates.

New Rust two-picture local producer (under 4 MiB pending, 150 ms age, 2 s IDR recovery deadline, 250 ms request interval during recovery) clears unsent references after saturation/loss/GOP expiry; existing strict packetizer only assigns sequence when demanded. Local exact mode policy independently bounds approved encoder/receiver operating points, supports portrait, and does not create a wire exchange or permission. SPS prefix observation supports bounded Baseline/Main/High progressive 8-bit 4:2:0 geometry and POC 0/2, not full bitstream admission. See AVC-PRODUCER.md. Final strict core+transport Clippy and 115 core / 62 transport / 3 multi-host tests passed (PID 33368). Generated native fixture recovery via authenticated QUIC passed. External CPU FFmpeg 8.1.1 known-fixture decode verified all 4 retained frames byte-for-byte against original (12,441,600 YUV bytes), maximum sampled YUV error 1; no integrated or remote decoder claim. CPU diagnostic now has a Linux CI gate.

Android preview.8 versionCode 220008 extends the sole local codec owner JNI observation with actual MediaFormat/CSD SPS prefix and increasing PTS interval measurements. Both ABI strict Clippy and Release, Gradle APK/AAB/Instrumentation, host JVM policy passed (PID 18032). Only previous Gradle version advisory remains; no new dependencies, Cargo.lock or permissions change. JNI real instrumentation (onboarding, AVC buffer, SPS boundary) and dedicated API 36 x86_64 emulator acceptance PID 27924 exit 0. Actual software encoder c2.android.avc.encoder, 1080x1920, 30 configured FPS, 353 VCL-containing buffers / 15007 ms (23.5/s), 3690607 bytes, 12 IDR, 1 config, 0 partial/unparsed/key mismatch/non-increasing PTS. Actual SPS profile_idc 66 / level_idc 41, geometry 1080x1920, CSD mask 384, one format event, MediaFormat color raw 1/2/3. PTS min/max 11476/164739 us, span 14399607 us. Actual denial, consent, natural completion, fresh Stop and resource closure all passed. This confirms why v9 fixed High-profile landscape is not universal; do not force vendor data through it. Not physical or presentation FPS evidence.

Local candidate dist/android-avc-format-preview8-20261127, 12 JNI exports, both ABIs and 16 KiB alignment, 10 manifest entries, exact prior JVM artifact/POM hashes and unchanged registry dependency inputs. Debug APK SHA256 01bffd355e5bd10c3f3646b2939e278e8577daa9c1ed60b86620af3d112f20c9; test APK 85fb5f32c2bee70f140c3dfc487cf99eeceb7495855eb4955e38a4e7d06834d3; unsigned APK d433de6a2ec5bb3f19e0afb1bdf36cf762145249497ca9f8d45877526137c487; unsigned AAB 6ba42388f6e99ab6b7f007e9fc475470a240d1c29c018844c9a1d4c40819918b. See benchmarks/avc-producer-preview8-20261127.txt and avc-cpu-recovery-20261127.json. No release promotion. Preserve preview.4 public release.

Next: integrate bounded AVC producer into actual encoder/decoder session using a separately authorized private-LAN media capability, with real IDR request/response verification, full bounded parameter-set/geometry and color validation, negotiated independent decoder capabilities and a safe isolated CPU-capable runtime decoder. Keep strict v9 loopback-only; no arbitrary native decoding until isolation and negative tests. Physical ARM64, physical KVM, rotation/system Stop/background tests, Wayland, signing and independent provenance/security review remain open. Preserve prior artifacts, work on main, do not repeat already passed unchanged gates.

## AVC negotiation and Android preview.9 checkpoint (2026-11-27)

Shared Rust canonical exact operating-point negotiation implemented in h264_negotiation.rs and avc_negotiation.rs, distinct loopback-only Iroh ALPN, bounded canonical 272-byte offers and 288-byte selection/confirmation, role/pinned identity, local independent ceilings, exact echo and FIN. No media/capture/decoder grant or network frame handler. Final strict Clippy plus 117 core / 66 transport / 3 multi-host tests passed (PID 34416); actual pinned QUIC portrait choice, no common mode, wrong identity/nonloopback and altered/trailing confirmation rejections. See AVC-NEGOTIATION.md.

Android preview.9 versionCode 220009: real sync-frame request on the sole consented MediaCodec owner, after IDR/two P pictures and available output drain, bounded observation within 2 s. Native instrumentation uses hash-pinned generated fixture only, actual software c2.android.avc.decoder, 6 original + 4 recovered frames, exact visible planar YUV hashes for all four (12,441,600 bytes) and sampled error <=12. Asset only in instrumentation APK. Both native ABIs strict Clippy/Release, Gradle Debug/Release/AAB/Instrumentation, JVM policy passed (PID 24516). Exact final native/emulator test PID 32312 exit 0: 399 output buffers / 15012 ms, 26.6 buffers/s, 4272652 bytes, 15 IDRs, SPS 66/41 1080x1920, CSD mask 384, one format change, PTS min/max 11965/158965 us and span 14352338 us, zero partial/unparsed/key mismatches/non-increasing timestamps. Actual accepted sync request then observed IDR after 132 ms with PTS delta 39731 us; temporal observation, not causal proof. Consent denial, natural completion, fresh Stop and resource closure passed. No physical/remote runtime decoder or display presentation claim.

Final candidate dist/android-avc-negotiation-preview9-final-20261127; 12 exact JNI exports, 16 KiB ELF/ZIP alignment, both ABIs, 10 manifest hashes independently verified. Exact tested APK/AAB and preserved notices. Debug APK SHA256 5dbe263c9a8807556b35b0d0e0a3d4aa1b03bc13d81dbe376ae9b3a63af4b64a; instrumentation 53f311cc2f7cb97046b5aa3f05e7b857e3d5f633d971e748e1731764dbe026ad; unsigned Release APK ce4fc777a757bbdf839ba9752623662f34d6301c19602b09ed0200f07b13536d; AAB decb804e66be2af04e125d94d29e7aced966c45e00f30f352cba6d36142f2a60. No new dependencies, permission or Cargo.lock changes. Existing Gradle version advisory and signing unresolved. Evidence benchmarks/avc-negotiation-preview9-20261127.txt.

Prior Rust checks 46041237112 Linux CPU diagnostic failed before FFmpeg installation: Microsoft Ubuntu 26.04 external APT repo HTTP 403, apt exit 100; prior Linux workspace tests and release build passed. Restrict only the optional FFmpeg install to the signed Ubuntu source file, keeping signature checks and actual decoder assertions. New hosted CI must confirm correction. Previous candidate runs 46041256987 (Android), 46041261435 (portable Windows/Linux), 46041266854 (Linux X11) were still running at last observation; do not claim success until checked.

Next: qualified real media-session binding to independently approved peer/mode and local consent, safe decoder containment, receiver presentation, real Android producer queue with actual encoder IDR recovery, independent physical ARM64 and two-device Windows/Linux/Android network acceptance, then release. Keep v9 and negotiation diagnostics loopback-only; do not expose arbitrary native decode. Use exact tested artifacts and preserve previous public preview.4. Continue on main, document and verify source/CI and signatures.

## Physical Android/Windows acceptance (2026-11-27)

Owner-authorized physical TB373FU Android 16/API 36 ARM64, 1840x2944 screen, same private Wi-Fi as Windows. Exact local preview.9 ordinary APK/instrumentation installed (app previously absent); native vault, borrowed AVC/SPS, and c2.android.avc.decoder known generated fixture passed (6 original + 4 recovered, exact 12,441,600 visible YUV bytes). No personal screen or input access, no pm clear or firewall change. Four Windows BASE-initiated actual Android CLIENT probes passed; Android totals 1193,1079,1054,1026 ms, Windows 1295,1186,1150,1132 ms. Reverse Android-initiated probe initially timed out; Windows Wi-Fi network classification Public with firewall enabled, inbound UDP restriction suspected but not proven. No claim of reverse success.

New reproducible test harness: tools/verify_android_lan_probe.py, transport example lan_probe_acceptance, Android LanProbeFixture. Uses fresh in-memory Windows identity and app-private temporary encrypted Android vault, actual JNI manual pairing, registry, revocation and closure. Explicit lan-fixture Cargo feature + Gradle -PintralinkLanFixture=true enables generated Compact v12 media test only; Release variants disabled, separate JNI output, package validator rejects fixture symbol on both ABIs. No actual display capture or native remote decoder. Both native test ABIs strict Clippy and Release, default host strict Clippy, Gradle and fixture export rejection passed. Actual physical Android-to-Windows generated video sessions (Windows initiates) passed twice: 60/60 1920x1080 each, 45276 encoded bytes each, all 124416000 RGB pixels per run matched, totals Android/Windows 3605/3689 ms and 3196/3299 ms. No repeats, no updates missing, stats match and revocation/lease cleanup passed. Synthetic low complexity; not a real screen, typical bitrate or sustained presentation FPS benchmark. Preserved test binaries locally dist/physical-lan-fixture-test-20261127 (NOT-FOR-DISTRIBUTION), then restored exact ordinary preview.9 APK/test without clearing data; no active projection/services. See ANDROID-LAN-ACCEPTANCE.md and benchmarks/physical-android-lan-20261127.txt.

Prior source 8b5a9ae: Android 46041256987, portable Windows/Linux 46041261435, Linux X11 46041266854 all SUCCESS; downloaded respective dist/preview8-* candidates, independent SHA256/source docs verified. Prior Rust check 46041237112 failed only at the reported Linux APT repository issue; corrected Rust check 46042543295 SUCCESS, CPU decoder and evidence upload passed. Android preview.9 46042564499 SUCCESS; downloaded dist/preview9-android-ci-46042564499 and verified all ten hashes/exact Git docs. Public release remains preview.4. No new registry dependency, lockfile or permission change.

Next priority: actual foreground physical Android encoder and MediaProjection consent, not automation of system permission on a personal device; use generated encoder fixture when operator is unavailable. Integrate independently consented runtime screen source and presentation using actual physical LAN path; first qualify safe portable media path, then separately admitted AVC decoder and exact negotiated portrait/vendor formats. Physical ARM64 decoder and diagnostic/data-plane subset are now qualified, not screen/input/Wayland/60FPS or production. Keep test builds out of releases; do not expose v9 or negotiation loopback protocols. ADB address is provided separately by the owner in chat, not committed. Work on main and preserve artifacts.

## Preview.10 portable Android screen-source checkpoint (2026-11-27)

Base dd0de83. Prior Rust CI 46044400421 and Android 46044420011 succeeded, hosted Android artifact downloaded to dist/preview9-physical-ci-46044420011, ten exact hashes and committed docs verified. Preview.10 implements normal Android 12L+ read-only foreground preview with separate local peer review + fresh MediaProjection consent, exact pinned inbound grant, one shared native reservation, bounded v12 Compact/JPEG, aspect-preserving 16:9, ImageReader/direct RGBA and shared Rust canvas, no input or background session. See ANDROID-SCREEN-PREVIEW.md.

Core 120 tests passed, strict Clippy, both Android ABIs native Release and Kotlin compiled. Windows fixture optimized build/strict Clippy passed. Initial SDK environment omission and transient PowerShell safety timeout corrected, no bypass; new PluralsCandidate lint issue fixed with neutral formatted string, final Gradle + JVM gates PID 28488 exit 0, only existing Gradle version advisory. Physical TB373FU final normal preview.10 APK/test installed without clearing data. PID 35072 exit 0: actual JNI, AVC SPS, software decoder, local Surface RGBA/JPEG color and geometry passed. Ordinary runScreen JNI using generated Android Canvas/Surface -> ImageReader -> Rust Compact -> physical Windows v12 QUIC passed 60/60 1920x1080 frames, 45276 bytes, all 124416000 pixels exact, Android/Windows 3331/3431 ms total, matching counters, revocation and lease cleanup. This is the normal source adapter and transport, not an actual MediaProjection token or Windows graphical presentation. Separate physical generated Surface AVC encoder c2.mtk.avc.encoder: 1920x1080 configured 60, 120 submitted, 119 observed pictures / 2016 ms, 36346 bytes, 3 IDRs, zero unparsed or non-increasing PTS, SPS High 100/42, sync observed after 24 ms (temporal observation, not causal proof). No actual display capture or sustained remote 60 FPS claim.

Final candidate dist/android-screen-preview10-20261127, versionCode 220010, 13 exact JNI exports, both ABIs 16 KiB, unchanged five permissions, both capture and screen Activity/Service non-exported and correct mediaProjection type. Exact previous dependency artifact/POM hashes and Cargo.lock unchanged. Ten SHA256 manifest entries; debug APK 1427c9143bada5c7ea066c9d476afcf2b7f41bd43efda95bb9d4c204e23cd9b2, test APK e9a0a163159409a7bc75f2bfdec157e1b77c88f9b647916a1a7b8dc7dd8917e7, unsigned APK dc40c450b9a6c3fa922b36650a8b9b154d6266b4b7a530327df2ddffca1f3b53, unsigned AAB afa37b747b27d86ff47474492eee1cc719cd88a0d3fd6aa67592b1a79928c483. PID 36452 exit 0, physical tablet retains preview.10, no active projection/service. No public release or signing. Evidence benchmarks/android-screen-preview10-20261127.txt.

Next: owner must manually approve actual MediaProjection on physical Android after setting up CLIENT and paired BASE; existing graphical desktop viewer uses --negotiate-profile --codec compact --max-height 1080 --max-fps 60. Qualify actual display pixels/presentation, Stop, focus/pause, system stop, rotation, latency/CPU/memory and long-run throughput, independent decoder/AVC transport and physical KVM/input. Do not automate consent on physical device; use generated Surface test while owner absent. Preserve previous packages/public release and existing security policy. ADB route is owner-provided in chat, not repository.

## Preview.11 physical entire-display navigation (2026-11-27)

Base 434bac2. User explicitly authorized physical tablet navigation and manually accepted actual Android system capture consent for each session. Separate 90-second entire-display scope added, default 15-second preview retained. Foreground service notification/Stop, screen-off/lock watchdog, task removal, resize/system-stop cancellation, no new permission or persisted screen grant, no remote input. Navigation enabled only after authenticated VirtualDisplay attachment. Main normal APK preview.11 installed on TB373FU API36 ARM64; native JNI, software decoder and Surface RGBA/JPEG instrumentation passed. Both native ABIs strict Clippy/Release, Gradle APK/AAB/debug/test/lint, host JVM and Windows example strict Clippy/Release passed. Only prior AGP upgrade advisory; fixture-only SDK target advisory. Unchanged Cargo.lock and exact prior JVM artifact/POM hashes. Candidate dist/android-navigation-preview11-20261127, 10/10 hashes verified, 13 exports and 16 KiB alignment, unsigned release. Prior hosted Rust run 46050275979 SUCCESS.

Actual local generated H.264 1920x1080 60fps 20s clip, MediaPlayer VideoView, offline WebView, real calculator via ADB (not IntraLink remote input). Four owner-consented physical sessions exercised actual real display and Windows graphical output. Initial video phases: 906 frames/21.245s/216010036 bytes; 562/21.439s/168471049; 624/21.539s/181447905; 498/21.417s/142813687. ~23.3-42.6 changed presentations/s; ~53.3-81.3 Mbit/s encoded payload. JPEG fallback dominant during complex motion; native player itself prepared and rendered source. Corrected actual logical landscape 2944x1840 versus unrotated panel size; verified WebView scroll 5903, 5895 and 6657 pixels. Real calculator 12+34=46 confirmed in runs 1-3; video return in runs 2/3, third 665/13.065s=50.9fps, 104009084 bytes, 14 distinct advancing native playback samples. Third measured sample Android PSS 124242 KiB and viewer Windows working set 43372544 bytes; no peak/CPU% or latency claim. See benchmarks/android-navigation-preview11-20261127.txt. First run failed harness Activity return; second expected new player event; third expected old process log prefix despite valid playback after recreation; fourth calculator ADB timing only dispatched 5/7 keys, full 90-second formal completion gate NOT passed. Fixed verifier for Activity return, actual rotated coordinates, playback position and epoch timestamps across process recreation; final batched seven-key ADB command tested separately after stream closed and current result 46 verified. Do not claim final updated entire harness passed. All real app switching/scroll/video playback component observations are distinct from failed full acceptance.

No projection/service or test vault remains; independent test-only fixture uninstalled after preserving exact files dist/navigation-fixture-local-20261127, normal preview.11 remains installed. No user profile clear or external browser/accounts, no recording; notification permission remains owner granted. No firewall changes. Public release remains unchanged. Next: rerun corrected integrated acceptance, separately qualify Stop/rotation/lock, benchmark decoder and producer CPU/bandwidth and implement a separately admitted accelerated AVC network path with safe decoder and portable fallback. Video throughput is variable, not qualified 60 FPS. See ANDROID-NAVIGATION.md. Private ADB address is provided by owner separately, not committed.

## Preview.13 checkpoint (2026-11-27)

Feature de1b952 and lint formatting fix 43419a4 pushed to main. Read benchmarks/android-input-preview13-20261127.txt and KVM-EXPERIENCE.md. Core 128 tests, desktop 58 tests and final 5 targeted input tests passed; strict Clippy and local Windows optimized development executable built. Windows local dist/windows-input-preview13-local-20261127/intralink.exe (not full portable distribution feature matrix). Actual physical Windows -> Android app-only input test PASS 16 records, maximum ACK 108532 us, visible cursor verified in actual app canvas, text, release and revocation verified. Installed ordinary preview.13 exact physical test APK/test archived dist/android-input-preview13-physical-20261127. No active projection/service. No system-wide Android control or simultaneous screen+input. Focused spatial pad with drag rearrangement and 220ms portal, pure rectangular topology tested, not global edge routing; layout not persistent. Card copy/paste still requires independent full identity review and explicit approval. Build/host JVM passed, package validator rejected SetTextI18n. Formatting fix committed, final Gradle rerun PID 34464 blocked by shared build lock at last observation. Do not bypass or stop unrelated builds. Check actual exit, then validate final candidate and reinstall/retest exact hashes; previous exact physical artifacts are local-test-only. CI exact feature commit runs 46059444635/46059790890/46059794616/46059798749 pending at dispatch, recheck status and exact revision; trigger corrected source builds if necessary. Preserve public preview.4. Next priorities: graphical QR/discovery with secure mutual confirmation, session manager and native Android input with explicit OS consent, persistent topology and physical-edge adapters/portal at both ends, safely negotiated H.264, physical cross-platform qualification and releases. Full continuation mission: docs/NEXT-MODEL-PROMPT-KVM.md.

## Preview.13 corrected candidate verification (2026-11-27)

The former Gradle lock cleared without intervention; PID 34464 exit 0. Corrected final Android candidate retained in dist/android-input-preview13-final-20261127, package and host JVM gates passed, all ten SHA256 entries verified. Exact corrected Debug/test APKs installed and physical Windows-to-Android app-canvas test passed 16/16 records, max ACK 42039 us, cursor/text/release/revocation confirmed, projection null and services empty. This is not system-wide or simultaneous screen/input. Release APK/AAB unsigned and existing Gradle version advisory remains. Hosted Windows/Linux and X11 candidates for de1b952 verified and retained; Linux Xvfb is isolated, not physical KVM. Rust CI at cf558d1 passed; corrected Android CI run 46062585650 was dispatched. Full hashes, paths, exact revisions, scope and blockers: [benchmarks/android-input-preview13-final-20261127.txt](../benchmarks/android-input-preview13-final-20261127.txt). Public preview.4 unchanged. Next implement secure graphical pairing, persistent layout and native consented input/portal integration; do not repeat completed unchanged gates.


## Current desktop session coexistence (2026-11-28)

The original exclusive encrypted-profile lock remains mandatory for mutations and legacy/Android commands. Current Windows and Linux desktop commands may hold one shared read-only profile lease per independently approved capability, with exclusive screen/input lane locks. See [SESSION-COEXISTENCE.md](SESSION-COEXISTENCE.md) for exact operation, constraints and scope; this supersedes earlier desktop-only exclusive-session statements. Test evidence: benchmarks/kvm-session-coexistence-20261128.txt. Combined viewer-control UI and physical acceptance remain pending.


## Unified Windows BASE control (2026-11-28)

Current Windows input-preview adds `control-desktop --choose --input-port PORT` for one paired CLIENT, with a single foreground window/unlock and independent screen/input/2 start/stop/arm. See [UNIFIED-CONTROL.md](UNIFIED-CONTROL.md) for exact operating scope, primary monitor confirmation, coordinate mapping, local safety guards and test evidence. Separate CLIENT listeners, physical acceptance, authenticated video-source binding, unified multi-device control and Linux/Android UI remain open.


## Unified Windows CLIENT (2026-11-28)

Current Windows input-preview supports `client-desktop --controller BASE --bind PRIVATE_IPV4:SCREEN_PORT --input-port INPUT_PORT` with one local review/unlock, separate capability approvals and stop-only session dashboard. See [UNIFIED-CLIENT.md](UNIFIED-CLIENT.md) for one-primary-monitor scope, independent worker lifecycle, guards and evidence. This supersedes the earlier separate-CLIENT-command requirement for Windows. The BASE still explicitly verifies the primary because the existing screen protocol has no authenticated monitor binding. Linux/Android, multi-monitor, terminal-free and physical acceptance remain open.


## Authenticated display binding (2026-11-28)

Current Windows unified BASE/CLIENT supports explicit `--bound-display` on both endpoints, requiring v13 bounded video and input/3 with one fresh pinned display assertion. Direct visual control no longer requires manual matching in this mode; independent local approval and explicit ARM INPUT remain mandatory. Previous modes unchanged. See [DISPLAY-BINDING.md](DISPLAY-BINDING.md) for exact wire, trust boundary, safety and evidence; physical acceptance and other platform/multi-device workflows remain open.

## Native screen-only preview.17 gate

Require the pinned QUIC v13 exact-pixel/denied-input regression with
intralink-android/lan-fixture, strict host Clippy and locked Windows and
Linux tests, both Android ABI strict Clippy/Release and Gradle APK/AAB,
instrumentation compilation, lint and host JVM native-display review.
Compare native output hashes to each packaged ABI using the exact NDK strip
transformation; reject stale libraries. Record source parity, actual build
and test exit statuses, candidate manifest and checksums. Host/JVM and
generated QUIC tests are not physical Android MediaProjection or WAN
acceptance. Do not publish an unsigned candidate as production.

## Preview.18 native app-canvas gate

The separate app canvas is exercised by the transport's native_canvas
pinned QUIC regression (valid records, rejected ALPNs and unpinned peer),
Android app_canvas_requires_explicit_route_and_reviewed_peer policy test,
and the native_canvas_cli local-interaction/option isolation process test.
The isolated HTTPS Iroh lab exercises the native canvas with disposable
identities, exact records and direct continuity across a stopped rendezvous.
Run only in the established authorized disposable network namespace, with
temporary CA and no changes to host firewall or trust store. Host tests do
not certify the real Android canvas, system input or a physical WAN.

## Preview.19 app canvas policy and device fixture

Run tools/check_android_capture_host.py after compiling the exact Kotlin
Debug classes. It includes CanvasDeliveryGate and CanvasInputState policy
regressions (exclusive deadline, stale revoke, order, canonical fields,
independent wheel axes, modifiers, held state release and terminal End).
Check compiled InputCanvas$ApprovedTarget.acceptRecord(int,int,int,int,int)
boolean signature against the existing JNI caller. Build the ordinary
instrumentation APK. The optional canvasLifecycle=true argument is an
explicit generated-record real View test without network or vault access;
execute only on a dedicated emulator or authorized test device. Require
CANVAS_LIFECYCLE_PASSED; compile success alone is not runtime acceptance.
Retain exact APK/AAB, native strip hashes and notice verification.

## Preview.20 shared native app transport

New input_native_app_tests exercises exact screen pixels and canvas
events over real same-identity QUIC connections sharing one endpoint,
both close orders, last-attempt admission with a pending sibling,
exact scope registration and rejection of relay-only registration.
The expanded isolated HTTPS relay laboratory uses the same shared
native app registration; require the explicit shared screen/canvas
admission and screen-after-canvas-end/relay-stop markers. Existing
physical input/3 and diagnostic negative gates remain.
tools/test_android_input_acceptance.py checks route argument rejection
before ADB or network and is part of CI. Android instrumented native
or LAN fixture requires exact new 17-event controller, actual ready
notice and result code -1. Do not count compiled instrumentation as
runtime acceptance.

## Preview.21 combined runtime qualification

Run host intralink-android with lan-fixture: typed combined reservation
and matching native review policy, real QUIC combined screen-cancel
and canvas-cancel tests, exact generated pixels, continued sibling
input/capture demand and exclusive group lease. Fixture-only private
transport helpers are excluded from distribution builds. Run strict
Clippy for default Android host, Android ARM64/x86_64, full Windows and
Linux input+desktop, Linux input-only and portable/no-default. CLI
regression rejects --with-screen unattended and incompatible physical
options without creating a vault. Check candidate JNI allowlist includes
exact reserveSharedApp/cancelSharedLane/runSharedApp and compiled Java
callback signatures finishSharedScreen(ZJJ)V/finishSharedCanvas(Z)V.
The explicit sharedConsent=true instrumentation is compiled with the
normal test APK; requires a dedicated Android 12L+ device, no capture,
vault or network. Require SHARED_CONSENT_PASSED. Actual dual-window
and projection acceptance requires separate local owner consent.

## Preview.22 generated combined JNI fixture

Run the host exact-pixel oracle using the production Compact encoder:
cargo test --locked -p intralink-transport --example android_shared_acceptance.
Run Python route and manifest tests. Candidate validator verifies exact test
APK package, exactly one OnboardingInstrumentation runner and target package,
in addition to the existing ABI, strip hash, signatures, five-permission,
notice and fixture isolation gates. Check the actual compiled callback
finishSharedScreen(ZJJ)Z, finishSharedCanvas(Z)V and acceptRecord(IIIII)Z.
The new explicit physical generated-data runner is described in ANDROID.md.
It is not a substitute for owner-operated MediaProjection and real-device
screen/canvas independent stop acceptance. Require actual output; no mock
or inferred pass. Preserve original candidate hashes.

## Preview.23 display review and one-shot optional scope

Run actual compiled Android JVM policy tests, including invalid display ID,
rotation, dimension and inconsistent scale checks. Build matching debug and
instrumentation packages. Require SCREEN_LIFECYCLE_PASSED from explicit
screenLifecycle=true on a dedicated authorized test device and repeat the
existing sharedConsent and canvasLifecycle cases. This is local registry and
real-display observation evidence, not capture or rotation acceptance.
Use the full candidate verifier with --with-screen-lifecycle only for an
appropriate exact-version candidate. Repeat real owner-approved LAN capture
and deliberate rotation/lock/Stop tests separately before promoting.

## Preview.24 one-shot screen consent

Host compiled ProjectionConsentGate checks exact attempt correlation,
duplicate/expired results, stale callback isolation across Activity objects,
clock regression, and complete exhaustion of the process-local code
range in the disposable JVM. Run the ordinary Debug/test and Release
APK/AAB checks. Actual owner denial must produce
PHYSICAL_CONSENT_DENIAL_PASS and idle cleanup; host tests cannot substitute
for an OS dialog. Continue real screen and lifecycle device qualification.

## Preview.25 guided pairing acceptance

Use matching ordinary Preview.25 debug and instrumentation APKs.
connectionUx=true must return CONNECTION_UX_PASSED with all assertions,
including base_qr_roundtrip, role_specific, wrong_kind_rejected,
native_no_address, lan_available, review_read_only, signed_v2_exchange
and replay_rejected. The optional --with-connection-ux flag in
verify_android_physical_candidate.py requires this result in addition
to existing fixture gates. Run compiled Kotlin host policy and normal
APK/AAB, native hash, signature, notice and lint checks. Repeat actual
LAN input/capture and real owner-operated signed desktop/Android pairing
separately. Do not infer optical camera/image-provider or WAN coverage
from the generated-image local fixture.

## Desktop guided pairing wizard (2026-11-29)

Run strict Clippy with desktop-preview and full platform feature
sets, actual workspace/desktop tests and graphical generated-window
presentation. New local tests cover role actions, typed paste
policy, hidden password, bounded private route, focus/click gate and
signed v2 exchange persisted through two temporary encrypted vaults.
Run Python package-verification tests after commit; verify executable
mode for the Linux launcher, source-bound launcher contents and
notice inventories. Text-only arboard 3.6.1 adds six locked packages;
verify Android graphs exclude all six. Windows notice inventory
must retain clipboard-win original upstream license provenance.
Physical clipboard use, end-to-end bilateral graphical pairing and
X11 execution remain separate gates. Do not qualify these merely
from a native QR presentation or host test.

## Guided desktop read-only screen home

Run strict Clippy for desktop-preview and full platform feature sets,
desktop and CLI tests, and the two explicit generated native tests:

    cargo test --locked -p intralink --features desktop-preview --bin intralink desktop::screen_review::tests::generated_screen_review_presents_native_pages -- --ignored --exact --nocapture
    cargo test --locked -p intralink --features desktop-preview --bin intralink desktop::workspace::guided_tests::guided_registration_decodes_and_presents_two_pinned_sources -- --ignored --exact --nocapture

The first presents three generated review pages, including eight
identities and the complete HTTPS origin; it opens no socket. The
second exercises actual viewer registration, two pinned loopback
hosts, bounded v12 transport, Compact decoding, exact generated pixels,
native window submission and endpoint closure. It does not qualify
an owner-operated end-to-end graphical session, physical capture,
WAN or KVM. All fixture content and identities are generated.
Tests also reject wrong/local public routes, native fallback, stale
clicks, unreviewable origin/receiver modes and inappropriate role
actions. Keep exact-source release/package and CI results separate.

## Guided CLIENT sharing and standalone media regression

Run the standalone real media harness exactly as CI does:
rustc --edition=2024 --test -D warnings crates/intralink-core/src/media_harness.rs -o intralink-media-tests.exe
Then run the executable. The local complete-click gate belongs in
desktop/local_click.rs, not in the standalone-imported overview painter.
Do not suppress warnings or remove actual media tests.
Require locked portable and full platform strict Clippy and app tests.
New guided_host and share_runtime tests validate actual interface
filter rules, inbound role and bounded profile, latched stop and
both indicator render states. The two explicit native tests:

    cargo test --locked -p intralink --features desktop-preview --bin intralink desktop::guided_host::tests::native_display_and_interface_review_presents_without_capture -- --ignored --exact --nocapture
    cargo test --locked -p intralink --features desktop-preview --bin intralink desktop::share_runtime::tests::guided_stop_indicator_presents_native_waiting_and_sharing -- --ignored --exact --nocapture

The first reads actual local display/interface metadata and presents a
generated review; the second presents both stop-indicator states.
Neither starts capture, a listener, a remote session or input.
Full Windows input-preview should also use its native visibility check.
Real two-device consent, capture, independent stop and WAN performance
remain separate. The direct if-addrs edge reuses exact locked 0.15.0;
no new package/version. Revalidate candidate inventories.

## Guided Windows native CLIENT screen (2026-11-29)

Run locked strict Clippy for workspace, portable desktop-preview and
full Windows WGC/input/resource build, plus app tests and standalone
media harness. New ordinary tests enforce screen-only scopes,
canonical native origin and irreversible UI lease expiry. Explicit
generated native test:

    cargo test --locked -p intralink --features wgc-preview,jpeg-parallel,resource-monitor,input-preview native_share_guard_checks_actual_indicator_and_bound_primary -- --ignored --nocapture

It reads actual primary display geometry, rejects mismatched monitor,
non-guided and relay-only routes and invalid window handle, then
presents eight buffers to a caller-owned local indicator while
checking its actual input desktop. No screen capture, input, vault
or network. Run existing LAN review, indicator and two-source
generated viewer tests again. Actual generated Windows/Linux LAN
fixture remains separate from owner-operated WAN/physical input.
See benchmarks/desktop-guided-native-client-20261129.txt.

## Combined guided BASE/CLIENT qualification

Build the same source with strict Clippy in the workspace, portable
desktop and both full Windows/X11 feature sets. Ordinary tests cover
fresh unlock identity/role, guided route and complete pin review,
private distinct ports, native address-fallback rejection, up to eight
distinct CLIENTs and irreversible media UI-pulse expiry. Re-run existing
explicit generated native combined CLIENT, independent BASE stops,
bound visual matching and multi-CLIENT release-before-switch tests.
On Linux use the existing isolated X11 sysroot and controlled Xvfb
fixtures for native input/capture tests; never send test input to a
user desktop. Real physical paired input, owner-operated graphical
review and WAN are distinct gates. Keep exact candidate SHA and
archive verification separate. No Android run while unavailable.

## X11 spatial rendering regression

The previously observed isolated BadWindow was secondary to the active
100ms motion watchdog closing a slow physical panel. On the ProLiant
debug fixture, diagnostic instrumentation observed 121.7ms and 104.6ms
poll gaps; full local paint/presentation took about 94-101ms. Typed
row packing reduced observed full presentation to about 46-60ms and
restored the fixture. Dirty-region uploads then removed repeated full
canvas packing during animation. Keep the original motion deadline,
local focus/visibility, scope and ACK checks. Do not disable them to
make a test pass.

Run strict Clippy for intralink-input-x11 and combined app, ordinary
adapter/app tests and all isolated native_xvfb_ adapter tests. The
physical-surface fixture checks an exact native dirty rectangle,
neighboring pixels, repaint persistence and invalid input. Repeat
native_xvfb_combined_base_physical_edges on independent Xvfb displays,
and retain full/partial measured local panel timings separately from
actual media/remote input latency. Never run XTEST fixtures on a user
desktop. See benchmarks/x11-spatial-presentation-20261129.txt.

## Guided link management and grouped routes

Run strict app and vault Clippy, full app tests and vault tests.
New regressions validate directional removal, unchanged ciphertext on
wrong password/stale invitation, pending reply cancellation, opposite
direction preservation and exclusive locks. The home/route tests cover
empty, inbound, outbound, hybrid, native-only and addressed grants.
The ignored native Xvfb guided-link test exercises the real menu and
review window with a temporary generated vault, checks that cancel
preserves ciphertext and unverified confirmation does not close the
review, then verifies a directional removal after explicit confirmation.
Run only on a dedicated authenticated Xvfb display; no physical desktop
or real grant is modified. See benchmarks/desktop-guided-links-20261129.txt.

## Input termination and independent LAN regression

Native Windows and dedicated isolated Xvfb combined-workspace fixtures
deliberately drop the End acknowledgment after the generated memory
receiver commits it. Verify the failed result, typed recovery state,
blocked rearm and cleanup of all owned input lanes. Preserve the existing
Deactivate-loss, ordered owner transfer, bound matching and both stop
orders. No physical personal desktop capture or input. On the two actual
authorized machines, a separate private LAN run of the preexisting
optimized paired_network_acceptance input-drop scenario checks complete
generated video and the memory sink's exact owned releases after loss
of its independent input connection. Record scope and observed latency,
not a real desktop FPS or physical input claim. See
benchmarks/desktop-session-recovery-20261129.txt.

## 2026-11-29 - Final desktop recovery Release candidates and cross-subnet diagnostic

Current functional source df60cbed8d9d6987d5b28e0530e619397bcee5aa. Exact clean candidate revision a300f7d779f4f6d95c9715696390454b0fa90329 includes documentation. Previous CI 46259616812 (candidate revision) and 46259519736 (functional revision) completed success, all 16 jobs on the candidate revision. Prior grouped home CI 46257674881/46257551825 also success. Do not reset source or replace previously validated artifacts.

Windows main DESKTOP-54A9GFC: PID 31788 exit0, strict full Release-feature Clippy, fmt, optimized build 4m09s, version 0.22.0, native inventory 326 packages/599 notice files, independent archive verifier. D:\IntraLink\dist\desktop-recovery-windows-20261129\intralink-0.22.0-windows-x64-a300f7d779f4-candidate.zip; 8299687 bytes; SHA256 713f0570ecf7d7e75a08009c8643dd8abd6a52e8e23a691667812a1e24ac329d; binary 17846784 bytes SHA256 9d16868264a9f6de848e77c13692f8ad2e2b5ee6bc24a6195d92418490c082a8; 630 verified payloads/631 entries. Fresh inventory dist/desktop-recovery-windows-notices-a300f7d.zip. Legal enum-assoc 1.4.2 review remains.

Linux ProLiant: exact detached a300f7d, PID 495854 exit0, strict full Release-feature Clippy, fmt, optimized build 3m12s, version 0.22.0, ldd no missing library, fresh inventory 382 packages/685 notice files, independent archive verifier. $HOME/IntraLink-candidates/desktop-recovery-20261129/package/intralink-0.22.0-linux-x64-x11-input-a300f7d779f4-candidate.tar.gz; 8859642 bytes; SHA256 7277f88599e892102c43a17e38b1871452c6b0f7e7e37c41be403ced7234f57b; binary 20914616 bytes SHA256 d02e1f66ff25bbe29bd8b3bfbd348df15b2ff4722c966dc3e4e888f52287b900; 717 verified payloads/718 entries. Fresh inventory linux-x11-notices.zip in parent directory. Legal drm-fourcc 2.2.0 and enum-assoc 1.4.2 review remains. Both are unsigned development candidates, not production release. Source and packages preserved; no public tag/release or signing.

Second Windows DESKTOP-453E44T is online, Git/GitHub CLI/Python/Cargo available, address 192.168.31.160/24 Ethernet, next hop 192.168.31.1 for main 192.168.1.151/24 Wi-Fi; different private networks. Downloaded same previous CI 46191303716 paired-network-fixture-windows-9d81261db79685f3bb6d4bee7950c223c8fd94b0 from existing repository on both machines. Artifact digest sha256:2dc8112b554852e200028afe16266044371d8f5723bbd90a4b3e787e46df00c8; binary checksum dce4a698268bee73614c0ac4f8226f035cb89583e959f015f1f5e91ba4b3db31 matched both and revision manifest. Main download PID 25632 exit0; secondary download/verification PID 10336 printed VERIFIED_FIXTURE, final optional UDP endpoint query resulted exit1 (not a checksum failure). Main fixture at dist/paired-fixture-46191303716, secondary D:\IntraLink-acceptance\paired-fixture-46191303716. Fresh generated identity exchange, explicit LAN normal scenario only, main BASE PID 18532 exit1 deadline elapsed (25.01s), secondary CLIENT PID 16912 exit1 deadline elapsed (106.82s). Both FIXTURE_READY; no BASE_PASS/CLIENT_PASS, no established session or capture/input claimed. This tests prior fixture, not exact new app. Routing/firewall/NAT cause not established. No firewall, router, trust, elevation or OS security changes, no real vault/personal desktop capture or injection. Preserve prior successful real Windows/Linux LAN generated input-drop and screen-first evidence. No trusted owner HTTPS Iroh origin supplied; actual WAN still blocked.

Android remains explicitly unavailable. No Android contact, install, build, wake or test. Preserve Preview.25.

Next: use matching verified candidate archives for owner-operated graphical pairing and independent scope consent on same-LAN Windows/Linux. Qualify physical screen/input/stop, lock/suspend, geometry, actual KVM and then up to 8 devices. Verify second Windows on reachable authorized network or explicit trusted native Iroh origin; no invented relay or silent fallback. Measure sustained real dynamic 1080p60 pipeline and latency/resources. Continue UX and official platform adapters. No production promotion before physical qualification, legal review and signing. Detailed continuation: docs/SUPER_PROMPT_CONTINUIDADE_FINAL_20261129.md; benchmark: benchmarks/desktop-release-closure-20261129.txt.

## Extended native generated-window pipeline measurement

On a Windows full WGC build, the explicit diagnostic

    intralink desktop-profile-check --pipeline --pipeline-records 1200

runs one ordered overlapped capture/encode/QUIC loopback/decode sequence
of 1200 records (60-1200 accepted; requires --pipeline). The existing
short serial/overlap comparison, staged-readback/lock comparisons and
full pixel fidelity checks remain separate. The extended producer is
limited to 40 seconds with the existing owned child hard lifetime of
45 seconds; the extended fixed wire profile is 42 seconds (short profile remains 12 seconds). It fails rather than granting an unlimited test. No user
vault, actual monitor, remote device, arbitrary window or OS input.

The report distinguishes total records, repeats, no native updates and
changed frames, and verifies matching send/receive counts and ordered
trace sequence. Capture-start to validated changed-frame decode uses
one local monotonic clock; it includes the local capture, encode,
queue, delivery and decode/marker validation, not the time between
monitors, remote input latency or visible presentation. Report changed
decodes per full second, preserving stalls and excluding the partial
tail. Short/fidelity diagnostics still work with the same bounds.
No real 1080p60 certification from this fixture. See
benchmarks/desktop-sustained-performance-20261129.txt.

## Bounded software restart-row JPEG decoding

Full desktop builds with jpeg-parallel can decode 720p/1080p narrow compatible
single-scan baseline JFIF 8-bit 4:4:4 row-restart representation in two
to four independent strips. The original full-image header, negotiated
geometry, color, encoded and decoded size limits are checked first.
Strip dimensions and restart count are derived from the checked MCU
row interval; byte stuffing, ordering, nonempty segments and terminal
EOI are checked. Each reconstructed strip is decoded by the existing
Image decoder, not a new native backend. Reuse bounded compressed
buffers and the existing unpublished RGB scratch; no pixels are
published until every worker joins successfully. A process-wide
nonblocking extra-worker budget limits parallel decode to at most
three extra workers per frame and twelve total (also bounded by local
available CPUs). Other valid JPEG layouts and CPU-budget-limited
receivers retain the existing serial software path. Keep 540p serial in production: isolated four-strip timing regressed on Windows, although it improved on Linux. The diagnostic still explicitly compares both paths at all tiers.

The explicit desktop-profile-check --encoder now also compares both
real receiver paths on identical generated 2/4-strip JPEG payloads,
including RGB-to-presentation conversion. Alternate order, warm
buffers, 12 samples, and exact decoded pixel comparison. Test 540/720/1080,
serial/parallel, malformed marker order, truncated end and unchanged
published pixels. Run strict portable and full-feature lint/test;
then the existing 1200-record WGC loopback and full visual comparison.
These results are not real multi-device or sustained physical display
qualification. See benchmarks/desktop-restart-jpeg-decode-20261129.txt.

## Demand-created reusable JPEG encoding workers

With jpeg-parallel, a production Encoder creates one to three additional
persistent strip workers only when a frame actually needs JPEG. The caller
encodes the first strip. Each worker has one bounded request slot and one
completion slot. Both existing RGB allocations use Arc ownership; a worker
borrows the exact immutable source range and releases its reference before
reporting completion. Only unique ownership can mutate the next canvas.
Recycled strip buffers and exact checked headers retain the same 4:4:4,
quality, restart layout and output limits. All dispatched work is collected
before assembling a frame; failures discard the output and join a broken pool.

The process-wide additional-worker reservation is shared with restart-row
decode: at most 12 extra workers and at most available logical CPUs minus one.
Persistent workers hold their reservation until joined at session shutdown.
Insufficient local reservation uses the same bounded serial JPEG encoder at
the approved quality. The portable serial build remains supported.
The explicit historical scoped-worker diagnostic remains available for A/B
comparison only; report exact byte equality and alternate timed order in
desktop-profile-check --encoder at 540/720/1080. Check real worker identities,
reused allocation capacities, geometry changes, failed batch draining, and
unique source ownership after completion. Repeat 1200-record WGC loopback
and native fidelity diagnostics; no actual remote presentation or WAN claim.

Evidence: benchmarks/desktop-persistent-jpeg-workers-20261129.txt.

## Explicit Windows private high-resolution capture pacing diagnostic

In a full Windows WGC build (no NVENC/CUDA requirement), compare the same
extended generated-window pipeline with and without --precise-pacing:

    intralink desktop-profile-check --pipeline --pipeline-records 1200
    intralink desktop-profile-check --pipeline --pipeline-records 1200 --precise-pacing

The second command requires explicit extended mode; keep ordinary short
and fidelity/lock/staged comparisons unchanged. The diagnostic reuses one
private unnamed high-resolution Windows timer on its owner thread, with
one bounded request and a per-request completion. Absolute deadlines are
checked with the monotonic clock; an interrupted select retains the exact
in-flight response rather than treating an old wake as a new deadline.
Native waits are issued in slices of at most 20 ms (the adapter retains
its existing bounded OS wait and early-signal checks). Join the worker
on cancellation/error. No global timer resolution change, spin loop,
permission change, capture-start guard change or production runtime policy.
Failure to create/use the explicitly selected native timer is reported,
not silently downgraded. Alternate runs of both modes; report actual
capture cadence/lateness, changed decodes and capture-to-decode age.
Use the ignored real Windows timer cancellation test explicitly.
No real monitor, physical input, remote peer, or WAN qualification.
See benchmarks/desktop-private-pacing-20261129.txt.

## Opt-in guarded fixed WGC production pacing

The full Windows desktop build can select the private native deadline
worker in the actual fixed v8 read-only host path. Add --precise-pacing
to an existing explicitly reviewed share-desktop command that already
selects --capture wgc (or wgc-gpu), --pipeline and --fixed-quality.
Use the normal locally paired controller, selected monitor, listen
address and fresh local approval. The default policy remains Tokio.
Reject snapshot/auto, adaptive/negotiated, guided/combined, Linux and
unguarded Windows builds before unlocking or binding. This feature
uses the full build's read-only native indicator guard; it does not
enable input sharing, require CUDA, or change the peer protocol.

RuntimePacer is initially unarmed; it starts the timer after the first
matching authenticated capture request and local stop check. Recheck
the local stop indicator, source geometry/health, request cancellation
and transport grant before native capture or publication. The same
StopState is retained from the visible waiting indicator through binding
and the pipeline. In precise mode a hidden/minimized/wrong-input-desktop
indicator or an expired 1s local UI pulse irreversibly latches stop.
No early start or burst catch-up: DemandGate remains the authoritative
start interval and CapturePermit still validates earliest start and expiry.
Cancel network and discard pending demand before joining the timer,
capture and ordered encode lane. Timer failures are explicit.

Validation: portable/full strict Clippy, ordinary app suite, CLI rejection
tests; explicitly run the native RuntimePacer low-FPS, canceled grant,
background-deadline and cleanup test, and native owned stop-indicator
lease latch test. These exercise the real production pacing and guard
components without actual monitor capture, input or user vault. The
earlier controlled 1200-record NATIVE/TOKIO/TOKIO/NATIVE diagnostic
shows benefit, but owner-operated physical sessions, actual lock/suspend,
multi-device performance and WAN still require qualification. Do not
enable this policy by default or propagate it into bound/adaptive
combined producers until those gates pass.

### Pending-demand cancellation and mapped texel copy gate (2026-11-29)

Run the previous precise pacing gate plus the portable cancellation
regression (pending reply lost before an otherwise future deadline).
Run strict readback-adapter Clippy/tests and the Windows generated
desktop-geometry-check; require native full-HD and odd-width exact
RGBA and recycled capacity, prior device/context/geometry rejection,
single staging ownership, reset/duplicate/cancel safety. The packed
map path appends a single validated texel span; padded maps append only
initialized row bytes, never padding. Copy timing includes Unmap and
is CPU wall-clock, not isolated GPU execution. Retain the visual gate,
compare old/new using identical generated workload and precise pacing
with alternating runs, and do not infer physical presentation or WAN.

### Combined CLIENT outcome regression

Run strict full Windows and X11 Clippy/tests, and the portable gate.
Exercise the shared outcome helper with real completed failed Tokio tasks,
requested/unrequested abort, task panic, both reaped failures and combined
release/network failures. Exercise screen pulse expiry and backwards
observation, including attempts to renew after invalidation. Re-run the
existing native Windows combined CLIENT legacy/bound independent stop
orders, multi-CLIENT owner switch, lost End ACK, owner-first cleanup and
shared-endpoint worker tests; Linux isolated Xvfb combined CLIENT and
BASE tests, including routed v13/input3 and physical-edge fixtures.
Run eight_authenticated_input_hosts_share_one_endpoint to check eight
authenticated loopback endpoints; this is not eight physical devices.

### Extended staged pacing

Run strict Windows WGC/input and portable Clippy plus Linux X11 strict
Clippy; run full desktop suites and explicit native deadline cancellation.
Check CLI rejection of staged/verify without extended records, conflicts
with the short staged diagnostic, exactly 60 records for full-pixel
verification, and rejection on unsupported platforms before capture.
Qualify Release desktop-geometry-check, extended staged precise visual
check, and alternating same-binary synchronous-native/staged-native/
staged-Tokio generated-window 1200-record runs. Record actual exits,
changed/repeat/no-update, wake lateness, Map CPU time, interpoll wait,
capture-to-decode age, publication, resources and minimum per second.
A lower Map CPU-call duration alone is not proof of lower GPU latency.
Keep user-authorized physical presentation and WAN qualification separate.

### Authenticated striped transport laboratory

Run fmt, strict transport Clippy with lan-fixture, full feature suite and striped_fixture regressions on Windows and Linux. Use a separate optimized striped_media_acceptance fixture, never a product candidate. Compare single/streams/connections under the same generated record budget, validate both private LAN endpoints, and retain exact byte/count/ACK evidence. No real screen or OS input. See STRIPED-TRANSPORT.md.

### Selective stripe repair

Run strict full transport gates on Windows/Linux and the targeted striped_fixture suite including actual secondary close, truncated/delayed fragment recovery, exact normal/repair counts and negative protocol/content cases. Build a separate Release fixture. Verify loopback repair and repair-cutover, plus private LAN with the explicit host-ready barrier; require both terminal exact counts and record the repaired bytes and primary-only records. No real desktop, production transport promotion or WAN claim.

## 2026-11-29 - Ordered reassembly state machine

Functional revision 6a95c4d27c82d1aec13e67ec11937d4d898ab2a4.
Windows PID22472 exit0 74.71s; Linux PID610327 exit0 129.00s. Identical
five source blobs; fmt, strict transport Clippy, 115 tests pass plus one
ignored on each platform; Release generated fixture and loopback 600 x
196608 bytes both pass with one secondary repair and exact counts. See
benchmarks/striped-window-20261129.txt for full results and hashes. No
runtime change, therefore no desktop product build, Android, physical LAN
repetition or WAN qualification; previous product candidates retained.

## 2026-11-29 - Negotiated ordered window and Compact wire fixture

Functional revision 117f1939284427adffddd03d12d486b95beee238.
Windows PID25732 exit0 71.50s; Linux PID615783 exit0 123.68s, Rust 1.96.0
on both. Identical five staged source blobs. fmt check, strict transport
Clippy, 119 pass and 1 ignored each (107 unit + 7 binding + 2 dual + 3
multi-host). Targeted Windows PID20628 exit0, 11 pass. Separate optimized
fixture builds; all nine loopback modes pass, including 600-record
normal/cutover and 12-record real Compact normal/cutover per platform.
Physical Windows PID23980 and Linux PID618747 both exit1 at primary
accept/connect deadlines; not a LAN pass. See
benchmarks/striped-wire-20261129.txt for exact bytes, timings, paths and
candidate hashes. No desktop product promotion, Android or WAN gate.
Previous product candidates retained. Require authorized bilateral LAN
retry and adaptive allocation, profile/resync and physical capture/
presentation qualification before any production integration.

## 2026-11-29 - Adaptive negotiated stripe allocation v3

Functional revision 3ab2efa966c37f611d06709d2318a8792fdcd43e.
Windows PID33976 exit0 77.48s; Linux PID625218 exit0 141.05s,
Rust 1.96.0. Exact five source blobs match, fmt and strict transport
Clippy pass, 126 tests pass and one ignored on each platform
(114 unit + 7 binding + 2 dual + 3 multi-host). Seven targeted adaptive
tests pass, including real QUIC delays on either lane, repair after
allocation change and invalid wire controls. Standalone optimized
fixtures passed 13 modes each in loopback (Windows PID25288 exit0,
Linux PID628075 exit0). Prior binaries preserved, new hashes and
exact results in benchmarks/striped-adaptive-20261129.txt.
No physical LAN retry, independent NIC qualification, desktop product
build, Android or WAN test. No performance improvement inferred from
single-run loopback measurements.

## 2026-11-29 - Continuous credit window v4

Functional revision 85e1f296714d3e6342fa57ba373655ff0fb4a86b.
Windows PID1864 exit0 84.33s, Linux PID634860 exit0 128.15s.
Rust 1.96.0, exact nine source blobs, fmt and strict transport Clippy,
134 tests pass and one ignored on each (122 unit + 7 binding + 2 dual
+ 3 multi-host). Seven targeted sliding tests pass, plus detached
reservation regression in the full suite. Separate optimized binaries
pass all 17 modes, alternating same-build comparison, 1200-record
stress and 128 x 2 MiB cutover. Windows PID2180 exit0 11.04s; Linux
PID637582 exit0 32.76s. Four physical private-LAN cutover sessions
(v4 generated and Compact, v3 adaptive, v2 fixed) both endpoints pass.
See benchmarks/striped-sliding-20261129.txt for exact results, hashes,
route scope and limits. No production desktop build, Android, WAN,
independent NICs or physical presentation qualification.

## 2026-11-29 - Continuous adaptive allocation v5

Functional revision c318c8693e21e335d9d7421bc0131c49d669f62b.
Windows PID25936 exit0 86.08s; Linux PID641346 exit0 142.44s.
Rust 1.96.0, exact nine source blobs, fmt, strict transport Clippy,
140 tests pass and one ignored on each (128 unit + 7 binding + 2 dual
+ 3 multi-host). Six targeted v5 tests include real wire inversion,
cutover after adaptation, malformed control, confidence and Compact.
Release fixtures pass all 21 modes, alternating v3/v4/v5 comparison,
1200-record stress and 128 x 2 MiB cutover. Windows PID36744 exit0
13.18s; Linux PID644335 exit0 36.97s. Physical private LAN v5 cutover
240 records initially failed connect/accept, then passed on retry.
Compact cutover 24 records also passed both endpoints. Cause of
initial failure unconfirmed. See benchmarks/striped-continuous-adaptive-20261129.txt.
No production desktop build, Android, WAN or independent NIC proof.

## 2026-11-29 — Parallel admission and desktop receipt feedback

Functional revision 29f5fc222e09f0386f728ec5ae493db8dce8261f.
Windows/Linux Rust 1.96.0, identical eight changed Rust blobs,
fmt and strict transport Clippy; 143 tests pass and one ignored
per platform; Release fixtures (21 modes + 12 alternating comparisons
+ two stress cases) all pass. Mixed old/new LAN (both binary directions,
generated and Compact cutover) pass, with one selective repair per run.
No new wire version or extra credit. Windows product strict Clippy,
191 tests pass, 25 ignored; Linux 172 pass, 16 ignored; use existing
local sysroot env.sh on Linux before setting pinned CARGO_TARGET_DIR.
Windows feature set wgc-preview,jpeg-parallel,resource-monitor,input-preview;
Linux desktop-preview,jpeg-parallel,resource-monitor,input-x11-preview.
Real JPEG profile transition test passes on both. Windows optimized
desktop diagnostic build and owned-window staged precise 1200-record
run pass, 56.81 validated changed decode FPS (not presentation), no
sustained 60 FPS proof. All artifacts, raw performance results, negative
attempts and desktop Release evidence are in
benchmarks/striped-parallel-admission-20261129.txt.
No Android, WAN, independent NIC, real display/input or stripe promotion.


### Direct bound parallel JPEG (v14)

Run locked transport Clippy/tests with lan-fixture and full desktop app Clippy/tests on Windows and X11, including exact ALPN/route rejection and one bounded ordered ACK per complete record. The real JPEG tests must verify 1080/720/1080 profile transitions and the workspace decoder completion fence; malformed JPEG must invalidate the current surface without ACK and preserve already-held immutable snapshots. Run native_parallel_client_workers_stop_independently on Windows and native_xvfb_parallel_combined_client_bound_lanes on authenticated isolated Xvfb (-noreset; unset Wayland/SSH variables). Both stop orders must pass. The manual X11 candidate workflow now includes the latter. Validate Release --help on both platforms. Compare v13/v14 under equivalent real workloads before performance claims; v14 changes receipt semantics and does not aggregate independent NICs. See PARALLEL-MEDIA.md.

## Generated bound JPEG v13/v14 comparison and surface copy gate

Run core and full transport tests and strict Clippy, including the
same-geometry held-snapshot and extra-stream v14 negative tests.
Run the explicit ignored comparison alone in Release, not during another
benchmark on that device. Windows:

    cargo test --locked --release -p intralink --features wgc-preview,jpeg-parallel,resource-monitor,input-preview --bin intralink bound_jpeg_v13_v14_comparison -- --ignored --nocapture --test-threads=1

Linux (source the existing qualification sysroot before setting the
target path):

    cargo +1.96.0 test --locked --release -p intralink --features desktop-preview,jpeg-parallel,resource-monitor,input-x11-preview --bin intralink bound_jpeg_v13_v14_comparison -- --ignored --nocapture --test-threads=1

Require BOUND_JPEG_COMPARISON_PASS and twelve result lines. Preserve raw
metrics and failures, not just medians. Both variants have an identical
decode-before-ACK fence. No physical 1080p60 qualification.
For a separate surface-only microbenchmark, copy
tools/presentation_keyframe_compare.rs into a fresh scratch directory,
extract the baseline presentation.rs with git show <baseline>:crates/intralink-core/src/presentation.rs
as before.rs, and copy the working presentation.rs as after.rs. Use
binary-safe extraction (Python subprocess or shell on Linux) to preserve
UTF-8. Compile with rustc --test --edition=2024 -O -D warnings, run
ordinary tests, then --ignored --nocapture --test-threads=1.
The benchmark replaces 120 full 1920x1080 canvases with a held snapshot
per trial; the old_canvas_bytes counter measures the extent already
present at decode entry, not all memory traffic. Keep the same compiler
and environment for both source versions.

## Explicit direct v14 local pacing and credit limit

Core tests cover caps 1..8 and unchanged wire configuration. Real
authenticated QUIC tests hold the first consumer receipt and prove
limits 1/2/4/8 prevent extra capture until release, with all records
and ordered receipts reconciled. A deliberately early local waiter
must terminate the session, never issue a second capture. CLI gates
reject invalid window values, missing opt-in and unattended review,
unsupported native pacing and routed conflicts. Windows run
`native_deadline_wait_survives_cancelled_select_without_early_start`
and `native_precise_parallel_client_stop_orders` with wgc-preview
on the owned generated native dashboard; Linux rerun
`native_xvfb_parallel_combined_client_bound_lanes` on authenticated
isolated Xvfb using the established -noreset invocation.
No native pointer/key injection on a personal desktop.

Explicit Release comparison (run alone):

    cargo test --locked --release -p intralink --features wgc-preview,jpeg-parallel,resource-monitor,input-preview --bin intralink bound_jpeg_local_policy_comparison -- --ignored --nocapture --test-threads=1

    cargo +1.96.0 test --locked --release -p intralink --features desktop-preview,jpeg-parallel,resource-monitor,input-x11-preview --bin intralink bound_jpeg_local_policy_comparison -- --ignored --nocapture --test-threads=1

Require BOUND_JPEG_LOCAL_POLICY_PASS; 30 Windows and 12 Linux
cases (three per setting/workload). Inspect actual raw counts,
latency distributions, fidelity and resource use. The original
v13/v14 diagnostic remains available. Do not claim physical
presentation or general transport superiority from these fixtures.

## Retired canvas allocation and bilateral LAN qualification

For the surface-only comparison, copy tools/presentation_retired_canvas_compare.rs
to a fresh scratch directory as compare.rs. Extract the exact previous
presentation.rs (baseline 9f787e27123b2d4ba46b1fe512891c1b70b9ff81)
as before.rs and copy the candidate as after.rs using binary-safe
extraction. Run rustc --test --edition=2024 -O -D warnings compare.rs,
ordinary tests and --ignored --nocapture --test-threads=1. Record six
alternating trials, 240 full 1080p replacements each, old initialized
canvas reuse counts, and elapsed times. No codec or end-to-end FPS claim.

For bilateral LAN qualification, build the same source on the two
authorized private machines, with resource-monitor and desktop-preview
plus native platform features. Use cargo test --locked --release -p
intralink --features <platform-features> --bin intralink --no-run
and run the resulting test executable directly with
bound_jpeg_bilateral_lan_comparison --ignored --nocapture --test-threads=1.
Before starting, verify the assigned local private addresses and two
unused approved UDP ports. Do not modify firewall, network or routes.
Set these environment variables on each device (replace placeholders):

    INTRALINK_LAN_ROLE=host or viewer
    INTRALINK_LAN_LOCAL=<assigned private IPv4>
    INTRALINK_LAN_REMOTE=<other assigned private IPv4>
    INTRALINK_LAN_PORT=<nonprivileged base UDP port, same on both>
    INTRALINK_LAN_PRECISE=0 or 1 (same; 1 only for Windows WGC host)
    INTRALINK_LAN_DIR=<new existing absolute scratch directory>

Start both in parallel. Verify BOUND_LAN_READY and transfer exact
public ready.json to the other scratch directory as peer.json using
an atomic rename (temporary file then rename, no overwrite). These
ephemeral cards include two distinct protocol identities, expected
route, policy and generated
fixture references only, no private keys. Only use independently
verified peer cards from the authorized machines. Each process waits
at most 90 seconds for the peer card. Individual cases have bounded
deadlines, and explicit failures terminate the sequence. Both peers
must report BOUND_LAN_PASS, 20 cases and 1200 records, with matching
case-specific records and payload bytes. Preserve raw logs including
failed attempts. Use separate fresh directories and never reuse cards
or identities for reverse-direction trials. Do not interpret this
as actual native desktop capture, display, WAN or KVM approval.

## Host receipt and decoder stage qualification

Run transport tests desktop::telemetry: bounded sample history,
invalid ordered ACK rejection, impossible timestamp handling, and
real pinned v13/v14 sessions with a deliberately delayed consumer,
Repeat/NoUpdate, and full credit/End reconciliation. Ordinary protocol
regressions and isolated timed striped_fixture tests remain required.
Run strict Clippy for feature-enabled desktop builds and scalar
--no-default-features --features desktop-preview to cover timing field
configuration.

The explicit Release test restart_preflight_comparison uses four-strip
generated JPEGs, 1080p visual/dense, 60 records per trial and three
alternating trials per path. Require exact full decoded pixel equality
against full-image reference and actual split use. No timing-based
pass threshold. The normal narrow_restart_preflight_exact_pixels_and_fault_atomicity
test verifies exact pixels and rejection of malformed markers,
truncation and dimensions without mutating existing output.

For the bilateral LAN test described above, require BOUND_LAN_HOST_TELEMETRY
with records and ACKs matching each case, no timing anomalies, and
peak outstanding <= selected local cap; viewer BOUND_LAN_DECODE_STAGES
reports measured decoder stages. Compare logical byte counters
separately from selected-path QUIC packet/byte deltas. Preserve raw
logs, do not report one-way latency or packet-level loss rates.

## Adaptive local credit preview qualification

Run desktop::adaptive_credit deterministic tests (growth only after
sustained need, reduction hysteresis, byte reservation, path/background
reset, missing timestamps/control and freeze). Run desktop::telemetry
with its real v13/v14 fixed and v14 adaptive ordered receipt tests and
the outstanding-drain regression after a policy reduction. Validate
client-desktop help/CLI with --adaptive-media-window: reject missing
parallel mode and cap1 before review; valid direct mode still requires
interactive approval and no unattended vault creation. Native Windows
precise and isolated Xvfb stop-order tests exercise adaptive cap2.
No native personal capture or input injection.

For the longer explicit LAN comparison, use the existing documented
private paired diagnostic and set INTRALINK_LAN_ADAPTIVE_COMPARISON=1
on both peers. Keep the same host pacing and verify the public card,
no firewall or routing change. Require exact 12 paired cases, 2160
records per direction and matching byte counts; adaptive report cap,
payload ceiling and observations must reconcile. Distinguish fixed8,
fixed2 and adaptive8 in logs by the adaptive label. Measure per-case
ACK p95/p99, wall and active FPS, complete-second counts, path RTT,
QUIC deltas, actual adaptation counts, CPU/RSS and decoder stage
timings. Do not require a policy increase where the observed workload
does not justify it. Preserve raw results and do not infer sustained
60 FPS or superiority from generated JPEGs.

## Mixed-codec comparison and palette A/B

Run cargo test --locked -p intralink-core media:: and strict Clippy.
For the isolated palette operation, copy the exact before/after
compact.rs modules to before.rs and after.rs in a new scratch directory,
copy tools/compact_palette_compare.rs as compare.rs, compile with
rustc --edition=2024 -O -D warnings compare.rs, and run compare.
It measures 30000 validation+decode operations per trial, six palette
cardinalities, three alternating repetitions per implementation.
Require exact encoded bytes and every output pixel equality.

Run the normal ordered_codec_plan_rejects_invalid_references_and_repeat_state
test. The ignored Release bound_temporal_codec_loopback_comparison
uses the actual v13/v14 QUIC transport in a single process. Require
CODEC_LOOPBACK_PASS cases=24 records=1440; no physical-LAN claim.
The ignored bound_temporal_codec_lan_comparison uses existing explicit
INTRALINK_LAN_ROLE/LOCAL/REMOTE/PORT/PRECISE/DIR configuration; do not set
INTRALINK_LAN_ADAPTIVE_COMPARISON=1. Start both roles with fresh absolute
scratch directories, transfer exact verified ready.json cards atomically
to peer.json. Cards have version=1 and a bounded ordered plan dictionary.
Confirm 24 matching cases, 1440 ordered records and reconciled byte
counts per direction. Do not modify firewall/routing or reuse stale
cards. Preserve previous fixed JPEG comparison diagnostics.

External hardware capability checks may use already-installed FFmpeg
on an authorized device and generated testsrc2 only, separate from
IntraLink's native H264 diagnostic. A successful NVENC/x264 encode and
full decode is external codec capability, not native integration or
sustained physical KVM qualification. Do not compare unlike workloads
to claim codec superiority.

## Region-aware surface and identical-source external AVC

Run core presentation:: tests, including held-generation and sparse
history accumulation, real mixed Compact records, full-grid dirty
fallback, geometry and malformed-input regressions. Explicit Release
test tile_surface_recycling_comparison compares generic full-base
copy-on-write against the new validated tile journal with one retained
snapshot, 120 generated 1080p records per trial, one and sixteen
changed tiles, three alternating repetitions per version. Exact output
and retained snapshots are checked. This is surface-only, not native FPS.
The ordered mixed-codec diagnostic uses the same production workspace
decode_surface adapter, so a complete loopback/LAN matrix is a further
integration gate.

The developer-only tools/temporal_dense_compare.py requires preinstalled
FFmpeg/FFprobe and an explicit new JSON output path. It generates the
same four-phase dense RGB sequence as codec_temporal_fixture::scene,
60 records at 1920x1080, nominal 60 fps. Verify all four phase
fingerprints using the Rust dense_source_reference_digests_for_external_temporal_codecs
test before comparing source metrics. Tests H264 NVENC and x264 at
nominal 8/16 Mbps, BT.709 limited 4:2:0, no B frames, actual decoded
frame count, and RGB PSNR after conversion back to full range.
Temporary generated raw files and outputs are cleaned. No runtime
dependency, remote bitstream acceptance or GPU decode claim.

## Varied Compact local encoder qualification (2026-11-30)
Run the two regular tests in media::compact::varied_qualification, strict Core Clippy and the ignored Release compact_varied_encoder_ab with --nocapture --test-threads=1. The frozen 1083b11 encoder is independent of the runtime palette builder, packing and run selection. The diagnostic uses 16 generated controls, 30,600 tiles per trial, three alternating repetitions per implementation; check exact mode, bytes, budget failures without writes, and every decoded pixel in the generated corpus. The A/A baseline exposes compiler layout and load variance. Do not accept a faster two-color path while meaningful control regressions remain unresolved. The v3 patch in benchmarks is an archived rejected experiment, not part of the production encoder. Repeat compact_prepared_codec_release separately and measure actual test-process RSS and CPU; generated unpaced codec FPS is not sustained physical or remote presentation.

## Guarded one-bit palette expansion (2026-11-30)
Use Rust 1.96.0 and locked dependencies. Run Core Release, fmt and strict Core Clippy. Run ignored compact_one_bit_expand_balanced_ab (all byte/tail scalar parity, balanced 4-arm microbenchmark) and compact_one_bit_canvas_balanced_ab (same allocation/prior state, 10 generated scenes, two reference arms and current decoder, both validation passes). Run compact_prepared_codec_release separately to exercise actual APIs and independently exact pixels. Preserve the 256-pixel guard, generic small tile and repeated-row paths, all format and validation limits. Distinguish shared-canvas local A/B from actual full frame unpaced capacity and remote presentation. No runtime network change or product gate claim.

## Staged two-color palette encoder (2026-11-30)
Use Rust 1.96.0 and locked dependencies. Run Core Release, fmt and strict Core Clippy. Run ignored compact_staged_palette_balanced_ab (shared caller, original duplicate/restart/resume) and compact_staged_runtime_balanced_ab (frozen encoder twice/current twice, 23 controls plus three 24MiB RGB rotating corpus controls, identical output allocations and exact bytes/mode). Run compact_prepared_codec_release separately, preserving six scenes, 120 deltas x3 trials, 512KiB cap and byte/pixel equality. Preserve first occurrence, selection ties, failure without output, group proof, overwritten failed-group indices and scalar fallback. Never infer cold-cache behavior or sustained remote60 from these generated local timings.

## Generated Full HD endurance (2026-12-01)
Run Core Release and strict Core Clippy with Rust 1.96.0 locked dependencies; execute ignored compact_generated_endurance_release separately on each authorized machine. Seven workloads x1200 deltas+initial keyframe; 4-frame bounded batches; actual public encode_delta/apply_delta and exact pixels; unchanged 512KiB limit. Capture raw output, actual test-process RSS/working set and CPU, load and exit code; compare all payload counts, max bytes, changed tiles and diagnostic fingerprints between OS. Report per phase p50/p95/p99/p999/max, codec-only and source+codec deadlines, consecutive miss streak, complete fixed60-frame windows, wall capacity. Keep generation and diagnostics outside codec timer. No timing pass inferred from test exit0; preserve every miss and distinguish unpaced capacity from sustained presentation. See benchmarks/compact-endurance-20261201.txt.

## Same-frame Compact deadline diagnosis (2026-12-01)
Run the ordinary endurance_miss_pairs_preserve_exact_frame_and_deadline test (exact threshold, one-nanosecond excess, zero phase, frame order), fmt, strict Core Clippy, Core Release and explicit compact_generated_endurance_release. Each COMPACT_ENDURANCE_MISS record is emitted after timed work, with one-based frame, workload and active scene, encode/apply/codec/source/compare/limit nanoseconds. Require unique ordered frame indices, encode_ns + apply_ns == codec_ns > limit_ns == 16666667, and miss count == frames - codec_on_time. Reconcile all seven corpus summaries across OS and repeats; compare paired timings rather than independently sorted percentiles. Keep host load/frequency observations, actual binary hashes, exit codes and raw output. Different loads and separate runs are not controlled A/B evidence. See benchmarks/compact-endurance-phase-pairs-20261201.txt. No changes to the runtime codec, validation or deadlines.

## Guarded Compact one-bit word writer (2026-12-01)
Run fmt, strict Core Clippy, Core Release, compact_one_bit_writer_balanced_ab and compact_one_bit_runtime_balanced_ab, then compact_generated_endurance_release. Verify exact mode/bytes/padding/budget/pixels, all 256 binary groups and all tile lengths/cardinalities, 23 controls and fixed deadlines. To compare exact module snapshots in fresh scratch, copy tools/compact_writer_compare.rs as compare.rs, exact baseline compact.rs as before.rs and current compact.rs as after.rs; verify Git blob hashes and build rustc +1.96.0 --edition=2024 -O -D warnings compare.rs. Require COMPACT_SNAPSHOT_PASS cases=23 exact_bytes=true exact_pixels=true, exit0, balanced A/A/B/B, and retain every raw timing. Do not equate distinct caller or distinct process timings with controlled runtime gains. See benchmarks/compact-one-bit-writer-ab-20261201.txt.

## Guarded direct one-bit canvas experiment (2026-12-01)
Run fmt, strict Core Clippy, Core Release and explicit compact_direct_canvas_balanced_ab. Require exact RGB and actual application parity for all eleven controls, no modification on guard rejection or invalid records, and same restored canvas allocation across balanced arms. The candidate is test-only. Before integrating, require matched Windows results, then actual integrated A/B and full generated endurance on both OS; preserve existing two-pass validation and repeated-row fallback. See benchmarks/compact-direct-canvas-ab-20261201.txt.

## Integrated direct canvas and encoder-conditioned comparison (2026-12-01)
Run fmt, strict Core Clippy, Core Release, compact_direct_canvas_runtime_balanced_ab, compact_direct_pipeline_balanced_ab and full generated endurance. Preserve both validation passes, exact bytes and pixels, and all missed deadlines. The pipeline test runs the actual encoder immediately before each apply in balanced arms, on the same restored allocation; it is not guaranteed cold cache. Standalone snapshot comparators require unchanged before.rs/after.rs blobs. For snapshots containing try_decode_one_bit_rows, copy tools/compact_snapshot_geometry.rs into scratch and add --cfg before_direct_rows and/or --cfg after_direct_rows for the corresponding revisions. For compact_palette_compare.rs, add --cfg before_repeated_rows and/or --cfg after_repeated_rows if the matching module contains try_decode_repeated_palette_rows. Keep rustc +1.96.0 --edition=2024 -O -D warnings. Verify COMPACT_SNAPSHOT_DIRECT_ROWS_PASS and exact output. Report benchmarks/compact-direct-runtime-20261201.txt. Qualification candidate only; no zero-miss or product certification.

## Guarded direct aligned-run canvas experiment (2026-12-01)
Run fmt, strict Core Clippy, Core Release and explicit compact_aligned_runs_ --ignored --nocapture --test-threads=1. The two benchmark tests preserve both validation passes and compare the same restored canvas allocation across balanced arms, with exact RGB/actual application and per-arm encoded byte parity. Preserve all fallback and guard tests, all eleven warmed controls, six encoder-conditioned controls and deadline misses. Repeat the 540p two-color and dense palette controls and qualify Windows before integrating. See benchmarks/compact-aligned-runs-ab-20261201.txt. Test-only candidate, no runtime changes.

## Aligned-run control repeat and row colors (2026-12-01)
Run fmt, strict Core Clippy, Core Release and explicit compact_aligned_runs_ --ignored --nocapture --test-threads=1. The targeted control repeat counts eligible runs and uses balanced identical and reversed arms (32 frames). In row_colors, arms0/1 are the same reference, arm2 is direct aligned fill, arm3 is bounded row-color staging; do not average the distinct candidate arms. Preserve both validation passes, fallback and atomicity tests, same restored allocation and exact bytes/RGB. Compare DensePalette/Mixed controls and per-frame deadlines; do not infer a production speedup from standalone or warmed measurements. Both candidates remain test-only. Report benchmarks/compact-run-row-colors-20261201.txt.

## Held aligned-run runtime candidate (2026-12-01)
Candidate is archived as benchmarks/compact-aligned-runtime-candidate-20261201.patch.gz. Check compressed and decompressed SHA256 against the report before applying in a clean authorized qualification worktree. Windows may already contain exact candidate edits; compare three source blobs first. Run fmt, strict Core Clippy, Core Release, compact_aligned_runs_runtime_ab and compact_generated_endurance_release explicitly, retaining both validation passes, exact bytes/RGB and every missed deadline. Do not accept the candidate without both OS qualification and matched controls. Published runtime is unchanged. See benchmarks/compact-aligned-runtime-candidate-20261201.txt.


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
