# Android pairing and local encoder diagnostic candidate

> This document records successive source previews and historical validation. Earlier limitations describe the preview named in the entry, not every later source revision. Local fixtures, owner-approved physical acceptance and packaging checks are separate evidence; none establishes acceptance of the published APK or current checkout. See [PLATFORMS.md](PLATFORMS.md).

The Android module is a Kotlin application backed by the shared Rust encrypted vault and authenticated QUIC probe protocol. Preview.5 qualified manual bilateral pairing, local saved-peer dashboard, revocation and foreground one-shot diagnostics. Preview.6 added an explicitly consented local MediaProjection/MediaCodec AVC encoder diagnostic. Preview.7 added local bounded Rust inspection of actual encoder output through JNI. Preview.8 added actual output MediaFormat/CSD SPS metadata and PTS interval observation. Preview.9 adds one local sync-frame request and actual post-request IDR observation; instrumentation exercises a software AVC decoder with the known generated fixture. Preview.10 implements an experimental separately consented read-only screen preview on Android 12L+ using the existing v12 Compact/JPEG viewer; the owner-approved physical screen-to-Windows preview passed. Preview.11 adds an explicit separately consented 90-second entire-display navigation mode while preserving the default 15-second foreground preview. See [ANDROID-SCREEN-PREVIEW.md](ANDROID-SCREEN-PREVIEW.md) and [ANDROID-NAVIGATION.md](ANDROID-NAVIGATION.md). Preview.12 adds measured portable dense-motion payload adaptation, reused desktop JPEG decode storage and a generated native AVC assessment. See [PORTABLE-MOTION.md](PORTABLE-MOTION.md). The native MediaTek generated stream decodes offline on CPU but is not admitted by strict v9. Wider runtime and distribution qualification remain pending. The manifest retains the same INTERNET, ACCESS_NETWORK_STATE, FOREGROUND_SERVICE, FOREGROUND_SERVICE_MEDIA_PROJECTION and POST_NOTIFICATIONS permissions. Preview.13 adds connection-card copy/paste, private route prefill, and a separately approved foreground input-only canvas with a visible cursor. See [KVM-EXPERIENCE.md](KVM-EXPERIENCE.md). At preview.13, no discovery, public relay, automatic connection, microphone, accessibility service, background listener, system-wide input, or simultaneous screen and input was enabled.

BASE/CLIENT setup recommends a role from connected input devices but grants no authority. App-private identity, role, name and directional grants use the existing Rust vault. Passwords are entered locally, copied to bounded byte arrays and cleared after use; the UI does not save password state. Screen capture of sensitive UI is blocked and cloud/device-transfer backups exclude app data. This is not a complete security audit.

## Pair and test a connection

1. Independently exchange the complete public identities shown by IntraLink on the two devices.
2. On the BASE, select Pair a CLIENT, enter a label, the verified CLIENT identity and its numeric private IPv4 address and UDP port. On the CLIENT, select Pair a BASE and enter the verified BASE identity and a label. A directional pairing does not imply reciprocal authorization.
3. Review the complete identity and route, enter the local passphrase and explicitly approve each side. There is no network traffic during pairing. Self-pairing, duplicate peer identities/labels, invalid role directions, public addresses, DNS names, loopback addresses and invalid ports are rejected by Rust for this Android UI.
4. On the CLIENT, open the saved BASE and select Accept a diagnostic. Enter the CLIENT device's private IPv4 address and UDP port, unlock the vault, then approve the single foreground session. On the BASE, select the saved CLIENT and Test connection; approve. Existing desktop listen/connect commands use the same intralink/probe/1 protocol and can be used on the other end. The listener waits up to 120 seconds; bind and exchange have separate bounded deadlines. The displayed elapsed time is diagnostic session duration, not input or network latency.
5. Stop diagnostic or leaving the resumed Activity cancels the reservation/session; the listener is closed and the vault lock released. No auto-reconnect. A process-wide unique reservation prevents concurrent Android probes and prevents stale cancellation from affecting a newer session. UI locks on return from background. Revocation removes the local grant only. Do not expose the listener publicly or change system firewall rules merely for testing.

This LAN diagnostic accepts only explicitly reviewed private IPv4 routes; Preview.13 may prefill the route from the active network or a connection card. Desktop pairing may contain other routes; Android refuses to probe such a route. A new Android application context is installed once through the documented Iroh JNI bridge and retained for process lifetime. There are no new wire messages or privileges; diagnostic grants never authorize screen or input. This one-shot diagnostic does not establish a persistent workspace or authorize screen or input.
## Local screen encoder diagnostic (CLIENT)

Open the CLIENT profile, select Local screen encoder diagnostic and stay on the generated motion fixture. Enable notifications explicitly if required, then press Start and review the Android screen-capture consent dialog. On API 34+, request the default display using the system MediaProjectionConfig; user consent is mandatory and vendor policy can override the selection. The local fixture Activity is non-exported and separate from the FLAG_SECURE vault UI. It contains no vault secrets.

