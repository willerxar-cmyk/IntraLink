# Local workspace performance observations

The Controller owns one `SessionCounters` and `RateSampler` per connected slot. Counters use relaxed atomic operations to avoid synchronization on the media hot path; samples are observational, not transactional. The UI samples roughly once per second using the actual monotonic elapsed time. Each session starts with fresh counters. Nothing is sent to a telemetry server or written to the session journal.

| Value | Measurement |
|---|---|
| RX FPS | Complete changed media records received, excluding repeat records |
| DEC FPS | Changed records successfully applied to the decoder canvas |
| VIEW FPS | Distinct new sequences successfully submitted to the native foreground window |
| Payload Mbps | Changed media payload bytes times eight divided by elapsed seconds and 1,000,000 |
| Mean decode/present milliseconds | Local stage timing estimates available in the sampler; decode includes surface update, present is the successful window submission call |

The displayed `VIEW` metric is not a measurement of physical display scanout. A background or static device can legitimately show zero new presented frames while its authorized connection remains open. A static screen can have zero changed-frame RX as well. Protocol overhead, ACKs, repeat records and retransmissions are excluded from payload Mbps. Rates at different stages can cross at sampling boundaries; do not interpret a difference as lost network frames. Mean stage timing estimates can be affected by independently sampled counters. No claim of network latency, motion-to-photon latency or achieved 60 FPS is inferred from these observations.

The window title reports the selected device's latest sample when windowed. The Tab overview reserves a small footer for each slot's metrics. Its ON/OFF control describes local activation, not proof of an established socket. The overview uses the same bounded 960x540 canvas as before, keeps a thumbnail only for the current slot lifetime and skips resampling an already displayed sequence. A busy decoder retains the last complete thumbnail; an invalidated surface, closed session, slot reuse or overview exit clears it. No new full-size frame cache or network stream is added.

## Acceptance gates

On a Windows or Linux machine with real approved hosts, run the workspace with a continuous-motion desktop workload and test one, three and eight active slots. Compare RX, DEC and VIEW over long stable intervals, check CPU/GPU and RSS, and confirm background devices recover immediately on selection. Record network traffic independently and measure end-to-end latency with a controlled visual event. Repeat with static content and both adaptive and all-live mode. Verify that unchanged frames do not inflate the rates, and confirm disconnect/reconnect never shows another session's thumbnail. Test fullscreen, DPI changes and native window recreation. These gates are not satisfied by the standalone unit tests.

## Experimental striped wire path observations

The lan-fixture v2 samples Iroh connection paths at startup, batch
boundaries, retirement and End, retaining at most eight observations per
connection. STRIPE_PATH reports local slots, direct/selected/available,
RTT in microseconds, smoothed successive RTT variation (not measured
packet jitter), cwnd bytes, optional bandwidth estimate and QUIC sent/
lost packet/byte deltas. Counter resets and sample gaps are counted;
unavailable retired paths remain identifiable. No addresses or endpoint
identities in these reports. QUIC counters can include retransmissions
and transport overhead; they are not app-level goodput, end-to-end
latency or distinct NIC proof. STRIPE_PATH_SCOPE reports coverage and
retirement. STRIPE_PASS reports exact logical encoded payload bytes,
peak ordered-window records/payload, repaired bytes and codec records.
window_repair_us covers the host repair write phase or viewer request
through received repair fragments; excludes preceding failure-detection
wait, and is not network RTT or motion-to-photon latency. The high-water
payload measure is not RSS or allocated capacity. No automatic route
selection, telemetry upload or production UI changes. Benchmark and
measure continuous time-normalized deltas before adaptive policy.

## Adaptive allocation fixture observations (v3)

STRIPE_ADAPTIVE reports initial logical bytes assigned to primary and
secondary, active batch counts at each share and actual share changes.
The sender and receiver reconcile those assignments; repaired bytes are
reported separately. These counts are not wire bytes, goodput or NIC
aggregation. STRIPE_ADAPTIVE_CONFIDENCE is sender-only and counts valid
and uncertain completed active batches, decisions and confidence
fallbacks. Retired batches and batches with a failed lane do not train
the policy. Receiver-observed lane completion timing includes queue
and scheduling delay; RTT variation is not measured packet jitter.
All scoring is bounded to the currently authenticated connections and
does not authorize or migrate any path. No IP/identity is logged.

## Continuous credit fixture observations (v4)

STRIPE_SLIDING reports refills while earlier records are pending,
reused encoded payload buffers (capacity sufficient), later worker
results observed before the ordered head, peak owned payload capacity,
primary/secondary record stream counts, and local admission-start to
ordered ACK p50/p95/max in microseconds. A receiver measures through
its ACK write; the sender through validated ACK receipt. These intervals
can include source generation, admission waits, scheduling, validation,
repair and backpressure; they are not RTT or motion-to-photon latency.
The inherited STRIPE_PASS data_streams value describes logical lanes;
STRIPE_SLIDING counts actual per-record streams opened/accepted.
Capacity excludes QUIC buffers, source/decode pixels and allocator
overhead. Per-path observations are sampled on ordered completion and
retirement. No overlapping counter intervals train an adaptive policy.

