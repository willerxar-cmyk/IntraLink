# Input-only software KVM preview

## Goal and current scope

IntraLink separates screen viewing from input control. A device may act as Host or Controller; Hybrid profiles may have independently paired inbound/outbound identities. The first Windows input preview is explicitly enabled by the `input-preview` build feature. It shares mouse movement, three mouse buttons, horizontal/vertical wheel and a bounded physical keyboard subset without transmitting a screen. Up to eight independently connected paired Windows hosts can be selected from a central foreground pad. It is not an unattended input agent, global desktop edge hook, or clipboard/file transfer. Current desktop source permits independent simultaneous screen and input commands for the same encrypted profile, with separate local consent and capability reservations. See [session coexistence](SESSION-COEXISTENCE.md). Same-process multiplexed hybrid roles and a combined viewer-control window remain future work.

The current Windows host acts on its existing interactive desktop through the documented SendInput API; no elevation, privileged driver, secure-desktop bypass or global keyboard interception. The controller captures only while its own MiniFB window is focused. It maps its pointer to the remote primary display. Use on distinct physical machines with the local owner present, a trusted private LAN, a nonsensitive desktop and no elevated applications. Do not run multiple input hosts or same-machine controller/host profiles on one desktop. Physical input, international keyboard layouts, modifier interaction with simultaneous local physical input, automatic key repeat, DPI, multi-monitor coordinates, focus and recovery require explicit physical acceptance. A successful injection API return is not proof of application handling or on-screen action.

## First use

Build with `cargo build --locked --release -p intralink --no-default-features --features input-preview,jpeg-simd,resource-monitor`, or use a separately labeled public preview built with that feature. The input adapter does not require WGC, CUDA or NVENC. Follow README pairing: initialize a host and central controller, independently verify full public identities, save directional inbound/outbound grants. The outbound route must resolve to an actual private IPv4 input listener. Use a separate input port and the explicit BASE `--input-port` override if the saved port serves screen sharing. Stop the competing listener if it uses the same port. Do not expose the port to the internet.

Host (on each distinct physical machine):

```powershell
.\intralink.exe input host --bind HOST_IP:45100 --controller central --seconds 300
```

The owner must unlock and type APPROVE for this distinct input capability. A red, topmost stop window is shown before accepting the single pinned peer. Close it or focus it and press Escape to revoke. Ctrl+C is an emergency process stop; abrupt process termination, OS/driver failure or a physically held local key can prevent perfect release, so keep a local keyboard/mouse and stop access locally if needed.

Controller:

```powershell
.\intralink.exe input workspace --device workstation --device notebook
```

Approve the visible pad, wait for the named paired hosts to connect, focus the pad and place the pointer inside. F1–F8 select the matching device in command order, F12 returns local, Escape closes. The pad sends no input until explicitly activated. Leaving the pad with the pointer deactivates the selected host; losing foreground focus while active disconnects rather than delivering stale events.

Optional spatial mode:

```powershell
.\intralink.exe input workspace --device workstation --device notebook --spatial
```

The named grid displays the local BASE and selected CLIENTs. Current source saves the last arrangement and portal mode for the same identity set. Ready hosts are blue; active green; unavailable gray. Review the layout and click START or press F9 in the local BASE card to arm. RESET restores defaults while SAFE. A target must remain under the pointer for 80 ms with all local keys/buttons released. Crossing to a new zone releases the preceding host before any new activation; moving a held chord or drag across a zone disarms the pad, requiring explicit F9 again. F12 disarms and releases; zone 0 is local; leaving the pad disarms. Escape closes. This is a spatial *in-window* KVM, not yet movement across the physical edges of the controller's real desktop. No global hooks are installed.

## Wire and ownership