The non-exported, non-sticky mediaProjection foreground service starts its notification before obtaining the projection. One process-local lease, one token and one VirtualDisplay. The worker owns the codec, Surface, VirtualDisplay and projection callback. Preview.7 synchronously borrows the exact direct output-buffer slice for bounded Rust Annex B NAL-type inspection; no full-frame copy, persistent image bytes, disk write, decoder or socket transmission. A finally block immediately releases each acquired codec buffer. Partial frame chains are excluded from picture observation and unsupported framing is counted, not guessed. The local test is bounded to 15 seconds after capture starts, with a bounded setup attempt policy between native calls. Stop from the Activity/notification, activity pause/focus loss, system stop, changed captured dimensions/visibility, codec error or deadline ends the session and releases resources. There is no auto-reconnect or reuse of consent. Native OS calls can hang/fail; physical cancellation and cleanup still require testing.

Choose AVC Surface encoders from the actual advertised MediaCodec capabilities. Fit portrait or landscape without upscaling, respecting hardware alignment and supported size/rate/bitrate. Try 1080/720/540 envelopes, configured 60/30/24 fps, hardware preferred but software allowed. No CUDA or GPU requirement and no claim of sustained achieved FPS. Report the selected codec, configured dimensions/rate, output-buffer count, encoded bytes and elapsed time. An empty output is a separate failure result, not successful video.

The framework-only API 26+ app intentionally uses narrowly scoped Kotlin deprecation annotations for the platform consent-result/request and pre-33 Parcelable accessor paths. No Android Lint issue is suppressed. Follow the official MediaProjection guide: https://developer.android.com/media/grow/media-projection. The local diagnostic does not establish compatibility with the existing desktop media wire protocol; receiving/decoding and authenticated remote screen sessions are separate work.

## Build

Use JDK 21, Gradle wrapper 9.3.1, AGP 9.1.0, Android SDK 36, build tools 36.0.0, NDK 28.2.13676358 and Rust 1.96.0 with targets aarch64-linux-android and x86_64-linux-android. Configure ANDROID_HOME and an isolated CARGO_TARGET_DIR if needed. From the repository root on Windows:

    python tools/build_android_native.py apps/android/app/build/generated/jniLibs --clippy
    apps\android\gradlew.bat -p apps/android :app:assembleDebug :app:assembleRelease :app:bundleRelease :app:assembleDebugAndroidTest :app:lintDebug :app:writeRuntimeDependencyInventory

On Linux use python3 and apps/android/gradlew. The Gradle variant API wires the actual native outputs into packaging. The build-only Android bridge is included in the locked Rust workspace; existing registry versions were not changed. Both ABIs use API 26 and NDK r28's 16 KiB-compatible ELF segments.

Release signing is optional for building candidates; never use the debug key as a release key. Configure all four environment variables with an existing authorized keystore and its real credentials: INTRALINK_ANDROID_KEYSTORE, INTRALINK_ANDROID_STORE_PASSWORD, INTRALINK_ANDROID_KEY_ALIAS, INTRALINK_ANDROID_KEY_PASSWORD. Partial configuration fails. Do not commit any secrets, paste passwords in logs, or overwrite an existing key. Without them, release APK and AAB remain unsigned.

Generate the exact native and JVM runtime notices from the resolved build:

    python tools/release_inventory.py dist/android-arm64-notices.zip --platform android-arm64
    python tools/release_inventory.py dist/android-x86_64-notices.zip --platform android-x86_64
    python tools/android_jvm_notices.py apps/android/app/build/reports/runtime-dependencies.json dist/android-jvm-notices.zip
    python -B tools/validate_android_candidate.py dist/android-capture-candidate --notices dist/android-arm64-notices.zip dist/android-x86_64-notices.zip dist/android-jvm-notices.zip

The validator checks the archive contents, actual generated and packaged JNI export sets, ELF architecture and 16 KiB LOAD alignment, APK package/version, exact network/foreground capture/notification permission set and non-exported capture components, zipalign, test/debug signatures and release signature consistency. It retains hashes and the license inventories. The candidate gate records the remaining Gradle version advisory; no lint suppression. Use --require-signed for an authorized release candidate with no outstanding lint diagnostics; a native device acceptance gate and license review are still mandatory. The independent review markers in license manifests are not a declaration of legal compliance.

## Physical acceptance

Use an owner-authorized Android device or an emulator with a clean test profile. The debug and instrumentation APKs are for local testing only. The instrumentation runner creates disposable app-private vaults, exercises JNI identity creation, rejection of duplicate and wrong password operations, rename, role transition, reopening, manual pairing/revocation and cancellation before a diagnostic can start, then removes its test files. It does not open a real network listener or MediaProjection. It also exercises capture profile geometry and the process-local lease. Host JVM pure-policy tests: python -B tools/check_android_capture_host.py after Kotlin build and runtime inventory. Run only after confirming the selected target:

    adb -s DEVICE_SERIAL install path/to/intralink-android-capture-debug.apk
    adb -s DEVICE_SERIAL install path/to/intralink-android-capture-instrumentation.apk
    adb -s DEVICE_SERIAL shell am instrument -w org.intralink.android.test/org.intralink.android.OnboardingInstrumentation

