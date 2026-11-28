# Tailscale / Headscale private remote workspace

IntraLink has three explicit route modes: existing private LAN, existing explicit Iroh HTTPS relay, and an enrolled Tailscale tailnet (including a self-hosted Headscale control plane). Prefer tailnet for remote deployments you administer. No automatic route selection, fallback, public bind or implicit trust is added. Headscale coordinates nodes; Tailscale/WireGuard carries the UDP traffic, direct where possible or via DERP when needed. IntraLink retains pinned end-to-end QUIC, signed pairing, fresh display binding and independent local screen/input approval. The BASE uses one outbound socket bound to its exact overlay IPv4; each CLIENT uses one explicit overlay UDP listener with two independent bound ALPNs. The existing direct LAN KVM remains unchanged; physical edge control on tailnet remains disabled until independently qualified.

## Prepare a dedicated Headscale deployment

Follow the version-matched official [Headscale installation and requirements](https://headscale.net/stable/setup/requirements/), [registration](https://headscale.net/stable/usage/getting-started/), and [policy](https://headscale.net/stable/ref/acls/) documentation. A public HTTPS server name with valid trusted TLS on TCP 443 is recommended; install the server under a dedicated service identity, restrict its SQLite/state/keys, and keep its metrics, debug, Unix socket and administration private. Back up state securely. Server hosting may cost money although the software is open source. Do not expose IntraLink's UDP listener on a public interface. Do not reuse production network credentials for tests.

For a dedicated tailnet, begin with a deny-all policy ({"grants":[]}) and configure Headscale policy.path before adding nodes. Do not replace an unrelated existing tailnet's policy. Register nodes with owner-operated web authentication on the same independently verified HTTPS origin. On Windows use the installed Tailscale client's "tailscale login --login-server YOUR_HTTPS_ORIGIN"; on Linux use "tailscale up --login-server YOUR_HTTPS_ORIGIN" per the official instructions. Do not switch an existing active tailnet remotely or automate login/auth keys. Keep DNS and routes unchanged unless specifically required; do not advertise exit nodes, subnet routes or Tailscale SSH for IntraLink. On Android use the official alternate-server workflow; IntraLink Android's combined overlay control is not yet implemented.

For a self-hosted DERP option follow [Headscale DERP](https://headscale.net/stable/ref/derp/): enable the embedded DERP with client verification, valid TLS, explicit public IP information and UDP 3478 STUN, and remove external DERP URLs only once the private DERP is verified. If using a reverse proxy preserve protocol upgrades and restrict administration. The self-hosted control plane and DERP are distinct from a guaranteed direct link; check actual paths with tailscale status/ping. No official-service availability, throughput, or latency guarantee.

After enrollment, obtain the actual assigned IPv4 addresses. Generate a reviewable dedicated-tailnet policy locally, without writing to the server:

    python tools/headscale_policy.py --base BASE_TAILSCALE_IPV4 --client CLIENT1_TAILSCALE_IPV4 --client CLIENT2_TAILSCALE_IPV4 --port 45100

The generator emits only exact /32 BASE -> distinct CLIENT /32 UDP port grants, up to eight CLIENTs, no wildcard or unrelated port. Replace placeholders with verified actual IPs. Review the output and apply it to the dedicated Headscale instance through its normal administrative policy validation/reload; no automatic deployment. If different CLIENT ports are required, compose explicit separate grants manually. Network grants do not authorize IntraLink input.

## Operator workflow

Use matching verified Windows or native X11 input-enabled candidates. Run the following on each device from the local console:

    intralink tailnet-check

This reads only the installed local Tailscale client status, with a five-second deadline and bounded JSON; checks Running, native TUN, and one non-reserved IPv4 in the default 100.64.0.0/10 pool. It reports only local IPv4 and a peer count, not the full daemon status or secrets. It does not authenticate the Headscale URL, establish reachability, or grant control. The operator must confirm the intended coordination server and node identities independently. Userspace SOCKS proxy mode, custom nonstandard pools, IPv6 and MagicDNS routing are not enabled in this initial IntraLink route.

Use the existing bilateral signed invitation/acceptance workflow, choosing the CLIENT's actual literal tailnet IPv4 and agreed UDP port as the saved route. Existing LAN pair records are not automatically changed: create a separately reviewed appropriate pairing or update via supported signed enrollment, never overwrite an existing identity. Network membership is not pairing. On each CLIENT, locally unlock and review both capabilities:

    intralink client-desktop --controller base --bound-display --tailnet --bind CLIENT_TAILSCALE_IPV4:45100

On BASE, choose one to eight paired devices with literal saved overlay addresses:

    intralink control-desktop --choose --bound-display --tailnet

or use repeated --device NAME. BASE validates each saved route against the locally visible Tailscale peer addresses before review; it does not resolve DNS or use public discovery. The owner reviews the full IntraLink peer IDs and route, starts the approved lanes, and arms input separately. F12 releases and Escape closes. A local stop or connection loss ends the affected one-shot approval; no unattended reconnection. The actual Tailscale tunnel must remain operational; state is checked before review and rechecked before binding, not continuously attested. The pinned IntraLink session and transport watchdog remain the authorization boundary.

Do not combine --tailnet with --online-relay or --input-port. Both lanes share the saved CLIENT UDP port in tailnet mode. Legacy LAN still uses separate ports and private LAN addresses. The optional Windows acceptance menu provides Tailnet pairing route, option 9 (session) and 10 (local readiness check); it never enrolls Tailscale automatically.

## Qualification limits

The new mode is opt-in. Exact source/CI/build/fixture evidence is in HANDOFF.md and benchmarks. No production Headscale server, VPN service installation, real node enrollment, firewall change or public DNS change is performed by this feature. Without a configured Headscale/Tailscale network on real endpoints, actual cross-machine tailnet capture/input and 1080p60 are not certified. Use isolated generated-media fixtures to qualify transport, then owner-operated physical acceptance. The existing relay and LAN features remain available.