- Separate `intralink/input/1` ALPN, pinned identities, private-LAN CLI policy, exact eight-byte hello/ready and bounded host duration. No authority inherited from view/probe; pair records identify devices but a fresh local input-specific approval remains required.
- Fixed 12-byte canonical event records (big-endian sequence, tag, flag, two 16-bit fields, reserved zero). Tags: Activate, Deactivate, Heartbeat, End, normalized Move, physical HID Key, Button, bounded Wheel. No strings, arbitrary OS key codes, shell, files, clipboard or executable data. Reject reserved bits, gaps, invalid values, repeated transitions, inactive input and post-End traffic.
- One outstanding input record per host; ACK is the exact sequence after local sink acceptance. Each controller worker has a bounded 16-event queue. Consecutive unsent absolute moves with no held key/button or acknowledgment may be consolidated; drags, wheel events, key/button transitions and focus barriers remain ordered. Queue residence plus acceptance is bounded to 500 ms for interactive commands; saturation or expiration fails closed, never discards a key-up while silently continuing. See [INPUT-QUEUE.md](INPUT-QUEUE.md). Bound to 512 records per one-second accounting window, 3600 s maximum, 3 s IO/idle deadline, 120 s acceptance. No changes to media wire versions or eight-record media credit.
- The controller has one active remote focus. A switch has a distinct old-release and new-activate confirmation; an old host's release ACK is required before another host can receive input. Each switch command uses the 500 ms interactive budget and checks foreground focus/stop. Inactive connections may maintain heartbeats; active heartbeats and commands require a recent 1 s foreground UI lease, so an independently running worker cannot indefinitely keep an active session alive after UI failure.
- The native input boundary independently validates the ordered state and constructs explicit Windows INPUT variants. Track successfully injected keys/buttons and release only that owned set on Deactivate, End, local stop or ordinary disconnect/error. Native cleanup is best effort under OS rejection or abrupt process termination; no claim of hard preemption or preservation of simultaneous physical key state.
- A failed inactive slot does not automatically activate another. An active failure or uncertain switch aborts the controller workspace rather than risk two active hosts or stale events. Fresh local approvals are required to reconnect. No key content or remote input payload is logged.

## Qualification gates

Test the actual portable parser/state/focus/layout, every supported native scan mapping without OS injection, local reserved controls, UI lease, render geometry, CLI private-network policy, authenticated 3/8-host QUIC, hostile sequence/inactive input, wrong peer, local acceptance rejection and disconnect release plan. Test locked CPU, WGC, NVIDIA, input and independent scalar builds with strict Clippy. Preserve video visual, capture-lock, staged-readback, retarget and geometry regressions. Automated tests use ephemeral loopback with an explicit test sink and never inject into the developer's physical desktop.

Before production or enabling global desktop edge capture, qualify on two and then eight distinct owner-approved devices: verify actual mouse movement/buttons/wheel/keyboard, physical screen-edge topology, focus loss, drag/chord release, disconnect/idle/abort/denied OS input, latency and CPU, keyboard layouts, multi-display DPI, independent inbound/outbound grants, no capture or injection outside the authorized session, and visible local stop. Do not claim physical qualification from loopback or scan-code construction.

## Next steps

Create a native local input-source boundary with explicit opt-in and a reliable emergency release gesture, actual physical display topology and coordinate/edge hysteresis, suppression of injected feedback, raw input/physical-layout semantics and coalesced pointer motion without dropping key/button transitions. Qualify Windows first, then permissioned Linux X11/Wayland, macOS and supported Android/iOS roles. Integrate independently authorized view/input/resource capabilities into one connection manager and support Hybrid direction changes with separately scoped consent, independent revocation and no implicit reciprocal permission. Clipboard, files and audio need their own grants and bounded protocols. See REFERENCES.md; no external KVM source copied or linked.


## Linux X11 receiving-host development candidate

The opt-in input-x11-preview feature adds a native X11 CLIENT (Host) using the existing input/1 protocol. Build without any video or GPU dependency:

    cargo build --locked --release -p intralink --no-default-features --features input-x11-preview

On a distinct, owner-authorized Linux machine with a local X11 login, initialize and pair the controller identity using the existing encrypted vault. Then run:

    ./intralink input host --bind HOST_IP:45100 --controller central --seconds 300