Require the PASSED marker and successful result. Separately exercise first-run UI, app stop/restart, device rotation, wrong passphrase, role change and rename on a disposable local profile. Verify no unexpected permission requests, access outside the app or automatic connections. With two distinct authorized devices on a private LAN, test actual Windows/Linux to Android and Android to Windows/Linux probe directions, pinned-ID mismatch, revoked pairing, unavailable route, Stop, activity pause and process exit. Inspect actual endpoint closure and network egress; do not infer physical acceptance from host loopback tests. Do not use a real user's vault for tests. Preview.6 and preview.7 JNI instrumentation executed on the dedicated API 36 x86_64 emulator. Preview.9 also passed actual JNI and software decoder instrumentation on the owner-authorized physical ARM64 TB373FU; physical MediaProjection, vendor encoding and general device compatibility remain unqualified. Separately run the real local capture test on an authorized device, explicitly approve/deny system consent, verify actual buffers and measured throughput, test Stop, activity focus/pause, system stop, rotation/resize, permission denial, software fallback and resource release. Do not capture sensitive content; no physical encoder result is inferred from JVM or packaging tests.

Physical LAN acceptance tooling and real Windows/Android results are documented in [ANDROID-LAN-ACCEPTANCE.md](ANDROID-LAN-ACCEPTANCE.md). The opt-in generated media fixture native symbol is excluded from ordinary candidates.

## Historical implementation roadmap (early preview)

Qualify the manual pairing and one-shot authenticated transport on Android. Then qualify the local MediaProjection/MediaCodec encoder diagnostic on real devices; implement signed offline invitation UI, independently authorized capability session management, bounded AVC packetization/receiver compatibility and decoding, foreground input sharing only through supported authorized APIs, and a dashboard of independently granted capabilities. Linux X11/Wayland input remains a separate native adapter project. No unattended control, permission bypass, or physical KVM qualification claim.

## Shared Rust AVC packetizer foundation (2026-11-27)

The core now has a bounded Annex B/four-byte NAL length adapter with CSD/IDR handling, exact existing v9 validation and authenticated loopback integration. See [AVC-PACKETIZER.md](AVC-PACKETIZER.md). The preview.6 app is unchanged; the existing diagnostic still counts/release-only and does not read or send screen bytes. Real device format negotiation, JNI integration, independently consented session, native decoder containment and runtime tests are required before Android streaming.

## Preview.7 local encoder-to-Rust bridge

The direct-buffer JNI boundary validates explicit framing, exact capacity, non-null address and the existing 2 MiB access-unit limit. Rust inspects up to 32 NAL descriptors on the stack; only a numeric type mask crosses back into Kotlin. The sole codec worker owns the buffer until the call returns. No pointer or image content escapes the call. Generic NAL observation is not a v9 profile validation, picture-boundary proof or decode security guarantee. No new permissions or wire messages.

The UI separates configured FPS, total output buffers, VCL-containing complete-flagged buffers per elapsed second, IDR, codec config, partial chains, unsupported/unparsed buffers, IDR/key-flag differences and non-increasing PTS. Those are observations rather than presentation FPS or end-to-end latency. The existing local consent and 15 s deadline remain mandatory.

On a freshly installed, owner-authorized **disposable emulator only**, execute the real system consent UI acceptance script:

    python -B -u tools/verify_android_capture_emulator.py --serial emulator-5562 --avd IntraLink_API36_Test

The script verifies exact AVD name and qemu identity, never uses a physical target, creates only a disposable CLIENT, clicks the actual system permission/consent UI, and checks projection/service closure after denial, completion and Stop. It expects English UI and a fresh app install. It exports no screenshots or encoded buffers. The script is not a bypass of platform permission or a physical runtime certification. Use an isolated AVD home and do not reuse a personal Android profile.

## Preview.8 output format and cadence observations

On actual INFO_OUTPUT_FORMAT_CHANGED, the codec owner reads reported dimensions/profile/level/color fields and the Android Annex B csd-0/csd-1 buffers. Unknown numeric fields are -1. Only small CSD buffers up to 1032 bytes may be copied from heap into direct memory; no coded picture is copied or retained. Shared Rust SPS prefix parser observes Baseline/Main/High progressive 8-bit 4:2:0, level, visible orientation geometry, reference count and POC type (0/2). Returns packed numeric metadata through the same borrowed JNI boundary. It is not full SPS/PPS or VUI validation and cannot qualify native decoding. A duplicate/unsupported SPS is unavailable, never guessed. Color fields come from MediaFormat and are not inferred from SPS.

Picture-buffer PTS measurements report nonnegative increasing high-water span and min/max interval among observed buffers. Invalid/non-increasing timestamps are counted and excluded from interval calculations. Wall-clock buffer rate, configured FPS and PTS cadence are distinct; no presentation rate claim. The emulator acceptance script now requires observed SPS dimensions to match configured geometry, SPS/PPS headers, positive PTS intervals, and the existing system denial/completion/Stop gates. See AVC-PRODUCER.md. Remote Android media authorization, actual producer/decoder negotiation and decoder isolation remain separate implementation work.

