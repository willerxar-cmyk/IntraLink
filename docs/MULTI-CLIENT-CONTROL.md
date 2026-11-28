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
display attestation. The existing separate Windows spatial/physical-edge
preview and persistent arrangement are preserved, but not yet integrated with
this screen/input overview. CLIENT-to-CLIENT transfer is currently a local
selection and re-arm, not a transparent physical monitor handoff. Full GUI
onboarding, persistent combined layouts, Linux/Android combined adapters,
eight-host physical stress testing, sustained 1080p60 measurements and release
qualification remain open.

Validation uses generated pixels, a native local window and real pinned QUIC
loopback with memory-only input. It does not capture a user's physical screen
or inject real keyboard/mouse input. See
`benchmarks/kvm-multi-client-control-20261128.txt` for exact evidence.
