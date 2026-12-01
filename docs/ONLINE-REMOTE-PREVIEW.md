# Explicit online combined Windows and native X11 preview

This is an opt-in remote viewing and input workspace for one to eight paired CLIENTs, not a new pairing protocol, discovery service, unattended-access mode or public release.

The transport uses one explicit HTTPS relay origin and a single relay registration per local identity. The separate v13 screen and input/3 lanes remain independently approved and cancellable; the existing pinned QUIC identity and exact display binding are mandatory. No direct IP sockets, address lookup, silent alternate relay or LAN fallback are enabled in this mode. The relay operator can see connection metadata and public endpoint identity; the QUIC peer authentication and payload encryption are end-to-end. Select a relay you trust. Availability and service limits are external dependencies. No automatic relay is selected.

## Operator workflow

Use independently verified candidates from the same qualified source revision on all participating machines (Windows input-preview or native Linux desktop-preview,input-x11-preview). Pair with the existing signed invitation exchange; verify both complete public identities independently. The saved private screen route remains in the enrollment record for direct mode. For online mode it is not dialed.

On CLIENT:
```text
intralink client-desktop --controller base --bound-display --online-relay https://RELAY_ORIGIN
```

On BASE:
```text
intralink control-desktop --device client --bound-display --online-relay https://RELAY_ORIGIN
```

Replace the placeholder with the same explicit relay on each side. Use local interactive terminals and local vault passwords; neither password nor local consent is supplied through remote automation. CLIENT reviews and independently approves SCREEN and INPUT. BASE reviews the relay/peer and starts SAFE. Click the approved capabilities separately, verify the display binding, then ARM input. F12 releases; Escape closes. Stop on either machine. Start a fresh approval for a new one-shot session. LAN flags and online flags are mutually exclusive. Online physical spatial KVM, Android online UI and Wayland remain unsupported. LAN spatial and multi-CLIENT modes remain independent.

## Physical qualification boundary

2026-11-28: real two-Windows relay transport succeeded using ephemeral generated identities, 60 generated Full HD frames, exact pixel comparison and an ordered memory input sink. Direct private UDP across the current two distinct subnets timed out on both endpoints. This is not proof of same-subnet LAN reachability or actual personal desktop/input acceptance. Owned WGC test windows were captured independently on both devices. No firewall changes, port forwarding, background access, saved grant creation or real desktop input occurred. Full native screen + input online acceptance requires the explicit interactive workflow above. See the benchmark for results, and continue with positive same-subnet LAN and native two-device testing.

## Owner-operated two-device acceptance menu

The verified candidate includes the optional PowerShell menu
tools/windows-two-device-acceptance.ps1. Open a local interactive PowerShell
terminal in the extracted candidate directory. Supply the expected executable
SHA-256 from the independently verified archive manifest, not a hash obtained
from an untrusted executable:

    .\tools\windows-two-device-acceptance.ps1 -Role client -Executable .\intralink.exe -ExpectedSha256 VERIFIED_EXE_SHA256

On BASE use -Role base. Choose 1 only if the isolated test profile does not
exist; create a local passphrase in the actual IntraLink prompt. Use 2 to
show full identity, then CLIENT 3 to issue a signed offer targeting BASE,
BASE 3 to accept it, and CLIENT 4 to confirm the signed acceptance. Both
operators must verify the full IDs using a trusted independent channel.
Choose 5 to inspect the paired records. Pairing is not a screen or input
grant. Choose 6 for direct LAN or 7 for explicit relay, starting CLIENT
first. Use the same chosen ports for LAN and same relay for online.
Choose 8 for a local owned-window WGC diagnostic. The menu verifies the
binary hash before each operation and never supplies a password, simulates
approval, changes the firewall or overwrites a production profile. It
creates its own local OwnerAcceptance vault only by explicit choice.
Do not change PowerShell execution policy or security controls to run it;
use the manual CLI workflow when local policy does not permit scripts.

## 2026-11-28 - Independent online lane lifecycle

