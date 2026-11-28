#!/usr/bin/env python3
"""Generate a dedicated IntraLink tailnet's minimal UDP grants. No mutation."""
import argparse
import ipaddress
import json

POOL = ipaddress.IPv4Network("100.64.0.0/10")
RESERVED = tuple(map(ipaddress.IPv4Network, (
    "100.100.0.0/24", "100.100.100.0/24", "100.115.92.0/23",
)))

def overlay(text):
    try:
        ip = ipaddress.IPv4Address(text)
    except ValueError as error:
        raise argparse.ArgumentTypeError("Expected literal Tailscale IPv4") from error
    if str(ip) != text or ip not in POOL or ip in (POOL.network_address, POOL.broadcast_address) or any(ip in r for r in RESERVED):
        raise argparse.ArgumentTypeError("Expected non-reserved default-pool Tailscale IPv4")
    return str(ip)

def port_number(text):
    try:
        port = int(text)
    except ValueError as error:
        raise argparse.ArgumentTypeError("Expected numeric UDP port") from error
    if not 1 <= port <= 65535:
        raise argparse.ArgumentTypeError("UDP port must be 1-65535")
    return port

def generate(base, clients, port):
    base = overlay(base)
    clients = [overlay(client) for client in clients]
    port = port_number(port)
    if not 1 <= len(clients) <= 8 or len(set(clients)) != len(clients) or base in clients:
        raise ValueError("Use 1-8 distinct CLIENT IPv4 addresses, excluding BASE")
    return {"grants": [{"src": [base + "/32"],
                        "dst": [client + "/32" for client in clients],
                        "ip": [f"udp:{port}"]}]}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True)
    parser.add_argument("--client", action="append", required=True)
    parser.add_argument("--port", default="45100")
    args = parser.parse_args()
    try:
        policy = generate(args.base, args.client, args.port)
    except (ValueError, argparse.ArgumentTypeError) as error:
        parser.error(str(error))
    print(json.dumps(policy, indent=2))

if __name__ == "__main__":
    main()
