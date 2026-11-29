# KVM experience: connection cards, local cursor and spatial transitions (preview.13)

## Operator flow

1. Choose BASE (the central keyboard/mouse) or CLIENT (the device to control). A role never grants access. Existing full identity/manual pairing remains available.
2. Android BASE: Copy BASE connection card. Android CLIENT: Copy CLIENT connection card, confirm the private address and port, then Copy connection card. The active network's unique private IPv4 is prefilled when available; otherwise enter it manually. Transfer the public card to the other owner via a trusted channel. On desktop use `intralink connection-card` (BASE) or `intralink connection-card --address PRIVATE_IP:45100` (CLIENT). A Hybrid explicitly chooses which role to advertise by supplying or omitting the route.
3. Android: Pair a BASE/CLIENT, Paste connection card, set the local peer label and unlock the local vault. Desktop: `intralink pair-card --name DEVICE_LABEL`, paste the card. Verify the complete identity independently; confirm on both devices. The card is only an unsigned convenience representation of existing public fields, not an access token, signature, discovery result, authorization, or proof of identity ownership. No passphrase, private key, stored grants, or automatic enrollment. Canonical syntax and limits in crates/intralink-core/src/pair_card.rs. Copy/paste only on explicit local action.
4. Choose the independently approved scope: screen only (existing MediaProjection UI), input preview (below). Simultaneous screen+input is still future work; the existing registry and vault lock deliberately exclude overlapping sessions. The actual Windows/Linux input adapters remain separate and optional.

## Android input-only preview

Open Mouse and keyboard preview under a previously paired inbound BASE, review its full identity and enter the passphrase. Press Approve mouse and keyboard preview locally. The client will bind only the selected private route and listen for the pinned BASE. This is a normal non-exported foreground Activity, not a persistent service. No new Android permission, AccessibilityService, ADB injection, IME, overlay permission, screen projection or other-app control. Input is scoped strictly to the test canvas: normalized pointer, left/right/middle button state, bounded scroll counter and local ASCII text with a bounded physical HID subset via the Android virtual keyboard map. Modifier chords and unsupported text keys do not execute system shortcuts. The canvas has a visible high-contrast arrow with exact normalized hotspot; the glyph points inward at the edges so it remains visible. The local Stop button and identity/password form are outside the remote canvas. No recording or text persistence.

Use a separately approved Windows BASE with `intralink input workspace --device DEVICE_LABEL` (input-preview build), or Linux focused source with input-x11-preview. One input lease at most, 60 seconds after handshake, existing pinned input/1 ALPN, single outstanding delivery and ACK only after local UI acceptance. Native Rust verifies role, saved full peer identity, private address, reloaded vault and session reservation. JNI calls the bounded foreground app sink; main-thread dispatch checks current approval, focus, attachment, visibility, ordered sequence and 220ms event expiry. The worker rejects a timeout and closes the connection; no retries. On deactivate/end, local stop, focus/pause/destroy, disconnect or timeout, release app-owned held state and hide the cursor. Existing screen/probe grants do not silently confer input scope. No claim of cross-app input.

The physical generated acceptance uses the normal app canvas and normal runInput JNI through a test-only Activity launch, a fresh encrypted temporary vault and generated events from the Windows Rust example. It checks actual cursor pixels, exact state, typed test characters, click, scroll, release and revocation. Use only the owner-selected physical device and an unlocked foreground display. It does not exercise the manual pairing/approval UI end-to-end or arbitrary Android apps.

    cargo build --locked -p intralink-transport --example android_input_acceptance --release
    python -B -u tools/verify_android_input.py --serial OWNER_ADB_SERIAL --android-ip OWNER_PRIVATE_IP --controller PATH_TO_EXAMPLE

## Spatial arrangement and portal

