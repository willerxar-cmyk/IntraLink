# Threat model and security gates

Only operate on devices you own or administer with authorization. A user must be able to see, revoke and terminate access. Do not conceal an agent, evade OS consent, circumvent security controls or impersonate a different application.

## Threats and controls

| Threat | Required production control |
|---|---|
| DNS poisoning / changed IP | Independently pinned peer public key; TLS identity verification, no trust-on-first-use |
| Lost controller | Local host-side revocation and termination of sessions; per-controller identity, short-lived grants where appropriate |
| Compromised host | No shared private credentials, controller inventory, central provider token or automatic host-to-controller privilege |
| Pairing interception | Local confirmation, single-use expiring invitation, independent fingerprint comparison, channel binding |
| Replay | Fresh session authentication, expiry, unique session IDs; no early-data privileged commands |
| Unauthorized files or shell | Deny by default; explicit capability and local policy checks; constrain file roots, symlink handling and privileges |
| Resource exhaustion | Handshake/rate limits, frame lengths, bounded queues, concurrent session limits, cancelation and watchdogs |
| Malicious updates | Signed release metadata, verified signatures, anti-rollback policy, dependency review and reproducible builds where practical |
| Unobserved access | Persistent visible indicator during sessions, local disconnect, auditable permission changes and access events |
| Excessive data collection | No session payload logging by default, no telemetry by default, documented retention and local control |

## Implemented in the preview

- Persistent random identity per local encrypted profile; peer public identity checked by each local operator; see [VAULT.md](VAULT.md).
- Targeted signed offline invitation and acceptance with separate signature domains, 60–900 second lifetime, 128-bit nonce, size bounds, explicit confirmation, and encrypted replay state. No network enrollment API. Clock rollback and old vault restoration remain risks; a canceled invitation cannot grant host access, but the controller may retain an unused outbound grant until revoked.
- Optional IPv4 DNS-SD advertises public host ID/address/port; visible to other LAN participants. Spoofed advertisements never authorize access, but may cause delay or misdirect connection attempts. Neither private keys nor device inventory are advertised.
- Iroh authenticated QUIC transport and pinned host ID; host rejects an unapproved controller ID before application data.
- Fixed messages with small byte limits and handshake/session deadlines; one-shot listener.
- No system privileges, background service, file or shell operations, auto-updater or silent access. Saved grants alone authorize diagnostic probes only. The new view listener additionally requires per-session local consent. Revocation is local and applies to subsequent sessions; stop an active listener first.
- No default relay or directory; no global provider token stored or distributed by this code.
- DDNS HTTPS request accepts no redirects or system proxy; errors do not print token-bearing request URLs. The hidden token is wrapped in a zeroizing buffer, but HTTP libraries and the provider necessarily handle copies. This is not a guarantee of complete in-memory secret erasure. System proxies, debugging tools and provider logs may have access to relevant metadata; use trusted local systems.

## Experimental screen sharing (v0.9)

- Separate ALPN, pinned controller and host identities, exact request including approved codec mode and one selected local display. No capture before peer validation, and no implicit view grant or automatic startup.
- Foreground host prompt names the peer and warns about private display content. A visible, topmost sharing window is opened before capture; a native window failure aborts. No session payloads are intentionally written to disk by IntraLink. A recipient may independently record the display. Do not share sensitive content.
- Frame length, count, time and decoding dimensions are bounded. Configuration is checked before capture or decode; repeat before first frame and invalid ACKs fail closed at receipt validation. An eight-record credit window permits at most eight records before the first consumed ACK, so failure is not necessarily immediate. The v7 priority bit only reduces sampling, not authority. Receipt ACKs are not identity or consent and cannot grant new capabilities. No generic remote command dispatcher, input injection or privileged capture bypass. Linux Wayland is refused by the preview rather than bypassing the compositor.
- Local Escape/close and Ctrl+C stop are provided. Network waits run in a separate task; the foreground window can cancel that task without waiting for a new network record. Native capture, encoding, decoding and OS calls can still block their owning thread; native UI responsiveness is not certified. Topmost behavior, lock-screen behavior, cleanup, malformed JPEG handling and disconnect timing require real native tests. The vault is locked for the session; stop before revoking. No live revocation or permanent desktop grants yet.
- Tile updates are allowed only after a keyframe in hybrid mode; validated indices, palette indices and padding, run coverage, exact lengths and full pre-validation prevent malformed tile records from mutating the presentation buffer. The ordered queue avoids discarding required encoded updates. A Compact lossless keyframe must cover the entire grid, with strictly increasing indices; it is validated before resizing or modifying the canvas. The codec is uncompiled and needs fuzzing.
- A malicious paired peer still supplies untrusted compressed bytes; the decoder limits are not a sandbox or security audit. A hostile connection can occupy the single acceptance window. Restrict the preview to isolated owner-controlled test networks.

## Required before any production release

Review the Iroh and TLS dependency configuration, validate network egress by packet capture, test DNS spoofing and mismatched keys, replace passphrase-only key handling with native keystore support, add live revocation and rollback defenses, verify platform privacy/permission UX, test invitation parsers under fuzzing and malicious peers; review mDNS dependency and interface scope, test expiry, clock changes, rollback and repeated grants; audit dependency tree and licenses, sign binaries, and run an independent security review. The preview has not been compiled, tested or security-audited in its authoring environment.

## Routing validation (v0.12)

Normalize mapped IPv4 before applying destination filters or binding socket families. Reject unspecified, multicast, limited broadcast, IPv4 0/8, zero ports and unsupported interface-scoped IPv6. Candidate selection remains bounded. Route validation never authorizes a peer; both QUIC identities still need to match local grants. A valid-looking address is not proof of ownership, and a same-family WAN/DNS match is not proof of reachability. No public-IP service, NAT traversal, automatic port forwarding or remote privilege has been added. Native tests remain pending.

## Optional local attempt history (v0.14)

The foreground operator may record local command attempts with `--record-session`. The journal stores only operation category, local time, sequence number, outcome and elapsed time. It is separate from the encrypted vault and has no peer identity, alias, address, secret or payload field. It is not telemetry. This plaintext journal requires a trusted, private local directory; it is not encrypted, signed, tamper-proof or a proof of access. The native permission and crash-recovery tests remain open. No privileges are gained by enabling or editing it. See [SESSION-HISTORY.md](SESSION-HISTORY.md).

## v0.20 storage regression tests

Normal vault updates now authenticate the old envelope and preserve public identity and local role before replacement. Two new storage tests verify that wrong passwords, different identities and corrupted old ciphertext leave the existing bytes intact. Eleven real vault tests passed on Windows; this is regression coverage, not a cryptographic audit. No unattended access, network privileges, or new wire operations were introduced. See [VAULT-VALIDATION.md](VAULT-VALIDATION.md).

## Explicit WGC Host and no-update semantics (desktop wire v8)

Host backend choice is a local CLI option shown before fresh approval. Persistent capture starts only after the existing authenticated peer and exact approved codec request and after the red local stop window is painted. The source is selected by enumerated native monitor identity, not an arbitrary handle or controller-supplied display ID. Identity/geometry mismatch, callback/driver failure, closure and prolonged native silence stop the preview without capture-backend fallback. The native indicator defaults are unchanged. No-update records are ordered and bounded, may occur only after the first media frame, and are neither verified repeats nor evidence of capture health. The 15-second no-observed-readback limit is conservative; it may terminate truly idle sources. The viewer distinguishes the last frame from a new native sample. No new privileged remote command, input, file, shell, background listener or vault format. Native lock/suspend, hotplug, driver-loss and real full-display authorization acceptance still require testing.

## Isolated H.264 v9 diagnostic

The separate H.264 ALPN is restricted to loopback bind/candidate addresses, exact local profile agreement and pinned identities. Normal v8 Host/viewer never select it. Both sender and receiver reject malformed bounded access units, gaps and inconsistent parameter sets before forwarding to the consumer or sending credit. This is an envelope/partial header check, not a complete AVC validation or a security boundary for the native decoder. Only byte-identical locally generated fixtures enter NVDEC. No remote input/control, background access, new capability grants or external codec listener is exposed. Before any physical network enablement, qualify full bounded SPS/slice semantics, untrusted bitstream isolation, lifecycle and teardown on real devices, and perform a security review. Do not infer that loopback is itself a trust boundary.

### Continuous native diagnostic containment

The v9 SPS/PPS parser rejects incompatible levels, geometry, color, timing, reference counts and bounded syntax before accepting a changed record. Full CABAC/slice/SEI validation and native decoder hostile-input containment remain open. The live diagnostic uses two ephemeral pinned loopback endpoints and an independent bounded in-process native-origin token channel. Each received access unit is compared byte-for-byte with its exact original, including sequence, profile and keyframe flag, before submitting the locally produced token to CUVID. No arbitrary network AVC, physical display, vault, remotely accessible listener or new privilege. Normal share/view remain v8-only. No local stop can force-interrupt a stalled synchronous driver call; process-level verification has a deadline, and production codec isolation and driver-error teardown remain mandatory. Cancel aborts the decoder without EOS to avoid publishing delayed pictures. All native workers join on ordinary cancellation; fatal native failures are not concealed.

### Isolated native decoder process (diagnostic)

The explicit --isolated-decoder mode of desktop-wgc-live-check uses a separate process, not an extra privileged service. The parent still authenticates pinned loopback peers and compares every compressed access unit against its exact native-origin token before handing that token to the child IPC sender. The hidden child entry accepts no vault/session-journal arguments and creates no network endpoints. It waits for a bounded versioned bootstrap, checks its Windows Job Object policy before initializing native devices, and independently validates every bounded v9 envelope/SPS/PPS/sequence before submitting it. No wire-controlled path, command, executable, adapter configuration or external address is accepted. The supervisor starts only the current executable, with inherited private stdin/stdout pipes, and an unnamed non-inheritable job (active process limit 1, kill on last job handle close). Native ACK requires an immediate matching decode/display callback; completion requires exact stage counts and actual zero process exit. One IPC request at a time, explicit bounded startup/frame/exit waits, and termination of the owned child on protocol failure or timeout. A normal cancellation sends an explicit stop, does not flush delayed pictures, and joins the pipe worker. This provides process lifetime/crash containment, **not a restricted-token/AppContainer sandbox**. The child still runs under the same OS user and driver/kernel; a local caller who deliberately constructs the same job and private protocol is not an adversarial security boundary. Environment/token and driver isolation, full hostile AVC qualification, and physical Host/Viewer acceptance remain mandatory before arbitrary remote AVC is enabled. No production sharing mode or permission is added.

### Real child-loss and recovery check

The optional developer tool `tools/native_decoder_fault_verify.py` (requires psutil in the test environment, no application dependency) launches only the generated-window diagnostic, reads its announced decoder PID, verifies the exact executable, direct parent identity and private worker command, then terminates that specific owned child. It requires nonzero parent exit, no false completion, capture/device/apartment release and actual decoder exit. Debug fault run: parent 36440, child 29724, parent exit 1, source delivered 1 and encoded 2, IPC error 232. A new independent 1080p 60-frame session then completed 60/60 Present submissions, child exit 0 and parent exit 0. Evidence: benchmarks/decoder-process-fault-debug-20261126.json and decoder-process-recovery-debug-20261126.txt. No GPU reset or other process termination. This is actual abrupt process-loss handling, not a hardware GPU hang or hostile-bitstream test.

## Decoder hardening and reduced-token experiment (2026-11-26)

The standard --isolated-decoder path now enforces an unnamed private one-process Job Object with kill-on-close, 2 GiB process committed-memory ceiling and die-on-unhandled-exception. Before native GPU initialization the child verifies the job and applies/readbacks image-load restrictions (no remote/low-label images, prefer System32), extension-point disable and child-process creation disable. These are process-local policies, not global Windows configuration or a complete sandbox; the memory budget is not a VRAM quota. The exact native-origin token channel, double v9 validation, immediate display ACK and bounded IPC are unchanged. Process IPC failures retain the actual child exit status when available.