Type APPROVE locally after comparing the complete peer identity. The application opens a managed red stop window before binding the listener. Click the window or press a key inside it to stop. Closing, unmapping or receiving an obscured visibility event also stops the session. The window manager is asked to keep it above normal windows; if it cannot remain fully visible the session is not allowed to continue. Never minimize it, use a sensitive desktop, or leave the owner absent. Windows BASE uses the same input workspace command and ALPN as before. Linux BASE now has a separate native focused-window source using the shared QUIC worker; both directions remain under native qualification.

The native crate uses safe Rust XCB checked requests, XTEST 2.2, XKB 1.0 physical key names and RandR 1.5 monitor queries. It refuses Wayland/XWayland, SSH environments, nonlocal display addresses, multiple screens/monitors, incomplete/ambiguous physical keyboard maps, unsupported pointer mappings and invalid geometry. This is a conservative first adapter; no guessed keycode fallback. Mouse coordinates map to the one active monitor covering the X11 root; three buttons and bounded wheel events use the standard X11 button mapping. Geometry/keyboard/button mapping changes cause fail-closed stop. Physical key positions are mapped at the destination; desktop source capture and international layouts still require real-device tests.

Every record is independently validated against the ordered input state. Checked server requests precede ACK, which does not prove the destination application processed the event. Track the original physical code of potentially accepted downs; release nonmodifiers before modifiers and clean up session-owned buttons, including a partial wheel operation. Reject down when the same key/button is already locally held. The X11 server cannot distinguish all concurrent local and injected input ownership; cleanup is best effort if the server hangs, connection dies, process is killed, or hardware/local input changes concurrently. No privileged driver, input grab, background service, access-control changes, or global input capture. The stop window's visibility and actual session-lock behavior depend on the real window manager; do not treat X11 as a security isolation boundary or use with privileged applications.

Native and transport layers are shared through input_host.rs; Windows still uses its prior foreground MiniFB stop window and SendInput adapter. The new X11 candidate workflow runs strict lint, pure tests, an explicitly isolated authenticated Xvfb test for actual XTEST movement/key/button state, release and stop, then the CPU-only application build and CLI tests. The native test is ignored by ordinary cargo test and must only run on a disposable Xvfb display. No physical desktop injection in automated tests. Linux builds without the feature retain their previous behavior. No release promotion until native CI and physical acceptance are reviewed. See SECURITY.md and PLATFORMS.md.


### Linux BASE focused source

The same input-x11-preview feature now exposes the manual workspace:

    ./intralink input workspace --device workstation --device notebook

After fresh local APPROVE, the managed XCB input pad opens and must become visible before the endpoint connects. Click/focus the pad, place the pointer inside and release F1-F8 to select a ready paired host. F12 deactivates; Escape closes. One active target at a time. Linux spatial zones are not yet exposed. X11 BASE reads only events delivered to its own window; no root input subscription, global hooks, input grabs, elevation or background source. XKB physical positions are mapped bidirectionally. Detectable auto-repeat is configured for this X11 client only; quick key/button taps are retained in event order rather than inferred from snapshots. Unsupported positions are never translated to arbitrary OS codes. Neutral state is checked locally before activation; a selected target receives no input before approval and the old-release/new-activate ACK barrier. The source latches observed focus loss, pointer leave, resize and obscuration even if focus/pointer returns during the same poll; interruption while active disconnects the workspace. Window close, unmap, keyboard mapping change, event flood and uncertain switch fail closed. Actual focus, pointer and map state queries are pipelined; no global input contents are logged. A held-state query is used only to check neutral activation while the owned window is focused.

The initial Xvfb receiving test on run 46031196903 failed with BadAtom (ChangeProperty) because the XCB atoms macro defaults to only_if_exists=true. Explicitly intern required window-manager atoms with only_if_exists=false on both native windows. Managed controller startup now waits for actual map/visibility. The isolated Xvfb gate exercises both native receiving and native focused source paths, including fast taps, reserved controls and observed boundary interruption. The ordinary test run never injects input. Physical multi-machine KVM, alternate keyboard layouts, actual window-manager behavior, local input races, physical screen-edge transfer and Wayland portals remain open. See SECURITY.md.