Windows focused KVM pad (`intralink input workspace --device CLIENT1 --device CLIENT2 --spatial`) starts SAFE. The local card is numbered 0, remote cards 1..8 remain tied to their paired identities. Drag a populated card onto another cell while SAFE to swap or place it in empty space; F9 arms, F12 returns local and disarms. The arrangement is session-local in this preview. Move within the visible pad, never outside it. One active host at a time. Existing 80ms dwell and old-host release/new-host activation acknowledgments remain authoritative. A held key or mouse drag across zones releases and disarms; it never transfers a partially held chord or drag implicitly.

The local portal renderer samples only a bounded patch (radius up to 44px, 220ms), applies a small swirl/lens and colored ring, then clears; blue while a shared-edge transition is pending, green only following confirmed activation. This is a visual cue in the application pad, not a desktop compositor effect. It does not change hit tests, cursor coordinates, input grants, capture pixels or network data. The OS's local cursor remains visible. No continuous full-screen effect or busy spin.

Core screen_topology.rs separately provides deterministic rectangular topology for upcoming physical-edge native adapters. It validates one BASE and up to eight CLIENTs, unique identities, signed positions and mixed sizes, no overlaps; transfers only across truly touching edges with overlapping tangent intervals, preserves tangent position and arrives one pixel inward. Gaps and corners fail closed. DPI units and native monitor enumeration still require integration; no physical desktop hook is added.

## Future acceptance

Persist user-defined named layouts; visual editor with actual screen dimensions, offsets and preview; native topology-aware edge routing with emergency release and raw-input permissions; CLIENT cursor in the correct logical/physical coordinates, system-supported input adapter and independent consent on Android. Design separate read-only, input-only and simultaneous grants. Use standard platform APIs, never privileged injection, unattended control or bypass of OS authorization. Android system-wide gestures/keyboard require separately designed user-enabled platform permissions and qualification; investigate supported Bluetooth HID or Accessibility/IME alternatives with minimal scope, clear disclosure and immediate revocation. Do not conflate gesture injection or app text editing with native physical mouse/keyboard semantics. H.264 remote admission remains separate from the proven portable media path.

## Preview.13 corrected candidate verification (2026-11-27)

The former Gradle lock cleared without intervention; PID 34464 exit 0. Corrected final Android candidate retained in dist/android-input-preview13-final-20261127, package and host JVM gates passed, all ten SHA256 entries verified. Exact corrected Debug/test APKs installed and physical Windows-to-Android app-canvas test passed 16/16 records, max ACK 42039 us, cursor/text/release/revocation confirmed, projection null and services empty. This is not system-wide or simultaneous screen/input. Release APK/AAB unsigned and existing Gradle version advisory remains. Hosted Windows/Linux and X11 candidates for de1b952 verified and retained; Linux Xvfb is isolated, not physical KVM. Rust CI at cf558d1 passed; corrected Android CI run 46062585650 was dispatched. Full hashes, paths, exact revisions, scope and blockers: [benchmarks/android-input-preview13-final-20261127.txt](../benchmarks/android-input-preview13-final-20261127.txt). Public preview.4 unchanged. Next implement secure graphical pairing, persistent layout and native consented input/portal integration; do not repeat completed unchanged gates.

## Focused portal rendering and local intensity control (2026-11-27)

Windows spatial input pad only: while SAFE with no active remote target, press F10 to cycle FULL, REDUCED and OFF. F10 remains an ordinary remote key when armed and an active client is selected. The window title shows the local preference. The preference is session-local. The 220ms pending/confirmed visual cue fades in and out; full mode saves at most 89x89 pixels, reduced mode at most 53x53, off mode skips drawing. The renderer restores exactly the previous affected patch and redraws the underlying 960x540 pad only on layout/connection/focus/armed state change. MiniFB still submits the full pad buffer when presenting; no physical compositor or real desktop pixels are captured or distorted. No coordinate mapping, dwell, ACK ordering, session authorization or wire behavior changed. Test details in benchmarks/kvm-portal-patch-20261127.txt. Physical monitor edges, destination-side portal and persistent settings remain pending.

