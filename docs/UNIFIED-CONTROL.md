# Unified Windows screen and input controller (preview)

Use the existing signed pairing and independently approved CLIENT listeners from [SESSION-COEXISTENCE.md](SESSION-COEXISTENCE.md). The current Windows BASE may now use one command and window for one paired CLIENT:

    intralink control-desktop --choose --input-port 45101
    intralink control-desktop --device client --input-port 45101

This command is available with Windows input-preview (WGC/CUDA not required). The input port is mandatory, must differ from the saved screen listener port, and is a temporary route hint only. Existing v8/v10/v11/v12 view selection and receiver ceilings are available; use the options that the locally approved screen listener supports. The input listener must explicitly use input/2 (`input host --display-geometry`); no silent fallback to input/1. The one-device graphical selector does not grant or connect a capability. Existing separate commands and up-to-eight-device workspaces are preserved.

## Operation

Unlock the same existing BASE vault once, select the exact paired CLIENT, and review the full pinned identity and separate routes in the terminal. The visible native window opens SAFE with both capabilities OFF. START SCREEN and START INPUT are distinct complete local click gestures; each CLIENT listener still requires its own explicit local approval, and each gets its own independent endpoint, lease and worker. Neither button grants the other capability. Reopening an ended/failed capability requires another explicit click and a new locally approved CLIENT listener. No automatic reconnect. The combined window reserves both profile capability lanes in fixed nonblocking order until it closes, even if a lane is stopped; do not run duplicate desktop commands with the same profile in parallel. The vault stays read-only, and the retained identity is used only for explicitly started sessions.

- SCREEN ONLY: start screen and leave input off. No remote keyboard or mouse.
- INPUT ONLY: start input with screen off; a clearly labelled proportional primary-display pad appears. Click ARM INPUT, then move into the pad with no keys/buttons/wheel held. Input/2 geometry is from the current pinned session.
- BOTH: start both. Direct visual control is **disabled** until independently verifying that the approved video source is the same CLIENT primary monitor reported by input/2. Click VERIFY PRIMARY then CONFIRM MATCH, only after comparing the actual CLIENT primary with the displayed video. Existing screen ALPNs do not attest the selected monitor ID, so this is human confirmation, not remote hardware proof. A new session, changed video dimensions, lost connection, stale sample, or changed input metadata invalidates the relevant control/review. Click ARM INPUT, enter the image content with neutral input, wait for acknowledged Activate and initial Move, then use mouse/keyboard. Toolbar clicks are local. The render mapping accounts for the host's aspect-preserving letterbox and the BASE window's scaled presentation; black bars are not control areas. Unsupported OS-reserved keys stop/release control. This focused MiniFB path retains snapshot-based key/button/wheel forwarding, not lossless native event capture.

F12, leaving the active content, focus loss, or a changed control region releases input and requires explicit re-arm. A stale video (the existing one-second no-update notice, or absence of a received Frame/Repeat observation for two seconds) prevents direct control; this is a local receive-health guard, not a guarantee of actual end-to-end frame age. A stopped screen is cleared immediately from the presentation and input remains separately connected SAFE; re-arm the input-only pad explicitly. STOP INPUT sends Deactivate if active and End using bounded ACK, then closes only the input endpoint. STOP SCREEN releases direct control before stopping only the screen worker/endpoint. A failed input release cancels the input connection rather than guessing the remote state. Closing or Escape stops both; input End/closure is handled before joining the decoder. Actual disconnect cleanup remains subject to the existing receiver-owned release policy and network deadlines.

## Rendering and scope

One 1920x1080 composite canvas, with reusable 960x540 chrome and a cached integer horizontal sampling map. Remote pixels are presented only in the bounded content area and never used as local controls. The immutable decoded snapshot is held only during presentation; the existing ordered workspace decoder/transport pipeline remains unchanged. The renderer repaints chrome on state changes and the image on new decoded frames; no new full-frame resize allocation per tick. Nearest-neighbor preview scaling is explicit, and the displayed image is smaller than a full native 1080p canvas because of the local toolbar. No certified sustained FPS, hardware latency, simultaneous native capture/injection, global hooks, or transparent KVM claim.

The initial integrated window is Windows BASE only, one selected CLIENT at a time. Windows CLIENTs use the existing separate consented screen/input host commands. Linux X11 and Android retain their current UI and capability policy. A single CLIENT-side combined launcher, authenticated binding of video monitor identity to input/2, multi-device unified viewer, fully terminal-free setup, and physical acceptance remain pending. See benchmarks/kvm-unified-control-20261128.txt.


