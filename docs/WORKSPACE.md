# Multi-device workspace

For the current desktop UI, see [Screen-only overview labels](#screen-only-overview-labels). Use only authorized test networks and explicit foreground sessions.

**Historical checks (v0.15 to v0.17).** On Windows, 13 Rust tests passed for protocol, pacing and workspace policy in v0.15. Six presentation tests passed in v0.16. In v0.17, a standalone Windows harness passed six overview and renderer tests and six presentation regressions.

The v0.17 preview had no end-to-end build or test of the native viewer and QUIC integration. It did not demonstrate keyboard or mouse forwarding, an unattended host, a mobile controller or remote monitor switching. These checks apply only to those previews and do not qualify the current build.

## User workflow

Pair each device using the existing encrypted vault and independently verified identities. On each host, select its monitor with `displays`; locally approve one `share-desktop` session (`--fps 60 --height 1080 --seconds 3600` is the upper profile, not a performance promise). Start the controller within the 120-second acceptance window.

```sh
cargo run -p intralink --features desktop-preview -- --vault main.vault workspace --device workstation --device notebook --device server --fullscreen
```

The saved names are examples; use actual outbound grants. Up to eight unique host identities. The CLI starts the selected set concurrently. F1–F8 select a slot without disconnecting others. F9 stops only the selected connection and decoder; the shared endpoint remains alive; after cleanup, F9 starts a fresh attempt (the Host must approve a new session). F10 selects adaptive or all-live mode; `--all-live` starts in the latter mode. F11 toggles a borderless monitor-sized window (primary local monitor or `--local-monitor` ID with `--fullscreen`). F12 while fullscreen cycles available local monitor IDs, without changing the captured host display. If a window transition fails, keep the existing window and sessions. Tab opens/closes a local overview; click a card to focus it or its [session control](#screen-only-overview-labels) to toggle that slot independently. The panel includes all-live/adaptive, fullscreen and back controls. Escape closes the overview first, then exits the workspace; closing the window stops all. Monitor geometry/DPI, focus and window-manager behavior need native tests; this is not exclusive fullscreen. Touch/mobile support is not implemented. Per-session journal is not wired for the workspace command.

## Screen-only overview labels

In the current source, a vertical line marks the selected card. Selection does not grant access.

In `8 VERY-L...12345-O`, `8` is the card number and `...` marks the omitted part of the name. Even short names can look alike. For example, the overview displays both `Cafe` and `Café` as `CAFE`. Neither the card number nor the displayed name proves the device's identity.

The labels below describe only the card's screen session.

| Label | Meaning |
|---|---|
| `STOP` | The session can still be stopped while it waits for a frame. |
| `ON` | The screen session is active and can still be stopped. Its image may be missing or out of date. |
| `WAIT` | `CLOSING` and `SESSION CLOSING` mean a stop is in progress. |
| `OFF` | `DISCONNECTED` and `SESSION INACTIVE` apply to the screen session. A separate input session may still be active. |

**Overview card.** When the preview says `WAITING FOR FRAME`, the footer reads `NO FRAME AVAILABLE`. A footer that says `LAST FRAME / NO NEW SAMPLE` means the previous thumbnail is still visible.

**Frame rates.** `RX / DEC / VIEW - MEASURING` means the rates are not yet available. The [local telemetry labels](TELEMETRY.md) represent changed frames per second received (`RX`), decoded (`DEC`) and submitted to the foreground window (`VIEW`). Session and image warnings take priority over these numbers. These rates neither confirm what appeared on the physical display nor constitute a hardware benchmark.

**Viewer image.** The banner reads `LAST FRAME / NO NEW NATIVE SAMPLE` or, when space is limited, `LAST FRAME / NO UPDATE`. Both warn that the image may be out of date.

### Reporting a hard-to-read label

Name the part of the screen and quote only the fixed label text you can read. Omit measurements and private details, and use fictional device names. Add `[unreadable]` as your own note wherever you cannot read a word.

For example, if you can only read the first part of `LAST FRAME / NO NEW SAMPLE`, write “Desktop overview, card footer — LAST FRAME / [unreadable]”.

## Runtime architecture

- The workspace owns one outbound-only endpoint across all independently authenticated connections. Each active slot resolves its own saved route. Closing a slot does not close the endpoint. No central server or catalog is disclosed to a host.
- Each session has a capacity-one ordered changed-record queue, capacity-two recycled compressed-buffer pool and one blocking Rust decoder worker. Encoded deltas are never dropped. A worker updates its independent canvas in order. The presenter can skip displaying intermediate **decoded** canvases, not applying intermediate deltas.
- One window displays the selected canvas. It tries the surface lock, never waits for a decode; selection changes clear stale presentation. An immutable snapshot is taken under the lock and native presentation happens after releasing it. The decoder reuses its canvas when the snapshot has been dropped; if it is still held, `Arc::make_mut` clones the canvas before applying the ordered update. The single presenter holds at most one transient snapshot; an overlapping update can temporarily require one additional 1080p canvas (about 7.91 MiB). Eight base canvases alone are about 63.3 MiB. This is not end-to-end zero-copy. Decoder failure invalidates the surface and prevents a partially decoded update from being published. A failed window transition preserves the previous window. Recreating or moving the local window does not recreate network connections.
- A host-approved FPS cap of up to 60 applies independently to each stream. Foreground and all-live modes retain static-scene pacing. In adaptive mode, ordered ACK feedback caps background sampling at 5 FPS (or lower host cap). A focus change propagates on subsequent receipts, not instantaneously; the selected canvas can already be shown. Nominal feedback interval is up to 200 ms in background plus processing/network delays; short-lived changes may be missed.
- Eight outstanding media records rather than three bound a conforming peer's unacknowledged payload at 16 MiB per connection, excluding QUIC/OS and other buffers. At high RTT the credit ceiling is still finite; actual FPS is not guaranteed. Backpressure can add latency; benchmark for congestion and stale queued data.
- Each host authorizes up to 3600 seconds (default 300). No automatic renewal or reactivation; the host's stop window remains visible. The vault is locked for the workspace lifetime. There is no background service or automatic retry after a session ends.

## Acceptance gates

1. Full Cargo resolution/lockfile review, formatting, Clippy, workspace and optional desktop build/tests. Run the three-host loopback regression, including rejection of one independent host.
2. Real Windows and Linux/X11 tests with three machines. Verify each Host must consent; disconnect/reconnect one, refuse one, switch foreground repeatedly, switch fullscreen and cycle local monitors with F12, exercise unavailable/disconnected displays and rejected window creation, close the window, resize and test high DPI and monitor disconnect. Check that others remain connected, no wrong-surface exposure and no lingering listener or decode worker after stop.
3. Compare 30 and 60 FPS at equal resolution/quality, moving windows/video/static content, 1/3/8 sessions, adaptive vs all-live, LAN and impaired links. Record actual capture, encoding, decode and presentation FPS independently, frame age p50/p95, CPU/GPU/RSS, throughput, dropped presentation frames and focus-switch latency. Verify visible consent while sharing, including remote disconnect.
4. Implement event-driven capture/native GPU codecs, authorized input forwarding, native multi-monitor negotiation, mobile touch/keyboard and fullscreen surface, secure platform key storage, session management and explicit user-approved longer access. None of these are complete. Do not declare a production remote-control product or publish before security/native validation.

## v0.16 presentation validation

The actual `presentation.rs` module passed six independent Rust tests (ordering, allocation reuse, immutable overlap, geometry, failed decode and pixel count) on Windows. A standalone synthetic three-canvas microbenchmark tested 240 rounds with and without forced overlapping snapshots. It excludes real capture, network, codecs, GPU and native presentation; see [PERFORMANCE.md](PERFORMANCE.md). Full workspace integration, native multi-monitor behavior, remote monitor selection and sustained 60 FPS remain release gates.

## v0.17 local overview

- The overview reuses a single lazily allocated 960x540 `u32` canvas (2,073,600 bytes); thumbnails are nearest-neighbor, letterboxed from the existing ordered decoded surfaces. No independent video request or re-encoding. The window refreshes the overview at a nominal 100 ms interval and immediately on relevant local actions; it does not lower the negotiated session frame ceiling. Each thumbnail uses a transient immutable snapshot; only one is held during its resampling. When a surface is locked, unavailable or invalidated, the card displays a waiting state instead of reading incomplete pixels.
- Activation and focus are distinct local actions. Turning a slot off requests closure of its existing session and clears its preview at the next overview render; turning it on initiates a new authorized connection only after previous cleanup. This does not authorize automatic renewal or unattended access. Inactive/closing slots do not display cached thumbnails, and the overview clears its buffer on close. No thumbnail is written to disk. Bitmap labels use ASCII and substitute '?' for unsupported glyphs; the full selected name remains in the native window title.
- Run native manual tests with 1, 3 and 8 actual authorized sessions: verify Tab/Escape, independent ON/OFF, all-live/adaptive, fullscreen/windowed transitions, clicking card bodies and controls, resizing, DPI changes, portrait and ultrawide local windows, simultaneous keyboard/pointer events, closure during decoding and no wrong-device or stale preview after stopping. Check input alignment against the actual native backend; pure geometry tests do not verify DPI, scaling or native input. Benchmark the overview's actual render cost and CPU/RAM usage with motion, locked surfaces and high resolution. Native desktop and all Cargo gates are still open.


## v0.18 measured workspace observations

Each slot now shows local RX, DEC and VIEW changed-frame rates and payload Mbps. The foreground window title also shows these observations. See [TELEMETRY.md](TELEMETRY.md) for exact semantics, limitations and native acceptance gates. A busy decoder retains the last complete thumbnail instead of flashing a waiting card. Slot reuse, invalidation and disconnect clear it. No added full-resolution cache, network stream or protocol change.

## Local native UI smoke test

Run `intralink desktop-check` from the combined-feature Windows or Linux X11 build. It submits a local inactive-device overview through the actual native window factory, checks windowed and borderless fullscreen geometry, optionally cycles to a second local display, then restores the window. No Host is connected and no screen is captured. This is an executable smoke test, not physical-session, monitor-position, DPI, interaction, or 60 FPS certification.

## v8 no-update observations

The v8 desktop wire protocol distinguishes no native update observed from verified unchanged pixels. All records consume ordered credit, but only changed records enter the decoder/presentation queues. One second of continuous no-update observations triggers a local last-frame notice in the selected window/fullscreen and a separate overview footer for that slot; another accepted media frame or verified repeat clears it. The banner copies into a single reused local presentation scratch buffer only when the displayed sequence/notice state changes (up to one additional 1080p u32 canvas); the decoder surface is untouched. A banner-only repaint is not a new decoded or presented sequence. No-update does not certify health and does not change the active-device policy. Both peers must support v8; native multi-device network performance still needs physical validation.


### Optional adaptive-resolution sessions
The workspace accepts `--adaptive-resolution` for all selected hosts. Each must separately opt in on its locally approved Host. The v10 software decoder accepts geometry changes only on validated complete keyframes. Every slot keeps its independent bounded queue, decode state, connection, cancellation and immutable presentation snapshot. A changed geometry uses a fresh or uniquely owned canvas; an older snapshot remains immutable. Background receipt priority remains unchanged; neutral observations do not drive resolution changes. Mixed v8/v10 host selection and physical eight-device qualification remain pending. See [ADAPTIVE-MEDIA.md](ADAPTIVE-MEDIA.md).


### Negotiated codec per session (v11)

`--negotiate-codec` opts every selected slot into v11. Each independently approved Host negotiates its own software codec with the controller's local `--codec` ceiling. The workspace still owns independent decode state, queues and cancellation per slot; no global GPU requirement or change to the authorization scope. Mixed protocol versions in one workspace are not yet supported.


### Per-device resource ceilings (v12)

Choose `--negotiate-profile` and optional global `--max-height` / `--max-fps`. Repeat `--device-limit NAME=HEIGHT:FPS` for selected paired-device names to lower individual slots (e.g. host-2=720:30 and host-3=540:15). The defaults remain 1080p/60 FPS. Reject unknown/duplicate/malformed overrides or widening of the global ceiling; preserve each slot's independent settings across local stop/reactivation. Existing protocols remain selectable; mixed versions remain unsupported. See [BOUNDED-MEDIA.md](BOUNDED-MEDIA.md).


### Measured workspace capacity

With v12 `--auto-profile`, one local calibration measures the selected software modes and exact concurrent group of slots at each candidate geometry. Each slot owns an independent decoder/canvas and retains its manual override as an upper bound. The measured cohort period already includes concurrent load; do not divide it again by slot count. This is a short local decode benchmark, not a sustained rendering or network guarantee. No hardware-required path or new remote permission. See [RUNTIME-CAPABILITIES.md](RUNTIME-CAPABILITIES.md).

## Screen-only graphical device selection (2026-11-28)

Current Windows and Linux desktop-preview source supports `intralink workspace --choose`. The shared native selector lists existing outbound paired devices with up to 128 records, eight per page, and up to eight selections. In Screen mode it uses saved routes only, no input announcement scan or misleading input availability status; each CLIENT must separately approve screen sharing. Continue selects devices without granting any new capability, then the existing read-only workspace and negotiated receiver resource ceilings apply. The selected vault remains locked. The screen picker supports the same global codec/negotiation, resolution/FPS ceilings, auto-profile and fullscreen options; `--device-limit` is intentionally exclusive with `--choose` (use explicit names for per-device overrides). Existing CLI `--device NAME` and Windows input-only `input workspace --choose` are preserved. No combined screen/input mode, global hook, native physical edge transfer, automatic connection to unknown hosts or wire change. Tested native generated-window rendering of screen and input states, not physical remote screen sessions. See benchmarks/kvm-signed-pairing-screen-selector-20261128.txt.


## Current desktop session coexistence (2026-11-28)

The original exclusive encrypted-profile lock remains mandatory for mutations and legacy/Android commands. Current Windows and Linux desktop commands may hold one shared read-only profile lease per independently approved capability, with exclusive screen/input lane locks. See [SESSION-COEXISTENCE.md](SESSION-COEXISTENCE.md) for exact operation, constraints and scope; this supersedes earlier desktop-only exclusive-session statements. Test evidence: benchmarks/kvm-session-coexistence-20261128.txt. Combined viewer-control UI and physical acceptance remain pending.


## Unified Windows BASE control (2026-11-28)

Current Windows input-preview adds `control-desktop --choose --input-port PORT` for one paired CLIENT, with a single foreground window/unlock and independent screen/input/2 start/stop/arm. See [UNIFIED-CONTROL.md](UNIFIED-CONTROL.md) for exact operating scope, primary monitor confirmation, coordinate mapping, local safety guards and test evidence. Separate CLIENT listeners, physical acceptance, authenticated video-source binding, unified multi-device control and Linux/Android UI remain open.

## Explicit native read-only workspace (preview.17 source)

Use native-workspace --device NAME --online-relay HTTPS_ORIGIN, or --choose,
with a paired CLIENT and independently trusted HTTPS rendezvous. The
workspace retains the ordinary 1-8 slot policy, independent decoder workers,
and foreground/background priorities. Native mode requires bound v13,
uses only pinned identities and direct admission, and creates an outbound
screen-only endpoint with no input workers or address/relay-only fallback.
Registration can be canceled locally while the window is open. Explicit
slot restart requires a new CLIENT approval; no automatic reconnect.
This source preview does not qualify native Android physical capture,
physical WAN, or sustained 1080p60.

## Guided read-only desktop screen home (2026-11-29)

The desktop-preview pairing-wizard launcher integrates the existing
workspace without requiring terminal input from BASE. Role-aware home
actions use authenticated saved grants; a saved device is not online.
On the private LAN route, only existing outbound numeric RFC1918 IPv4
grants are listed. Public/DNS/IPv6 saved-address CLI routes are not
changed or reclassified. Explicit native P2P permits saved outbound
identities, never falls back to their addresses, and requires the
existing strict trusted HTTPS origin parser. No default rendezvous.
The guided picker holds a fresh shared profile/screen lease and uses a
bounded five-minute local selection, no discovery or input. Every
selected name, full pinned identity and route is reviewed in pages,
with a separate origin page where needed. All review pages share a
five-minute deadline and require distinct focused verify/confirm.
No endpoint or application stream opens before the last approval.
The exact receiver ceiling is Compact negotiated v12 LAN / bound v13
native, 1080p/60 FPS maximum, adaptive foreground/background priority
by default. The normal workers, per-slot queues and independent
stop/restart semantics remain. No automatic reconnect. A new
CLIENT approval is required for every restarted session.

Native and LAN registration keep the window responsive to Escape/close;
the guided path paints a preparation state. After registration the
existing waiting/live/stopped overview appears first. Full local
press/release and neutral/focus checks apply to pointer controls.
Escape or close ends all guided viewer lanes, joins workers and
releases the shared lease. Legacy terminal commands keep their
terminal preflight and original authorization. Read-only BASE
viewing only: no CLIENT listener, physical input or combined
control launch was added by this home.

## Explicit parallel JPEG for combined KVM (v14)

Both combined CLIENT and BASE can opt into the direct bound v14 JPEG
mode. The existing workspace worker uses a one-shot decode completion
fence for v14 before receipt; the queue and recycled payload pool stay
bounded. Legacy queue-admission ACK behavior remains unchanged. The
screen lane retains its own connection; input/3 approval and stop are
independent. See [PARALLEL-MEDIA.md](PARALLEL-MEDIA.md).

## Full keyframe snapshot ownership

A decoder applying a separately validated complete keyframe must replace
all pixels and never read the previous canvas. When the current allocation
is shared by an immutable presentation snapshot, the full keyframe now
starts with an empty canvas regardless of whether geometry changed. The
old snapshot retains its exact pixels without cloning obsolete content.
When uniquely owned, the existing allocation is reused. Deltas still use
copy-on-write and require their previous pixels. Failed decode still
invalidates the live surface and leaves previously retained snapshots
unchanged. This eliminates the redundant old-frame copy, not all memory
allocation, zero filling, native presentation or decoder costs. No wire,
permission or input-policy change.

## Local CLIENT v14 send-window and pacing preview

The existing receiver decode fence is unchanged. A v14 CLIENT can
select a smaller local outstanding record cap (1..8) and Windows
can explicitly select the existing native deadline timer when built
with wgc-preview. Both options require the explicit bound JPEG direct
session; the CLIENT review identifies the selected policy. A smaller
queue cannot increase credits, skip decoded updates or change
input ownership. Default remains eight, standard pacing. Both peer
identities, display binding, local stop and capability separation
stay unchanged. See PARALLEL-MEDIA.md.

## Bounded retired presentation canvas

A complete keyframe must replace all pixels and cannot read the old canvas.
When the current allocation is shared by a retained immutable snapshot,
the surface may reuse one retired allocation only after its last external
owner has released it. The retired slot is bounded to one allocation with
capacity no greater than 1920x1080 pixels (approximately 7.91 MiB of u32
pixel storage). It may contain initialized obsolete pixels, but the
complete keyframe decoder must overwrite every pixel before publication.
If the retired allocation is still shared, discard only the surface's
reference and allocate a fresh canvas. The old snapshot stays immutable.
No change to delta copy-on-write, geometry checks or ordered publication.
A failed decode invalidates the live surface, drops the retired reference
and cannot publish partial pixels. A uniquely owned active canvas still
reuses its allocation. This optimizes CPU allocation/zero-initialization,
not the JPEG entropy decode or native presentation itself. The extra
retired allocation is retained only by the session-local surface and
released on destruction; total memory still includes held snapshots,
decoder, codec, transport and graphics buffers.

## Checked restart JPEG preflight refinement

For JPEG at the existing eligible tiers, the checked narrow restart
plan runs before constructing a full-image decoder. It verifies the
complete bounded envelope, exact approved dimensions, baseline 4:4:4
layout and table/marker/strip structure. Each reconstructed strip is
still decoded by the same bounded Image JPEG decoder with its exact
strip geometry, RGB output and byte extent. Every strip must succeed;
only then can the full canvas be packed/published. This removes a
redundant whole-compressed-image allocation/copy and header pass on
the recognized parallel path. The complete-image decoder still
validates and decodes other supported JPEG representations and
handles insufficient worker budget. A recognized malformed plan
fails closed. Existing decoder configuration, sequence and surface
failure semantics remain. No unsafe code or dependency changes.

Packing was independently compared with fixed-stride and direct
initialization alternatives. Direct initialization helped fresh RGB
allocation but regressed the reused RGB path; fixed-stride RGB did
not demonstrate a consistent gain. Retain existing reused-canvas
packing rather than forcing an unproven optimization. The explicit
restart_preflight_comparison compares actual prior ordering and new
ordering on the same real generated JPEG, verifies every decoded
pixel, and reports eliminated header timing separately from total
decode. No claim of entropy decode acceleration from preflight alone.

## Explicit adaptive receipt window

The combined CLIENT offers an experimental --adaptive-media-window
only with direct bound v14 JPEG, visible review and ceiling >=2.
The local sender may admit fewer records and reserves maximum payload
extent. The BASE requires no new wire negotiation; the existing
decode-before-ACK fence remains. Fixed limits, input/3 authority,
capture lease, stop and join behavior remain. A local reduction never
invalidates previously sent records or causes speculative ACKs.
Direct screen transport selection is separated from native capture
and input ownership to keep modules small.
