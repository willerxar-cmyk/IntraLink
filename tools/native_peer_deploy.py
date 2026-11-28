#!/usr/bin/env python3
"""Render a private Iroh 1.5.0 rendezvous bundle; never install or start it."""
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


UNIT = """[Unit]
Description=IntraLink private native peer rendezvous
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


def render(output, ids):
    config = render_config(ids)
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
    parser.add_argument("--identity", action="append", required=True,
                        help="Repeat each reviewed IntraLink public identity")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        out = render(args.output, args.identity)
    except (ValueError, OSError) as error:
        parser.error(str(error))
    print(f"Generated {out}; requires Iroh relay {VERSION} and trusted TLS files.")
    print("Review identity allowlist and rate limits. No installation or network changes.")


if __name__ == "__main__":
    main()