The new explicit --isolated-decoder --restricted-decoder experiment uses CreateRestrictedToken(DISABLE_MAX_PRIVILEGE | WRITE_RESTRICTED), deny-only administrator/power-user SIDs, restricting SIDs exactly the original user, original logon and Restricted Code, low-or-lower integrity and mandatory no-write-up. Verify the actual token, not a flag: exact restricting SID membership, integrity, mandatory policy, privilege count <=1 (only SeChangeNotifyPrivilege), deny-only elevated groups. Launch only the current executable with fixed private worker command using CreateProcessAsUserW, a minimal SystemRoot/WINDIR environment, exactly three explicitly inherited standard handles, suspended start, attach owned job before resuming; no fallback. No parent token or global desktop ACL changes. Token-only desktop-decoder-token-check proved parent integrity 0x2000, child 0x1000, privileges 5 -> 1, three restricting SIDs, parent token ID/modified ID/privileges/integrity unchanged. The actual restricted graphical worker is NOT qualified: first SetTokenInformation failed 0x80070005 due to missing TOKEN_ADJUST_DEFAULT, corrected. CreateProcessAsUserW then succeeded, but the child exited before Rust entry with 0xC0000142 (DLL initialization failed). Adding the existing logon SID and CREATE_NO_WINDOW did not resolve the failure. This is not proof of which DLL or ACL caused it. Parent detected IPC failure, stopped the generated capture and returned nonzero; no silent downgrade. Do not weaken permissions or modify global desktop/driver/security settings to make this test pass. Investigate a minimal dedicated headless codec worker and explicit safe GPU resource exchange, separate GUI presenter, restricted process startup and actual OS-enforced resource/network access. Keep strict mode experimental until a native gate passes. No arbitrary remote AVC or physical desktop access added.

Debug gate: 157 tests (34 app, 2 CLI, 5 process, 74 core, 3 D3D11, 26 transport, 2 multi-host, 11 vault), all three strict Clippy combinations and formatting passed. All seven standard hardened-process Debug scenarios passed exact child/parent exits, job/mitigation marker, 480/480 full-run presentations and cancellation at 1/10/30. 1080p steady native ACK cadence 58.64/58.92 FPS, p50 demand-to-ACK 7.002/6.224 ms. Raw reports: benchmarks/restricted-decoder-debug-attempts-20261126.txt, restricted-decoder-retry-debug-20261126.txt, decoder-hardening-debug-20261126.json. Release gate PID 9236 started; verify final result before claiming Release success. Current adapter LUID changed to 00000000:00017777; discover current index via desktop-video-adapters instead of assuming permanent LUID/index. Existing normal v8 sharing and v9 generated-only containment unchanged. Prior Git HEAD 299625f; commit incremental validated work and documentation.


### Restricted headless startup probe (2026-11-26)

A developer-only `intralink-d3d11/examples/restricted_decoder_probe.rs` now exercises the unchanged restricted launcher against its own minimal executable. The child verifies the actual reduced token, private job and mitigation readbacks before sending one exact marker; the supervisor checks bounded output, a ten-second deadline and real exit status. Debug Clippy with `-D warnings`, build and two native child runs passed (PIDs 4428 and 20840, exit 0). `dumpbin /DEPENDENTS` shows no direct user32, d3d11, dxgi or ws2_32 imports in the helper; the full app imports them. This isolates the startup problem to an executable/dependency difference, not a proven specific DLL or ACL. No GPU, remote content, vault or network is used by the probe. Evidence: `benchmarks/restricted-headless-probe-debug-20261126.txt`. The existing graphical restricted worker remains unqualified; no token/ACL relaxation or runtime fallback was made.


### Restricted CUDA/CUVID capability probe (2026-11-26)

The minimal example accepts only an exact local `--cuda-luid HIGH:LOW`, encoded in a fixed nine-byte private bootstrap (no path, executable, network data or arbitrary driver symbol). The worker checks its actual job/token/mitigation policy before reading it; the new native capability function shares the existing CUDA context creation logic and matches the exact LUID. Real Debug execution on the NVIDIA RTX 3080 Ti Laptop, LUID 00000000:00017777, passed context creation, system CUVID load, H.264/NV12 capability query (4096x4096, max 65536 macroblocks) and context destruction. Child and parent exit 0. Deliberately nonexistent LUID returned child/parent exit 1 without fallback; standalone worker entry returned exit 1 before processing any input. The new helper's PE imports still omit user32/d3d11/dxgi/ws2_32. This proves native driver initialization under the same token, not actual decoded pictures or OS-enforced read/network isolation. Evidence: `benchmarks/restricted-headless-cuda-debug-20261126.txt`.


### Restricted headless native decode fixture (2026-11-26)

The optional presentation sink is now decoupled from the headless decoder; existing visible presentation remains opt-in. A fixed probe opcode selects six exact locally generated 1080p NVENC access units compiled into the example's reachable native code, with exact bounded packet sizes, no file or arbitrary AVC input. Each packet must decode and report its immediate ordered display callback; validate native status, dimensions, profile and sampled colors, then close parser/decoder/context before reporting success. Debug child PID 27404 returned actual exit 0, 6 submitted/decoded/display callbacks, sampled YUV max error 1, map/sample p50 1.808 ms. No DXGI window or scan-out in this test. Fixture provenance and SHA256 are in `crates/intralink-d3d11/examples/fixtures/README.md`. This proves accelerated headless decode of a known trusted fixture under the same token; it does not prove arbitrary remote AVC safety, OS-enforced read/network denial or shared GPU surface transport. Normal v8 and graphical restricted experiment unchanged.


Release evidence update (2026-11-26): the headless reduced-token helper passed actual startup, CUDA/CUVID capabilities, and all six exact embedded 1080p native decode callbacks. Full workspace and native regressions passed. This does not prove arbitrary AVC safety, cross-process surface exchange, or OS-enforced read/network denial; graphical reduced-token mode remains unqualified. See APP-VALIDATION.md and restricted-headless-native-release-20261126.txt.


### Local WGC timing diagnostic

The explicit `desktop-profile-check --capture-lock` experiment creates only an owned labeled fixture and ephemeral authenticated loopback identities. The bounded mutex wait does not widen capture, session credit or remote authority, and rechecks local cancellation and source liveness before consuming a generation. Readback timings are local elapsed durations, not captured pixels or remotely supplied timestamps. Normal Host locking policy remains unchanged; native synchronous calls are still not forcibly preemptible. See [WGC-CAPTURE-TIMING.md](WGC-CAPTURE-TIMING.md).


### Bounded staged readback experiment (2026-11-27)

The diagnostic-only staged readback path rejects pending staging replacement, retarget and duplicate completion. Cancellation and known native source failure are checked each poll; a submitted-copy timeout fails closed instead of emitting NoUpdate. No staging surface or handle is exported; the approved source, context and geometry remain local. D3D11 driver calls and capture stop are not guaranteed hard-preemptible. See [STAGED-READBACK.md](STAGED-READBACK.md).

## Separate foreground input authorization (2026-11-27)

Pairing or screen-view consent never authorizes input. Input Host is a separate foreground command, explicit private IPv4 bind, pinned single peer, fresh local typed APPROVE, visible topmost stop window and bounded duration. The Controller captures inside its own focused pad only. No global hooks, background persistence, privilege escalation, secure-desktop bypass, shell, clipboard, files or arbitrary OS codes. Strict sequence/state validation, exact per-event acceptance ACK, bounded queues and rate, idle deadline and active foreground lease limit stale input. On ordinary release or stop/disconnect, release only successfully applied session-owned keys/buttons. OS rejection, forced process kill and simultaneous local physical input can defeat perfect release; physical acceptance and independent audit remain open. Do not expose this experimental mode to the internet. See INPUT-SHARING.md.


### Input queue freshness and disconnect cancellation

Interactive queue and acceptance deadlines now fail closed on age or nonreplaceable saturation. No transition or focus barrier is silently dropped. The host observes QUIC closure while local acceptance is outstanding, dropping the acceptance receiver so a waiting native consumer sees cancellation. This does not preempt an OS call already in progress. The existing consent, visible stop, local lease, pinning, private-LAN policy and native release ownership are unchanged. See [INPUT-QUEUE.md](INPUT-QUEUE.md).

## First-run and role settings

The graphical chooser is local and focused, starts no listener and creates no grants. Setup requires interactive name/passphrase entry and explicit approval; initialization cannot overwrite an existing vault. Role changes require authenticated vault access, the exclusive lock and explicit local approval of the impact. Incompatible grants and pending invitations are revoked, not converted or resurrected. The private key, compatible grants and replay receipts persist. Never use role selection as a substitute for per-capability session consent.


## Android one-shot diagnostic boundary

The Android preview.5 source accepts a locally approved directional peer label and canonical public identity; outbound routes are restricted to numeric private IPv4 and nonzero UDP ports. Existing vault role/duplicate/self-pair checks remain. Pairing and revoke are encrypted local operations, not live session grants. Each probe requires a fresh UI approval and vault passphrase; one process-wide reservation, unique identifier and cooperative cancellation prevent stale work or two simultaneous diagnostics. Pause cancels reserved/running work, and the approved endpoint is explicitly closed before releasing its lease and vault lock. No public relay, background listener, discovery, screen capture, accessibility or OS input is enabled. The only new Android permissions are INTERNET and ACCESS_NETWORK_STATE. Host loopback/compile tests are not proof of Android runtime, local-network egress isolation or physical control. See ANDROID.md.


## Linux X11 input preview

The optional X11 receiving host shares the existing pinned peer, private-LAN restriction, exclusive vault lock, explicit local terminal approval, separate input ALPN, bounded acceptance/idle/session deadlines and ordered sink acknowledgment. It opens a visible managed red stop window before listening. The native XCB boundary checks XTEST requests and tracks session-owned downs; a stop, invalid event, obscured/unmapped indicator, or input/display topology change fails closed and attempts release. Local display/environment checks and X11 visibility events are compatibility safeguards, not an OS privilege boundary. Never use X11 input with elevated, sensitive or unattended desktops; the process cannot guarantee cleanup if X server/OS or process fails. Linux BASE now uses a separate window-scoped native XCB source, with no global capture/grab. Its local neutral-state and focus/pointer checks supplement the ordered XKB input events, and an observed focus/boundary interruption or uncertain switch aborts active access. The same independent QUIC approval and release barriers apply. Wayland portals, physical desktop edges and real window-manager/lock-screen qualification remain pending. The ignored native test may run only on a dedicated disposable Xvfb display; no real desktop injection during automation.


## Android local encoder diagnostic

Preview.6 adds a non-exported generated-fixture Activity and non-exported mediaProjection foreground service. Fresh system consent and visible notification are required per run; token used once, no persistent grant or background source. Only local metrics are retained in memory; encoded output buffers are released without reading/writing/transmitting frame content. Separate vault Activity stays FLAG_SECURE. Activity focus/pause and local/system stop cancel; geometry/visibility changes terminate rather than reusing a token. 15 s capture deadline and bounded profile attempts between native calls. Native resource release remains best effort on process/OS/codec failure. No microphone, accessibility, remote screen or remote input permissions/authority. API 26+ compatibility uses scoped Kotlin deprecation annotations for legacy platform result/Parcelable APIs, not Lint suppressions. See ANDROID.md.

## AVC producer packetizer (2026-11-27)

The v9 diagnostic adapter adds no permissions or listeners and preserves loopback-only restrictions. Explicit framing and exact parameter-set, sequence, size and GOP validation fail closed; invalid output is cleared. Structural validation is not native decoder containment. Android MediaProjection remains local metrics-only; paired diagnostic or input grants never imply screen authority. See [AVC-PACKETIZER.md](AVC-PACKETIZER.md).

## Android direct AVC buffer observation (preview.7)

The local consented diagnostic now reads the exact borrowed direct-buffer slice synchronously on its sole codec owner thread for a bounded NAL-type mask. The Rust JNI bridge rejects empty/oversized, non-direct/incorrect-capacity, malformed or unsupported framing; it never retains a pointer or coded bytes. The acquired codec buffer is released in finally. Partial chains are excluded, no decoder receives these data, and no remote permission/listener or wire change is added. This is a scoped native memory-safety boundary, not a complete decoder security audit. User-facing local disclosure was updated. See ANDROID.md and AVC-PACKETIZER.md.