## Unified Windows CLIENT (2026-11-28)

Current Windows input-preview supports `client-desktop --controller BASE --bind PRIVATE_IPV4:SCREEN_PORT --input-port INPUT_PORT` with one local review/unlock, separate capability approvals and stop-only session dashboard. See [UNIFIED-CLIENT.md](UNIFIED-CLIENT.md) for one-primary-monitor scope, independent worker lifecycle, guards and evidence. This supersedes the earlier separate-CLIENT-command requirement for Windows. The BASE still explicitly verifies the primary because the existing screen protocol has no authenticated monitor binding. Linux/Android, multi-monitor, terminal-free and physical acceptance remain open.


## Authenticated display binding (2026-11-28)

Current Windows unified BASE/CLIENT supports explicit `--bound-display` on both endpoints, requiring v13 bounded video and input/3 with one fresh pinned display assertion. Direct visual control no longer requires manual matching in this mode; independent local approval and explicit ARM INPUT remain mandatory. Previous modes unchanged. See [DISPLAY-BINDING.md](DISPLAY-BINDING.md) for exact wire, trust boundary, safety and evidence; physical acceptance and other platform/multi-device workflows remain open.

## Multi-CLIENT extension

The current Windows source extends `--choose` to select up to eight paired CLIENTs in the same BASE window. Single-device operation is preserved. The selected slot owns the foreground interaction; nonselected live screen lanes are independent background previews. See [multi-CLIENT control](MULTI-CLIENT-CONTROL.md) for the new flow and its limits.


## Native Linux X11 combined BASE (source preview)

The optional Linux desktop and X11 input build now exposes
`control-desktop --bound-display`. Select up to eight distinct paired CLIENTs
graphically or by repeating the explicit device argument:

    intralink control-desktop --choose --input-port 45101 --bound-display
    intralink control-desktop --device client1 --device client2 --input-port 45101 --bound-display

The current Linux combined mode requires v13 video and input/3 for matching
visual control. No legacy combined fallback or manual override; existing
standalone input/1, input/3 and screen commands remain available. Receiver
ceilings are explicit `--max-height 540|720|1080` and `--max-fps 1..60`.
Default 1080p/60 is a negotiated ceiling, not a measured performance result.

Use a genuine local X11 login and the existing interactive vault unlock.
The native fixed 960x540 focused window starts SAFE. Device selection does not
connect or approve anything. Select a card, start SCREEN and INPUT separately,
and wait for the independently locally approved CLIENT lanes. Both live lanes
must have the exact same current pinned DisplayBinding for image control.
Screen-only and explicitly armed input-only are also supported. In the combined
view, ARM INPUT is a fresh complete local click; entering the actual displayed
content while neutral requests Activate and the initial Move. Both must be
acknowledged before input becomes ACTIVE. F12 releases; Escape closes. Moving
outside the content, an interrupted native event batch, focus/visibility loss,
stale video, changed frame epoch or a changed binding invalidates control.
Reserved/unsupported keys are not forwarded; the native XKB source keeps
ordered key/button/wheel events and rejects an entire batch containing even a
short content exit followed by re-entry. The X11 focused window and its
input controls have no global hooks or input grabs.

The renderer uses the existing shared Rust decoder and local toolbar canvas,
with a checked XCB offscreen pixmap upload and exact native visual channel
masks/byte order. A complete image is copied to the owned window, and the
control region is projected onto the actual sampled pixels, excluding both
letterboxes. Fixed window resize or RandR changes stop the session. Background
screen lanes keep independent bounded workers and background priority;
there is only one selected foreground input owner. Returning to DEVICES is
SAFE-only. Deactivate must be acknowledged before selecting another CLIENT.
An uncertain release or activation cancels every input worker rather than
promoting another owner. Closing stops both capability sets; ordinary
shutdown releases the active owner first. New sessions require explicit
local clicks. Both profile capability reservations are retained until close.

Initial scope: one verified local identity-transform RandR output, fixed
native TrueColor 32bpp controller window; no global physical edge capture,
no Wayland/XWayland fallback and no terminal-free setup. Native Xvfb tests use generated pixel sources and
memory input sinks with real pinned QUIC, not physical-device acceptance.
See the current exact-source CI and benchmark for qualification results.

## Linux reviewed spatial layout (source preview)

