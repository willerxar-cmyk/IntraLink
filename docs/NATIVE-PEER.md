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
the existing bilateral signed invitation and acceptance with an independently
verified full IntraLink identity. An existing saved route remains enrollment
metadata, not a dial target in native mode. Select the same explicit trusted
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
Native mode is card selection only; physical spatial mode is still the
separate explicit Tailnet preview. Windows owner menu option 11 selects the
native route without checking/installing Tailscale.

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