## AVC recovery and SPS metadata boundary (2026-11-27)

Queue ownership, age, IDR deadline and exact packetizer validation prevent publication of dependent pictures after local loss; no arbitrary P-frame dropping. All malformed or incompatible units close the local epoch. New SPS prefix observation only reports bounded numeric metadata, not full bitstream admission or decoder safety. v9 loopback-only and the existing strict SPS/PPS validator remain unchanged. External CPU decoder test accepts only a known embedded generated fixture; not a native decoder sandbox. See AVC-PRODUCER.md.

## AVC negotiation and native decoder test boundary

The independent negotiation protocol is loopback-only and has no media or command parser. Canonical offers, local limits, role direction, pinned endpoint identity and exact response echo/FIN are mandatory. It never authorizes a capture or decoder session. The Android software-decoder harness accepts only the hash-pinned fixture from its instrumentation asset; the asset and harness are not shipped in runtime packages. Local sync-frame requests happen on the authorized foreground codec worker only. Native decoder isolation for arbitrary network input, independent media grant, runtime presentation and cross-device tests remain required.

## Physical LAN acceptance fixture isolation

The explicit owner-selected ADB instrumentation operates only on temporary app-private encrypted test profiles, never a user vault. The generated Compact media test is compiled only with the opt-in lan-fixture feature; Gradle disables Release variants and uses a separate JNI output directory, and distribution validation rejects its symbol. It transmits deterministic generated pixels and reconstructs them with safe Rust, not user display content or an arbitrary native decoder. Existing normal app permissions, capture consent and remote screen/input restrictions remain unchanged. See ANDROID-LAN-ACCEPTANCE.md. No ADB address or private credentials are committed.

## Preview.10 screen-only approval

A separately reviewed exact inbound peer and fresh Android MediaProjection consent are required. Password input remains FLAG_SECURE, is cleared/hidden before capture, held in memory only and wiped at JNI transfer; vault recheck/lock and the shared native reservation span the session. The non-exported service has visible Stop and bounded lifetime; focus/pause, OS stop, resize and failure cancel. Only after authenticated v12 capture demand is the virtual-display surface created. No automatic acceptance, remote input, background listener, arbitrary native AVC decode or persistent screen permission. Physical MediaProjection lifecycle still needs explicit local owner acceptance. See ANDROID-SCREEN-PREVIEW.md.

## Preview.11 explicit entire-display scope

Default preview still cancels at loss of focus/pause. The separate unchecked entire-display choice warns that other apps and visible notifications/private content can be shared. Only an approved peer, fresh OS permission and authenticated capture demand enable navigation; scope is 90 seconds maximum, no remote input or recording. A visible ongoing notification and OS stop control are mandatory. Screen off/lock, task removal, notification removal, activity destruction, rotation/content resize, OS stop, endpoint disconnect and timeout terminate the lease. No background restart or additional permission. Owner-assisted ADB acceptance acts only on approved test components; never clicks physical system consent. See ANDROID-NAVIGATION.md. Extended lifecycle gates remain to be qualified individually.

## Persistent spatial workspace (2026-11-28)

The Windows focused spatial pad now restores its last saved arrangement and portal mode when the authenticated BASE identity and exact selected CLIENT identity set match. Selection order and labels may change without changing the identity-to-cell mapping. Review the restored arrangement in SAFE and start from the BASE card (START or F9); no saved preference can arm input, create a grant, specify a route, connect an unselected peer, or restore held input. All existing pinning, per-session approval, exclusive vault lock, foreground focus, neutral-state and ordered release/activation barriers remain.

Drag cards and change portal intensity in SAFE; a bounded local write occurs only after an edit. RESET restores the default arrangement and FULL portal mode. The BASE card and title show save/restore state. A malformed file is not overwritten until an explicit RESET; a different identity set starts a default arrangement and preserves the previous preference until edited. One last arrangement per vault, not a library of saved groups. The 2 KiB versioned sidecar beside the encrypted vault contains public endpoint identities, cell placement and visual intensity, not secrets, routes, session state or authorization. It is plaintext local metadata; protect the directory. Regular-file checks, exact identity-set and canonical format validation, bounded reads and same-directory atomic replacement protect ordinary malformed or partial preference writes, not against an attacker controlling the OS account. Uses the already-locked tempfile package for atomic replacement; no lockfile change or new registry version. Physical topology, native global edge transfer, Linux/Android spatial UI and simultaneous screen/input remain open.

## Graphical signed enrollment (2026-11-28)

Desktop-preview Windows/X11 builds accept the opt-in `--gui` flag for `invite`, `accept-invite`, `confirm-invite` and `connection-card`. The graphical review presents both complete 64-digit hex identities, full validated routing host (up to 253 ASCII bytes, wrapped without truncation), UDP port, validity/expiry, scope and local peer label. Exact lowercase/case-sensitive values are also printed in the terminal; the compact bitmap font renders labels and hexadecimal digits in uppercase. Confirm identity ownership independently over a trusted channel; a self-signed code does not establish human ownership. Check the verification box or release Space, then use the distinct confirmation button or release Enter. Escape, Cancel, window close or deadline aborts without saving; loss of window focus clears verification and held-control state. Already-held, mixed mouse/key or overlapping gestures cannot approve. New invitation review lasts at most 300 seconds; existing invitation review also stops at actual expiry. The signed accept/confirm code is verified by the existing Rust vault and checked again at mutation. No network access, listener, camera, clipboard read, screen/input authorization or new protocol is introduced by these windows.

A generated QR uses the complete existing signed offer/acceptance, integer module scaling and a four-module quiet zone. Generate the QR before the local encrypted write; after successful save print the exact code and show the window. The window closes at actual expiry or at most five minutes. A presentation failure after saving is reported explicitly and does not claim a rollback. The public `connection-card --gui` uses the same renderer but is prominently labeled unsigned and no access grant. Closing a displayed code does not revoke an issued offer or saved grant; use the existing cancel/revoke commands when needed. Passwords remain in the local no-echo terminal; after saving, the password and profile are dropped before displaying the code. The local vault lock stays held until the window closes. Existing terminal text and terminal `--qr` workflows remain; `--qr` and `--gui` are mutually exclusive. No native camera reader or mobile signed-invite integration yet: transfer the exact text through a trusted channel or use an independently trusted reader and paste the payload, never a shortened identity. Android's existing unsigned connection-card workflow remains separate. This is a graphical review/QR display, not a completely terminal-free wizard.

Example: after both devices have exchanged and verified full public identities, use on CLIENT `intralink invite --controller-id BASE_PUBLIC_ID --host CLIENT_PRIVATE_IPV4 --port 45100 --gui`; transfer the signed offer. On BASE `intralink accept-invite --name client --gui`; transfer the signed acceptance. On CLIENT `intralink confirm-invite --name base --gui`. The three operations create only the existing directional pairing records. Each actual session still needs its separately authorized capability. See benchmarks/kvm-graphical-pairing-20261128.txt.

## Capability-specific LAN discovery and visual input selection (2026-11-28)

The current Windows input-preview build supports `input workspace --choose` (automatically selects the spatial pad). Unlock the local BASE profile in the no-echo terminal. The native selector lists only authenticated vault outbound records, up to 128 local records across eight-card pages, with up to eight selected devices. The first bounded LAN browse starts when the selector opens; Refresh replaces the previous observation. An announcement is only a routing hint, never a connected or authorized status. A missing announcement does not mean offline: the saved route remains available. No new peer, profile, grant, listener or input session is created by discovery or selecting cards. Continue requires a complete focused click and a nonempty selection after discovery completes. Disabled controls cannot activate when the scan finishes under a held button. Escape, Cancel, or close stops the UI and waits for the bounded owned daemon cleanup. The existing explicit local APPROVE, peer pinning and CLIENT session approval remain; the spatial pad still starts SAFE.

On Windows and Linux X11 input builds, CLIENT can explicitly use `input host --bind HOST_PRIVATE_IPV4:45100 --controller base --seconds 300 --advertise-lan`. The privacy disclosure precedes input consent, native stop indicator and private IPv4 bind. A separate `protocol=input-1` DNS-SD TXT tag distinguishes this from `probe-1`; no screen/input permission follows from the tag. Only a randomized instance name, public endpoint identity and private route are advertised. No device name, secret, keypress, vault path or pairing code is sent. Endpoint and owned-input release precede advertisement cleanup. An abrupt kill can leave stale cached announcements; discovery never proves liveness. Existing probe advertisements are unchanged.

BASE may instead use `input workspace --device NAME --lan` (Windows or Linux X11). It performs one finite browse for the selected paired IDs before the normal input workspace approval. No automatic advertisement or scanning occurs in legacy CLI mode without the new explicit options. The shared collector accepts only exact saved identities and the requested protocol, private IPv4 and nonzero port. It limits the scan to three seconds, at most 1024 events, 32 addresses per resolved event, 128 identities and four unique hints per identity, followed by bounded daemon shutdown. Up to four private candidate addresses are passed to the existing pinned QUIC input handshake, retaining at least one valid saved route if available. No persisted route update, implicit grant, relay, public input, remote discovery of unknown peers, continuous background scan or auto-reconnect. The user must still separately pair unknown devices, approve the CLIENT and activate the BASE pad. Linux X11 retains its explicit CLI device selection; Android input advertisement, QR camera import, graphical screen-workspace selector, physical edge switching and physical multi-device acceptance remain pending. The Windows selection window still uses terminal vault unlock and approval. See benchmarks/kvm-lan-selector-20261128.txt.

## Preview.15 signed enrollment and QR image import (2026-11-28)

Android now uses the exact existing Rust Ed25519 offline invitation protocol (IL1I offer / IL1A acceptance). The dashboard's Signed pairing / QR code action opens a non-exported FLAG_SECURE activity. CLIENT creates an offer targeted at a BASE public identity (paste its public card or enter the exact ID), with a reviewed canonical private IPv4 route and nonzero port, or confirms the returned signed acceptance. BASE imports a targeted offer and signs the reply; Hybrid can choose both roles. Cancel pending invite never revokes existing grants. Native inspectEnrollment is read-only and does not unlock a vault; native commitEnrollment reopens the existing encrypted vault, checks the exact reviewed local identity, signature, code kind, role, private route, label, time after password derivation and pending/replay state before saving. The UI displays full identities, route and expiry, requires a separate verification checkbox and Apply with a fresh password. Password fields are wiped, including the JNI byte array. The same shared exclusive vault lock prevents concurrent changes. No network listener, session permission or remote input authority is opened. Role/pairing state is never accepted from a remote caller. The parent dashboard relocks on resume.

The signed code is displayed using a native Rust-generated QR matrix with integer scaling and a four-module white quiet zone, expires with the invitation or a five-minute monotonic display cap, and can be copied explicitly as sensitive clipboard text. Closing or backgrounding the code page does not cancel an issued offer or saved grant; if the acceptance is lost, revoke the outbound grant and start again. No code or image is logged or retained as a new file. The QR reader uses an explicit system image chooser, not camera permission, storage permission, or a background clipboard reader. Only a selected content URI is opened, temporarily allowing the nonsecret import form to pause. Maximum 8 MiB encoded input, PNG/JPEG/WebP, source dimensions <=4096 per axis, sampled <=2048 per axis, at most 4 Mi pixels, one detected signed QR payload <=2048 ASCII bytes. Decoding is on the owned worker; cancel/close discards stale results, and native signature/identity/expiry review is still mandatory. Platform provider cancellation is cooperative. Import never automatically approves. Live camera scanning and physical optical capture remain pending.