## Preview.9 sync-frame and decoder qualification

The local diagnostic requests one sync frame via MediaCodec.setParameters(PARAMETER_KEY_REQUEST_SYNC_FRAME) after seeing an IDR and two dependent pictures and draining available output. Only the owner thread requests it. A subsequent complete matching IDR with strictly newer PTS within 2 seconds is observed, not assumed to be caused by the request (a naturally scheduled IDR may coincide). Numeric diagnostic states are 0 waiting, 1 requested, 2 observed, 3 rejected, 4 expired. No retries, frame retention, or remote recovery control. Cancellation is also checked inside the bounded drain loop.

The instrumentation-only AvcDecoderFixture uses exactly the hash-pinned generated 1080p AVC fixture. A declared software MediaCodec decoder decodes all six original units and the four-unit subset after dropping two dependent pictures and restarting at the next IDR. Verify visible dimensions/crop, ordered timestamps, bounded plane strides/buffer access, sampled colors and equal full visible planar YUV hashes for each retained frame. The fixture is packaged only in the instrumentation APK and verified by the candidate validator; not an app runtime decoder or arbitrary remote bitstream admission. No actual on-screen presentation or physical hardware qualification is implied. See AVC-NEGOTIATION.md for the separate loopback agreement experiment.

## Preview.13 corrected candidate verification (2026-11-27)

The former Gradle lock cleared without intervention; PID 34464 exit 0. Corrected final Android candidate retained in dist/android-input-preview13-final-20261127, package and host JVM gates passed, all ten SHA256 entries verified. Exact corrected Debug/test APKs installed and physical Windows-to-Android app-canvas test passed 16/16 records, max ACK 42039 us, cursor/text/release/revocation confirmed, projection null and services empty. This is not system-wide or simultaneous screen/input. Release APK/AAB unsigned and existing Gradle version advisory remains. Hosted Windows/Linux and X11 candidates for de1b952 verified and retained; Linux Xvfb is isolated, not physical KVM. Rust CI at cf558d1 passed; corrected Android CI run 46062585650 was dispatched. Full hashes, paths, exact revisions, scope and blockers: [benchmarks/android-input-preview13-final-20261127.txt](../benchmarks/android-input-preview13-final-20261127.txt). Public preview.4 unchanged. Next implement secure graphical pairing, persistent layout and native consented input/portal integration; do not repeat completed unchanged gates.

## Preview.14 dashboard and spatial UX (2026-11-28)

Implementation: 1f4b8fd (desktop), 13c86e2 (Android), bc70577 (status resource encoding). The Android dashboard uses native widgets, a centered scrollable layout, named paired-device cards, role-specific actions, card-first pairing and collapsed advanced details. CLIENT copies a card directly only when the private IPv4 route is unambiguous; otherwise review the route manually. Always independently review the full identity and approve pairing; pairing alone cannot grant input or screen access. Separate session consent remains mandatory. Cancelled subpages return to the foreground dashboard; pause clears the cached public summary and locks the vault again. No new permissions, native protocol, dependencies or lockfile changes. The Windows focused spatial pad shows device names and distinct disconnected/ready/active states with local START/STOP and portal intensity controls; existing keyboard shortcuts, dwell/ACK and release safety remain. Layout is still session-local and not a physical desktop edge implementation.

Validation and outstanding exact-build gates: benchmarks/ux-preview14-20261128.txt. Preserve all earlier candidates and public preview.4. Next: complete corrected APK/AAB and emulator acceptance (test argument dashboardUx=true); qualify the exact desktop release and hosted platform candidates. Then persistent named topology, authenticated QR/discovery, session manager, physical consented cross-platform input, destination portal and safely negotiated media. Do not represent local widget tests as physical device acceptance or the card as an authentication secret.

## Preview.14 corrected candidate qualification (2026-11-28)

PID 18448 completed successfully, including the corrected status resource build and dedicated-emulator DashboardFixture acceptance (DASHBOARD_UX_PASS; all seven reported checks true). Candidate dist/android-ux-preview14-corrected-20261128 passed ten SHA256 entries, both ABI/16 KiB/JNI and notice/permission checks; exact corrected debug APK and instrumentation were installed. PID 14892 passed native onboarding, AVC buffer/SPS boundaries, generated software decoder exact recovery (6+4 frames, 12441600 recovered YUV bytes), and Surface RGBA/JPEG. Real emulator runtime, not physical device acceptance. No app service remains. Existing Android Gradle plugin upgrade advisory and absent release signing remain. No public promotion. See benchmarks/kvm-persistent-layout-20261128.txt.

## Preview.15 signed enrollment and QR image import (2026-11-28)

