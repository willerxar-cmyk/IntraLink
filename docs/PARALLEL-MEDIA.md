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

## Strict stream ownership and comparable measurements

The initial v14 receiver accepts exactly the one session-bound secondary
stream. After setup, both peers concurrently guard against extra incoming
bidirectional or unidirectional streams. A newly accepted unexpected stream
is a protocol violation and closes that screen connection; it is not another
credit or capability. Existing IO and End handling remain responsible for
ordinary connection close. Tests open real extra QUIC streams on each peer,
check terminal errors, verify a held host capture demand is canceled and
verify no frame is published in the receiver-side fault cases.

The ignored resource-monitor desktop test
`bound_jpeg_v13_v14_comparison` uses the real Encoder, Decoder,
PresentationSurface and v13/v14 transport APIs. It pre-encodes four distinct
1080p JPEGs for each generated visual/dense workload, verifies exact payload
identity and reference decoded samples, holds one previous snapshot during
each full replacement, uses identical decode-before-ACK semantics and a
recycled payload buffer for both variants. Six alternating runs per workload
(180 records, 60 FPS ceiling, quality 75) report complete-second counts,
logical bytes, local monotonic issue-to-payload and issue-to-surface
percentiles, decode/surface and cadence percentiles, sampled process RSS and
accumulated process CPU time. No native capture, input, GPU, WAN, physical
presentation or cross-host one-way latency is measured. Fixture pre-encoding
is outside the timed runs. Unlike the actual v13 workspace queue-acceptance
ACK, this diagnostic waits for actual decode on both versions to control
that variable. Resource sampling itself adds a small common overhead.

A complete keyframe may replace a shared same-geometry canvas without
cloning obsolete pixels; already-held snapshots stay immutable. Delta
updates still require the existing copy-on-write reference. This does
not remove the new canvas allocation when a snapshot is held. See
WORKSPACE.md and the qualification report.

## Optional local host pacing and reduced send window

On both Windows and Linux CLIENTs, `--media-window N` (1..8) requires
`--parallel-media --bound-display --codec jpeg`. The default is eight,
unchanged. The local sender may restrict its application receipt window
but the negotiated wire ceiling is still eight. This counts changed
frames, Repeat and NoUpdate records identically. Before issuing a new
capture demand it drains ordered receipts and waits when the selected
limit is reached. Invalid/duplicate/skipped ACKs remain terminal. End
still drains all outstanding records. No frame discard or speculative
ACK, no protocol/ALPN change or increased authority. With the maximum
2 MiB per changed record, window 2 bounds the logical outstanding
media payload at 4 MiB rather than 16 MiB, excluding the active codec,
presentation surfaces, QUIC, OS and other local buffers.

A deliberately reduced window must not masquerade as congestion.
For a local limit below eight, foreground empty-window observations
without credit wait are Low; other observations are Neutral.
Background is always Neutral. This prevents a deliberately small
queue from training a quality/resolution decrease solely due to its
ceiling. Encode pressure may still drive the existing adaptation.
This conservative policy does not measure actual congestion or RTT.

On Windows CLIENT builds with wgc-preview, `--precise-pacing` also
requires the explicit v14 profile. It reuses the existing private
DeadlineTimer worker after local approval, not a global timer request,
busy-spin, GPU dependency or silent fallback. The transport still
checks the negotiated FPS interval against its monotonic deadline.
One bounded request and one response, short absolute wait slices,
cancellation and joined close. Input/3 stays independent; the screen
timer is not an input permission. Linux CLIENT does not expose this
flag. Native timer startup/wait failure is terminal for the selected
screen lane.

Examples (previously paired approved aliases, actual private LAN):

```text
intralink client-desktop --controller BASE --bind <private-ip:screen-port> --input-port <input-port> --bound-display --parallel-media --codec jpeg --media-window 2 --precise-pacing
intralink control-desktop --device CLIENT --input-port <input-port> --bound-display --parallel-media --codec jpeg
```

Remove the precise flag on Linux. The BASE needs no extra flag, because
these controls are local to the CLIENT. Both remain opt-in. Guided
v13/Compact defaults and existing routed/legacy protocols unchanged.

The Release local-policy diagnostic compares v13/v14 with equal
decode-before-ACK semantics and fixed generated JPEG content, varying
only pacing and the local cap. Windows includes the private native
timer; Linux compares v14 window 8 versus 2 with Tokio. It reports
peak local issued-minus-validated frame count at demand issuance,
not the QUIC wire credit or a GPU measurement. See qualification
report. No physical LAN performance or recovery protocol claim.

## Bilateral generated JPEG LAN diagnostic

The ignored Release test bound_jpeg_bilateral_lan_comparison under
resource-monitor uses independently pinned ephemeral endpoint IDs,
one explicitly assigned private IPv4 on each machine, two nonprivileged
host UDP ports (base and base+1) and no relay/discovery. No saved identity,
vault, permission, capture, input or native presentation is accessed.
Host generates four visual and four dense 1920x1080 JPEG frames using
the real Encoder; exact local decoded references are recorded in its
public fixture card. Viewer verifies the pinned identity, explicit ALPN,
binding, sequence, profile, payload length and diagnostic fingerprint
on first use, exact bytes on repeated phases, decoded reference samples,
generated color markers and retained immutable snapshots before ACK.
The noncryptographic FNV-1a fingerprint is only a fixture verification
aid; QUIC pinning/authentication protects the wire.