## Continuous adaptive fixture observations (v5)

STRIPE_CONTINUOUS_ADAPTIVE reports per-share record counts, actual
share changes and reconciled initial logical assigned bytes, not
wire bytes or physical interface aggregation. STRIPE_CONTINUOUS_CONFIDENCE
is sender-only: valid/uncertain nonoverlapping path intervals,
policy decisions and confidence fallbacks. Four matching healthy
ordered completions are needed per sample. A share-change warmup
discards earlier assignments and refreshes the baseline. An end-of-run
decision may not affect a subsequent admission. The summed
receiver lane durations represent service cost, not additive wall
time, RTT or link throughput. QUIC sent/lost counters can include
traffic from adjacent in-flight records and are separately validated,
not attributed to specific ACKs. STRIPE_SLIDING adds nearest-rank
p99 local admission-to-ACK intervals alongside p50/p95/max.
No IP addresses or identities are logged in these metrics.

## Parallel lane admission and desktop pressure

STRIPE_ADMISSION reports a local nearest-rank distribution (sample
count, p50/p95/p99/max in microseconds) for the existing v4/v5
manifest/echo and stream-binding operation. The host interval excludes
source generation; the viewer interval includes waiting for the
manifest. Neither interval is a physical RTT, motion-to-photon delay
or proof of a distinct route. The adaptive lane timing wire and
nonoverlapping path sampler are unchanged. Existing desktop receipt
pressure remains a local application-backlog hint; an observed full
window preserves foreground congestion evidence across a wait, but
the newest valid background priority makes pressure neutral. No
telemetry is uploaded or contains private peer identifiers.

## v14 bound parallel JPEG

Existing RX/DEC/VIEW and logical media payload bytes remain distinct.
The v14 12-byte secondary header and setup are not included in payload
statistics. Changed-record ACK follows the workspace decoder and
surface acceptance, not physical presentation. There is no second
independent QUIC path metric or v5 service-cost sample; both streams
use the same authenticated connection. Measure v13/v14 separately
because ACK semantics differ. No inferred 1080p60 or network RTT.

## Controlled v13/v14 JPEG comparison

The explicit Release comparison in codec_bound_benchmark.rs uses 180
pre-encoded 1080p JPEG records per run, four fixture phases, identical
decode-before-ACK and one held immutable snapshot; 60 FPS is a ceiling,
not a performance assertion. Report local issue-to-payload, decode/surface,
issue-to-surface and cadence p50/p95/p99/max in microseconds. Count
complete seconds from the first completed surface; discard the partial
tail, retain all zero-count complete seconds. Process CPU milliseconds
are accumulated user/system CPU across the local process; resident bytes
are sampled every 16 records plus endpoints, not OS high-water mark.
No GPU sampling, native presentation or network-only latency measurement.
The two stream variants share the same payload and processing policy
within each workload on a platform; compare repeated runs, not a single
number. The actual legacy v13 workspace acknowledges queue acceptance,
so the diagnostic intentionally does not compare that behavioral difference.

## Bound JPEG local policy diagnostic

BOUND_JPEG_RESULT now includes pacing=tokio/precise, window=1..8,
and pending_peak (issued changed demands minus completely validated
surfaces, sampled at each issue). It is a local diagnostic bound on
pending changed frames, not the number of packets, actual receipt
window high-water mark, frame age across machines or network RTT.
The comparison pre-encodes four fixed JPEGs per workload, retains
the same 180 records, profile, credit/ACK checks and decoded sample
validation. Windows compares v13 and v14 standard/precise at window
8 and v14 precise at window 2. Linux compares v14 standard at 8/2.
Three runs per setting, reversed middle order. Same timing arrays
and process CPU/RSS samples as the prior controlled comparison.

## Physical private LAN generated-media fixture metrics

BOUND_LAN_RESULT separates host and viewer local clocks. Host
local_timing_us reports demand-issue interval p50/p95/p99/max, not
network RTT; viewer reports local decode/surface time. FPS and MiB/s
in this record include the session wall interval, including setup/End.
BOUND_LAN_ACTIVE_FPS is computed first-to-last validated viewer surface;
complete_seconds excludes the partial tail. CPU and RSS are process
samples (not exact peak); both OS may encode different bytes for the
same generated content. Each direction therefore uses the host's exact
fixture references and compares equal payloads within that direction.
No cross-host subtraction, one-way latency, packet loss or GPU claim.
Transport byte counters and all changed records must reconcile before
claiming a complete scenario.

## Observed direct bound host sessions (v13/v14)

