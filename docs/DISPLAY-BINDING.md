# Authenticated display binding (Windows unified preview)

Opt in on both Windows endpoints:

    intralink client-desktop --controller base --bind CLIENT_PRIVATE_IPV4:45100 --input-port 45101 --entry-portal full --bound-display
    intralink control-desktop --choose --input-port 45101 --bound-display

The saved screen route, existing signed pairing and separate CLIENT local permissions still apply. The CLIENT must separately approve SCREEN and INPUT to use both. The BASE starts each lane independently, then requires ARM INPUT. No automatic input activation. Screen-only and input-only work with the selected bound version as well; no matching claim is made unless both sessions are live. Old commands/protocols remain explicit alternatives without the flag, with the former manual monitor review. There is no automatic downgrade.

## Wire and local authority

- Distinct ALPNs: intralink/view/13-bound and intralink/input/3-bound. v13 uses the exact existing v12 bounded software codec/resource negotiation, then one fixed display-binding exchange before issuing any capture demand; its ordered adaptive frame and receipt format is unchanged. input/3 uses distinct ILKVM3/ILKVMOK3 handshake (8 bytes each), existing approved duration, then the binding, before any input record can reach the sink. Existing v8/v10/v11/v12, input/1 and input/2 wire paths are preserved. Isolated loopback-only H.264 v9 remains isolated.
- Canonical 44 bytes: 32-byte random public approval nonce, big-endian u32 local monitor ID, and the existing canonical eight-byte Display record (four big-endian u16 fields width/height/scale/rotation). Reject zero nonce, wrong length or invalid geometry. The receiver echoes the exact canonical record; the host validates the echo before capture/delivery. Metadata is sent only after pinned peer and exact ALPN validation. Both channels use the same approved peer identity; no secret or new grant in the record.
- The combined CLIENT derives one fresh random public group identifier from an ephemeral generated key after the owner completes local approval, and retains it in memory for that approval only. No storage, discovery advertisement, reuse across dashboard approvals, remote-requested monitor selection or persistent grant. Both explicitly approved lanes receive the same locally checked primary display descriptor; production checks its ID, geometry and the existing native capture identity. Single primary monitor restriction and existing health checks remain.
- BASE stores the binding from successfully decoded video on its session-local worker and the input binding on its current pinned input worker. For direct image control require both live, exact equal nonempty bindings, current painted content mapping and receive health. No manual override in bound mode (including direct Verify handler). The region retains the input binding so a changed target invalidates arming/active control. Guard the existing Activate and initial Move ACKs with the live binding and neutral focused pointer. The toolbar indicates AUTH MATCHED or BINDING REQUIRED. Geometry changes, loss of focus/source, stale image, disconnect, stop, or changed region disarm; the other independent lane remains available subject to its own authorization. Input-only pad can be explicitly armed after stopping screen. No cross-session transfer of approval.
- Binding is an authenticated assertion by the pinned host, not hardware attestation or a cryptographic proof against a malicious/compromised host. It prevents accidental session/monitor mismatches in the trusted implementation; it cannot prove physical pixels or prevent an authorized peer from lying. No global hook, new native authority, GPU requirement or increased wire credit.

## Qualification

Core fixed format/matching tests, actual pinned QUIC tests (same approval, different nonce and different monitor, incorrect input echo, old ALPN rejection), native BASE worker both stop orders and mismatch rejection with generated frames/memory input, native CLIENT fixture using both old and new channels and both stop orders. Native fixture does not capture a physical screen or inject keys/buttons; actual cross-device cursor/display acceptance, performance, hotplug and further platform adapters remain open. See benchmarks/kvm-bound-display-20261128.txt.

## Negative and geometry qualification extension

The v13/input/3 integration suite rejects wrong and truncated echo/binding records, malformed receiver bindings, unapproved identities, and cross-version ALPNs in both directions. In the Windows combined viewer the decoder publishes a geometry epoch; input may only target a painted region carrying that current epoch. Changing the epoch invalidates a pending or active region, even if dimensions later return to their original values. This is a local mapping guard, not hardware attestation.

## Linux X11 input-only extension

The opt-in X11 build supports `input host --bound-display` and `input workspace --device NAME --bound-display` using the same existing input/3 ALPN and canonical binding. The local owner reviews an actual RandR output snapshot and exact one-to-one native pixel coordinate mapping. 100% is the verified native root-to-mode ratio, not toolkit DPI/scale. Nonidentity transform, panning, reflection, ambiguous/multiple active outputs or changed observations fail closed. Linux host nonce is fresh for the input-only approval, not shared with a video lane. Never infer a video match from this assertion. Legacy input/1 remains explicit. See [INPUT-SHARING.md](INPUT-SHARING.md) for commands, scope and tests.

### Linux combined CLIENT extension

With both Linux desktop and X11 input features, `client-desktop --bound-display`
now shares one fresh locally approved native-pixel RandR assertion across
independent v13 screen and input/3 lanes. Native root capture validates the
same observation and actual visual format; the native panel grants each lane
separately and is stop-only after review. Standalone Linux input/3 remains
input-only; it cannot be combined with unrelated video by matching dimensions.
See [UNIFIED-CLIENT.md](UNIFIED-CLIENT.md).

## Explicit direct v14 screen variant

The opt-in parallel JPEG screen transport retains the v13 exact display
binding exchange and input/3 assertion, but advertises a distinct v14
ALPN and verifies a second persistent stream against the same binding.
No new grant, relay fallback or change to input matching. Both peers
must explicitly select the bound JPEG profile on private IPv4 LAN.
See [PARALLEL-MEDIA.md](PARALLEL-MEDIA.md).
