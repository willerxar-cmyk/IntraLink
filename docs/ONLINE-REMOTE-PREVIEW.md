# Explicit online combined Windows preview

This is an opt-in single-CLIENT remote viewing and input path, not a new pairing protocol, discovery service, unattended-access mode or public release.

The transport uses one explicit HTTPS relay origin and a single relay registration per local identity. The separate v13 screen and input/3 lanes remain independently approved and cancellable; the existing pinned QUIC identity and exact display binding are mandatory. No direct IP sockets, address lookup, silent alternate relay or LAN fallback are enabled in this mode. The relay operator can see connection metadata and public endpoint identity; the QUIC peer authentication and payload encryption are end-to-end. Select a relay you trust. Availability and service limits are external dependencies. No automatic relay is selected.

## Operator workflow

Use the exact same verified candidate on both machines. Pair with the existing signed invitation exchange; verify both complete public identities independently. The saved private screen route remains in the enrollment record for direct mode. For online mode it is not dialed.

On CLIENT:
```text
intralink client-desktop --controller base --bound-display --online-relay https://RELAY_ORIGIN
```

On BASE:
```text
intralink control-desktop --device client --bound-display --online-relay https://RELAY_ORIGIN
```

Replace the placeholder with the same explicit relay on each side. Use local interactive terminals and local vault passwords; neither password nor local consent is supplied through remote automation. CLIENT reviews and independently approves SCREEN and INPUT. BASE reviews the relay/peer and starts SAFE. Click the approved capabilities separately, verify the display binding, then ARM input. F12 releases; Escape closes. Stop on either machine. Start a fresh approval for a new one-shot session. LAN flags and online flags are mutually exclusive; online multi-CLIENT selection and cross-platform online UI are not yet enabled.

## Physical qualification boundary

2026-11-28: real two-Windows relay transport succeeded using ephemeral generated identities, 60 generated Full HD frames, exact pixel comparison and an ordered memory input sink. Direct private UDP across the current two distinct subnets timed out on both endpoints. This is not proof of same-subnet LAN reachability or actual personal desktop/input acceptance. Owned WGC test windows were captured independently on both devices. No firewall changes, port forwarding, background access, saved grant creation or real desktop input occurred. Full native screen + input online acceptance requires the explicit interactive workflow above. See the benchmark for results, and continue with positive same-subnet LAN and native two-device testing.