Pending local scope revocation now wakes the shared router without waiting
for a peer or spending an acceptance attempt. The opt-in non-distributed
paired-network fixture adds screen-first (exact screen FIN, then independent
input activation/move/release/End) and input-drop (acknowledged held key and
button, disconnect without End, exact memory release plan while all 60
generated Full HD frames still arrive). Both scenarios passed on the two
real Windows machines over the explicitly selected relay. These are network
and memory state tests, not proof of native input release or live desktop
presentation. No additional permission or wire changes.

## 2026-11-28 - Native X11 online source

The Windows commands above are also implemented in the Linux X11 combined
candidate from d4e52283a2d7bbda322be573242697608c3b5492. Both roles require
one genuine supported active RandR output, a local interactive terminal,
an independently authenticated paired record, and the same explicit trusted
HTTPS origin. The native CLIENT panel discloses the route mode and the terminal
shows the full relay origin and metadata disclosure. The BASE starts SAFE and
uses its existing native focused viewer. The initial d4e5228 revision allowed
only one explicit --device. The subsequent cohort revision extends selection
as described below; --bind, --input-port and direct fallback remain excluded
from the online path. Existing LAN modes are unchanged.

CLIENT pumps the local approval panel while registration is pending. It dispatches
only still-approved capabilities; stopping both or closing the panel cancels the
pending registration. Screen and input own only their routed connections, not
the shared endpoint. Closing one lane cannot close its sibling registration.
The outer session releases owned native input, joins both lanes and closes the
endpoint. No new grants, wire version, GPU or provider dependency.

Windows-Linux direct and reverse online generated transport passed in the
three-device benchmark. Native application fixtures use an isolated Xvfb display
and private QUIC loopback shared router, not a third-party relay; do not infer
full physical capture or native online control from the transport or compilation
alone. See APP-VALIDATION.md and benchmark reports for recorded validation state. A headless Linux X11 root with
zero active RandR monitors is intentionally rejected; it does not establish a
physical capture/input surface. Do not create a false physical display or weaken
the terminal/approval boundary. A real owner-approved supported display is
required for product acceptance.

## 2026-11-28 - Online cohort workspace

Functional revision b1fa830106f37c2c2b58ce7276e38ddd0d8b1d27 allows both Windows and
native X11 BASE to select one to eight already paired CLIENTs using repeated
--device NAME or the graphical --choose selector. The selector only reads saved
paired records; it does not discover unknown hosts or resolve their LAN routes.

    intralink control-desktop --choose --bound-display --online-relay https://RELAY_ORIGIN

Each CLIENT runs its original independently approved client-desktop command.
The BASE prints all selected names and full identities and requires one explicit
local route review. A single outbound-only relay registration is shared by all
selected screen and input workers. Duplicate names, duplicate identities,
oversized selection, unbound protocols, incompatible LAN flags and unattended
launch are rejected. A saved route is retained as enrollment metadata and never
dialed in this mode. Each peer has a separate fresh binding, input sequence,
decoder and lane lifecycle. Only the currently selected presented slot may
arm input, and acknowledged release precedes selecting another owner. Unknown
ownership closes the workspace. Existing background/foreground viewer priority
and bounded queues remain. Independent local stop on one peer must not close
the BASE registration for others. No automatic reconnect or renewal of consent.

Online spatial layout and the physical edge phase remain disabled, including
when all online lanes are connected. The existing LAN topology/KVM is retained.
Online card selection is not transparent desktop-wide KVM; do not infer actual
physical acceptance or eight-peer throughput from the source limit. The updated
optional Windows owner acceptance menu accepts a distinct local CLIENT alias and
opens the graphical selection on BASE. Local terminal and password are still
required. Use the exact verified package/menu revision. See the latest HANDOFF
and benchmark for actual tests, failures and release qualification.

## Tailscale/Headscale alternative

The distinct explicit `--tailnet` route supports the same bound multi-CLIENT
workspace without an Iroh relay when enrolled on a private overlay.
See [HEADSCALE.md](HEADSCALE.md). The saved literal tailnet address/port is used
only in the overlay mode. Network membership never grants screen/input.

## Tailnet physical preview (explicit, separate from relay)

Only `--tailnet --tailnet-edges --bound-display` with at least two selected
paired CLIENTs allows the remote physical review path. Ordinary remote cards
and explicit Iroh relay stay unchanged. See HEADSCALE.md for current ACK
admission, local layout and fresh ARM rules. No physical WAN certification.