The pinned qrcode 0.14.1 crate was already present in Cargo.lock and is reused for Android encoding; one new dependency edge, no changed Rust versions. The Android-only QR reader uses com.google.zxing:core:3.5.3, no transitives, JAR and child/parent POM SHA256 pinned in tools/android_jvm_notices.py, inherited Apache-2.0 declaration verified, original LICENSE/NOTICE preserved from exact upstream Git blobs. The candidate validator compares the actual JVM artifact/POM digests and exact native locked graphs and checks the new non-exported activity plus JNI export allowlist. The existing five Android permissions are unchanged. No additional Maven runtime packages besides the QR decoder. Evidence: benchmarks/kvm-signed-pairing-screen-selector-20261128.txt. Preview.15 is an unsigned local distribution candidate; camera, physical bilateral pairing and production signing remain open.

## DPI-aware geometry editor and focused topology pad (2026-11-28)

The current Windows input-preview build adds an independent proportional geometry mode, not a change to the earlier 3x3 spatial layout. To configure without opening a listener or connection, run:

    intralink input topology --device workstation --device notebook

To review the geometry and open a separately approved foreground input workspace:

    intralink input workspace --choose --geometry
    intralink input workspace --device workstation --device notebook --geometry --lan

The BASE metadata is read from the one primary XCap monitor (ID, reported current oriented pixel width/height, effective scale factor rounded to whole percent, and clockwise rotation). No display pixels are captured by the editor. The BASE is anchored at logical (0,0) and cannot be edited. This is OS-reported scale, not physical PPI or a measurement of physical millimeters. Each CLIENT has one primary screen; remote geometry is explicitly user-entered and must be rechecked if it changes. Placeholder 1280x720 cards are marked UNSET and cannot be saved before Apply. Enter current oriented pixel width/height, scale percent (50-400), rotation (0/90/180/270), and signed logical X/Y; the already-oriented width/height are not rotated again. The core converts each dimension into common logical units using rounded pixels * 100 / scale, validates bounds and non-overlap, and projects proportional rectangles with a common integer ratio. Click a field and type digits (negative only for X/Y), Tab to the next field, Backspace/Delete, Apply CLIENT to commit the exact draft. Click a card or Prev/Next to select; drag a CLIENT with a clipped visual ghost, then release to snap near a truly shared edge, preserving tangential offset. The BASE cannot be dragged. Invalid overlap/drop leaves the previous geometry intact; unsaved field edits are discarded when selecting another card. Every selected screen must have a shared-edge path to BASE and fit the viewport before Save. Gaps can be reviewed/edited but cannot make a disconnected selected device operable. Reset returns to clearly unconfirmed defaults; Cancel/Escape closes without writing. Portal intensity is saved independently for this geometry arrangement.

The separate versioned local `.kvm-topology` sidecar is bounded to 3072 bytes and stores public endpoint identities, monitor ID, pixel dimensions, effective scale, orientation, logical positions and visual portal preference. The exclusive vault lock covers all editor work; strict canonical parsing, complete identity set validation, regular-file checks and same-directory atomic replacement are mandatory. Reordering selected CLIENTs does not change their saved placement. A changed BASE identity/monitor metadata or exact peer set does not restore old geometry. Invalid files are explicitly reported and only an intentional valid Save replaces a regular file. This is plaintext local presentation metadata, not authenticated remote monitor data, routes, grant authority or a guarantee against an attacker controlling the OS account. The prior .kvm-layout is unchanged.

After review/Save and existing local session approval, the geometry pad starts SAFE. It maps pointer samples in the visible proportional canvas to the corresponding logical screen, including full normalized endpoints. Click BASE or press F9 while inside BASE and otherwise neutral to arm (BASE metadata rechecked at arming). Crossing uses the first exit of the straight segment between samples with exact rational intersection of the shared edge and the actual destination rectangle; no diagonal corner exit, gap, skipped screen or unavailable CLIENT may activate a host. On crossing, old Deactivate is acknowledged before the 80ms dwell. Any held key/button, uncertain path or second crossing before activation disarms. Destination Activate and the initial one-pixel-inset normalized Move are acknowledged while the source window remains focused, neutral and within the intended destination. A guard failure closes the workspace; no stale held input is forwarded. Once activated, normal input inside that screen uses existing ordered input records; an invalid crossing releases and disarms. F12 releases, Escape closes, focus loss fails closed. Full/reduced/off 220ms portal patch remains a local canvas cue and does not alter input coordinates. The new mode uses no global hooks or actual desktop-edge interception; no destination compositor effect. Only BASE primary metadata is measured, not multi-monitor-per-device or authenticated remote display metadata. Native physical edge source/sink, continuous topology-change monitoring, Linux geometry UI, Android OS-wide input, camera scan and simultaneous screen/input remain separate pending gates.

See benchmarks/kvm-geometry-topology-20261128.txt for exact local regression, native metadata/render and loopback QUIC evidence. No physical CLIENTs were used in this iteration. Preserve public preview.4 and exact previous Android/Desktop candidates; no production claim.

## Authenticated primary-display metadata (input/2) (2026-11-28)

Windows input-preview supports an explicit second input ALPN, `intralink/input/2`. CLIENT: `intralink input host --bind HOST_PRIVATE_IPV4:45100 --controller base --seconds 300 --advertise-lan --display-geometry`. The local owner reviews the observed primary monitor dimensions, scale and rotation and separately approves input access before the native stop indicator and endpoint open. Only the approved pinned BASE receives the metadata. The host advertises the distinct input-2 protocol hint (no geometry in mDNS). Legacy input/1 and previous Android and X11 clients are unchanged.

BASE: `intralink input workspace --choose --geometry --detect-displays` (or explicit --device names and optional --lan). The selector discovers only input-2 advertisements and uses existing pinned identities and saved private routes. After local approval, connect all selected hosts, display bounded waiting progress for up to 25 seconds, and require valid metadata from each current session. No silent fallback to input/1. The eight-byte display record consists of four big-endian u16 fields: current oriented pixel width, height, whole-percent effective OS scale, and rotation 0/90/180/270. Invalid bounds/lengths and wrong version/identity fail closed. Separate exact v2 hello/ready markers and ALPN; existing 12-byte input event, sequence, ACK, duration, queue, and owner consent policy remain unchanged. Data is authenticated to the paired QUIC peer, not a remote hardware attestation.

The BASE editor opens while the connections are inactive and only idle heartbeats run. Read-only CLIENT dimensions are populated from the current live pinned session. Positions and portal intensity remain editable. Saved placement is reused only if identity set, BASE metadata and all received CLIENT dimensions match. Otherwise show a new arrangement without overwriting previous preferences until explicit Save. No persisted file supplies trusted live metadata. The existing manual offline editor remains available. All selected sessions must stay connected during review, Save and geometry-pad operation; cancellation, timeout or a lost session closes the owned workers and endpoint. F12/Escape cancels the review; the live pad remains SAFE until separately armed at BASE. The Windows CLIENT rechecks its primary monitor metadata before binding, periodically (500 ms polling cadence, not hard real-time), and before activation; the BASE rechecks at arming and periodically. A detected change or enumeration failure stops the session and uses existing owned-input cleanup rather than silently applying a new coordinate transform. F12 is also checked during destination admission. No continuous remote monitor renegotiation, OS-level physical-edge source, multi-monitor-per-device metadata, display capture, global input hooks or destination compositor effect. Production/physical verification of monitor changes, timing, and cross-device input remains pending. Linux/Android geometry adapters remain future work; their existing input/1 flows are preserved.

## Native physical edge calibration and destination cue (2026-11-28)

On Windows input-preview, first save the exact local paired-device topology using the existing topology editor. Then run `intralink input edge-check --device NAME --seconds 30` (repeat --device, 1-8 CLIENTs; duration 5-120 seconds). The read-only diagnostic holds the existing vault lock, uses the identity-matched local topology and checks that the one physical primary monitor agrees with the BASE metadata. Explicit local terminal approval and a fresh focused START CHECK click are required before cursor sampling. The topmost indicator displays a countdown and last valid proposed CLIENT. Approaching a true shared outer edge from the interior and dwelling 80 ms proposes a destination; corners, gaps, stale samples, excessive tangential drift and starting at an edge do not. The physical-to-logical conversion preserves endpoints under fractional OS scale. No keyboard capture, cursor warp/clipping, input injection, endpoint, network message, or persisted pointer history is created by this diagnostic. It deliberately permits the indicator to lose focus while the owner moves across the local desktop; close/minimize, focused Escape/F12, Stop, timeout, monitor mismatch or failed query ends it. It refuses multiple local physical monitors rather than confuse a real OS neighbor with a remote screen. The user may test the saved geometry before any remote session; a proposal is not activation and does not verify CLIENT readiness.

For a separately approved Windows CLIENT input/2 session, add `--entry-portal full` or `--entry-portal reduced` to `input host --bind HOST_PRIVATE_IPV4:45100 --controller base --display-geometry`. Omit the option for OFF. The host allocates one hidden owned layered popup and private 32-bit memory surface before opening the listener. The first accepted Move after each ordered Activate schedules the 220 ms local premultiplied translucent ring/swirl, centered on the approved normalized destination projected to physical pixels. Heartbeats do not retrigger it; key/button/wheel before the first Move cancels the pending cue. Deactivate, End, local stop and cleanup hide it; no new wire record or authority. Full/reduced size 89x89 / 53x53 physical pixels; reused surface, 16ms minimum update interval, no screenshot or desktop pixel read, no global hook, no cursor hiding/warping, no focus acquisition. The layered popup is click-through and nonactivating. Its physical placement uses a scoped per-monitor DPI context restored synchronously. Portal mode also selects the cue used for edge-check proposals. The effect is a locally generated translucent animation, not actual distortion of other apps. The host refuses unsupported multiple local monitors when this option is used; geometry and physical monitor rechecks remain required. The host indicator now refuses minimized/hidden windows. Existing input/1 and input/2 event/ACK formats and grants remain intact; Linux/Android host paths unchanged.

Native physical coordinate conversion, read-only intent detection and destination compositor overlay are implemented. Actual global interception, suppressing local delivery while a CLIENT owns input, native return-to-BASE, physical multi-monitor routing and two-device acceptance remain separate open gates; do not claim global edge switching. No new dependency versions or Cargo.lock changes; existing Windows bindings add GDI, HiDPI and WindowsAndMessaging features. Evidence: benchmarks/kvm-native-edge-portal-20261128.txt.

## Physical desktop edge handoff preview (Windows, 2026-11-28)

Use Windows CLIENT input/2 listeners with separate explicit owner consent, for example `intralink input host --bind HOST_PRIVATE_IPV4:45100 --controller base --advertise-lan --display-geometry --entry-portal full`. On the Windows BASE, use `intralink input workspace --choose --geometry --detect-displays --desktop-edges` (or explicit --device names, optionally --lan). The added mode is explicit; manual, spatial, window geometry and read-only edge-check are retained. Requires one physical BASE primary display, all selected pinned input/2 peers, verified live display metadata and reviewed connected geometry. No input/1 downgrade. In the local indicator click ARM EDGES after releasing local keys/buttons. The local desktop remains usable in LOCAL/ARMED: only physical cursor coordinates are sampled in memory, with a boolean current-key/button neutrality check at proposed handoff, no captured key identities/text outside the temporary foreground surface. No history is retained.

When an interior approach and 80 ms outer-edge dwell yields an approved shared edge, request an owned visible borderless WS_POPUP foreground surface covering the BASE's exact physical primary monitor. Creation and geometry queries use a synchronous scoped per-monitor DPI context. The normal Windows focus API may refuse: show CONFIRM/CANCEL, require a fresh complete focused local click within 8 seconds or stop without remote activation. Never bypass Windows foreground restrictions. Before every activation and entry Move acknowledgment verify foreground window ownership, pointer hit test, neutral input, live indicator and session deadline. No cursor warp before acknowledged activation and entry. Once active, physical position samples relative to the center of the temporary surface drive a common logical pointer with fractional carry; recenter only while the surface owns foreground and the destination point. The mode polls accelerated cursor motion, not lossless raw device events. A 100 ms sampling stall, unsupported/reserved key, focus/geometry loss, invalid sample, revoked/failed session, indicator closure, timeout, F12 or Escape while the control window is focused stops forwarding and closes the owned QUIC workers. Ordinary system shortcuts cannot be globally intercepted by this foreground-only preview; Alt/Super/lock toggles and unsupported keys are not forwarded. F1-F9 work as remote keys in this mode. No cursor hiding, clipping, global hooks, services, elevation or video capture.