## Preview.14 dashboard and spatial UX (2026-11-28)

Implementation: 1f4b8fd (desktop), 13c86e2 (Android), bc70577 (status resource encoding). The Android dashboard uses native widgets, a centered scrollable layout, named paired-device cards, role-specific actions, card-first pairing and collapsed advanced details. CLIENT copies a card directly only when the private IPv4 route is unambiguous; otherwise review the route manually. Always independently review the full identity and approve pairing; pairing alone cannot grant input or screen access. Separate session consent remains mandatory. Cancelled subpages return to the foreground dashboard; pause clears the cached public summary and locks the vault again. No new permissions, native protocol, dependencies or lockfile changes. The Windows focused spatial pad shows device names and distinct disconnected/ready/active states with local START/STOP and portal intensity controls; existing keyboard shortcuts, dwell/ACK and release safety remain. Layout is still session-local and not a physical desktop edge implementation.

Validation and outstanding exact-build gates: benchmarks/ux-preview14-20261128.txt. Preserve all earlier candidates and public preview.4. Next: complete corrected APK/AAB and emulator acceptance (test argument dashboardUx=true); qualify the exact desktop release and hosted platform candidates. Then persistent named topology, authenticated QR/discovery, session manager, physical consented cross-platform input, destination portal and safely negotiated media. Do not represent local widget tests as physical device acceptance or the card as an authentication secret.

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

## Screen-only graphical device selection (2026-11-28)

Current Windows and Linux desktop-preview source supports `intralink workspace --choose`. The shared native selector lists existing outbound paired devices with up to 128 records, eight per page, and up to eight selections. In Screen mode it uses saved routes only, no input announcement scan or misleading input availability status; each CLIENT must separately approve screen sharing. Continue selects devices without granting any new capability, then the existing read-only workspace and negotiated receiver resource ceilings apply. The selected vault remains locked. The screen picker supports the same global codec/negotiation, resolution/FPS ceilings, auto-profile and fullscreen options; `--device-limit` is intentionally exclusive with `--choose` (use explicit names for per-device overrides). Existing CLI `--device NAME` and Windows input-only `input workspace --choose` are preserved. No combined screen/input mode, global hook, native physical edge transfer, automatic connection to unknown hosts or wire change. Tested native generated-window rendering of screen and input states, not physical remote screen sessions. See benchmarks/kvm-signed-pairing-screen-selector-20261128.txt.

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

## Unified spatial layout and physical KVM phase

Current Windows source integrates the existing authenticated topology editor, persistent arrangement and compact foreground physical-edge KVM into the multi-CLIENT BASE workspace. See [MULTI-CLIENT-CONTROL.md](MULTI-CLIENT-CONTROL.md) for the precise new approval, map, stop and ownership flow. The physical mode is explicitly input-only and pauses visual interaction while keeping screen workers connected; no new OS authority or global hook. Physical acceptance and native portal refinement remain open.

## Native transition cue refinement

The physical-edge preview reuses the saved BASE portal preference (FULL,
REDUCED, OFF) for the compact or fullscreen foreground capture and the local
return cue. On confirmed activation and entry Move, the owned local capture
panel displays the normalized ACKed entry in a small diagram and an optional
220 ms generated swirl. The marker represents the **entry** coordinate, not
a streamed live remote pointer. The animation is drawn only on local
application pixels, at a bounded 16 ms frame interval, and the modified patch
is restored exactly. The stop text stays visible. The active capture never
has a separate native portal overlay above it.

On a clean return to BASE, the old owner acknowledges Deactivate, Raw Input
is closed, the pointer is placed by the existing checked return path, and the
capture is destroyed; only then may a click-through, nonactivating native
arrival ring appear at the exact normalized return point. It is hidden
before any new capture and on stopping. No extra sleep or handoff dwell is
added for animation. OFF creates no native return overlay and no animated
panel; a static acknowledged-entry marker remains available.

