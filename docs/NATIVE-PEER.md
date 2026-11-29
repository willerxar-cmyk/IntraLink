# Native peer connectivity (bound desktop preview)

The explicit native peer route uses the already locked Rust Iroh 1.5.0
transport. It reuses Iroh's endpoint-ID rendezvous, QUIC path discovery and
NAT traversal instead of vendoring a second Go/WireGuard VPN stack. It does
not implement the Headscale control protocol or Tailscale interoperability.
No Tailscale source is copied, and no Tailscale daemon, adapter, account,
virtual IP, VPN installation or OS route changes are required. The existing
Headscale/Tailscale mode remains available independently.

## Owner workflow

Use independently verified matching Windows/X11 combined candidates. Complete
a bilateral signed invitation and acceptance with an independently verified
full IntraLink identity. For new native-only pairings, use the explicit v2
identity-only invitation; no IP address or UDP port is entered or saved:

    intralink invite --controller-id BASE_PUBLIC_ID --native-peer --gui
    intralink accept-invite --name client --gui
    intralink confirm-invite --name base --gui

Run the first and third commands on CLIENT, and the second on BASE. Exchange
the exact signed codes over an independently trusted channel. The same
identity, expiry, replay and local approvals apply. Legacy v1 addressed
pairings remain readable and usable in native mode; their saved address is
metadata, not a dial target. Identity-only outbound records are eligible only
for explicit native peer mode (including native spatial preview), not LAN,
Tailnet or relay-only; the graphical selector filters incompatible records.
No fake address, DNS lookup of a peer name or automatic alternate route. Select the same explicit trusted
HTTPS **Iroh relay** origin on BASE and CLIENT; this is not a Headscale/DERP
URL (different protocols). No default relay, public key lookup service or
DNS peer-address directory is configured. Only the chosen origin is resolved.

    intralink client-desktop --controller base --bound-display --online-relay https://YOUR_IROH_RELAY --native-peer

    intralink control-desktop --choose --bound-display --online-relay https://YOUR_IROH_RELAY --native-peer

The CLIENT must independently approve SCREEN and INPUT on its visible local
panel. BASE reviews all peer pins, selected origin and the use of ephemeral
IPv4/IPv6 UDP sockets; then separately starts each capability and arms input.
No listeners before local approval; BASE has no incoming application ALPNs.
The authenticated initial QUIC handshake can traverse the bootstrap service;
its identity and encrypted packet metadata are visible to that service.
Iroh exchanges path information and attempts direct NAT traversal.

Before starting either application's screen/input stream, **both ends** in
native mode require a selected direct IP path, with an eight-second bounded
wait after the authenticated handshake. No application stream is opened by
the BASE and no locally approved worker receives the connection until that
guard passes. An event-driven weak connection observer closes an affected lane
if direct selection is lost. No application retry, codec downgrade or relay
fallback is requested; the owner can deliberately choose the existing relay
mode for networks where direct connection cannot be established. A transport
path switch and observer notification are not atomic; encrypted queued packets
can briefly traverse the relay before closure. Do not claim absolute zero
relay bytes. The relay registration remains available for later independently
approved lanes and path coordination; it is not an assertion that the server
can be shut down for every possible NAT and subsequent address change.

The direct path does not require a system VPN. Different LAN/WAN addresses
are route hints, never identity. Existing signed pairing, v13/input/3
binding, watchdog, visible consent, local stop and ownership rules remain.
Ordinary native mode remains card selection only. The separate explicit
native spatial preview below and the existing Tailnet preview share the
reviewed geometry and ownership safeguards. Windows owner menu option 11
selects the native route without checking/installing Tailscale.

## Private bootstrap service

Host an Iroh-compatible relay with real public HTTPS and QUIC address
discovery. Headscale/DERP and Iroh relay are different protocols. Keep the
service allowlist limited to enrolled IntraLink public identities; do not
expose metrics/admin or create an unrestricted public relay. TCP 443 and UDP
7842 are the standard HTTPS and QUIC address discovery ports for this version.
Use existing DNS/certificates and verified version-matched upstream source.
The service does not need the IntraLink vault, private identity keys or
desktop data. If the local path changes or hard NAT blocks traversal,
new direct admission may require the service again. Test actual reachability
and direct selection on each real network before production.

## Qualification

Use the opt-in paired_network_acceptance example with mode native and explicit
HTTPS Iroh origin. It only sends generated Full HD video and memory input
using ephemeral identities. NATIVE_PEER_DIRECT_READY indicates actual selected
IP on a pinned lane, not a successful physical desktop test. Existing LAN,
relay-only and Tailnet tests remain separate. No WAN throughput, sustained
60 FPS, zero-relay-packet or production availability claim from this diagnostic.

The offline generator produces the version-pinned configuration and hardened
systemd template, with a reviewed public identity allowlist:

    python tools/native_peer_deploy.py --identity BASE_PUBLIC_ID --identity CLIENT_PUBLIC_ID --output NEW_DIRECTORY