The multi-CLIENT Linux BASE now offers LAYOUT and MAP/CARDS in its SAFE
overview. Start each independently approved input/3 lane first. LAYOUT opens
a native local-only editor in the same window. The BASE stays anchored; the
actual current RandR observation and pinned CLIENT oriented pixel dimensions,
coordinate scale and rotation are read-only. Drag a CLIENT inside the map;
its position changes on release, snapping to nearby shared edges. Invalid
or overlapping drops preserve the previous position. Disconnected positions
can be edited, but SAVE requires a connected, bounded and displayable
topology. RESET restores default positions; CANCEL discards the unsaved draft.
The CUE PREF selector stores the same FULL/REDUCED/OFF preference as Windows;
it does not enable a Linux physical cursor effect yet.

The shared identity-bound .kvm-topology format is used without a new schema,
routes or grants. A valid persisted preference is only a draft until locally
reviewed and explicitly saved with current native metadata. The full local
RandR observation and exact live binding set (including session nonces)
are retained only in memory. Session change, disconnection or local display
change invalidates the reviewed map and any draft. A failed save cannot
authorize a new review. A saved preference is not deleted on invalidation.
The visible revision gates fresh local clicks and native drag gestures.
The editor and map have no input owner; selecting a CLIENT only opens its
ordinary visual viewer, where independent ARM INPUT and ACK barriers remain
mandatory. BASE and gaps are inert. The separate explicit foreground KVM
phase described below uses the reviewed topology; the editor itself has no
input authority.

The shared store and preference enumeration are reused by the existing
Windows physical KVM modes. Native Xvfb acceptance covers the editor gesture,
saved preferences, map selection and invalidation only with generated
sources, not physical displays or real input delivery. Consult the exact
CI and benchmark for the actual qualification status.

## Linux foreground physical-edge preview (source)

The reviewed SAFE overview exposes KVM (including a single selected CLIENT
via DEVICES). It requires the current complete set of pinned input/3 bindings
and exact reviewed RandR observation. Background screen lanes stay connected;
visual forwarding is suspended. The local surface requests a managed
fullscreen window with a centered native control panel. It must actually
cover the exact approved root, at (0,0) with no border; no forced focus,
override-redirect, global hook, pointer grab or root event selection.
If the window manager cannot supply this geometry, the mode fails closed.
Click ARM EDGES locally while focused and neutral. A fresh interior approach
and an 80ms dwell at an unambiguous physical BASE edge with an adjacent
reviewed CLIENT propose the first transition. Gaps and corners are inert.
The armed local phase is bounded to 60s per entry and the entire phase to 300s.

The existing physical edge detector and virtual pointer core handle
coordinates, adjacent-only crossings and 80ms remote cooldown. Linux uses
ordered X11 core pointer displacement in the owned fullscreen surface,
not raw device motion; native acceleration applies. The pointer is
recentered within that surface only when neutral, after checking the exact
display, source window, focus and pointer state. The checked warp response
and resulting motion event are isolated; uncertain/intervening input stops.
Held keys/buttons and wheel batches cannot transfer ownership. A held drag
may run out of local pointer travel before a neutral recenter is possible.

Before a new owner, the old owner must acknowledge Deactivate; then the
new owner must acknowledge Activate and the first mapped Move. The source
remains neutral and stationary during these guarded barriers. No replay of
a batch's motion remainder against a different owner. Returning to BASE
warps to the mapped local edge only after the old owner acknowledges release.
The local panel shows the acknowledged entry marker and optional bounded
220ms Black Hole cue (FULL/REDUCED/OFF); it is not a live remote pointer
or an overlay on another application. The Linux CLIENT may independently
enable the optional local shaped entry/release cue (see INPUT-SHARING.md);
the BASE preference does not enable it.

F12/Escape stops the focused physical phase; local STOP is available when
BASE owns the input. Focus/visibility loss, closed/minimized parent,
geometry/binding change, invalid events, stale motion or uncertain ACK stop
the phase. Ordinary shutdown drops the physical source before the final
Deactivate ACK, while uncertainty cancels every input worker before
returning. No new listener or grant; the already approved input lanes are
reused. This is a fullscreen foreground preview, not seamless control while
working in other desktop applications, raw motion, multi-output or Wayland.
Dedicated Xvfb fixtures exercise native managed geometry, scoped warp, and
generated QUIC memory input recipients; see exact CI results. Real hardware,
window-manager behavior, latency/FPS and physical cross-OS acceptance remain
separate gates.


## 2026-11-28 - Two-device online acceptance

