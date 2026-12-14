# Changelog

## 0.23.0 - Accessibility, consent clarity, and route hardening

Release scope: presentation, onboarding, accessibility, consent copy, route and HTTPS rendezvous hardening, launcher argument forwarding, CI gates, documentation, and focused regression tests since the recorded v0.22.0 build (`e19dc18`). Source declarations use Rust workspace `0.23.0` and Android `0.23.0` (`versionCode 230002`).

- Fold Latin/PT-BR diacritics in the pairing wizard dashboard heading (`dashboard_heading` in `pairing_wizard.rs`), raise `pairing_form.rs` primary control contrast above WCAG 3:1 (`PRIMARY = 0x097668`, 3.21:1 against the panel and 5.04:1 against button text), show placeholder and cursor feedback for `Kind::Rendezvous`, and gate `1`–`5` menu keyboard shortcuts on key release with neutral focus (`ChoiceKeyGate`).
- Unify sRGB active button backgrounds (`0x097668` green and `0xb34153` red, >= 3.20:1 against panel backgrounds and >= 5.04:1 against button text) across `control_canvas.rs`, `pairing.rs`, `screen_review.rs`, and `device_picker.rs`, backed by unit contrast regression tests.
- Harden IP/DNS route and HTTPS Rendezvous origin validation in `intralink-vault`: normalize IPv4-mapped IPv6 addresses before route checks, reject IPv4 broadcast, `0.0.0.0/8`, and IPv6 link-local routes, and reject purely numeric TLDs as malformed IPv4 literals.
- Advance Android version metadata to `0.23.0` (`versionCode = 230002`), display a dedicated `signed_copied` confirmation when copying a signed invitation or reply (distinct from the public `card_copied` notice), and eliminate duplicate visual/TalkBack `signed_expired` text on QR display expiration in `SignedPairingActivity.kt`, covered by static checks.
- Run `tools/test_android_local_consent_copy.py` in the `ci.yml` and `android-candidate.yml` workflow gates, and forward optional CLI arguments through `Start-IntraLink.cmd` and `start-intralink.sh`.
- Android now prompts users to review the other device's full identity before saving. A static regression test checks the `card_review` text.
- The [README](README.md#release-and-qualification-status) explains why button contrast calculations alone cannot reveal clipped labels or establish readability on a physical display.
- A desktop preview regression test confirms that quoting a public notice in a synthetic error message leaves the error classified as generic.
- The synthetic diagnostic bar now has a calculated contrast of 6.90:1 against the track (up from 2.68:1) and 11.96:1 against the paper background (up from 4.65:1). A focused Rust test passed. Readability on a physical display remains untested.
- Two Android pairing hints and the empty device list no longer refer to items as `above` or `below`.
- The [guide to reporting a hard-to-read label](docs/WORKSPACE.md#reporting-a-hard-to-read-label) shows how to mark unreadable words without sharing a screenshot or a real device name.
- The desktop dashboard uses lighter red and green button backgrounds. A new test checks the calculated color contrast against the panel and the button text.
- A new test checks that the generic public cleanup notice does not format a synthetic private root cause.
- The standalone desktop role chooser labels the highlighted card `HOVER`. The device picker explains that selecting a CLIENT does not approve a session.
- The app-canvas viewer puts `READ ONLY` and any `NO FRESH UPDATE` warning before the app name. If BASE cannot confirm that input stopped, a separate notice directs users to stop input on the CLIENT and verify local control.
- The desktop overview distinguishes `SESSION CLOSING` from `SESSION INACTIVE`. The viewer shortens its last-frame banner to `LAST FRAME / NO UPDATE` when the full message does not fit.
- The screen-only overview shows `STOP` for a pending session without a preview and `WAIT` while a session is closing. `NO FRAME AVAILABLE` distinguishes an empty card from a retained image with `LAST FRAME / NO NEW SAMPLE`.
- A vertical line marks the selected card, and its text has higher contrast. Long card titles now use `...` to keep the end of the name visible when space allows. The control workspace reminds users that screen and input require separate approvals.
- The screen-only overview now draws `#` and `@` separately. For example, `SALA#01` and `SALA@01` used to appear as `SALA?01`. A [card title](docs/WORKSPACE.md#screen-only-overview-labels) still cannot prove device identity.
- The desktop overview now displays `Ÿ` as `Y`, matching `ÿ`. Previously, `Ÿ` appeared as `?`.
- The CLIENT dashboard names unavailable screen and input actions by their current status, emphasizing `STOPPING` and `FAILED` without changing which actions are available.
- The Windows tray tooltip now identifies `Fechar IntraLink` as the exit command in the right-click menu.
- The pairing wizard omits private error details from its action banner and selected log messages. The control cleanup log also uses fixed guidance.
- A regression test checks that `CANNOT CONFIRM REMOTE INPUT HAS STOPPED` takes priority over a missing display in either error order. The test fails if the cleanup notice formats private details.
- A regression test checks that `NO ACTIVE LOCAL DISPLAY` and its guidance appear together, without the private details surrounding the display error.
- The Android notice shared by capture diagnostics and screen sharing explains that notifications keep Stop visible and screen capture requires separate approval.
- The Android BASE label now describes connection tests. Screen viewing and input require a desktop BASE. The setup and role-change screens explain that the CLIENT approves each separately and that input stays inside the IntraLink test canvas.
- Android notices explain that saved pairings remain when the code display ends. They distinguish canceling a pending invite from revoking a local pairing. Static tests check the singular and plural time labels for the code display and the invitation lifetime.
- The Android pairing label now reads `Native P2P · identity only`. Static tests check English strings for roles, fresh approval, pairing steps, empty and public cards, identity visibility and both QR alternatives (`Copy BASE connection card` and `Copy signed code`).
- The signed code notice on Android opens with a warning that closing the page neither cancels an issued invite nor revokes a saved pairing. Static tests check this warning, the `Expires: %1$s` placeholder and the prompts to verify both device identities.
- The Android combined preview notice now names both stop actions and explains that `Stop screen sharing` ends only video. A static test checks this notice and both labels.

These changes follow the [recorded v0.22.0 build](docs/RELEASE-PREVIEW.md) at `e19dc18`. Focused Rust and vault tests use synthetic inputs, calculated sRGB contrast ratios, and loopback/unit checks for overview labels, tray tooltips, keyboard gates, route/origin validation, and session notices. Two regression tests check that notices ignore false approval and stop messages in private error details. Static Android checks (gated in CI) inspect English text resources and pairing source without launching the app. Multi-device physical qualification, physical screen/TalkBack verification, and authorized production signing remain separate gates.

## 0.22.0 - Open beta

- **End-to-End Real-Time Media Efficiency (`Compact`, `MotionPolicy`, 60 FPS Pacer & Tile Recycling)**:
  - Optimize 32x32 `Compact` tile profiling with single-pass row/solid detection, flattened 16-entry color frequency tables and packed nibble indexing (`crates/intralink-core/src/media/compact.rs`).
  - Recycle retired presentation canvases selectively on same-geometry deltas (`PresentationSurface` + `decoder_surface.rs`), avoiding full 1920x1080 surface copies when external snapshots overlap.
  - Wire `MotionPolicy` (~24 Mbps soft payload target) into the desktop `Encoder` for non-fixed-quality sharing and combined CLIENT lanes, bounding dense motion JPEG sizes while automatically restoring an exact lossless `Compact` base once sparse UI activity resumes.
  - Enable the cancellation-safe Windows high-resolution waitable timer (`AdaptiveWaiter` / `DeadlineTimer`) for WGC `v12`/`v13` screen sessions (`serve_view_with_protocol_and_waiter` and `serve_bound_connection_with_waiter`), eliminating the ~32 FPS `tokio::time::sleep` 15.6 ms timer bottleneck while falling back transparently elsewhere.
- **Encrypted Vault Backup, Restore & Saved Trusted Rendezvous (`ILVAULT2`)**:
  - Add canonical HTTPS rendezvous origin validation (`validate_rendezvous_origin`) and backward-compatible `trusted_rendezvous` persistence in `intralink-vault`, plus non-clobbering authenticated `export_backup` / `import_backup` (`backup-vault`, `restore-vault`, `set-rendezvous`).
- **Guided Desktop UX & Session Continuity**:
  - Retain a bounded 300-second in-memory passphrase lease across wizard actions (while releasing OS vault file locks before QR display or session start) with an explicit `LOCK VAULT & EXIT` control, validated passphrase clipboard paste (`Ctrl+V` / `PASTE PASSPHRASE`), Latin UTF-8 glyph folding in bitmap labels, 1-click saved HTTPS Rendezvous reuse, GPU-scaled WGC backend priority, and a 60-minute (`3600`s) guided session ceiling selector.
- **CI/CD Modernization, Authenticode Code Signing & Public Beta Rendezvous**:
  - Upgrade GitHub Actions workflows to Node 24 (`FORCE_JAVASCRIPT_ACTIONS_TO_NODE24`) and `ubuntu-24.04` runners across format, workspace and desktop preview jobs.
  - Add `tools/sign_windows_binary.py` (`signtool.exe` SHA-256 + RFC3161 timestamping), embedded Authenticode certificate-entry recording in `package_desktop_candidate.py` and optional certificate-entry enforcement in `verify_desktop_candidate.py` (not publisher trust or cryptographic signature validation), and `--public-beta` rate-limited `iroh-relay 1.5.0` configuration generation in `tools/native_peer_deploy.py`.

## Unreleased - Explicit adaptive v14 local credit admission

- Add opt-in adaptive credit admission for direct bound v14 JPEG CLIENTs on Windows/X11, retaining the original ordered ledger, reviewed maximum, byte reservation, decode fence and fixed defaults.
- Use bounded local ACK/RTT and record-limited wait evidence with hysteresis, path/background reset and final drain freeze.
- Extend the real bilateral JPEG diagnostic with longer fixed8/fixed2/adaptive8 comparisons and controller summaries.

## Unreleased - Observe ordered media receipts and refine checked JPEG decode

- Add opt-in local v13/v14 host receipt, queue, credit, transfer and selected-path RTT/counter metrics, without changing wire or authority.
- Avoid a redundant whole-image compressed copy/header pass for the fully checked restart-row JPEG path; retain bounded strip validation and full-image fallback.
- Profile real decoder stages and receipt timing in the bilateral LAN diagnostic; compare exact pixels in the isolated old/new preflight benchmark.

## Unreleased - Recycle retired presentation surfaces and qualify direct LAN JPEG

- Reclaim one bounded retired canvas only after its final external snapshot is released; avoid repeated full-keyframe allocation and zero-fill while preserving immutable snapshots, delta semantics and fail-closed publication.
- Add explicit generated JPEG bilateral private-LAN fixture with pinned ephemeral identities, real codecs, equal decode-before-ACK policy and local timing metrics across v13/v14 window limits.

## Unreleased - Explicit v14 local deadline and credit policies

- Add a stricter local 1-8 record window to direct bound JPEG CLIENTs on Windows/X11. Keep negotiated credits, ordered ACKs, consent, codec fidelity policy and legacy defaults; do not train congestion on intentional small-window backpressure.
- Reuse the cancellation-safe private Windows DeadlineTimer for explicit v14 pacing, with the existing negotiated monotonic FPS guard and joined shutdown.
- Add real authenticated QUIC cap/pacing regressions, native stop-order and CLI gates, and a controlled 1080p timer/window comparison.

## Unreleased - Full-keyframe ownership and strict v14 stream guard

- Avoid copying an obsolete same-geometry presentation canvas when a complete keyframe replaces it while a snapshot is held; preserve immutable snapshots, delta semantics and uniquely owned allocation reuse.
- Reject extra peer-initiated v14 QUIC streams and cancel affected media work without expanding credits or permissions.
- Add explicit real-JPEG v13/v14 controlled Release comparison and standalone surface-copy microbenchmark.

## Unreleased - Direct bound parallel JPEG product preview

- Add separate v14 opt-in to the existing Windows/X11 combined KVM screen lanes; persistent primary/secondary QUIC streams, one payload buffer, exact binding and extents, unchanged credit and input/3 grants.
- Require actual workspace decoder/surface acceptance before v14 frame ACK; fail closed on malformed JPEG, lane failure or wrong binding. No default change, public route or fallback.
- Add real QUIC, codec, workspace, CLI and explicit native-client stop-order tests. See PARALLEL-MEDIA.md.

## Unreleased - Parallel stripe admission and production receipt feedback

- Overlap authenticated primary/secondary stream binding after the exact v4/v5 manifest echo; preserve credit, wire and selective repair semantics. Add phase-specific admission percentiles.
- Reconcile ordered receipt priority before production capture admission, including full-window waits; do not train adaptive quality from intentional background throttling. Reject disconnected and invalid receipt queues.
- Add real bounded desktop JPEG profile-transition loopback regression with production encoder and decoder, plus receipt-priority regression over pinned QUIC.

## Unreleased - Continuous adaptive multichannel laboratory

- Combine v4 continuous credits and v3 share hysteresis in a separate v5 negotiation. Bind immutable per-record shares, bounded advisory service timing and selective repair to authenticated record streams.
- Sample nonoverlapping QUIC counter intervals over distinct healthy ordered completions; require minimum confidence, discard older assignments after policy changes and preserve irreversible retirement.
- Add real wire inversion, cutover after allocation changes, malformed control and insufficient-sample tests, p99 ACK interval and reconciled allocation metrics. Separate sliding driver, policy and tests to keep modules bounded. Preserve all 17 prior modes and production protocols.

## Unreleased - Continuous credit multichannel laboratory

- Add four isolated v4 sliding-window modes with four global credits, independent per-record QUIC streams, exact admission and binding, ordered commits and selective repair without a full batch barrier.
- Transfer directly into bounded detached payload reservations, recycle encoded buffers after ACK and reuse Compact source RGB buffers. Preserve earlier modes and production protocols.
- Report refills, out-of-order completions, owned payload capacity, actual record streams and local admission-to-ACK percentiles. Test real partial secondary FIN, missing-only replay, malformed bindings/receipts, cancellation and deadlines.

## Unreleased - Adaptive multichannel allocation laboratory

- Add isolated v3 share negotiation and four adaptive window modes for generated bytes and real Compact keyframe/deltas. Adapt canonical fragment assignment using bounded direct-path observations, completion timing, congestion/loss penalties and three-sample hysteresis.
- Reject invalid share tags/echoes, timing reports and repair masks. Preserve exact ordered commits, one global credit window, primary-only retirement, existing modes and production protocols.
- Add sender confidence/decision/fallback and reconciled assignment counters, tests for asymmetry on both authenticated connections, cutover after adaptation and fail-closed protocol cases. Split fixture configuration and summary into a separate module.

## Unreleased - Negotiated ordered-window transport laboratory

- Add isolated v2 four-credit authenticated QUIC window modes, ordered manifest admission, concurrent reversed-order canonical fragments, selective missing-fragment bitmap repair and ordered commit receipts with bounded deadlines.
- Carry actual generated 540p Compact keyframes and dependent deltas, checking decoded staged pixels against the independent RGB source before publication.
- Report bounded per-lane Iroh path observations, exact logical bytes, repair bytes/phase timing and window peaks. Preserve five earlier modes and production protocols. Windows/Linux strict gates and nine-mode loopback pass; physical LAN attempt failed at primary connection deadline. No adaptive route selection or production promotion.

## Unreleased - Bounded ordered reassembly laboratory

- Add feature-gated global reassembly limits, ordered manifests, canonical fragment extents, exact duplicate checks, selective missing-range bitmap, profile barriers, ordered codec commit and terminal cancellation/deadline handling.
- Exercise real Compact keyframe/delta dependency over authenticated QUIC streams; reject invalid codec before receipt. Test primary cut during existing repair, repeated repair receipt and lost ACK after local publication.
- No new negotiated wire or production video/input behavior, dependencies, or capture authority. Preserve prior candidates; qualify Windows and Linux transport gates.

## Unreleased - Selective recovery of a retired stripe lane

- Add explicit repair and repair-cutover generated-record modes. Retransmit only the missing secondary range on the authenticated primary; commit one complete record and one ACK.
- Permanently retire a failed secondary connection; subsequent records explicitly use the primary. Reject malformed headers, peer/group/sequence and complete content violations rather than treating them as recoverable loss.
- Add bounded startup and stage-specific handshake deadlines and an explicit endpoint-ready marker for external identity exchange. Preserve production protocols and prior candidate binaries.

## Unreleased - Bounded authenticated transport striping laboratory

- Compare one QUIC data stream, two streams on one connection, and two distinct authenticated QUIC connections in the explicit generated-record LAN fixture.
- Validate peer, group, lane, sequence and extent; assemble disjoint byte ranges concurrently with one complete-record credit and no partial publication. Reject wrong group/identity/sequence, truncated and altered data.
- Keep normal video/input protocols and desktop candidates unchanged. Add hosted regression for the opt-in fixture.

## Unreleased - High-resolution staged readback diagnostics

- Extend the explicitly bounded local generated-window pipeline with --pipeline-staged and independent --pipeline-verify (exactly 60 records).
- Reuse a single cancellation-safe deadline worker for either the next capture grant or the active staging poll; observe canceled replies before publication and retain one staging owner.
- Report staged poll wake lateness separately from nonblocking Map call time and interpoll wall time. Preserve existing production capture, codec, grants, wire and default pacing.

## Unreleased - Combined CLIENT terminal failure and screen lease fencing

- Preserve completed input worker errors and panics even when stop races cleanup; only an actually canceled task after a local cancellation request is an ordinary stop.
- Preserve prior failed screen/input lane status after reaping, and combine independent cleanup failures without claiming successful termination. Await and release both lanes as before.
- Latch a worker-observed expired or backwards screen UI pulse under the same lock as renewal; preserve an observed lease failure during a concurrent stop.
- Apply the same local outcome policy on Windows and X11 without changing grants, wire protocols, dependencies, native input ownership, capture backend or timer defaults.

## Unreleased - Pending-grant cancellation and D3D11 packed readback

- Observe cancellation of the pending fixed-pipeline capture reply independently of its deadline. Prioritize that loss over publication of a previous completion; retain the existing stop and join order.
- Copy contiguous mapped texels in one operation, append only initialized rows for padded maps, and reuse capacity without zero-filling a frame before overwriting it. Preserve D3D11 identity, pitch, extent, map lifetime and removal checks.
- Extend the native generated-texture check with exact full-HD and odd-width pixels and repeated allocation reuse. Keep the native timing mode opt-in; no combined, adaptive, input, codec, wire or permission expansion.

## Unreleased - Guarded fixed WGC host pacing

- Enable explicit --precise-pacing on the locally reviewed fixed-quality v8 WGC read-only share pipeline in the full guarded Windows build.
- Lazily arm the private waitable timer after the first authenticated matching demand and retain absolute deadlines across select cancellation. Cancel network and reserved demand before joining timer and codec/capture workers.
- In this opt-in mode, recheck the visible stop indicator on the current input desktop and latch an expired local UI pulse before capture or publication. The existing adaptive, guided, combined and default pacing policies remain unchanged.

## Unreleased - Private high-resolution capture pacing diagnostic

- Make the existing Windows private waitable timer available to WGC without enabling NVENC or CUDA.
- Add opt-in --precise-pacing for the bounded extended generated-window QUIC diagnostic. Reuse a single worker and preserve absolute-deadline response ownership across canceled select branches.
- Keep the prior Tokio pacing as the default, all production capture/permission paths unchanged, and verify the actual native timer's cancellation and shutdown. No global timer resolution changes or spinning.

## Unreleased - Reusable bounded JPEG encoding workers

- Create persistent JPEG strip workers only when an actual frame needs parallel JPEG encoding. The caller also encodes one strip; reuse the original two RGB allocations through immutable shared ownership, without copying the complete canvas to each worker.
- Share a bounded nonblocking extra-worker reservation between encoding and restart-row decoding. Keep ordinary serial JPEG when no encoding reservation is available; preserve the approved quality and protocol.
- Drain submitted work and recover shared buffer ownership before publication or cancellation, join persistent workers before returning their reservations, and compare exact JPEG bytes against the previous scoped-worker encoder in diagnostics.

## Unreleased - Bounded parallel JPEG restart-row decoder

- Decode compatible 720p/1080p baseline 4:4:4 row-restart JPEGs as independent bounded strips with the existing software decoder; join before publishing the complete validated canvas.
- Keep ordinary JPEG formats and CPU-budget-limited viewers on the same full-image decoder. Validate original geometry, scan structure, ordered restart markers and bounded reconstructed strip sizes; retain atomic failure behavior.
- Add same-compressed-record full-image/restart-row A/B timing and exact pixel comparison to the local encoder diagnostic. No codec quality, wire format, dependency, capture or permission changes.

## Unreleased - Sustained owned-window pipeline diagnostics

- Extend the explicit Windows WGC generated-window/QUIC loopback diagnostic with a bounded 60-1200 record run, keeping the short serial/overlap and fidelity comparisons separate.
- Measure capture-start to validated changed-frame decode age on a single monotonic clock, receiver elapsed time and changed decodes per complete second, retaining zero-count seconds and excluding incomplete trailing intervals.
- Preserve all production capture/transport/input/approval paths and their budgets. The extended diagnostic uses only its owned generated window, ephemeral pinned loopback endpoints and a finite lifetime; decode metrics are not display presentation or WAN latency.

## Unreleased - Confirmed input termination and connection guidance

- Propagate missing input End acknowledgments as failures and close the combined workspace. Never convert a failed End into a successful End during cleanup.
- Prevent the single Windows CLIENT viewer from rearming after uncertain activation, release or forwarding; retain multi-device ownership barriers and clean up all lanes.
- Show contextual idle, connecting, screen-only, binding-required, ready, stale and failed guidance. Distinguish an unconfirmed input stop from an ordinary route error and direct the operator to stop input locally on the CLIENT.
- Exercise real pinned loopback End ACK loss and existing independent stop/handoff tests on native Windows and isolated X11. Preserve wire format, timeouts, approval and Android state.

## Unreleased - Grouped device home and reviewed link management

- Organize BASE, CLIENT and HYBRID homes into up to four role-aware action groups. Keep every existing capability and display only compatible saved-route choices, including the two-CLIENT minimum for native spatial KVM.
- Add foreground saved-link management with complete identity, direction and route review; revoke exactly one reviewed local grant or cancel exactly one outstanding invitation under the exclusive authenticated vault.
- Keep opposite-direction grants, role, local identity and replay receipts intact. No live revocation, remote mutation, additional permissions, automatic discovery or network session.
- Reuse the separate verification/confirmation gesture and show a local vault-busy/error message instead of silently closing the launcher.

## Unreleased - X11 spatial KVM presentation efficiency

- Pack native X11 canvas rows into reusable typed pixels, with the common RGB visual fast path and exact byte-order/channel-mask conversion. No unsafe code or dependency changes.
- Present only the restored/current dirty rectangle for physical transition animation, retaining the complete validated offscreen pixmap. Full renders still update real owner/status/layout changes.
- Keep the 100ms physical motion watchdog and acknowledged release/activation rules unchanged. Report the local stop reason on return to the SAFE spatial map after confirmed release.
- Validate native partial pixels, untouched neighbors, repaint persistence, invalid regions, exact byte order and native Xvfb traversal. Android remains deferred.

## Unreleased - Guided combined desktop and spatial KVM

- Add role-aware Control Devices and Allow Control to the graphical home for the full Windows and native X11 combined builds. Reuse existing independent screen and keyboard/mouse engines and safe workspaces, including multi-CLIENT layout.
- Add explicit guided private LAN, direct native P2P and opt-in native spatial BASE route selection. Review every pinned CLIENT, complete canonical HTTPS origin, and both LAN ports; retain an advanced input-port option without changing saved grants.
- Reopen and authenticate the profile under both existing session leases, fence local identity/role, require v13/input3, and retain both independently authorized capability lifetimes. Preserve interactive CLI entry checks and existing legacy routes.
- Strengthen the existing Windows combined CLIENT indicator with input-desktop visibility and nonrenewable local UI expiry. X11 retains its native local grant and panel checks.
- Preserve Android Preview.25; physical Android qualification is deferred while the test device is unavailable.

## Unreleased - Guided Windows CLIENT internet direct screen

- Offer Share My Screen / Internet Direct P2P from the full Windows guided home only for a receiving role with an inbound pin. Review the complete explicit TLS rendezvous origin, BASE identity, primary display and WGC-only read-only profile.
- Reuse the existing screen runtime, pinned direct Iroh admission and bounded v13 display binding. Register only screen ALPN; no input permission, silent relay or LAN fallback, or new dependency package/version.
- Add a sampled Windows input-desktop/visible-window guard and latched one-second local UI lease; cancel before registration and capture/publication on observed loss. Revalidate display identity and scale.
- Validate exact route policy, generated native indicator, LAN compatibility and existing screen worker. Portable/X11 guided native hosting and physical WAN remain gated.

## Unreleased - Guided desktop CLIENT sharing

- Add role-aware Share My Screen / LAN to the guided desktop home, with paired BASE selection, active private local IPv4 selection, explicit display/backend review and one read-only v12 session.
- Reuse interface selection in signed LAN enrollment, with optional explicit alternative port and revalidation. No automatic external route discovery.
- Extract the existing screen Host engine into one shared runtime for terminal and graphical entry; preserve CLI options and consent, add cancellable listener registration and a labelled local stop indicator.
- Latch observed cancellation and recheck reviewed network/display before capture; full Windows input-enabled build rejects a hidden/minimized sharing indicator.
- Separate local ReleaseClick policy from the standalone media renderer, restoring dependency-free strict media tests. Reuse if-addrs 0.15.0 already present in the lockfile.

## Unreleased - Guided desktop screen home

- Connect the graphical setup/pairing launcher to the existing screen-only workspace. Offer private LAN and explicit native P2P choices based on saved outbound grants, with up to eight pinned devices.
- Add full graphical route and identity review, typed HTTPS rendezvous input, visible connection preparation, cancelable endpoint registration and return to the locked home.
- Share the focused complete-click gate across forms, selectors and screen overview; avoid unnecessary static form redraws.
- Reuse the existing bounded v12 LAN / v13 native screen worker, receiver limits and independent lifecycle. No input grant, implicit connection, new permission, dependency or wire change.

## Unreleased - Guided desktop pairing wizard

- Add a graphical first-run identity and role-specific signed pairing wizard on Windows/X11, with hidden local password entry and explicit typed card/offer/reply paste.
- Reuse full-identity review, canonical QR and encrypted signed v1/v2 vault operations; copy public/signed codes explicitly and exclude Windows clipboard monitoring where supported.
- Add package launchers and executable-mode validation; preserve all previous CLI and session actions.
- Pin text-only arboard 3.6.1 for desktop-preview; six new lock packages, no existing version updates or Android dependency changes.

## Unreleased - Android preview.25 guided connection and pairing

- Make secure signed pairing the primary connect action and guide BASE and CLIENT separately.
- Display the canonical public BASE connection card as a QR, with accessible copy and bounded role-specific image import.
- Group inbound device controls into immediately visible LAN actions and explicitly expanded internet/direct P2P options; preserve manual pairing and all scopes.
- Show the signed offer/reply next step and remaining display lifetime.
- Add physical connection UX and complete signed v2 exchange regression using isolated temporary Rust vaults and generated QR images.

## Unreleased - Android preview.24 one-shot OS consent results

- Correlate each MediaProjection permission request to its own nonrecycled process-local request code; reject delayed or duplicate returns and expire approval before transfer.
- Add an explicit owner-assisted denial-only physical acceptance path with strict idle and app-local checkbox assertions. No screen stream is admitted.
- Verify the Preview.23 physical debug/test pair and record local lifecycle and codec evidence without claiming actual rotation or WAN qualification.

## Unreleased - Android preview.23 reviewed display lifecycle

- Require reviewed full default-display geometry before and after OS consent for LAN and native capture, with continuous capture-boundary and display-event checks.
- Consume optional canvas/navigation approval when requesting OS consent; retries require fresh selection.
- Add local device screen lifecycle regression and stricter compiled geometry policy tests, with opt-in verification of the new fixture.

## Unreleased - Preview.22 physical Android qualification

- Verify the exact installed ordinary Android candidate and bounded local physical fixtures with strict evidence and cleanup checks.
- Locate the paired screen action using bounded app-only dashboard scroll; never automate physical system consent.
- Add Python acceptance regressions to Rust and Android CI; record actual physical LAN app input and owner-approved screen preview measurements without claiming WAN or production qualification.

## Unreleased - Preview.22 qualification follow-up

- Verify exact hosted Rust, Android and portable desktop CI artifacts and candidate manifests; preserve earlier candidates.
- Record local regression results and physical Android ADB blocker without claiming device-runtime certification.


## Unreleased - Android preview.22 capture fencing and acceptance

- Recheck local capture authority before every successful portable JNI response, including Repeat, NoUpdate and End.
- Propagate combined screen cleanup failure to the native group owner instead of reporting normal lane success.
- Add explicit generated dual-lane Android JNI acceptance, exact pixels following app-canvas End, eight app-only records, disposable identity and strict result validation.
- Verify instrumentation package/runner/target precisely and describe the combined app scope in candidate metadata. No new permission, dependency or JNI export.

## Unreleased - Android preview.21 combined app runtime

- Add typed combined reservation, exact matching native peer/origin review, one exclusive vault/endpoint and independent screen/canvas cancellation.
- Add separate attached JNI blocking workers, independent projection cleanup and fail-closed group cleanup on unexpected adapter failures.
- Add Android combined consent UI with separate canvas approval and system screen permission, distinct Stop controls and no navigation/system injection.
- Add optional separate read-only BASE viewer via native-canvas --with-screen for Windows and X11, retaining focused pad input and one endpoint; owner menu option 15.
- Add combined runtime, CLI and compiled device consent regressions; preserve prior standalone capabilities and permission/locked dependency set.

## Unreleased - Android preview.20 shared native app transport

- Introduce a separate native app capability family and shared endpoint routing for independent v13 read-only screen and native canvas; existing Android single-scope workers use it. No physical input registration or implicit combined approval.
- Preserve consumed app admissions when an unused sibling expires, and close canceled pending admission connections.
- Extract Android input session worker and notify the exact local approval only after endpoint bind, with an explicit ready status.
- Extend generated Android acceptance to explicit native P2P or LAN, both wheel axes, actual endpoint readiness and strict instrumentation completion; add real shared-endpoint QUIC and HTTPS lab regressions and CLI rejection tests.

## Unreleased - Android preview.19 app canvas local delivery fencing

- Bind each JNI input callback to a unique revocable local approval; reject stale or expired queued delivery and isolate cleanup across sessions.
- Extract the pure Kotlin canonical input reducer, separate vertical/horizontal scroll and avoid redraw for heartbeats.
- Use shared native UI tokens and scrollable consent review; collapse setup during control and preserve local Stop.
- Add compiled host JVM regression coverage and an explicit no-network real View lifecycle instrumentation fixture; preserve the existing LAN fixture and native protocol.

## Unreleased - Android preview.18 native app canvas

- Add a separate native-canvas/1 input-only ALPN and handshake, pinned direct-path admission, bounded acceptance and exact 60-second scope without physical display binding.
- Add Android native app-canvas consent alongside the LAN action, with existing foreground/cursor/Stop/release policy and unchanged exclusive session ownership.
- Integrate the one-client native focused pad on Windows and X11, with no geometry/spatial/video or relay fallback. Add explicit read-only and canvas options to the owner menu.
- Add real QUIC/identity/CLI regressions and an isolated HTTPS rendezvous outage canvas fixture; no new permission, dependency or JNI symbol. Physical Android WAN and system-wide input remain open.

## Unreleased - Android preview.17 native screen and desktop read-only workspace

- Add explicit native-workspace for Windows/Linux screen-only bound v13 viewing; no input lane, address fallback or automatic reconnect.
- Add independent Android native screen approval, fresh default-display binding, direct-path admission, geometry revalidation at capture boundaries and local cancellation; preserve LAN screen and app-canvas input.
- Reject mismatched packaged native libraries against the exact generated or reproducibly NDK-stripped output; record per-ABI digests and source state observed during validation.
- Add generated pinned-QUIC exact-pixel and denied-input regression, and host JVM native-display review checks. Physical native Android/WAN and signed distribution remain open.

## Unreleased - Android preview.16 native P2P diagnostics

- Add an explicit fixed-message direct native diagnostic ALPN for Windows, Linux and Android; isolate it from screen and input capabilities, require an approved HTTPS rendezvous and verified paired identity.
- Integrate Android identity-only signed v2 pairing, QR import/display and an explicit foreground diagnostic route with existing vault/approval/cancellation policy.
- Preserve LAN modes, existing Android media/input scope and permissions; native Android media and input are not yet enabled.

## Unreleased - input cancellation fencing and native outage qualification

- Close a pending input command's wire connection on external cancellation or failure; permanently fence locally usable ownership and invalidate its native admission without replaying events.
- Test real QUIC cancellation while retaining the controller and withholding an input acceptance. Extend the isolated HTTPS rendezvous outage fixture with the production input/3 API, held key/button state, heartbeat acknowledgments and endpoint shutdown under the existing interactive budget.
- Preserve the distinction between local fencing, acknowledged remote release and raw QUIC idle close timing.

## Unreleased - irreversible native direct-lane admission

- Carry a sticky per-connection native path authorization through routed screen and input workers; invalidation or observer loss cannot be reversed by a later direct snapshot.
- Recheck the local authorization at input acceptance/ACK and media capture/transmit/presentation boundaries, without extra network probes or automatically rearming input.
- Add pinned QUIC regressions for admission loss during input acceptance and after capture, independent sibling completion, and isolated rendezvous/network-change/endpoint-loss coverage. Preserve existing legacy and explicitly selected relay policies.

## Unreleased - native identity-only pairing

- Add signed v2 native peer invitation and acceptance with explicit route intent, no address or port, and separate signature domains. Preserve original v1 signature bytes and existing encrypted schema-1 vault records.
- Integrate native-only grants into Windows and X11 combined and spatial KVM launch, worker routing, graphical approval and route-aware device selection. Keep native route admission explicit and reject address-mode reuse.
- Preserve local bilateral approval, pinned identity, replay protection, direct-only media/input admission and independent capability revocation. Reject unsupported v2 enrollment on the current Android LAN-only implementation.
- Add strict malformed-route, downgrade/version-confusion, QR/selector, CLI, encrypted persistence and replay regression tests; no dependency or lockfile changes.

## Unreleased - two-device online lane lifecycle

- Wake the online router immediately when a pending local capability receiver is revoked, without consuming another connection attempt.
- Add two real-network fixture scenarios: screen completion followed by independent input, and input disconnect with an exact owned key/button memory release plan while video continues.
- Include an optional local owner-operated Windows acceptance menu, with a verified executable hash, separate test vault, signed pairing workflow and explicit LAN/online selection. Never supply credentials or consent automatically.


## Unreleased - explicit Windows online screen and input

- Add explicit HTTPS relay-only routing with one registration per identity, pinned QUIC and separate v13 screen/input/3 capability lanes, preserving direct LAN defaults.
- Integrate single-CLIENT online selection into the existing locally approved combined dashboard and SAFE viewer. No automatic relay, unattended access or public release.
- Add an opt-in paired network fixture: actual two-Windows relay exchange passed exact generated Full HD pixel comparison and ordered memory input; direct private connection across the current two subnets timed out. Real personal desktop approval and input remain to be qualified.

## Unreleased - optional native X11 CLIENT transition cue

- Share the accepted-input one-shot arrival/release gate with Windows. Enable optional local FULL/REDUCED/OFF on the bound Linux CLIENT and standalone host; default OFF.
- Render a clipped expanding/contracting X11 SHAPE ring with empty native input region, transparent center, stop-window exclusion and separate latest-only visual worker/lease. No capture, focus request, pointer warp, new permission or visual I/O on the input ACK path.
- Test native click-through, focus preservation, protected stop bounds, expiration, revocation, accepted native event mapping and CLI admission. Correct physical fixture to require the exact canonical one-pixel-inset first Move rather than extreme screen coordinates.


## Unreleased - native X11 foreground physical KVM preview

- Enable the existing atomic topology-store tempfile dependency in the X11 feature; no lockfile or new package.
- Add a separately armed native managed fullscreen physical surface; verify exact approved root, focus, neutral input and scoped native pointer warps. Reuse the shared physical edge and relative virtual pointer core; core X11 pointer displacement is not raw input.
- Integrate KVM with the current SAFE reviewed map and existing bound input/3 lanes. Guard release, activation and initial Move ACKs; no cross-owner motion replay or held chord transfer. On ordinary stop destroy the source before release, on uncertainty cancel all input workers.
- Share the bounded local acknowledged Black Hole cue renderer and preference. Add dedicated Xvfb surface and two-CLIENT physical handoff fixtures. No global hook/grab, forced focus, new listener or Wayland fallback.


## Unreleased - native Linux reviewed spatial layout

- Add SAFE-only native X11 LAYOUT and MAP/CARDS controls for the combined multi-CLIENT BASE; drag authenticated CLIENT rectangles, snap to nearby edges, reject overlapping drops, require a connected topology and explicit save.
- Share the existing identity-bound topology store and portal preference enum with Windows; preserve the format, read-only dimensions, role boundaries and previous modes.
- Invalidate drafts and reviewed maps on changed full native observation, missing lanes or fresh binding nonces; map selection never grants or arms input. Add native Xvfb review/drag/save/navigation/invalidation fixture and pure geometry/preference regressions.


## Unreleased - native bound Linux combined BASE

- Add explicit Linux `control-desktop --bound-display` for up to eight paired CLIENTs, independent screen/input lanes and a single acknowledged foreground owner.
- Reuse the bounded v13 decoder, toolbar, exact matching display binding and geometry epoch; present the canvas through a checked native XCB pixmap on the existing ordered focused XKB event source.
- Validate entire ordered input batches and exact projected content geometry before forwarding; local-only controls, fresh ARM, release ACK before another owner, and fail-closed lost ACK/focus/visibility/geometry handling.
- Add disposable native Xvfb presentation, ordered-input/mismatch/ownership and CLI fixtures. Preserve Windows and standalone Linux modes; no global capture or Wayland fallback.


## Unreleased - native bound Linux combined CLIENT

- Add one native XCB CLIENT review/stop panel for explicit v13 screen and input/3 with one fresh approved RandR assertion, independent local scopes, irreversible revocation, visibility and UI lease checks.
- Add direct checked native-root capture after authenticated demand; validate actual TrueColor channel masks, byte order, payload and geometry before publication, reuse the existing shared Rust software encoder and QUIC screen worker.
- Preserve standalone input/1, input/3 and desktop modes; no implicit Wayland or legacy combined fallback. Add isolated Xvfb actual generated root capture, native approvals and independent stop fixtures plus shared-bound QUIC acceptance tests.

## Unreleased - Linux X11 native-pixel input/3

- Add read-only RandR output observation (identity, root/mode geometry, rotation, current/pending transforms, panning, primary and optional physical millimeters). Reject ambiguous/changed or nonidentity display configurations; no fabricated toolkit DPI.
- Enable explicit locally approved input-only input/3 host and focused X11 BASE with pinned current display metadata, no legacy discovery or downgrade. Preserve input/1. Require initial Move ACK before owner promotion.
- Add isolated Xvfb actual native geometry/primary invalidation, stop/release and QUIC input/3 fixtures; document current scope and physical qualification boundary.
- Present a bounded eight-device X11 roster with current authenticated geometry, SAFE/ACTIVE owner state, readiness and ended states. Block selection using unpresented/stale bindings or an observed held F-key across roster replacement; redraw only on state changes.

## Unreleased - physical transition feedback

- Apply saved FULL/REDUCED/OFF to the physical capture panel and native return-to-BASE cue. Show an ACKed entry marker, not a synthetic live cursor.
- Add expanding arrival and contracting accepted-release phases to the optional Windows CLIENT cue, clip visible native pixels to the reviewed monitor and hide on invalidation/cleanup.
- Keep optional native cue failures out of input ACKs; reuse bounded generated local patches and avoid any additional delay or overlay over an active capture window.
- Qualify native no-focus-change/expiry fixtures, negative-origin clipping, normalized panel coordinates and restoration. Physical device handoff remains unqualified.

## Unreleased - integrated spatial layout and physical-edge phase

- Reuse the identity-bound authenticated display editor and persisted topology in the unified Windows control workspace; provide proportional map/card navigation with inert gaps.
- Admit the compact foreground Raw Input physical KVM phase only from a SAFE workspace with current reviewed input/3 bindings. Reuse the existing physical edge, pointer, and ordered ACK engine; pause visual interaction while it owns input.
- Destroy the foreground source before bounded stop acknowledgment; never promote another owner after failure. Release the selected owner before unrelated passive End waits on workspace shutdown.
- Cancel layout review or physical control if the parent workspace closes/minimizes; reject wheel activity during handoff. Preserve all standalone modes and portable codecs.
- Package the current KVM and setup documentation with native desktop candidates.

## Unreleased - multi-CLIENT control workspace

- Extend the Windows unified selector to eight paired identities and add a single overview with independently started screen/input lanes, thumbnails and explicit safe selection.
- Reuse one composite canvas, retain independent workers, and prioritize the selected screen; never start or arm a lane by selecting a card.
- Require acknowledged release before changing owner; stop the workspace if input ownership becomes uncertain.
- Invalidate the painted input mapping on decoder geometry epoch changes, including during activation acknowledgment; require a new arm after screen stop.
- Add pinned QUIC negative binding/ALPN tests and native generated multi-CLIENT owner-switch/lost-ACK fixtures. No new wire formats or dependencies.

## Unreleased - authenticated display binding

- Add explicit v13 bounded media and input/3 canonical session display binding, echo before capture/input, preserve previous ALPNs and record formats.
- Bind both locally approved Windows CLIENT lanes to one fresh primary display assertion; BASE requires exact live match, disables manual override and retains explicit ARM INPUT.
- Verify generated pinned loopback binding, mismatch, echo and native BASE/CLIENT lifecycle fixtures.

## Unreleased - unified Windows CLIENT dashboard

- Add independent screen/input review, one vault unlock and one visible stop-only CLIENT window, no new permission while sessions run.
- Target the same locally verified primary display, reuse native input/arrival cue and existing ordered software media engine on a separate capture worker.
- Qualify generated native dashboard and real pinned dual-lane loopback both stop orders. No new wire formats or dependencies.
- Split desktop diagnostics and session builders internally to correct the reproduced full-feature Debug CLI stack overflow without changing public command names.

## Unreleased - unified Windows BASE control window

- Add single paired CLIENT selector, independently initiated screen and input/2 lanes, single vault unlock and separate stop controls.
- Add composite 1920x1080 presentation, content-only coordinate mapping, explicit primary review/arm, stale/focus/geometry guards and bounded independent release.
- Reuse existing ordered screen decoder and input worker; qualify native generated UI and actual pinned loopback workers in both stop orders. No new wire formats or dependencies.

## Unreleased - independent simultaneous desktop capabilities

- Add typed read-only shared profile leases with an exclusive lane for screen and for input; retain original exclusive mutation lock.
- Use separate desktop capability reservations and session-only alternate input port, preserving the same identity, grants and wire protocols.
- Verify cross-process locking and real same-identity QUIC coexistence, including independent stop in both orders.
- Fix the reproduced Windows full-feature CLI stack overflow by flattening an internal desktop command group; preserve all public command spellings and flags.

## Unreleased - Raw Input and compact control

- Add optional foreground relative mouse Raw Input with bounded ordered samples, exact owned registration, and deterministic cleanup.
- Add optional compact control surface, preserving BASE desktop visibility and existing full-screen polled mode.
- Qualify fixed packets, ordered first-edge geometry, native registration lifecycle and compact physical rectangle; no hardware input or global capture certification.

## Unreleased - physical desktop edge handoff preview

- Add opt-in Windows physical-edge handoff with a temporary owned foreground source, exact DPI geometry, local confirmation when Windows refuses focus and bounded stop/session guards.
- Add relative virtual pointer, acknowledged peer switching and coordinate return to BASE. Preserve input/1 and input/2 wire formats and all earlier modes.
- Validate generated two-CLIENT loopback transitions and native small-window geometry; physical input acceptance remains open.

## Unreleased - physical edge calibration and native arrival cue

- Add DPI-correct native physical cursor/monitor metadata and a bounded read-only shared-edge intent detector.
- Add explicit Windows edge-check against saved topology; visible stop, no input authority or network.
- Add optional local native input/2 arrival portal after first accepted movement, reused premultiplied surface, nonactivating click-through popup.

## Unreleased - authenticated input/2 display geometry

- Add an explicit geometry handshake and distinct LAN announcement tag; retain the exact input/1 wire and authorization boundary.
- Populate read-only CLIENT dimensions from current pinned sessions, require every selected host, validate saved topology against received geometry, and cancel on detected monitor changes.
- Preserve offline manual geometry and prior candidates. Qualify malformed metadata, version isolation, identity pinning and actual QUIC handoffs.

## Unreleased - DPI-aware topology and geometry pad

- Add bounded oriented pixel geometry, effective scale, proportional viewport, exact shared-edge tracing and snap validation.
- Add native Windows offline topology editor, identity-bound local persistence, real BASE metadata and explicit CLIENT confirmation; retain the earlier grid.
- Add opt-in focused geometry KVM with acknowledged release, neutral dwell, guarded activation and exact initial entry coordinates; no global hook. Qualify native generated editor and real two-host loopback handoffs.

## Unreleased - Android preview.15 and screen selector

- Integrate the existing signed offline invitation protocol with native Android review, encrypted vault rechecks, QR display and bounded selected-image QR import. Preserve all permissions and independent session consent.
- Pin QR decoder artifact/POM hashes and original notices, verify exact native and JVM candidate dependency graphs.
- Extend the shared device picker to screen-only desktop workspaces without scanning input advertisements or changing receiver ceilings.

## Unreleased - LAN input discovery and device selector

- Add bounded batch discovery for locally paired devices and separate opt-in input-specific DNS-SD announcements.
- Add a native Windows selector with pagination, selection limit, Refresh and explicit Continue into the SAFE spatial workspace.
- Retain pinned identities and private saved-route candidates; reject unknown identities, wrong capabilities and public routes. No new grants or persistent background scans.

## Unreleased - graphical signed pairing

- Add native desktop review and complete signed QR windows for invitation issue, acceptance and confirmation; display public connection cards separately as unsigned.
- Require distinct focused verification and approval actions, reject mixed/held input and recheck expiry; preserve existing vault authority and terminal mode.
- Verify exact QR raster/quiet zone, signed exchange/replay, unattended CLI rejection and generated native Windows presentation.

## Unreleased - persistent spatial KVM and Preview.14 UX

- Add named Windows spatial device cards, local START/STOP, portal intensity and RESET; save and restore the arrangement by authenticated identity set in SAFE.
- Add Android native dashboard, card-first pairing, collapsed connection details and independent screen/input actions. Corrected Preview.14 passes dedicated emulator acceptance; physical runtime and signing remain open.
- Validate bounded canonical layout files and exact slot coverage; preserve all input authorization and ordered release barriers.

## Unreleased - Android preview.12 portable motion

- Adapt dense-motion JPEG quality using measured encoded payload and existing receipt pressure, with bounded recovery and a soft nominal target. Preserve exact lossless eligibility for sparse UI.
- Refresh the complete Compact base when returning from a lossy epoch to sparse motion; reuse the Windows JPEG output buffer without exposing failed decodes.
- Add deterministic physical generated-motion A/B and bounded offline native AVC admission diagnostics. Retain strict v9 validation; no new remote AVC/input authorization or permission.

## Unreleased - Android preview.11 entire-display navigation

- Add a separate explicit 90-second entire-display read-only sharing scope, preserving the 15-second default preview and requiring fresh local system consent. Bound navigation by authenticated capture demand, visible notification, screen-lock/task/rotation and service lifecycle checks.
- Add an opt-in standalone offline navigation test APK and real owner-assisted Android-to-Windows video/WebView/Calculator acceptance with per-phase counters.
- Retain the portable Compact/JPEG path, unchanged permissions/dependencies and unsigned distribution candidates. ADB test input is independent of IntraLink remote input.

## Unreleased - Android preview.10 read-only screen preview

- Implement an independently approved, foreground-only Android 12L+ MediaProjection source for the existing v12 Compact/JPEG viewer, with bounded direct RGBA buffers, reusable Rust canvases, peer identity recheck and local cancellation.
- Qualify actual physical Surface/ImageReader, JNI/Compact/QUIC integration, local JPEG colors and MediaTek 1080p60 configured encoder on generated pixels. Real MediaProjection and graphical presentation still require operator acceptance.
- Retain exact normal APK/AAB candidates and unchanged permissions/dependencies; no remote input or release signing.

## Unreleased - physical Android/Windows LAN acceptance

- Add owner-selected ADB instrumentation and a Windows peer example for actual private-LAN JNI/QUIC probes with fresh identities, temporary encrypted vault, revocation and lease cleanup.
- Add explicit non-distributable lan-fixture feature for generated 1080p Compact v12 traffic and complete RGB reconstruction across physical devices. Disable Release variants in fixture builds and reject fixture exports in distribution packages.
- Qualify physical ARM64 native software decode and two real 60-frame Android-to-Windows media sessions. Preserve ordinary preview.9 APK, previous candidates and documented reverse-direction UDP blocker.

## Unreleased - AVC negotiation and preview.9 native decoder qualification

- Add canonical bounded exact operating-point negotiation over pinned-identity Iroh QUIC, with independent confirmation, explicit rejection and separate loopback-only ALPN. No capture or decoder authorization.
- Add a one-shot local MediaCodec sync-frame request after a complete observed reference chain, with bounded post-request IDR observation. No remote input or media exposure.
- Qualify an actual Android software AVC decoder in instrumentation against the preserved generated fixture, comparing recovered planar YUV hashes and sampled colors. Keep fixture and test harness out of runtime APK/AAB.
- Restrict the optional Linux CI FFmpeg package installation to the signed Ubuntu archive, avoiding unrelated third-party repository failure.

## Unreleased - bounded AVC producer and preview.8 format observations

- Add two-picture bounded Rust AVC producer with loss/age/GOP recovery, fresh validated IDR, real PTS ordering and bounded keyframe requests. Reuse existing strict diagnostic packetizer and QUIC demand/receipt path; no wire change.
- Add local exact operating-point selection with independent endpoint ceilings and bounded SPS prefix observation. Verify original and recovered generated AVC with a CPU-only external development decoder, including exact decoded bytes and color samples.
- Observe actual Android MediaFormat/CSD SPS geometry/profile and PTS intervals through bounded JNI. No screen recording, remote transmission or decoder authority. Add native and emulator checks for these observations.

## Unreleased - Android preview.7 direct AVC observation

- Borrow bounded direct MediaCodec output buffers synchronously through JNI to the shared Rust NAL framing parser; retain numeric metadata only, no captured bytes or network transmission.
- Report actual observed picture-buffer rate, IDRs, config, partial/unparsed buffers, key flags and PTS separately from configured FPS. Preserve local system consent and mandatory cleanup.
- Execute actual API 36 x86_64 emulator JNI and local screen encoder tests. Add dedicated-emulator consent acceptance tool; physical runtime and public distribution remain unqualified.

## Unreleased - bounded AVC producer and candidate verification

- Add shared Rust AVC Annex B/length-prefixed NAL packetization with immutable parameter sets, AUD/IDR normalization and existing v9 structural checks; use one reusable record buffer and the authenticated diagnostic demand/receipt path. No remote Android video capability or new wire protocol.
- Verify six preserved native generated AVC access units for exact NAL payload fidelity. Add independent desktop candidate archive, source documentation, SHA-256 and feature inventory verification to candidate CI.
- Linux X11 corrected native Xvfb and combined candidate CI passed; Android preview.6 build/package CI passed. Both candidates downloaded and verified; physical and signing gates remain open.

## Unreleased - Android local capture diagnostic

- Add non-exported local moving-fixture Activity and non-sticky mediaProjection foreground service, with explicit OS consent, visible notification/Stop and bounded worker cleanup.
- Select real AVC Surface encoder capabilities, hardware optional, with aligned 1080/720/540 profiles and configured 60/30/24 fps. Release encoded buffers immediately; local metrics only, no network stream or stored images.
- Add exact manifest checks and compiled Kotlin host geometry/lifecycle tests; advance Android candidate versionCode to 220006. No physical Android encoder qualification claim.

## Unreleased - Linux X11 focused BASE

- Add native focused XCB controller pad with physical XKB events and per-client detectable repeat, preserving ordered short taps and mouse transitions.
- Share the existing bounded QUIC slot workers, target validation and vault lock with the Windows controller. Require neutral local input, release/activate ACK and post-ACK window checks; disconnect on observed focus/boundary loss.
- Correct X11 window-manager atom creation and test native input receiving and source boundaries in isolated Xvfb. Linux manual F1-F8 selection only; no global hooks, Wayland or physical screen-edge claim.

## Unreleased - native Linux X11 input host

- Add opt-in XCB/XTEST receiving adapter with XKB physical positions, single-monitor RandR geometry, checked input requests, visible local stop and owned-state cleanup.
- Share the approved input host transport and CLI lifecycle with Windows, leaving the Windows focused controller pad unchanged.
- Add native Linux isolated Xvfb and CLI qualification workflow; no Wayland or Linux controller support claim.

## Unreleased - Android diagnostic pairing

- Add explicit Android directional pairing, saved peer dashboard, revocation and one-shot private IPv4 QUIC diagnostic using the existing pinned-identity transport.
- Add process-wide single-use reservations, activity-pause cancellation and local Stop. No screen or input authorization, public routing, automatic discovery or reconnect.
- Extend host-side real QUIC tests and JNI instrumentation; enforce exact APK permissions and packaged JNI exports. Repair Android CI SDK provisioning.

## Unreleased - Android local onboarding

- Add Kotlin Android app with the shared Rust encrypted identity, role and naming operations, ABI-specific JNI builds and explicit no-backup policy.
- Add real JNI instrumentation test, localization resources, safe insets, optional authorized signing and package validation.
- Add Android candidate CI, native/JVM dependency notices and separate signed debug/unsigned release candidates. No Android remote transport or production release claim.

## 0.22.0-preview.3 - Windows input queue and native regression

- Bound queued input age and coalesce only replaceable unsent pointer motion; preserve held-key, drag, wheel, focus and acknowledgment barriers. Cancel pending sink acceptance when authenticated transport closes.
- Pass six native video regression gates on the preserved exact portable binary; retain prior automated test evidence. No physical KVM, Linux/Android distribution or production certification claim.
- Document BASE/CLIENT terminology, independent permissions and platform status.

## 0.22.0 — shared endpoint and full application validation

- Refine fixed-v8 overlap scheduling with single-use monotonic capture-start grants, early bounded demand reservations, a single foreground deadline gate and per-stage local timing. Preserve credit, consent and pixel integrity checks.

- Replace the visible high-entropy alternating pipeline diagnostic with a calm labeled scene; add independent full-canvas captured/decoded RGB comparison with local corruption and channel-swap regression tests. No production codec or wire change.

- Add opt-in fixed-v8 ordered capture/encode overlap, with at most two reserved local demands sharing existing credit, a one-worker stateful encoder lane and foreground-controlled publication/cancellation. Add generated dense-window QUIC loopback comparison; no wire change or speculative display readback.

- Add opt-in bounded two/four-worker JPEG encoding using standard restart markers, exact serial/parallel decoded-pixel regression checks, and local production stage timing. Preserve default serial path, 4:4:4 sampling, quality and record limits.

- Optimize the portable JPEG writer with optional AVX2 runtime dispatch, bounded output-buffer reuse and preserved 4:4:4 sampling/quantization; avoid provably infeasible duplicate Compact keyframe work. Keep the existing decoder and protocol.

- Add opt-in measured automatic Host capture/backend and output ceiling selection using a locally generated window and production software encoding. Preserve explicit backends, snapshot default, consent, identity, wire protocols and CPU baseline.

- Measure independent concurrent CPU decoder cohorts for 1-8 selected slots; share immutable fixtures, keep decoder/canvas ownership separate, and derive receiver limits from observed parallel frame/batch periods, not serial division. Preserve per-device ceilings and v12 wire.

- Add opt-in local CPU decoder calibration to recommend bounded v12 receiver profiles, including workspace slots. Add vendor-neutral exact-adapter D3D11 inventory and independent generated 1080p NV12 conversion verification; no automatic native codec enablement or wire changes.

- Add opt-in v12 bounded profile intersection with receiver height/FPS ceilings and independent workspace per-device overrides. Split version-specific handshakes from the shared transport. Preserve existing wire formats and authorization.

- Add opt-in v11 authenticated software capability selection and exact confirmation before capture; preserve v8/v10 and isolated v9. Retarget optional WGC GPU output at adaptive geometry transitions without changing capture source/device.

- Add opt-in v10 software adaptive geometry with separate ALPN, explicit approved ceiling, complete-keyframe transitions, local hysteresis, and safe ordered single-view/workspace presentation. Preserve the fixed v8 and isolated v9 modes.

- Default the Host to 1080p and adapt JPEG quality using bounded receipt-pressure hysteresis, with a local fixed-quality opt-out. Keep v8 geometry, exact tiles, and authorization unchanged. Validate the independent CPU feature set without NVIDIA codec dependencies.

- Separate the optional native presenter from decoder state; add a developer-only restricted headless worker for startup, CUDA capability and fixed native-generated 1080p decoding. No remote bitstream, permission, wire format or dependency changes.

- Shared outbound-only endpoint and independent view cancellation. Full Windows combined-feature Clippy and 114 tests passed; sysinfo 0.40.4 resolves dependency conflict. See [APP-VALIDATION.md](docs/APP-VALIDATION.md).

## 0.21.0 — authenticated transport and multi-host integration

- Fix eight existing async-test address lifetime errors; use stable borrowed slices in the new integration test as well.
- Add a three-host integration test using signed bilateral invitation grants, one controller endpoint, actual QUIC loopback streams and real Compact encoder/decoder. Verify each host reconstructs its own exact pixels, with foreground/background priorities.
- The isolated Windows workspace passed 93 tests and Clippy with warnings denied. See [TRANSPORT-VALIDATION.md](docs/TRANSPORT-VALIDATION.md).
- Add a test-only workspace dependency on the existing vault crate. No runtime dependency, remote privilege, or protocol changes. Native GUI and end-to-end performance remain separate validation gates.

## 0.20.0 — authenticated vault updates and real cryptographic validation

- Require a successful authenticated read of the existing vault before replacing it, and reject a change of installation identity or role. Preserve ciphertext on wrong passwords, mismatched identity and corruption.
- Add two regression tests for failed saves. Run the real vault library tests and isolated core/vault Clippy gate on Windows with pinned Iroh 1.5.0 and actual cryptographic crates.
- No new dependencies, remote permissions, envelope changes or wire-format changes. The additional Argon2id verification adds local save cost; it is not in the media path.

## 0.19.0 — portable core validation and optimized solid tiles

- Validate the complete portable harness and the isolated Cargo core library on Windows. Add an edge-tile regression for uniform rows of different colors.
- Compare complete RGB rows after validating the first uniform row; preserve the v7 wire format, exact reconstruction and existing budgets. Fix the Clippy palette-selection diagnostic.
- Run optimized CPU codec microbenchmarks before and after the change. See [CORE-VALIDATION.md](docs/CORE-VALIDATION.md) for scope, evidence and remaining native gates.

## 0.18.0 — workspace observations and stable thumbnails

- Add local per-session counters for changed records, decoded frames, distinct successful native presentation submissions, media payload bytes and stage timings; sample rates from actual monotonic elapsed time. No remote telemetry.
- Reuse the last valid thumbnail on contention or unchanged sequences, invalidate on session reuse/stop, reserve a metrics footer and preserve the bounded overview canvas.
- Five new tests and 34 selected regression tests passed in a standalone Windows Rust harness. The full workspace and end-to-end performance remain unverified. No dependency, privilege or protocol changes.

## 0.17.0 — local visual device overview

- Add the pointer-selectable overview for one to eight existing workspace slots, separate selection and per-slot activation controls, adaptive/all-live and fullscreen controls, and Tab/Escape navigation. No remote input is sent.
- Render local thumbnails from immutable decoded snapshots using one lazily allocated 960x540 canvas. Refresh at a nominal 10 FPS while open plus user actions; clear on close and disconnect; preserve the existing 60 FPS ceiling.
- Six new dependency-free tests and six presentation regression tests passed on Windows with warnings denied. Full native integration and Cargo gates remain open. No new dependency, vault or protocol change.

## 0.16.0 — independent presentation and local displays

- Release the shared canvas lock before native window presentation using immutable, reference-counted snapshots. Reuse the ordered decoder canvas when no snapshot overlaps; copy-on-write only on overlap. Fail closed after a failed decode and reject invalid geometry, lengths or ordering.
- F12 cycles local fullscreen displays without changing host capture or network sessions. Preserve the existing window on a failed fullscreen/display transition.
- Six exact Rust presentation tests passed on Windows with warnings denied. Execute the standalone three-surface 1080p microbenchmark; no native rendering, network or codec throughput claim. No new dependency, remote privilege, vault or protocol change.

## 0.15.0 — multi-device workspace and 60 FPS ceiling

- Add up to eight independent authorized view-only sessions, focus, activation, adaptive/background or all-live scheduling, per-session decoding and borderless fullscreen.
- View ALPN v7, 60 FPS ceiling/default, 3600-second approved session ceiling, eight-record credit and ordered background priority. Remove the indicator's per-event sleep from the capture loop. Vault schema and diagnostic protocol unchanged.
- Thirteen exact core tests compiled and passed on Windows with warnings denied. Full build, native UI, QUIC integration and FPS measurement are pending.

## 0.14.0 — local session-attempt history

- Add an opt-in, bounded local history for existing foreground diagnostic/view commands, with begin/end records, durable writes, file locking and explicit unknown outcomes for interrupted attempts. No payloads, peer IDs, credentials, addresses or telemetry.
- Keep the encrypted vault and v6 protocol unchanged. No new workspace dependencies; the app reuses `fs2` and test-only `tempfile`.
- Add four core tests and five file/CLI-wrapper test definitions. Rust builds and tests remain unexecuted; no production or tamper-proof audit claims.

## 0.13.0 — adaptive capture and recycled receive allocations

- Add dependency-free Rust static-scene pacing, limited to the existing maximum FPS and a 100 ms idle interval for faster profiles. Reset to the active interval after a changed record.
- Reuse consumed compressed frame allocations through a nonblocking capacity-two return pool; retain strict ordering, exact bounded payload preparation and existing receipt credit. No new wire format, vault schema, privilege or dependency.
- Add five regression test definitions and combined-feature local and CI checks. Rust compiler and registry unavailable; no Rust tests, benchmarks or native sessions executed.

## 0.12.0 — direct routing reliability

- Normalize mapped IPv4 addresses consistently before selecting and binding direct routes. Deduplicate and bound IPv4/IPv6 candidates without an auxiliary hash table. Reject unsupported scoped IPv6, unspecified, multicast and broadcast destinations. Resolve numeric addresses without DNS.
- Use the same routing policy for diagnostics and desktop transport; add a same-family WAN comparison without external lookups or new permissions.
- Add six dependency-free core tests, a numeric route test and an authenticated mapped-address loopback test. Vault, dependencies and wire format unchanged. Rust builds/tests not executed in the authoring environment.

## 0.11.0 — local resource foundation and reproducible validation

- Add optional `resource-monitor` feature for foreground local aggregate CPU and RAM sampling, bounded intervals and sample counts, human-readable or JSON Lines output; invalid metrics are unavailable rather than fabricated. No remote access.
- Move letterbox copying to a checked, dependency-free safe Rust canvas module; avoid clearing pixels that will immediately be overwritten. Add regression tests for invalid geometry and reused buffers.
- Add a standalone Rust validation runner with independent exit status reporting and an explicit initial dependency-resolution flag. Add CPU/RAM feature CI gates on desktop OSes.
- Preserve v6 desktop protocol, vault and probe. No Rust compilation or native execution occurred in the authoring environment.

## 0.10.0 — native media preparation and validation separation

- Add optional Linux VA-API probe through cros-libva: enumerate real render nodes, query planned H.264/VP9/AV1 profiles and entrypoints, attempt default configuration creation and report errors explicitly. No hardware codec or protocol change.
- Add allocation-free safe Rust RGB24-to-NV12 conversion with checked strides, BT.709 limited-range fixed-point conversion, chroma averaging and negative tests. No codec integration yet.
- Separate CI formatting, dependency-free media, workspace, desktop and VA-API feature jobs; preserve real generated dependency-resolution artifacts for review and use locked checks afterward. Do not fabricate Cargo.lock.
- Preserve v6 desktop protocol, vault and probe. Rust compilation, actual GPU probing and Rust tests remain unexecuted in the authoring environment.

## 0.9.0 — exact Rust keyframes

- Introduce Compact-only full-grid lossless keyframes, strict coverage validation and a bounded 128 KiB sender attempt; negotiated JPEG alternative for high-entropy scenes.
- Preserve ordered deltas; clamp the delta budget to 32–512 KiB, skip scratch clears for full-size output and count lossless bases separately.
- Move desktop protocol to ALPN v6; v5 peers must upgrade. Preserve vault schema and probe.
- Add core and viewer test definitions and a Rust keyframe benchmark. No new crate dependencies or external runtime codec process. No Rust compilation or benchmark execution in this environment.

## 0.8.0 — compact Rust media preview

- Add exact 2–16-color packed palettes and bounded RGB runs to the absolute tile format. Use only the smallest representation; stop run counting once it cannot improve the chosen size. No new runtime dependencies.
- Desktop ALPN v5 requires matching local codec selection; `compact` is the new CLI default. Basic tiles and JPEG remain explicit choices. No automatic downgrade. Vault and probe unchanged.
- Add dependency-free rustc test harness and CI gate, adversarial codec and differential tests, and comparative Rust microbenchmark. All new Rust test and benchmark definitions are unexecuted in this environment.

## 0.7.0 — native Rust media preview

- Added dependency-free safe Rust RGB tile codec with 32x32 blocks, raw/solid updates, bounded encoding and pre-validated application. Hybrid JPEG keyframes; no automatic codec downgrade.
- Desktop ALPN v4 negotiates matching locally selected codec mode; ordered capacity-one receiver preserves deltas; media counters and Rust synthetic benchmark added. No FFmpeg runtime.
- Added codec and transport test definitions, updated documentation; no Rust compilation or benchmark execution. Vault and probe unchanged.

## 0.6.0 — low latency preview

- Desktop ALPN v3 and fixed three-record receipt credit; ordered acknowledgment validation and bounded final drain. Upgrade both peers; diagnostic and vault formats preserved.
- New source tests for bounded delayed and invalid receipts. No new Rust dependencies.
- Standalone local synthetic FFmpeg codec benchmark, CPU encode/decode and frame-count results, and failed NVENC/QSV/AMF initialization attempts. No GPU integration or IntraLink end-to-end performance claim.
- Moved file/resource milestones behind the desktop transport and media validation gate. Rust build and tests remain unexecuted.

## 0.5.0 — desktop efficiency preview

- Replace desktop ALPN v1 with v2; host-selected 540p/720p/1080p, 1–30 FPS, JPEG quality 35–90, 60-second limit, consistent frame budget. Probe protocol and vault schema unchanged. Upgrade both desktop peers.
- Compare scaled RGB canvases exactly; skip duplicate JPEG encoding/decoding with repeat records. Reuse encoder buffers, JPEG capacity and viewer pixels.
- Demand-driven capture, receipt ACK per record, latest-frame mailbox and separate QUIC task; foreground native window remains responsive during network waits. Native capture/codec calls may still block their owning UI thread.
- Report session counters and local capture/encode/decode timings; add negative ACK/repeat tests and a benchmark plan. No new external Rust dependencies. No compilation or measured performance claimed.

## 0.4.0 — development preview

- Added optional Windows/X11 display selection, native capture via XCap, JPEG letterboxing and bounded decoding, and minimal MiniFB viewer and sharing indicator. No frame recording or input forwarding.
- Separate `intralink/view/1` ALPN with exact request, mutual pinned identity, one explicitly approved foreground session, capped frames, duration, and I/O. Existing pairing remains diagnostic-only until local consent for a view session.
- Added protocol, codec and transport test source; separate desktop-feature CI and native prerequisites. Preserved existing vault format and diagnostic path. No Rust compilation, native capture test or performance measurement has run in the authoring environment.

## 0.3.0 — development preview

- Added offline Ed25519 enrollment offers and signed controller acceptances, targeted identities, expiring single-use host confirmation and bounded controller replay state. New CLI enrollment commands and optional terminal QR output.
- Preserved v0.2 profile identity and grants with additive vault fields; older readers cannot open newly saved profiles.
- Added opt-in mDNS IPv4 discovery, fresh DNS resolution per bounded attempt, and local address classification including RFC 6598 shared IPv4.
- Added foreground DuckDNS IPv4 refresh; provider HTTP code isolated, token not persisted, redirects and proxies disabled.
- Extended interactive listener wait to 120 seconds. No relay, NAT signaling, remote enrollment endpoint, automatic privileged operations, native keystore or GUI.
- Added tests and validation instructions. No compiler or Rust runtime checks executed in authoring environment.

## 0.2.0 — development preview

- Added IntraVault with persistent Ed25519 identities, password encryption, directional peer grants, local approval and revocation, bounded authenticated profile format, staged ciphertext writes and exclusive local locking.
- Replaced ephemeral CLI `host`/`probe` with `init`, `identity`, `pair`, `devices`, `revoke`, `listen` and `connect`.
- Added bounded IPv4/IPv6 candidate selection and direct-only Iroh connection candidates. Added explicit dual-stack DDNS update option.
- Added test source and updated security, architecture and usage documentation.
- No Rust checks executed in the authoring environment. No GUI, remote control, background service or unattended agent is included.

## 0.1.0

- Initial temporary-identity direct diagnostic and one-shot DuckDNS update.

## Unreleased maintenance (v0.22.0 source)

- Consolidate the Windows source in `D:\IntraLink`, preserving the previous validation tree and locked archive.
- Correct Rust formatting and repeat the full Windows application gates.
- Add a local-only native window diagnostic for windowed and borderless fullscreen rendering, including a second local monitor when available.
- Replace 1 ms idle capture-demand polling with an asynchronous receive and 8 ms UI event deadline; preserve explicit local consent and cancellation checks.
- Preserve the v7 media protocol, vault envelope, locked dependency graph, and current remote privileges.

- Add a Windows-only native local media diagnostic with bounded samples, fixture-only capture, DPI-aware geometry/marker validation, per-stage latency percentiles, payload and throughput metrics. Preserve the production protocol, vault, dependencies and privileges.
- Record the measured local GDI-window pipeline baseline at 540p and 1080p; distinguish native source dimensions, output resolution and local sample throughput from physical remote streaming.

- Replace the desktop CPU resize path with reusable RGBA8 SIMD antialiased bilinear convolution, preserve RGB regardless of unused alpha, and avoid resizing when the source already fits. Four new regression tests passed.
- Add a Windows-only optional persistent WGC diagnostic adapter restricted to the generated child window, with bounded demand and explicit session shutdown; no new remote permissions or host capture backend changes.
- Add a CI gate for the optional WGC feature and document measured CPU stage improvements and limitations. Resolve the pinned dependencies and keep existing dependency versions and protocol v7 unchanged.

- Add the isolated optional `intralink-d3d11` native adapter with documented unsafe COM calls, checked RGBA8 texture/mapping geometry, retained staging resource and automatic unmap. Recycle the native RGBA allocation through the bounded WGC diagnostic channel; the application encoder borrows the input.
- Add explicit strict `--gpu-scale` WGC diagnostic mode using the D3D11 video processor, retained input/output surfaces, queried SDR RGB format support and pre-readback aspect-preserving scaling. No CPU fallback on driver errors. No new external package versions or production sharing permissions.

- Retain the most recent native WGC frame on the GPU independently of consumer demand. Coalesce notification wakes, track observed generations, eliminate a redundant video-processor input surface and preserve the final frame after idle changes. CPU readback remains demand-driven.
- Add bounded cancellable waiting and separate no-new-sample reporting; do not treat absent native events as encoded repeat frames. Add a two-state static fixture and native idle/final-update diagnostic. No new external dependencies, network protocol changes or remote privileges.

- Replace the static diagnostic's thin midpoint marker with two interior marker positions and exact checks of both the current marker and restored background. Add scaled positive and stale-frame negative assertions and contextual native errors. This changes the generated fixture only, not Host capture or authorization.

### 0.22.0 development — mailbox lifecycle validation
- Strengthened static marker validation with large solid-color regions, exact state identification and scaling regression checks.
- Added explicit local cancellation and native WGC source closure checks to the fixture; verify that capture is rejected after closure and stop.
- Preserved the existing Host backend and authorization flow. Intermediate binaries are retained as unqualified artifacts.

- Final Windows verification: 121 tests, strict Clippy for both feature combinations, Rustfmt, Release build and all three native fixture diagnostics passed; physical device loss/topology and actual remote streaming remain open.

### Native D3D11 ownership and geometry guard (v0.22.0 development)
- Enable verified native immediate-context multithread protection in addition to the WGC handler lock. Check device removal before/after retention and before/after readback, and reject a context owned by a different device.
- Add a local hardware diagnostic using two independent hardware D3D11 devices, initialized textures, foreign context/texture rejection, staging identity/geometry rejection, and unchanged output on invalid inputs. Add an owned-window resize fixture with an explicit parent-to-child pipe trigger, actual WGC callback failure observation and rejection after stop.
- No new remote privileges or wire-format change. Actual GPU removal, full-display topology and the WGC Host remain separate gates.

### Explicit WGC Host and desktop wire v8 (v0.22.0 development)
- Add explicit `share-desktop --capture snapshot|wgc|wgc-gpu`. Keep snapshot as the default; unavailable native features, driver failures, ambiguous monitor IDs and changed display identity/geometry fail closed without automatic backend fallback.
- Instantiate the persistent WGC mailbox only after the existing locally approved peer and matching view request produce capture demand. Preserve foreground stop, native capture-border defaults, source geometry checks and shutdown. Add a conservative 15-second no-new-readback watchdog.
- Version the desktop ALPN/request to v8 and reserve a distinct bounded no-update record. Maintain ordered ACK credit, independent sessions, codec IDs and vault/probe compatibility. No-update is not a new frame or verified repeat; never permit it before the first changed record.
- Add a per-session no-update notice on the viewer/workspace after one second of consecutive no-update records, including fullscreen and overview. The presentation-only notice uses a reused scratch canvas and never modifies the decoder surface.
- Physical full-display WGC streaming, monitor loss, suspend/resume, actual GPU removal and sustained network performance remain separate acceptance gates.

### Native GPU color conversion (development)
- Share D3D11 video processor logic between RGBA scaling and GPU-resident NV12 BT.709 limited-range conversion; add bounded planar staging layout and borrowed native output surface.
- Add real generated-color GPU round-trip diagnostic and explicit DXGI vendor/index selection with no software fallback, ambiguity or vendor mismatch.
- Preserve v8 desktop transport and existing Compact/Tiles/JPEG codec behavior. Hardware video encoding/decoding remains pending.

### Native NVENC H.264 preview (development)
- Add the optional Windows nvenc-preview feature with fixed SDK 13.1 raw ABI bindings, System32-only driver loading, strict NVIDIA adapter/texture validation, low-latency H.264 configuration and bounded synchronous output.
- Register the retained NV12 texture once; validate sequence, requested IDR/SPS/PPS and output size; fail closed on driver errors. Add generated-frame diagnostic with optional bounded clip export.
- No changes to view v8, Host capture authorization, existing codecs, or default feature policy. Native decoder and production qualification remain pending.

- Add a native NVIDIA CUDA/CUVID decoder diagnostic using the same adapter LUID, a private context, bounded H.264 sequence and picture callbacks, native decode status and sampled NV12 color validation. Explicitly record driver hardware status values and preserve independent decoder evidence. No remote bitstream decoder is exposed yet.

### Isolated H.264 transport v9 (development)
- Add a bounded H.264 profile and versioned access-unit envelope, strict sequence/IDR/parameter-set structure and coded GOP policy.
- Share the existing v8 capture-demand/receipt engine with a separate, loopback-only v9 ALPN and exact profile offer/echo. Reject unauthorized identities or profiles before capture, malformed access units before delivery/acknowledgment, and keep coded/receipt sequences separate.
- Add native fixture-to-QUIC-to-NVDEC diagnostic with exact generated-byte matching before driver submission; no live capture, new remote privileges or production H.264 advertisement.
- Preserve previous v8 formats, codec choices, vault and probe. Native decoder safety for arbitrary input remains a separate gate.

- Fix Windows Debug CLI entry-point stack overflow by parsing synchronously and constructing only the selected async command future. Add process-level CLI smoke tests.
- Add optional private high-resolution waitable timer diagnostic using one native handle and one bounded joined worker; reject early/failed wait before another capture. No global timer-resolution setting, busy spin or change to v8 codec selection.

### Selected-adapter WGC codec pipeline (development)
- Create an explicitly selected NVIDIA D3D11-backed free-threaded WGC pool for only the generated child window; retain stable RGBA/NV12 GPU surfaces and encode/decode directly on the selected adapter. Validate geometry, timestamps, device ownership, source closure and cleanup.
- Add local GPU presentation development using CUDA/D3D11 plane textures and a dedicated visible DXGI swap-chain window. Verify sampled colors; no arbitrary remote AVC or new remote permissions. Normal Host remains v8.

### Restricted H.264 profile and simultaneous local GPU transport
- Add bounded SPS/PPS parsing and exact level/geometry/SDR/FPS checks to the isolated v9 profile; correct RBSP escape fixtures and strict lint.
- Reuse selected NVIDIA WGC encoder and native NVDEC/DXGI paths in independent thread-owned continuous loopback workers with bounded demand, origin tokens and ordered native submission receipts. Verify exact locally generated packet bytes before native decode; no arbitrary remote AVC.
- Add native cancellation/teardown gate, per-run source and steady native-submit timing, exact wire-origin regression and CLI checks. Preserve normal v8 behavior. Archive the unlinked preliminary source draft outside the active workspace.

### Supervised decoder process (development)
- Add explicit --isolated-decoder diagnostic using a separate owned executable, private bounded IPC and a Windows Job Object with kill-on-close and one-process limit. Keep current local generated-origin verification and v9 validation on both sides.
- Require immediate ordered native display callbacks before receipt, reject invalid bootstrap/record/response limits, and supervise actual child exit and cancellation. No arbitrary remote AVC or physical sharing exposure.

### Decoder process hardening (development)
- Enforce 2 GiB committed-memory limit and unhandled-exception policy in the decoder job; verify image-load, extension-point and child-creation mitigations before native GPU initialization.
- Add explicit experimental low-integrity primary-token launcher with exact handle allowlist, minimal environment, job before resume and real token-only validation. Restricted graphical startup remains unqualified (0xC0000142); no fallback.
- Preserve child native exit diagnostics, verify mandatory no-write-up, exact restricted SID membership and unchanged parent token. Add CLI guard coverage and native evidence.

## 0.22.0-preview.4 - onboarding and role migration

- Add a local BASE/CLIENT graphical first-run selector for Windows/Linux desktop builds, terminal-only fallback, encrypted device names and authenticated role changes.
- Preserve identity, compatible directional grants and historical invitation replay receipts; explicitly revoke incompatible grants and cancel outstanding offers during migration. Existing ordinary vault save guards remain.
- Repair exact dependency notice discovery for Linux, including nested LICENSES and REUSE metadata, repository subdirectory URLs, build-host metadata and documented notice provenance exceptions.
- Pass the six Windows native diagnostic gates; produce and verify a Linux x86_64 native CI candidate archive.