Android now uses the exact existing Rust Ed25519 offline invitation protocol (IL1I offer / IL1A acceptance). The dashboard's Signed pairing / QR code action opens a non-exported FLAG_SECURE activity. CLIENT creates an offer targeted at a BASE public identity (paste its public card or enter the exact ID), with a reviewed canonical private IPv4 route and nonzero port, or confirms the returned signed acceptance. BASE imports a targeted offer and signs the reply; Hybrid can choose both roles. Cancel pending invite never revokes existing grants. Native inspectEnrollment is read-only and does not unlock a vault; native commitEnrollment reopens the existing encrypted vault, checks the exact reviewed local identity, signature, code kind, role, private route, label, time after password derivation and pending/replay state before saving. The UI displays full identities, route and expiry, requires a separate verification checkbox and Apply with a fresh password. Password fields are wiped, including the JNI byte array. The same shared exclusive vault lock prevents concurrent changes. No network listener, session permission or remote input authority is opened. Role/pairing state is never accepted from a remote caller. The parent dashboard relocks on resume.

The signed code is displayed using a native Rust-generated QR matrix with integer scaling and a four-module white quiet zone, expires with the invitation or a five-minute monotonic display cap, and can be copied explicitly as sensitive clipboard text. Closing or backgrounding the code page does not cancel an issued offer or saved grant; if the acceptance is lost, revoke the outbound grant and start again. No code or image is logged or retained as a new file. The QR reader uses an explicit system image chooser, not camera permission, storage permission, or a background clipboard reader. Only a selected content URI is opened, temporarily allowing the nonsecret import form to pause. Maximum 8 MiB encoded input, PNG/JPEG/WebP, source dimensions <=4096 per axis, sampled <=2048 per axis, at most 4 Mi pixels, one detected signed QR payload <=2048 ASCII bytes. Decoding is on the owned worker; cancel/close discards stale results, and native signature/identity/expiry review is still mandatory. Platform provider cancellation is cooperative. Import never automatically approves. Live camera scanning and physical optical capture remain pending.

The pinned qrcode 0.14.1 crate was already present in Cargo.lock and is reused for Android encoding; one new dependency edge, no changed Rust versions. The Android-only QR reader uses com.google.zxing:core:3.5.3, no transitives, JAR and child/parent POM SHA256 pinned in tools/android_jvm_notices.py, inherited Apache-2.0 declaration verified, original LICENSE/NOTICE preserved from exact upstream Git blobs. The candidate validator compares the actual JVM artifact/POM digests and exact native locked graphs and checks the new non-exported activity plus JNI export allowlist. The existing five Android permissions are unchanged. No additional Maven runtime packages besides the QR decoder. Evidence: benchmarks/kvm-signed-pairing-screen-selector-20261128.txt. Preview.15 is an unsigned local distribution candidate; camera, physical bilateral pairing and production signing remain open.

Corrected exact candidate emulator PID 18932 exit 0 (43.22s): installed exact final Preview.15 Debug and instrumentation APK; SIGNED_PAIRING_PASS and DASHBOARD_UX_PASS, both INSTRUMENTATION_CODE -1; default JNI onboarding, AVC buffer/SPS, software decoder fixture 6+4 frames exact 12441600 YUV bytes and Surface RGBA/JPEG passed, code -1. MediaProjection null and no app services. No physical devices used. Candidate artifact hashes unchanged. Existing Gradle update advisory and absent release signing remain.

## Preview.16 native P2P diagnostic and identity-only enrollment

Android signed pairing offers a distinct identity-only invite alongside
the existing private IPv4 invite. Both IL1 and IL2 codes are reviewed by
Rust and accepted through the bounded QR image import. A v2 outbound
grant saves only the native routing marker and pinned public identity;
the inbound grant remains identity-only. The same local password, full
identity review, expiry, cancellation and replay defenses apply.

A separate paired-device action starts a foreground native diagnostic,
using a user-selected HTTPS Iroh rendezvous and exact reviewed peer pin.
The JNI runProbe request accepts the explicit origin and peer_id instead
of host/port, with the existing reservation/Stop and lifecycle rules.
Its shared Rust protocol is intralink/native-probe/1, direct path required
on both peers, fixed messages only. The relay is not a Headscale endpoint
and no VPN installation or automatic alternate route is introduced.
Existing LAN diagnostic, v12 screen preview and app-canvas input keep
their previous limits. Native Android screen/input, physical WAN tests
and signed release promotion remain pending. Do not downgrade a vault
containing v2 records to an older app.

## Preview.17 native read-only screen sessions

On Android 12L+ CLIENT, open a paired BASE and choose
`Share screen over native P2P`.
Review its full pinned identity and the independently trusted HTTPS Iroh
rendezvous. A separate local passphrase and Android MediaProjection approval
are required. The ordinary 15-second foreground preview and separately
reviewed 90-second entire-display navigation keep their previous lifecycle.
No saved relay, auto-reconnect, app-canvas input, new JNI export or new Android
permission is added. The Android app-canvas input preview remains LAN-only.

On the desktop BASE, select the signed paired CLIENT using:

    intralink native-workspace --device CLIENT_NAME --online-relay https://YOUR_IROH_RELAY

Alternatively use --choose. This opens only the read-only v13 screen worker
and registers no incoming or input scope. Use the same owner-approved HTTPS
origin on both ends; a selected direct path is required, not relay-only
media. The Android worker creates a fresh per-approval display binding.
It compares the observed default full-display geometry against the activity
window before and after system consent, before VirtualDisplay attachment,
and at the JNI capture boundaries (including after encoding changed frames).
Display change/removal and MediaProjection callbacks cancel the exact session.
Failure to observe a current display also cancels. This narrows but cannot
make OS geometry observation and capture/transmission atomic. The binding
describes the physical source, not the letterboxed capture surface or app
input canvas. Keep the visible Stop notification; no system-wide input.