The CLIENT's locally selected `--entry-portal full|reduced` now gives
distinct expansion on the first accepted Move after Activate and contraction
on an accepted Deactivate at the last accepted Move. The latter indicates
release, not proof that another host received control. End, emergency
cleanup, failed/invalid events and a new activation clear the cue state.
Repeated motion does not retrigger the arrival. The receiver's optional
visual failure is logged and disables only its cue, never converts a
successfully applied input/release into an error or creates authority.
The sender never remotely configures the CLIENT's visual preference.

Native pixels are premultiplied and clipped to the approved physical
monitor, including negative desktop origins and corners; the transparent
center and click-through/nonactivating flags remain. There is no reading or
distorting of desktop pixels, no hiding or forcing the system cursor, no
additional input injection, and no new wire format or permission. The
operating system's cursor remains responsible for actual visibility;
applications that intentionally hide it are not overridden. BASE departure
feedback while the foreground capture owns input is in the panel, not an
unqualified global desktop overlay. The physical bilateral UX and performance
still require owner-authorized real-device tests.

## Native Linux CLIENT cue (source preview)

The native X11 foreground BASE retains the reviewed local map cue.
The Linux bound CLIENT can independently opt into a native shaped
arrival/release ring (`--entry-portal full|reduced|off`, OFF by default).
Only accepted native input records drive the shared one-shot gate.
The separate local visual worker uses X11 SHAPE 1.1, empty input region,
clipped geometry, protected stop-window bounds, bounded animation and a
local UI lease. This is a noninteractive shaped ring, not an alpha-blended
desktop-pixel distortion. No raw/global capture or hardware qualification
is implied. The BASE preference cannot enable the CLIENT's effect.

## Preview.18 native P2P app canvas

A separate Android card action now selects native app-canvas input, retaining
the existing LAN action. Windows and X11 use input native-canvas --device
NAME --online-relay HTTPS_ORIGIN, one signed native paired CLIENT and an
explicitly reviewed direct route. F1 activates the focused app canvas,
F12 releases, Escape closes. The canvas does not describe a monitor,
cannot join a physical spatial topology and does not share the screen
binding. Android's visible cursor and app-local state remain; screen sharing
and canvas input cannot run concurrently. The Windows owner acceptance menu
includes separate screen-only and native canvas actions. Physical Android
and WAN qualification remain mandatory.

## Preview.19 app canvas usability

Android input review uses the shared native color, button and field tokens
and a scrollable review area. Active sessions collapse setup controls,
leaving more canvas space and an independent local Stop. The native route
failure message identifies rendezvous, direct path and paired BASE as checks.
The canvas shows vertical and horizontal scroll separately. Each approval
owns its callback and local state; old queued callbacks cannot affect a new
approval. Heartbeats no longer trigger redraw. The physical layout and
accessibility behavior require actual device testing.

## Preview.21 dual app capabilities

Android paired card has a combined screen + app canvas option with
separate checkbox and OS permission; review is scrollable, local stop
buttons remain visible, and foreground canvas is expanded after
approval. Desktop input native-canvas --with-screen opens a separate
read-only viewer and existing focused canvas pad over one registration.
Use F1 only in the pad; F12 releases; closing either window ends that
lane. Read-only video is intentionally never used to map physical input.
The actual Android and dual-window experience remains a device test
gate; no physical KVM or system input claim.

## Android Preview.25 connection-first dashboard

Show secure signed pairing prominently, group inbound LAN screen and
app-input actions first, and disclose native internet/direct P2P
capabilities only on an explicit selection. Explain route requirements
and app-only input scope. Device cards remain paired/not connected
until an actual session is approved; no automatic route switch.
Role-guided QR pairing reduces manual identity entry and shows the
next action and code validity. Existing manual, LAN, native and
combined capabilities remain. Android input remains app-local.