Windows BASE can explicitly select a single paired CLIENT and HTTPS relay in bound mode, with the existing SAFE viewer and independent capability activation. No default relay, multi-CLIENT online selection or LAN fallback. See [ONLINE-REMOTE-PREVIEW.md](ONLINE-REMOTE-PREVIEW.md).

## Native X11 explicit online BASE

Linux combined BASE now accepts --device NAME --bound-display --online-relay
HTTPS_ORIGIN with explicit terminal review of full pinned identity, relay and
metadata disclosure. No saved direct route resolution or fallback. One shared
outbound registration, independent screen/input lanes, SAFE window before
registration, current binding/presentation and explicit ARM remain required.
One explicit CLIENT only: no --choose, repeated --device, input-port or online
spatial workspace. Existing direct LAN multi-CLIENT and physical foreground
modes are preserved. See ONLINE-REMOTE-PREVIEW.md and exact validation status.

## Explicit online multi-CLIENT workspace

Windows and native X11 BASE now accept repeated --device or --choose with
--bound-display --online-relay HTTPS_ORIGIN for up to eight paired CLIENTs.
One explicit relay registration is shared by independently pinned lanes;
complete peer identities and relay metadata are reviewed locally before it opens.
The local selection starts SAFE; foreground owner release, binding equality,
presentation geometry and explicit arm guards are unchanged. Online physical
spatial controls are disabled; LAN KVM remains available. See
ONLINE-REMOTE-PREVIEW.md and the latest exact validation evidence.

## Tailnet physical preview (explicit, separate from relay)

Only `--tailnet --tailnet-edges --bound-display` with at least two selected
paired CLIENTs allows the remote physical review path. Ordinary remote cards
and explicit Iroh relay stay unchanged. See HEADSCALE.md for current ACK
admission, local layout and fresh ARM rules. No physical WAN certification.

## Native direct peer physical preview

BASE can opt in with --native-peer --native-edges --bound-display and the
same explicit --online-relay HTTPS origin as CLIENT. Select 2-8 reviewed
paired clients. Native routes require direct IP before application streams;
ordinary relay-only and native cards remain unchanged. The remote KVM
preview uses the same fresh ACK admission, local review and visible ARM
as the Tailnet preview. See NATIVE-PEER.md for constraints.

## Guided BASE combined workspace (2026-11-29)

Use the role-aware graphical launcher, unlock and choose **Control
Devices / Screen and Keyboard**. Select LAN, Internet Direct P2P or the
separate Internet Spatial KVM preview. The private LAN selection filters
saved private IPv4 CLIENT routes and uses one explicit, distinct input
port (standard 45101 or reviewed alternative). Internet routes pin the
same identities and discard any saved address as a dial fallback. Spatial
preview requires 2-8 selected CLIENTs and explicit native direct routing.
Choose up to eight devices, then review every full pinned identity,
the complete trusted HTTPS origin for native routing and the exact
selected route/ports. The existing BASE workspace opens SAFE; the
operator separately starts SCREEN and INPUT and explicitly arms control.
Each CLIENT must independently approve the corresponding capability.
For spatial control, current authenticated display bindings, layout
review, neutral input, fresh ARM, recent ACKs and existing single-owner
handoff rules still apply. No automatic control, relay downgrade or
reconnect. Portable builds without the relevant native combined engine
do not offer these actions. CLI commands and their terminal checks
remain unchanged.

## Unconfirmed termination and visible recovery guidance

The combined desktop viewer now derives local guidance from the actual
screen/input lane state and current approved binding: connecting does not
assert the peer is waiting for consent, a screen-only lane asks for a
separate input request, and stale video blocks image control. An ordinary
failed connection can be retried explicitly with a new local CLIENT
approval. A connected input End must be acknowledged; a missing End
acknowledgment or vanished previously live input lane is a failed stop,
not an Ended success. The workspace terminates and closes its owned
lanes, without promoting another input owner or retrying activation.
A single Windows viewer also treats uncertain input ownership as
terminal rather than allowing a fresh ARM in that window. When cleanup
and session errors coincide, the original diagnostic and uncertain
cleanup classification are preserved. The guided UI displays INPUT
STOP NOT CONFIRMED and instructs the user to stop input on the CLIENT
and verify local control before retrying. No claim of remote release is
made merely because BASE closed. When shown, the guided dialog displays a fixed summary.
Terminal output can include detailed session and cleanup errors containing
private information. Review it and remove sensitive details before sharing.