The candidate validator now verifies every packaged native library against
the actual generated library or the byte-exact NDK llvm-strip --strip-unneeded
transformation and records each SHA-256 plus the Git revision and clean
status observed at validation. The recorded validation revision is not a
substitute for a reproducible clean-source build or a physical runtime test.

## Preview.18 separately approved native app canvas

After signed identity-only pairing, open the CLIENT card's Native P2P app
canvas action, review the complete pinned BASE identity and the independently
trusted HTTPS rendezvous, enter the local passphrase and approve the
foreground canvas. On Windows/X11 BASE, use:

    intralink input native-canvas --device CLIENT_NAME --online-relay https://YOUR_IROH_RELAY

F1 explicitly selects the one approved app target; F12 releases input and
Escape closes. The existing focused pad and bounded ordered ACK workers
are reused. There is no address, physical monitor geometry or video grant.
Only the separate intralink/native-canvas/1 ALPN is enabled, with distinct
handshake markers, 60 seconds of admitted input, a pinned peer and irreversible
direct-path admission. A bounded eight-attempt, 120-second acceptance window
ignores incompatible handshakes; once the expected peer consumes the
approval, failure ends it. No automatic reconnect or relay-only fallback.

The existing foreground activity, visible cursor, separate local Stop,
focus/pause/destroy cancellation, bounded app text and owned release
remain. The Android process-wide reservation and exclusive vault lock
still exclude simultaneous screen/canvas sessions. No new permission,
JNI symbol, dependency, accessibility service, IME or OS input injection.
The native screen display binding is never reused for the canvas. Host
QUIC tests and an isolated HTTPS lab are distinct from physical Android
runtime qualification; see the latest HANDOFF and benchmark evidence.

## Preview.19 session-owned app-canvas delivery

Each explicit local input approval now creates its own ApprovedTarget JNI
callback object and revocable CanvasDeliveryGate ticket. Queued records
check the exact ticket, foreground/attachment/focus and the monotonic
220ms local dispatch deadline before applying and check the ticket and
deadline again before acceptance. A failed or expired callback revokes
only its own ticket and releases that canvas if still current. A delayed
old callback or cleanup cannot release or mutate a new canvas. An event
already executing at cancellation cannot be rolled back; rejection prevents
successful local acceptance and releases held app state as the UI runs.
The existing Rust cancellation and direct-path policy is unchanged.

CanvasInputState is the main-thread-owned pure Kotlin reducer. It checks
canonical record fields, ordered sequences, duplicate transitions, activation
and terminal End, distinguishes signed vertical/horizontal wheel counts,
and retains only bounded test text. Heartbeat advances sequence without
invalidating the canvas. Local stop, window focus loss and detachment release
held state. No Android OS input, permission, native export or wire change.
The approval form uses shared visual tokens and scrolls on short displays;
once approved it collapses to leave the canvas and local Stop visible.

Host JVM exercises actual compiled reducer and ticket policy. The explicit
device instrumentation argument canvasLifecycle=true exercises the real
app View with generated records, stale callback objects and a deliberately
delayed UI queue, without a vault or network. Run only on a dedicated test
device/emulator; require CANVAS_LIFECYCLE_PASSED. The existing LAN fixture
now supplies the per-approval callback and checks both wheel axes.

## Preview.20 endpoint readiness and native app acceptance

The input worker is now in input_session.rs. After the approved locked
vault identity/route is rechecked and the actual LAN or native endpoint
binds, JNI invokes markListening() on the same per-approval ApprovedTarget.
The target posts a ready status only for its live ticket. A rejected
or canceled readiness callback closes the endpoint. Readiness is not
peer admission or an input grant; direct-path/handshake and activation
remain mandatory. No new JNI export, permissions or dependencies.

The exact Preview.20 Android Debug/instrumentation pair and compiled
desktop android_input_acceptance example support two explicit fixture
routes. Install only on an owner-selected test device. The fixture uses
a disposable vault, generated app-canvas events and per-approval
callbacks; it waits for the actual endpoint readiness before announcing
the temporary identity. No system input, personal screen capture or
production profile. LAN route:

    cargo build --locked -p intralink-transport --example android_input_acceptance --release
    python -B tools/verify_android_input.py --serial OWNER_ADB_SERIAL --android-ip OWNER_PRIVATE_IP --controller PATH_TO_EXAMPLE

Native route (owner-controlled HTTPS Iroh rendezvous, no IP/port or fallback):

    python -B tools/verify_android_input.py --serial OWNER_ADB_SERIAL --online-relay https://YOUR_IROH_RELAY --controller PATH_TO_EXAMPLE