### X11 native regression correction (2026-11-27)

Hosted run 46032192257 passed native lint and ordinary tests, but the two isolated Xvfb tests failed: receiving adapter reported stop window/display changed; source did not observe the F1 selection. The prior BadAtom error did not recur. Preserve these failures. This change compares physical names, complete core keysyms, modifier and pointer maps when a keyboard/mapping notification arrives, rather than treating every identical notification as a topology change. A real mapping change, RandR topology event or local stop still closes the session. Added non-sensitive stop reason labels and record-specific context in the native test, explicit test-only root focus in the disposable Xvfb host, and receiver-side round-trip fences after checked requests from the test driver. No assertions removed and no real desktop injection. Linux target strict Clippy passed (PID 5532 exit 0). Root cause of the remaining Xvfb failures is not fully proven; new CI is required to confirm the correction.

### X11 receiving runtime passed; source branch correction

Hosted run 46033111814: native receiving Xvfb test passed (movement, key and button state, deactivation release, unmapped stop). Native source failed before F1 selection, closed=true. Inspection revealed that the previous automated source edit did not match the formatted match branch; its MappingNotify/Xkb handler still unconditionally closed the pad. Replace that exact branch, batch mapping notifications and compare the complete snapshot before returning events. Add specific generic stop reasons, recognize only WM_PROTOCOLS/WM_DELETE_WINDOW close messages, verify reverse F1 mapping and retain all existing Xvfb assertions. Final target Clippy PID 27544 passed. New hosted validation is still required; no claim of source native success yet.

### Corrected native X11 regression status (2026-11-27)

Run 46033717616 at exact commit 3f01ac0 passed strict adapter lint/tests, both native Xvfb source/sink tests and CPU-only X11 host/workspace lint/tests. Combined desktop build and package status must be checked separately. This resolves the previously observed F1-selection regression within the isolated X server only. No physical KVM, Wayland or global-edge qualification.

## Capability-specific LAN discovery and visual input selection (2026-11-28)

The current Windows input-preview build supports `input workspace --choose` (automatically selects the spatial pad). Unlock the local BASE profile in the no-echo terminal. The native selector lists only authenticated vault outbound records, up to 128 local records across eight-card pages, with up to eight selected devices. The first bounded LAN browse starts when the selector opens; Refresh replaces the previous observation. An announcement is only a routing hint, never a connected or authorized status. A missing announcement does not mean offline: the saved route remains available. No new peer, profile, grant, listener or input session is created by discovery or selecting cards. Continue requires a complete focused click and a nonempty selection after discovery completes. Disabled controls cannot activate when the scan finishes under a held button. Escape, Cancel, or close stops the UI and waits for the bounded owned daemon cleanup. The existing explicit local APPROVE, peer pinning and CLIENT session approval remain; the spatial pad still starts SAFE.

On Windows and Linux X11 input builds, CLIENT can explicitly use `input host --bind HOST_PRIVATE_IPV4:45100 --controller base --seconds 300 --advertise-lan`. The privacy disclosure precedes input consent, native stop indicator and private IPv4 bind. A separate `protocol=input-1` DNS-SD TXT tag distinguishes this from `probe-1`; no screen/input permission follows from the tag. Only a randomized instance name, public endpoint identity and private route are advertised. No device name, secret, keypress, vault path or pairing code is sent. Endpoint and owned-input release precede advertisement cleanup. An abrupt kill can leave stale cached announcements; discovery never proves liveness. Existing probe advertisements are unchanged.

