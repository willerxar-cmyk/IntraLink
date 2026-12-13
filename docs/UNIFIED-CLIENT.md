# Unified Windows CLIENT dashboard (preview)

The Windows CLIENT now has a single local window and a single vault unlock for independently approved screen and input/2 services. The BASE may use the unified control window described in [UNIFIED-CONTROL.md](UNIFIED-CONTROL.md).

On the CLIENT, using an existing verified inbound pairing and actual private IPv4:

    intralink client-desktop --controller base --bind CLIENT_PRIVATE_IPV4:45100 --input-port 45101 --entry-portal full

On the BASE:

    intralink control-desktop --choose --input-port 45101

The saved BASE outbound route must identify the screen port. The separate input port is a session-only route override; both transports pin the same existing identity. Choose the codec and view protocol options that both endpoints explicitly support. The combined CLIENT supports the existing fixed/adaptive/negotiated/bounded software view profiles and concrete snapshot/WGC/WGC-GPU backends (subject to the build's native capabilities). Defaults: Compact, 1080p ceiling, 60 FPS ceiling, adaptive JPEG quality ceiling 75, 300 seconds. The existing separate capture calibration/Auto and pipeline paths remain available via share-desktop. No new ALPN or wire format.

## Local approval and operation

One local interactive terminal is still required to unlock the vault and select the existing BASE by name. The combined command reserves both screen and input lanes read-only for its entire lifetime. A visible topmost dashboard displays the full pinned BASE identity, primary display geometry and separate UDP routes/profile. Both permissions start OFF; no endpoint, screenshot, input injection or portal is created during review. Choose ALLOW SCREEN, ALLOW INPUT or both, then CONFIRM AND START SELECTED SERVICES. Selected controls are not yet approved; the status line, not a disabled stop button, reports the current state. Each action requires a complete focused local click. Cancel, Escape, close, minimize or review timeout prevents startup. Only the explicitly selected listeners are created, and only after the stop-only phase has been presented.

After startup there is deliberately no start/re-authorize action in the same window. An already authorized remote input session must not be able to add a new screen/input permission through dashboard clicks. Reopen the command and perform a new local review for a new session. STOP SCREEN and STOP INPUT act independently; STOP ALL, Escape, close or minimize stop both. A listener accepts at most one pinned approved BASE with the existing bounded acceptance/session deadlines. A failed lane is reported without silently reopening it. Input ACTIVE is distinct from connected but inactive; its existing ordered native sink acknowledges only accepted records. The native sink releases only owned held input on stop/failure, before independent network cleanup. No service, elevation, hook, background capture without a visible approved indicator, or new persistent grant is introduced. As with other remote-control previews, use a nonsensitive, attended desktop and trusted private LAN; remote OS-wide control is not a sandbox.

## Monitor and capture boundary

Initial combined-host support is limited to exactly one physical primary monitor. Read-only primary observation, physical bounds, and the complete existing native capture identity (monitor ID, name, size, origin and rotation) are checked against local approval. Both capabilities target that same primary; the UI checks the observation/identity every 500 ms and before activation, and the screen worker also checks primary metadata and the existing capture identity. Geometry mismatch or a failed query stops instead of silently switching the capture/control target. This is local correspondence, not an authenticated cross-channel monitor binding. The BASE still needs its explicit same-primary verification for direct video control because existing screen ALPNs do not carry the source monitor identity. Physical hotplug/rotation/scale acceptance remains open.

The screen lane uses the existing HostDisplay/HostCapture, Encoder, adaptive quality and resolution policies with bounded one-request transport demand. Capture and encoding are constructed on a blocking worker only after the authenticated media request; the native input sink and owner dashboard stay on their creating UI thread. The screen worker checks a visible-window and one-second UI-pulse lease before capture, through native checks and before publishing a result. STOP SCREEN signals cancellation before joining; no deliberate new capture publication after the stop checks. The native OS capture call cannot necessarily be preempted, and in-flight QUIC frames may already have been sent. Input stop discards unaccepted deliveries, releases native held input, then independently joins/closes network work without blocking the screen UI loop. Stopping either lane never grants or automatically activates the other. Shutdown signals both before joining. No measured 1080p60/latency or native simultaneous capture/injection certification.

Validation uses a real native dashboard with generated states and real pinned same-identity QUIC loopback workers; the screen fixture uses generated RGB pixels and the production software encoder, not captured desktop content. Input uses only Activate/Heartbeat/Deactivate records, which have no native injected payload. The tests verify both stop orders and continuing work on the other lane, not actual human mouse/keyboard input or a physical remote device. See benchmarks/kvm-unified-client-20261128.txt. Windows only for this integrated CLIENT; Android and Linux retain existing commands/UI. Multi-monitor, authenticated screen/input binding, terminal-free onboarding, multi-CLIENT integrated viewer and physical qualification are still pending.


## Authenticated display binding (2026-11-28)

Current Windows unified BASE/CLIENT supports explicit `--bound-display` on both endpoints, requiring v13 bounded video and input/3 with one fresh pinned display assertion. Direct visual control no longer requires manual matching in this mode; independent local approval and explicit ARM INPUT remain mandatory. Previous modes unchanged. See [DISPLAY-BINDING.md](DISPLAY-BINDING.md) for exact wire, trust boundary, safety and evidence; physical acceptance and other platform/multi-device workflows remain open.

## Native Linux X11 combined CLIENT

The opt-in build with `desktop-preview,input-x11-preview` exposes the same
`client-desktop` command on genuine local X11. The Linux combined mode is
explicitly bound-only; legacy standalone commands remain available:

    intralink client-desktop --controller base --bind CLIENT_PRIVATE_IPV4:45100 --input-port 45101 --bound-display

Use a local interactive terminal to unlock the existing vault. The native
XCB panel displays the full paired identity, actual approved RandR output,
root dimensions, clockwise orientation and separate screen/input ports.
Both choices start OFF. Choose ALLOW SCREEN, ALLOW INPUT or both.
SELECTED marks a choice pending local approval. Click CONFIRM AND START
to approve the selected services. No listener, screenshot or XTEST sink
exists during review. The review cannot grant while the panel is obscured or the
focus/neutral gesture is invalid. After confirmation the panel is stop-only;
press STOP SCREEN or STOP INPUT independently, or stop all by clicking the
stop control, pressing a key in the panel, closing, hiding or obscuring it.
A local stop click in the live phase does not require a neutral remote
keyboard. No new permission can be added to a live session.
Read the status under each control: STOPPING means cleanup is pending,
ENDED indicates completion, and FAILED reports an error.

Both lanes share one freshly generated public approval nonce, exact approved
RandR output ID and native Display assertion. The screen lane uses v13 bounded
software negotiation and the existing shared Rust encoder/QUIC worker; the
input lane uses input/3 and the existing checked XTEST adapter. Independent
private ports, pinned identities, one pending ordered input delivery and
separate read-only capability reservations remain mandatory. Either lane can
be approved or stopped alone; both stop on geometry invalidation, lost local
panel or expired UI lease. No automatic downgrade or reuse of a standalone
input-only nonce. The existing Windows bound controller can use the same
protocols, subject to its own explicit START/ARM and current matching video
binding. Native Linux combined BASE visual control remains separate work.

The capture source is a persistent read-only XCB connection to the approved
root, not an xcap monitor fallback. It starts only after authenticated capture
demand, verifies current RandR identity and geometry before and after each
native sample and again before publication, validates the actual root visual,
32-bit pixmap format, byte order, disjoint eight-bit channel masks and exact
payload length, and reuses the RGBA storage. Currently supports 24/32-bit depth
TrueColor with 32-bit pixels and 32-bit stride padding, one identity-transform
output covering the root, and a bounded 8K-equivalent source pixel budget.
It does not assert toolkit scale, force a cursor overlay, or capture Wayland.
The snapshot path is CPU-only; WGC/Auto and legacy combined protocols are not
accepted by this Linux command. GPU acceleration is not required.

The panel issues session-local per-lane grants; the native sink and source
check the relevant grant, local map state and geometry. Any local grant expiry
cannot be renewed by traffic. Stop signals precede worker joins and owned
input release is attempted immediately. An in-flight X server request may
still complete; its sample cannot be published after revocation. X11 is not a
security isolation boundary and other local X clients may synthesize input.
Do not use privileged/sensitive desktops. The disposable Xvfb fixtures exercise
actual generated native pixels, local approval and revocation, native XTEST,
matching QUIC screen/input bindings and both stop orders; check exact CI
results. This is not physical cross-OS, mixed-monitor, Wayland or 1080p60
qualification. See `benchmarks/kvm-x11-combined-20261128.txt`.

## Optional native Linux arrival/release cue

`client-desktop --bound-display --entry-portal full` enables the local
owner's optional X11 SHAPE ring only for the independently approved input
lane. REDUCED and OFF are also supported; the default is OFF. The local
review profile shows the selected style. Accepted Activate/Move and
Deactivate records supply a latest-only visual mailbox; the separate
native decoration worker never delays the ACK on graphical I/O or grants
additional scope. The stop window is excluded, pointer input passes
through, and loss of local consent ends the cue. See INPUT-SHARING.md for
the shape requirements, limits and cleanup policy.


## 2026-11-28 - Two-device online acceptance

Windows combined CLIENT also supports explicit single-CLIENT online routing through one shared relay registration. LAN binding and input-port flags are mutually exclusive with the online option. Per-capability approval and stop remain mandatory. See [ONLINE-REMOTE-PREVIEW.md](ONLINE-REMOTE-PREVIEW.md).

## Native X11 explicit online routing

Linux combined CLIENT supports the same opt-in --bound-display --online-relay
HTTPS_ORIGIN route as Windows from d4e5228. Screen/input require separate
one-shot local grants and the same fresh v13/input/3 binding. Pending registration
pumps and rechecks the local panel; revoked scopes are not dispatched. Routed
lane cleanup releases only that lane; the enclosing CLIENT owns the shared
endpoint. Direct mode, genuine single-output native X11 and stop/lease checks
are unchanged. See ONLINE-REMOTE-PREVIEW.md and the exact native fixture/CI
results; physical online qualification is separate.

## Guided combined CLIENT (2026-11-29)

Use the graphical launcher on the full Windows WGC/input candidate or
the native X11 desktop/input candidate. Unlock, select **Allow Control /
Independent Approval**, choose LAN or Internet Direct P2P, choose the
paired BASE, review the actual routes and primary display, and approve
SCREEN and/or INPUT on the existing native panel. The two permissions
start OFF and cannot be added after launch. No terminal passphrase,
automatic listener, input grant or route fallback. A local LAN address
is selected from active private IPv4 interfaces; the standard input port
is adjacent to the standard screen port (45101), or choose the same
explicit alternative input port on both devices. Native uses the complete
owner-trusted HTTPS origin reviewed before the final panel, without
a saved-address fallback. Both routes require v13/input3 and Compact
with the existing 1080p60 ceiling, 300s duration and concrete backend.
Windows uses WGC; X11 uses the existing approved native root capture.
Full Windows combined hosting now checks the input desktop as well
as window visibility, and observed UI-pulse expiry cannot be renewed.
No Android permission or runtime change. Physical lock, input and WAN
acceptance still require actual owner-operated tests.

## Terminal outcome and nonrenewable screen lease

Windows and X11 keep an observed failed screen or input lane terminal
even after its worker has been joined and removed from the dashboard.
The other already approved lane may continue; no new grant is created.
When closing, combine existing lane and cleanup errors rather than
returning a success solely because there are no remaining workers.
For the input task, only a JoinError that is actually cancellation
following a local cancellation request is an ordinary stop. A completed
transport error, panic or native release failure is retained even when
a subsequent stop is requested. Both independent cleanups still execute.

The screen worker and UI share a mutex-protected pulse that is permanently
invalidated by any observed expiry or backwards monotonic timestamp.
A subsequent GUI renewal cannot revive it. This is sampled fencing,
not atomic lock/suspend detection; explicit local stop, capture health,
display binding and native visibility checks remain unchanged.
