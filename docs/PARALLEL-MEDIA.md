# Bound parallel JPEG media (v14 direct-LAN preview)

## Explicit selection

The combined Windows and X11 CLIENT/BASE commands support an opt-in
screen transport. Both endpoints must choose `--bound-display
--parallel-media --codec jpeg` on the existing independently approved
private IPv4 screen/input routes. Guided pairing continues to choose v13
and Compact by default. No automatic downgrade, codec change or route
switch occurs. The native input/3 transport is unchanged.

Use previously paired, independently verified aliases and actual assigned
private addresses. Example only (replace placeholders):

```text
intralink client-desktop --controller BASE --bind <private-ipv4:screen-port> --input-port <input-port> --bound-display --parallel-media --codec jpeg
intralink control-desktop --device CLIENT --input-port <input-port> --bound-display --parallel-media --codec jpeg
```

Each CLIENT still reviews SCREEN and INPUT independently in the visible
local dashboard. No capture until approved identity, negotiated profile
and exact display binding are confirmed. BASE starts SAFE; explicit local
input arm, matching current binding/geometry, stop and lease checks still
apply. No Android, relay, Tailnet/native rendezvous, public address, or
new permission. The direct API also rejects non-private/non-loopback
IPv4 candidates and zero destination ports. Loopback is for local tests;
the combined CLIENT production path requires a nonzero private LAN bind.

## Protocol

ALPN `intralink/view/14-bound-streams`; no old ALPN advertised by its
listener. Reuse the v12 bounded JPEG negotiation and v13 exact display
binding confirmation on the authenticated bidirectional control stream.
After the confirmed binding, the host opens one persistent QUIC
unidirectional stream on that same authenticated connection. Its
setup is exactly the eight ASCII bytes ILVIEW14 and the complete
44-byte canonical display binding. The viewer verifies both before
consuming records. There is no extra per-frame admission/echo.

The primary bidirectional stream carries existing ordered 4-byte record
headers and 2-byte height on changed frames. Each changed JPEG payload
(length 2..2 MiB inclusive; JPEG tag and complete compressed content
validated by the decoder) is split at ceil(length / 2). Primary carries
the first extent. Secondary carries a 12-byte big-endian header:
u32 logical sequence, u32 offset, u32 remaining length, then exactly
the canonical remaining bytes. Both halves are transferred concurrently
into disjoint slices of one bounded receiver allocation. There is no
second full payload allocation or unbounded reassembly queue.
Record sequence includes repeat/no-update controls, which never consume
secondary bytes. The same owner uses the existing eight-record credit
window, approved FPS and duration limits, ordered ACKs and adaptive
JPEG quality/geometry policy. Geometry changes still require complete
keyframes and the existing 16 changed-frame boundary. Codec never
changes in-session; there is no delta base or extra epoch wire in v14.

For v14 the production workspace decode job also carries one local
single-use completion signal: network ACK awaits the successful decode
and validated presentation surface/mapping, not just queue admission.
Legacy receipt semantics stay unchanged. ACK does not certify physical
presentation or input authority. Decode failure invalidates the live
surface, preserves already-held immutable snapshots, withholds ACK and
ends the lane. The existing cancellation branch and decoder join remain.
The primary/secondary End requires both exact FINs and no trailing data.
Malformed setup, sequence, extent, JPEG, truncated lane, timeout,
invalid receipt or primary/secondary failure closes the session. No
repair or silent single-stream fallback. QUIC reliable retransmission
is still per stream. A native call or decode already executing is not
guaranteed preemptible; stopping one capability never grants another.

## Scope and gates

This is the first actual product adapter, not a promotion of the
two-connection adaptive v5 laboratory. It uses one connection and one
congestion controller, fixed canonical half split, and existing
adaptive media resolution/quality. It neither aggregates independent
NICs nor implements v5 path scoring or selective cross-lane repair.
Unlike v5, there is no per-record manifest echo; v13 already has no
per-frame echo, so do not claim an RTT reduction relative to v13.

Tests: canonical odd/max extents; real pinned QUIC ordering, repeat and
no-update; invalid identity, secondary binding/sequence/offset/length,
truncation, trailing bytes, wrong codec, invalid route and exact ALPN;
production Encoder/Decoder JPEG at 1080/720/1080; actual workspace
decoder receipt fence and malformed-JPEG invalidation; CLI rejects
missing binding, Compact, routed transport and unattended review.
Native combined-client fixtures test independent stop orders with
generated Windows frames and isolated Xvfb root capture.
See the current qualification report for executed results and limitations.
Before promotion: comparative v13/v14 end-to-end metrics, physical
authorized 1080p60 capture and presentation, contention/backpressure,
runtime lane repair, authenticated profile epochs and multi-device
qualification. Do not present generated data or isolated Xvfb tests
as physical KVM or WAN acceptance.