The relative cursor cannot cross gaps, skip a device, or transfer a held key/button. An acknowledged crossing has an 80 ms cooldown from completed admission. Old Deactivate ACK precedes new Activate and entry Move ACK. Return to BASE uses the acknowledged normalized entry coordinates and destroys the temporary capture surface after local placement. System focus restoration is left to Windows. Local indicator arm wait <=60 seconds, armed session <=300 seconds in addition to each CLIENT's session lease. Physical monitor/peer metadata rechecked at 500 ms cadence and on local activation. Local failure/stop drops the surface before disconnect; receiver-owned input release occurs through the existing transport/session cleanup, not a guarantee of instantaneous release across network loss. Exact two-host loopback test and native small-window geometry checks are not a physical acceptance test. The test observed Windows refusing foreground acquisition in the remote-run context; the human confirmation and actual full-screen/warp path remain unqualified. This is a temporary foreground source (it covers BASE during remote control), not transparent global desktop KVM, nor a lossless raw-input source. No new permissions, dependency versions or wire formats. Next: physical acceptance, raw relative motion and truly transparent source ownership, simultaneous screen/input, Linux/Android native adapters, terminal-free workflow.

## Foreground Raw Input and compact control preview (Windows, 2026-11-28)

The existing --desktop-edges mode is unchanged by default. Add --raw-motion to select the experimental foreground mouse Raw Input source, or add both --raw-motion --compact-control to use a 640x360 physical-pixel panel instead of the full-screen surface:

    intralink input workspace --choose --geometry --detect-displays --desktop-edges --raw-motion --compact-control

Every prerequisite is explicit, including current pinned input/2 CLIENT metadata, local approval and separate arm. The compact panel is placed within the primary BASE monitor around the physical entry point; it does not cover the rest of the desktop. Windows foreground refusal still requires the bounded local confirmation. No global hooks, keyboard raw registration, background capture, cursor clipping, elevation, or new wire records. The temporary owned surface remains necessary for exclusive foreground input. It recenters the local cursor only after the acknowledged activation/entry and while the pointer remains inside the owned window. Fast motion escaping the compact panel, focus loss, unsupported device packet, queue overflow, geometry change, stop, or session loss fails closed. This is not transparent global KVM.

Raw mouse registration uses HID generic desktop page 1, mouse usage 2, with DEVNOTIFY requested, no background/sink flags and no NOLEGACY. The native reader refuses existing process registrations, installs a same-thread owned-window subclass with static TLS state, validates foreground WM_INPUT and exact fixed-size mouse records, rejects absolute/unknown flags and deltas beyond +/-4096, and stores only up to 128 ordered nonzero relative samples with a button-activity bit. The Windows registration readback can normalize DEVNOTIFY to zero; the receiver accepts only zero or DEVNOTIFY, exact mouse identity/class and HWND, never sink or other registration flags. No device handle or input history is retained. Focus loss, destruction and delivered device-change notifications invalidate the batch. Registration and subclass cleanup are scoped to the actual owned target; the raw receiver drops before the window. The observed native registry/lifecycle tests use a hidden generated window and never read hardware input.

The existing virtual pointer processes the raw counts in order with fractional BASE DPI conversion (default one raw count is treated as one BASE physical pixel equivalent, not the OS acceleration profile), stops at the first shared-edge proposal, and discards the remaining transition samples rather than replaying them against another owner. In-screen motion is presented as the final position for a UI tick. Button activity in the batch prevents crossing; keyboard/button/wheel forwarding still uses existing focused-window snapshots, not lossless raw ordered button/key events. No claim of every HID type, high polling-rate qualification or end-to-end latency. The old polled mode remains selectable explicitly by omitting the new flags; no silent fallback on raw error. At return, old Deactivate ACK precedes raw reader cleanup and cursor placement inside the approved primary monitor; compact mode can return outside its small panel. A native test verified exact compact window geometry at actual DPI, but Windows refused automatic foreground in the remote-run test; human confirmation, actual hardware WM_INPUT delivery, high-speed motion, cursor return and cross-device handoff remain unqualified. Keep public release unchanged until physical and packaging gates pass. Next: transparent native source and fully ordered button/key handling, simultaneous screen and input manager, Linux/Android adapters, terminal-free UI.


## Current desktop session coexistence (2026-11-28)

The original exclusive encrypted-profile lock remains mandatory for mutations and legacy/Android commands. Current Windows and Linux desktop commands may hold one shared read-only profile lease per independently approved capability, with exclusive screen/input lane locks. See [SESSION-COEXISTENCE.md](SESSION-COEXISTENCE.md) for exact operation, constraints and scope; this supersedes earlier desktop-only exclusive-session statements. Test evidence: benchmarks/kvm-session-coexistence-20261128.txt. Combined viewer-control UI and physical acceptance remain pending.


## Unified Windows BASE control (2026-11-28)

Current Windows input-preview adds `control-desktop --choose --input-port PORT` for one paired CLIENT, with a single foreground window/unlock and independent screen/input/2 start/stop/arm. See [UNIFIED-CONTROL.md](UNIFIED-CONTROL.md) for exact operating scope, primary monitor confirmation, coordinate mapping, local safety guards and test evidence. Separate CLIENT listeners, physical acceptance, authenticated video-source binding, unified multi-device control and Linux/Android UI remain open.


## Unified Windows CLIENT (2026-11-28)

Current Windows input-preview supports `client-desktop --controller BASE --bind PRIVATE_IPV4:SCREEN_PORT --input-port INPUT_PORT` with one local review/unlock, separate capability approvals and stop-only session dashboard. See [UNIFIED-CLIENT.md](UNIFIED-CLIENT.md) for one-primary-monitor scope, independent worker lifecycle, guards and evidence. This supersedes the earlier separate-CLIENT-command requirement for Windows. The BASE still explicitly verifies the primary because the existing screen protocol has no authenticated monitor binding. Linux/Android, multi-monitor, terminal-free and physical acceptance remain open.


## Authenticated display binding (2026-11-28)

Current Windows unified BASE/CLIENT supports explicit `--bound-display` on both endpoints, requiring v13 bounded video and input/3 with one fresh pinned display assertion. Direct visual control no longer requires manual matching in this mode; independent local approval and explicit ARM INPUT remain mandatory. Previous modes unchanged. See [DISPLAY-BINDING.md](DISPLAY-BINDING.md) for exact wire, trust boundary, safety and evidence; physical acceptance and other platform/multi-device workflows remain open.


## 2026-11-28 - Two-device online acceptance

An explicit HTTPS relay-only Windows combined preview is now available; no default relay or background registration. Local owner consent remains mandatory, with pinned peer authentication, exact display binding, independently approved lanes and bounded routing. The chosen relay observes endpoint identities and connection metadata, not decrypted QUIC payloads. See [ONLINE-REMOTE-PREVIEW.md](ONLINE-REMOTE-PREVIEW.md).

## Native enrollment routing intent

Native v2 signed invitations bind both complete identities to an explicit
identity-only route, with separate v2 offer and acceptance signature domains.
A native outbound grant never contains an address or UDP port and cannot
select a LAN, Tailnet or relay-only BASE session. Legacy addressed grants
remain compatible with their v1 signature representation and previously
explicit native sessions. Identity-only selection is not authorization:
CLIENT local capability/route approval, authenticated QUIC peer pins, direct
IP admission, binding, watchdog and local stop are unchanged. No session,
listener, relay selection or new connection follows from enrolling a peer.

## Native lane path authorization

A native routed connection now carries an irreversible direct-path token
through the transport API to its screen/input worker. The observer marks
uncertainty or loss permanently before closing; input acceptance and ACK,
capture/transmit and display/receipt boundaries consult that token and
current path state. The guard cannot retroactively retract an already
applied event or queued transport data. Existing session-owned release
logic, visibility and watchdog requirements remain in force. No local
scope is recreated after a failed path, and there is no silent relay
fallback. See NATIVE-PEER.md for evidence and remaining network tests.

## Input cancellation fencing

A command whose send future has been polled and then canceled cannot be
reused: a pending-send drop guard closes its wire connection and
invalidates its native path admission even if the controller object is
retained. Errors and unconfirmed sends leave the local controller fenced.
Successful ACKs disarm the guard. A locally inactive/closed flag is not
proof of remote release; the acknowledged deactivation barrier and the
host-owned cleanup remain mandatory. This cannot retract an event already
applied by the remote sink.

## Explicit native diagnostic boundary

The native diagnostic listener advertises only intralink/native-probe/1.
It accepts a single locally approved pinned peer, requires a selected direct
path and uses the sticky admission guard before application message
exchange. Screen/input ALPNs are not registered. The Android v2 pairing
and diagnostic request are separate; exact peer identity and origin are
reviewed, then identity and route are checked again in the locked vault.
Stop/background cancellation uses the existing foreground reservation.
No additional Android permission, implicit connection or access grant.

## Android native screen-only boundary (preview.17)

Native Android v13 screen admission is separate from native diagnostics and
app-canvas input. The exact reviewed peer and origin are rechecked in the
locked vault; one foreground reservation and a new binding per session are
required. No input ALPN is registered. Default-display geometry is verified
at review, after system consent, before attachment and at JNI changed-frame
capture/encoding boundaries; display/MediaProjection callbacks and failure
to observe the reviewed geometry cancel the exact session. Observations and
OS capture/network publication are not atomic. A matching binding is not
hardware attestation, and cannot authorize system or app-canvas input.
No extra platform permission, background admission, or silent downgrade.

## Native app-canvas isolation (preview.18)

App canvas uses a separate ALPN and handshake, pinned direct-path token,
no monitor binding and a fixed 60-second local scope. Incompatible
handshakes or unpinned peers have a bounded acceptance budget; the expected
peer consumes the approval before direct admission, and failure ends it.
The existing ordered records, per-event ACK, cancellation, watchdog,
local foreground checks and app-owned release are preserved. No Android
OS input, accessibility permission, background service, cross-capability
binding, relay fallback, or automatic reconnection. Android retains its
single-session reservation; desktop's manual focused pad is distinct
from its physical KVM UI. Tests exercise actual QUIC and a memory sink,
not Android system input or physical WAN.

## App canvas local delivery fencing (preview.19)

JNI targets are per approval, not reusable View objects. A stale target
cannot revoke a newer ticket or apply an old queued record. Main-thread
delivery requires the current ticket, attached/visible/focused canvas and
a fresh monotonic deadline; the callback rechecks after applying before
returning successful acceptance. Failures revoke immediately and schedule
release only for the still-current canvas; stop, detachment and focus loss
also release locally. UI cleanup is subject to main-thread scheduling and
an already executing local app mutation is not atomically retractable.
The pure Kotlin reducer additionally rejects noncanonical payload fields,
unsupported HID usages, invalid sequences, duplicate transitions and events
after End; scroll axes remain independent. Native transport ACK, pinning,
ownership and routing are unchanged. Host policy tests do not certify
physical Android timing or OS-level input.

## Preview.20 native app transport and readiness

The app capability family cannot dispatch physical input/3. Each
selected screen/canvas receiver consumes at most one pinned connection,
with an independent irreversible direct admission. Expired unused
scopes do not cancel a consumed sibling, and an aborted pending
admission closes its owned connection. A canvas worker requires both
the canvas ALPN and direct-admission token. No scope revival, fallback
or implicit approval. The local ready callback is bound to the existing
per-approval target, only after endpoint bind; a canceled target
rejects the notice and closes its endpoint. Readiness never activates
input. Android remains one foreground native session and exclusive
vault lease; no system permission change.

## Preview.21 typed combined native app reservation