Require matching exact 17 records, cursor pixels, typed Ab, vertical
wheel 3, horizontal wheel -2, release, revocation and instrumentation
result code -1. The helper restricts ADB shell origin arguments to safe
DNS/IPv4 HTTPS origin syntax; Rust validates the authoritative route.
Do not mix the old 16-event fixtures with the new build. Neither route
has been physically executed for this revision. The app transport can
now share a native endpoint for independent screen/canvas lanes, but
the Android app retains its one-session reservation until the combined
runtime and consent UI are integrated.

## Preview.21 simultaneous native screen and app canvas

On Android 12L+ CLIENT, the paired BASE card offers Native screen + app
canvas. Review the full paired identity and the same explicitly trusted
HTTPS Iroh origin as BASE. Separately check the app-only canvas grant
(default unchecked), enter the local passphrase, and approve Android's
MediaProjection dialog. This combined mode is intentionally a visible
15-second read-only screen preview plus a 60-second app-canvas lane;
entire-display navigation is not offered. The two nested reviewed native
requests must match peer and origin. No other-app/system input is granted.

On Windows or Linux X11 BASE with desktop/input preview, after signed
native identity-only pairing:

    intralink input native-canvas --device CLIENT_NAME --online-relay https://YOUR_IROH_RELAY --with-screen

Approve screen and canvas separately on BASE. One direct endpoint is shared,
with separate read-only viewer and foreground input pad; the video is
never an input surface or geometry binding for the canvas. Focus the pad,
F1 activates, F12 releases, Escape closes that window. The screen window
may be closed independently; after pad close/focus failure the viewer
can continue. A missed input ACK, focus loss or obscuration ends input
rather than forwarding stale events.

CLIENT has separate `Stop screen sharing` and `Stop app canvas input`
actions. Leaving
the combined activity, losing focus, locking while projection is active,
or a whole-session failure revokes both. Projection stop/geometry change
ends only the screen worker; after capture cleanup the media-projection
foreground service and notification end even if the foreground app
canvas is still active. The existing per-approval callback fence and
local input release are retained. No restart or rejoin of a consumed lane.
Password and callback ownership stay in memory, never in Intent extras.
The exclusive vault lease survives until both workers and endpoint cleanup
complete; the previous single-scope commands cannot claim a combined
reservation. No new platform permission or dependency.

Three new exact JNI exports: reserveSharedApp, cancelSharedLane, runSharedApp.
Both local adapters own separate attached blocking JNI threads, preventing
capture encoding from blocking the canvas callback worker. Unexpected JNI
setup/cleanup/panic cancels both so resources cannot remain orphaned.
The actual Android UI and MediaProjection lifecycle require physical
qualification. sharedConsent=true instrumentation checks the real activity
and local registry without network, vault or projection; it is not a
physical media/input acceptance. Use the owner-operated option 15 on BASE.

## Preview.22 capture response fencing and generated dual-lane JNI acceptance

Every successful portable capture result (including Repeat, NoUpdate and
End) checks the current capture approval again before returning to Rust
transport. This is a local checkpoint, not an atomic OS/network revocation
guarantee. The combined screen worker's finishSharedScreen(ZJJ)Z callback
returns actual resource-cleanup success separately from the lane outcome.
A failed cleanup revokes the whole combined reservation. No extra permission,
JNI export, wire format, dependency or Android system input.

Use exact Preview.22 debug and instrumentation APKs on an explicitly
owner-approved dedicated Android test device. The new sharedNative=true
instrumentation path uses the production combined JNI entry, a disposable
vault/temporary pinned identities, real Surface/ImageReader with generated
960x540 pixels, and a visible local app canvas. No MediaProjection or
personal display content. The BASE uses a single explicit native endpoint,
verifies the first exact frame, sends eight ordered app-canvas records and
ends the input lane. The successful local canvas-finish callback permits a
changed 32x32 marker; BASE verifies every pixel in each changed frame and
requires the changed screen after canvas closure. Both sides require clean
completion, matching frame count and released/revoked canvas state.

    cargo build --locked --release -p intralink-transport --example android_shared_acceptance
    python -B tools/verify_android_shared.py --serial OWNER_ADB_SERIAL --online-relay https://OWNER_RENDEZVOUS --controller PATH_TO_EXAMPLE --confirm-test-device

Require ANDROID_SHARED_GENERATED_PASS with matching changed-frame count,
eight records and exact pixels. The HTTPS rendezvous must be owner-controlled
and admit the temporary fixture identities; do not weaken a real allowlist
or modify firewall/trust settings to force success. This test is separate
from actual MediaProjection/local consent, system input and physical KVM.
Build and host oracle success alone do not certify real Android execution.

## Preview.22 physical local acceptance

Use the exact previously validated candidate and explicitly selected
authorized physical test device. Install its matching debug and test
APKs without clearing any existing user data. The local verifier checks
the manifest and all ten hashes, the installed base APKs before and
after, physical platform, exact fixture results and clean service state:

    python -B tools/verify_android_physical_candidate.py --serial OWNER_ADB_SERIAL --candidate PATH_TO_EXACT_CANDIDATE --revision fd1780d0d5b065edaf083836030e762617971f31 --confirm-test-device --with-encoder

