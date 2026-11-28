# Multi-CLIENT control workspace (Windows source preview)

## Start

Use a private, owner-authorized network and previously paired identities. On each
CLIENT, independently approve screen and input with:

```text
intralink client-desktop --controller base --bind CLIENT_PRIVATE_IPV4:45100 --input-port 45101 --bound-display
```

On BASE, unlock the profile and select up to eight paired CLIENTs:

```text
intralink control-desktop --choose --input-port 45101 --bound-display
```

The screen route is the existing paired route; the input port override applies
to each selected host. The two ports must differ on each CLIENT. All endpoints
remain pinned to their paired identity. Use an explicit private address on each
host. The same port may be used on different hosts. Existing
`control-desktop --device NAME` and single-selection behavior are preserved.

## Workflow

- The overview starts SAFE. Select a card, then START SCREEN and/or START INPUT.
  Each lane must already have an independent approval at that CLIENT.
- The selected slot presents its own decoded video. Other live screen lanes
  remain independent, with background priority and bounded overview refresh.
  Cards show both lane states; opening a card does not start or arm anything.
- In bound mode, video and input must carry the same fresh display binding.
  ARM INPUT is a separate local gesture; a neutral pointer in the painted
  region and the Activate and initial Move ACKs are required for ownership.
- F12 releases. Leaving the content, losing focus, changing geometry or
  stopping a lane disarms input. Use DEVICES to return to the overview, then
  select another CLIENT and explicitly re-arm it. The previous owner must be
  released and acknowledged before selection can change.
- If ownership is uncertain (including a lost release ACK), the multi-CLIENT
  workspace stops rather than promoting another owner. There is no implicit
  retry, downgrade or automatic input takeover.
- Input-only remains available with its own explicit arm after screen stop.
  Closing the workspace stops all lanes. A CLIENT can independently stop its
  approved capabilities.

## Implementation and boundaries

One BASE window and composite canvas, separate pinned workers and bindings per
slot, independent screen decoders, bounded overview refresh (100 ms), and
foreground/background priority. A decoder-published geometry epoch invalidates
the input mapping before a new resolution becomes eligible for presentation.
A previously painted geometry cannot authorize input after its epoch changes,
including while Activate or Move is being acknowledged.

This is not global input capture, an unattended-control service, or hardware
display attestation. The visual control mode uses local selection and explicit
re-arm. The existing spatial and physical-edge preview is now available as a
separate phase of this workspace, as described below. Full GUI onboarding,
Linux/Android combined adapters, eight-host physical stress testing, sustained
1080p60 measurements and release qualification remain open.

Validation uses generated pixels, a native local window and real pinned QUIC
loopback with memory-only input. It does not capture a user's physical screen
or inject real keyboard/mouse input. See
`benchmarks/kvm-multi-client-control-20261128.txt` for exact evidence.

## Spatial layout and physical KVM (Windows source preview)

The multi-CLIENT overview now shares the existing identity-bound display
topology and physical-edge engine. Select up to eight CLIENTs with
`--bound-display`, start each approved input lane, and release all visual input
before returning to DEVICES. The overview offers three additional controls:

- **LAYOUT** - enabled only when every selected CLIENT has a live pinned
  input/3 binding and all visual gates are SAFE. The existing topology editor
  measures the BASE primary, uses authenticated CLIENT sizes, DPI scales and
  rotations as read-only geometry, and lets the local user drag/position
  displays and review edges. Save explicitly writes the same identity-bound
  `.kvm-topology` preference used by the standalone input workspace.
  Cancel, close/minimize the parent, or a lost input session prevents a new
  save/approval. A saved arrangement is a preference, not a grant.
- **MAP / CARDS** - switch between the reviewed proportional arrangement and
  the live thumbnail overview. Selecting a CLIENT in the map opens its own
  visual controls; BASE, empty spaces and gaps never select a CLIENT. The
  current binding set (including fresh approval identifiers) and BASE
  observation must match the review. Disconnect or changed geometry/session
  invalidates the map and requires another review. Persisted geometry can be
  restored by the editor only after fresh authenticated metadata agrees.
- **KVM** - explicit input-only physical mode, using the existing experimental
  compact Raw Input foreground surface. Click ARM EDGES in the separate local
  indicator to arm physical crossings. It uses the reviewed shared edges,
  relative pointer and acknowledged owner handoffs (including CLIENT-to-CLIENT
  and return to BASE). No new grant, global hook, input listener or GPU
  requirement. The existing standalone polled/fullscreen Raw Input alternatives
  remain available.

The physical phase borrows the same already-approved input workers and holds
exclusive control of them while the visual gates remain SAFE. The main
workspace shows a paused presentation with instructions, and its screen
workers remain connected at background priority; no visual input is forwarded.
On normal stop, the temporary native capture surface is destroyed before
waiting for the active owner's bounded Deactivate ACK. Once acknowledged
(or if no owner was active), the workspace restores its workers and requires
explicit re-arm. Closing/minimizing either the parent or indicator also stops.
If focus, geometry, source, transport, or an ACK fails and ownership is
uncertain, cancel all input workers and close the workspace rather than
promoting any other owner. A wheel event or held key/button prevents handoff.
On ordinary workspace shutdown release the selected active owner before
awaiting any passive input End. Local release of the foreground surface
does not guarantee immediate remote cleanup on network failure.

This is still a **foreground physical-edge preview**, not transparent global
input, a multiple-BASE-monitor solution or a physical certification. Generated
native-window and real QUIC loopback tests validate reviewed-map persistence,
inert gaps, session invalidation, admission with a visual owner, lost release
ACK, and active-owner-first shutdown. They do not exercise real physical
cursor crossing, Raw Input hardware samples, OS injection or live monitor
hotplug. The CLIENT's existing optional native arrival portal remains
unchanged; physical departure/arrival UX, Linux/Android adapters, full
graphical setup and real-device performance are open. See
`benchmarks/kvm-unified-spatial-20261128.txt`.

### Transition feedback

The saved BASE portal preference now applies to the physical phase. An acknowledged-entry diagram animates only local panel pixels; returning to BASE shows an optional native arrival cue after the capture is destroyed. The CLIENT may independently enable expanding arrival and contracting release cues with `--entry-portal full|reduced`. See [KVM experience](KVM-EXPERIENCE.md) for the exact semantics, clipping, cleanup and physical qualification limitations.

## Native Linux reviewed map (source preview)

The X11 combined BASE now shares the identity-bound persisted topology
preference and exposes LAYOUT plus MAP/CARDS for multi-CLIENT workspaces.
See [UNIFIED-CONTROL.md](UNIFIED-CONTROL.md) for the native local drag editor,
current binding validation, SAFE-only navigation and invalidation rules.
Choosing a map card does not arm input. The separately selected KVM phase
now has a fullscreen native X11 foreground source preview, requiring a
fresh ARM EDGES click, the exact reviewed bindings and an ACKed transfer.
See [UNIFIED-CONTROL.md](UNIFIED-CONTROL.md) for limits. The existing
Windows physical mode remains independent; real Linux hardware acceptance
and transparent desktop-wide control remain open.