Only an explicitly reserved combined group accepts runSharedApp; ordinary
screen/probe/input JNI calls cannot claim it. Two exact local native
requests must match peer/origin, screen duration is 15 seconds and
canvas remains the existing 60-second bounded app scope. Global stop
revokes both tokens; lane stop is irreversible and cannot affect a
subsequent group. The vault stays exclusively locked through cleanup.
JNI callbacks execute on separate attached blocking owners with existing
capture-boundary checks and ticket fencing. Unexpected JNI setup,
cleanup or panic revokes the group; a normal lane failure is isolated.
Screen service releases projection resources before dropping the
foreground notification. No new Android permissions, accessibility
service, OS input, navigation or relay fallback. Physical platform
lifecycle and owner-approved WAN acceptance remain mandatory.

## Preview.22 all capture outcomes and cleanup

Portable JNI capture checks its live approval at entry and after any
successful response, including no-update, repeat and End. This closes the
early-return gap but does not retract an already sent record or make OS
events atomic with transport. The independent combined projection callback
returns resource-cleanup success as a boolean; unexpected false or Java
exception invokes group cancellation rather than reporting normal success.
The generated Android combined JNI fixture uses only a disposable test vault,
visible app-local canvas and generated Surface, explicitly selected device
and native origin. No system input, personal screen or added permissions.

## Preview.23 reviewed display authority for every screen route

The Android screen producer requires a non-optional local default-display
observation on every LAN or native screen reservation, including navigation.
Geometry is observed before OS consent, compared before service admission,
checked at virtual-display creation and before/after native capture response.
Display callbacks provide independent cancellation on removal or observed
geometry changes. A mismatch stops the current ticket; restoring geometry
does not resurrect a canceled session. This is a fail-closed local boundary,
not an atomic guarantee against a change between observations.

The navigation or canvas checkbox is consumed when a system consent request
starts; reattempts require explicit selection. No new Android permission,
system-wide input, new wire record or change to authenticated peer admission.

## Preview.24 screen permission callback correlation

The ScreenShareActivity owns a pure Kotlin process-local consent gate. It
allocates a unique request code from a dedicated bounded 16-bit range for
every attempt. No code is recycled within the process, including Activity
recreation; exhaustion fails closed. Unrelated or stale callbacks cannot
consume a new attempt, duplicate callbacks cannot re-grant it, and an
approval is rejected at the exclusive monotonic deadline or if the owner
does not approve. Expiration is checked again before service handoff.
Only a live Activity retains the password and OS consent data; no grant
or request-code state is persisted as an unattended authorization. This
does not bypass Android consent or replace foreground/geometry/session
checks.

## Preview.25 role-specific public QR import

Public BASE cards and signed invitation/reply codes are distinct
decoder kinds. BASE-card import requires the strict canonical
ConnectionCard parser and a BASE role, with no private route fields.
Existing selected-image bounds, one QR, MIME/size limits and explicit
user action remain. Public QR is not a credential, no grant or session
starts on import, and full identity comparison and authenticated Rust
commit remain mandatory. The local UX fixture uses disposable profiles
and tests wrong-kind rejection and signed v2 replay rejection. No new
permissions, wire/dependency change, camera or automatic connection.

## Desktop guided local enrollment and clipboard (2026-11-29)

The explicit desktop-preview pairing-wizard owns only local focused
forms. Password fields do not offer paste or copy; bounded text
entry is masked, cleared on observed focus loss, and held in
Zeroizing buffers. No password is placed in command arguments or
clipboard. The process owns one exclusive local vault during each
action and drops the decrypted profile/password before displaying
public/signed transfer codes. The existing full-identity review
requires distinct verification and confirmation; cancel/expiry
does not authorize a grant. Reuse existing signed mutation and
time checks. Public cards, signed offers and signed replies have
separate expected field kinds. No automatic clipboard polling or
network session. The text-only desktop arboard integration reads
the OS clipboard only on an explicit Paste action; the returned
text is size/format checked before use. OS/library clipboard retrieval
may allocate before the application-level bound. Copy is explicit,
subject to display expiry, requests Windows monitoring exclusion,
and never claims protection from other apps on X11 or deletion of
previously transferred copies. No system-wide input changes.

## Guided graphical screen admission (2026-11-29)

The desktop wizard only enters the guided BASE screen path after local
vault authentication and explicit route selection. The old exclusive
wizard lock is dropped, and the actual screen command reacquires its
shared screen/profile lease and reauthenticates with the local password.
It rejects changed identity or role; device selection is drawn from
the freshly loaded pinned grants while that lease remains held.
The password is dropped before device selection. A graphical-only
entry point is limited to read-only screen sessions; CLI TTY and native
terminal review remain mandatory for the original CLI commands.
The guided LAN route accepts only saved private IPv4 literals.
The native route uses the existing canonical HTTPS parser, forbids
credentials, query/fragment and non-root paths, and never uses address
fallback. No implicit trust, origin discovery, background clipboard
read, listener, input, permission or new protocol. Complete selected
peer identity and route reviews occur before extracting the session
secret or registering an endpoint. The same distinct verification and
confirmation gate rejects held/mixed gestures, and each page loses
verification on observed focus loss. Registration cancellation is
checked again before workers start. The remote CLIENT still independently
approves its own screen scope; the UI does not supersede that boundary.

## Guided local CLIENT screen authorization

The guided LAN share action appears only for a receiving role with
a saved inbound grant. It does not create grants or reuse outbound
authority. Release the wizard vault, reacquire the screen lease,
reauthenticate and fence local identity/role. Retain the fresh lease
through local review and final cleanup. Local metadata selection uses
the already locked if-addrs dependency, restricted to active private
IPv4, excluding point-to-point, loopback, link-local, unspecified,
shared-carrier and public routes. It is not an authenticated network
classification: private virtual interfaces can still appear. Never
bind wildcard or auto-switch the address. Recheck the selected exact
IP and nonzero port, without changing the host network configuration.
The owner reviews the full peer identity and actual monitor geometry,
scope, backend, duration and privacy warning before any listener.
The reviewed display is retained and identity checked at the existing
capture boundaries; route is rechecked at startup and periodically.
A visible local stop window precedes registration and authenticated
capture demand. Cancellation is latched and checked before capture
and publication; it cannot recall previously delivered media.
Full Windows with input-preview also checks native window visibility,
without opening the input lane. Portable Windows/X11 use window-open
and explicit stop checks; minimized-window, lock/suspend and real
physical owner cancellation remain qualification gates. No new
permissions, network authority, wire protocol, automatic listener or
unattended access. Keep the original CLI consent and input guards.

## Guided native CLIENT read-only authorization (2026-11-29)

Reuse the authenticated inbound screen lease; never acquire an input
lease or offer input ALPN. The owner supplies and reviews a complete
canonical HTTPS origin and the full pinned BASE identity. Display
binding is minted after local confirmation, with a fresh random
session nonce and current primary monitor dimensions, scale and
rotation. No socket before the visible waiting indicator. Reuse
the Iroh native path admission/observer and existing bounded
capture loop. Keep router and media futures together; cancellation
drops both and closes the endpoint. No alternate transport, profile
or capture backend on failure. Before registration, during waiting,
at capture boundaries and before publication, the full Windows
build checks the caller-owned indicator's visibility and the OS
input desktop flag (UOI_IO); observed loss or a local UI pulse gap
over one second latches stop. Recheck bound display metadata, including
scale, before publication. The Windows API is a sampled read-only
guard; not an atomic OS lock or guarantee about already queued bytes.
Physical lock, suspend, display changes and WAN tests are still
required. Do not expose this guided native host in portable/X11
builds until equivalent safeguards are implemented and qualified.

## Guided combined desktop admission (2026-11-29)

The explicit graphical entry is not a CLI TTY bypass: only the wizard
can supply its typed local unlock context. The old exclusive wizard
lock is dropped; both existing session capability leases are acquired
in fixed order, the profile is decrypted again and local identity and
role are compared. The password is discarded after load. Select the
actual pinned BASE/CLIENT grant from that freshly loaded profile.
BASE reviews all identities and route intent before outbound registration.
LAN uses only saved private IPv4 routes and distinct nonzero input/screen
ports; native guided routes never retain a saved address as a fallback
and use the full canonical reviewed HTTPS origin. Spatial native routing
is separately explicit and requires at least two CLIENTs. The CLIENT
native panel/dashboard is the authority for independent scope selection;
the BASE review does not grant remote capabilities. Input always starts
SAFE and requires existing explicit ARM, matching current binding for
visual control, bounded ACKs, release and stop rules. No new ALPN,
persistent grant, input sink or capture backend.

Windows combined CLIENT dashboard and screen worker now require the
read-only active input-desktop flag in addition to window visibility.
The existing one-second media UI lease refuses renewal after expiry;
an observed UI-loop gap over one second closes the combined CLIENT
before further routine polling. These are sampled checks, not atomic
OS/transport guarantees. X11 retains existing native panel/local-grant
checks. Physical lock/suspend, visibility and release tests remain
necessary. Android is not touched in this cycle.

## X11 bounded physical presentation updates

The physical panel can update a bounded rectangle only on an already
presented complete native-size canvas. Validate dimensions/overflow and
exact physical window geometry; every native upload is checked before
copying to the owned window. The reusable offscreen pixmap remains the
source of exposure repaint. A failed upload invalidates the pixmap and
fails the session rather than displaying an incomplete update. Typed
packing preserves verified channel masks and image byte order, discards
unused alpha, and uses safe Rust. The transition effect is decorative
and never supplies pointer coordinates or grants. The existing local
motion deadline, focus/visibility, neutral and ACK/ownership checks
remain intact. Stop notices assert SAFE only after confirmed release or
when no owner existed; uncertain release cancels the input workers.

## Local graphical link administration

Only an authenticated exclusive Vault can perform the new reviewed
mutations. Screen and input leases block this exclusive operation;
there is no live session revocation or remote administrative access.
Exact reviewed Peer/Invitation equality is enforced on the newly
decrypted profile before its atomic ciphertext replacement. Wrong
password, changed or missing record, or replaced invitation are
rejected. Preserve identity, role, remaining grants and invitation
replay receipts. The existing GUI verification gate requires separate
fresh focused review and confirmation, and no network socket is opened.
Errors from persistence are reported as an unconfirmed change, requiring
a new unlock to check the actual saved state (not an assumed rollback).

## Input stop acknowledgment and fail-closed recovery

The combined viewer's End path now returns its bounded acknowledgment
result and marks a failed stop instead of swallowing the error. An
already failed lane is not overwritten with Ended by repeated cleanup.
A previously established lane disappearing before End is treated as
unconfirmed. Existing ACK budgets, authenticated binding and independent
screen/input permissions are unchanged. Failed activation, Deactivate,
forwarding or End must not permit a fresh activation in the same
uncertain workspace. The guided recovery notice is driven by a typed
error, including cleanup errors that accompany an earlier session
error. This is conservative local failure handling; an actual remote
release still depends on confirmed ACK or the receiving owner's
disconnect/stop watchdog. No new permissions or protocol.

## Checked restart-row decoder acceleration

Remote compressed data is not assumed to come from the local encoder.
At 720p/1080p the optimized path recognizes only a narrow compatible baseline JFIF
representation after normal bounded JPEG header/geometry validation.
Check the MCU interval and expected nonempty strip ranges, byte
stuffing, restart order, terminal EOI and reconstructed lengths before
decoding each strip with the same existing Image library. Decode only
into disjoint unpublished RGB scratch; a worker/scan error prevents
publication. Ordinary layouts continue through the original decoder;
the additional worker budget never expands protocol limits or grants.
This is a structural optimization using the same library's decoding
semantics, not independent entropy/security certification or a native
hardware decoder admission. No unsafe code or new dependency.

## Local JPEG worker ownership and shared budget

Persistent local encoding workers never hold a native capture handle, a
permission, network connection, or right to publish. They receive only a
bounded source range of an immutable owned RGB allocation and a recycled
compressed strip buffer. Completion releases the source before the result
is returned. Drain all successfully dispatched tasks even when another
fails; discard incomplete output and join workers before returning their
reservation. Encode and decode share a conservative process-wide worker
budget; exhaustion selects the existing serial software JPEG path without
changing negotiated geometry, quality or capture authorization. The
session's existing source and consent checks before publication remain
unchanged. No new dependency, native decoder, or unsafe application code.