The optional local APIs serve_bound_view_observed and
serve_bound_view_observed_with_waiter return the original Stats plus a
HostMediaTelemetry only after successful End and ordered receipt drain.
BoundHostPolicy selects the existing binding, wire variant and local
cap. v13 retains cap 8; v14 retains its existing private IPv4 JPEG
constraints. No new wire fields, peer authority, routes or quality policy.
Ordinary serving APIs do not collect timings or sample paths.

A receipt receives a local monotonic timestamp immediately after the
four-byte application ACK has been read, before queueing. The existing
credit ledger validates its ordered sequence before the corresponding
observation is consumed. A pending queue contains at most the existing
eight record slots; tracks logical payload bytes, including zero bytes
for Repeat/NoUpdate. Metrics:

- capture_wait: from demand issue to local source response.
- write: local record write duration, including any QUIC backpressure.
- issue_to_ack_read: demand issue to completed ACK read on the host.
- write_start_to_ack_read: local first write to completed ACK read.
- ack_queue: application ACK read to ordered local consumption.
- credit_wait: local wait when the approved receipt window was full.
- quic_rtt: selected direct IP path's QUIC RTT estimate sampled after
  binding, every eight records, and before End.
- selected-path QUIC sent/lost packet and byte counter deltas: only
  across contiguous samples of the same unambiguous direct path.
  Gaps, changes and resets are reported separately. These are transport
  counters, not application loss or independent link-capacity tests.

Each timing summary retains up to the latest 512 observations for
nearest-rank p50/p95/p99, and reports lifetime count, total and maximum.
No unbounded sample log, no addresses or image data. Missing/causally
impossible timing samples are counted rather than fabricated. ACK read
is not packet arrival or physical presentation; v13 normal product ACK
still certifies consumer queue acceptance, whereas v14 workspace waits
for successful decode/publication. The controlled LAN comparison waits
for decode for both. No cross-host clock subtraction.

The generated LAN diagnostic prints BOUND_LAN_HOST_TELEMETRY and
BOUND_LAN_DECODE_STAGES beside each case. Decoder stage times are local
microseconds: header (full-image preflight), inspect (checked restart
plan), reconstruct (compressed strip preparation), scratch (RGB extent
resize), decode (actual bounded decode including worker join in split
mode), pack (u32 output resize/conversion). Report split_records.
A zero field can mean a skipped stage or sub-microsecond operation;
full-header zero in recognized split mode is expected. These are not
GPU or native rendering times. Preserve raw logs and compare repeated
same-direction cases.

## Adaptive local credit summary

The observed bound host API returns an optional AdaptiveCreditSummary
for adaptive sessions: immutable approved cap, initial/final/min/max
limits, logical byte ceiling, increase/decrease counts, path and
background reset observations, valid training samples and completed
epochs. Fixed sessions return None. Counts are local, bounded memory,
and finalized before End drain can train the policy. The host
records only validated ordered receipts. Path change and missing RTT
reset confidence; selected-path estimates are distinct from ACK age.
The adaptive policy uses an additional byte reservation gate; waiting
for bytes alone never trains record-window growth.

The bilateral generated JPEG diagnostic supports
INTRALINK_LAN_ADAPTIVE_COMPARISON=1 on both peers. The public card
validates this selection. This replaces the old 60-record matrix
with fixed8, fixed2, adaptive max8, all v14, 180 changed records per
case, two workloads and two reversed repetitions, 12 cases and 2160
records per direction. BOUND_LAN_ADAPTIVE reports the controller summary
only for adaptive trials; BOUND_LAN_RESULT includes adaptive=true/false.
Existing per-case host and viewer telemetry, byte/sequence validation,
CPU/RSS and complete-second reporting remain. Compare same direction,
workload and pacing; no native capture/presentation or claim about
general Internet performance. Both sides must use matching fresh cards.

## Ordered codec comparison metrics

CODEC_PLAN reports counts of JPEG, tile, lossless keyframe and repeat
records, logical payload bytes, deduplicated dictionary storage,
production encode and changed-decode p50/p95/p99/max, exact source
record count, maximum per-record RGB MAE and aggregate source PSNR.
The source is deterministic and generated. Full decoded fingerprints
validate the expected ordered codec reconstruction, not identity of
lossy JPEG to the source. Exact lossless chains must have zero source
error. JPEG and tile-after-JPEG chains report their measured error.

CODEC_LAN_HOST/VIEWER labels include scope, mode, protocol, workload
and trial. Host uses existing observed receipt/RTT/peak/packet counters.
Viewer reports total record rate (including repeats), changed-frame
rate and active record cadence, complete seconds of both counts,
local decode times, CPU and sampled RSS. Hash and fixture verification
are additional diagnostic work outside the local decoder timing and
before ACK; measurements are not native presentation. For loopback,
process CPU/RSS overlap and host and viewer run within one runtime.
For physical LAN do not subtract clocks across machines.