Supply complete actual lowercase 64-hex public identities. Never put a
secret identity key in this configuration. Install the matching verified
iroh-relay 1.5.0 executable and existing trusted certificate files on an
owner-controlled public Linux server, with a dedicated unprivileged service
user. Review the config, ports, DNS, certificate permissions, allowlist and
service definition before starting. The generator does not install, change
firewall, issue certificates, or start anything. Its conservative relay rate
limits target rendezvous rather than relaying sustained video. Relay-only
production fallback requires a separately reviewed capacity policy.

## Native physical edge preview

On BASE, use the same independently verified bootstrap HTTPS origin as the
CLIENTs, and select at least two paired CLIENTs:

    intralink control-desktop --choose --bound-display --online-relay https://YOUR_IROH_RELAY --native-peer --native-edges

CLIENT continues to use --native-peer without --native-edges. The Windows
owner menu offers option 12 only for BASE. Ordinary native P2P and relay-only
card selection are unchanged. The preview requires a fresh authenticated
input/3 binding for each peer, local topology review, and an explicit visible
ARM EDGES action. Recent successful input ACKs at most 200 ms old in RTT
and at most 1.5 s old in observation age gate admission, arm and the first
crossing from BASE. The existing 500 ms event budget and release-before-
activate checks remain authoritative. There are no extra network probes.
No transfer of a held chord. F12/Escape, local stop, and a change of approved
display invalidate or end the session. No automatic re-arming or replay.

Each admitted native lane monitors actual selected IP paths. Direct-path
admissions run concurrently for screen and input; a stalled or revoked
scope no longer blocks admission of its sibling. A dropped router cancels
pending admissions. The native controller also verifies the direct path
before sending input and before committing a successful nonterminal input
ACK. A missed path-event history is treated as uncertain and closes the
lane. No automatic fallback or reuse of an ambiguous input acknowledgement.
Path changes and checks are not atomic; this is not a zero-relay-byte claim.

Qualification separates real cross-machine generated media and logical
topology from local native GUI tests and physical WAN acceptance. The
preview is not production-certified. Do not change the host firewall,
network or display settings just to make a test pass.

## Irreversible direct-lane admission

Each successfully admitted native connection carries its own direct-path
admission token from the path observer to the actual screen/input worker.
The observer invalidates it on a selected non-IP path, missing event
history, unexpected end of observation, or connection close. A fresh
direct IP snapshot cannot restore an invalidated token. Routed workers
cannot accidentally discard native policy when receiving a connection.

The native receiver checks its admission before metadata negotiation,
before delivering an input record and again before committing and
acknowledging local acceptance. The screen host checks before capture
demand and before transmitting a completed frame. The viewer checks
before presenting received content and acknowledging records. The
controller retains its original per-event pre-send and post-ACK checks.
A failure stops only the affected lane and does not restore a consumed
local scope; existing owner cleanup releases held input. No event retry,
automatic re-arm, route downgrade or extra server probe is introduced.

The guard adds local observations and an atomic sticky flag per native
lane, not another network protocol or recurring probe. Snapshot, event
notification, application checks and QUIC transmission are not atomic;
already queued encrypted packets or an event already delivered to a
local sink cannot be recalled. No zero-relay-byte or instant-release
claim is made. A new direct session still requires local approval.
Legacy address/overlay and explicitly selected relay-only behavior remains
unchanged.

The regression tests exercise actual pinned QUIC with deterministic
admission invalidation between local input acceptance and wire ACK, and
between capture completion and frame publication. The isolated relay
fixture also exercises notification of a possible network change and
actual endpoint shutdown. Neither synthetic invalidation nor a stable
network-change notification certifies actual WAN IP migration or forced
UDP loss; those need an authorized isolated impairment setup.

## Canceling an unconfirmed input command

A pending input send owns a drop guard. If the command future is canceled
or returns an error after starting its wire exchange, the guard closes
that connection and invalidates its native admission. Retaining the
controller object cannot keep the uncertain wire lane live or permit
another command. A successfully acknowledged command disarms the guard.
This also protects the existing LAN and explicit relay input transports,
without changing their routing policies.

Controller active() describes local usable acknowledged ownership only;
false after failure is not a remote release acknowledgment. The existing
ownership-switch barrier, local emergency stop, host watchdog, and owned
release plan are still required. No command or activation is replayed.
The 500 ms interactive budget is unchanged.

The isolated laboratory now also establishes an actual input/3 lane
through the native router before shutting down the bootstrap relay.
It exercises Activate, held key/button, 20 heartbeat ACKs, endpoint
shutdown and rejection of the next command, checking exactly the two
owned releases in a memory consumer. A remote raw QUIC idle connection
may not receive a close notification within an arbitrary five seconds.
The relevant bound is the application input deadline; the lab checks
that actual API, rather than relying on an idle transport notification.
The measured failure-return time after endpoint close is not the time
from network loss to physical input release.

## Foreground native diagnostic (desktop and Android preview.16 source)

After signed bilateral pairing, use an explicitly selected, trusted HTTPS
Iroh origin on both devices. On desktop CLIENT:

    intralink native-probe --receive --device base --online-relay https://YOUR_IROH_RELAY