## Explicit precise fixed WGC pipeline

Precise pacing is a local opt-in for a full guarded Windows WGC fixed
read-only session, not a remote capability or consent bypass. Before
unlocking, require an explicit WGC backend, fixed geometry/quality and
the existing pipeline mode; unsupported builds fail. The timer is
armed only on the first matching local authenticated demand, without
access to the display, input, identity or network. The waiting UI state
continues into the active pipeline. A sampled native indicator on the
current input desktop is required, with the existing irreversible 1s
UI-pulse expiry (including backward time) in this mode. Cancellation,
source/geometry checks, actual start permits and bounded credit remain
authoritative. Close network before blocking cleanup, discard pending
capture, and join timer/encode/native work. Native read-only visibility
checks use the existing guarded Windows adapter, not input injection.
This is a sampled guard, not an atomic lock/suspend or OS/transport
guarantee. Actual owner-operated physical qualification remains open.

## Fixed pipeline pending-demand loss

A pending authenticated demand's reply receiver is independently watched
while waiting for its monotonic deadline. Observed cancellation has
priority over a completed encoder publication; stop and existing
network-first cleanup follow. No additional authority is granted by the
timer or the wait. The packed D3D11 path retains all device, layout,
extent, pitch, map lifetime and post-unmap device removal checks; padded
row bytes are never copied. This does not preempt an already-running
native driver call or replace the operator's separate consent.

## Combined CLIENT terminal failure

Reaping a failed lane cannot erase its terminal failure at final session
close. Local input release and worker outcomes are both observed; a
locally requested abort does not turn a completed transport error or
panic into a successful stop. Screen/network cleanup remains separate
from input release. Both platforms keep worker-observed screen UI pulse
expiry or backwards time irreversible, with shared synchronization
against foreground renewal. This is not an OS-wide atomic guarantee and
does not expand consent, permissions or route admission.

## Isolated striping laboratory

A feature-gated fixture ALPN accepts only a pinned ephemeral peer, exact approved record budget and matching group/lane handshake. Distinct connections are checked separately. Each logical record has one credit and disjoint bounded destinations; no publication or receipt until all generated bytes match. Wrong peer/group/sequence, truncation, corruption and deadline fail closed. No production route, real capture, OS input, persistent grant, relay or automatic repair. A correlation nonce is not authorization. See STRIPED-TRANSPORT.md.

## Opt-in stripe recovery

Only explicit repair modes can retire the secondary and retransmit one missing bounded range over the already authenticated primary. No new path or grant is created. A fully malformed header or corrupted complete payload is terminal; only secondary transport failure or bounded delay may trigger a repair request. Sequence-specific receipt, irreversible retirement, one logical credit and full generated-byte validation precede ACK. A missing primary or repeated repair fails closed. No production codec or capture permission change.

## 2026-11-29 - Experimental ordered reassembly boundary

stripe_window is only compiled with lan-fixture. No new ALPN, listener,
route, grant, persistent identity, input/capture authority or default
protocol. Manifest limits and codec reference ordering precede payload
allocation and publication; reject conflicts and invalid geometry/codec
through the validator; discard stale committed data without issuing an ACK;
release all pending bytes on error/deadline/abort. A local receipt is not
proof of remote application acceptance; lost ACK after valid publication
is a terminal ambiguous outcome, not safe auto-replay. No new route or
relay on primary failure. The actual codec loopback test is test-only and
uses fresh pinned identities. The state machine is not yet a complete
wire/credit/timer driver and must not be promoted before full qualification.

## 2026-11-29 - Negotiated ordered-window fixture boundary

Functional revision 117f1939284427adffddd03d12d486b95beee238.
Separate experimental ALPN and exact budget/mode/group/peer/lane
validation; existing production negotiation and user grants unchanged.
One shared four-record window, bounded manifest admission, canonical
fragment assignment, bounded readers, single owner, ordered codec
validation and per-record commit receipt. One selective bitmap per
record, constrained to missing secondary-assigned ranges; no arbitrary
byte request, new connection or route. Retirement is irreversible.
Primary loss, repeated repair, invalid content or missing ACK terminates.
A committed receiver frame with missing ACK is an ambiguous delivery,
not permission to replay. Path observations contain no IP addresses,
and do not authorize migration or distinct-route selection. Fixed
diagnostic epoch and generated 540p Compact pixels only. No live screen,
OS input, new trust, persistent grant, relay, Android or production ALPN
change. Physical LAN connection was not established in this cycle.

## Adaptive fixture v3 security boundary

Adaptive share tags and their exact echoes are validated before data;
each canonical fragment has a negotiated lane, and repair requests
are limited to the missing secondary-assigned fragments of the current
manifest. An invalid tag, timing encoding, echo, repair mask, payload,
lost primary, or repeated repair is terminal. Reported timing is
advisory only, cannot change authentication, credits, deadlines or
receipts, and cannot open a new connection. Policy decisions are
bounded to three share masks on the already authenticated pair.
The nine previous fixture modes and production input/capture protocols
are not replaced. No new authority, persistent grant, route migration
or live desktop access.

## Continuous window v4 boundary

The isolated ALPN admits only the existing pinned peer/group and
exact version, mode, count and budget. Ordered admission and exact
per-record stream binding precede payload acceptance. Four global
credits bound both active and completed-but-uncommitted workers.
Detached reservations cannot be inserted into or committed until
their exact complete coverage is restored, with bounded capacity.
Only the ordered owner validates and publishes codec state. Repair
requests are one per record, exact sequence/epoch and subset of
secondary-assigned canonical fragments, with FIN fencing. No primary
fragment repair, no stream replay, no new route or connection after
secondary retirement. Invalid complete headers, trailing record data,
repeated requests, bad receipts and lost ACK fail closed. Cancellation
aborts the bounded worker set; an absolute record deadline also expires
silent workers. No native screen/input, product protocol or trust
changes. Unaccepted peer-initiated streams do not acquire application
credit; QUIC's own stream/buffer limits remain separate.

## Continuous adaptive fixture v5 boundary

The separate version binds an exact per-record share tag to the
manifest, echo and both authenticated streams. Pending records retain
their immutable mask; each repair bitmap must be a subset of that
record's original secondary-assigned canonical fragments. A bounded
timing report is advisory and included in the exact reverse stream
before FIN, so malformed or trailing control fails closed. Sample
confidence and hysteresis only choose among three masks; they never
authorize, open or migrate a new path, extend a deadline, grant a
credit or bypass complete ordered pixel validation. Old-share ACKs
do not train a new assignment. Secondary retirement remains
irreversible. Production capture/input authority and ALPN unchanged.

## Parallel binding and production receipt fencing

Post-echo parallelism does not allow speculative media data or a new
credit. The viewer reserves and validates the exact manifest before
echoing, and validates both stream bindings before starting workers.
A missing secondary is irreversibly retired; a malformed complete
binding or failed primary is terminal. Existing exact per-record
repair and ordered ACK fences still apply. No new ALPN or capability.
The production desktop sender now treats a disconnected receipt queue
as terminal before a new capture, and only uses validated ordered
priority feedback for quality and cadence. No new capture/input grant
or route is introduced.

## Bound parallel JPEG preview (v14)

Direct private IPv4 only (loopback diagnostics), explicit ALPN and
locally approved JPEG ceiling. Both peers verify pinned identity and
bounded profile; exact current display binding is echoed before the
host opens a persistent secondary stream. The viewer verifies its
setup, then the exact ordered logical sequence, offset and extent.
No new credit, path, input grant or automatic fallback. Either lane
failure or malformed content is terminal. The production workspace
requires actual successful JPEG decode and bound surface/mapping
acceptance before ACK. Failed decode invalidates the surface and
withholds the receipt; no partial publication. Legacy protocols and
independent input/3 authority unchanged. See PARALLEL-MEDIA.md.

## v14 unexpected stream ownership

After the primary and exact secondary binding are established, the v14
screen connection rejects any additional incoming peer-initiated
bidirectional or unidirectional stream. The guard runs concurrently with
normal ordered media/receipt IO. It never publishes an extra stream,
grants capture or input, or consumes another logical credit. A protocol
violation closes only that screen connection and cancels pending work.
Normal connection closure remains owned by the existing End/IO logic.
The negative QUIC regressions cover both peers and both stream types;
they do not claim a frame already decoded before a later fault can be
revoked. Earlier wire versions are unchanged.

## Local media pacing/credit controls

The optional v14 direct CLIENT window may only reduce the existing
ordered eight-record limit (valid 1..8); never serialize it or accept
a remote request to enlarge it. Both record and receipt counters
retain their absolute bounds, sequence, priority, End and fail-closed
checks. No capture request while local credit is full. The explicit
Windows private deadline waiter is session-owned after visible
approval; no global clock or permission change. Existing monotonic
early-return check remains mandatory. Stopping the screen cancels
the local waiter and joins its worker. Input/3 retains independent
approval, leases and teardown. No hidden fallback to another timer
if explicitly selected, no changes to old ALPNs.

## Retired presentation ownership and LAN fixture isolation

The surface keeps at most one bounded retired pixel allocation;
reclamation requires sole ownership, and complete keyframes overwrite
all pixels before publication. Held snapshots remain immutable;
failure clears the retired reference and invalidates the active surface.
No privilege or input change.

The explicitly ignored generated JPEG LAN diagnostic accesses no
personal pixels, saved grants or input. Only use independently
verified ephemeral public identities and assigned private routes.
Distinct pinned ephemeral identities and endpoints are used for v13
and v14 on both roles; no reuse of a learned route across ALPNs.
A separate v13 or v14 ALPN listener is selected for each trial.
Do not open firewall rules, broaden binds, weaken pinned identity
checks, or use the fixture as a production authorization mechanism.

## Bounded receipt observation

Observation is explicitly local. It does not consume an ACK before
the original ordered credit validator, change admission, grant input,
modify an ALPN or migrate a route. Sample history is bounded and
contains no frame content, identity or IP address. Only successful
sessions return a summary. Missing or impossible timing observations
are excluded and counted. QUIC counters are reported only across
contiguous observations of a unique selected direct path.

The optimized checked restart JPEG path validates the narrow plan
and exact approved geometry before allocating/decoding individual
strips, and each strip retains the bounded decoder's header and
extent checks. Other representations use full-image validation.
A failed decode cannot publish partially decoded pixels. No new
native codec, unsafe code, dependencies or implicit fallback between
wire protocols.

## Adaptive local admission boundaries

Adaptive credits require explicit locally approved direct v14 JPEG
CLIENT mode and approved maximum 2..8; no new wire field or remote
permission. The absolute ledger ceiling remains unchanged. A reduced
target below currently pending records only pauses new admission until
valid ordered receipts drain. The policy reserves one complete maximum
record under its own bounded logical payload ceiling before requesting
capture; there is no speculative send or unbounded allocation. Remote
receipts are authenticated and sequence-checked before observation.
Background, invalid timing, and missing/changed path evidence cannot
grant more credit. The policy never decides routes, input permission,
lease extension, codec integrity, ACK validity or fail-open fallback.
The original default and explicit fixed windows remain available.

## Compact and ordered diagnostic boundaries

Compact byte-wise palette validation is equivalent to the scalar
index rule, retains exact padding checks, and finishes whole-record
validation before mutation. No unchecked indexing or unvalidated
decode. The mixed-codec fixture uses explicit pinned ephemeral peers,
distinct protocol identities, bounded public cards/dictionaries and
approved mode/geometry. Expected decoded fingerprints and payload
references are diagnostic checks only, not authentication. No remote
route, user vault, native input/capture or new production capability.

## Region-aware presentation recycling

The mask is derived exclusively from the bounded, fully validated
absolute tile delta; malformed records cannot nominate regions or
mutate held snapshots. Reuse requires sole ownership and exact extent.
The mask union is valid only for the known retired base at the same
geometry; arbitrary decoder writes and keyframes invalidate it. The
original order, config checks, native input geometry epoch and v14 ACK
fence are unchanged. No unsafe code, additional peer capabilities,
or changes to transport or permissions.