BASE may instead use `input workspace --device NAME --lan` (Windows or Linux X11). It performs one finite browse for the selected paired IDs before the normal input workspace approval. No automatic advertisement or scanning occurs in legacy CLI mode without the new explicit options. The shared collector accepts only exact saved identities and the requested protocol, private IPv4 and nonzero port. It limits the scan to three seconds, at most 1024 events, 32 addresses per resolved event, 128 identities and four unique hints per identity, followed by bounded daemon shutdown. Up to four private candidate addresses are passed to the existing pinned QUIC input handshake, retaining at least one valid saved route if available. No persisted route update, implicit grant, relay, public input, remote discovery of unknown peers, continuous background scan or auto-reconnect. The user must still separately pair unknown devices, approve the CLIENT and activate the BASE pad. Linux X11 retains its explicit CLI device selection; Android input advertisement, QR camera import, graphical screen-workspace selector, physical edge switching and physical multi-device acceptance remain pending. The Windows selection window still uses terminal vault unlock and approval. See benchmarks/kvm-lan-selector-20261128.txt.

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


## Unified Windows BASE control (2026-11-28)

Current Windows input-preview adds `control-desktop --choose --input-port PORT` for one paired CLIENT, with a single foreground window/unlock and independent screen/input/2 start/stop/arm. See [UNIFIED-CONTROL.md](UNIFIED-CONTROL.md) for exact operating scope, primary monitor confirmation, coordinate mapping, local safety guards and test evidence. Separate CLIENT listeners, physical acceptance, authenticated video-source binding, unified multi-device control and Linux/Android UI remain open.


## Unified Windows CLIENT (2026-11-28)

Current Windows input-preview supports `client-desktop --controller BASE --bind PRIVATE_IPV4:SCREEN_PORT --input-port INPUT_PORT` with one local review/unlock, separate capability approvals and stop-only session dashboard. See [UNIFIED-CLIENT.md](UNIFIED-CLIENT.md) for one-primary-monitor scope, independent worker lifecycle, guards and evidence. This supersedes the earlier separate-CLIENT-command requirement for Windows. The BASE still explicitly verifies the primary because the existing screen protocol has no authenticated monitor binding. Linux/Android, multi-monitor, terminal-free and physical acceptance remain open.


## Authenticated display binding (2026-11-28)

Current Windows unified BASE/CLIENT supports explicit `--bound-display` on both endpoints, requiring v13 bounded video and input/3 with one fresh pinned display assertion. Direct visual control no longer requires manual matching in this mode; independent local approval and explicit ARM INPUT remain mandatory. Previous modes unchanged. See [DISPLAY-BINDING.md](DISPLAY-BINDING.md) for exact wire, trust boundary, safety and evidence; physical acceptance and other platform/multi-device workflows remain open.

## Linux X11 authenticated native-pixel input/3

The opt-in `input-x11-preview` build now exposes explicit input-only display
bindings on Linux. On a genuine local X11 login with one active output, inspect
read-only metadata without opening any listener or loading a vault:

    intralink input display-info

On a paired Linux CLIENT, locally review the geometry and approve access:

    intralink input host --bind CLIENT_PRIVATE_IPV4:45101 --controller base --bound-display

On a Linux BASE with the opt-in X11 build:

    intralink input workspace --device client --input-port 45101 --bound-display

The focused X11 pad now draws up to eight local status cards (F1-F8), with the
paired alias, connection/owner state, and current authenticated dimensions,
coordinate scale, rotation and output ID. A bound row can become READY only
with a current pinned binding. A successfully presented roster and fresh
selection are required; an already observed held F-key at roster replacement
cannot authorize the new state. The active row is distinguished from READY
and ENDED, and stale geometry is removed. The roster itself has no input
authority and does not change pointer mapping; clicking it is not an
activation gesture. It repaints only on state changes or normal expose
events. X11 core text uses a bounded ASCII visual alias without changing the
actual paired identity or saved name. Deactivate the old owner before
activating the next one; the destination must also acknowledge the initial Move
while the pad remains focused and neutral. F12 releases, Escape closes.
A Windows BASE can use the existing `control-desktop --device NAME --input-port 45101 --bound-display`
INPUT-only lane for this Linux CLIENT, with explicit local ARM INPUT. A Linux
BASE can select an independently approved Windows bound INPUT lane as well.
These are implementation paths, not physical cross-OS acceptance results.