On desktop BASE:

    intralink native-probe --device client --online-relay https://YOUR_IROH_RELAY

Each command requires a local terminal, vault unlock and explicit approval.
The desktop journal can record only the existing bounded diagnostic outcome.
Android uses the same shared Rust diagnostic, with a separate native P2P
action on paired-device cards and an explicit origin/identity review.
The native request cannot carry an address or port, rechecks the exact
reviewed peer identity in the locked vault, and retains the existing
single-use foreground reservation and Stop/background cancellation.
There is no automatic reconnect, saved relay, discovery directory or
LAN/relay-only fallback.

The listener registers only intralink/native-probe/1 and exchanges the fixed
bounded diagnostic messages. It does not offer v13, input/3, legacy probe,
screen capture, input injection, shell or file access. The BASE has no
incoming ALPN. Both ends require direct-path admission and consult their
irreversible admission token before exchanging the fixed payload. The
initial authenticated handshake may use the rendezvous service; there is
no zero-relay-byte guarantee. Each successful diagnostic ends its session.

Android v2 offline invite/acceptance uses the same encrypted vault and
signature protocol as desktop. No extra Android permission or JNI symbol.
Native Android screen/input and combined KVM are explicitly not enabled.
Physical Android WAN qualification, path migration and release signing
remain separate gates.

## Android native screen and desktop read-only workspace (preview.17 source)

Android can separately approve screen-only native v13 sharing. The host
registers the screen scope only, checks the expected BASE and irreversible
direct-path admission, and creates a fresh default-display binding for each
approval. Capture is requested by the authenticated screen worker, not by
the diagnostic ALPN. A full display, stable geometry, visible local Stop and
system MediaProjection consent remain mandatory; any incompatible change or
failed observation cancels that approval. App-canvas input remains a separate
LAN-only scope, and the physical display binding must never authorize it.

BASE uses native-workspace --device NAME --online-relay HTTPS_ORIGIN (or
--choose). The shared outbound endpoint has no incoming ALPN, no address
fallback and no input worker. A fresh explicit slot start after cleanup is
not an automatic reconnect. The local registration can be canceled before
the workspace starts. This is development source, not Android WAN or
physical KVM certification. See ANDROID.md and WORKSPACE.md.

## Native app-only canvas (preview.18 source)

The distinct native-canvas/1 ALPN and ILCANV1 / ILCANOK1 handshake use the
existing ordered input record and ACK format without display metadata.
The receiving endpoint exposes only this ALPN; the BASE endpoint registers
none. Both verify pinned identities and require irreversible direct IP
admission; only the locally selected HTTPS origin participates in
rendezvous. The controller requires exact signed native outbound routing
intent and the Android CLIENT rechecks the pinned inbound grant and
explicit route while its vault is locked. No address hints or alternate
ALPN. At most eight acceptance attempts within 120 seconds; incompatible
handshakes or unpinned peers do not dispatch input. Admission consumes one
approval; no retry following failure. Session duration 60 seconds.

The desktop command input native-canvas accepts one named CLIENT; it
cannot be combined with bound-display, spatial/edge geometry, LAN
discovery or relay-only input. The window owns focus and requires a fresh
selection; the canvas receives only the existing normalized events.
Android still permits a single foreground session at a time. No claim of
system-wide input or physical KVM. See ANDROID.md, SECURITY.md.

## Preview.20 app capability family

RelayRoute::bind_native_app and dispatch_native_app register only
NativeAppScopes { screen, canvas } and require explicit native mode.
A BASE with neither scope registers no incoming ALPN. Screen and
canvas consume distinct one-shot receivers, require pinned identities,
and carry separate irreversible direct-admission tokens. The canvas
worker refuses an unguarded or wrong-ALPN RoutedConnection. App
acceptance expiry closes only pending unused scopes; an admitted sibling
keeps its connection. No physical input/3 or relay-only fallback.
Existing standalone Android screen and canvas use the common router;
Android's combined runtime/UI remains unimplemented. Test evidence is
in benchmarks/native-app-preview20-20261128.txt.

## Guided Windows read-only CLIENT (2026-11-29)

Full Windows WGC + input-preview builds now provide **Share My Screen /
Internet Direct P2P** in Your Devices for CLIENT/HYBRID with an inbound
pin. Open the graphical launcher, unlock, choose that action, supply
the same operator-trusted HTTPS Iroh origin used by the BASE, choose
the paired BASE, review the full origin, review the actual primary
display and WGC capture profile, and explicitly start sharing. The
BASE uses its existing View Screens / Internet Direct P2P action.
No terminal or local IP entry is needed in this flow. The review
allows one read-only bounded v13 Compact session, 300s, up to 1080p60.
Only the screen ALPN is registered. The direct-only router admits the
pinned peer before capture; it is joined with the media future and
canceled with the listener. No physical input or automatic fallback.
The native route initially requires WGC, the verified primary monitor
and the Windows input-desktop guard; it is not offered in portable or
X11 builds. Existing CLI native/combined options are unchanged.
Real cross-network TLS rendezvous, lock/suspend, WGC physical pixels
and sustained throughput remain separately qualified gates.