Both machines explicitly select the same pacing policy; a Windows
WGC host may use the real private precise timer for both v13 and v14
diagnostic cases. Linux uses standard pacing. Two alternating repetitions
per workload of v13 window8 and v14 window8/4/2/1, sixty changed
records per case, 1080p, quality75, FPS60 ceiling, sixty-second approved
profile. Host holds separate v13/v14 listeners at the two chosen ports. Both
roles use distinct ephemeral identities and endpoints for the two ALPNs
to isolate learned route caches; the public card lists both in protocol
order (v13, v14). The first same-identity trial failed on protocol switch;
no silent downgrade is permitted.
The operator transfers only the public ready.json card to the opposite
fresh scratch directory as peer.json; no identity key is exported.
See BUILD-VALIDATION.md for the exact procedure and limitations.

## Optional host observation and measured decoding

The existing direct bound media APIs remain unchanged. The explicit
observed host variant adds bounded local metrics for the actual ordered
ACK/credit ledger, capture/transfer and selected-path QUIC estimates.
The LAN diagnostic selects this variant and profiles the actual decoder
before the existing ACK fence. No transport wire, ALPN, consent, profile
or retry change. See TELEMETRY.md for exact measurement definitions.
Do not infer physical presentation time from ACK or QUIC RTT. Neither
lower credit cap nor parallel streams is promoted automatically.

## Opt-in adaptive local credit admission

The direct bound v14 JPEG CLIENT accepts --adaptive-media-window.
Use it with --parallel-media --bound-display --codec jpeg, optionally
--media-window N (approved ceiling 2..8). The same local review displays
the adaptive choice and maximum. Linux and Windows support it;
Windows can also select --precise-pacing. A ceiling of one is invalid
for adaptation. BASE, guided defaults, v13, routed sessions and fixed
windows remain unchanged. The existing v14 wire has no new fields or
capability. The public preview BoundHostPolicy now has an explicit
adaptive boolean; callers selecting the original observed fixed policy
set it to false.

The single ordered receipt ledger retains the immutable approved
ceiling. The adaptive controller adds a stricter admission gate, not
another receipt authority. Start at two; reserve the full maximum
record extent before issuing a capture. The logical pending payload
ceiling is min(approved,4) * MAX_FRAME_BYTES, up to 8 MiB. It excludes
codec, QUIC, snapshots, OS and other session memory. On reduction,
existing records are retained and drained normally; never drop a frame,
rewrite the ledger, skip a receipt, exceed the approved maximum or
start a new capture while either local limit is exhausted.

The experimental heuristic uses sixteen valid foreground changed-record
ACK observations per epoch, two consecutive qualifying epochs for a
one-credit adjustment, and discards old-window observations after a
change. No growth unless at least four waits were record-limited (not
byte-limited), with at least two frame periods of blocked time per
epoch. The p90 of ACK age from first write minus contemporaneously
sampled direct QUIC RTT is a local heuristic, not measured queue delay.
Growth requires p90 excess <= two configured periods and no RTT
inflation. Reduction requires sustained p90 excess > max(four periods,
RTT + two periods) or RTT inflation above min RTT + max(min RTT/2,
one period). Missing direct-path estimate/invalid timing clears
confidence. Path change or loss of valid RTT, and background receipts,
return to two. Controls do not train growth. The minimum is two even
under high latency. Adaptation freezes at final receipt drain. No
peer timestamp, dynamic profile change, congestion authority or
quality-pressure signal derived from intentional window throttling.
The existing independent encode pressure policy remains.

These thresholds are conservative experimental defaults for this
opt-in local mode, not a general network model. Validate before any
promotion. A short session can stay at two with zero adjustments;
this is expected if there is no sufficient growth evidence.

## Ordered mixed-codec comparative diagnostic

The ignored Release diagnostics bound_temporal_codec_lan_comparison
and bound_temporal_codec_loopback_comparison exercise the actual bound
v13 JPEG, Tiles and Compact profiles, and v14 JPEG. All use the same
1080p60 ceiling, quality75, fixed eight-record window and same host
pacing within a direction. Three generated workloads: static document,
small moving overlay on that document, and dense full-scene variation
with an invariant central marker. Each mode uses its own real stateful
Encoder for a complete 60-record plan. Never repeat a delta independently
of its preceding ordered state. Two reversed repetitions per workload,
24 cases and 1440 records per direction. Encoder/decode preparation is
measured separately from preencoded transport. Static repeats are paced
by the actual idle CapturePacer; record cadence is not changed FPS.

The per-plan dictionary deduplicates identical payload/reference pairs;
the ordered plan is bounded to 60 records and at most 128 MiB unique
payloads. A public card includes lengths, tags and full decoded canvas
fingerprints plus the exact ordered reference indices; each card is
bounded to 128 KiB. These noncryptographic hashes only check generated
fixture integrity; pinned ephemeral QUIC identities authenticate peers.
All changed frames check sequence, config, binding, payload length/tag,
first payload fingerprint, repeated byte identity, full decoded canvas
fingerprint, and retained snapshot samples before ACK. Actual decoder
and surface update paths distinguish keyframes and ordered deltas.
The repeat observer records a diagnostic mismatch and fails before the
next changed ACK or at End; the transport itself rejects illegal
repeat records. The observer does not grant new permission.

No personal native capture or input. Two independent ephemeral
identities per ALPN on each role. Physical LAN requires the same
explicit private routes and paired out-of-band public cards as the
earlier JPEG diagnostic. Loopback is separate; both roles share one
process (CPU/RSS overlap), with no physical network claim. Do not
interpret the preencoded comparison as an end-to-end capture pipeline.
