#!/usr/bin/env python3
"""Render an Iroh 1.5.0 rendezvous bundle (private allowlist or bounded public beta)."""
import argparse
import json
from pathlib import Path
import re

VERSION = "1.5.0"
IDENTITY = re.compile(r"[0-9a-f]{64}", re.ASCII)


def render_config(ids):
    ids = list(ids)
    if not 2 <= len(ids) <= 64 or len(ids) != len(set(ids)) or any(
        not isinstance(peer, str) or not IDENTITY.fullmatch(peer) for peer in ids
    ):
        raise ValueError("Use 2-64 distinct complete lowercase IntraLink public identities")
    # Registration allowlist is independent of locally approved screen/input.
    # A small token bucket bounds rendezvous cost. Not a bulk-video relay profile.
    return """enable_relay = true
enable_metrics = false
enable_quic_addr_discovery = true
http_bind_addr = "127.0.0.1:8080"
key_cache_capacity = 1024
access.allowlist = %s

[limits]
accept_conn_limit = 8.0
accept_conn_burst = 16

[limits.client.rx]
bytes_per_second = 524288
max_burst_bytes = 1048576

[tls]
https_bind_addr = "0.0.0.0:443"
quic_bind_addr = "0.0.0.0:7842"
cert_mode = "Reloading"
manual_cert_path = "/etc/intralink-relay/tls/fullchain.pem"
manual_key_path = "/etc/intralink-relay/tls/privkey.pem"
""" % json.dumps(sorted(ids))


def render_public_config():
    """Bounded public rendezvous for Open Beta / official direct P2P bootstrap.

    Allows any IntraLink peer to exchange encrypted signaling and QUIC address
    discovery while throttling per-client RX bandwidth to prevent unapproved
    bulk video relaying.
    """
    return """enable_relay = true
enable_metrics = false
enable_quic_addr_discovery = true
http_bind_addr = "127.0.0.1:8080"
key_cache_capacity = 8192
access = "everyone"

[limits]
accept_conn_limit = 5.0
accept_conn_burst = 10

[limits.client.rx]
bytes_per_second = 262144
max_burst_bytes = 524288

[tls]
https_bind_addr = "0.0.0.0:443"
quic_bind_addr = "0.0.0.0:7842"
cert_mode = "Reloading"
manual_cert_path = "/etc/intralink-relay/tls/fullchain.pem"
manual_key_path = "/etc/intralink-relay/tls/privkey.pem"
"""


UNIT = """[Unit]
Description=IntraLink native peer rendezvous
Wants=network-online.target
After=network-online.target

[Service]
Type=simple
User=intralink-relay
Group=intralink-relay
ExecStart=/usr/local/bin/iroh-relay --config-path /etc/intralink-relay/relay.toml
Restart=on-failure
RestartSec=5
UMask=0077
NoNewPrivileges=true
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
AmbientCapabilities=CAP_NET_BIND_SERVICE
PrivateTmp=true
PrivateDevices=true
ProtectSystem=strict
ProtectHome=true
ProtectKernelTunables=true
ProtectKernelModules=true
ProtectControlGroups=true
RestrictSUIDSGID=true
RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6

[Install]
WantedBy=multi-user.target
"""


def render(output, ids=None, *, public_beta=False):
    if public_beta and ids:
        raise ValueError("Choose either --public-beta or explicit --identity entries, never both")
    config = render_public_config() if public_beta else render_config(ids or [])
    path = Path(output)
    path.mkdir(mode=0o700, parents=False, exist_ok=False)
    for name, content in {
        "relay.toml": config,
        "intralink-relay.service": UNIT,
        "VERSION.txt": VERSION + "\n",
    }.items():
        with (path / name).open("x", encoding="utf-8", newline="\n") as handle:
            handle.write(content)
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--identity", action="append",
                       help="Repeat each reviewed IntraLink public identity (2-64)")
    group.add_argument("--public-beta", action="store_true",
                       help="Render a rate-limited public bootstrap rendezvous config")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        out = render(args.output, args.identity, public_beta=args.public_beta)
    except (ValueError, OSError) as error:
        parser.error(str(error))
    print(f"Generated {out}; requires Iroh relay {VERSION} and trusted TLS files.")
    print("Review access policy and rate limits. No installation or network changes.")


if __name__ == "__main__":
    main()
