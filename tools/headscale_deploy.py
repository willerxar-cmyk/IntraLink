#!/usr/bin/env python3
"""Render a dedicated, self-hosted Headscale 0.29.8 Linux deployment.

Offline only: does not install binaries, contact a server, start services,
modify firewall/DNS, create keys, enroll devices or overwrite any files.
"""
import argparse
import ipaddress
import json
from pathlib import Path
import re

VERSION = "0.29.8"
CONFIG_DIR = "/etc/headscale"
STATE_DIR = "/var/lib/headscale"
RUNTIME_DIR = "/run/headscale"
LABEL = re.compile(r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?", re.ASCII)


def hostname(value):
    if not isinstance(value, str) or len(value) > 253 or value != value.lower():
        raise ValueError("Use a lowercase public DNS hostname")
    labels = value.split(".")
    if len(labels) < 2 or not all(LABEL.fullmatch(label) for label in labels):
        raise ValueError("Use a DNS hostname without scheme, port, path or trailing dot")
    if labels[-1].isdigit() or labels[-1] in {"local", "localhost", "invalid", "test", "example", "onion"}:
        raise ValueError("A public DNS hostname is required")
    return value


def public_ipv4(value):
    if value is None:
        return ""
    try:
        ip = ipaddress.IPv4Address(value)
    except ValueError as error:
        raise ValueError("Expected a public IPv4 address") from error
    if not ip.is_global or ip.is_multicast or ip.is_reserved or str(ip) != value:
        raise ValueError("Expected a globally routable unicast IPv4")
    return str(ip)


def config(domain, address=None, tls="acme"):
    domain = hostname(domain)
    address = public_ipv4(address)
    if tls not in {"acme", "files"}:
        raise ValueError("Choose ACME TLS or existing trusted certificate files")
    result = {
        "server_url": f"https://{domain}",
        "listen_addr": "0.0.0.0:443",
        "metrics_listen_addr": "",
        "grpc_listen_addr": "127.0.0.1:50443",
        "grpc_allow_insecure": False,
        "trusted_proxies": [],
        "noise": {"private_key_path": f"{STATE_DIR}/noise_private.key"},
        "prefixes": {
            "v4": "100.64.0.0/10", "v6": "fd7a:115c:a1e0::/48",
            "allocation": "sequential",
        },
        "derp": {
            "server": {
                "enabled": True, "region_id": 999,
                "region_code": "intralink", "region_name": "IntraLink private DERP",
                "verify_clients": True, "stun_listen_addr": "0.0.0.0:3478",
                "private_key_path": f"{STATE_DIR}/derp_private.key",
                "automatically_add_embedded_derp_region": True,
                "ipv4": address, "ipv6": "",
            },
            "urls": [], "paths": [], "auto_update_enabled": False,
        },
        "disable_check_updates": True,
        "node": {"expiry": "180d"},
        "database": {"type": "sqlite", "sqlite": {
            "path": f"{STATE_DIR}/db.sqlite", "write_ahead_log": True,
        }},
        "policy": {"mode": "file", "path": f"{CONFIG_DIR}/policy.json"},
        "dns": {
            "magic_dns": False, "override_local_dns": False,
            "nameservers": {"global": [], "split": {}}, "search_domains": [],
        },
        "unix_socket": f"{RUNTIME_DIR}/headscale.sock",
        "unix_socket_permission": "0660",
        "log": {"level": "info", "format": "text"},
    }
    if tls == "acme":
        result.update(
            tls_letsencrypt_hostname=domain,
            tls_letsencrypt_cache_dir=f"{STATE_DIR}/cache",
            tls_letsencrypt_challenge_type="TLS-ALPN-01",
        )
    else:
        result.update(
            tls_cert_path=f"{CONFIG_DIR}/tls/fullchain.pem",
            tls_key_path=f"{CONFIG_DIR}/tls/privkey.pem",
        )
    return result


UNIT = """[Unit]
Description=IntraLink private Headscale coordination and DERP
Wants=network-online.target
After=network-online.target

[Service]
Type=simple
User=headscale
Group=headscale
ExecStart=/usr/local/bin/headscale --config /etc/headscale/config.json serve
ExecReload=/bin/kill -HUP $MAINPID
Restart=on-failure
RestartSec=5
UMask=0077
StateDirectory=headscale
StateDirectoryMode=0700
RuntimeDirectory=headscale
RuntimeDirectoryMode=0750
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


def render(output, domain, address=None, tls="acme"):
    settings = config(domain, address, tls)
    path = Path(output)
    # No writes before all validation; never overwrite or merge deployments.
    path.mkdir(mode=0o700, parents=False, exist_ok=False)
    files = {
        "config.json": json.dumps(settings, indent=2) + "\n",
        "policy.json": json.dumps({"grants": []}, indent=2) + "\n",
        "intralink-headscale.service": UNIT,
        "VERSION.txt": VERSION + "\n",
    }
    for name, content in files.items():
        with (path / name).open("x", encoding="utf-8", newline="\n") as handle:
            handle.write(content)
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hostname", required=True)
    parser.add_argument("--public-ipv4")
    parser.add_argument("--tls", choices=("acme", "files"), default="acme")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        result = render(args.output, args.hostname, args.public_ipv4, args.tls)
    except (ValueError, OSError) as error:
        parser.error(str(error))
    print(f"Generated {result} for Headscale {VERSION}; not installed or started.")
    print("Review config and policy, verify public DNS/TLS, then deploy locally.")
    print("Only TCP 443 and UDP 3478 are needed for this dedicated configuration.")


if __name__ == "__main__":
    main()