## Experimental v15 receiver and canonical grammar boundaries

The lan-fixture-only receiver authority wraps the existing bounded reassembler;
it does not allocate a second payload buffer. Its fixed-size per-record metadata
binds the admitted fragment mask to the locally authenticated lane, enforces a
validated first keyframe before another admission, and gates epoch changes on
the exact last committed sequence and an empty window. An invalid control,
wrong lane, unsolicited/conflicting fragment, stale replay (no retained proof),
codec failure, primary loss or deadline is terminal. One repair is limited to
missing secondary-assigned fragments after irreversible secondary retirement;
the original primary transfer must be complete. Credit is released only by
ordered codec validation, not by a completed later record or repair.

The experimental fixed binary grammar is version 1, 52-byte controls and
40-byte fragment headers. Every envelope includes an explicit session identifier
and profile identifier, fixed version/magic, reserved zero fields, sequence and
epoch; manifest lengths and masks are canonical before allocation. Actual lane
identity is deliberately absent from peer-controlled fragment headers. Session
and profile identifiers are local comparison context, not authentication, proof
of a grant, or cryptographic connection binding. No new ALPN or product mode is
advertised. No I/O driver, timer/cancel owner, actual lane FIN proof, SessionOpen
or explicit retirement exchange is implemented by this grammar. A future
driver must pin both endpoint identities, bind a fresh authenticated session and
approved profile, verify direction, stream ownership and exact echoes, enforce
absolute deadlines even when no input arrives, and abort/join all owned work on
primary loss, ambiguous ACK, malformed input, cancellation or stop. Do not
alter v14, enable fallback, or accept untrusted codec bytes on the basis of
structural framing alone. Generated local tests are not physical LAN, production
security, or remote KVM qualification.


## Generated v15 QUIC laboratory (test only)
The lan-fixture test module recovery_v15_quic uses a dedicated test-only ALPN, fresh pinned ephemeral Minimal Iroh loopback endpoints and two bidirectional streams of one authenticated connection. A pre-shared fixture session/profile context is echoed on each stream; this is not independently negotiated SessionOpen. Fixed one-record credit and three synthetic exact-byte records. Real secondary FIN/reset permits one bounded missing-secondary repair on the primary stream; primary reset, wrong binding/context, invalid extent/content and invalid terminal controls/FIN fail closed. The cancellation guard closes incomplete connections before stream drop can synthesize FIN. Both endpoint roles must validate exact ordered receipts, End/EndReceipt and actual FINs. Mixed v14/v15 ALPN is rejected before session admission. No production ALPN, fallback, user data, input/capture, physical multichannel or throughput qualification. Future independent SessionOpen/identity and direction binding, explicit retired exchange, typed permits, cross-session/replay/lost ACK, primary connection loss, absolute deadline/backpressure and real codec containment remain required. The fixture currently uses authenticated Repair as the retirement notification; do not describe it as a separate negotiated retirement handshake.


## TLS-bound v15 laboratory and separate sliding proof (test only)
The single-record generated QUIC fixture now independently negotiates fresh nonces, exact opening/echo and a TLS-exporter-derived session identifier over the pinned ordered endpoint identities, connection direction and approved fixed profile. It verifies actual stream IDs and exact lane context. Secondary retirement has a separate exact notification/echo before repair; malformed exchanges, cross-session lanes with the same pins, lost acknowledgements and primary loss fail closed. This remains one outstanding record, one session per connection, synthetic codec only. The separate four-record fixture uses pre-shared fresh context, not the negotiated handshake; it proves ordered credit and exact secondary FIN/reset repair with an out-of-order complete record. It must not be described as an integrated negotiated sliding protocol. Integrate and independently qualify canonical peer bytes, timer/cancel/FIN ownership, resource accounting and real codec containment before any product ALPN. No v14/v5 or production default change. External HEVC RGB tests use locally generated data only; verified bitstream profile/quality is not proof of safety for untrusted remote media. Do not feed such bitstreams to a production decoder without bounded parser, containment and opt-in interoperability gates.

### 2026-11-30 integrated v15 / HEVC fixture boundary

The four-record sliding laboratory binds independent TLS-exporter negotiation, actual stream identities and retirement acknowledgements. Its six synthetic records share a conservative deadline; per-admission expiry and sustained refill are not qualified. Production v15 stays disabled. HEVC Annex B structural preflight is test-only: strict limits, canonical delimiters and NAL shape are not full syntax validation or decoder safety. One explicitly allowed prefix SEI is exercised using a genuine generated NVENC IDR AU; arbitrary media remains unqualified.


### 2026-11-30 — continuous credit and codec evidence boundaries

The new test-only primary-stream continuous v15 laboratory independently negotiates an exporter-bound context and validates 24 generated records with four outstanding and oldest per-admission expiry. It is separate from the negotiated six-record two-lane recovery fixture; continuous multichannel repair, aggregate resource accounting and production authorization are unqualified. The synthetic codec selection gate is cfg(test), with explicit evidence and exact keyframe barriers, not an actual encoder or production capability. CUVID planar parity on generated HEVC Rext full-range GBR is verified only for the tested stream profile; its yuv444p output label must not cause an automatic YUV color conversion. Raw plane interpretation is not general HEVC safety. Decoder containment, full syntax/profile limits and explicit negotiation remain mandatory.


### 2026-11-30 — continuous two-stream generated qualification and GBR boundary

The new test-only continuous striped profile independently negotiates a TLS-exporter context and binds actual streams 0/4. Four global payload credits, exact retirement/echo and selective repair precede nineteen primary-only refills with other records still outstanding. It proves deterministic FIN/reset and negative scenarios on one loopback QUIC connection, not independent physical paths, steady-state dual-lane throughput, total resource accounting or production authorization. The GBR adapter is cfg(test), allocation-free, explicit Rext 8-bit 4:4:4 identity/full-range and qualified backend labels only. Generated raw-plane parity and null-decode timing do not prove decoder safety or actual rendering/transport. No production ALPN or codec change. See benchmarks/desktop-v15-striped-gbr-throughput-20261130.txt.


### 2026-11-30 — steady dual-stream refill and generated RGB pipeline

The new test-only steady striped profile uses concurrent per-record two-stream reads/writes, alternates large/small fragment assignments and retains four global credits. Clean dual-stream completion and retirement at records8/15 are exercised on one authenticated loopback connection, with canonical retirement echo, exact repair and bounded oldest deadlines. Partial secondary payload, incorrect retirement and silent repair terminate after multiple refills. This is not a full independently scheduled asynchronous multi-record/lane implementation or physical-path qualification. Payload credit and two bounded scratch buffers are not total QUIC/process memory. The developer-only GBR benchmark uses generated trusted inputs, explicit CPU/CUVID plane labels, direct RGB packing and independent exact CPU output parity; no runtime decoder, input/capture, network or native presentation grant. Keep production ALPN/codec disabled pending the complete review/gates.


### 2026-11-30 — independent secondary workers and generated native GBR qualification

The test-only asynchronous striped profile 0x1527 owns independent secondary reader/writer tasks with bounded queues and single sender/receiver authority, deliberately reorders across records and requires exact ordered receipts, terminal FIN and worker joins. The separate steady profile proves late retirement/repair; asynchronous recovery has not been integrated. Logical payload credit is not total queue/QUIC/allocator memory. Fault injection reached and authority release are independently asserted. The opt-in generated GBR adapter and Windows native test accept only a locally generated, explicitly probed stream. Profile data is caller-attested at the converter boundary; no production decoder or transport permission follows. The native test verifies decoded CPU/CUVID bytes, Rust RGB packing and successful window submissions, not physical scanout or remote FPS. No new default features, production ALPN or codec routing.


### 2026-11-30 — asynchronous retirement boundary and copy ownership

Test-only profile 0x1529 observes an actual secondary boundary FIN/reset, joins both lane workers, validates exact context-bound retirement and echo, permits only assigned missing secondary repairs after primary completion, and never reactivates the secondary. Local fault injection waits for prior pair receipts; partial framing remains terminal, and the sender distinguishes local boundary loss from partial payload. Independent hostile-peer/long-loss/resource containment gates remain open. RAII copied-payload limits exclude metadata, headers, allocator/QUIC/OS/RSS. No production ALPN, codec or permission change.


### 2026-11-30 — observed STOP hostile-peer gate (experimental)

Profile 0x152c requires both independently observed exact secondary QUIC STOP and an exact context-bound retirement at an admitted full-window pair boundary. Independent raw peers verify terminal rejection of early retirement, wrong receipt/context/oldest/lane/mask/epoch, duplicate repair, repeated retirement, partial data, primary reset, wrong retirement echo and corrupt repair. Valid first repair is not replayed; corrupt bytes never receive a validated receipt. These are bounded generated fixture scenarios, not comprehensive hostile product qualification or proof of arbitrary physical failure recovery. See benchmarks/desktop-wan-v15-adversarial-20261130.txt. No production ALPN or grant change.


### 2026-11-30 — live cross-session replay and malformed admission (experimental)

The 0x152c raw-peer suite now rejects eight independent malformed opening/binding vectors before credit, a premature repair, actual observed STOP without retirement, silent repair and primary reset with a full outstanding window. A live authenticated QUIC session supplies its real secondary binding to a second connection using identical endpoint pins; the second has a distinct independently derived exporter context, rejects the stale binding without admission, and does not poison the first session. Both controllers release authority and copies and join workers. This establishes bounded connection isolation for the tested generated profile, not a physical-path or hostile production proof. Exact End/EndReceipt/FIN in this prolonged profile and variable extents remain open. No runtime grant, ALPN or dependency change.

### V15 independent terminal control regression (2026-11-30)
On qualification commit `cc976700bc7f3a4d2afb4041c8938f7e9e032675`, independent raw peers exercise malformed End/EndReceipt sequence, partial envelope, trailing bytes, and withheld FIN in each direction after 1200 valid receipts. The peer remains live in withheld-FIN cases; invalid End must produce zero EndReceipt bytes. All eight scenarios reject successful terminal completion, retain zero repair/retirement events, and join workers with released credit/copy authority. Both Windows and Linux full filtered V15 suites pass 59/59. This is test-only evidence for authenticated synthetic loopback, not a proof of runtime memory usage, post-repair terminal behavior, physical path independence, hostile Internet penetration testing, or production readiness. See `benchmarks/wan-v15-terminal-report-20261130.txt` and raw evidence. Pending: post-STOP terminal matrix, entirely silent terminal, malformed sender-side opening, cross-session control/data replay after admission, independent route authorization and physical cohort.

### V15 terminal rejection after independently observed STOP (2026-11-30)
At f7f1c232511fa25cb1fe1f5351d9a82d1507c0a1 the observed-stop fixture independently exercises exact retirement and four assigned repairs before malformed or silent terminal controls in both roles. 1200 valid records, 65570 repair bytes and 1189 primary-only refills per recovered case; successful terminal completion forbidden; workers joined, authority and copies released. Tests also cover a wholly absent terminal control without retirement. No runtime/production ALPN change. These are generated authenticated QUIC loopback tests, not independent physical route proof, hostile WAN qualification, or total memory accounting. See the recovered-terminal report. Cross-session admission replay of controls/data/retirement remains pending.

### V15 admission and live session replay rejection (2026-11-30)
At d1878b3ad34eef20872956ebfb3e13b8f6dd9b59 the generated observed-stop fixture rejects 14 malformed responder opening/binding/FIN cases before record credit and six independently serialized live cross-session replay cases after authentication with identical pins and distinct exporter contexts. Both primary and secondary data lanes and retirement/repair control are exercised. Legitimate session advances after the other rejects; no invalid receipt or repair and no retained authority/copies/workers. Tests are bounded authenticated loopback characterization, not proof of arbitrary replay immunity or physical-path isolation. The generated WAN V15 Windows fixture verifier checks exact extracted regular files, bounded metadata/binary and trusted revision/SHA-256 without executing the executable; integrity is not publisher authentication. No production transport change. See admitted-replay report.