## Desktop connection-first wizard (2026-11-29)

Windows/X11 now has graphical local setup, unlock, role-specific
signed enrollment and QR copy/typed paste, with the same public BASE
card and signed messages as Android Preview.25. The extracted
candidate includes launchers. Choose local network or direct P2P
explicitly; the wizard never silently switches routes or grants input.
The next UI integration is a graphical device/session home that
selects actual capabilities and an explicitly trusted rendezvous,
without terminal credentials. Real bilateral GUI and clipboard
qualification remain separate from generated-window and vault tests.

## Guided desktop device home (2026-11-29)

The existing setup/pairing launcher now opens a role-aware device home
and starts the existing BASE screen-only workspace through explicit
local or internet route selection and graphical review. Up to eight
saved CLIENTs; visible identity suffix in selector cards, complete
identity in review. No online badge inferred from pairing. The normal
workspace overview shows independent waiting/live/stopped slots and
local focus/fullscreen controls. Return to home requires fresh unlock.
Static forms now redraw only on content changes, and shared local
complete-click policy prevents stale gestures. CLIENT share/input and
physical combined KVM still require existing separately approved
flows; integrating those into the graphical home is the next step.

## Guided screen sharing on both desktop roles

The graphical home now allows BASE to view paired LAN screens and
CLIENT to explicitly share one selected display over LAN. The
role-aware path removes manual address entry in ordinary LAN pairing
and sharing, uses the existing v12 bounded screen engine and keeps
scope review and stop visible. Saved device labels include pinned
identity suffixes; the complete BASE identity and actual screen
geometry appear during review. No new automatic status, route switch
or input grant. Graphical native CLIENT sharing, combined KVM,
physical bilateral UX and platform-native visibility/lock tests are
the next product gates.

## Guided internet screen sharing on Windows CLIENT

Your Devices now offers a separate Internet Direct P2P sharing
action in the full Windows candidate. The user selects an already
approved BASE and explicitly reviews the trusted HTTPS origin and
actual primary display. A waiting/sharing indicator supports Stop
through click, Escape or close; observed desktop loss/stall latches
stop. It is read-only; the BASE cannot arm a keyboard/mouse through
the v13 screen binding alone. The existing combined CLI/dashboard,
topology and input workers remain intact. Next integrate combined
screen/input and independent scope/stop controls into the graphical
home, then extend native host to X11 with its real visibility and
session guards. Do not show online status from a saved grant.

## Combined guided device home and explicit spatial preview

The home now exposes the existing unified BASE and CLIENT engines rather
than creating another remote-control implementation. Full Windows
(WGC/input) and native X11 builds offer a role-appropriate combined
action after pairing. Choose LAN, native direct P2P, or the separate
2-8 CLIENT native spatial BASE option. Native CLIENT uses the ordinary
Internet Direct P2P combined option; it still reviews and approves
each scope separately. All routes open the existing SAFE workspace
and existing stop-only CLIENT dashboard. Multi-device selection,
current display-bound layout review, card/map navigation, separate
screen workers, exclusive keyboard/mouse ownership and release-before-
switch continue to use the existing engines. Advanced local port choice
is optional; no remote IP entry is required for native identity-only
pairing. A saved grant does not claim online presence.

## X11 physical transition presentation refinement

The fullscreen physical control panel keeps a complete checked pixmap.
State/owner changes use the full 960x540 canvas; animation-only updates
restore and repaint only the union of the old/new bounded effect patch.
The ordinary FULL effect region is at most 89x89 pixels; REDUCED and OFF
retain their existing behavior. This is local UI work, not the capture
or network media pipeline. No visual marker affects input authority.
The 100ms active motion deadline is unchanged. Local exit causes are
reported on the SAFE map only after the previous owner has been
acknowledged released (or no remote owner existed). Errors in ACK or
native geometry still cancel the input workers.