The optional encoder flag requires the advertised generated 1080p AVC
mode; omit for consent/canvas/default JNI fixtures only. No user profile
read, installation, network session, projection, or OS input by this
verifier. Use a dedicated idle device; do not run on a user's active
session. The fixture APK and candidate metadata remain immutable.

Actual screen acceptance uses the separately built desktop-preview
emulator_screen_acceptance example with the owner-assisted
verify_android_screen_physical.py script. It requires no existing
IntraLink profile and a private Wi-Fi serial matching the selected
tablet address; it opens a disposable app identity. The helper now
searches the paired dashboard with bounded scroll gestures restricted
to the app itself. All system capture and notification approvals must
be performed by the owner. The known test preview, not personal apps,
is presented in Windows; no media stored.

The exact Preview.22 debug/test pair passed the local verifier, four
LAN app-canvas runs and one actual owner-approved 15-second LAN screen
preview on TB373FU API36 ARM64. See
benchmarks/preview22-physical-qualification-20261128.txt. Native combined
fixture and actual combined projection/control, WAN, Android OS input,
sustained 1080p60 and production signing are separate open gates.

## Preview.23 unified reviewed-display authority

All Android portable screen approvals, including LAN v12 and entire-display
navigation, now retain the observed default display before requesting OS
consent. The Activity rechecks the observation before handing the session
to the service. The local registry requires matching width, height and
density; invalid default-display IDs, unsupported rotation, dimensions
and scale are rejected. The projection producer watches display removal
and change for both routes, rechecks before and after creating the virtual
display and at the existing JNI capture boundaries. Observed geometry
mismatch irreversibly cancels the screen lane. Combined native mode retains
the independently authorized canvas policy. A display observation cannot
make OS callbacks or delivery atomic; data already sent cannot be recalled.

The optional navigation or app-canvas checkbox is consumed when requesting
the OS screen permission. Denial, expiration or retry cannot implicitly
reuse that optional approval. The next attempt must check it explicitly.
No change to native wire binding, LAN payload, permissions, session
duration, or OS-wide input policy.

Run the new explicit screenLifecycle=true instrumentation on an authorized
idle physical Android test device using the matching Preview.23 APKs.
It reads actual local geometry and verifies rejection of inconsistent
dimensions, cancellation before claim, password cleanup, stale ticket
isolation, navigation only after attachment, and local service exclusivity
through cleanup. It does not start projection, network or a vault.
The candidate verifier accepts --with-screen-lifecycle to require this
fixture in addition to the existing checks. A real owner-approved
MediaProjection rotation and navigation-stop acceptance remains separate.

## Preview.24 distinct consent attempts and denial acceptance

Use the exact ordinary Preview.24 candidate. Screen consent now has a
unique nonrecycled process-local request code and one-shot monotonic
approval. A canceled, expired, unrelated or duplicate return cannot start
a replacement session. The Activity still requires local foreground and
reviewed display checks. To verify actual denial rather than capture:

    python -B tools/verify_android_screen_physical.py --serial OWNER_ADB_SERIAL --android-ip OWNER_PRIVATE_IPV4 --port 45100 --viewer PATH_TO_EXACT_VIEWER --deny-consent

The owner must deny the Android dialog. The tool requires a disposable
test profile and enabled notifications; selects the app navigation option
and checks the actual denied state, reset checkbox and idle projection.
It never sends the CLIENT identity to the waiting BASE. Unexpected
projection/service, timeout or missing evidence fails closed; no system
dialog automation. The previous Preview.23 denial attempt did not pass.

## Preview.25 guided connection UX

Secure pairing / QR code is the primary action on the Android device
dashboard. Existing manual pairing and copy-card actions remain. For an
inbound BASE, the device card exposes local-network screen and app input
first and an explicit expandable internet/direct P2P group for native
screen, canvas or both. No connection starts merely by expanding a group
or creating a pairing. No new authority, relay fallback or online status
claim is implied by a saved peer.

In the signed pairing menu, BASE first displays a public QR containing
the canonical ILC1:BASE card (same format as desktop connection-card
--gui), then accepts the CLIENT invitation. CLIENT chooses identity-only
P2P or private LAN invitation, and can paste the BASE card or explicitly
choose an image of its QR. Only a canonical BASE card is accepted in
this import field. The existing signed offer/reply image importer
remains type-separated, bounded, cancellable and subject to Rust signature
and full identity review. No camera/storage permission or background
clipboard read; this is selected-image decoding, not live camera scanning.

The offer and reply pages show the exact next step and remaining display
lifetime (wall-clock expiration and existing monotonic cap). Copying or
displaying a public identity gives no access, and every saved signed
grant and actual screen/input session still requires separate approval.

The explicit connectionUx=true fixture tests actual BASE and CLIENT
pairing Activities, QR render/PNG decode and wrong-kind rejection,
native form without address fields, preserved LAN form, read-only review,
and complete signed v2 exchange/replay rejection using two temporary
Rust vaults. It uses no existing app profile, OS capture, clipboard
changes, camera or network. Run the full physical candidate verifier
with --with-connection-ux. Physical optical scanning/system image picker,
bilateral desktop/Android signed UI and actual native WAN remain distinct
gates.