The bound Linux CLIENT reads actual RandR 1.5 root, active monitor, output XID,
CRTC, active mode, current/pending Render transform, panning, rotation and
primary status. It requires one active monitor/output/CRTC covering the entire
root, no clone/group, no reflection, no panning, exact oriented mode dimensions
and both transforms equal to the fixed-point identity. Other active CRTCs are
rejected even if a manual monitor descriptor conceals them. If no explicit
primary output is declared, the sole unambiguous active output is selected.
It reports output millimeters only if provided by RandR; missing dimensions are
not fabricated. Native root-to-mode pixel scale is 100% **only because the 1:1
transform and oriented dimensions were verified**. This is not a toolkit UI
scale, a physical PPI estimate, or an assertion of 96 DPI. The wire Display's
coordinate scale represents that supported native coordinate domain. The
operator must review mixed-DPI placement visually; scaled/panned/mirrored or
multi-monitor X11 configurations are not admitted to this new mode. Wayland,
XWayland, SSH and remote display routes remain unsupported; the local session
policy also rejects the advertised XWAYLAND server extension.

The output XID is a session-local identifier, not persistent hardware
attestation. The complete snapshot is rechecked after local approval, before
opening the listener, every 250 ms while running (plus native RandR notification
stops) and before fresh activation. A read failure, changed primary/output,
CRTC/mode, transform, dimensions or epoch invalidates the session; owned held
input is released on cleanup. A fresh public random binding nonce is generated
only after local approval; no persistence or peer-chosen monitor. The existing
input/3 transport pins the approved identity and exact canonical echo before
accepting input. No automatic downgrade; the bound options conflict with
legacy `--advertise-lan`/`--lan`. Use paired private routes. Legacy input/1
including its discovery and prior dimension restrictions remains available.

No v13 video is advertised by this standalone Linux host. Its independently
approved input-only assertion must never be treated as a matching video grant.
Linux combined client-desktop/visual control, persistent spatial and physical
edge source, global pointer visibility, multi-monitor, Wayland and Android
system-wide input remain separate work. Isolated native Xvfb qualification
checks actual RandR metadata, stale observation, primary changes, stop/release
and pinned QUIC input/3 delivery to the disposable server; it does not qualify
real monitor hotplug, physical handoff, compositor behavior or hardware latency.
See `benchmarks/kvm-x11-bound-20261128.txt` for current results.

## Optional native X11 CLIENT transition cue

The local X11 owner may choose a decorative cue on a bound input/3 host:

    intralink input host --bind CLIENT_PRIVATE_IPV4:45101 --controller base --bound-display --entry-portal full

The combined Linux CLIENT also accepts `--entry-portal full|reduced|off`.
OFF is the default and requires no additional native visual worker. The
choice is local and displayed during review; no wire message or saved BASE
layout can enable it. The accepted native input policy is shared with
Windows: first accepted Move after Activate (heartbeats do not consume
the arrival), last accepted Move before Deactivate, no repeat cue during
ordinary motion, and hide on new Activate/End/failed session/cleanup.
Non-motion input before the first Move cancels the arrival.

X11 SHAPE 1.1 is required only for this optional visual decoration.
A tiny shaped noninteractive window has an empty native input region,
transparent center and clipped solid ring, expanding for arrival and
contracting for release. It never captures underlying pixels, hides or
moves the native pointer, requests focus, grabs input, or grants a session.
The override-redirect decoration is not a consent or input source window.
The ring is omitted when its bounds intersect the outermost native
stop-window frame and safety padding. If native metadata, shape, stop
window or rendering is unavailable, the optional effect is disabled.

A single separate native connection/worker consumes a latest-only atomic
mailbox after checked native input acceptance. No X11 visual operations
or thread join occur on the event acknowledgment/release path. The
220 ms effect expires rather than replaying a backlog; a 350 ms UI lease
and revocation gate bound the worker on local stop. Server-side X11
operations are not hard real-time; a stalled server may delay visual
cleanup, without blocking the native input thread on that worker.
X11 is not an isolation boundary between local clients. No transparency
of the colored ring itself or distortion of third-party pixels is claimed.
See exact native Xvfb fixture and CI evidence for actual qualification.
