# IntraLink engineering handoff — 2026-11-26

## 2026-11-29 - Full-keyframe ownership, strict v14 stream guard and comparative metrics

Functional revision 3d157742d9f5e12ad4b660c4d269a9cfdbe6c214. Complete same-geometry keyframes now replace a shared canvas without copying obsolete pixels, preserve old snapshots and delta COW; unique allocation reused and decode failure invalidates live surface. Independent third Windows Rust 1.95 surface-only comparison 569.672 -> 427.174 ms median for 120 1080p replacements, obsolete pixels 995328000 bytes ->0, not end-to-end FPS. Explicit v14 extra-peer-stream guard on both peers, real adversarial QUIC regressions cancel outstanding capture and reject publication in receiver test. Legacy paths and grants unchanged.

Windows/Linux strict core/transport/app Clippy and fmt, 147 core and 151 transport tests each (Linux parallel run initially failed old v5 no-repair assertion, isolated and serial retry passed), app 194/175, v14 native client stop orders passed Windows generated media and Linux isolated Xvfb. Previous macOS CI 46316256049 job 141513706435 failed the same v5 assertion. CI timing-sensitive striped_fixture group now serial per OS, no deadline or assertion changes; next hosted CI must confirm. Seven exact source hashes matched, Cargo.lock unchanged.

Controlled Release v13/v14 generated JPEG compare 24 cases/4320 changed frames, equal decode-before-ACK semantics, no native capture/presentation. Windows visual 33.404/33.155 FPS; dense 45.524/45.918. Linux visual 56.317/56.256; dense 35.745/36.081. v14 dense p95 issue-to-surface worse on both platforms; no demonstrated superiority, preserve default v13. Windows visual ~30.8ms cadence, compare explicit existing precise waiter; Linux dense ~26.5ms decode and queue backlog. Full raw metrics, artifact hashes and failed attempts in benchmarks/desktop-bound-jpeg-comparison-20261129.txt. No new physical LAN JPEG, V15 repair/resync, WAN, Android or physical 1080p60 qualification. Next: precise pacing product integration, decode/backpressure, bilateral JPEG measurements, explicit versioned recovery and profile epochs. Read docs/SUPER_PROMPT_CONTINUIDADE_BOUND_JPEG_METRICS_20261129.md.


## 2026-11-29 - Direct bound parallel JPEG product adapter (v14)

Functional revision 0ea025018005fc66b0c6fa2d3e145395885efbce, based on 7172186955138f37be5ad4037b01da585fae3a6f. Prior CI 46313606842 passed. Integrated explicit v14 JPEG two-stream adapter in combined Windows/X11 CLIENT/BASE on pinned private IPv4, exact display binding, one connection/credit window, disjoint bounded payload slices and real workspace decode-before-ACK. Invalid JPEG invalidates surface and withholds ACK; prior held snapshots immutable. Input/3 independent. Existing v13/Compact guided default, no downgrade, repair, route selection, independent NIC aggregation, in-session codec change, WAN, Android or physical KVM claim.

Windows/Linux transport 149/149 each, app 194/175, fmt and strict Clippy both, two explicit native stop-order tests (Windows generated JPEG, X11 isolated real root capture). Initial CLI stack overflow repaired by extracting Windows ControlDesktopArgs; initial Xvfb reset fixed using existing CI -noreset invocation; corrected malformed JPEG test to check the intentional invalidation. All 21 changed Rust blobs match; lock unchanged. Both optimized product builds and version/CLI help passed; Linux ldd no missing libraries. Local build-only candidates preserved in new paths and SHA256 recorded in benchmarks/desktop-parallel-media-v14-20261129.txt. No new signed/public release. Manual X11 candidate workflow includes the v14 native gate.

Next: comparative v13/v14 actual JPEG workload and private-LAN metrics, explicit versioned recovery/resync and epoch/barrier keyframe, bounded adaptive distribution only after qualification, physical 1080p60, KVM and WAN gates. Read docs/SUPER_PROMPT_CONTINUIDADE_PARALLEL_MEDIA_V14_20261129.md.


## 2026-11-29 - Selective repair after secondary QUIC lane loss

Functional revision 550843ee88a92f937650dbf8cb9164b5de347daf, published from clean 4d55b8680464f9a91239a10d4a3babcd97ef9f72. Previous functional CI 46297273936 succeeded; current functional CI 46298639476 and prior docs CI 46297939428 in progress at observation. Linux checkout clean detached at exact functional revision. Source blob hashes matched on Windows and Linux: striped_fixture.rs 7be6866669c8367cbb07644fb7f745733f57c746, stripe_repair.rs dd11779f92ca03228c07882d0f0385ef27547e12. Cargo.lock unchanged.

Added explicit repair and repair-cutover modes to the existing feature-gated generated-record fixture only. These negotiate distinct mode tags, two pinned independently authenticated QUIC connections, active-secondary record state and sequence-specific five-byte ACK/repair receipts. The receiver reads disjoint ranges concurrently; a missing/truncated/late secondary range can request one bounded retransmission on the already authenticated primary. Entire missing range is overwritten, full generated bytes validated before a single logical ACK; sender retains original record and one credit. Secondary connection is irreversibly retired, subsequent records and End explicitly announce primary-only state. Invalid group/peer, complete malformed header, invalid receipt, corrupted complete payload, primary failure or repeated repair are terminal. Secondary budget 750 ms within 5 s record IO and 45 s session, not a production video latency target. Explicit cutover closes actual secondary connection halfway through generated transfer. Stage-labelled startup errors, 20 s first primary accept/connect, 5 s subsequent steps, endpoint STRIPE_READY marker. External LAN orchestration exchanges viewer public ID into host peer file, waits for host ready, then writes host public ID to viewer. No new route, permission, persistent identity, desktop capture, input, production ALPN, codec, dependency, or Android access. Original three fixture modes retained. Multi-record reordering, FEC, actual independent-interface aggregation, controlled packet loss, adaptive scheduling, recovery latency instrumentation and production integration remain open.

Windows PID35212 exit0 108.56s: fmt, strict transport Clippy, 7 targeted tests, 107 full regular tests (95+7+2+3, 1 ignored), optimized fixture 55.77s. Linux PID606202 exit0 131.52s: matching strict gates, 7 targeted, 107 full regular, optimized fixture 1m08s. Native Linux ldd no missing dependencies. Targeted tests include real secondary close, exact repair counts, truncated/delayed secondary recovery once, normal no-repair transfer and rejection of wrong identity/group/sequence/corruption. Counts of targeted tests overlap full suite; not additional unique tests.

Preserved exact Release generated-only fixture binaries (not desktop product candidates):
- Windows dist/striped-repair-qualification-20261129/striped_media_acceptance.exe; 10018304 bytes; SHA256 84ece3c08c747537bd0e262b61dea0aa0652ba569bad1e8699ddda3a719c8e28.
- Linux $HOME/IntraLink-candidates/striped-repair-qualification-20261129/striped_media_acceptance; 11817336 bytes; SHA256 2ddc9e95746fa4d1795dd7fca0011105ce7d2b803f84647ffc25c9020c28db59.

Windows loopback PID15084 exit0 4.72s: 6 runs, 600 x196608 bytes each, 675 MiB exact generated bytes total. Order connections / repair / repair-cutover / repair-cutover / repair / connections. Viewer goodput MiB/s 175.626/172.257/138.089/149.787/187.023/185.777 respectively. Normal repair runs report zero repair bytes; each cutover run reports 1 repaired record, 98304 repaired bytes, 300 following primary-only records and all 600 ACKs. Means of viewer goodput 180.7015 connections, 179.640 repair, 143.938 cutover. No causal throughput or video FPS claim.

Physical private LAN, Windows HOST and Linux VIEWER, exact revision binaries, 240 x196608 bytes per session:
- First attempt Windows PID34180 exit1 (25.32s), Linux PID608580 exit1 (27.62s); both endpoints bound and reported STRIPE_READY, host primary accept and viewer primary connect deadlines elapsed; no success marker. Cause not established.
- Retry on previously successful private route, Windows PID33380 exit0 (19.52s), Linux PID608633 exit0 (16.40s). Both 240 complete records / 47185920 exact bytes (45 MiB), 1 repaired record, 98304 repaired bytes, 120 subsequent primary-only records. Host transfer 4.806061s, 9.363 MiB/s; viewer 4.801820s, 9.371 MiB/s. Actual secondary QUIC connection closed at record120; selective repair succeeded and final End ACK reconciled. No physical screen, native input, WAN or distinct-interface proof. No network/firewall changes. No automatic retry of an unapproved path. Evidence benchmarks/striped-repair-20261129.txt. Previous desktop candidates retained; the feature-gated change does not alter production screen/input.

Next: validate cross-lane recovery when the primary fails and no authorized path remains (terminal), stale/duplicate/repeated repair, delayed/reordered multi-record fragments, bounded selective replay, real codec keyframe/delta dependency and recovery/resync. Keep one global credit/byte budget before expanding it. Measure per-path RTT/loss/jitter, repair latency and contention; investigate native Iroh/noq stream/path affinity with explicit independent physical routes, never silently aggregate or switch. Continue GPU readiness, guarded precise pacing, physical KVM, actual 1080p60, trusted WAN and up to eight physical clients, signing/legal review. Android unavailable. Read docs/SUPER_PROMPT_CONTINUIDADE_REPAIR_20261129.md.

## 2026-11-29 - Authenticated parallel QUIC striping laboratory

Functional revision c2b8fe311fa7aa303720e0c1c140dfd478324912, published from clean ad0ca3912aa303c0ac6f3da8c551900aa027a100. Prior CI 46295738602 and 46295398664 succeeded; new CI 46297273936 in progress at observation. Linux checkout clean detached at the exact functional revision; four source blob hashes matched Windows/Linux/published commit. Cargo.lock unchanged. Hosted opt-in fixture regression added to workspace CI.

New feature-gated lan-fixture example striped_media_acceptance and transport striped_fixture.rs. Compare single (one connection/one data stream), streams (one connection/two data streams), connections (two distinct QUIC connections/two data streams, stable IDs checked on both sides). All modes use a higher-priority reliable control stream and one logical record credit, exact locally approved mode/count/size, ephemeral pinned identities, fresh session group nonce and lane confirmation. Sender sends disjoint fragments concurrently; receiver reads directly into one bounded allocation with exact sequence/lane/total/extent checks and compares every generated byte before one ACK. End reconciles all lane EOF and final ACK. 1-1200 records, 2 MiB each, 256 MiB total, 5s IO/45s session, explicit loopback/private IPv4 only, no relay/discovery, real desktop input/capture, persistent grants or product ALPN. Negative tests reject wrong group, peer, sequence, truncation and corrupted generated bytes without any committed record or ACK. A lost lane aborts; cross-path repair/FEC, true packet-loss/reordering emulation, actual multi-interface path aggregation, real codec integration and expanded bounded credit are not yet implemented. Production screen and input protocols/defaults unchanged; previous candidates preserved.

Windows PID32304 exit0 97.78s: fmt, strict transport Clippy with lan-fixture, 3 targeted tests, 103 full regular tests (91+7+2+3, 1 ignored), optimized fixture. Linux PID599852 exit0 318.89s: equivalent strict tests, 103 full regular tests and optimized fixture; native ldd no missing libraries. YAML parsed. Documentation creation initially failed due to newline literal, leaving an empty newly created file; corrected and verified. No Android contact/build/install/test requested or performed locally.

Preserved exact generated-only fixture binaries, not product candidates:
- Windows dist/striped-transport-qualification-20261129/striped_media_acceptance.exe; 9968640 bytes; SHA256 8b9830601e985762e169be7bd337e2de395954e7cc759eebeee84bdf575d903b.
- Linux $HOME/IntraLink-candidates/striped-transport-qualification-20261129/striped_media_acceptance; SHA256 7170c25eb9c9d4fed29752ffe4e190f715d2bdb3876df1af6369f65d7eca666c.

Windows optimized loopback PID32152 exit0 4.84s; six runs in single/streams/connections/connections/streams/single order, 600 records x 196608 bytes = 117964800 bytes per run, all exact records and final ACKs. Viewer goodput MiB/s: single 143.420/163.400 (mean153.410), streams141.254/141.258 (mean141.256), connections201.359/208.162 (mean204.7605, +33.47% vs single). Generated bytes with one credit, not encoded video FPS or actual network bandwidth; no distinct physical paths.

Actual Windows HOST/Linux VIEWER private LAN with same exact-source optimized fixtures, 240 records x196608=47185920 bytes per successful session. Five successful sessions across three modes, two failed attempts retained:
- single Windows33936/Linux604302 both exit0, viewer9.607 MiB/s, host9.601.
- streams Windows31728/Linux604343 both exit0, viewer9.629, host9.621.
- connections Windows28484/Linux604521 both exit0, viewer9.651, host9.645.
- connections repeat Windows16992/Linux605001 both exit1 deadline elapsed, no STRIPE_PASS; stage/cause not established.
- connections retry fresh private sockets Windows32500/Linux605039 both exit0, viewer2.727, host2.689.
- streams repeat fresh sockets Windows19284/Linux605084 both exit0, viewer6.725, host6.598.
- single repeat Windows27968/Linux605128 both exit1; viewer deadline elapsed, host peer aborted during handshake. Remote tool writing host's public pin was delayed; confirmed write eventually completed; exact cause not proven. No false success. No firewall/router changes or persistent identity, no personal capture or input. No reproducible LAN gain; two connections on the same interface do not aggregate physical links. 1200 complete verified records/225 MiB across five successful sessions only. Variable load/routing, one logical credit, no packet capture or controlled loss. Evidence benchmarks/striped-transport-20261129.txt.

Next: improve stage-specific startup/handshake timeouts and ready barrier (do not infer prior timeout cause), test bounded delayed/missing lane and selective repair/replay with complete record commit; measure true RTT/loss/jitter and global credit/bandwidth under controlled conditions, compare native QUIC path/stream affinity and multiple interfaces. Design versioned transport with reliable control/keyframes/deltas/input, separate deadline-limited datagram observations only after negotiation, optional parity/FEC and bounded reordering/resync. No silent fallback, no extra authority/credit. Integrate actual codec/frame dependencies and physical performance only after security gates. Continue GPU staged readiness, fixed physical WGC, spatial KVM, trusted direct WAN, 2-8 physical clients and signing/legal gates; Android unavailable. Read docs/SUPER_PROMPT_CONTINUIDADE_STRIPING_20261129.md.

## 2026-11-29 - Native staged readback and publication latency qualification

Functional revision 47c24d4ca374c4b588413c9bb222c1dd30e01482, published from clean b9f9b003543651194069775760b95a2541f770a4. Prior six hosted CI runs succeeded, including 46288148955 and 46287759782. New CI 46295398664 in progress at observation. Four Rust source blob hashes matched Windows, Linux and committed source. Linux clean detached at exact functional revision.

Added explicit local diagnostics --pipeline-staged and --pipeline-verify (exactly 60 records for separate fidelity), preserving old short staged and normal production modes. One deadline worker is shared between eligible capture-start and staging poll; canceled pending grants/staging replies win before publication; no additional timer, busy spin, wire credit, permission, dependency or runtime-default change. One pending staging owner, existing source/geometry and GPU deadlines, exact capture/encoder ordering preserved. Staged wake lateness is measured separately from Map calls and interpoll wall time.

Windows PID26244 exit0 strict full and portable Clippy, fmt, 190 ordinary app tests (155+26+1+6+2; 25 ignored), explicit native timer cancellation test, optimized build 3m15s. Linux PID594433 exit0 strict fmt/Clippy, 171 app tests (142+17+6+2+4;16 ignored), optimized build 2m53s. Linux PID597791 exit0 2+4 isolated Xvfb CLIENT/BASE tests including lost End ACK and physical edge fixture; not actual physical KVM. Python 33/33. Windows generated native geometry and full-pixel staged precise fidelity passed 60 changed frames, 124416000 pixels, max channel MAE1.1547, block MAE5.2227, large-error fraction0.

Exact same Windows Release comparison PID29524 exit0, 147.97s, 6x1200 records, symmetric order SYNC_NATIVE / STAGED_NATIVE / STAGED_TOKIO / STAGED_TOKIO / STAGED_NATIVE / SYNC_NATIVE. Mean of run metrics: synchronous native FPS57.14, staged native56.66, staged Tokio44.36. Publication p95 mean8.546ms ->0.8955ms for staged native (~89.5% lower), p50 3.518 ->0.0455ms; total capture-to-decode p50 34.285 ->32.5485ms but p95 41.2185 ->42.8305ms. Map CPU-call p50 7.5385 ->0.144ms (not isolated GPU latency); staged capture wall p50 10.4085 vs synchronous9.272ms. Staged wake p95 native0.783/0.743ms vs Tokio12.269/12.773ms. Native staged vs staged Tokio changed FPS +27.7% in this experiment; no throughput improvement vs synchronous native (-0.8%). Minimum complete-second FPS47-49 staged native, 47-51 sync native, 37 staged Tokio. Native staged CPU median (two-run mean, process family normalized to20 logical CPUs)19.905% vs sync17.67%; variable system CPU medians19-46%, memory summed peak working sets about188-190MiB. GPU engine PID-filtered snapshots 32 successful, 1 timeout; no aggregate or sustained device utilization claim. No controlled causal speed claim across varying load. Retain experimental staging only, synchronous production default unchanged, no physical monitor capture/presentation/WAN/Android. See benchmarks/desktop-staged-native-pacing-20261129.txt; local raw data and compare.py in dist/desktop-staged-pacing-qualification-20261129.

Exact unsigned candidates, prior notices reused on identical graph:
- Windows dist/desktop-staged-pacing-windows-47c24d4-20261129/intralink-0.22.0-windows-x64-47c24d4ca374-candidate.zip, 8363294 bytes, SHA256 da5a3b8c98b6f1bd9c44201d1b366c2d07f609626e7e1e3eeea51b495e5ca362, binary SHA256 8eeccd79fa5abadddf4e49c0baf9903ef0e28b2a5887de9cb9e6b4cb5e781ddf, 630 verified payloads, 326 dependencies, PID23200 exit0.
- Linux $HOME/IntraLink-candidates/desktop-staged-pacing-47c24d4-20261129/package/intralink-0.22.0-linux-x64-x11-input-47c24d4ca374-candidate.tar.gz, 8904081 bytes, SHA256 6f82e0128534ff868f3ffc0bd05821d21fe14fd8108e22f63d8c8357ebc7b869, binary SHA256 46bb5d3c0875155880b2b583850e3a0fcbc1d58f6e422fac16d3140c143e3f58, 717 verified payloads, 382 dependencies, ldd no missing libraries, PID597702 exit0. Preserve previous candidates; signing and legal notice review remain.

Next: improve staged readiness with bounded event/query or measured adaptive poll interval (avoid repeated Map overhead), prove application-level pending-copy cancellation, geometry changes and local stop without exposing monitor; compare same workload under controlled load. Then owner-operated physical fixed WGC LAN A/B including presentation, not merely decode, before considering guarded staging or precise pacing in combined/adaptive producers. Physical Windows/Linux and Windows/Windows KVM, real trusted-origin direct WAN, 2-8 physical CLIENTs, UI refinement and 1080p60 remain open. Android unavailable and untouched. Read docs/SUPER_PROMPT_CONTINUIDADE_STAGED_20261129.md.

## 2026-11-29 - Combined CLIENT terminal outcome and instrumented pipeline

Functional revision 59a95dfb823aaecec1486836045cab9e5da3992d, published from clean abb497d9ee377b7cc4279020928d254382eacaf0. All six changed Rust blobs matched Windows, Linux and the published commit; Linux qualification checkout clean detached at this functional revision. Prior functional CI 46286493337 succeeded; prior documentation CI 46286766514 in progress; new CI 46287759782 in progress with 4/16 success, 0 failures at observation.

Windows and X11 CLIENTs now share terminal outcome handling: a completed input worker error or panic survives a subsequent stop; only actual task cancellation following a local cancellation request is ordinary termination. Preserve failed lane status after reaping, combine independent session/cleanup errors, await both workers and preserve native release ordering. Screen UI pulse expiry or backwards timestamp is permanently latched under the same mutex as renewal, including worker-first observation. Retain previously approved independent lane operation. No new grants, wire, dependency, native timer policy, backend or codec change.

Windows PID3388 exit0 strict full Clippy, 189 regular app tests (155+26+1+6+1,25 default ignored); PID32392 exit0 strict portable Clippy, five explicit native generated Windows tests (legacy/bound stop orders, multi-client owner transfer/lost ACK, owner-first cleanup, missing End ACK, shared workers), eight_authenticated_input_hosts_share_one_endpoint, 33 Python tests. Linux PID575890 exit0 strict fmt/Clippy and 170 regular app tests (142+17+6+1+4,16 default ignored); PID582279 exit0 two CLIENT and four BASE native Xvfb tests plus optimized build. Eight authenticated local QUIC endpoints are not eight physical devices. Windows geometry and exact generated texel tests passed in Release PID24752 exit0. No Android access.

Exact unsigned candidates (unchanged graph; reused verified native notices):
- Windows dist/desktop-client-outcome-windows-59a95df-20261129/intralink-0.22.0-windows-x64-59a95dfb823a-candidate.zip, 8361397 bytes, SHA256 4540a75de4f225178928c0c91e7cc4605237300e3e93a22187fa85e5a7440187, binary SHA256 f5d1bf868ff707f58ed7ee3a7ab4d8d22870a1a0df15f7d6e80ba2abede94510, 630 verified payloads, 326 dependencies; PID24740 exit0.
- Linux $HOME/IntraLink-candidates/desktop-client-outcome-59a95df-20261129/package/intralink-0.22.0-linux-x64-x11-input-59a95dfb823a-candidate.tar.gz, 8903297 bytes, SHA256 4edb9975619bb957dd0da6794fc52485f069212dfe8463d22be427d2ab65069d, binary SHA256 8e52848dda4e817e2c8c65aa9b090fc2e9b89af02a4e01d1967b4b87cb5432c1, 717 verified payloads, 382 dependencies; PID583592 exit0; ldd no missing libraries. Preserve previous candidates. Signing and legal enum-assoc/drm-fourcc gates remain.

New instrumented exact Windows Release generated-window authenticated QUIC loopback PID33152 exit0: 1200 records, 1194 changed, 5 repeats, 1 no-update, 57.41 validated changed decodes/s, min49/full second, peak59, 20.797s receiver. Capture-to-decode p50/p95/p99 33.622/40.292/52.330ms, map wait 7.883/9.584ms p50/p95, encode 10.559/12.282ms, decode 5.221/7.124ms, publication 5.202/9.639ms. CPU 24 complete sampled intervals of 26, process family normalized to 20 logical CPUs median14.49%, max18.02%, peak summed working sets 198299648 bytes (~189.1MiB). Single PID-filtered GPU-engine snapshot at elapsed7.359s, 13 engine instances, max VideoProcessing37%, 3D12%, Copy0%, VideoDecode0%; not aggregate device utilization or sustained GPU trace. Media bytes209910172. Sampling uses locally installed psutil and one Windows CIM engine query; no personal process or payload data published. Workload and load not controlled against previous run; no causal performance or presentation claim. Raw diagnostic and sampling script retained locally under dist/desktop-client-outcome-qualification-20261129. Evidence benchmarks/desktop-client-terminal-outcome-20261129.txt. Restored prior Portuguese continuity prompt after detecting 188 literal question marks from transfer encoding; historical checkpoint preserved, UTF-8 accents verified.

Next: controlled sustained same-workload resource profiling with full timed GPU trace and presentation counters, improve WGC map/publish bottlenecks, then owner-operated physical fixed pacing A/B before combined adaptive timer integration. Physical Windows/Linux GUI, authorized Windows/Windows route, real WAN with explicit owner-trusted HTTPS origin, multi-device physical spatial KVM, up to eight devices and signing/legal remain open. Android unavailable and untouched. Read docs/SUPER_PROMPT_CONTINUIDADE_CLIENT_20261129.md.

## 2026-11-29 - Pending grant cancellation and validated packed D3D11 readback

Functional revision 4722d32286faeab7798c99b28907420970046000, published on main from clean 8613d23004f0861bed3b84c88c5ec4a1575d7bb5. Linux qualification checkout clean and detached at the functional revision; all three changed Rust blob hashes matched. Baseline CI 46284565080 and 46284279373 success; new CI 46286493337 in progress at observation.

Fixed pipeline observes a pending reply closure before encoded publication and independently of the next capture deadline, including 1fps/background cadence and busy encoder lane. Cancellation of the select wait does not lose the grant. Preserves network-first shutdown, capture permit and guarded explicit native pacing policy. D3D11 mapped readback now reuses capacity without fresh zero-fill, copies contiguous initialized pixels once or validated rows without padding, retains resource, span, map ownership and post-unmap device checks. Exact 1920x1080 and 1919x7 synthetic RGBA plus reuse/reset/cancel/geometry regressions passed. No protocol, dependency, input authorization or default policy change.

Windows strict adapter/portable/full Clippy, fmt, 186 regular app tests, 2 adapter tests, 33 Python, 5 explicit native tests passed. Linux strict fmt/Clippy, 167 ordinary tests, 6 isolated Xvfb native combined tests passed. Both optimized builds passed. Windows native geometry and visual checks passed; readback A/B 1200 records each old/new/new/old changed decode 47.77/48.02/52.34/48.86 FPS, CPU row copy/unmap median 1.410/1.422/1.451/1.403ms. No consistent GPU map or sustained 60 FPS improvement; retain simpler exact copy, not a throughput certification. Initial baseline pacing A/B native 56.79/55.33 vs Tokio 49.61/49.30 FPS (+13.4% mean), start lateness p95 0.647/0.662 vs 6.887/6.985ms. Generated local WGC/QUIC decode only. Live Windows/Linux LAN generated screen-first fixture using preexisting validated executables passed on both: 60 changed frames, 124416000 checked pixels, 21 ordered memory input records, input ACK after screen end. No owner-operated monitor capture, OS input or WAN claim.

Exact functional unsigned candidates independently verified, unchanged dependency graphs reuse inventoried notices:
- Windows: dist/desktop-readback-cancel-windows-4722d32-20261129/intralink-0.22.0-windows-x64-4722d32286fa-candidate.zip; SHA256 7056d5f00c9f9eb34c5c9b0c26532594a9af780ea1a1f8992aff7421c6519c34; 8358213 bytes; binary SHA256 62f0e5467c185d49c7f0bad4fe415131ee0b07aed7a710907dd670b3b4817519; 630 verified entries, 326 dependencies.
- Linux: $HOME/IntraLink-candidates/desktop-readback-cancel-4722d32-20261129/package/intralink-0.22.0-linux-x64-x11-input-4722d32286fa-candidate.tar.gz; SHA256 f246084b4efdf3636acf4964d3eaeefa3afa9a229347a87125e00fc8e307f230; 8899688 bytes; binary SHA256 8aa23dee245767f35f50e0e7aa9a86d22a467a291dd648f0f19f857aab13d052; 717 entries, 382 dependencies; ldd no missing libraries. Earlier verified candidates preserved. Windows enum-assoc 1.4.2 and Linux drm-fourcc 2.2.0/enum-assoc legal review and signing remain.
- Evidence: benchmarks/desktop-readback-cancel-qualification-20261129.txt. Initial Linux packaging needed root ldd report and final verifier needed correct x11-input filename; both corrected. Xvfb PATH and exact-blob checkout corrected without discarding work.

Next: owner-operated actual fixed WGC LAN baseline/native pacing A/B, consent/visibility/stop/idle/background/lock/minimize/suspend and presentation measurements. Improve readback/map and encoder queue only with profiling and exact pixel/ordering regressions. Integrate pacing into guided/bound combined path only after separately validating its own producer and consent/state lifecycle. Secondary Windows remains on another subnet; no firewall/router changes or fabricated trusted origin. Actual direct authenticated P2P WAN, physical spatial KVM, 2-8 actual CLIENTs, GUI polish and sustained 1080p60 presentation remain open. Android unavailable and untouched. Read docs/SUPER_PROMPT_CONTINUIDADE_READBACK_20261129.md.

## 2026-11-29 - Guarded native pacing integrated into actual fixed WGC host

Functional revision 5a85d46a3e341934b664c2c786b566d7f38d05ae; started from clean 8c89f3e070c50ed0c033b5f41e31e8701939b56b. Published to main. Eight changed Rust file hashes matched Windows, Linux and published source; Linux qualification checkout clean detached at exact functional revision. CI 46284279373 queued at observation; 46283162194/46283259792 in progress; previous 46276833225/46276417279 success.

Production share-desktop now accepts explicit --precise-pacing only with --pipeline --fixed-quality --capture wgc or wgc-gpu in guarded Windows wgc-preview/input-preview build. Options validated before vault unlock and inside approved runtime. No snapshot/auto/adaptive/negotiated/guided/combined/unsupported fallback; no CUDA or new dependency. Existing input-preview feature is required solely for read-only indicator guard in this path, not input sharing. Default pacing unchanged. RuntimePacer arms lazily after first matching authenticated demand and stop check, reuses DeadlineTimer and monotonic gate, retains response across cancelled select. Same StopState transfers from visible waiting/binding to actual fixed host loop. In precise mode sample native visibility/current input desktop, irreversibly latch expired/backwards 1s local UI pulse; recheck before source startup, capture and publication, with existing identity/geometry/health/request/permit checks. Cancel network and discard pending demand before joining timer/capture/encode. No wire/ACK/credit or consent changes. This is sampled local guard, not atomic lock/suspend guarantee.

Windows PID24244 exit0 strict full and portable Clippy, 185 regular Rust tests (151+26+1+6+1,25 ignored), 33 Python. Five explicit native tests passed: NATIVE_RUNTIME_PACING_PASS lazy/canceled grant/1fps/background deadline/join; NATIVE_PRECISE_UI_GUARD_PASS visible indicator and latched expired UI lease; NATIVE_DEADLINE_CANCEL_PASS; NATIVE_WINDOWS_END_ACK_LOSS_PASS; NATIVE_UNIFIED_WORKERS_PASS both independent stop orders. Linux PID559370 exit0 strict full Clippy, 166 regular tests (138+17+6+1+4,16 ignored), process CLI rejects unsupported/invalid pacing before unlock. Tests use actual timer/owned indicator and generated/memory input, not personal monitor capture or complete owner-approved physical WGC host/view session. Evidence benchmarks/desktop-runtime-precise-pacing-20261129.txt. No Android contact/build/install/test or actual lock/minimize/suspend, WAN, physical 2-8 CLIENTs or remote 1080p60 certification.

Prior controlled WGC/QUIC diagnostic 844c0bc: Native changed decode 55.53/55.86 vs Tokio 47.62/49.39 FPS; native start lateness p95 0.639/0.660ms vs Tokio 7.081/6.913ms; average FPS +14.8%, no consistent total latency reduction. Do not attribute new runtime physical performance to this diagnostic. Verified prior abfd1ab Windows/Linux packages preserved; no optimized build/package of 5a85d46 yet. Next: exact candidate Release packaging and owner-operated fixed WGC LAN A/B, measure actual presentation and safety (stop/idle/low-FPS/lock/minimize/suspend), then guided/adaptive/bound combined pacing integration only after profiling. Continue GPU readback and encoder improvements, direct WAN on trusted origin, actual multi-device KVM. Android suspended. Signing/legal gates remain. Read standalone docs/SUPER_PROMPT_CONTINUIDADE_RUNTIME_20261129.md.

## 2026-11-29 - Private high-resolution Windows capture deadline qualification

Functional diagnostic revision 844c0bc90100e3a02f120908b474c0082174b058; began from clean e1bdc4a4b4f07c335b2057d92b1fe8e16ff0bf9b. Prior CI 46276833225 and 46276417279 completed success. New CI 46283162194 in progress at observation. Seven technical file hashes matched Windows/Linux and published source; Linux clean detached at exact functional revision.

Existing native PreciseTimer now available under Windows readback/WGC without NVENC/CUDA, using existing windows API features (Security/Threading), no Cargo.lock change. Added explicit extended diagnostic --pipeline --pipeline-records 1200 --precise-pacing, private unnamed timer on one worker, bounded 20ms wait slices, one retained pending oneshot completion across cancelled select branches, absolute monotonic deadline checks, join on cleanup. No global timer resolution change, busy-spin, new dependency, wire/permission/capture-start/ACK policy change. Explicit selected timer failure is reported; no fallback. Production and ordinary diagnostic defaults unchanged. Existing test module moved to keep pipeline_check.rs below 800 lines.

Windows PID 28824 exit0 strict full/portable app and readback adapter Clippy, 182 ordinary tests (149+26+1+6,23 ignored), real native timer cancellation test passed (no early start, pending joined), optimized build 2m38s, binary SHA256 bd07a826f3080a1036032183b2f5f0fbaaa38294e51ca1c54315a9215dd37c68. Verified diagnostic copy dist/desktop-private-pacing-diagnostic-20261129/intralink.exe. WGC dependency tree lacks mini-cuda/mini-nvcodec. Linux PID 553796 exit0 strict Clippy, 163 ordinary tests (136+17+6+4,16 ignored), CLI guard passed. Exact same Windows binary and workload, 1200 records per run in NATIVE/TOKIO/TOKIO/NATIVE order. Native changed decoded FPS 55.53/55.86 vs Tokio 47.62/49.39 (average 55.695 vs 48.505, +14.8%). Start lateness p50 native 0.430/0.432ms vs Tokio 2.693/2.298ms; p95 native 0.639/0.660 vs Tokio 7.081/6.913ms. Actual cadence p50 native 17.109/17.112 vs Tokio 19.614/19.045ms, p95 17.396/17.422 vs 23.807/23.684ms. Native age p50 33.779/34.038ms, p95 37.428/40.686 vs Tokio 33.682/34.237 and 39.598/39.771ms: no consistent reduction in capture-to-decode age. Minimum native changed FPS/full second 43; peaks 59; not sustained 60. All 4800 records handled with matched counts and validated decoded markers. This is owned generated-window WGC/QUIC loopback decode, not remote or physical presentation, and system load uncontrolled. Evidence benchmarks/desktop-private-pacing-20261129.txt.

Next priority: integrate the proven cancellation-safe deadline worker into actual fixed WGC host pipeline with explicit controlled admission and existing stop/geometry/consent/ownership checks. Qualify idle, cancellation, suspend/lock, error and low-FPS/background cadence, use exact same A/B and native regression tests before changing defaults. Combined v13 producer and adaptive path are distinct; profile before integrating there. Reduce WGC readback/map and encoder cost; measure real remote 1080p60 and up to 8 physical CLIENTs, owner-operated Windows/Linux GUI/KVM and WAN only after trusted origin supplied. Preserve abfd1ab verified Windows/Linux candidates; diagnostic revision not repackaged. Android unavailable, untouched. Legal/signing and physical qualification remain open. No production release.

## 2026-11-29 - Reusable bounded JPEG encode workers and shared codec budget

Functional revision abfd1ab9fb694b5e3207bb4a0269c8f3a12fd46c. Starting clean main 48bf3c2922c278a7ff77c37c98457d00cdf86fdc; previous CI 46272961337 and 46272869183 success. Current Rust CI 46276417279: in_progress; 6/16 success; 0 failure. All seven Rust source hashes matched Windows/Linux and published revision. Permanent Linux qualification checkout detached at exact abfd1ab.

Implemented persistent encode workers in jpeg_encode_pool.rs, shared JPEG worker budget in jpeg_worker_budget.rs, integration in codec.rs/jpeg_parallel.rs/decoder.rs/decoder_restart.rs. Actual JPEG demand creates one to three extra threads, caller encodes first strip; capacity-one channels, immutable Arc<Vec<u8>> RGB allocation shared without frame copies, checked unique ownership before mutation. All submitted jobs drained even on error, source released before completion, output atomic, pool joined before reservation release. Existing decoder restart workers share nonblocking cap min(12, local CPUs-1). Idle persistent reservation deliberate; ordinary serial JPEG when budget exhausted. Preserve 540p decoder serial policy; no new dependency, quality, permission, wire or input change. Scoped encoder retained only as explicit A/B reference (portable default remains serial). Tests verify actual worker identities, byte equality, geometry changes, failure and ownership reuse.

Windows PID 28976 exit0 strict full/portable Clippy, 181 regular Rust tests (148+26+1+6,22 ignored), 33 Python, optimized build 2m50s, visual fidelity both paths passed (57 changed frames each,118195200 pixels per path, max channel MAE1.1548, max block MAE5.2227, large-error fraction0). Linux PID 535428 exit0 strict full/portable Clippy, 162 regular Rust tests (135+17+6+4,16 ignored), optimized build3m07s, exact JPEG output/decoded pixels. Windows PID20928 exit0 five native generated/memory-only combined regression tests (missing End ACK, multi-owner handoff, owner-first cleanup, independent stops, bound viewer). No personal capture or input injection.

Measured same generated source 4 workers, scoped->persistent p50 Windows 1080 12.609->13.277ms (regression),720 5.875->5.661,540 3.458->3.224. Linux1080 32.056->31.909ms and p95 46.492->32.251;720 p50 17.343->14.310;540 8.396->8.073. Windows first baseline 50.30 changed FPS vs first candidate46.92 (repeat count differed). Repeated B/A/A/B PID26736 exit0: old45.14/46.13 vs new46.83/46.79 validated changed FPS; encode p50 old17.604/16.758 vs new13.652/13.806ms; capture-to-validated-decode p50 old45.484/40.683 vs new38.266/35.890ms. Average run medians ~20.1% lower, average FPS ~2.6% higher in that alternating experiment. Retain persistent workers for measured loaded pipeline and thread lifecycle; no universal speed claim, uncontrolled background load, no process CPU/GPU utilization measurement or physical/WAN60 qualification. Evidence benchmarks/desktop-persistent-jpeg-workers-20261129.txt.

Exact clean Windows candidate PID19868 exit0: D:\\IntraLink\\dist\\desktop-persistent-jpeg-windows-20261129\\intralink-0.22.0-windows-x64-abfd1ab9fb69-candidate.zip; 8341312 bytes SHA256 af9b40cd1958c68138d322808f491fd673a42a733bb0178efc9150577b23a911; binary17952768 bytes SHA256 3bd5f515c7649f802c38c855755226b76bdd02d1566f8ffeaeca58f55c34bf63; 630 verified payloads/631 entries,326 dependencies, enum-assoc legal notice review pending.
Exact clean Linux X11 candidate PID540805 exit0, release build 2m56s, ldd no missing libraries, $HOME/IntraLink-candidates/desktop-persistent-jpeg-20261129/package/intralink-0.22.0-linux-x64-x11-input-abfd1ab9fb69-candidate.tar.gz; 8892870 bytes SHA256 87aad5e8cdbbb3769200a9353f2d03b7e8ba812fc15722e8456d0e06dfbb8884; binary20992520 bytes SHA256 2708f3db6fcd5a208b53f518cc94375e9316201ffb235ab41332cc582f43ba72;717 verified payloads/718 entries,382 dependencies; drm-fourcc and enum-assoc review pending.
Unsigned development candidates only, prior a300f7d archives preserved.

Next: profile capture cadence and WGC map/readback, compare existing precise waitable timer path without forced NVENC/CUDA or global timer resolution changes, measure scheduling and publication delays; preserve cancellation-safe deadlines, bounded capture and approval. Evaluate machine/cohort-specific worker budget admission with identical scene and actual concurrent loads. Continue owner-operated physical Windows/Linux GUI/KVM and real P2P WAN once trusted origin supplied; 2-8 physical clients, 1080p60 presentation, legal/signing open. Android explicitly unavailable and untouched.

## 2026-11-29 - Production bounded restart-row JPEG decoder acceleration

Functional revision 4843acf7c707f941e6eafc94c31bd02b977bf508. Starting clean main 177682c57bdf25d57c12b9ba94892e113a8fe065. Prior CI 46269697556/46269591384 success; new 46272869183 in progress at observation. Exact final Rust blobs match Windows and Linux; detached Linux checkout clean at functional revision.

Production decoder.rs and new decoder_restart.rs use existing optional jpeg-parallel for compatible 720p/1080p baseline JFIF 8-bit 4:4:4 single-scan row-restart JPEGs. Check original bounded header, negotiated dimensions, color, table indices, DRI aligned MCU rows, 2-4 nonempty entropy strips, byte stuffing, ordered restart markers and exact EOI. Reconstruct bounded compressed strips, reuse unpublished scratch, same Image decoder, join all before atomic canvas update. Caller decodes one; global nonblocking budget at most 12 extra threads/3 per frame and <= CPUs-1. Ordinary JPEGs, insufficient budget and 540p retain existing serial path. 540p excluded because Windows 4-strip p50 regressed 2.230->3.709ms; Linux isolated 540p improved, so common conservative tier is deliberate, revisit cohort-aware admission. No new dependency/unsafe/wire/quality/permissions. Do not claim independent security certification of arbitrary JPEG entropy. Added same-record A/B to desktop-profile-check --encoder, tests for exact reconstructed pixels and malformed marker/end, mutated header safety, atomicity, tier.

Baseline Windows PID 29744 exit0 exact preserved c438f0b diagnostic: 1200 records, 1193 changed, 46.00 validated changed decode FPS, min40/full sec, viewer decode p50/p95 11.087/14.669ms, capture-to-validated-decode 43.857/52.987ms. Initial optimized Windows PID 20832 exit0: 1200 records, 1191 changed, 49.47 FPS, min42, viewer decode 6.143/9.933ms, age 35.582/44.094ms; 1080 four-strip same compressed record full/restart p50 9.449/7.045ms, p95 10.437/7.902ms; exact pixels, 12 alternating samples. 720 p50 4.167/3.323ms. Full visual fidelity check both serial/overlapped 60 frames each, 124416000 pixels per path, max channel MAE 1.1546, max block MAE 5.2227, zero large-error fraction. Initial Linux PID 524909 exit0, 1080 4-strip p50 37.163/25.173ms and p95 37.302/25.596ms exact pixels. 720 p50 21.565/15.153ms. Eight-slot serial-JPEG calibration varied downward; not evidence of 8 live clients or causal performance regression. These are generated local decode and loopback metrics, not physical capture/display or WAN.

Final Windows PID 23984 exit0 strict full/portable Clippy, 179 ordinary Rust tests (146+26+1+6,22 ignored), 33 Python. Initial Linux 159 ordinary tests; final Linux PID 530009 exit0 strict full/portable Clippy and 6 decoder/parallel encoder targeted tests, tier policy and atomicity. Initial optimized benchmark binaries precede 540p tier refinement (1080 path unchanged); Windows SHA256 80aa8e7f513f686fcd99e05e3df313b5b6fafe7efe8fc0ac6370306de9e8318f, Linux SHA256 135e27d3b1f7fe783511226f718f2214a47aee33f7d8a64853b1d7a57ad26905. Do not claim exact final release packages. Preserve verified a300f7d candidates; exact new Release packaging remains. Evidence benchmarks/desktop-restart-jpeg-decode-20261129.txt.

Next: optimize encoder (dense pipeline median 14.134ms) and WGC map/readback (median 7.681ms), reduce actual cadence 19.290ms and publication delays, A/B exact same workload; consider persistent bounded workers and machine/cohort-specific adaptive admission if measured useful. Qualify actual sustained physical 1080p60, independent 2-8 devices, real owner-operated GUI/KVM Windows/Linux, native WAN after trusted HTTPS origin, second Windows cross-subnet remains blocked. Keep all ACK, focus, geometry, consent and direct-path protections. Android explicitly unavailable, untouched. No public release until signing/legal/physical gates pass.

## 2026-11-29 - Sustained generated-window pipeline and receiver capacity

Functional diagnostic revision 388fa76877c29d71052d82a4e033432115549130; started from clean 794b764be2f8ff4d2c1ec3981c7965dbb008e586. Previous CI 46263269425 success. New CI 46269591384 in progress at observation. Both previous a300f7d verified Windows/X11 release packages preserved. No production runtime/permission/wire/dependency change this cycle.

New explicit Windows full WGC diagnostic: desktop-profile-check --pipeline --pipeline-records 1200 (60..1200). One bounded overlapped owned generated window, authenticated QUIC loopback, ordered software codec; 40s producer, 42s fixed wire diagnostic budget, 45s child lifetime. Original short diagnostic retains 12s. Measure capture-start to validated decode on same monotonic clock and actual changed-frame decodes per complete second (zero counts retained, partial tail excluded); no physical presentation or remote network latency claim. First attempt failed because old 12s/720-record wire budget remained; corrected and regression-tested. Windows 176 ordinary tests passed before Windows-only correction, final strict Clippy and new targeted deadline test passed. Linux strict Clippy and 156 ordinary app tests passed; exact shared file hashes matched and detached qualification checkout clean at 388fa76. Windows final optimized diagnostic PID 30744 exit0, binary SHA256 c438f0b27ee866966434d142963b4b383f5a4eee6681bc0004ef51aad084ae75; verified copy dist/desktop-sustained-diagnostic-20261129/intralink.exe, not a new packaged release.

Windows existing sparse local WGC/D3D11 20s test: 54.94 capture FPS, 53.09 changed FPS, 1062 changed, minimum 49/full second, capture p50/p95 9.461/17.097ms, encode 3.845/5.665ms, decoded changed 0.011/0.018ms, native submission 1.836/2.842ms. New denser moving-chart pipeline: 1200 records, 1193 changed, 7 repeats, no no-updates, 26.246s host/26.264s receive, 45.42 validated changed decode FPS, minimum 40/full second, age p50/p95/p99 43.244/52.669/57.979ms. Capture 10.299/14.147ms; map wait 8.364/11.293ms; encode 14.378/17.158ms; viewer decode 12.151/14.760ms; actual capture cadence 20.646/29.098ms. 209785750 media bytes, distinct workload (not an A/B). No real sustained 60 FPS certification. Linux previous exact candidate decoder-only 1/2/4/8-slot calibration: aggregate 1080p JPEG decode FPS 20.64/41.72/80.79/119.05. At eight slots conservative recommendation 540p45-54. No eight physical connected devices or CPU/GPU utilization claim. See benchmarks/desktop-sustained-performance-20261129.txt.

Next: use these measurements to profile and reduce JPEG encode/decode, GPU map/readback and cadence/publish latency without weakening consent or capture/binding/ACK guards. Compare exact same generated workload before/after, validate visual fidelity and malformed media/atomicity. Preserve portable CPU path and no CUDA requirement; avoid new dependency absent evidence. Continue owner-operated physical GUI pairing and KVM acceptance Windows/Linux, actual WAN when trusted Iroh HTTPS origin supplied; second Windows different subnet remains blocked. Android explicitly unavailable, untouched. Keep prior verified candidates and signing/legal gates. No production release claims.

## 2026-11-29 - Final desktop recovery Release candidates and cross-subnet diagnostic

Current functional source df60cbed8d9d6987d5b28e0530e619397bcee5aa. Exact clean candidate revision a300f7d779f4f6d95c9715696390454b0fa90329 includes documentation. Previous CI 46259616812 (candidate revision) and 46259519736 (functional revision) completed success, all 16 jobs on the candidate revision. Prior grouped home CI 46257674881/46257551825 also success. Do not reset source or replace previously validated artifacts.

Windows main DESKTOP-54A9GFC: PID 31788 exit0, strict full Release-feature Clippy, fmt, optimized build 4m09s, version 0.22.0, native inventory 326 packages/599 notice files, independent archive verifier. D:\IntraLink\dist\desktop-recovery-windows-20261129\intralink-0.22.0-windows-x64-a300f7d779f4-candidate.zip; 8299687 bytes; SHA256 713f0570ecf7d7e75a08009c8643dd8abd6a52e8e23a691667812a1e24ac329d; binary 17846784 bytes SHA256 9d16868264a9f6de848e77c13692f8ad2e2b5ee6bc24a6195d92418490c082a8; 630 verified payloads/631 entries. Fresh inventory dist/desktop-recovery-windows-notices-a300f7d.zip. Legal enum-assoc 1.4.2 review remains.

Linux ProLiant: exact detached a300f7d, PID 495854 exit0, strict full Release-feature Clippy, fmt, optimized build 3m12s, version 0.22.0, ldd no missing library, fresh inventory 382 packages/685 notice files, independent archive verifier. $HOME/IntraLink-candidates/desktop-recovery-20261129/package/intralink-0.22.0-linux-x64-x11-input-a300f7d779f4-candidate.tar.gz; 8859642 bytes; SHA256 7277f88599e892102c43a17e38b1871452c6b0f7e7e37c41be403ced7234f57b; binary 20914616 bytes SHA256 d02e1f66ff25bbe29bd8b3bfbd348df15b2ff4722c966dc3e4e888f52287b900; 717 verified payloads/718 entries. Fresh inventory linux-x11-notices.zip in parent directory. Legal drm-fourcc 2.2.0 and enum-assoc 1.4.2 review remains. Both are unsigned development candidates, not production release. Source and packages preserved; no public tag/release or signing.

Second Windows DESKTOP-453E44T is online, Git/GitHub CLI/Python/Cargo available, address 192.168.31.160/24 Ethernet, next hop 192.168.31.1 for main 192.168.1.151/24 Wi-Fi; different private networks. Downloaded same previous CI 46191303716 paired-network-fixture-windows-9d81261db79685f3bb6d4bee7950c223c8fd94b0 from existing repository on both machines. Artifact digest sha256:2dc8112b554852e200028afe16266044371d8f5723bbd90a4b3e787e46df00c8; binary checksum dce4a698268bee73614c0ac4f8226f035cb89583e959f015f1f5e91ba4b3db31 matched both and revision manifest. Main download PID 25632 exit0; secondary download/verification PID 10336 printed VERIFIED_FIXTURE, final optional UDP endpoint query resulted exit1 (not a checksum failure). Main fixture at dist/paired-fixture-46191303716, secondary D:\IntraLink-acceptance\paired-fixture-46191303716. Fresh generated identity exchange, explicit LAN normal scenario only, main BASE PID 18532 exit1 deadline elapsed (25.01s), secondary CLIENT PID 16912 exit1 deadline elapsed (106.82s). Both FIXTURE_READY; no BASE_PASS/CLIENT_PASS, no established session or capture/input claimed. This tests prior fixture, not exact new app. Routing/firewall/NAT cause not established. No firewall, router, trust, elevation or OS security changes, no real vault/personal desktop capture or injection. Preserve prior successful real Windows/Linux LAN generated input-drop and screen-first evidence. No trusted owner HTTPS Iroh origin supplied; actual WAN still blocked.

Android remains explicitly unavailable. No Android contact, install, build, wake or test. Preserve Preview.25.

Next: use matching verified candidate archives for owner-operated graphical pairing and independent scope consent on same-LAN Windows/Linux. Qualify physical screen/input/stop, lock/suspend, geometry, actual KVM and then up to 8 devices. Verify second Windows on reachable authorized network or explicit trusted native Iroh origin; no invented relay or silent fallback. Measure sustained real dynamic 1080p60 pipeline and latency/resources. Continue UX and official platform adapters. No production promotion before physical qualification, legal review and signing. Detailed continuation: docs/SUPER_PROMPT_CONTINUIDADE_FINAL_20261129.md; benchmark: benchmarks/desktop-release-closure-20261129.txt.

## 2026-11-29 - Confirmed input termination, recovery guidance and real LAN disconnect fixture

Functional revision df60cbed8d9d6987d5b28e0530e619397bcee5aa. Started from clean main 7f66313a2e93746d231893dd053907b71a616f00. Prior CI 46257674881 and 46257551825 completed successfully. Preserve all previous grouped home, reviewed link administration and X11 presentation refinements.

Combined BASE viewer now propagates missing End ACK, marks failed stop, preserves failure across cleanup and closes the uncertain workspace instead of rearming. Previously live input disappearing before End is unconfirmed. Windows single viewer also closes on uncertain activation/release/forwarding; multi-device owner barriers preserved. Typed InputUnconfirmed guidance survives simultaneous cleanup/session errors and advises stopping input on CLIENT and verifying local control before retry. Contextual screen/input labels distinguish connecting, stale image, screen-only, binding required, ready, arm and failure; no claimed remote consent/presence or confirmed release merely from closure. No new dependencies, protocol, grant, schema or ACK budget.

Windows PID 23092 exit0 strict full and portable Clippy, 175 regular app tests (142+26+1+6, 22 default ignored), five explicit native generated/memory tests (End ACK loss, independent stops, matching binding, ownership transfer and owner-first cleanup), 33 Python. Linux PID 484886 exit0 strict combined Clippy, 155 regular tests (128+17+6+4, 16 ignored), four explicit native Xvfb combined BASE fixtures including new missing End ACK, binding/order, physical edges and spatial layout. End-loss fixture drops ACK after commit; failed/typed notice, Windows rearm blocked, all lanes closed, no activation. X11 full max 55.293ms, partial max 3.250ms with 7921 max dirty pixels. All 14 changed Rust file hashes matched; Linux exact detached df60cbed8d9d6987d5b28e0530e619397bcee5aa clean after qualification. CI 46259519736: queued; 4/16 success; 0 failure. See benchmarks/desktop-session-recovery-20261129.txt.

Separate actual Windows BASE to Linux CLIENT private LAN input-drop diagnostic, previous optimized paired_network_acceptance executables (not fresh exact-source app): Windows PID 21588 exit0 and Linux PID 482965 exit0. Both 60 generated 1920x1080 frames, 45276 bytes, 124416000 checked pixels; 15 ordered memory records, CLIENT_DISCONNECT_RELEASE_PASS owned_releases=2; input lost while synthetic key/button held, independent video completed; BASE elapsed 5.167s; 12 ACK samples p50 10.646ms p95/p99 61.977ms. This is actual network between machines but not physical capture, OS input, GUI session, sustained FPS or WAN. No user vault, personal desktop content, Android, firewall or network settings touched.

Prior verified Windows 144860b and Linux f00d428 candidate archives remain intact. New grouped-home/recovery source not yet packaged; qualify exact Release builds and archive verification. Android explicitly unavailable; do not contact/build/install/test until owner makes it available.

Next: complete current CI and exact release candidate packaging, then actual owner-operated GUI between Windows/Linux and the second Windows. Secondary Windows online on different private subnet; no matching candidate or owner-approved actual GUI session tested; do not invent a trusted HTTPS Iroh origin. Native WAN requires operator-supplied origin and direct-path verification; no relay fallback. Measure real sustained 1080p60, CPU/GPU/network/latency and independent 2-8 device operation; verify local stops, lock/minimize/suspend, mixed monitor geometry, ownership on actual hardware. No production promotion before signing and physical qualification.

## 2026-11-29 - Grouped desktop home and reviewed local link administration

Functional revision 9d94825daec6e7e6da27d1c64bbf29cd6910e170. Starting main 152846c0ef1b7b9fd534fdd36fa49eb046e4a23f. The previous X11 performance correction remains intact. All previous Rust CI runs 46256097103 and 46255820504 completed success.

Implemented: role-aware grouped home (up to four primary actions even for HYBRID), existing screen/combined capabilities and signed enrollment retained. Combined route chooser filters saved private IPv4 LAN availability and native/spatial intent (spatial requires >=2 saved outbound CLIENTs; actual session admission independently rechecks the fresh profile). Saved links management lists directional pins, sorted by alias, with full identity and complete route review. Separate verification and confirmation required. The exclusive Vault reloads authenticated ciphertext and compares the reviewed Peer or exact outstanding Invitation including nonce before writing; no live revocation, network session, remote mutation, automatic trust, schema or dependency change. Existing opposite-direction grants and replay receipts preserved. Busy vault shows actionable local message; persistence error does not claim rollback.

Windows PID 25200 exit0 full/portable app and vault strict Clippy, 172 regular app tests (139+26+1+6, 21 ignored), 20 vault tests and 33 Python tests. Linux PID 475141 exit0 strict combined Clippy and 152 regular app tests (125+17+6+4, 14 ignored before the new fixture). Linux PID 477914 exit0 final strict combined Clippy and new explicit native Xvfb fixture: cancel leaves ciphertext byte-identical; unverified confirm rejected; approved removal preserves opposite direction and identity/role. Temporary generated vault only, no real links or personal desktop interaction. All eight Rust source blob hashes matched between platforms and the published revision; detached Linux qualification tree clean at 9d94825daec6e7e6da27d1c64bbf29cd6910e170. New test wired into manual X11 workflow. See benchmarks/desktop-guided-links-20261129.txt. Current Rust CI 46257551825: in_progress; 4/16 success; 0 failure.

Recovered previous verified Linux f00d428 package after correcting missing ldd report location (build succeeded, first packaging failed, retry exit0). $HOME/IntraLink-candidates/x11-spatial-presentation-20261129/package/intralink-0.22.0-linux-x64-x11-input-f00d4288b89c-candidate.tar.gz; 8837749 bytes, SHA256 077df3f9fd78df8121082468df2707d0979e6addb8cac2420710340dfaaacb9d; 717 verified payloads. Previous Windows combined candidate 144860b preserved. No release package for new grouped-home revision yet. Legal notice provenance and signing remain open.

Android is explicitly unavailable. Do not access, build, install or test it until the owner makes it available; preserve Preview.25.

Next: test owner-operated real physical Windows/Windows and Windows/Linux pairing, capture, input and KVM, lock/minimize/stop and mixed monitor layouts. Refine visible per-device/session status and contextual failure guidance without network probing or claiming presence from saved pins. Native WAN needs explicit owner-trusted Iroh HTTPS origin; no invented service or relay fallback. Qualify actual simultaneous 2-8 devices, single-owner acknowledged release and handoff, sustained physical 1080p60 with measured latency and resource usage. Verify new exact-source Release builds/packages and hosted CI; preserve current candidates. No production promotion before physical acceptance and signing.

## 2026-11-29 - X11 physical KVM presentation regression resolved in isolated tests

Functional revision f00d4288b89ca9d9fd80fe6b3fd7657554e11be1. Starting main d3d5252441784a72782ee7c6061c8cb797661eb2. Previous combined candidate 144860b is preserved. Do not restart the project or restore an older source. All prior Rust CI runs 46246854953, 46246434300, 46246356692, 46245271238 and 46244695750 completed successfully.

Root cause reproduced on the Linux ProLiant: the 100ms local motion watchdog closed the fullscreen physical KVM surface after 121.692ms and 104.566ms poll gaps, while owner 1 was active; subsequent xdotool saw BadWindow. This was a presentation cost issue, not proven transport failure. Diagnostic full local paint/presentation ~94-101ms. Typed native pixel-row packing reduced observed full cost to ~46-60ms; exact channel masks and byte order retained, unused alpha zero. Final code uses checked dirty-rectangle uploads for animation-only frames, reusing staging pixels and complete offscreen pixmap. Full state changes still draw the full panel. No unsafe, new dependency, wire change, Windows runtime change, Android runtime change or relaxation of watchdog/ACK/consent. SAFE stop notice appears only after confirmed release/no owner.

All ten changed Rust file blobs matched between Windows permanent tree and tested Linux qualification checkout before commit. Windows full strict Clippy + 168 ordinary app tests (21 ignored) and 33 Python passed (PID 16260). Linux strict adapter/app Clippy, 12 ordinary adapter +11 native Xvfb adapter +148 ordinary app +121 standalone media tests passed (PID 465295). Combined CLIENT 2 and BASE 3 explicit Xvfb tests passed. Three final independent Xvfb physical traversal runs passed with original canonical first-entry/owner release assertions. Full max local panel ms 51.964/51.634/54.693; partial max ms 2.595/3.030/3.264, 17/17/18 dirty updates, max 7921 pixels each. Native rectangle pixels/neighbors/repaint persistence and rejected invalid/partial-before-full validated. These are debug local UI metrics, not real cross-device input/network latency, sustained 1080p60 or physical hardware certification. See benchmarks/x11-spatial-presentation-20261129.txt.

Exact Linux candidate status: Exact detached f00d428 on ProLiant, PID 469992: final full-feature strict Clippy completed; optimized Release and packaging command still running at observation, no candidate hash or success claimed. Verify the existing process result and exact archive before counting it; output directory $HOME/IntraLink-candidates/x11-spatial-presentation-20261129. Previous artifacts preserved.
Current Rust CI 46255820504: in_progress; 4/16 success; 0 failure
Preserve previous Windows verified candidate 144860b; no need to replace a candidate just because the Linux-only source changed. Legal notice review/signing remain open.

Android is explicitly unavailable until owner makes it available. No Android contact, install, build or test this cycle. Preserve existing Preview.25.

Next priorities: refine grouped graphical home and actual action/error guidance; grant management and safe revocation; physical two-Windows and Windows/Linux owner-operated GUI pairing/capture/input/transfer including lock/minimize/stop and mixed monitor geometry. Use existing v13/input3 and single-owner ACK engines, no duplicate stacks, no global hooks or bypass. Test 2-8 real or isolated authenticated devices as appropriate, distinguish fixtures from physical acceptance. Native WAN requires an explicit owner-trusted HTTPS Iroh origin; do not invent or use silent relay fallback. Measure sustained real 1080p60 and resource/latency metrics end-to-end. Continue exact CI and candidate inventories, preserve all existing artifacts and signed distribution gates.

## 2026-11-29 - Combined graphical BASE/CLIENT, explicit spatial KVM

Functional commits 9f0fefc8e9b5ddfe87c3660a20851b6707833249 and 144860b9c2fc9d797eb226a822eec8f33280751e (the latter shares the guided receiver profile on X11; no Windows source change). Check actual HEAD and origin/main; do not restore an earlier checkpoint.

Implemented: the role-aware home exposes Control Devices and Allow Control in full Windows WGC/input and native X11 builds. Reuse existing combined engines rather than duplicate transport/capture/input. Explicit private LAN, direct native P2P and native spatial BASE (2-8 CLIENTs) selection, standard/alternative input port and full pin/route/origin review; native never retains an address fallback. Reopen/authenticate under both existing capability leases, compare identity/role, discard password. v13/input3 Compact, 1080p60 ceiling, independent SCREEN/INPUT approval and stops, SAFE start and fresh ARM, reviewed current display binding and existing KVM single-owner ACK rules. Windows combined CLIENT uses active input desktop guard, nonrenewable UI-pulse expiry and sampled UI-loop stall guard. No dependencies or protocol changes. CLI terminal checks preserved. Hybrid home with more than five actions is paginated; refine UX in next cycle.

Windows full strict Clippy PID 24052 exit0; portable and workspace strict Clippy, fmt, 168 regular tests (135+26+1+6; 21 ignored), five explicit generated native combined tests, 121 standalone media tests and 33 Python tests PID 31336 exit0. Windows source tested at 9f0fefc; X11-only correction does not affect that build. Linux initial exact 9f0fefc strict Clippy failed unused guided view_mode; fixed by reusing the common profile in X11 production. Linux exact 144860b9c2fc9d797eb226a822eec8f33280751e PID 434729 exit0: fmt, strict Clippy, 147 regular tests (120+17+6+4; 14 ignored), 121 standalone media tests. Isolated Xvfb on actual Linux machine PID 437914: 2 combined CLIENT tests passed (actual generated X11 root and approved XTEST fixture, independent stop orders including routed), ordered BASE/binding and spatial review passed; physical-edges fixture FAILED BadWindow X_GetWindowAttributes. Fresh isolated retry PID 438677 failed same BadWindow. Preserve failure, do not declare X11 physical traversal qualified; instrument the fixture driver and actual native phase stop reasons, investigate stale window handles or premature stop and fix demonstrated root cause without weakening consent, deadlines, ACK or assertions. Do not execute input tests on the personal desktop.

Windows optimized build PID 23676 exit0 (3m27s); exact revision 144860b9c2fc9d797eb226a822eec8f33280751e cargo rebuild/fingerprint check and package/independent verifier PID 26748 exit0. dist/desktop-guided-combined-windows-20261129/intralink-0.22.0-windows-x64-144860b9c2fc-candidate.zip. Archive SHA256 4f9ed9381e56a21f0cf109965d829e2d44005aee1b9a781e6c1aff27d77cde06; 8277055 bytes. Binary SHA256 81f16f8f39402a05520bb3dbef4eae08bb909070122f66e7011746c9dd326dfb; 17806336 bytes. 630 verified payloads / 631 entries, 326 dependencies. Reused verified notices because dependency graph and Cargo.lock unchanged. Legal enum-assoc/drm-fourcc review and signing remain open. Previous CI 46245271238 and 46244695750 completed success; new 46246356692 7/16 success no failed and 46246434300 3/16 success no failed at observation, both incomplete.

Android physical test device explicitly unavailable for a time at owner's request. Do not access/test/install Android until owner makes it available. Preserve exact Preview.25 (220025) and previous evidence, no source/APK changes this cycle.

Next: diagnose/fix Xvfb physical-edge regression on isolated display; improve grouped home, route guidance/error states, grant management and native platform safety without expanding permission. Test graphical BASE/CLIENT flow with independently approving owners; physical Windows/Windows and Windows/Linux input/capture, lock/suspend/visibility/stop and mixed layouts. Native WAN requires owner-trusted HTTPS Iroh origin; never invent an origin or silently fall back. Validate up to 8 devices, actual release/transfer, real current display binding, long-duration 1080p60 pipeline metrics. Continue exact source CI and signed distribution gates; no production promotion. See benchmarks/desktop-guided-combined-kvm-20261129.txt.

## 2026-11-29 - Guided native CLIENT screen, local qualification and next gates

Functional revision: `78d543786d35fd2522bd4ed56ed26aeb0bb67948` (published to main). This checkpoint supersedes earlier desktop status and candidate references; older historical entries are preserved. Check actual HEAD and origin/main before editing. Desktop 0.22.0 development preview and Android Preview.25 remain unchanged in version.

Implemented: full Windows desktop (WGC + input-preview features) CLIENT/HYBRID home now offers Share My Screen / Internet Direct P2P when an inbound BASE pin exists. Separate explicit canonical HTTPS origin review, fresh vault lease/review, full identity and actual primary monitor identity/geometry, fresh v13 DisplayBinding nonce after approval. WGC-only guided native route, no implicit capture fallback. Reused share_runtime LAN/CLI pipeline with explicit ShareRoute, Iroh direct admission and screen-only ALPN. A sampled Windows OS input-desktop visibility guard and one-second latched UI pulse stop sharing on observed loss; never treat sampled checks as atomic lock/suspend guarantees. No input authorization or new dependency versions, no Cargo.lock change. Existing LAN, relay, Tailnet, native CLI and combined engines preserved.

Evidence: benchmarks/desktop-guided-native-client-20261129.txt. Windows strict Clippy workspace/portable/full, 163 regular Rust tests, 4 explicitly executed graphical tests, 121 standalone media tests and 33 Python tests passed. Linux exact detached revision Rust 1.96.0, isolated sysroot, strict Clippy desktop-preview,input-x11-preview, 142 regular Rust tests and 121 standalone media tests passed (14 default ignored); PID 423547 exit0. Previous CI 46242387700 and 46241782203 both completed successfully (16 jobs each for the prior functional/checkpoint revisions). Current CI 46244695750: in_progress; 9/16 success; 0 failure; conclusion=.

Actual Windows BASE to Linux CLIENT private LAN fixture used prior optimized paired_network_acceptance binaries and ephemeral pins, not the new GUI or real capture/input. Both exit0, 60 generated 1920x1080 frames / 124416000 pixels, 45276 bytes, 2.118s, 17 ordered memory input records; input ACK after video ended; 12 ACK samples p50 4.172ms, p95 36.284ms. Not sustained 1080p60, physical OS injection or real WAN. Android installed Preview.25 revision 09e6ab31672527d98e944c0d375a5b1730e6ca13 verified on authorized API36 ARM64 device; shared-consent passed, canvasLifecycle refused because no visible local window (device Dozing), exit1 and remaining cases not run. Do not claim all Android tests passed; retry with owner explicitly making test window visible. No wake/unlock, accessibility grant, consent bypass or APK changes.

Exact Windows release status: PID 35552 exit0 (optimized, 5m54s); PID 5128 exit0 package and independent verifier. dist/desktop-guided-native-client-windows-20261129/intralink-0.22.0-windows-x64-78d543786d35-candidate.zip; archive SHA256 b7a149665a9efd0e429df0493cc7af1676c2b4ae5b3834227ca5e800e444acea, 8258638 bytes; binary SHA256 36e91bac31d3f69f97c10627b05b2ad1b7b4d46208c96d83bb0d70df85477900, 17760256 bytes; 630 verified payloads, 631 entries including manifest. Candidate only, not production signed.
Inventory 326 dependencies, 599 notice files; existing enum-assoc 1.4.2 notice provenance review remains. Linux drm-fourcc review and signing/production qualification remain open.

Next priorities, ordered by dependency:
1. Integrate existing combined CLIENT and BASE session engines (client_host, client_host_x11, control/control_x11, client_media, client_dashboard, shared_route, workspace_worker, input_ui, topology_store) into the same GUI; preserve independently reviewed screen/input leases, separately visible states/stops, bound-display freshness, authorization and revocation. No duplicate capture/control engine and never infer input authority from screen authorization.
2. Implement and validate equivalent X11/portable visibility and active local desktop guards before exposing guided native host there. Qualify real physical lock/suspend/minimize, topology/monitor change, stop before/after connection and loss of direct path. Prefer real explicit backend selection. Windows native host currently deliberately uses primary WGC only.
3. Simplify graphical onboarding/device selection/connection without pretending saved links are online. Finish spatial management of up to 8 selected devices, real independent per-device state, monitor edge crossing, focus ownership, independent combined and input-only sessions. Reuse current topology and KVM engines; test actual device switching.
4. Real native WAN test requires operator-supplied trusted HTTPS Iroh rendezvous and owner-approved sessions; never invent an origin or silently use relay. The second authorized Windows is online but repository/candidate not located in the checked D: root/Documents and it is on a different private subnet; establish approved route and transfer exact verified candidate, without global network/firewall changes.
5. Resume Android visible-window canvas and MediaProjection with explicit local permission, app foreground/lifecycle and revocation, real independent stops. System input capability requires an official permission mechanism and separate explicit consent, not canvas proof. Preserve current Preview.25 until actual Android code change and validation.
6. Sustain and measure physical 1080p60 (not merely negotiate it): source/capture, encode, transport, decode, presentation, CPU/GPU, drops, p50/p95 latency, long duration and simultaneous devices. Keep bounded queues/credit, immutable frames and authenticated transport. Document repeatable fixtures versus physical measurements.
7. Complete CI for exact functional SHA, package verification, licence provenance review, UX accessibility and production security/qualification. Commit/push organized changes only after validation and update this handoff.

Read the full current consolidated super prompt, relevant source and docs. Historical handoff files are very large; read in bounded ranges rather than one truncated aggregate output. Use D:\IntraLink as the only source tree on the main Windows; D:\IntraLink-validation-v020\target is build cache. Linux uses the existing detached qualification checkout and pinned sysroot. No private addresses, user vaults, credentials or tokens in commits.

## Mission

Continue the existing Rust project in `D:\IntraLink`. Build a secure, efficient, cross-platform owner-authorized remote workspace with direct encrypted connections, independent active device sessions, fullscreen/local monitor switching, and a measured goal of sustained 1080p60. Do not restart or duplicate the project. The current source version is 0.22.0 (development preview), not production certified.

Use the available authorized development connection (Remote Desktop Commander on the Windows host, or local tools if available). Discover the actual device and tool permissions. Use the existing repository and dependency cache; do not bypass endpoint permissions or user approval. Work in English/UTF-8, keep modules focused and under 800 lines where practical, avoid hardcoded secrets, mocks presented as production features, silent fallback, suppressed warnings, and unnecessary dependencies. Keep portable code safe Rust; document and review native FFI in its isolated crate.

## Read before editing

Read README.md, CHANGELOG.md, docs/APP-VALIDATION.md, docs/ROADMAP.md, docs/ARCHITECTURE.md, docs/SECURITY.md, docs/DESKTOP.md, docs/WORKSPACE.md, docs/HARDWARE.md, docs/PERFORMANCE.md, docs/BUILD-VALIDATION.md and the relevant source. Check the current actual tree, lockfile, build toolchain and available physical devices. The original extracted tree had no Git metadata; do not assume a commit exists, rewrite history or create a duplicate workspace. Older verified executables and locked-source archives are in dist; preserve them. D:\IntraLink-validation-v020\target is the reused Cargo build cache, not the active source. Do not stop unrelated compilation processes.

## Existing architecture

- intralink-core: versioned media/credit protocol, safe Compact/Tiles/JPEG primitives, pacing, workspace policy, immutable presentation surfaces, telemetry, color conversion.
- intralink-transport: Iroh direct-only authenticated QUIC, pinned identities, distinct ALPNs, bounded receipt credits and independent workspace sessions. No implicit relay or privilege escalation.
- intralink-vault: password-encrypted identity and directional grants, authenticated atomic saves, invitations and replay protection, local revocation.
- intralink-d3d11: optional native COM boundary; checked texture dimensions, format, device and mapped pitch; scoped unmap; retained staging and GPU video-processor resources.
- apps/intralink/src/desktop: Host sharing (still XCap full-display path), viewer/workspace, shared CPU encoder/decoder, SIMD aspect-preserving resize, local WGC fixture diagnostics. Up to eight independently managed paired device slots; adaptive foreground/background or all-live, F1–F8, Tab overview, F9 toggle, F10 mode, F11 fullscreen, F12 local display. This is view-only. Do not conflate local monitor switching with remote monitor selection.

## Latest implementation

`crates/intralink-d3d11/src/latest.rs` retains the most recent WGC GPU surface independently of capture requests. `scale.rs` now uses that surface directly as the processor input view. `apps/intralink/src/desktop/wgc_check.rs` uses coalesced wake notifications, monotonically increasing observed generations, readback only when requested, and bounded local cancellation checks. It does not invent a repeat when no native update is observed. `media_check.rs` and `main.rs` expose `desktop-static-check` for an owned two-state test window and distinguish native callbacks, readbacks and no-new-sample polls. See the appended validation evidence below; source changes are not automatically production capabilities.

Previous measured local results (different short fixture runs, not remote streaming): GDI original 1080p Compact 1.81 samples/s; WGC 23.19/s; paired reusable-staging run 36.88/s vs 26.37/s; strict D3D11 scaling 48.14/s (47.07 changed/s) vs 33.11/s with CPU scaling. Previous 540p GPU scaling offered no meaningful throughput gain. Strict GPU mode reduced unpadded 1080p readback data by 66.9%, but increased Compact payload size in that fixture. Keep both paths explicit until controlled comparisons justify policy. No claim of PCIe bus measurements, zero-copy encoding, physical streaming or sustained 60 FPS.

## Next work in order

1. Complete/confirm the latest local validation and review native ownership, mutex/COM context serialization, callback failure propagation, geometry/device loss, idle GPU overhead, bounded cancellation and cleanup. Use the generated-window test for automated diagnostics. Do not run screen capture against unrelated apps or private desktops; actual full-display acceptance requires a visible, local owner-authorized test session. Avoid endlessly rebuilding the same diagnostics when evidence already passes.
2. Integrate a persistent read-only WGC Host backend into the existing authorized session flow, preserving the interactive terminal, vault/grant, independently verified identity, exact locally selected monitor, local approval and visible stop indicator. Start capture only after authorized protocol negotiation and fresh local approval; keep the native indicator. Verify exact monitor identity/geometry and deny ambiguous selection, device changes or expired authorization. Do not auto-switch capture backends, restart sessions silently, accept background access or weaken local cancellation. Design explicit first-frame/idle/no-update semantics, and ensure only a delivered generation can become a repeat. Do not treat silence as proof of a healthy static screen. Test rejection, cancellation, disconnect, frame starvation, suspend/resume, monitor loss and geometry changes. Keep production Host integration pending until owner-controlled physical testing succeeds.
3. Develop an isolated GPU RGB-to-NV12 path with explicit BT.709 limited-range metadata and format capability checks. Use actual synthetic frame round-trip tests (color vectors, pitch, dimensions, error cases). Then assess real hardware encoder/decoder availability on installed NVIDIA RTX 3080 Ti Laptop GPU and Intel Iris Xe; prioritize verified NVENC/NVDEC and Quick Sync, then AMD AMF/VA-API, VideoToolbox and MediaCodec as physical devices become available. Negotiate versioned codec capabilities explicitly and test malformed input, resource bounds, cancellation and decoder resynchronization before sending a new wire format. No fake hardware acceleration or silent CPU fallback.
4. Measure the complete pipeline, not just configured FPS: static/text/motion profiles, 540p/720p/1080p, 30 and 60 FPS, actual changed frames and presentation, p50/p95/p99, CPU/GPU/RSS, network bytes, latency and stop time. Run controlled comparisons and multiple repeats with real physical paired devices and consent; keep encoded deltas ordered. Evaluate GPU-resident scaling/encoding and minimize copies, not at the expense of correctness. Goal sustained 1080p60 with efficient adaptive and all-live three-device operation.
5. Complete product features in controlled order: explicit session-scoped keyboard/mouse authorization with visible local revoke/stop and least privilege; authorized remote monitor selection; live session revocation, native key storage and capability audit; direct NAT traversal without hidden relays; supported Windows/Linux/macOS and Android/iOS adapters respecting OS consent and platform restrictions. File/resource/audio features need separate permissions and tests. Complete UI/UX, accessible fullscreen workspace, installation, signing, CI/platform matrices, documentation and independent security review. Do not present the preview as production-ready.

## Validation commands (PowerShell)

```powershell
Set-Location -LiteralPath 'D:\IntraLink'
$env:CARGO_TARGET_DIR='D:\IntraLink-validation-v020\target'
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --features intralink/wgc-preview,intralink/resource-monitor -- -D warnings
cargo test --locked --workspace --features intralink/wgc-preview,intralink/resource-monitor
cargo build --locked --release -p intralink --features wgc-preview,resource-monitor
cargo clippy --locked --workspace --all-targets --features intralink/desktop-preview,intralink/resource-monitor -- -D warnings
```

Use the actual freshly built Release executable, not an old executable with the same version string. Local diagnostics:

```powershell
& "$env:CARGO_TARGET_DIR\release\intralink.exe" desktop-check
& "$env:CARGO_TARGET_DIR\release\intralink.exe" desktop-static-check --height 540
& "$env:CARGO_TARGET_DIR\release\intralink.exe" desktop-static-check --height 1080 --gpu-scale
& "$env:CARGO_TARGET_DIR\release\intralink.exe" desktop-media-check --height 1080 --samples 180 --codec compact --wgc --gpu-scale
```

Record exit codes and raw logs in benchmarks, update documentation and changelog, preserve previous builds, and create a verified locked-source ZIP and SHA-256 manifest in dist. No unnecessary remote changes or background services. Stop when a real environment or consent gate prevents further validation; explain precisely what is blocked and what remains unverified.

## Validation evidence of this handoff

See docs/APP-VALIDATION.md and the latest benchmark logs for the final execution results. The previous fully verified baseline was 120 tests and the latest source introduces a static-marker regression test. The most recent Rustfmt and Clippy passed. Do not infer the final build or native diagnostic result from source implementation alone.

Observed final workspace test result: 121 passed, 0 failed. The strict WGC-feature Clippy gate passed, as did Rustfmt. The Release compilation is still running (Remote Desktop Commander terminal PID 34904) at handoff due to concurrent Rust workloads; inspect its exit status before running the new commands or packaging a new binary. The last fully verified executable remains dist/intralink-windows-x64-gpu-scale-preview.exe. The latest source adds the GPU mailbox and static diagnostic but neither has been validated in the native Release executable yet. Do not label the old binary as the new build. The initial remote command validation timed out, then the normal retry succeeded; no permission changes were made.

## Continuation: native mailbox verification (2026-11-26)

PID 34904 finished successfully. The first native static trials failed marker checks, while the moving 1080p GPU trial reached 54.57 native readbacks/s and 53.34 changed records/s. A revised interior-marker fixture passed both scaled and unscaled 1080p static tests (two readbacks, no idle readback bytes) but repeatedly failed 540p at the initial marker: native RGBA [174,174,81] instead of [224,208,64]; strict GPU scaling also showed a blended marker [197,190,73]. This is resolution-specific and not solely caused by the GPU scaler. Exact cause of the native color difference remains unproven. The current fixture instead uses large constant-color quadrants with the established palette; both top colors and both lower colors must match exactly, and the opposite state must fail. The new lifecycle check tests local cancellation before readback, actual WGC Closed event after the owned fixture exits, and rejects readback after closure and stop. Previous archives/binaries are retained; the two intermediate unqualified binaries are explicitly named accordingly. See the raw benchmark logs.

Before Host integration: XCap 0.9.10 Windows `id()` truncates the raw HMONITOR to u32; WGC exposes `as_raw_hmonitor()` and device_name. Do not cast an arbitrary CLI number to a native handle. Enumerate and require a unique exact representable handle and matching device name/dimensions; revalidate after local approval and before starting capture. The pinned windows-capture 2.0.1 adapter recreates the frame pool on a size change, skipping the old-size frame; subsequent changed dimensions must end the session, not silently restart sharing. Its Closed event sets halt and calls the handler. The app serializes its own immediate-context operations through the handler lock; native driver removal and actual multi-display topology changes still need controlled testing. Current v7 receiver has a five-second read deadline and Repeat is a verified prior image, so event silence cannot be represented as a fresh frame. Design an explicit no-update/heartbeat state or independently verified liveness policy before switching the Host backend. Preserve explicit approval and local stop, and never infer capture health from notification silence.

### Latest continuation checkpoint — mailbox lifecycle
The final revision passed formatting, strict Clippy for WGC/resource-monitor and desktop-preview/resource-monitor, and all 121 tests. Release build and the three required native diagnostics were started as a single gated terminal process (PID 35568). Inspect this process and its native log before repeating compilation. The previous 1080p static passes belong to the intermediate binary, not the final revision. Physical monitor geometry/device loss and Host integration are still open. Do not reset the shared GPU or capture the user's real desktop without an explicitly approved test session. Keep previous dist executables intact.

### Final result of PID 35568
Finished successfully (exit 0, runtime 193.33 s); no build remains pending from this terminal. All three required native diagnostics exited 0. The final executable is 14,392,320 bytes (17:09:06 local); do not confuse it with either unqualified intermediate binary. Static 540p and 1080p GPU checks passed, 180-sample motion check passed at 53.73 capture FPS / 53.14 changed FPS. The remaining Priority 0 items are native geometry/device-loss behavior and stress verification of context synchronization; do not treat reviewed error paths as physical validation. Then integrate an explicitly selected WGC backend into the existing consented Host and qualify it with a real authorized peer. No previous binary was overwritten.

## Native geometry/ownership checkpoint

The current source adds native immediate-context protection, stronger COM device/context identity checks and removed-device queries; `desktop-geometry-check` exercises real synthetic texture round-trip and foreign context/device/texture rejection, then an explicit resize of only the generated child and WGC callback failure/stop. Build PID 19272 runs fmt, both strict Clippy gates, full tests, locked Release, geometry, 540p/1080p static and 1080p motion checks, in order. Read its output before rebuilding or using a new executable. GPU reset/physical removal and physical monitor mode changes must be separately scheduled on an owner-authorized isolated device; never disrupt concurrent workloads. The production Host remains unchanged in this revision. Its next wire change must distinguish absence of a new frame from a verified identical frame; v7 cannot express that state and its receiver times out after five seconds without records. Maintain explicit local consent and visible capture indicators.

### Geometry checkpoint completed
PID 19272 completed successfully. All four native diagnostics passed, 121 tests and both strict Clippy gates passed. New Release binary: 14,431,232 bytes, 17:18:57 local. Native geometry change was rejected in 47 ms with one initial readback. Actual device loss and physical display changes remain untested. The next engineering gate is explicit no-update semantics in the media protocol and its tests; no WGC Host is yet active.

## v8 / explicit WGC Host checkpoint

The geometry revision completed successfully and was packaged as `dist/intralink-windows-x64-geometry-preview.exe`, `dist/intralink-0.22.0-geometry-locked-source.zip`, and `dist/SHA256SUMS-geometry.txt` (118 source files verified). Source now has v8 wire no-update semantics, explicit WGC Host selection and per-session viewer last-frame status. The old v7 executable is not compatible with the v8 desktop ALPN. Vault and probe are unchanged. The snapshot backend remains default; no silent fallback, auto-restart or unattended mode. WGC monitor enumeration rejects unrepresentable/ambiguous handles and checks approved name, geometry, origin and rotation. The 15-second no-observed-readback watchdog deliberately fails closed, even for genuinely idle sources. The local UI notice does not prove capture health. All code is in the canonical workspace; no new dependency versions.

PID 30988 runs the current final gate. Inspect it before repeating any compilation or publishing a binary; only package after verified completion and all fixture exits are zero. New tests cover no-update sequencing/decoder bypass and rejection before the initial frame on both peers, display identity/backend policy, no-update notice timing and banner scratch reuse. The WGC Host source is integrated but physical full-display/peer operation is not validated. Next: qualify the real read-only Host on a disposable locally approved display with a paired controller, including refusal, remote disconnect, local stop, idle notice and watchdog, monitor change, lock/suspend and adapter loss. Do not use the user's real desktop or reset the shared GPU to bypass the consent/test gate. Once this gate is satisfied, proceed to isolated GPU BT.709 limited-range NV12 and real hardware encode/decode diagnostics; do not spend more iterations reimplementing the same fixture.

The v8 source passed all 128 automated tests, formatting and both strict Clippy gates. The last verified executable remains the geometry-preview v7 binary until PID 30988 completes and all its native fixture checks pass. Use the explicit Host capture option only in a local authorized test session; no qualification of real WGC full-display streaming has been performed. Do not overwrite prior artifacts or infer the new executable's validity from the test suite alone.

### v8 Release gate completed
PID 30988 completed with exit 0; 128 tests, both strict Clippy gates, Release build and all local fixture diagnostics passed. Preserve this exact binary (14,485,504 bytes, 17:36:33). Physical consented WGC Host streaming is still unqualified. GPU color conversion can be developed independently with synthetic surfaces and no remote session or GPU reset.

## GPU NV12 continuation

The v8 revision passed all 128 tests, Release, strict Clippy and local fixtures; preserved dist/intralink-windows-x64-wgc-host-v8-preview.exe, dist/intralink-0.22.0-wgc-host-v8-locked-source.zip and SHA256SUMS-wgc-host-v8.txt (122 files verified). GPU NV12 source now uses a shared D3D11 video processor with exact color-space negotiation, even planar layout, borrowed retained NV12 output and real RGB/NV12/RGB diagnostics. Debug validation passed Intel Iris Xe and RTX 3080 Ti Laptop GPU; both explicit Intel DXGI entries also passed after index-based selection, without assuming separate physical GPUs. Vendor mismatch and software selection failed as required. Hardware video encoding/decoding and physical full-display authorization/streaming are not yet tested. Next: final Release gate and native encoder/decoder implementation and real synthetic round-trip validation, then authorized end-to-end physical sessions. Do not claim production readiness from these diagnostics.

The final automated gate passed 129 tests, fmt and both strict Clippy feature combinations. Release and local native fixtures are executing under PID 25216; check that exact process before rebuilding. External FFmpeg feasibility established H.264 NVENC/NVDEC and QSV adapter 0 with CPU NV12, 60/60 generated frames per successful path. QSV GPU upload failed texture allocation and adapter 2 failed MFX session creation. Native Rust encoder/decoder integration, GPU surface lifetime and cross-adapter synchronization, versioned codec negotiation and physical authorized network sessions remain pending. Raw logs: benchmarks/nv12-build-gates-20261126.txt and benchmarks/hardware-codec-feasibility-windows-20261126.json.

### NV12 Release gate completed
PID 25216 exited 0. All 129 tests, strict Clippy, formatting, Release and six native fixture checks passed. Exact Release: 14,533,120 bytes, 17:44:00. Preserve as the NV12 preview. Native encoder/decoder integration is next; NVENC/CUVID feasibility passed, QSV requires exact adapter 0 and separate GPU surface allocation validation. No sustained 1080p60, production or physical session certification.

## Native NVIDIA encoder continuation

Added an optional Windows nvenc-preview feature, pinned mini-nvcodec 0.1.0 and libloading 0.9.0 (mini-cuda 0.1.1 transitive), native System32-only SDK 13.1 loader, direct same-device NV12 resource registration and synchronous bounded H.264 encode in crates/intralink-d3d11/src/nvenc.rs, synthetic diagnostic in nvenc_check.rs. No remote integration or NVDEC implementation yet. The full strict Clippy gate with nvenc-preview and resource-monitor passed. PID 2284 builds the Debug app and runs initial 540p hardware check. Inspect actual results; do not infer success from lint or compile. Prior NV12 Release is preserved. Next validate native 540p/1080p clips, actual decoding/frame content and color metadata, clean teardown and rejection paths, then native NVDEC and bounded versioned codec negotiation.

### Native encoder and decoder checkpoint

The NVENC source now has a verified native H.264 synthetic output path; native NVDEC is also implemented in nvdec.rs and nvdec_driver.rs, matching CUDA and D3D11 adapter LUID, checking native clean decode status and bounded geometry/pitch/timestamps, verifying six sampled rows. Debug native round trip passed 6/6 540p and 180/180 1080p, max sampled YUV error 1; external CUVID also validated native clips and exact metadata. Driver hwEncodeStatus=2 is recorded, not interpreted as NVENCSTATUS, and remains a production-review item. Both SDK driver APIs load from System32; the binding crate's default loader is not called. No new wire format or real display streaming yet. Final gate PID 21788 runs formatting, three strict Clippy variants, tests, Release and native codec/NV12/WGC diagnostics. Inspect process and preserve exact prior binary until complete. Next: versioned bounded H.264 access-unit negotiation, strict keyframe/sequence/resynchronization and malformed-input tests; then connect the native encoder to a locally authorized Host only on supported same-device capture, and native decoder to the ordered viewer/presentation surface. Review cancellation-safe asynchronous encoding and decoder resource lifetimes. WGC's default capture device was Intel; cross-adapter GPU transfer or same-adapter capture must be explicitly designed and measured, never assumed. QSV, physical multi-device and platform qualification remain pending.

### Native NVIDIA Release gate completed (2026-11-26)

PID 21788 completed with exit 0. Formatting, all three strict Clippy feature configurations, 130 automated tests and locked Release build passed. The exact Release executable is 14,614,016 bytes, timestamp 17:59:01 local. Native codec fixture results: 540p 60/60, 720p 60/60, 1080p 180/180 submitted/decoded/display callbacks, with zero encoder CPU pixel readbacks and sampled YUV error at most one. 1080p conversion + encoding p50/p95/p99 3.151/3.732/4.049 ms; native decode map/sample p50 2.076 ms. Wrong Intel adapter rejected as intended. NV12 1080p and WGC static/motion regressions passed; the latter observed 55.05 capture FPS on the local synthetic fixture using Compact mode, not the new H.264 path. Independent Release ffprobe and CUVID checks also passed 6/6 540p and 60/60 1080p with exact H.264 High, BT.709 limited-range metadata and sampled YUV maximum error 0/1. Raw logs: `benchmarks/nvenc-nvdec-build-gates-20261126.txt`, `benchmarks/nvenc-nvdec-release-windows-20261126.txt`, `benchmarks/native-codec-verify-script-release-20261126.json`. The opaque encoder hardware status remains 2, recorded and not interpreted as an NVENCSTATUS; independent validation passed but production interpretation remains unresolved. No live remote session, actual desktop capture, cross-adapter transfer, native QSV, v9 wire integration, actual decoded-frame presentation or end-to-end 1080p60 certification. Preserve this preview independently of prior binaries.

## H.264 v9 transport and precise pacing checkpoint

Implemented `crates/intralink-core/src/h264.rs` with exact H.264 profile, bounded access-unit envelope, Annex B/AUD/parameter-ID/single I/P slice checks, IDR cadence and independent coded sequence. Native decoder security is not implied by these partial syntax checks. `crates/intralink-transport/src/desktop.rs` now shares the bounded v8 engine with isolated `intralink/view/9-h264`; v9 binds only loopback, pins peer identities, checks a 12-byte exact profile offer/echo before capture, validates both ends and rejects malformed packets before consumer/ACK. Existing v8 ALPN/request/config/codecs preserved. `desktop-h264-check` generates native H.264 access units locally, transfers over real direct QUIC with fresh temporary endpoint identities, compares exact received bytes, then decodes only the generated fixture on the original NVIDIA device. No live monitor capture or actual renderer; no arbitrary network data reaches the native decoder. 6 core and 6 transport tests passed, plus an additional early-wait rejection regression and CLI process smoke tests added for the final gate.

Debug initial CLI stack overflow persisted after boxing transport futures; fixed by synchronous main parsing and per-command lazy runtime/boxed future creation. Debug --help then passed and actual native H.264 loopback passed all 300 generated frames across 540p/720p/1080p. Standard 1080p pacing 31.61 FPS vs explicit private Windows high-resolution timer 57.16 FPS, identical 180 frames and 160004 envelope bytes. New native timer is one unnamed waitable timer on a joined worker, no global timer resolution setting or busy spin. Normal desktop v8 stays on the standard timer; diagnose separately before adoption. `hwEncodeStatus=2` remains a documented unresolved production review field. Final PID 33884 runs fmt/three Clippy variants/tests/Release and native checks. Read result before rebuilding or publishing. Next: complete SPS/profile and hostile-bitstream isolation/qualification, refactor native decoder output and cancellation into ordered presentation, design same-adapter WGC or explicit cross-adapter transfer (capture previously Intel), then authorized physical tests. Do not add H.264 to normal share/view CLI until those gates pass; no new privileges or silent fallback. QSV GPU input, physical multi-device and sustained 1080p60 still pending.

### H.264 v9 Release gate completed (2026-11-26)

PID 33884 completed exit 0 in 141.96 s. Formatting, all three strict Clippy feature combinations, 145 tests (30 app unit, 2 CLI process, 71 core, 3 D3D11, 26 transport unit, 2 multi-host integration, 11 vault), locked Release and all native diagnostics passed. Exact Release 14,873,088 bytes, 18:14:39 local. Precise timer native codec/QUIC loopback: 540p 60/60 at 55.77 wire FPS; 720p 60/60 at 58.15; 1080p 180/180 at 58.62, 3070.854 ms, 160004 envelope bytes. The 1080p standard timer comparison passed 180/180 at 32.12 FPS, 5603.580 ms, same bytes. Precise 1080p conversion+encode p50 2.897 ms, native decoder map/sample p50 1.688 ms, max sampled YUV error 1. The legacy WGC static and moving Compact fixtures passed; 54.76 capture FPS, 53.21 changed FPS, p50/p95 pipeline 12.078/26.989 ms. `Cargo.lock` is byte-identical to the previous NVENC/NVDEC archive, all modified Rust files are UTF-8 and below 800 lines. Raw log benchmarks/h264-v9-build-gates-20261126.txt; native output benchmarks/h264-v9-release-windows-20261126.txt. No pending compile from this gate. Actual v9 Host/viewer sharing, hostile native bitstreams, same/cross-adapter capture, native presentation, QSV and sustained physical 1080p60 remain unqualified. Keep normal sharing on v8 until these gates pass. Preserve previous artifacts.

## Explicit NVIDIA WGC and GPU presentation checkpoint

Implemented selected_wgc.rs with free-threaded WGC on the explicit NVIDIA D3D11 adapter (generated child only), raw texture/device checks, stable retained RGBA and direct NV12->NVENC. Native NVDEC fixture now verifies quadrant colors; new optional CUDA-D3D11 plane registration/copy and GPU shader/swap-chain presenter in cuda_planes.rs, gpu_present.rs and gpu_window.rs. New CLI desktop-wgc-codec-check --height 1080 --samples 180 --adapter-index 1 --present. Same-adapter app path works on this hybrid laptop, but internal OS compositor cross-adapter transfers were not measured; no physical display was captured. Normal v8 Host and isolated v9 loopback remain unchanged. Actual driver teardown crash 0xc0000005 nvdlistx.dll_unloaded initially persisted after retaining codec/interop DLLs and stopping WGC first. The successful revision explicitly releases swap-chain refs and flushes context before destroying HWND, and keeps WinRT apartment initialized through D3D11 device destruction. System32 module handles cached process-wide in driver_library.rs, native session resources explicitly released. Final repeated Debug presentation process exits 0 (540p x2, 720p, 1080p x2) and no matching new crash event. 1080p 55.71 and 55.60 local FPS, 180/180 Present submissions each, sampled RGB max error 3. Use native_wgc_codec_verify.py to require actual process exit, not merely printed passed status. PID 36112 runs final workspace/Release/fixture gates; inspect exact output before packaging or claiming Release success. Previous v9 artifacts preserved. Next: tighten hostile H.264 SPS/profile/slice validation and native decode isolation, wire an explicitly authorized physical Host/viewer to the selected-device capture and GPU presenter via bounded cancellable workers; test on actual devices and controlled networks. Source geometry change/closure and GPU device loss on selected-device path need separate physical/native stress tests. QSV, remote input, platform parity and actual 1080p60 certification remain pending. Do not enable arbitrary remote H.264 or remove local foreground consent.

### 2026-11-26 — Selected NVIDIA WGC + native GPU presentation: Release gate complete
- Canonical Release build (14,987,264 bytes) completed with exit 0; rustfmt, all three strict Clippy feature gates and 145 workspace tests passed. Cargo.lock unchanged.
- Actual child-process exit 0 in all seven WGC codec runs, including four DXGI presentation runs (480 total presented frames). 1080p presentation repeated: 180/180 frames at 56.14 and 55.02 local FPS, p50 GPU upload/shader/Present 0.715 and 0.757 ms, max sampled RGB error 3/255. No complete-frame CPU readback by encoder; diagnostic sample readbacks remain. Non-present 1080p: 180/180 at 54.70 FPS.
- Existing authenticated direct QUIC synthetic H.264 diagnostic: 180/180, 58.17 FPS. Static capture zero idle readback; geometry rejection passed. Complete gate exit 0. Earlier NVIDIA driver teardown failures remain recorded; corrected release order validated by actual process exits, not only printed markers.
- Evidence: benchmarks/wgc-selected-build-gates-20261126.txt, wgc-gpu-present-release-20261126.json, wgc-codec-release-20261126.json, wgc-selected-regression-release-20261126.txt.
- Artifacts: dist/intralink-windows-x64-wgc-gpu-preview.exe, dist/intralink-0.22.0-wgc-gpu-locked-source.zip, dist/SHA256SUMS-wgc-gpu.txt. Previous artifacts retained.
- Scope remains generated-window local diagnostics and separately pre-encoded loopback; no physical display sharing, untrusted AVC, network-to-GPU presentation, sustained real-network 1080p60 certification, or new input permissions. Next: complete H.264 parameter validation and decoder isolation, connect authorized physical Host and remote Viewer to validated GPU paths, validate controlled real-network session and cancellation/teardown; Intel/other platforms still pending.

## Restricted H.264 parameters and simultaneous live loopback checkpoint

The RBSP failing test was incorrect (00 00 03 80 is invalid); corrected fixture covers repeated legal escapes and all valid following byte values, simplified Clippy expression. h264_parameters.rs fully parses the deliberately narrow SPS/PPS profile (bounded EBSP/RBSP, exact level/DPB, geometry/crop, SDR color and timing, bounded refs and PPS feature flags). All native 540/720/1080 v9 pre-encoded fixtures passed and 9 core/7 H264 transport tests passed. Still not a complete AVC parser or isolation boundary. No arbitrary remote bitstream or physical monitor enabled.

Native wgc_codec.rs now shares capture/encoder code with the existing local test and a stream source. Private TrustedWgcPacket can only originate inside the fixture encoder. apps/intralink/src/desktop/live_h264.rs starts two dedicated native worker threads, after authentication requests capture, forwards the real H.264 wire copy via pinned direct QUIC loopback, checks exact origin token separately, then submits that token to the NVDEC+DXGI worker and acknowledges only after submit. Queues: one demand, eight origin tokens, one decode job; no dropped references. New CLI desktop-wgc-live-check --height 1080 --samples 180 --adapter-index 1; optional --cancel-after 30 stops only this diagnostic. Cancellation closes transport channels, stops capture before codecs, aborts decoder without EOS and joins both workers. Native calls can still block, so production process isolation remains required. Debug actual exits 0 on complete runs and cancellation at 1/10/30. Two final Debug 1080p runs presented 180/180 each, steady native-submit rate 58.73/58.44 FPS and overall including startup/teardown 49.75/49.39 FPS. No physical sharing. Added native_wgc_live_verify.py (checks actual exit, native stage counts and cancellation/teardown markers) and exact wire-origin unit test. Previous unlinked live_fixture.rs draft was not compiled or referenced; preserved byte-for-byte as dist/intralink-unlinked-live-fixture-draft-20261126.rs.txt and removed from active source to avoid duplicate implementation. Cargo.lock unchanged and all edited Rust files <800 lines. Final gate PID 31504, inspect exact result. Next: production decoder process isolation and full hostile-input qualification, actual locally consented Host/viewer adapters, physical controlled network and sustained 1080p60. Preserve earlier preview artifacts. Intel QSV, Linux/macOS/Android, remote input, monitor selection, keystore/revocation and other production capabilities remain pending.

### Continuous GPU/QUIC Release gate completed (2026-11-26)

PID 31504 finished with exit 0 (170.67 s). Formatting, all three strict Clippy feature combinations and all 149 workspace tests passed (31 app unit, 2 CLI, 74 core, 3 D3D11, 26 transport, 2 multi-host, 11 vault). Locked Release executable: 15,181,312 bytes, local timestamp 19:04:10. Cargo.lock byte-identical to previous validated archive; all modified Rust files remain under 800 lines. The live verifier passed all seven actual process runs. Continuous 540p 60/60, 720p 60/60 and two 1080p 180/180 DXGI presentations: steady decode-submit cadence 60.47, 60.04, 59.16 and 58.31 FPS; overall wire pipeline including startup and end 35.68, 39.12, 48.99 and 47.72 FPS. Two 1080p runs: demand-to-submit p50 6.094/14.686 ms, p95 14.860/21.180 ms; native GPU upload/shader/Present p50 0.865/0.907 ms; maximum sampled RGB error 3/255. All complete runs matched native origin and ordered receipts; no encoder full-pixel CPU readback. Cancellation after 1/10/30 submissions: actual exit 0, source delivered 3/10/30, viewer exactly 1/10/30, both workers joined. No further decode after the requested count. Three native pre-encoded H.264 v9 regressions passed at 540/720/1080, 1080p 180/180 at 58.36 FPS wire; 1080p local presentation 180/180 at 55.01 FPS; static zero idle readback and geometry rejection passed. Evidence: benchmarks/wgc-live-build-gates-20261126.txt, wgc-live-loopback-release-20261126.json, wgc-live-regression-release-20261126.txt. New preview artifacts in dist: intralink-windows-x64-wgc-live-preview.exe, intralink-0.22.0-wgc-live-locked-source.zip and SHA256SUMS-wgc-live.txt. Prior previews retained. This is a short, same-machine authenticated loopback with a generated window and separate trusted origin tokens; not arbitrary remote AVC, physical monitor sharing, scan-out timing, sustained real-network 1080p60 or production certification. Next priority is decoder process isolation and hostile-input containment before enabling locally authorized physical H.264 Host/Viewer. Driver failure/cancellation under hung native calls, multi-device physical qualification, QSV and other platforms still open.

## Supervised decoder process — Debug checkpoint (2026-11-26)

The Git repository is initialized on main; clean starting commit 63b8bc5. Keep incremental local commits after validation; do not include ignored dist artifacts or push without explicit instruction. Added decoder_job.rs (private Job Object active process limit 1, kill-on-close), decoder_ipc.rs (bounded bootstrap/records/ordered replies), decoder_process.rs (one outstanding pipe request, 6 s startup, 2 s frame, 4 s finish/exit budgets and owned-job termination on failure). Explicit desktop-wgc-live-check --isolated-decoder retains exact native-origin verification before the IPC sender, independently validates v9 in the child and requires immediate native decode/display count per ACK. The hidden worker rejects vault/journal arguments. Normal v8 share/view and existing diagnostic mode remain intact. No arbitrary remote AVC or real physical screen sharing. This is process lifetime and failure containment, not a restricted-token sandbox; hostile-input isolation and actual physical-device integration remain open. Capture thread still has synchronous driver calls. Initial real job kill-on-close test discovered Windows may report exit code zero; corrected test requires actual exit before stdin closes and pipe EOF, plus explicit terminate exit 1. Normal supervisor success always requires DONE, expected native counts and actual child exit 0. Strict Clippy and 156 workspace tests passed (34 app unit, 2 CLI, 4 process, 74 core, 3 D3D11, 26 transport, 2 multi-host, 11 vault). Debug 540p/720p/1080p x2 completed 480/480 Present submissions and cancellation at 1/10/30; all parent and child exits 0. Native verifier repeated all seven with exact matching child PIDs, 1080p 58.37/58.72 FPS between first and last native ACK, overall 49.84/50.09 FPS, p50 demand-to-ACK 6.428/6.175 ms. Raw evidence benchmarks/decoder-process-build-debug-20261126.txt, decoder-process-debug-20261126.txt, decoder-process-verified-debug-20261126.json. New source uses existing lockfile dependencies. Release validation remains a separate gate. Next: stronger native decoder sandbox/restricted token, process recovery/device-loss tests, authenticated real-device media sessions, and sustained 1080p60 qualification.

### Real child-loss and recovery check

The optional developer tool `tools/native_decoder_fault_verify.py` (requires psutil in the test environment, no application dependency) launches only the generated-window diagnostic, reads its announced decoder PID, verifies the exact executable, direct parent identity and private worker command, then terminates that specific owned child. It requires nonzero parent exit, no false completion, capture/device/apartment release and actual decoder exit. Debug fault run: parent 36440, child 29724, parent exit 1, source delivered 1 and encoded 2, IPC error 232. A new independent 1080p 60-frame session then completed 60/60 Present submissions, child exit 0 and parent exit 0. Evidence: benchmarks/decoder-process-fault-debug-20261126.json and decoder-process-recovery-debug-20261126.txt. No GPU reset or other process termination. This is actual abrupt process-loss handling, not a hardware GPU hang or hostile-bitstream test.

### Supervised native decoder — Release gate completed

2026-11-26: gate PID 27340 completed exit 0 in 464.90 s (cold optimized dependency build 5m51s). All three strict Clippy feature combinations, rustfmt and the 156-test Debug workspace gate passed. Release binary 15,264,256 bytes, timestamp 19:29:58 local. Isolated decoder Release verifier: all seven parent/child runs exit 0, four complete runs present 480/480 frames, cancellation at 1/10/30 submits exactly requested counts. Steady native ACK rates 540p 55.56, 720p 61.05, 1080p 58.65/58.65 FPS; total transport including initialization/end 21.13/28.52/45.82/49.72 FPS. 1080p demand-to-ACK p50 9.551/6.417 ms and p95 19.665/18.668 ms. Other simultaneous machine builds occurred; these are short uncontrolled loopback observations, not sustained performance or physical network claims. Non-isolated seven-run regression also passed (480/480 complete Present submissions, all cancellations); pre-encoded v9 native 1080p 180/180 at 57.96 wire FPS. Abrupt owned child termination Release test passed: parent exit 1, capture resources released, no false success, 14 delivered/encoded before loss, no orphan. Evidence: benchmarks/decoder-process-build-release-20261126.txt, decoder-process-release-20261126.json, decoder-process-thread-regression-20261126.json, decoder-process-fault-release-20261126.json. Prior archives preserved. Local implementation commit 033a8d3; fault verifier commit 30e1eee. Normal v8 sharing remains unchanged; this Job Object is process lifetime containment, not a restricted-token sandbox. Next: restricted child token/resource access, adversarial codec qualification and actual locally consented physical H.264 sessions, then physical multi-host performance. The 1080p60 sustained target remains unqualified.

## Decoder hardening and reduced-token experiment (2026-11-26)

The standard --isolated-decoder path now enforces an unnamed private one-process Job Object with kill-on-close, 2 GiB process committed-memory ceiling and die-on-unhandled-exception. Before native GPU initialization the child verifies the job and applies/readbacks image-load restrictions (no remote/low-label images, prefer System32), extension-point disable and child-process creation disable. These are process-local policies, not global Windows configuration or a complete sandbox; the memory budget is not a VRAM quota. The exact native-origin token channel, double v9 validation, immediate display ACK and bounded IPC are unchanged. Process IPC failures retain the actual child exit status when available.

The new explicit --isolated-decoder --restricted-decoder experiment uses CreateRestrictedToken(DISABLE_MAX_PRIVILEGE | WRITE_RESTRICTED), deny-only administrator/power-user SIDs, restricting SIDs exactly the original user, original logon and Restricted Code, low-or-lower integrity and mandatory no-write-up. Verify the actual token, not a flag: exact restricting SID membership, integrity, mandatory policy, privilege count <=1 (only SeChangeNotifyPrivilege), deny-only elevated groups. Launch only the current executable with fixed private worker command using CreateProcessAsUserW, a minimal SystemRoot/WINDIR environment, exactly three explicitly inherited standard handles, suspended start, attach owned job before resuming; no fallback. No parent token or global desktop ACL changes. Token-only desktop-decoder-token-check proved parent integrity 0x2000, child 0x1000, privileges 5 -> 1, three restricting SIDs, parent token ID/modified ID/privileges/integrity unchanged. The actual restricted graphical worker is NOT qualified: first SetTokenInformation failed 0x80070005 due to missing TOKEN_ADJUST_DEFAULT, corrected. CreateProcessAsUserW then succeeded, but the child exited before Rust entry with 0xC0000142 (DLL initialization failed). Adding the existing logon SID and CREATE_NO_WINDOW did not resolve the failure. This is not proof of which DLL or ACL caused it. Parent detected IPC failure, stopped the generated capture and returned nonzero; no silent downgrade. Do not weaken permissions or modify global desktop/driver/security settings to make this test pass. Investigate a minimal dedicated headless codec worker and explicit safe GPU resource exchange, separate GUI presenter, restricted process startup and actual OS-enforced resource/network access. Keep strict mode experimental until a native gate passes. No arbitrary remote AVC or physical desktop access added.

Debug gate: 157 tests (34 app, 2 CLI, 5 process, 74 core, 3 D3D11, 26 transport, 2 multi-host, 11 vault), all three strict Clippy combinations and formatting passed. All seven standard hardened-process Debug scenarios passed exact child/parent exits, job/mitigation marker, 480/480 full-run presentations and cancellation at 1/10/30. 1080p steady native ACK cadence 58.64/58.92 FPS, p50 demand-to-ACK 7.002/6.224 ms. Raw reports: benchmarks/restricted-decoder-debug-attempts-20261126.txt, restricted-decoder-retry-debug-20261126.txt, decoder-hardening-debug-20261126.json. Release gate PID 9236 started; verify final result before claiming Release success. Current adapter LUID changed to 00000000:00017777; discover current index via desktop-video-adapters instead of assuming permanent LUID/index. Existing normal v8 sharing and v9 generated-only containment unchanged. Prior Git HEAD 299625f; commit incremental validated work and documentation.

### Decoder hardening — Release qualification (2026-11-26)

PID 9236 completed exit 0 (222.26 s). Rustfmt, all three strict Clippy feature combinations, 157 workspace tests and locked Release passed. Release executable 15,315,456 bytes, timestamp 20:18:52 local. Real token-only diagnostic passed in both Debug and Release: parent integrity 0x2000, reduced child token 0x1000, privileges 5 -> 1, three exact restricting SIDs, mandatory no-write-up, parent unchanged. All seven hardened standard isolated-decoder Release scenarios passed verified OS policy marker and distinct parent/child PIDs with actual exit 0. Complete runs presented 480/480 frames; cancel after 1/10/30 submissions passed. Steady native ACK rate at 540p 59.42, 720p 60.04, 1080p 58.76/58.77 FPS; full 1080p transport including initialization/end 50.88/49.66 FPS, demand-to-ACK p50 11.024/6.066 ms and p95 19.101/15.011 ms. The abrupt owned-child loss test passed, source delivered 15/encoded 16, child exit 15 captured, parent error and resource release observed. Pre-encoded v9 1080p regression 180/180 at 50.15 wire FPS; these uncontrolled short loopback timings are not sustained performance certification. The final strict-token graphical Release run independently reproduced parent exit 1 / child 0xc0000142 before Rust entry, no READY, no successful stream or fallback. Scope: hardened standard process qualified locally, strict low-integrity GPU path still experimental and NOT qualified. No hostile remote bitstream, full sandbox or physical H.264 sharing enabled. Source commit 5950d11. Evidence: benchmarks/decoder-hardening-build-gates-20261126.txt, decoder-hardening-release-20261126.json, decoder-hardening-fault-release-20261126.json, restricted-decoder-release-20261126.json. Preserve all prior previews. Next work: investigate headless restricted decoder startup, split native decoding from presentation, validate cross-process GPU resource exchange, actual resource denial and hostile input, then locally authorized physical devices. Do not modify global desktop ACLs or lower the token restrictions to conceal incompatibility.


### Minimal restricted startup diagnostic (2026-11-26)

The new developer example `restricted_decoder_probe` passed targeted Debug Clippy/build and two real restricted child starts. It uses the existing fixed worker command, identical token/job/mitigations and private pipes; no GUI or GPU code runs. PE dependency comparison demonstrates a smaller import set, but the exact failing dependency of the graphical worker remains unknown. See `SECURITY.md` and `benchmarks/restricted-headless-probe-debug-20261126.txt`. Next: dynamically load CUDA/CUVID in the minimal child, match exact adapter LUID, query capabilities and test a private context; only then attempt headless decode and surface sharing. Existing v8/v9 and full graphical restrictions are unchanged.


### Restricted CUDA/CUVID initialization (2026-11-26)

The headless example now initializes a private CUDA context by exact LUID, loads the fixed System32 CUVID library and validates actual H.264 1080p NV12 capability under the unchanged low-integrity token. Real Debug success, wrong-LUID negative and standalone-worker denial recorded in `benchmarks/restricted-headless-cuda-debug-20261126.txt`. The PE comparison still excludes direct GUI/D3D11/network imports. Next split the existing native decoder's optional presenter from headless state, validate a fixed trusted generated bitstream (never arbitrary remote bytes), and then implement shared GPU surfaces. Full gates and Release qualification remain to be recorded.


### Restricted headless decoder fixture (2026-11-26)

`Decoder` now owns an optional SurfaceSink rather than a concrete Presenter; `with_luid` creates the headless path and `finish_summary` reports only after successful teardown. The exact six-frame 1080p fixture is embedded, generated by the earlier qualified native Release encoder and independently packetized by ffprobe; provenance and SHA256 in `crates/intralink-d3d11/examples/fixtures/README.md`. Debug restricted child PID 27404 decoded 6/6 with exact immediate callbacks and sampled max YUV error 1, p50 map/sample 1.808 ms, child exit 0. All three workspace Clippy combinations and 157 automated tests passed after the refactor. Release gate PID 21124 is in progress; verify actual final exit and rerun native regressions before marking Release qualified. No shared surface transport, AppContainer, physical H.264 or arbitrary remote AVC enabled.


### Restricted headless decoder - Release qualification (2026-11-26)

Gate PID 21124 finished with actual exit 0 in 153.57 s: rustfmt, all three strict Clippy combinations, 157 workspace tests, locked app Release and example Release. Native gate PID 20076 finished exit 0 in 41.91 s. The restricted headless helper verified actual startup, exact NVIDIA LUID 00000000:00017777, CUDA/CUVID capability, and decoded all six embedded 1920x1080 frames with immediate ordered callbacks, max sampled YUV error 1/255, map/sample p50 1.812 ms, actual child exit 0. Invalid LUID correctly returned child/parent exit 1. Release PE imports contain no direct user32, d3d11, dxgi or ws2_32. Token diagnostic verified integrity 0x2000 -> 0x1000, privileges 5 -> 1, three restricting SIDs, no-write-up, unchanged parent. Standard isolated and in-process WGC regressions each passed seven actual exit-0 runs, 480/480 complete Present submissions and cancellation at 1/10/30. Standard isolated 1080p steady decode-submit rates 58.93/58.85 FPS, total wire 50.74/50.53 FPS; in-process 58.79/58.88 FPS steady, 50.50/50.51 FPS total. Owned-child termination detected exit 15 and released capture resources; pre-encoded H.264 180/180 at 56.97 wire FPS, local WGC codec/presenter 180/180, static GPU scale and geometry rejection passed. These are short synthetic tests, not sustained or physical network performance. Evidence: benchmarks/restricted-headless-build-gates-20261126.txt, restricted-headless-native-release-20261126.txt, restricted-headless-isolated-regression-release-20261126.json, restricted-headless-presenter-regression-release-20261126.json, restricted-headless-fault-regression-release-20261126.json. No new dependencies or protocol, no global security modifications. The minimal headless path is qualified for the exact trusted fixture only; the graphical restricted worker remains unqualified and the exact DLL failure is unknown. Cross-process GPU resource exchange, enforceable read/network denial (investigate AppContainer), hostile bitstream and locally consented physical sharing remain open. Do not use the fixture success to enable arbitrary remote AVC.


### Portable media and adaptive quality (2026-11-26)

User direction: CUDA/GPU acceleration must be optional; default transmission 1080p, quality may decrease when needed. Host `share-desktop` now defaults to 1080p, 60 FPS upper bound, Snapshot capture and Compact CPU codec. Explicit 720p/540p and lower FPS remain available. `--quality` is a JPEG ceiling (75 default); adaptation is enabled by default and `--fixed-quality` disables it. `quality.rs` is portable, uses bounded local receipt backlog hysteresis (8 high changed observations -> -10, 60 low -> +5, floor 35), resets streaks on static/neutral/background samples, never modifies lossless tiles or the v8 canvas. Transport supplies a local observation before any full-credit wait; no new wire commands, authorization or protocol version. Host announces and displays quality target changes. Default media path builds without NVIDIA dependencies. Standalone 79 tests and full CPU workspace 150 tests passed; all three strict Clippy combinations and formatting passed. Corrected the standalone harness's missing H.264 module and dependency-free notice error. CPU build graph excludes mini-cuda and mini-nvcodec. Native Release gate PID 26348 in progress; confirm actual results in benchmarks/portable-media-validation-20261126.txt before claiming native Release success. No automatic resolution changes within an active v8 session; future versioned keyframe/config transition and mutually supported codec negotiation are next. Preserve all restricted NVIDIA experiments and security gates; optional acceleration cannot be an implicit security downgrade. Physical platform and network tests remain open.


### Adaptive software v10 (2026-11-26)
Prior portable Release gate PID 26348 completed successfully: no mini-cuda/mini-nvcodec in the CPU graph, native GDI generated-window Compact 1080p and 720p each 60/60, 2.30/4.79 capture FPS (capture p50 416.601/199.710 ms; encode p50 10.946/4.663 ms). Evidence benchmarks/portable-media-validation-20261126.txt; preserved dist/intralink-windows-x64-portable-media-preview.exe SHA256 0a92eabca656ed83796d2027799ecf76dc6721150df7521b2e06c8f97520db41. These are local fixtures, not physical remote performance.

New opt-in v10 uses a separate ALPN, explicit codec and ceiling, per-changed-record u16 BE height, 16 changed frames minimum between geometry changes, full keyframe, same eight-record credit and consent. Host lowers after 16 high-pressure/slow-encode changed observations and recovers after 120 low/fast changed observations. All settings other than height remain fixed; JPEG quality adapts independently. Encoder invalidates tile base, reuses buffers, single viewer and workspace accept only keyframe geometry changes, preserve immutable snapshots. Existing v8 is default and isolated v9 unchanged. `--adaptive-resolution` required at both ends; workspace uses same protocol for all selected hosts. New core/transport/presentation and CLI tests passed; real authenticated loopback decoded 65 complete Compact frames in sequence 1080/720/540/720/1080 with exact pixel checks. Negative wrong identity, delta before base, raw invalid height and v8 ALPN mismatch passed. Standalone 85 tests; CPU workspace 162 tests; strict Clippy CPU/WGC/NVENC passed. Gate PID 16504 continues with NVIDIA-feature workspace tests and independent WGC Release generated-window checks. Verify final output in benchmarks/adaptive-v10-validation-20261126.txt before marking full gate complete. See docs/ADAPTIVE-MEDIA.md. No new Cargo dependencies, arbitrary remote AVC, remote input, or physical session qualification. Dynamic native GPU scaler retargeting, negotiated codec capabilities, and physical multi-device performance remain open.


### Adaptive v10 independent WGC Release qualification (2026-11-26)
Gate PID 16504 completed with actual exit 0 in 328.40 s. Locked WGC Release compiled in 3m26s; feature graph has no mini-cuda/mini-nvcodec. Actual CLI help passed. Native generated-window 1080p Compact tests both exited 0, 60/60 samples: persistent WGC + CPU resize/codec 49.31 capture FPS, 46.02 changed FPS, capture p50 10.635 ms, encode p50 8.286 ms, local pipeline p50 19.838 ms, readback 1503601920 bytes. WGC + D3D11 scale + CPU codec 55.60 capture FPS, 52.82 changed FPS, capture p50 6.096 ms, encode p50 2.062 ms, local pipeline p50 8.957 ms, readback 497145600 bytes. Both retained one staging and one RGBA allocation; scaled path retained one processor. These fixed-geometry generated-window runs test the optional vendor-independent native capture and CPU codec, not physical remote v10 automatic adaptation, sustained 60 FPS, scan-out timing or native H.264. Previous GDI 1080p local baseline 2.30 FPS was a separate diagnostic run. Evidence benchmarks/adaptive-v10-validation-20261126.txt. Artifact dist/intralink-windows-x64-adaptive-v10-wgc-portable-preview.exe (14657024 bytes), SHA256 c3f119468500f8b993a6d6d687e3599d5dcf81349a61d0b0f6312b7f150c40e9. Source implementation commit a986fdf. All automated gates and native fixture checks passed; physical sessions, scaler retargeting, codec capability negotiation and platform matrix remain open.


### Negotiated software v11 and WGC output retarget (2026-11-26)

Implementation: opt-in `--negotiate-codec` on both ends, separate v11 ALPN, capability bits JPEG/Tiles/Compact, deterministic intersection and exact nine-byte profile confirmation before capture. The local `--codec` ceiling authorizes only its software subset; selected config is immutable and used to allocate encoder state after handshake. Host retains original resolution/FPS/quality/duration/consent; no GPU requirement, no arbitrary remote H.264, no protocol fallback. Existing v8 and v10 wire formats and v9 diagnostic isolation unchanged. The local WGC GPU scaler now retargets at adaptive transitions, with a fresh processor and staging allocation on the same verified native source/device, retaining the RGBA allocation and counters. Strict unexpected source/format/device failures remain fatal. Diagnostic `desktop-retarget-check` exercises the owned window 1080/720/540/720/1080 and checks native geometry, marker colors, decoder dimensions, keyframe transitions and resource counters. See docs/NEGOTIATED-MEDIA.md.

Standalone 87/87; CPU workspace 169/169 (32+2+86+36+2+11); strict Clippy CPU/WGC/NVENC and rustfmt passed. New loopback tests cover real Compact 1080p exact pixel reconstruction, differing software ceilings before capture, invalid/disjoint masks, mismatched confirmation, malicious host selection, wrong identity and incompatible v10 ALPN. The gate PID 29644 is running remaining NVIDIA-feature tests, independent WGC Release and native retarget/geometry/static checks. Verify final evidence in benchmarks/negotiated-v11-retarget-validation-20261126.txt before claiming those gates. Physical sessions, mixed-version workspace, receiver resolution/FPS limits, other platform backends and actual hardware codec negotiation remain unqualified.


### Negotiated v11 and live WGC retarget - Release qualification (2026-11-26)

Gate PID 29644 completed with actual exit 0 in 218.55 s. Standalone 87 tests, portable workspace 169 tests, NVIDIA-feature workspace 182 tests, strict Clippy CPU/WGC/NVENC and locked WGC Release passed. WGC feature graph excludes mini-cuda and mini-nvcodec. Native retarget diagnostic passed all 30 samples in one owned-window capture session at 1080/720/540/720/1080, with native source 3336x1878 and fitted output 1918x1080 / 1279x720 / 959x540 / 1279x720 / 1918x1080. Six-frame readback bytes per tier: 49714560 / 22101120 / 12428640 / 22101120 / 49714560; 540p is exactly 75% lower readback volume than 1080p in this fixture. Total readback 156060000 bytes, five native processors, five staging allocations, one reused CPU RGBA allocation. Native source/device/context/geometry rejection passed, as did static capture, native close, cancellation and readback-after-stop rejection. Artifact: dist/intralink-windows-x64-negotiated-v11-wgc-portable-preview.exe, SHA256 9c8f5694c0ee2848ca7423b28990455c975d519d1a3b8188597582bac67dfac4. Evidence: benchmarks/negotiated-v11-retarget-validation-20261126.txt. Implementation 1162f9c. Native diagnostic uses generated local window and forced tier transitions; not physical remote adaptation, sustained 60 FPS, scan-out latency or hardware codec support. Keep CPU baseline, explicit v11 opt-in and all existing consent and native decoder isolation policies. Physical sessions, per-viewer resolution/FPS bounds, mixed-version workspace, platform-specific hardware codec negotiation and full hostile native bitstream containment remain open.


### Bounded receiver profiles v12 (2026-11-26)

Opt-in `--negotiate-profile` adds exact authenticated software codec/height/FPS intersection. Viewer defaults 1080/60; explicit 540/720/1080 and 1..60 FPS bounds. Both peers validate the 16-byte Host approval/selected configuration and confirmation before capture. The selected initial height bounds adaptive recovery and optional WGC scaling. Host consent, quality, duration and identity preserved. Version handshake isolated in `desktop/handshake.rs`; v8/v10/v11 wire unchanged and v9 remains diagnostic-only. Workspace stores immutable per-target ViewMode; repeat `--device-limit NAME=HEIGHT:FPS` for selected names, only lowering global cap, with strict invalid/unknown/duplicate rejection before opening sessions. Same policy across local reactivation. See docs/BOUNDED-MEDIA.md.

Standalone 89/89 and CPU workspace 177/177 (33+3+88+39+3+11) actual exit 0. New test uses one controller endpoint with three independently signed/confirmed paired Host sessions and 1080p60, 720p25, 540p15 negotiated ceilings, eight exact Compact frames each (24 total) and independent ordered delta reconstruction. Negative receiver-limit, incorrect confirmation, Host exceeding limits, invalid CLI and per-slot override tests passed. No actual physical device network or guaranteed FPS claim. CPU/WGC/NVENC strict Clippy and format check passed. Evidence benchmarks/bounded-v12-standalone-20261126.txt and bounded-v12-cpu-tests-20261126.txt. Gate PID 16256 is executing NVIDIA workspace tests and locked WGC Release/native retarget regression, read its final result before claiming qualification. Next physical authorized sessions under load, runtime hardware capability probing/qualified platform backends, decoder containment and mixed-version workspace support. No mandatory CUDA, no remote AVC enablement or privilege change.


### Bounded v12 final Release qualification (2026-11-26)

Gate PID 16256 finished with actual exit 0 (260.68 s). Format check, strict Clippy CPU/WGC/NVENC, 190/190 NVIDIA-feature workspace tests (37+4+5+88+3+39+3+11), locked WGC Release and actual bounded workspace CLI help passed. The WGC dependency graph excludes mini-cuda/mini-nvcodec. Native generated-window retarget regression passed 30/30 samples at 1080/720/540/720/1080, retaining one CPU RGBA allocation across five native output processor/staging allocations. Three independently paired simultaneous v12 sessions reconstructed 24 exact Compact frames at separate negotiated 1080p60, 720p25, 540p15 ceilings in both CPU and NVIDIA-feature suites. These are configuration ceilings and synthetic local/loopback tests, not measured physical network FPS. Artifact dist/intralink-windows-x64-bounded-v12-wgc-portable-preview.exe, SHA256 b939c52d063c4245452839a1110bf043a4a56c90ffdc966c2e7fdcc341cd5bc4. Evidence benchmarks/bounded-v12-validation-20261126.txt; standalone 89 and CPU workspace 177 evidence preserved separately. Implementation 7ffe956. No new dependencies, protocol fallback, or native AVC permissions. Physical authorized multi-device sessions and sustained 1080p60, actual runtime vendor capability probes and qualified hardware codecs, native decoder containment, mixed-version workspace remain open. Root AGENTS.md was absent; followed repository handoff and protocol documentation.


### Runtime receiver calibration and native capability inventory (2026-11-27)

Implemented optional `--auto-profile` for v12 viewer/workspace. Measures actual production software decoding of locally generated quality-90 JPEG, exact Compact keyframes and Tiles/Compact deltas at permitted 1080/720/540 tiers (warm-up plus six samples each, worst observed time, geometry/pixel validation). Recommends bounded initial receiver height/FPS using 75% of one serial decode budget divided among all selected slots; prefers highest resolution meeting min(30, requested FPS), otherwise fastest feasible tier. Manual global and per-device caps remain upper limits. No raw hardware/measurement data sent, no new protocol, no screen capture or network during calibration. This conservative policy does not measure concurrent multicore capacity or Host encode/capture; manual mode remains available. `desktop-profile-check --slots N` reports local timings. Optional `--hardware` on WGC Windows enumerates exact DXGI hardware adapters, confirms device LUID, reports driver-advertised H264/HEVC/VP9/AV1 NV12 configurations, and separately runs real six-frame 1080p RGBA/NV12/RGBA color conversion on each created adapter. Software adapters skipped; failures reported, no vendor assumption or remote native codec enabled. See docs/RUNTIME-CAPABILITIES.md.

91 standalone tests, CPU workspace 181/181 (34+4+90+39+3+11), actual generated software fixture test and strict CPU/WGC/NVENC Clippy passed. Gate PID 6160 running remaining NVIDIA-feature suite, locked WGC Release and actual software-profile checks for 1/3/8 slots and native capability inventory; inspect benchmarks/runtime-capabilities-validation-20261127.txt before claiming final results. No Cargo dependency changes. Next: measured concurrent worker throughput, local Host encode/capture capability selection, safe vendor-specific codecs and decoder isolation, physical multi-host performance. Do not treat advertised decoder configs or verified conversion as qualified hardware encode/decode or sustained network FPS.


### Calibration fixture regression correction (2026-11-27)

Gate PID 6160 passed all automated tests and WGC Release compilation, but actual `desktop-profile-check --slots 1` rejected the original high-frequency 1080p JPEG because it exceeded the existing 2 MiB payload bound. Preserved the failure log in benchmarks/runtime-capabilities-validation-20261127.txt; no relaxation of the payload bound. Updated generated pattern to retain a high-frequency quarter and representative block/gradient remainder. Added actual quality-90 JPEG size regression at all three resolutions. Targeted two fixture tests and corrected portable app suite passed. Gate PID 15448 repeats the changed app's CPU/NVENC tests, all strict Clippy combinations and locked Release/native profile diagnostics; evidence benchmarks/runtime-capabilities-corrected-20261127.txt. Unchanged core/transport/vault suites are not rebuilt unnecessarily. Verify actual final exit before qualification.


### Runtime capability final gate (2026-11-27)

Recovered completed gate PID 15448: actual exit 0 (237.60 s). Corrected app tests 39 CPU and 49 NVIDIA-feature tests, strict three-feature Clippy, locked independent WGC Release, software profile checks and native inventory all passed. Combined with unchanged library tests from PID 6160, 182 CPU and 195 NVIDIA-feature tests qualified; standalone 91. Conservative serial recommendations in Release: 1 slot 1080p50, 3 slots 720p37, 8 slots 540p25 (separate generated-fixture runs). Exact DXGI adapter inventory: two Intel Iris Xe adapter entries with distinct LUIDs and one NVIDIA RTX 3080 Ti Laptop entry; all three created devices verified six 1080p NV12 round-trip samples each, max YUV error 0 and RGB error 1, software adapter skipped. Advertised native H264/HEVC/VP9/AV1 configs are not remote codec qualification; remote enabled=0. Debug native diagnostic PID 5964 exit 0 (108.92 s). Evidence benchmarks/runtime-capabilities-corrected-20261127.txt and runtime-capabilities-native-debug-20261127.txt; prior failed fixture log preserved. Release artifact dist/intralink-windows-x64-calibrated-wgc-portable-preview.exe (14755328 bytes), SHA256 9fbe54c082036d34066d6b9c86e55d4cd1f6a30b3f9dc991d6c075cc14c2465a. Implementation 0504cf3 and 807877a. No native remote codec or physical network certification. Next replace serial budget with actual concurrent receiver cohort measurements, retaining manual ceilings and v12 wire.


### Concurrent software receiver calibration (2026-11-27)

Replaced serial slot division with measured concurrent cohorts of 1-8 scoped production Decoder workers. Each worker owns a separate canvas and decoder; immutable compressed fixtures built once per required geometry and shared read-only. All warm successfully before start; readiness/start channels cancel on failure and scoped handles join. Six timed samples per allowed representation (quality-90 JPEG, complete Compact, Tiles and Compact deltas), full keyframe and changed tile pixel validation, retained pixel and JPEG markers checked. Per-slot effective period is max(worst observed frame, full cohort wall time per six-frame round) across representations. Retain 25% time reserve; FPS floor(750ms/period) bounded by local cap, no second slot division. Candidate height clamps each selected slot to its own manual ceiling; select only one actually measured mixed layout. Prefer highest candidate meeting min(30, requested FPS) for all slots; otherwise maximize worst fraction of target, then aggregate FPS, then height. Stop after a complete higher layout meets targets. No v12 wire, saved grants, dependencies, native codec permissions or capture changes. See docs/RUNTIME-CAPABILITIES.md.

93 standalone tests and 186 CPU workspace tests (37+4+92+39+3+11) passed, strict Clippy CPU/WGC/NVENC and formatting passed. Added policy tests rejecting malformed/unmeasured layouts and preserving 8-worker limits; real mixed-resolution decoder cohort and warm-up failure cancellation tests passed. Gate PID 18028 executing remaining NVENC tests and locked WGC Release 1/3/8-worker diagnostics; read benchmarks/parallel-decoder-validation-20261127.txt and verify exit before qualification. Prior corrected serial Release and native inventory preserved at d6981af. Next local Host capture/encode calibration with explicit consent, physical multi-device sessions and optional qualified native codecs/containment; no sustained network FPS claims.


### Concurrent decoder final Release qualification (2026-11-27)

Gate PID 18028 completed actual exit 0 in 206.03 s: 93 standalone, 186 CPU and 199 NVIDIA-feature workspace tests (41+5+5+92+3+39+3+11), all three strict Clippy combinations, fmt, independent WGC Release (1m15s) and 1/3/8-worker Release diagnostics passed. No mini-cuda/mini-nvcodec in WGC feature graph. Current 20-logical-CPU machine: 1 worker 1080p JPEG 6 frames / 83.697 ms, 71.69 aggregate decode FPS, recommended 1080p50. 3 workers 1080p JPEG 18 frames / 101.496 ms, 177.35 aggregate decode FPS, three recommended 1080p42. 8 workers 1080p JPEG 48 / 154.832 ms, 310.01 aggregate decode FPS; 720p JPEG 48 / 71.452 ms, 671.78 aggregate decode FPS, recommended 720p at 55/49/55/55/49/49/60/48 FPS. All allowed fixture representations and checked pixels completed. Prior serial separate runs recommended 1080p50 / 720p37 / 540p25; comparison is observed recommendations across separate runs, not controlled sustained performance. Native capability inventory already qualified at d6981af, unchanged. New executable dist/intralink-windows-x64-parallel-calibrated-wgc-portable-preview.exe SHA256 2a66bfc623b46e508d07ff42870bbf7b5b3188a78f0abf5bae4704318f8aacf2. Evidence benchmarks/parallel-decoder-validation-20261127.txt; implementation b878a7d. No physical network/display qualification, new remote native codec or guarantee of 1080p60. Next prioritize local Host capture/encode capability selection with explicit user authorization, independent native codec adapters and isolation, physical authorized multi-device sustained load qualification. No mandatory CUDA or GPU, no protocol fallback.


### Automatic measured Host selection (2026-11-27)

Implemented explicit `share-desktop --capture auto`; local `desktop-profile-check --host` uses same preflight. Share checks paired inbound grant and selects exact display identity; preflight reads only the disposable child test window, compares compiled snapshot/WGC/WGC-GPU candidates at bounded heights, verifies native/readback geometry, marker pixels, changing records and actual software decode. Six steady capture samples after warm-up; additionally measures dense changing local generated images at the readback size using actual JPEG/Tiles/Compact encoder and decoder. Deterministic policy reserves 25% of observed worst capture plus encode cost and selects highest height meeting min(30, requested FPS), otherwise best feasible FPS; manual profile codec/quality/duration preserved. Unsupported candidates reported; cancellation/identity/marker/encode/native cleanup error fail closed. Recheck display identity and print concrete selected backend/profile before local approval; existing authenticated peer and visible stop indicator still precede any monitor capture. No fallback after approval, no wire/grant/codec privilege changes, no mandatory GPU/CUDA. The default remains snapshot. Shared owned fixture moved to capture_fixture.rs, with unique PID/title selection; Windows WGC fixture lookup also requires uniqueness. Source supports portable snapshot and optional Windows WGC; Linux runtime is not qualified. See docs/HOST-CALIBRATION.md.

Initial independent harness 96/96; strict WGC Clippy and two targeted real dense encoding/cancel tests passed after factoring a complex type into CandidateSample. Full final gate PID 5608 executes all feature checks, both complete workspace suites, locked WGC Release and actual generated-window host/retarget/geometry diagnostics. Evidence benchmarks/host-calibration-validation-20261127.txt; verify actual completion before qualification. Native capture is synchronous, preflight deadline does not preempt native calls, and generated-window performance does not certify physical monitor or network FPS. Next physical sessions under explicit consent, additional qualified native codec/OS adapters and isolation. Preserve existing versions and CPU baseline.


### Automatic Host final Release qualification (2026-11-27)

Gate PID 5608 completed actual exit 0 (277.76 s): 96 standalone tests, 192 CPU workspace tests (39+5+95+39+3+11), 205 NVIDIA-feature tests (43+6+5+95+3+39+3+11), all strict Clippy combinations, fmt, locked WGC Release (1m08s), Host CLI, generated-window Host calibration and native retarget/geometry regression passed. WGC feature graph excludes mini-cuda and mini-nvcodec. All nine backend/height candidates executed six steady captures each (54 samples), with production codec validation. 1080p measured worst capture / observed easy encode / dense encode milliseconds: Snapshot 432.830 / 9.153 / 91.018, WGC 11.807 / 11.497 / 107.259, WGC-GPU 17.114 / 3.451 / 53.103. WGC-GPU 720p 16.729 / 1.298 / 21.784; WGC-GPU 540p 17.198 / 0.598 / 12.189. Conservative policy selected WGC-GPU 540p25 Compact quality75, because dense software encoding was the bottleneck and no candidate met 30 FPS with reserved margin. This is an observed local fixture recommendation, not a measured remote sustained frame rate. Native retarget 30/30, one reusable RGBA allocation, five processors/staging allocations; changed native geometry/device rejected. Artifact dist/intralink-windows-x64-auto-host-wgc-portable-preview.exe SHA256 37ba2466ce33bd20024a7ebe1339c6c64d47c1138b3119e5efb178cc0c728608. Evidence benchmarks/host-calibration-validation-20261127.txt; implementation a6de7d4. Next prioritize profiling and optimizing dense JPEG/hybrid encoder path and pacing without degrading quality or changing the wire; then physical authorized multi-host sessions and qualified optional hardware codec/OS adapters and decoder containment. Do not claim 1080p60 or physical capture qualification. Linux runtime remains unqualified. No new dependency, native codec permission or mandatory acceleration.


### Portable JPEG optimization (2026-11-27)

Resumed source changes after the prior remote interruption. Production software JPEG uses pinned jpeg-encoder 0.7.1, weak default jpeg-simd feature with optional runtime AVX2, explicit scalar build, unchanged baseline 4:4:4 and quantization tables, bounded checked writer into recycled transport buffer. Existing receiver and wire remain unchanged. Compact skips a second exact keyframe attempt only when the failed subset delta proves it cannot fit; run scan exits once it cannot fit or beat another representation. Generated header/pixel quality, oversized record atomic rejection, buffer reuse and lossless budget tests added. Cargo.lock adds only jpeg-encoder, no unrelated version changes. See docs/JPEG-ENCODER.md.

Gate PID 21688: standalone 98/98, strict CPU/WGC/NVENC/scalar Clippy, fmt and CPU workspace 198/198 passed. Remaining NVENC and scalar app suites, locked scalar and SIMD WGC builds, encoder A/B diagnostics, Host calibration and native retarget run in the same gate; inspect benchmarks/jpeg-simd-validation-20261127.txt and verify actual exit before claiming final qualification. No physical monitor/network or sustained 1080p60 claim. Preserve previous releases.


### JPEG scalar and SIMD final Release qualification (2026-11-27)

Gate PID 21688 actual exit 0 (293.68 s). Standalone 98/98, CPU workspace 198/198 (42+6+97+39+3+11), NVIDIA-feature 211/211 (46+7+5+97+3+39+3+11), scalar app 48/48 (42+6), strict CPU/WGC/NVENC/scalar Clippy, fmt and locked scalar and WGC SIMD Release passed. Feature graphs confirm WGC no NVIDIA codec dependency and non-desktop no jpeg-encoder dependency. Independent scalar build reported simd_feature=false/runtime_avx2=false; SIMD build reported both true. Twelve alternating warm RGB encodes per implementation and resolution at quality 75, 4:4:4, checked both payloads through production decode. Scalar p50 ms reference/current: 1080 44.640/26.293, 720 20.203/11.699, 540 11.394/6.587. SIMD p50 ms reference/current: 1080 42.753/22.366, 720 20.136/10.265, 540 11.507/5.896. SIMD worst ms 23.162/10.604/6.031 at 1080/720/540. JPEG payloads remain bounded; baseline header and quality regressions passed. These are separate local encoder-only comparisons, not sustained network FPS.

Nine generated-window Host candidates executed with six steady capture samples per candidate. WGC-GPU 1080p worst capture/easy encode/dense encode 15.321/3.647/32.465 ms; 720p 16.053/1.540/14.966 ms; 540p 17.551/1.210/7.870 ms. Prior 1080p WGC-GPU dense encode worst 53.103 ms; reduction to 32.465 ms in separate runs, not controlled cross-run benchmark. Conservative auto selection WGC-GPU 540p29 versus prior 540p25; no candidate met 30 FPS reserve criterion. Native retarget 30/30, five processors/staging allocations, one reusable RGBA allocation, total 156060000 readback bytes. Do not claim 1080p60, physical display or physical network qualification. Next priority: separately profile Compact attempt and RGB conversion vs JPEG, then qualify bounded pipelining or parallel encoding with ordered records and unchanged authorization. Avoid parallelism without measured benefit; keep scalar path and existing wire.

Source implementation ac3df4a. Evidence benchmarks/jpeg-simd-validation-20261127.txt. Artifacts dist/intralink-windows-x64-jpeg-scalar-portable-preview.exe SHA256 31c7c045d50c9ccfe4a26383fd951e15ab7c7a0e3dfef05d6fbf58efafc24403 and dist/intralink-windows-x64-jpeg-simd-wgc-portable-preview.exe SHA256 599cbaea2eed6ad5f5beeff69d56960a4a232c7b8ee77014c91f41a7505a29d7. No native remote codec permissions or protocol changes. Only jpeg-encoder 0.7.1 added to the lockfile; previous releases preserved.


### Parallel portable JPEG checkpoint (2026-11-27)

Added optional jpeg-parallel feature without a Cargo dependency change. JpegWorkspace uses 1/2/4 workers from local logical CPU availability; serial remains default. Independent MCU-aligned baseline 4:4:4 JPEG strips share read-only RGB, retain separate bounded 2 MiB buffers and are assembled into one standard JPEG using validated matching headers, DRI and ordered restart markers. Join all started workers and reject partial or oversized outputs; no network/wire or authorization change. Actual decoder exact pixel equivalence verified at all 3 resolutions, qualities 35/75/90, 2/4 workers; malformed headers, atomic oversized output and buffer reuse tests passed. Local encoder diagnostic compares historical, serial, two and four workers with alternating 12-sample timing, plus separate actual resize/RGB, tile/compare, JPEG and full production encode stages. No speculative monitor readback or multi-frame pipeline change. See docs/JPEG-PARALLEL.md. Gate PID 21940 runs final portable harness, strict CPU/WGC/NVENC/scalar Clippy, parallel workspace and scalar application tests, locked WGC parallel Release, encoder/Host calibration and native retarget. Review actual gate exit and benchmarks/jpeg-parallel-validation-20261127.txt before claiming release qualification or performance figures. Previous serial artifacts preserved.


### Parallel portable JPEG final Release qualification (2026-11-27)

Gate PID 21940 exit 0 (253.42 s). Standalone 98/98; parallel CPU workspace 201/201 (45+6+97+39+3+11), parallel NVIDIA-feature workspace 214/214 (49+7+5+97+3+39+3+11), independent scalar app 51/51 (45+6); fmt and strict CPU/WGC/NVENC/scalar Clippy passed. WGC parallel Release dependency graph excludes mini-cuda/mini-nvcodec. No lockfile change. All tested serial/parallel decoded pixels are identical across 540/720/1080, qualities 35/75/90 and 2/4 worker counts. First encoder benchmark was noisy at 1080p: reference/serial/2/4 median 121.187/80.322/68.946/64.125 ms; full Compact encode median 17.066 ms and worst 109.343 ms. Preserve this run rather than treating an improved repeat as a guaranteed latency. Independent repeat PID 8292 exit 0: identical generated payloads and successful production decode, runtime AVX2 true, 12 timed samples. Median reference/serial/2/4 ms: 1080p 44.236/23.037/15.446/11.762, 720p 19.243/10.266/6.927/5.217, 540p 11.050/5.948/4.208/3.071. At 1080p four-worker JPEG worst 16.343 ms; complete production Compact encode median 12.570 ms/worst 13.641 ms (resize/RGB median 1.209, tile/compare 0.187, JPEG 11.269 ms). Median stage timings are not additive across samples. At 720p complete encode median 6.045 ms/worst 7.169; 540p 3.449/4.044. No sustained network FPS claim.

Host calibration measured WGC-GPU 1080p worst capture 15.447 ms and dense encode 14.962 ms (prior dense encode worst 32.465 ms in separate run). WGC 1080p worst capture 9.383 ms and dense encode 18.553 ms. At 720p WGC capture 12.496 ms and dense encode 9.718 ms; WGC-GPU 16.206 and 6.795 ms. Selected WGC 720p33 Compact quality75; prior serial selection WGC-GPU 540p29. Native retarget 30/30. Current local physical-monitor/QUIC transmission performance remains unqualified. Source commit 8ce0941, evidence benchmarks/jpeg-parallel-validation-20261127.txt and benchmarks/jpeg-parallel-repeat-20261127.txt. Artifact dist/intralink-windows-x64-jpeg-parallel-wgc-portable-preview.exe SHA256 c176bf9c3846e3699dbec3ab396255db543b2613b353b1b3899d623328880909. Default build remains serial; opt-in jpeg-parallel selects 1/2/4 workers. Next investigate and implement bounded overlap across capture/convert/encode stages with explicit demand/consent and ordered adaptive transitions, no speculative monitor readback, no broadened credit, bounded memory, actual stop handling and local fixture benchmark before physical qualification. Separate optional native codecs and platform adapters remain pending.


### Ordered Host pipeline checkpoint (2026-11-27)

Implemented explicit --pipeline --fixed-quality on fixed v8 only; incompatible with adaptive resolution/codec negotiation. Transport shares authentication/handshake/receipt drain and reserves at most two local FIFO demands against existing eight credits and frame budget. No overlapping demand before first changed record or after observed background/repeat/no-update. A previously issued request may precede new feedback. Host foreground owns native capture, identity/indicator checks and publication, enforces actual fixed FPS cadence; one stateful CPU encoder worker with at most one queued raw image, no native handles or direct publication. Return encoder and recycle native image, advance only after previous result delivered; cancel transport before native stop and lane join. Added five passing targeted transport tests (real QUIC ordering/out-of-order completion, saturated credit, wrong identity, reservation rules) and two passing app lane tests (exact delta base, bounded queue, cancel/join). Fixed test lifetime compilation issue. Native diagnostic compares one and two demands with owned dense-window WGC and ephemeral authenticated loopback; no real monitor/network. See docs/ORDERED-PIPELINE.md. Full gate PID 22400 in progress, evidence benchmarks/ordered-pipeline-validation-20261127.txt; check actual exit before release claims. Keep prior serial and parallel JPEG artifacts. Adaptive transitions and physical authorized sessions remain open.


### Ordered Host pipeline final Release qualification (2026-11-27)

Gate PID 22400 exit 0 (243.23 s): standalone 98/98, CPU workspace 209/209 (47+7+97+44+3+11), NVIDIA-feature workspace 222/222 (51+8+5+97+3+44+3+11), scalar app 54/54 (47+7), strict CPU/WGC/NVENC/scalar Clippy and fmt passed. Locked WGC parallel JPEG Release excludes mini-cuda and mini-nvcodec; Cargo.lock unchanged. CLI conflicts passed. Native retarget 30/30 and geometry/device-change rejection passed. Source commit 183385b.

The native comparison and three independent repeats all passed, using fixed 1080p60 Compact quality75, actual WGC GPU-scale readback of an owned dense generated window, production encoder lane, authenticated QUIC loopback and production decoder. Each serial and overlapping run transferred/acknowledged exactly 60 records; decoded marker, geometry and order checks passed. Serial/overlapping record FPS: 42.95/40.95, 42.62/46.09, 46.37/47.47, 47.75/47.01. Changed FPS: 42.95/40.27, 41.91/46.09, 46.37/47.47, 46.95/46.23. Overlapping native captures: 16,7,4,4 (31 total); serial zero. Across four runs both paths delivered 238 changed frames and two repeats, no no-updates, all 240 native captures. Elapsed from first local demand to End submission, with ordered receiver checks and receipt drain separately verified. Aggregate changed FPS across measured active intervals approx 44.44 serial and 44.85 overlapped. Observed workload/timing variation and serial-first run order prevent claiming a meaningful throughput gain. Keep --pipeline explicit and off by default; do not claim 1080p60 sustained or pipeline faster. It improves opportunity for overlap and lets foreground process events during CPU work but native capture and CPU worker shutdown cannot be guaranteed preemptible. Initial benchmark and all repeats preserved in benchmarks/ordered-pipeline-validation-20261127.txt and benchmarks/ordered-pipeline-repeat-20261127.txt (repeat PID 10584 exit 0, 8.69 s).

Artifact dist/intralink-windows-x64-ordered-pipeline-wgc-portable-preview.exe SHA256 f1a117401f92fd1176e9f68c0f1cefade65c17426c7e469a68e712a547372454. Next: profile actual demand-to-capture pacing, native WGC waits/readback and receipt/decoder latency; measure controlled alternating A/B with comparable generated content and avoid two independent timer waits. Retain strict local authorization and credit bounds, no speculative readback. Add measured opt-in policy only when evidence supports improvement; design ordered adaptive transition barriers before enabling overlap for v10-v12. Physical authorized multi-device sessions, platform adapters and native codec containment remain open.


### Visual fidelity checkpoint (2026-11-27)

User reported visually corrupted-looking colors during the prior diagnostic. The prior visible dense fixture intentionally alternated high-entropy RGB values; replaced with a calm labeled document/chart scene and stable reference cards. Keep dense stress data in memory. Added explicit `desktop-profile-check --visual` with bounded local captured-reference queue, ordered sequence/tag and full-canvas comparison, exact lossless and explicit lossy scene tolerances. Three targeted scene/codec/corruption tests passed; strict WGC Clippy passed. Full gate PID 9844 runs CPU/NVENC/scalar validation and native diagnostics; evidence benchmarks/visual-fidelity-validation-20261127.txt. Review actual gate exit before release claims. No production codec or wire change. No physical remote presentation or sustained performance claim.


### Visual fidelity final Release qualification (2026-11-27)

Gate PID 9844 exit 0 (280.08 s). Standalone 98/98, CPU workspace 213/213 (50+8+97+44+3+11), NVIDIA-feature workspace 226/226 (54+9+5+97+3+44+3+11), scalar app 58/58 (50+8); strict CPU/WGC/NVENC/scalar Clippy, fmt and locked portable WGC Release passed. WGC dependency graph excludes mini-cuda and mini-nvcodec; Cargo.lock unchanged. Source commit 519337d. Replaced only the confusing visible synthetic stress animation; production capture, encoder/decoder, authentication, wire and session bounds unchanged. Dense stress fixtures continue in memory. Native visual check: 60 changed 1080p frames in each serial and pipelined path, all 124416000 pixels per path compared to actual captured RGB reference (248832000 total), worst per-channel MAE 1.1549, worst 32x32 block MAE 5.2227, fraction with any channel difference >48 = 0.000000 in both runs. Native frames used lossy/tiles path (zero lossless keyframes); exact lossless and injected RGB swap/block corruption covered by unit tests. These observations do not certify arbitrary desktop content or actual remote presentation. Calm scene performance run: serial 42.32 changed FPS, pipeline 43.34 changed FPS, 59 changed +1 repeat each, zero overlapping captures; workload changed from the prior noisy dense animation, so no cross-workload speedup claim. Native retarget 30/30, geometry/device change rejected. Evidence benchmarks/visual-fidelity-validation-20261127.txt. Artifact dist/intralink-windows-x64-visual-fidelity-wgc-portable-preview.exe SHA256 6d55e78d25a6bf4253f87d2ae0646061871a740436bece9487bfdaaca3253157. Next investigate controlled pacing/receipt/decode latency and physical authorized sessions, retain calm visible diagnostics and separate full-pixel integrity from throughput tests; user reported colors, not a proven production codec failure. No 1080p60 sustained qualification.


### Capture-start scheduling checkpoint (2026-11-27)

Replaced independent pipeline issue/local polling cadence with early bounded capture reservation and opaque single-use absolute start grants. Report actual local capture-call start before native work; next grant based on actual previous start, no catch-up burst. Existing eight-credit limit, max two pending, first-keyframe and background/idle constraints, fixed v8/quality, identity and visible approval preserved. Added DemandGate shared by real Host and diagnostics, one pending request, absolute sleep, encoder queue/finish timings and bounded publication/receive sequence trace. ABBA calm scene, separate full-pixel verification, no high-entropy visible pattern. Eight targeted transport tests and two lane tests passed; new gate-specific test added. Full gate PID 5652 in progress; evidence benchmarks/capture-start-grants-validation-20261127.txt; verify actual exit before qualification. No new dependencies, no mandatory GPU or OS global timer changes. See docs/CAPTURE-GRANTS.md.


### Capture-start grants final Release qualification (2026-11-27)

Gate PID 5652 actual exit 0 (282.71 s): standalone 98/98; CPU workspace 217/217 (51+8+97+47+3+11); NVIDIA-feature workspace 230/230 (55+9+5+97+3+47+3+11); scalar app 59/59 (51+8); fmt and four strict Clippy configurations passed. WGC parallel JPEG Release excludes mini-cuda and mini-nvcodec; Cargo.lock unchanged. Source commit 812ca02. New tests reject early/duplicate/canceled/missing starts, verify actual delayed start drives the next grant, one-slot foreground gate and existing ordered credit bounds. No protocol, permission, native timer or mandatory hardware change.

Baseline be69895 executable (verified SHA256) calm scene before/after the new ABBA diagnostic: serial changed FPS 47.85/41.85; old pipeline 47.91/47.20. New ABBA: serial 50.33, pipeline 48.70, pipeline 51.26, serial 47.70 changed FPS. Each run 60 records; old and new pipeline each delivered 118 changed frames and two repeats total. Aggregate changed FPS over printed active intervals approx 47.56 old and 49.94 new (+5.0%); separate short local runs, not a statistical guarantee or physical network result. New serial aggregate 48.98 changed FPS. Pipeline started 4 and 7 native captures while encoder active. New pipeline p50 ranges ms: planned wait 16.626, start lateness 0.725-0.753, actual capture-call cadence 17.430-17.542, native capture 8.276-8.301, encoder queue 0.054-0.055, encoding 8.584-8.810, publication delay 0.031-0.033, local delivery 0.951-1.023, viewer decode 7.489-7.827. Capture cadence p95 24.750-25.029 ms; start lateness p95 7.710-7.877 ms; publication delay p95 6.640-8.640 ms. Distinguish local delivery from wire RTT, ACK arrival and capture-to-photon; first start includes native initialization and is an outlier. Native capture elapsed includes checking/wait/readback; profile these separately next. Do not claim pipeline always faster, 1080p60 sustained, or enable it by default.

Full visual regression: serial 60 changed frames/124416000 pixels, pipeline 59 changed frames/122342400 pixels (one repeat), 246758400 compared pixels total; max channel MAE 1.1548, max 32x32 block MAE 5.2227, fraction with any channel error >48 = 0.000000 in both runs. Zero lossless keyframes in native fixture, exact lossless covered by unit tests. Native retarget 30/30 and geometry/device rejection passed (47 ms, one readback). Evidence benchmarks/capture-start-grants-validation-20261127.txt. Artifact dist/intralink-windows-x64-capture-grants-wgc-portable-preview.exe SHA256 2ee950a745bcd3414b7ee81a4547b71cc878861c34185598a4293735635e8723. Next: local readiness/readback and GUI publication timing, optional cancellation-safe per-session Windows high-resolution timer independent of CUDA, measured sustained runs with calm content, true ACK and actual presentation metrics, then adaptive transition barriers and authorized physical multi-device qualification. Read docs/NEXT-MODEL-PROMPT.md for the latest continuation mission.


### WGC capture timing qualification (2026-11-27)

Gate PID 8404 exited 0 (279.16 s): 98 standalone, 218 CPU workspace, 231 NVIDIA workspace, 60 scalar app tests; fmt, four strict Clippy configurations, locked WGC portable Release, pipeline, visual, capture-lock, retarget (30/30), geometry and lockfile/diff checks passed. No mini-cuda or mini-nvcodec in the WGC graph. Implementation a303d03. Evidence: benchmarks/wgc-capture-timing-validation-20261127.txt and benchmarks/wgc-capture-lock-repeat-20261127.txt (repeat PID 22308 exit 0). Normal pipeline ABBA serial 44.20/45.30 changed FPS and overlap 45.85/47.16; not a speedup over the previous short runs. For the two ordinary overlap runs, native capture p50 7.059-7.911 ms, Map p50 5.799-6.621 ms/p95 9.012-10.548 ms, scale submit p50 0.322-0.342 ms, staging copy submission p50 0.004 ms, row-copy/unmap p50 0.781-0.831 ms. Start lateness p95 7.606-7.831 ms, publication p95 8.303-9.140 ms. Map includes queued GPU work and is not an isolated GPU execution measurement. The 60-sample p99 equals worst; longer samples are needed. Lock ABBA original 43.25/45.71 versus bounded 43.13/47.75; repeat original 43.80/43.59 versus bounded 42.19/43.04. Only 5 of 720 timed attempts encountered callback contention, all in the repeated original policy; the bounded-lock branch did not encounter actual contention. No reproducible gain or contended-path qualification; retain existing Host policy. Visual runs compared 479001600 pixels in 231 changed frames (including independent experimental repeat), max channel MAE 1.1546, max block MAE 5.2227, no pixel channel error above 48. Native local generated-window/QUIC loopback only; no physical presentation or sustained 1080p60 proof. Artifact dist/intralink-windows-x64-wgc-capture-timing-portable-preview.exe (15286784 bytes), SHA256 52a91ed5e69fbe150d191fc8eef8780246f91ca2ae59f19f4b03fc00f72dfde4.

Next: prioritize D3D11 Map synchronization and bounded authorized staging/copy overlap (no speculative readback, no extra demand credit, preserve exact source generation, cancellation and ordered publication), plus a CUDA-independent optional absolute-deadline timer. Existing TimerWorker uses a shared response receiver; design request-specific replies and cancellation-safe shutdown before using it in a select loop. Keep Tokio portable default and compare both under identical scenes with longer runs. Separate actual ACK arrival and presentation from current local delivery. Adaptive transition barriers, physical device sessions and decoder containment remain unqualified.


### Staged D3D11 readback qualification (2026-11-27)

Implementation 507afc0. Build/automated gate PID 18660 exited 2 (300.83 s) ONLY at the concurrent-build guard after successful locked portable Release; 98 standalone, 219 CPU workspace, 232 NVIDIA workspace, 61 scalar app tests, fmt and four strict Clippy configurations all passed. WGC dependency tree excludes mini-cuda/mini-nvcodec. No Rust warning or error. After confirming the competing Rust build ended and verifying the exact Release hash, native gate PID 7624 exited 0 (33.58 s): geometry including exact synthetic staged RGBA/pending overwrite/reset/duplicate completion/reuse/cancel-drop and fresh recovery, pipeline, visual, capture-lock, staged-readback, retarget 30/30, diff check and unchanged Cargo.lock all passed. Repeat PID 20252 exited 0 (17.15 s); no cargo/rustc detected at native-run boundaries. Evidence benchmarks/staged-readback-validation-20261127.txt, staged-readback-native-20261127.txt and staged-readback-repeat-20261127.txt. Preserve the initial exit 2 as a real guard outcome, not a failed Rust test.

Same 1080p60 Compact quality75 calm window, ordered two-demand pipeline, real authenticated local QUIC. First ABBA 180 records each: blocking changed FPS 51.56/47.41, staged 48.73/45.81; repeat blocking 48.10/45.14, staged 48.09/49.76. Across both comparisons blocking 708 changed frames over 14.766 s (~47.95 FPS), staged 712 over 14.816 s (~48.06 FPS). Staged delivered 7 repeats and 1 no-update, blocking 12 repeats. Not a reproducible throughput gain. Four staged runs performed 946 Map polls. Map CPU-call p50 blocking 3.849–7.121 ms vs staged 0.032–0.051 ms; publication delay p95 blocking 0.089–8.413 ms vs staged 0.077–0.147 ms. The improvement is in foreground blocking/publication tails, not elimination of GPU work; staged interpoll p50 7.690–9.227 ms, full capture p50 staged 9.107–10.917 ms vs blocking 5.218–8.462 ms. Timer granularity, scheduling and other foreground work remain confounded. Keep experimental policy disabled for ordinary Host; compare explicit high-resolution wait next. Normal 60-record pipeline changed FPS 50.52/47.50.

Full-pixel visual checks across ordinary, bounded-lock and staged runs compared 609638400 pixels in 294 changed frames, including 116 staged frames/240537600 pixels. Max channel MAE 1.1542, max block MAE 5.2227, large-error fraction 0 for every run; no evidence of arbitrary-content or physical presentation certification. Native geometry/retarget gates passed. Application-level cancellation during a pending GPU readback is not separately fault-injected; native dropped-copy recovery is verified. No physical 1080p60 proof, no mandatory GPU/NVIDIA, no wire or credit change.

Artifact dist/intralink-windows-x64-staged-readback-wgc-portable-preview.exe, 15313408 bytes, SHA256 989a1fdb2a8181cc5a7784dcad32ad9e2f2902d01e3c8dd729aafd2cfdb83b8f.

Next: implement optional CUDA-independent Windows high-resolution absolute-deadline waiting with request-specific replies and safe cancellation. Preserve portable Tokio as default; measure both capture grant and staged poll lateness independently (do not infer timer granularity from interpoll wall time alone). Prefer bounded event/readiness notifications when supported by the actual driver; compare same-scene longer ABBA including no-update, true ACK arrival, CPU/RAM and actual publication metrics. No global timer changes or busy spin. Before enabling staged Host, exercise cancel/timeout/closure/geometry change while staging is pending, verify exact generation and authorization, and establish reproducible benefit. Adaptive pipeline barriers, physical sessions and decoder containment remain pending.

## Public preview and independent KVM checkpoint (2026-11-27)

User explicitly changed priority to public releases, practical README/quick start and independent mouse/keyboard sharing. Public release v0.22.0-preview.1 is verified on GitHub at https://github.com/willerxar-cmyk/IntraLink/releases/tag/v0.22.0-preview.1 (source tag 7b85070, qualified staged-readback code 507afc0). Preserve its assets; do not overwrite tags. Non-force fast-forward push/public pre-release authorized for this repository. The independent input implementation is a0d6933: intralink/input/1, portable canonical bounded state/focus/layout, pinned real QUIC, isolated Windows SendInput sink, focused visible MiniFB control pad, up to eight connected peers, F1-F8 switching or opt-in F9-armed spatial zones, F12 local, Esc close, release ACK before activation. Input-only operation does not need video or NVIDIA. 103 standalone, 231 CPU, 244 NVIDIA, 237 input workspace and 61 scalar tests passed; fmt and five strict Clippy configurations passed. No external dependency changes; Cargo.lock adds only the internal input-win crate. See INPUT-SHARING.md, BUILD-VALIDATION.md and benchmarks/input-preview-validation-20261127.txt for the gate. Physical keyboard/mouse acceptance on distinct devices remains open; automated tests do not inject OS input. Explicit private IPv4 LAN, local input-specific approval, bounded session and visible stop required. No global desktop hooks, unattended service, privilege escalation, simultaneous Hybrid direction multiplex or combined video/input command yet. For next work, qualify two authorized distinct physical Windows devices first, then 3/8 and actual input/ACK/application latency, layout, focus, disconnect and release. Add physical desktop-edge switching only after a native source boundary, explicit opt-in and reliable emergency release. Design independently authorized capability channels and reciprocal Hybrid directions, without inheriting screen consent; preserve existing media behavior and the prior timer/adaptive-media roadmap. Do not imply eight physical hosts or sustained 1080p60 are qualified.

### Independent input preview qualification (2026-11-27)

Implementation a0d6933. Gate PID 10164: 103 standalone, 231 CPU workspace, 244 NVIDIA workspace, 237 input workspace, 61 scalar app tests; fmt, five strict Clippy configurations, locked WGC/input portable Release, dependency tree excluding mini-cuda/mini-nvcodec, all three input help commands passed. The last git diff --check subprocess blocked and was stopped (recorded exit -1); an independent git --no-pager diff --check returned 0. No Rust build/test failure. Initial native gate was interrupted by PowerShell Stop treating the normal stderr preview notice as an exception; no diagnostic failure was established. Retry PID 21096 exited 0 (40.08 s): pipeline, visual, capture-lock, staged-readback, retarget (30 samples), geometry passed on the exact Release binary. Four visual checks compared 489369600 pixels in 236 changed frames; max channel MAE 1.1563, max block MAE 5.2227, zero large-error fraction in all four. Native regression uses generated local windows and authenticated loopback only. Short throughput samples are below several prior runs; not a demonstrated speedup or sustained 1080p60 qualification. No physical input injection was attempted. Evidence benchmarks/input-preview-validation-20261127.txt, input-preview-native-20261127.txt and input-preview-native-retry-20261127.txt.

Release binary 15614976 bytes, SHA256 52bf1c495ef7feaa6e1f5021e0fc9f22ccc1bb12d1610198f2730b770b9a72d4, features wgc-preview,jpeg-simd,jpeg-parallel,resource-monitor,input-preview (no defaults). Explicit Windows x64 development preview for private owner-approved LAN; no global physical edge hooks, unattended use, production certification or physical KVM acceptance. Input capability is independent of the read-only video viewer. Preserve prior artifacts and use a new release tag.


### Input queue freshness and ordered cancellation (2026-11-27)

Implementation 09eafd3: bounded 16-command local mailbox replaces only adjacent unsent absolute Move samples when no key/button is held and neither sample has an acknowledgment. No coalescing across drag, chord, wheel or focus barriers; sequence allocated only on actual send. Interactive command age plus ACK budget 500 ms, active heartbeat acceptance budget 500 ms, host observes QUIC closure while awaiting local acceptance. Existing input/1 protocol, native sink, consent, eight-slot bound, Cargo.lock and external dependencies unchanged. Targeted 13/13 tests passed; controlled burst 320 idle samples -> 10 retained, 310 replaced, all 83 wire records in exact order; 80 loopback acceptance RTTs p50 0.445 ms, p95 0.605 ms, max 0.930 ms. No OS input injection or physical latency evidence. Tests include canceled host acceptance and three/eight-host isolation. All five strict Clippy gates, 238 CPU, 251 NVIDIA, 244 KVM workspace and 61 scalar tests passed. Standalone core source unchanged from the 103/103 previous gate. See INPUT-QUEUE.md and benchmarks/input-motion-queue-validation-20261127.txt. Only one Desktop Commander device available; physical Windows KVM qualification, physical desktop-edge integration and independently approved simultaneous Hybrid channels remain pending. Upgrade both peers for new cancellation behavior; mixed-version physical operation not qualified. Preserve portable video and prior adaptive/timer priorities.


Build gate PID 20368: all build/test/CLI checks above passed, including Release and dependency tree (no mini-cuda/mini-nvcodec). The last targeted repetition exited 101 before running because an empty --features argument was lost by PowerShell; corrected targeted retry PID 5288 exited 0 (13/13), with p50 0.565 ms, p95 1.335 ms, max 1.414 ms over 80 local acceptance samples and identical exact 83-record order. Preserve both results. Release binary dist/intralink-windows-x64-input-motion-queue-portable-preview.exe, 15633408 bytes, SHA256 6a655a71b34b514c81f610f25a80ee5edd63f3141ef8175023b9313ffa233dc0. Initial native gate PID 12240 stopped before starting pipeline because an unrelated Rust build was active; do not label it a native diagnostic failure or run benchmarks during competing compilation. See input-motion-queue-retry-20261127.txt and input-motion-queue-native-20261127.txt.


### Preview 3 final native gate (2026-11-27)

The preserved Windows x64 binary (SHA-256 `6a655a71b34b514c81f610f25a80ee5edd63f3141ef8175023b9313ffa233dc0`, 15,633,408 bytes) passed all six native gates without concurrent Rust builds at the gate boundaries. PID 20060 exit 0, diagnostic time 34.00 s. Evidence: `benchmarks/input-motion-queue-native-final-20261127.txt`. Pipeline, visual, capture-lock, staged-readback, retarget (30 samples) and geometry all exited 0. Four visual checks compared 491,443,200 pixels in 237 changed frames; maximum channel MAE 1.1696, maximum block MAE 5.2227, zero large-error fraction. Generated owned test window and authenticated local QUIC only. Ordinary serial changed FPS 40.31/44.77, overlap 44.09/43.06; bounded lock 47.63/49.94 versus ordinary 41.56/45.57; staged 46.43/45.84 versus blocking 47.48/49.35. No reproducible promotion evidence, no sustained physical 1080p60 or physical KVM qualification. Prior automated results are unchanged; no rebuild. Preserve blocked attempts and earlier releases. Windows unsigned private-LAN development pre-release is eligible for publication after archive and remote checks.

Next: Windows/Linux/Android release matrix. Use BASE (Controller) and CLIENT (Host) as simple user-facing roles; preserve durable vault identity and explicit independent grants, and do not enable global hooks or unattended control. Linux X11 native desktop build remains unqualified; Android application is absent. Qualify physical two-device KVM before global edges. No simultaneous Hybrid multiplexing yet. Only one Desktop Commander machine was available. Maintain the portable software video path and existing timer/adaptive-media gates.

### Portable candidate CI checkpoint (2026-11-27)

Preview 3 Windows publication verified at https://github.com/willerxar-cmyk/IntraLink/releases/tag/v0.22.0-preview.3 (tag source 6f6ae57; five remote asset digests matched the local manifest and files). Previous hosted CI run 45999798075 used Rust 1.100.0 and failed strict Clippy on the new chunks_exact_to_as_chunks lint; the Linux desktop link also failed with missing -lgbm. Local qualification used rustc/Clippy 1.96.0. Pin CI to the verified 1.96.0 toolchain and add libgbm-dev to the two Linux desktop dependency gates. Keep warnings denied; adaptation to newer Rust/Clippy is still open and must be tested rather than suppressed. Restrict automatic push CI to main to avoid duplicate tag-triggered builds; PR and manual dispatch stay available.

Manual Portable desktop candidates workflow uses independent Windows x64 (WGC/input) and Linux x86_64 (desktop-preview) jobs. Each checks locked portable dependency graph, strict Clippy, tests, release, actual CLI version, per-platform Cargo notice inventory, package integrity and SHA-256. Linux also checks dynamic library resolution. No automatic public release, native capture or physical KVM assertion from hosted CI. The Windows packager was exercised against the existing qualified binary and notice archive; YAML parsed locally. Linux packaging and dependency inventory require actual hosted execution. Android SDK/NDK are installed on Windows, but no Android application source exists and signing has not been qualified. Ubuntu 24.04 WSL lacks Rust and pkg-config; local sudo is blocked by Desktop Commander policy. No local privilege changes or other-project builds interrupted. Keep Windows preview.3 assets unchanged.

Next: inspect candidate workflow outcomes, resolve any actual Linux build or notice failures, test Linux X11 and Wayland on real authorized devices; implement genuine Android Kotlin integration backed by Rust, and persistent graphical BASE/CLIENT onboarding without granting reciprocal permissions. Existing profile save deliberately rejects role replacement; design explicit authenticated role migration preserving identity, compatible grants, replay receipts and invitation revocation before permitting changes. The current release still has CLI-only setup.

### Desktop onboarding and Linux candidate checkpoint (2026-11-27)

Previous main CI run 46020301355 passed. Portable run 46020325529: Windows candidate complete; Linux strict lint, tests, native Release, actual CLI version and ldd all passed. Linux packaging failed only on missing cookie-factory-0.3.3 notice; fixed exact upstream tree traversal for LICENSES and REUSE metadata, repository subdirectory provenance and cross-host Cargo metadata. Local cross-host Linux dependency inventory succeeded with 375 packages and 672 notice files (not native-host inventory). drm-fourcc 2.2.0 original crate/commit lacks a separate MIT file; preserve original manifest and README and the exact later upstream MIT permission blob with explicit independent-review marker. Do not claim original copyright was present. Final native Linux package must use native Linux build-host inventory; preserve build-only CI artifacts before packaging.

Desktop onboarding implements BASE/CLIENT chooser for desktop-preview and interactive terminal-only fallback; named identity stored inside encrypted vault. Explicit authenticated role migration preserves identity, name, compatible grants and replay receipts, revokes incompatible grants and cancels pending invites; no automatic authority. Old readers may reject changed vaults; no downgrade. CLI and in-memory render tests passed. Standalone vault 13/13 passed; first strict Clippy caught three style diagnostics, fixed with no suppressions. Retry PID 20644 exit 0 (285.25 s): portable strict Clippy, workspace 248 tests, CLI-only strict Clippy and 11 tests, locked Release, fmt all passed. Cargo.lock unchanged for this desktop checkpoint. Logs benchmarks/onboarding-validation-20261127.txt and onboarding-validation-retry-20261127.txt. Preserved Windows binary dist/intralink-windows-x64-onboarding-portable-preview.exe, 15,684,096 bytes, SHA256 d36ec2be1c3ee02f2d3e12dac2bdb947a843017ef024837138102d10d602885f. Exact setup/set-role/rename-device help passed. Native video regression not yet run; concurrent external Rust builds detected (2 cargo, 15 rustc). Do not publish this candidate until six native video gates pass and preserve old preview.3. Physical KVM and interactive role chooser qualification pending. See ONBOARDING.md.

### Preview.4 desktop native and packaging checkpoint (2026-11-27)

Windows source checkpoint 3b62c17 (unchanged desktop code and lockfile at build time). Preserved onboarding executable SHA256 d36ec2be1c3ee02f2d3e12dac2bdb947a843017ef024837138102d10d602885f, 15,684,096 bytes. Native gate PID 14376 exited 0, 35.31 s diagnostics; pipeline, visual, capture-lock, staged-readback, retarget (30/30) and geometry passed. Evidence benchmarks/onboarding-native-20261127.txt. Four full-pixel comparisons: 236 frames / 489,369,600 pixels; max channel MAE 1.1551, max block MAE 5.2227, no channel-error fraction above the defined large-error threshold. Local generated-window authenticated loopback only. Ordinary serial changed FPS 31.62/43.68, overlap 44.33/44.96; bounded lock 45.44/47.42 versus ordinary 42.06/44.98; staged 46.94/44.48 versus blocking 49.16/48.69. No sustained 1080p60 proof or policy promotion. Prior 248 workspace tests, 13 vault tests, 11 CLI-only tests and strict Clippy remain valid.

Linux CI job 140591810705 of run 46024361648 passed strict lint, tests, native release, CLI version, ldd, native-host license inventory, archive creation and integrity. Downloaded artifact dist/preview4-linux-ci-46024361648/intralink-0.22.0-linux-x64-3b62c172e502-candidate.tar.gz, 7,898,745 bytes, SHA256 b930ed269cbc3b33f2c7a9f85a8052c27cf5dddc41450f71c326812e024b1db7. All 687 archive entries checked against internal manifest; binary 18,947,136 bytes, SHA256 075261f0c04d10391088d010cd64ddb2f31be9f655760a8a539102c25c8c23ad. Inventory 374 dependencies / 670 original notice and supporting files. Preserve provenance-review markers for drm-fourcc 2.2.0 and enum-assoc 1.4.2; no independent compliance certification. Physical capture/input and Wayland are not qualified; Linux has no KVM input adapter.

Preview.4 desktop public packaging may use these exact qualified binaries, with the final documentation/source archive and updated manifest. Source tags must exclude unvalidated local Android changes. Keep preview.3 assets and tags intact. Windows chooser rendering/CLI/vault tests passed, but actual interactive setup and physical KVM remain unqualified. No new video-path change. Next: finish Android local setup packaging, strict target lint, license inventory and physical runtime validation, then implement permissioned Linux input adapters and device dashboard. Android signed release remains conditional on authorized signing and actual qualification.

### Preview.4 publication and Android local onboarding checkpoint (2026-11-27)

Public preview.4 Windows/Linux release verified at https://github.com/willerxar-cmyk/IntraLink/releases/tag/v0.22.0-preview.4 (tag commit 07302ef, native desktop source 3b62c17). Six uploaded assets and remote digests verified; Windows portable ZIP SHA256 b32ca36122c7407dd51a4cbb1e4e1119d7bc5b4e0311cdd064226f21d50e77b4; Linux TAR.GZ SHA256 3e5e9cb40cacc7bc22150ce2c23c8d0b9bf9a8dd2433fb243bc633bc333557a9. Final packages carry updated docs and notices. Keep all releases immutable; Android source not in the desktop tag.

Android module apps/android and crates/intralink-android use Kotlin + real shared Rust vault JNI. BASE/CLIENT selection, peripheral detection/recommendation, named persistent identity, unlock, explicit role migration and rename. Local only: no network permission or remote session. App-private encrypted vault, bounded passphrase handling, FLAG_SECURE, explicit backup/transfer exclusions, resource-based UI strings, safe window insets and native vector icon. Optional existing-keystore signing through four INTRALINK_ANDROID_* environment variables; no release key created or used. Cargo.lock only adds the internal Android bridge package, using existing jni 0.21.1; no existing registry version changed.

Initial native ARM64/x86_64 builds succeeded (android-native-onboarding-20261127.txt); Kotlin primitive-array conversion failure fixed (android-gradle-onboarding-20261127.txt). Debug/Release Kotlin, APK Debug, unsigned APK Release and unsigned AAB Release passed (android-gradle-onboarding-retry-20261127.txt). Hardened UI/backup plus actual JNI instrumentation APK built (android-onboarding-hardening-20261127.txt). Strict target Clippy and Release both ABIs exit 0, PID 24944 (167.14 s), android-strict-native-20261127.txt. Final Gradle + validator PID 24400 exit 0, android-final-candidate-20261127.txt: both packaged ABI ELFs and generated-library JNI exports, 16 KiB LOAD alignment, archive integrity, zipalign, actual package/version, no Android permissions, debug/test signatures passed. Release APK/AAB unsigned; lint retains one unsuppressed AndroidGradlePluginVersion advisory (9.3.1 pinned). Original notice provenance review remains open. ARM64 263 native dependencies / 476 notice files; x86_64 264 / 478; JVM exact two Maven artifacts, Kotlin stdlib 2.2.10 and annotations 13.0 (annotations provenance review marker). No connected Android device/AVD/system image found; JNI instrumentation compiles, has not run. No APK/AAB public distribution. Candidate directory dist/android-onboarding-candidate-20261127; SHA256SUMS.txt verified.

- intralink-android-onboarding-debug.apk: 2518901 bytes, SHA256 57a64a9beda286d0fdf48072432706bad06b7b948ed39f1f3f57ff312999e401.
- intralink-android-onboarding-instrumentation.apk: 13894 bytes, SHA256 919a9551613f14ea6eb50f350496013933f1eef2325a0bc1f3c64e17610950c6.
- intralink-android-onboarding-release-unsigned.aab: 2276254 bytes, SHA256 3a5e34af91dd9ef852dc0015fbc704479884af81c76ec047ca979b0adbebb610.
- intralink-android-onboarding-release-unsigned.apk: 2309441 bytes, SHA256 9f04f33bed777bcf3c12c115d239d40b10cbd4a1cd91a0c1bd68b1532586e934.

Next: execute real Android instrumentation and first-run UI on a consented device/emulator; configure an authorized distribution key and resolve the Gradle advisory and license review before public Android release. Implement explicit Android pairing and shared QUIC transport, independent capability sessions and dashboard; then MediaProjection/MediaCodec and permissioned input. Implement Linux X11 input source/sink with visible consent and fail-closed release, then Wayland via compositor portals. Qualify two real machines before physical monitor edges and expand to eight; preserve CPU video path and existing adaptive/timing gates. See ANDROID.md, ONBOARDING.md and INPUT-SHARING.md.

### Android manual pairing and foreground diagnostic implementation (2026-11-27)

Source extends Android preview.5 (versionCode 220005). New portable session.rs implements strict JSON requests (4096 bytes), explicit canonical peer public identity, encrypted directional grants, private numeric IPv4 routes only, local revoke, and existing intralink/probe/1 authenticated direct QUIC. BASE uses the saved outbound route; CLIENT binds its explicitly supplied private address/port and accepts one pinned BASE. No DNS route, public relay, discovery, background listener, automatic reconnect, screen or input authority. Fresh local UI approval and passphrase per diagnostic. Process-wide unique reservation before queuing the worker, stale-ID isolation, cancellation before claim/bind and cooperative cancellation during accept/exchange, explicit endpoint close and vault lock held until completion. Android Activity pause stops active/reserved diagnostic and locks on return; Stop remains available during the worker. One-time process-lifetime Iroh application JNI context installed through the documented API. Manifest requests only INTERNET and ACCESS_NETWORK_STATE. New UI saved-peer dashboard, full ID review, manual pairing and revocation.

Host gate PID 9780 exit 0 (81.12 s): strict Clippy and 3/3 actual Rust tests including encrypted persistent pairing and invalid routes/role checks, reservation isolation, real authenticated loopback QUIC and cancellation of an actual listener. Evidence benchmarks/android-pair-probe-host-20261127.txt. Kotlin and instrumentation compilation PID 23364 exit 0 (12.11 s), benchmarks/android-pair-probe-kotlin-20261127.txt; instrumentation additionally exercises pair/revoke and canceled reservation through JNI but not run on device. Native build/strict Clippy PID 1572 in progress at this source checkpoint; do not confuse host loopback with actual Android networking. New native notice archives dist/android-pairing-arm64-notices-20261127.zip and android-pairing-x86_64-notices-20261127.zip passed CRC; same package/version/license graphs as prior candidate (263 ARM64 / 264 x86_64). Gradle release runtime artifacts and POM hashes match prior exact two-package JVM archive. Cargo.lock changes only the internal Android bridge dependency list. Android validator now checks both generated and packaged JNI exports and exact two APK permissions. Existing signed/unsigned artifacts remain preserved; no release signed or published.

Hosted Android workflow 46027401383 previously failed before SDK install (sdkmanager missing, exit 127). Add pinned android-actions/setup-android v3 commit 9fc6c4e9069bf8d3d10b2204b1fb8f6ef7065407 and explicit host test step. CI correction not yet verified remotely. Next complete native ABI gates and new APK/AAB/test/lint/manifest verification, then run physical authorized diagnostic in both directions with Android/desktop, including cancellation and wrong peer. Maintain previous preview.4 desktop release unchanged. Linux X11/Wayland input adapter, signed offline invitation UI, media/input capabilities and simultaneous multi-device manager remain open. See ANDROID.md and SECURITY.md.

### Android CI provisioning and UI lint correction

Hosted run 46029179375 reached the pinned setup-android action and installed command-line tools, but failed on its obsolete default additional package 'tools' (sdkmanager exit 1); set action input packages: platform-tools, while retaining explicit SDK 36/build-tools 36.0.0/NDK 28.2.13676358 installation. This is an infrastructure failure, not a Rust/Android application failure. Android lint found a new SetTextI18n warning on the default port; fixed by using an explicit nontranslatable decimal protocol resource. Lint retry PID 25464 passed (5.51 s), only existing AndroidGradlePluginVersion advisory remains unsuppressed. Preserve lint initial/retry logs. No change to the native transport or its host test results.

### Android preview.5 local candidate qualified for build/package (2026-11-27)

Native gate PID 1572 exit 0 (394.11 s): strict target Clippy and Release for both Android ABIs passed. Native libraries 9,686,504 bytes ARM64 and 11,018,424 bytes x86_64 with the actual QUIC transport. Evidence benchmarks/android-pair-probe-native-20261127.txt. Final Gradle and validator PID 6000 exit 0 (54.31 s), benchmarks/android-pair-probe-final-20261127.txt: APK Debug, instrumentation APK, unsigned Release APK/AAB, lint and runtime inventory all passed. Both generated and packaged JNI export sets exactly 10 methods, ELF architecture and 16 KiB segment/ZIP alignment checked, exact package org.intralink.android version 0.22.0-preview.5 (220005), only INTERNET and ACCESS_NETWORK_STATE permissions in main APKs. Debug/instrumentation signatures verified; release unsigned. One unsuppressed Gradle version advisory remains. Prior 3/3 host tests valid. Native and JVM license graphs unchanged and notices retained (independent provenance review still open). Candidate directory dist/android-pairing-candidate-20261127; all 10 file digests verified; older onboarding candidate preserved.

Source commits 9d32f31 and eff679b are on origin/main. Corrected hosted Android CI run 46029423784 queued at last observation; no remote pass claim. No Android device connected; physical JNI/network/cancellation/UI acceptance not performed. No signed Android public release, no video/keyboard capabilities, no new desktop source changes; published Windows/Linux preview.4 remains latest public release. Do not overwrite previous release assets. Next qualify actual Android diagnostics in both directions, then implement Linux consented input adapter and independent Android media/input capability sessions, signed offline invitations and full workspace dashboard.

- intralink-android-pairing-debug.apk: 21597815 bytes; SHA256 8f1c732b7e659bdeeffbeff544ade603e5f15b92682f4c1ebbff291c39c6d89d.
- intralink-android-pairing-instrumentation.apk: 15508 bytes; SHA256 161fb07c395901bc63cfe900e08fd7ef0f1fadf7290d9a9344f5268fddc079db.
- intralink-android-pairing-release-unsigned.aab: 9638291 bytes; SHA256 6361a8577f78e8e4d13caa1ae8abc43fe0b7d140e8734e3a1199749ae38f9ad6.
- intralink-android-pairing-release-unsigned.apk: 21380501 bytes; SHA256 900de33ba98428136a4ce8d753d8eb9e74cf943f9d531dee94373856671ab025.

### Linux native X11 receiving-host source checkpoint (2026-11-27)

Added opt-in input-x11-preview with new workspace crate intralink-input-x11 (safe XCB 1.7.1 already locked, features randr/xkb/xtest; no new external registry version). Native sink uses physical XKB names, checked XTEST 2.2 requests, RandR 1.5 single-monitor geometry, exact standard pointer mapping, ordered input state, locally held key/button down rejection, owned release with original X11 codes and nonmodifiers before modifiers. Red managed local stop window must be fully visible before listening; click/key in window, close/unmap/obscure, mapping/geometry changes or request failure stop the session. Explicit local X11 login and private IPv4, local terminal approval and independently pinned inbound grant; no background listener, privilege escalation, global capture, XWayland, SSH, public route, multi-monitor or guessed keycode fallback. X11 compatibility guards are not an OS security boundary; cleanup best effort on crash/server failure/local concurrent input. Linux CLIENT only; Windows BASE focused pad remains. Shared input_host.rs/input_command.rs extract existing host approval/transport/cleanup with separate Windows and Linux native boundary. No change to input wire format or video code.

Cross Clippy Linux x86_64 initial PID 29764 found three generated API/import errors, fixed; retry PID 30052 exit 0. Final cross Clippy after release-order improvements exit 0. Windows app strict Clippy exit 0 and 67 existing tests (58 unit + 9 CLI) passed, PID 32704 (143.53 s). New explicit/noninteractive CLI test passed separately, PID 30480 exit 0; final cross Clippy and CLI log benchmarks/linux-x11-final-cross-and-cli-20261127.txt. Preserve initial/retry cross logs and shared Windows test log. Cross check compiles adapter/test source for Linux, not native link/runtime qualification. No physical input injection performed on Windows. WSL lacks Rust, cargo and Xvfb; native hosted qualification is separate.

Manual linux-x11-candidate.yml runs strict native adapter lint/tests, ignored actual XTEST input/release/stop test only in a dedicated authenticated Xvfb display, CPU-only receiving CLI lint/tests, combined portable desktop+input-x11 feature strict lint/tests/Release/help/ldd, exact native-host Cargo inventory and TAR.GZ candidate packaging. Existing portable workflow defaults unchanged; tools accept explicit --x11-input-preview; old release tags/assets untouched. Workspace CI installs Linux XCB development libraries. No hosted X11 gate pass or public release claim yet. Android CI 46029423784 last observed SDK provisioning and host tests passed; target native build underway. Next inspect isolated Xvfb/native CI results, fix real failures, then qualify two physical Linux/Windows devices with visible stop and varied layouts before promoting. Linux BASE native focused input and Wayland compositor portal support, Android physical/MediaProjection/MediaCodec/input, capability multiplexing and physical edges remain open.

### Linux BASE source and hosted Android candidate checkpoint (2026-11-27)

Android hosted run 46029423784 completed SUCCESS for eff679b90bf37a1419daf51dbd245303acf375c8. SDK provisioning, host tests, both ABI strict native builds, Gradle APK/AAB/test, notices and validator all passed. Downloaded exact artifact into dist/android-pairing-ci-46029423784 (hosted archive digest cd349351be52770e9bcafd01834605ad3766b6a2788e116b50dad8d45ec246fd); verified all 10 SHA256 entries and ZIP/APK/AAB CRC. Candidate JSON explicitly reports debug/test signed, release unsigned, one Gradle advisory, no physical runtime qualification. Preserve local Windows-built Android candidate separately; hosted AAB size differs, not a reproducibility claim. No new Android binary source changes or public release.

Linux initial run 46031196903: native strict adapter Clippy and ordinary tests passed, actual receiving Xvfb test failed with X11 BadAtom (ChangeProperty, bad_value 0). XCB atoms_struct defaults only_if_exists=true; now explicitly create required WM_PROTOCOLS/WM_DELETE_WINDOW/_NET_WM_STATE/_NET_WM_STATE_ABOVE atoms on isolated and real servers. Added native focused XCB Linux BASE (source.rs), input_x11_ui.rs, and extracted common input_slots.rs from Windows. Both Linux host and manual workspace enabled by existing opt-in input-x11-preview; no external dependency or wire changes. XKB physical position reverse mapping and per-client detectable auto-repeat, exact window-scoped ordered input events (fast press/release retained), local reserved F1-F8 select on release, F12 local and Escape close. Neutral held-state check, one active focus, old-release/new-activate ACK and post-ACK check, latched focus/leave/visibility/resize interruption, bounded event poll, pipelined local focus/pointer/map queries. Managed startup waits for visibility before opening transport. No global hooks/grabs/root input subscription or automated physical desktop injection. No Linux spatial zones, Wayland or physical edges yet. Source native Xvfb test added; both ignored native tests run only on the dedicated isolated authenticated Xvfb server. Initial native source cross-Clippy error unused import fixed; final target cross-Clippy passed (benchmarks/linux-x11-base-cross-20261127.txt). Windows strict Clippy and 68 tests (58 unit + 10 CLI) passed after shared worker extraction, PID 21280 exit 0, 32.88 s (benchmarks/linux-x11-base-windows-20261127.txt). This is cross-source and Windows host evidence, not Linux runtime qualification. Corrected native CI pending; do not promote a release until actual native gates and candidate archive verification. No physical Android or Linux/Windows pair connected. See INPUT-SHARING.md.

### X11 native regression correction (2026-11-27)

Hosted run 46032192257 passed native lint and ordinary tests, but the two isolated Xvfb tests failed: receiving adapter reported stop window/display changed; source did not observe the F1 selection. The prior BadAtom error did not recur. Preserve these failures. This change compares physical names, complete core keysyms, modifier and pointer maps when a keyboard/mapping notification arrives, rather than treating every identical notification as a topology change. A real mapping change, RandR topology event or local stop still closes the session. Added non-sensitive stop reason labels and record-specific context in the native test, explicit test-only root focus in the disposable Xvfb host, and receiver-side round-trip fences after checked requests from the test driver. No assertions removed and no real desktop injection. Linux target strict Clippy passed (PID 5532 exit 0). Root cause of the remaining Xvfb failures is not fully proven; new CI is required to confirm the correction.

### X11 receiving runtime passed; source branch correction

Hosted run 46033111814: native receiving Xvfb test passed (movement, key and button state, deactivation release, unmapped stop). Native source failed before F1 selection, closed=true. Inspection revealed that the previous automated source edit did not match the formatted match branch; its MappingNotify/Xkb handler still unconditionally closed the pad. Replace that exact branch, batch mapping notifications and compare the complete snapshot before returning events. Add specific generic stop reasons, recognize only WM_PROTOCOLS/WM_DELETE_WINDOW close messages, verify reverse F1 mapping and retain all existing Xvfb assertions. Final target Clippy PID 27544 passed. New hosted validation is still required; no claim of source native success yet.

### Android preview.6 local MediaProjection/AVC diagnostic checkpoint (2026-11-27)

Added non-exported CaptureActivity with generated motion fixture, fresh Android system consent, notification permission/visible Stop and focus/pause cancellation. Non-exported non-sticky CaptureService declares mediaProjection type and enters foreground before obtaining the token; one token/one VirtualDisplay. EncoderDiagnostic owns MediaCodec, input Surface, VirtualDisplay and MediaProjection callback on a single HandlerThread; bounded 15 s capture duration and setup deadline checked between native calls. Stops on local/system request, content resize/visibility change or codec failure. No reading, storing or networking captured output; only counts and timing. Main vault UI remains FLAG_SECURE. CaptureProfiles uses advertised AVC Surface encoder capabilities, portrait/landscape alignment, 1080/720/540 envelopes and configured 60/30/24 fps; hardware preferred, software allowed; not sustained FPS proof. Local diagnostic only, not remote media or control. API 26-32 compatibility keeps narrow Kotlin deprecation annotations on legacy framework consent-result/request and Parcelable accessor paths, not a Lint suppression. No new external registry/JVM dependency. Android version 0.22.0-preview.6, versionCode 220006.

Local Kotlin/Lint PID 1572 exit 0 (24.12 s). Final Gradle Debug/Release/Instrumentation/APK/AAB/runtime graph PID 24452 exit 0 (11.39 s). Actual compiled Kotlin host JVM tests PID 2368 passed 6 geometry and 8 lifecycle checks; included in CI. Instrumentation additionally compiles lease/profile assertions but not run. Final package validator PID 25008 exit 0: exact 10 JNI exports in both generated/packaged ABIs, unchanged native binary hashes ARM64 9131050ff720127ca3a97b1a05589697c52c83929a55d9db65a15a9afa9bc7f4 and x86_64 bbf4293ddeafb20000890f2f945e89233ecd9ee8ab7f0c8d5ee11a4fb2c97149, 16 KiB ELF/ZIP alignment, exact package/version, non-exported capture Activity/service and service type 0x20, exact five permissions (INTERNET, ACCESS_NETWORK_STATE, FOREGROUND_SERVICE, FOREGROUND_SERVICE_MEDIA_PROJECTION, POST_NOTIFICATIONS), debug/test signatures valid, release APK/AAB unsigned. Lint only previous unsuppressed AndroidGradlePluginVersion advisory. PID 30732 verified all ten candidate file digests and same exact registry package/version/license sets (263/264), same Maven artifact/POM hashes; old notice archives valid for unchanged graphs, independent provenance review still open. Evidence benchmarks/android-capture-kotlin-20261127.txt, android-capture-package-20261127.txt, android-capture-final-validation-20261127.txt.

Candidate directory dist/android-capture-candidate-20261127; retain prior preview.5 local and hosted candidates. No connected Android device/AVD; actual OS projection, codec output, stop/rotation/visibility/resource cleanup and cross-device network runtime not exercised. New hosted Android CI is to be dispatched for this source. Existing public desktop preview.4 unchanged. Linux native receiving test passed in 46033111814; source still failed because previous automated edit left unconditional mapping closure in source.rs. Commit 3f01ac0 replaces exact branch and passes target Clippy; corrected run 46033717616 queued at last observation. No physical KVM or release promotion claim.

- intralink-android-capture-debug.apk: 21616463 bytes; SHA256 8ffa9b953a700e9c71b0ff8ee070bcde9f1e786a3ab050ec196d7546db430ae9.
- intralink-android-capture-instrumentation.apk: 16729 bytes; SHA256 18ee543f02634f4b80467f8227303b65b756708c96c9aa7b9fb07cdc8fb1e332.
- intralink-android-capture-release-unsigned.aab: 9656665 bytes; SHA256 935a899dcf324bf885f2555de02e6d03f33a4ca3fc7299e1239a07668a561b1a.
- intralink-android-capture-release-unsigned.apk: 21415541 bytes; SHA256 a3defec86f03b7c6c516d433052db66d11b3b11a66b55b76a9c88595baf4d072.

Final source checkpoint 2636988. Linux retry 46033717616 and Android capture CI 46034096588 dispatched, both queued at final observation. Read the Immediate continuation order in NEXT-MODEL-PROMPT.md.

## Native CI and AVC packetizer checkpoint (2026-11-27)

Linux run 46033717616 SUCCESS at 3f01ac060c85c61acb91af78470e9a7eea5a6ec4: strict X11 lint, ordinary tests, both isolated native Xvfb tests (including F1 selection), CPU-only host/workspace, combined portable Release, ldd, native notices and package all passed. Downloaded exact archive to dist/linux-x11-ci-46033717616/intralink-0.22.0-linux-x64-x11-input-3f01ac060c85-candidate.tar.gz, 8030928 bytes, SHA256 d267c259fef56a8b043a245ea051171b486241b36c6e6319311a6a9bc24d3edf. Independent verification: 687 payload entries (688 total), exact Git docs, 374 dependencies, binary 19264720 bytes, SHA256 153c0f877948310b98047e0f5c6fd08c535e8a0ce5c8de2dbc9dfe443cde0073. Provenance review markers drm-fourcc 2.2.0 and enum-assoc 1.4.2 remain. No physical KVM, real WM, Wayland or global edge claim.

Android run 46034096588 SUCCESS at 26369881090f14d79c3e53638771bc8c1b869b02: host tests, strict native Clippy/Release both ABIs, APK/AAB/instrumentation build, JVM tests, notice inventory and candidate validator all passed. Downloaded dist/android-capture-ci-46034096588; verified all 10 SHA256 manifest entries, exact Git documentation and license, CRC of all seven archives. Hosted unsigned APK SHA256 3c2dab438606195f431fb498d9e952642a67523009d9bf4917a67f8610c9f3b6; unsigned AAB 42ad10c72dc5db7cc10fb4ee24b365b0b6889adb3f78ca8c11da99d61df07917. Preserve distinct hosted/local candidates. No ADB-connected device or configured AVD found; no OS capture or instrumentation execution. Existing unsuppressed AndroidGradlePluginVersion advisory and authorized distribution signing remain pending.

New source: shared Rust AVC Packetizer (Annex B/length-prefixed NAL, immutable CSD, AUD/IDR, exact existing v9 validator, stack-bound descriptors, direct reusable output) and authenticated QUIC demand/receipt test; no wire change, new dependencies or remote capability. 105 core + 61 transport + 3 multi-host tests and strict Clippy passed; additional six-access-unit actual generated native AVC NAL fidelity test and core lint passed (106 core tests including the additional one). Existing Android diagnostic remains count-only. Independent desktop candidate verifier added with four isolated policy tests and real Linux archive verification; future portable/X11 candidate workflows run it. See AVC-PACKETIZER.md and benchmarks/avc-packetizer-validation-20261127.txt, candidate-verifier-validation-20261127.txt, native-ci-candidates-20261127.txt.

Next: do not rerun completed CI candidates unless source inputs change. Use real owner-authorized Android target/emulator to exercise actual instrumentation, MediaProjection/MediaCodec and observe supported CSD, timestamps, portrait geometry, software fallback and stop. Design separate consented media capability and safe bounded decoder path; do not relax v9 loopback or structural profile solely to accept vendor bitstreams. No public promotion of X11/Android candidates: physical KVM, Android distribution signature, independent notice review and physical runtime gates remain open. Preview.4 remains the public release.

## Android preview.7 exact final emulator and package checkpoint (2026-11-27)

Source c8e407beb6a5593845de09fb348b28c50482bc46. Previous Rust checks 46036114826 SUCCESS at 561fd34. Installed official Android 36 default x86_64 image, WHPX usable, dedicated AVD IntraLink_API36_Test at D:\IntraLink-validation-v020\avd; explicit emulator-5562 only. Preview.6 hosted APK/test instrumentation ran successfully. Native system consent refusal and 15 s local capture: software c2.android.avc.encoder 1080x1920, configured 30 FPS, 373 buffers/15006 ms, 3357725 bytes, no active projection/service after finish.

Preview.7: shared Rust bounded NAL type inspection, exact sliced direct MediaCodec JNI buffer, numeric metadata only, no content retention or network access. 107 core tests, strict Clippy both Android ABIs, Gradle APK/AAB/instrumentation and host JVM policy passed. Fixed two SetTextI18n lint diagnostics with localized format placeholders; previous Gradle version advisory remains. First native AVC capture 690 VCL-containing buffers/15001 ms (46.0/s), 23 IDR, zero partial/unparsed/key mismatch/non-increasing PTS. Initial early Stop check timed out on live UI; changed test to verify actual OS projection/foreground Activity and tap anchored Stop. Exact final APK/test reinstallation and full acceptance PID 27644 exit 0: real JNI onboarding/direct buffer bounds, denial and no projection, actual consented capture, 743 VCL-containing buffers/15006 ms (49.5/s), 6874332 bytes, 25 IDR, 1 config, 0 partial/unparsed/key flag difference/non-increasing PTS; fresh consent and explicit Stop; projection null, services empty. Observed picture-buffer rate exceeds configured rate; not proof of actual decoded/presented FPS, encoder pacing or physical sustained 60 FPS. Preserve initial failure and final evidence at benchmarks/android-emulator-preview7-20261127.txt.

Final candidate dist/android-avc-observation-preview7-final-20261127: exact same binaries as tested local candidate, 10 SHA256 entries, exact Git ANDROID.md and preserved notices independently verified, 11 JNI exports, both ARM64/x86_64 and 16 KiB alignments. VersionCode 220007. Debug APK SHA256 a1912edcf409506773dded0d6406f684fae81be833107a77bcd7a0bd0b83e81f; test APK 1f235963d4d10e0f3d073c8d6a57341147015192dc49b3daf1e37a8c2a949028; unsigned Release APK 47d590b11997353a8931300f9f7f382e2d2bae4c54d25826c02d79312f859afb; unsigned AAB b69fa1fd5482cf1fd8d8b73c513c0be7c933faedd0a469616ee735989ec20e73. No dependency/permission/wire changes. No release signing or public promotion. Preserve earlier Linux and Windows candidates and public preview.4.

Next: measure actual encoder format/CSD/PTS pacing and implement bounded producer epoch/IDR recovery and independent receiver profile negotiation. Use safe isolated CPU-capable decoder for generated local fixtures first, validate color/geometry and actual presentation, then explicitly approved private-LAN media sessions using existing Rust transport. v9 stays restricted to loopback; do not equate NAL-type observation with complete AVC validation. ARM64 physical, system-stop/rotation/background/notification cancellation, real two-device probe/KVM, Wayland, independent license/security review and distribution signature remain open. Reuse dedicated AVD with explicit owner-authorized disposable profile; never automate consent on real/personal devices.

## AVC producer and Android preview.8 checkpoint (2026-11-27)

Previous preview.7 Android workflow 46038397574 and Rust checks 46038368103 both succeeded at c6551b3. Downloaded exact prior hosted candidate to dist/android-avc-observation-ci-46038397574; all ten hashes and Git ANDROID.md matched. Preserve prior releases and candidates.

New Rust two-picture local producer (under 4 MiB pending, 150 ms age, 2 s IDR recovery deadline, 250 ms request interval during recovery) clears unsent references after saturation/loss/GOP expiry; existing strict packetizer only assigns sequence when demanded. Local exact mode policy independently bounds approved encoder/receiver operating points, supports portrait, and does not create a wire exchange or permission. SPS prefix observation supports bounded Baseline/Main/High progressive 8-bit 4:2:0 geometry and POC 0/2, not full bitstream admission. See AVC-PRODUCER.md. Final strict core+transport Clippy and 115 core / 62 transport / 3 multi-host tests passed (PID 33368). Generated native fixture recovery via authenticated QUIC passed. External CPU FFmpeg 8.1.1 known-fixture decode verified all 4 retained frames byte-for-byte against original (12,441,600 YUV bytes), maximum sampled YUV error 1; no integrated or remote decoder claim. CPU diagnostic now has a Linux CI gate.

Android preview.8 versionCode 220008 extends the sole local codec owner JNI observation with actual MediaFormat/CSD SPS prefix and increasing PTS interval measurements. Both ABI strict Clippy and Release, Gradle APK/AAB/Instrumentation, host JVM policy passed (PID 18032). Only previous Gradle version advisory remains; no new dependencies, Cargo.lock or permissions change. JNI real instrumentation (onboarding, AVC buffer, SPS boundary) and dedicated API 36 x86_64 emulator acceptance PID 27924 exit 0. Actual software encoder c2.android.avc.encoder, 1080x1920, 30 configured FPS, 353 VCL-containing buffers / 15007 ms (23.5/s), 3690607 bytes, 12 IDR, 1 config, 0 partial/unparsed/key mismatch/non-increasing PTS. Actual SPS profile_idc 66 / level_idc 41, geometry 1080x1920, CSD mask 384, one format event, MediaFormat color raw 1/2/3. PTS min/max 11476/164739 us, span 14399607 us. Actual denial, consent, natural completion, fresh Stop and resource closure all passed. This confirms why v9 fixed High-profile landscape is not universal; do not force vendor data through it. Not physical or presentation FPS evidence.

Local candidate dist/android-avc-format-preview8-20261127, 12 JNI exports, both ABIs and 16 KiB alignment, 10 manifest entries, exact prior JVM artifact/POM hashes and unchanged registry dependency inputs. Debug APK SHA256 01bffd355e5bd10c3f3646b2939e278e8577daa9c1ed60b86620af3d112f20c9; test APK 85fb5f32c2bee70f140c3dfc487cf99eeceb7495855eb4955e38a4e7d06834d3; unsigned APK d433de6a2ec5bb3f19e0afb1bdf36cf762145249497ca9f8d45877526137c487; unsigned AAB 6ba42388f6e99ab6b7f007e9fc475470a240d1c29c018844c9a1d4c40819918b. See benchmarks/avc-producer-preview8-20261127.txt and avc-cpu-recovery-20261127.json. No release promotion. Preserve preview.4 public release.

Next: integrate bounded AVC producer into actual encoder/decoder session using a separately authorized private-LAN media capability, with real IDR request/response verification, full bounded parameter-set/geometry and color validation, negotiated independent decoder capabilities and a safe isolated CPU-capable runtime decoder. Keep strict v9 loopback-only; no arbitrary native decoding until isolation and negative tests. Physical ARM64, physical KVM, rotation/system Stop/background tests, Wayland, signing and independent provenance/security review remain open. Preserve prior artifacts, work on main, do not repeat already passed unchanged gates.

## AVC negotiation and Android preview.9 checkpoint (2026-11-27)

Shared Rust canonical exact operating-point negotiation implemented in h264_negotiation.rs and avc_negotiation.rs, distinct loopback-only Iroh ALPN, bounded canonical 272-byte offers and 288-byte selection/confirmation, role/pinned identity, local independent ceilings, exact echo and FIN. No media/capture/decoder grant or network frame handler. Final strict Clippy plus 117 core / 66 transport / 3 multi-host tests passed (PID 34416); actual pinned QUIC portrait choice, no common mode, wrong identity/nonloopback and altered/trailing confirmation rejections. See AVC-NEGOTIATION.md.

Android preview.9 versionCode 220009: real sync-frame request on the sole consented MediaCodec owner, after IDR/two P pictures and available output drain, bounded observation within 2 s. Native instrumentation uses hash-pinned generated fixture only, actual software c2.android.avc.decoder, 6 original + 4 recovered frames, exact visible planar YUV hashes for all four (12,441,600 bytes) and sampled error <=12. Asset only in instrumentation APK. Both native ABIs strict Clippy/Release, Gradle Debug/Release/AAB/Instrumentation, JVM policy passed (PID 24516). Exact final native/emulator test PID 32312 exit 0: 399 output buffers / 15012 ms, 26.6 buffers/s, 4272652 bytes, 15 IDRs, SPS 66/41 1080x1920, CSD mask 384, one format change, PTS min/max 11965/158965 us and span 14352338 us, zero partial/unparsed/key mismatches/non-increasing timestamps. Actual accepted sync request then observed IDR after 132 ms with PTS delta 39731 us; temporal observation, not causal proof. Consent denial, natural completion, fresh Stop and resource closure passed. No physical/remote runtime decoder or display presentation claim.

Final candidate dist/android-avc-negotiation-preview9-final-20261127; 12 exact JNI exports, 16 KiB ELF/ZIP alignment, both ABIs, 10 manifest hashes independently verified. Exact tested APK/AAB and preserved notices. Debug APK SHA256 5dbe263c9a8807556b35b0d0e0a3d4aa1b03bc13d81dbe376ae9b3a63af4b64a; instrumentation 53f311cc2f7cb97046b5aa3f05e7b857e3d5f633d971e748e1731764dbe026ad; unsigned Release APK ce4fc777a757bbdf839ba9752623662f34d6301c19602b09ed0200f07b13536d; AAB decb804e66be2af04e125d94d29e7aced966c45e00f30f352cba6d36142f2a60. No new dependencies, permission or Cargo.lock changes. Existing Gradle version advisory and signing unresolved. Evidence benchmarks/avc-negotiation-preview9-20261127.txt.

Prior Rust checks 46041237112 Linux CPU diagnostic failed before FFmpeg installation: Microsoft Ubuntu 26.04 external APT repo HTTP 403, apt exit 100; prior Linux workspace tests and release build passed. Restrict only the optional FFmpeg install to the signed Ubuntu source file, keeping signature checks and actual decoder assertions. New hosted CI must confirm correction. Previous candidate runs 46041256987 (Android), 46041261435 (portable Windows/Linux), 46041266854 (Linux X11) were still running at last observation; do not claim success until checked.

Next: qualified real media-session binding to independently approved peer/mode and local consent, safe decoder containment, receiver presentation, real Android producer queue with actual encoder IDR recovery, independent physical ARM64 and two-device Windows/Linux/Android network acceptance, then release. Keep v9 and negotiation diagnostics loopback-only; do not expose arbitrary native decode. Use exact tested artifacts and preserve previous public preview.4. Continue on main, document and verify source/CI and signatures.

## Physical Android/Windows acceptance (2026-11-27)

Owner-authorized physical TB373FU Android 16/API 36 ARM64, 1840x2944 screen, same private Wi-Fi as Windows. Exact local preview.9 ordinary APK/instrumentation installed (app previously absent); native vault, borrowed AVC/SPS, and c2.android.avc.decoder known generated fixture passed (6 original + 4 recovered, exact 12,441,600 visible YUV bytes). No personal screen or input access, no pm clear or firewall change. Four Windows BASE-initiated actual Android CLIENT probes passed; Android totals 1193,1079,1054,1026 ms, Windows 1295,1186,1150,1132 ms. Reverse Android-initiated probe initially timed out; Windows Wi-Fi network classification Public with firewall enabled, inbound UDP restriction suspected but not proven. No claim of reverse success.

New reproducible test harness: tools/verify_android_lan_probe.py, transport example lan_probe_acceptance, Android LanProbeFixture. Uses fresh in-memory Windows identity and app-private temporary encrypted Android vault, actual JNI manual pairing, registry, revocation and closure. Explicit lan-fixture Cargo feature + Gradle -PintralinkLanFixture=true enables generated Compact v12 media test only; Release variants disabled, separate JNI output, package validator rejects fixture symbol on both ABIs. No actual display capture or native remote decoder. Both native test ABIs strict Clippy and Release, default host strict Clippy, Gradle and fixture export rejection passed. Actual physical Android-to-Windows generated video sessions (Windows initiates) passed twice: 60/60 1920x1080 each, 45276 encoded bytes each, all 124416000 RGB pixels per run matched, totals Android/Windows 3605/3689 ms and 3196/3299 ms. No repeats, no updates missing, stats match and revocation/lease cleanup passed. Synthetic low complexity; not a real screen, typical bitrate or sustained presentation FPS benchmark. Preserved test binaries locally dist/physical-lan-fixture-test-20261127 (NOT-FOR-DISTRIBUTION), then restored exact ordinary preview.9 APK/test without clearing data; no active projection/services. See ANDROID-LAN-ACCEPTANCE.md and benchmarks/physical-android-lan-20261127.txt.

Prior source 8b5a9ae: Android 46041256987, portable Windows/Linux 46041261435, Linux X11 46041266854 all SUCCESS; downloaded respective dist/preview8-* candidates, independent SHA256/source docs verified. Prior Rust check 46041237112 failed only at the reported Linux APT repository issue; corrected Rust check 46042543295 SUCCESS, CPU decoder and evidence upload passed. Android preview.9 46042564499 SUCCESS; downloaded dist/preview9-android-ci-46042564499 and verified all ten hashes/exact Git docs. Public release remains preview.4. No new registry dependency, lockfile or permission change.

Next priority: actual foreground physical Android encoder and MediaProjection consent, not automation of system permission on a personal device; use generated encoder fixture when operator is unavailable. Integrate independently consented runtime screen source and presentation using actual physical LAN path; first qualify safe portable media path, then separately admitted AVC decoder and exact negotiated portrait/vendor formats. Physical ARM64 decoder and diagnostic/data-plane subset are now qualified, not screen/input/Wayland/60FPS or production. Keep test builds out of releases; do not expose v9 or negotiation loopback protocols. ADB address is provided separately by the owner in chat, not committed. Work on main and preserve artifacts.

## Preview.10 portable Android screen-source checkpoint (2026-11-27)

Base dd0de83. Prior Rust CI 46044400421 and Android 46044420011 succeeded, hosted Android artifact downloaded to dist/preview9-physical-ci-46044420011, ten exact hashes and committed docs verified. Preview.10 implements normal Android 12L+ read-only foreground preview with separate local peer review + fresh MediaProjection consent, exact pinned inbound grant, one shared native reservation, bounded v12 Compact/JPEG, aspect-preserving 16:9, ImageReader/direct RGBA and shared Rust canvas, no input or background session. See ANDROID-SCREEN-PREVIEW.md.

Core 120 tests passed, strict Clippy, both Android ABIs native Release and Kotlin compiled. Windows fixture optimized build/strict Clippy passed. Initial SDK environment omission and transient PowerShell safety timeout corrected, no bypass; new PluralsCandidate lint issue fixed with neutral formatted string, final Gradle + JVM gates PID 28488 exit 0, only existing Gradle version advisory. Physical TB373FU final normal preview.10 APK/test installed without clearing data. PID 35072 exit 0: actual JNI, AVC SPS, software decoder, local Surface RGBA/JPEG color and geometry passed. Ordinary runScreen JNI using generated Android Canvas/Surface -> ImageReader -> Rust Compact -> physical Windows v12 QUIC passed 60/60 1920x1080 frames, 45276 bytes, all 124416000 pixels exact, Android/Windows 3331/3431 ms total, matching counters, revocation and lease cleanup. This is the normal source adapter and transport, not an actual MediaProjection token or Windows graphical presentation. Separate physical generated Surface AVC encoder c2.mtk.avc.encoder: 1920x1080 configured 60, 120 submitted, 119 observed pictures / 2016 ms, 36346 bytes, 3 IDRs, zero unparsed or non-increasing PTS, SPS High 100/42, sync observed after 24 ms (temporal observation, not causal proof). No actual display capture or sustained remote 60 FPS claim.

Final candidate dist/android-screen-preview10-20261127, versionCode 220010, 13 exact JNI exports, both ABIs 16 KiB, unchanged five permissions, both capture and screen Activity/Service non-exported and correct mediaProjection type. Exact previous dependency artifact/POM hashes and Cargo.lock unchanged. Ten SHA256 manifest entries; debug APK 1427c9143bada5c7ea066c9d476afcf2b7f41bd43efda95bb9d4c204e23cd9b2, test APK e9a0a163159409a7bc75f2bfdec157e1b77c88f9b647916a1a7b8dc7dd8917e7, unsigned APK dc40c450b9a6c3fa922b36650a8b9b154d6266b4b7a530327df2ddffca1f3b53, unsigned AAB afa37b747b27d86ff47474492eee1cc719cd88a0d3fd6aa67592b1a79928c483. PID 36452 exit 0, physical tablet retains preview.10, no active projection/service. No public release or signing. Evidence benchmarks/android-screen-preview10-20261127.txt.

Next: owner must manually approve actual MediaProjection on physical Android after setting up CLIENT and paired BASE; existing graphical desktop viewer uses --negotiate-profile --codec compact --max-height 1080 --max-fps 60. Qualify actual display pixels/presentation, Stop, focus/pause, system stop, rotation, latency/CPU/memory and long-run throughput, independent decoder/AVC transport and physical KVM/input. Do not automate consent on physical device; use generated Surface test while owner absent. Preserve previous packages/public release and existing security policy. ADB route is owner-provided in chat, not repository.

## Physical graphical viewer and dedicated AVD screen consent (2026-11-27)

Base 4aee60c; tablet retains exact ordinary preview.10 versionCode 220010. Extracted the existing desktop bounded software decoder into desktop/decoder.rs without changing decoding logic; production viewer and test example share it. Added opt-in developer example emulator_screen_acceptance with explicit loopback AVD mode and physical generated-Surface-only mode, one queued record, actual minifb window update, bounded duration, ESC and endpoint closure. Physical mode checks every pixel of the deterministic fixture before painting. No personal screen, vault, recording, input, or new app dependency.

Dedicated IntraLink_API36_Test (API36 x86_64) with exact preview.10 normal APK: tools/verify_android_screen_emulator.py used actual setup, pairing and consent UI, temporary local identity and explicit UDP redirection. Initial automation failed on dialog button case (Apply vs APPLY), corrected. Repeat PID 36396: actual OS denial passed, no projection or service after denial; positive OS consent and foreground projection observed (script reached viewer stage after checking dumpsys). Local Windows viewer timed out before receiving session through emulator redir. Separate toybox UDP listener attempts also timed out, inconclusive root cause; no claim of a MediaProjection-to-Windows success. Removed temporary UDP redirect, force-stopped dedicated AVD app, verified projection null and services empty, shut down only that AVD. No firewall or physical screen permission change.

Physical TB373FU ARM64, normal preview.10 JNI with generated Canvas/Surface, actual ImageReader/Compact/v12 authenticated LAN, and exact shared desktop decoder/minifb graphical presentation: PID 9680 exit 0, frames=60 bytes=45276 repeats=0 no_updates=0 changed=60 fixture=60 first_ms=1264 total_ms=3368 decode_us=4607 presented=60 active_span_ms=2090 presentation_us=737321, Android session 3292 ms. Repeat PID 7572: 60 frames, same 45276 bytes and all pixels correct, first_ms=1233 total_ms=3341 decode_us=3800 presented=60 active_span_ms=2079 presentation_us=741615, Android session 3258 ms. Across two runs 248832000 exact RGB pixels submitted to window; observed first-to-last new-frame rate ~28.2/28.4 fps at negotiated 30; first-frame/session durations include network setup and are not one-way latency, window update time includes pacing, no monitor-photon measurement. Low-complexity generated content only. Actual full-screen physical MediaProjection and sustained 60fps remain unqualified. Tablet no active projection/services, original app data preserved, no APK update needed. Windows example SHA256 2eb7ee7ecd5c357135efa6a671a288603edc3e4da1948d41885e776294c7aa95. Strict desktop all-target Clippy and optimized example build PID 31292 exit 0; final example Clippy/Release PID 34136 exit 0.

Previous preview.10 hosted Rust CI 46046978230 and Android 46046993576 SUCCESS. See ANDROID-SCREEN-PREVIEW.md and benchmarks/android-screen-window-20261127.txt. Reproduce physical generated window with tools/verify_android_lan_probe.py --direction inbound --surface --window, explicit owner-selected addresses and compiled example. Do not automate system capture approval on physical Android. Next: operator pairs physical CLIENT and Windows BASE and accepts fresh OS permission on tablet; existing production view-desktop --negotiate-profile --codec compact --max-height 1080 --max-fps 60; qualify real screen, cancellation/rotation, long-run profiling and 60 FPS, independent input/KVM. No public release or signing.

## Owner-authorized physical MediaProjection to Windows (2026-11-27)

Base 00eb0c4. Physical TB373FU Android 16/API 36 ARM64, exact ordinary preview.10 versionCode 220010 unchanged. Owner was available and manually granted notification permission and system screen sharing. Added tools/verify_android_screen_physical.py (explicit ADB Wi-Fi device, fresh profile only, normal app UI and local temporary paired identities, never clicks system dialogs or grants permissions). Acceptance viewer adds explicit private --approved-preview mode using the existing bounded v12 software decoder and graphical window, 1080p/60 ceiling, no remote input or recording. The owner remains on the generated preview Activity; marker checks withhold unrecognized startup frames and stop on loss after recognition. This is a limited diagnostic content check, not a general privacy guarantee.

First physical attempt PID 35916: real manual OS consent and active foreground projection, first actual received/decoded frame failed preview-marker validation. No successful full presentation claim from that run. Closed endpoint, removed only created disposable test vault and checked no active projection/services. Corrected the acceptance viewer (not Android APK) to decode in order while showing black during bounded startup; only present recognized fixture, count withheld separately, fail after 3 seconds without recognized preview or on subsequent loss. Final strict Clippy and optimized build PID 26388 exit 0.

Second physical attempt PID 35104 exit 0: real on-device manual consent, actual MediaProjection -> ImageReader -> normal runScreen JNI -> Compact/JPEG v12 QUIC -> shared desktop decoder -> minifb window. frames=799, bytes=5794111, repeats=0, no_updates=1, changed=796, fixture=796, first_ms=171, total_ms=15073, decode_us=37918, presented=796, active_span_ms=14886, presentation_us=12856537, withheld=3. 795 intervals over 14.886 seconds = 53.41 new presented frames/s; encoded media payload mean ~3.08 Mbit/s over total session, excluding transport overhead. First valid frame is viewer-start-to-first-recognized-frame, not one-way capture latency. Window submission includes frame pacing, not monitor-photon timing. Real foreground preview content, not arbitrary apps, not H.264 over network or sustained general 60 FPS. Both projection and service closure verified; temporary profile removed without clearing app data. Tablet ordinary preview.10 retained; notification permission granted by owner remains. No firewall change, no physical consent automation.

Evidence benchmarks/android-screen-physical-20261127.txt. Final Windows example SHA256 ddab6598043d6855416bf8d40ccd71d482823ddbbfab7859317016346ff0947d. Reproduce with tools/verify_android_screen_physical.py and explicit owner-selected device/private address and compiled example; require absent profile, never overwrite an existing user profile. Follow the actual on-device consent. Preserve previous artifacts. Next: physical repeated 60 FPS tests with diverse motion/complexity, improve presentation pacing, collect resource and actual latency measurements, test local/system Stop, focus/rotation/denial, separately qualify H.264 transport, dashboard/input/KVM. No public release or signing.

## Preview.11 physical entire-display navigation (2026-11-27)

Base 434bac2. User explicitly authorized physical tablet navigation and manually accepted actual Android system capture consent for each session. Separate 90-second entire-display scope added, default 15-second preview retained. Foreground service notification/Stop, screen-off/lock watchdog, task removal, resize/system-stop cancellation, no new permission or persisted screen grant, no remote input. Navigation enabled only after authenticated VirtualDisplay attachment. Main normal APK preview.11 installed on TB373FU API36 ARM64; native JNI, software decoder and Surface RGBA/JPEG instrumentation passed. Both native ABIs strict Clippy/Release, Gradle APK/AAB/debug/test/lint, host JVM and Windows example strict Clippy/Release passed. Only prior AGP upgrade advisory; fixture-only SDK target advisory. Unchanged Cargo.lock and exact prior JVM artifact/POM hashes. Candidate dist/android-navigation-preview11-20261127, 10/10 hashes verified, 13 exports and 16 KiB alignment, unsigned release. Prior hosted Rust run 46050275979 SUCCESS.

Actual local generated H.264 1920x1080 60fps 20s clip, MediaPlayer VideoView, offline WebView, real calculator via ADB (not IntraLink remote input). Four owner-consented physical sessions exercised actual real display and Windows graphical output. Initial video phases: 906 frames/21.245s/216010036 bytes; 562/21.439s/168471049; 624/21.539s/181447905; 498/21.417s/142813687. ~23.3-42.6 changed presentations/s; ~53.3-81.3 Mbit/s encoded payload. JPEG fallback dominant during complex motion; native player itself prepared and rendered source. Corrected actual logical landscape 2944x1840 versus unrotated panel size; verified WebView scroll 5903, 5895 and 6657 pixels. Real calculator 12+34=46 confirmed in runs 1-3; video return in runs 2/3, third 665/13.065s=50.9fps, 104009084 bytes, 14 distinct advancing native playback samples. Third measured sample Android PSS 124242 KiB and viewer Windows working set 43372544 bytes; no peak/CPU% or latency claim. See benchmarks/android-navigation-preview11-20261127.txt. First run failed harness Activity return; second expected new player event; third expected old process log prefix despite valid playback after recreation; fourth calculator ADB timing only dispatched 5/7 keys, full 90-second formal completion gate NOT passed. Fixed verifier for Activity return, actual rotated coordinates, playback position and epoch timestamps across process recreation; final batched seven-key ADB command tested separately after stream closed and current result 46 verified. Do not claim final updated entire harness passed. All real app switching/scroll/video playback component observations are distinct from failed full acceptance.

No projection/service or test vault remains; independent test-only fixture uninstalled after preserving exact files dist/navigation-fixture-local-20261127, normal preview.11 remains installed. No user profile clear or external browser/accounts, no recording; notification permission remains owner granted. No firewall changes. Public release remains unchanged. Next: rerun corrected integrated acceptance, separately qualify Stop/rotation/lock, benchmark decoder and producer CPU/bandwidth and implement a separately admitted accelerated AVC network path with safe decoder and portable fallback. Video throughput is variable, not qualified 60 FPS. See ANDROID-NAVIGATION.md. Private ADB address is provided by owner separately, not committed.

## Preview.12 portable motion and physical generated quality (2026-11-27)

Base 77c3de7; implementation 318f853. See PORTABLE-MOTION.md and benchmarks/android-portable-motion-preview12-20261127.txt for exact evidence. Soft 24Mbps payload-aware dense JPEG policy, sparse lossless recovery and shared desktop JPEG scratch reuse without new wire/permission/dependency. Final core 123 tests, desktop 53 + example 1, strict Clippy, both ABI Release, APK/AAB/host JVM gates passed. Physical generated Android Canvas/Surface/ImageReader/ordinary runScreen JNI -> pinned private v12 QUIC -> actual Windows window: 210/210 presented, 36673044 bytes vs 65949035 baseline, same old receiver 52.83fps vs 37.08/39.11fps; separate new quality receiver 53.15fps and zero mismatches over 145152000 sparse pixels (baseline 1080, intermediate 1195). Dense sampled PSNR reduced 23.472 -> 21.126dB. CPU contention affects timing; not real display, sustained 60fps, latency or hard bitrate acceptance. Final normal preview.12 installed, no projection/service; final candidate dist/android-portable-motion-preview12-final-20261127 10/10 hashes and committed docs verified; unsigned distribution, public preview.4 unchanged.

Physical MediaTek generated AVC: 115/120 pictures, 56.65 pictures/s, ~7.904Mbps actual for 6Mbps requested; all 115 decoded offline software on Windows with unique hashes. Strict v9 rejects actual native SPS/PPS configuration (absent aspect/chroma-location/timing VUI, bitstream restrictions present). Preserve strict v9. Next separately admit bounded vendor format, actual timestamp pacing, safe isolated CPU/native decoder and authenticated network experiment without weakening security; real user-assisted MediaProjection lifecycle and corrected entire-display navigation acceptance, profiling, physical input/KVM remain open. Never automate physical Android consent, overwrite user profile, or expose generated diagnostic binaries publicly. Private ADB target supplied by owner in chat, not repository.

## Preview.13 checkpoint (2026-11-27)

Feature de1b952 and lint formatting fix 43419a4 pushed to main. Read benchmarks/android-input-preview13-20261127.txt and KVM-EXPERIENCE.md. Core 128 tests, desktop 58 tests and final 5 targeted input tests passed; strict Clippy and local Windows optimized development executable built. Windows local dist/windows-input-preview13-local-20261127/intralink.exe (not full portable distribution feature matrix). Actual physical Windows -> Android app-only input test PASS 16 records, maximum ACK 108532 us, visible cursor verified in actual app canvas, text, release and revocation verified. Installed ordinary preview.13 exact physical test APK/test archived dist/android-input-preview13-physical-20261127. No active projection/service. No system-wide Android control or simultaneous screen+input. Focused spatial pad with drag rearrangement and 220ms portal, pure rectangular topology tested, not global edge routing; layout not persistent. Card copy/paste still requires independent full identity review and explicit approval. Build/host JVM passed, package validator rejected SetTextI18n. Formatting fix committed, final Gradle rerun PID 34464 blocked by shared build lock at last observation. Do not bypass or stop unrelated builds. Check actual exit, then validate final candidate and reinstall/retest exact hashes; previous exact physical artifacts are local-test-only. CI exact feature commit runs 46059444635/46059790890/46059794616/46059798749 pending at dispatch, recheck status and exact revision; trigger corrected source builds if necessary. Preserve public preview.4. Next priorities: graphical QR/discovery with secure mutual confirmation, session manager and native Android input with explicit OS consent, persistent topology and physical-edge adapters/portal at both ends, safely negotiated H.264, physical cross-platform qualification and releases. Full continuation mission: docs/NEXT-MODEL-PROMPT-KVM.md.

## Preview.13 corrected candidate verification (2026-11-27)

The former Gradle lock cleared without intervention; PID 34464 exit 0. Corrected final Android candidate retained in dist/android-input-preview13-final-20261127, package and host JVM gates passed, all ten SHA256 entries verified. Exact corrected Debug/test APKs installed and physical Windows-to-Android app-canvas test passed 16/16 records, max ACK 42039 us, cursor/text/release/revocation confirmed, projection null and services empty. This is not system-wide or simultaneous screen/input. Release APK/AAB unsigned and existing Gradle version advisory remains. Hosted Windows/Linux and X11 candidates for de1b952 verified and retained; Linux Xvfb is isolated, not physical KVM. Rust CI at cf558d1 passed; corrected Android CI run 46062585650 was dispatched. Full hashes, paths, exact revisions, scope and blockers: [benchmarks/android-input-preview13-final-20261127.txt](../benchmarks/android-input-preview13-final-20261127.txt). Public preview.4 unchanged. Next implement secure graphical pairing, persistent layout and native consented input/portal integration; do not repeat completed unchanged gates.

## Focused portal rendering and local intensity control (2026-11-27)

Windows spatial input pad only: while SAFE with no active remote target, press F10 to cycle FULL, REDUCED and OFF. F10 remains an ordinary remote key when armed and an active client is selected. The window title shows the local preference. The preference is session-local. The 220ms pending/confirmed visual cue fades in and out; full mode saves at most 89x89 pixels, reduced mode at most 53x53, off mode skips drawing. The renderer restores exactly the previous affected patch and redraws the underlying 960x540 pad only on layout/connection/focus/armed state change. MiniFB still submits the full pad buffer when presenting; no physical compositor or real desktop pixels are captured or distorted. No coordinate mapping, dwell, ACK ordering, session authorization or wire behavior changed. Test details in benchmarks/kvm-portal-patch-20261127.txt. Physical monitor edges, destination-side portal and persistent settings remain pending.

## Preview.14 dashboard and spatial UX (2026-11-28)

Implementation: 1f4b8fd (desktop), 13c86e2 (Android), bc70577 (status resource encoding). The Android dashboard uses native widgets, a centered scrollable layout, named paired-device cards, role-specific actions, card-first pairing and collapsed advanced details. CLIENT copies a card directly only when the private IPv4 route is unambiguous; otherwise review the route manually. Always independently review the full identity and approve pairing; pairing alone cannot grant input or screen access. Separate session consent remains mandatory. Cancelled subpages return to the foreground dashboard; pause clears the cached public summary and locks the vault again. No new permissions, native protocol, dependencies or lockfile changes. The Windows focused spatial pad shows device names and distinct disconnected/ready/active states with local START/STOP and portal intensity controls; existing keyboard shortcuts, dwell/ACK and release safety remain. Layout is still session-local and not a physical desktop edge implementation.

Validation and outstanding exact-build gates: benchmarks/ux-preview14-20261128.txt. Preserve all earlier candidates and public preview.4. Next: complete corrected APK/AAB and emulator acceptance (test argument dashboardUx=true); qualify the exact desktop release and hosted platform candidates. Then persistent named topology, authenticated QR/discovery, session manager, physical consented cross-platform input, destination portal and safely negotiated media. Do not represent local widget tests as physical device acceptance or the card as an authentication secret.

## Persistent spatial workspace (2026-11-28)

The Windows focused spatial pad now restores its last saved arrangement and portal mode when the authenticated BASE identity and exact selected CLIENT identity set match. Selection order and labels may change without changing the identity-to-cell mapping. Review the restored arrangement in SAFE and start from the BASE card (START or F9); no saved preference can arm input, create a grant, specify a route, connect an unselected peer, or restore held input. All existing pinning, per-session approval, exclusive vault lock, foreground focus, neutral-state and ordered release/activation barriers remain.

Drag cards and change portal intensity in SAFE; a bounded local write occurs only after an edit. RESET restores the default arrangement and FULL portal mode. The BASE card and title show save/restore state. A malformed file is not overwritten until an explicit RESET; a different identity set starts a default arrangement and preserves the previous preference until edited. One last arrangement per vault, not a library of saved groups. The 2 KiB versioned sidecar beside the encrypted vault contains public endpoint identities, cell placement and visual intensity, not secrets, routes, session state or authorization. It is plaintext local metadata; protect the directory. Regular-file checks, exact identity-set and canonical format validation, bounded reads and same-directory atomic replacement protect ordinary malformed or partial preference writes, not against an attacker controlling the OS account. Uses the already-locked tempfile package for atomic replacement; no lockfile change or new registry version. Physical topology, native global edge transfer, Linux/Android spatial UI and simultaneous screen/input remain open.

## Preview.14 corrected candidate qualification (2026-11-28)

PID 18448 completed successfully, including the corrected status resource build and dedicated-emulator DashboardFixture acceptance (DASHBOARD_UX_PASS; all seven reported checks true). Candidate dist/android-ux-preview14-corrected-20261128 passed ten SHA256 entries, both ABI/16 KiB/JNI and notice/permission checks; exact corrected debug APK and instrumentation were installed. PID 14892 passed native onboarding, AVC buffer/SPS boundaries, generated software decoder exact recovery (6+4 frames, 12441600 recovered YUV bytes), and Surface RGBA/JPEG. Real emulator runtime, not physical device acceptance. No app service remains. Existing Android Gradle plugin upgrade advisory and absent release signing remain. No public promotion. See benchmarks/kvm-persistent-layout-20261128.txt.

## Graphical signed enrollment (2026-11-28)

Desktop-preview Windows/X11 builds accept the opt-in `--gui` flag for `invite`, `accept-invite`, `confirm-invite` and `connection-card`. The graphical review presents both complete 64-digit hex identities, full validated routing host (up to 253 ASCII bytes, wrapped without truncation), UDP port, validity/expiry, scope and local peer label. Exact lowercase/case-sensitive values are also printed in the terminal; the compact bitmap font renders labels and hexadecimal digits in uppercase. Confirm identity ownership independently over a trusted channel; a self-signed code does not establish human ownership. Check the verification box or release Space, then use the distinct confirmation button or release Enter. Escape, Cancel, window close or deadline aborts without saving; loss of window focus clears verification and held-control state. Already-held, mixed mouse/key or overlapping gestures cannot approve. New invitation review lasts at most 300 seconds; existing invitation review also stops at actual expiry. The signed accept/confirm code is verified by the existing Rust vault and checked again at mutation. No network access, listener, camera, clipboard read, screen/input authorization or new protocol is introduced by these windows.

A generated QR uses the complete existing signed offer/acceptance, integer module scaling and a four-module quiet zone. Generate the QR before the local encrypted write; after successful save print the exact code and show the window. The window closes at actual expiry or at most five minutes. A presentation failure after saving is reported explicitly and does not claim a rollback. The public `connection-card --gui` uses the same renderer but is prominently labeled unsigned and no access grant. Closing a displayed code does not revoke an issued offer or saved grant; use the existing cancel/revoke commands when needed. Passwords remain in the local no-echo terminal; after saving, the password and profile are dropped before displaying the code. The local vault lock stays held until the window closes. Existing terminal text and terminal `--qr` workflows remain; `--qr` and `--gui` are mutually exclusive. No native camera reader or mobile signed-invite integration yet: transfer the exact text through a trusted channel or use an independently trusted reader and paste the payload, never a shortened identity. Android's existing unsigned connection-card workflow remains separate. This is a graphical review/QR display, not a completely terminal-free wizard.

Example: after both devices have exchanged and verified full public identities, use on CLIENT `intralink invite --controller-id BASE_PUBLIC_ID --host CLIENT_PRIVATE_IPV4 --port 45100 --gui`; transfer the signed offer. On BASE `intralink accept-invite --name client --gui`; transfer the signed acceptance. On CLIENT `intralink confirm-invite --name base --gui`. The three operations create only the existing directional pairing records. Each actual session still needs its separately authorized capability. See benchmarks/kvm-graphical-pairing-20261128.txt.

Final optimized Windows source 14ecdda63bbf771fc6cabf4f5513a60daa05dfb2: PID 4508 exit 0 in 118.71s; version and all four GUI command help checks passed. Exact executable dist/windows-graphical-pairing-local-20261128/intralink.exe, 15771136 bytes, SHA256 8fc730719a94cce0cbef2e55cdf2b72d2e813bec6e796d99bfd4119c003a1d5d independently rechecked. Local development candidate only; native generated review/QR test passed, no physical two-device enrollment or optical scan. Hosted Rust checks 46086019362 pending; preserve previous public preview.4.

## Capability-specific LAN discovery and visual input selection (2026-11-28)

The current Windows input-preview build supports `input workspace --choose` (automatically selects the spatial pad). Unlock the local BASE profile in the no-echo terminal. The native selector lists only authenticated vault outbound records, up to 128 local records across eight-card pages, with up to eight selected devices. The first bounded LAN browse starts when the selector opens; Refresh replaces the previous observation. An announcement is only a routing hint, never a connected or authorized status. A missing announcement does not mean offline: the saved route remains available. No new peer, profile, grant, listener or input session is created by discovery or selecting cards. Continue requires a complete focused click and a nonempty selection after discovery completes. Disabled controls cannot activate when the scan finishes under a held button. Escape, Cancel, or close stops the UI and waits for the bounded owned daemon cleanup. The existing explicit local APPROVE, peer pinning and CLIENT session approval remain; the spatial pad still starts SAFE.

On Windows and Linux X11 input builds, CLIENT can explicitly use `input host --bind HOST_PRIVATE_IPV4:45100 --controller base --seconds 300 --advertise-lan`. The privacy disclosure precedes input consent, native stop indicator and private IPv4 bind. A separate `protocol=input-1` DNS-SD TXT tag distinguishes this from `probe-1`; no screen/input permission follows from the tag. Only a randomized instance name, public endpoint identity and private route are advertised. No device name, secret, keypress, vault path or pairing code is sent. Endpoint and owned-input release precede advertisement cleanup. An abrupt kill can leave stale cached announcements; discovery never proves liveness. Existing probe advertisements are unchanged.

BASE may instead use `input workspace --device NAME --lan` (Windows or Linux X11). It performs one finite browse for the selected paired IDs before the normal input workspace approval. No automatic advertisement or scanning occurs in legacy CLI mode without the new explicit options. The shared collector accepts only exact saved identities and the requested protocol, private IPv4 and nonzero port. It limits the scan to three seconds, at most 1024 events, 32 addresses per resolved event, 128 identities and four unique hints per identity, followed by bounded daemon shutdown. Up to four private candidate addresses are passed to the existing pinned QUIC input handshake, retaining at least one valid saved route if available. No persisted route update, implicit grant, relay, public input, remote discovery of unknown peers, continuous background scan or auto-reconnect. The user must still separately pair unknown devices, approve the CLIENT and activate the BASE pad. Linux X11 retains its explicit CLI device selection; Android input advertisement, QR camera import, graphical screen-workspace selector, physical edge switching and physical multi-device acceptance remain pending. The Windows selection window still uses terminal vault unlock and approval. See benchmarks/kvm-lan-selector-20261128.txt.

Final optimized Windows source a3b7df855cd0f9a85b16f72c9936bee772fb96ab: PID 16488 exit 0 in 134.01s; version and input workspace/host help passed. Exact executable dist/windows-lan-selector-local-20261128/intralink.exe, 15870464 bytes, SHA256 31fbbf11ffb5c337319aa2f5d5470115c74f0e6bb5c3ceae5691858ea7b26717 independently rechecked. This is a local development candidate, not physical positive LAN delivery or a public release. Linux X11 CI 46086676597 in progress, Rust CI 46086675521 queued at observation. Prior Linux candidate and all evidence retained in benchmarks/kvm-lan-selector-20261128.txt. Next prioritize Android signed invite import/QR and visual screen selector; maintain separate session consent.

## Preview.15 signed enrollment and QR image import (2026-11-28)

Android now uses the exact existing Rust Ed25519 offline invitation protocol (IL1I offer / IL1A acceptance). The dashboard's Signed pairing / QR code action opens a non-exported FLAG_SECURE activity. CLIENT creates an offer targeted at a BASE public identity (paste its public card or enter the exact ID), with a reviewed canonical private IPv4 route and nonzero port, or confirms the returned signed acceptance. BASE imports a targeted offer and signs the reply; Hybrid can choose both roles. Cancel pending invite never revokes existing grants. Native inspectEnrollment is read-only and does not unlock a vault; native commitEnrollment reopens the existing encrypted vault, checks the exact reviewed local identity, signature, code kind, role, private route, label, time after password derivation and pending/replay state before saving. The UI displays full identities, route and expiry, requires a separate verification checkbox and Apply with a fresh password. Password fields are wiped, including the JNI byte array. The same shared exclusive vault lock prevents concurrent changes. No network listener, session permission or remote input authority is opened. Role/pairing state is never accepted from a remote caller. The parent dashboard relocks on resume.

The signed code is displayed using a native Rust-generated QR matrix with integer scaling and a four-module white quiet zone, expires with the invitation or a five-minute monotonic display cap, and can be copied explicitly as sensitive clipboard text. Closing or backgrounding the code page does not cancel an issued offer or saved grant; if the acceptance is lost, revoke the outbound grant and start again. No code or image is logged or retained as a new file. The QR reader uses an explicit system image chooser, not camera permission, storage permission, or a background clipboard reader. Only a selected content URI is opened, temporarily allowing the nonsecret import form to pause. Maximum 8 MiB encoded input, PNG/JPEG/WebP, source dimensions <=4096 per axis, sampled <=2048 per axis, at most 4 Mi pixels, one detected signed QR payload <=2048 ASCII bytes. Decoding is on the owned worker; cancel/close discards stale results, and native signature/identity/expiry review is still mandatory. Platform provider cancellation is cooperative. Import never automatically approves. Live camera scanning and physical optical capture remain pending.

The pinned qrcode 0.14.1 crate was already present in Cargo.lock and is reused for Android encoding; one new dependency edge, no changed Rust versions. The Android-only QR reader uses com.google.zxing:core:3.5.3, no transitives, JAR and child/parent POM SHA256 pinned in tools/android_jvm_notices.py, inherited Apache-2.0 declaration verified, original LICENSE/NOTICE preserved from exact upstream Git blobs. The candidate validator compares the actual JVM artifact/POM digests and exact native locked graphs and checks the new non-exported activity plus JNI export allowlist. The existing five Android permissions are unchanged. No additional Maven runtime packages besides the QR decoder. Evidence: benchmarks/kvm-signed-pairing-screen-selector-20261128.txt. Preview.15 is an unsigned local distribution candidate; camera, physical bilateral pairing and production signing remain open.

## Screen-only graphical device selection (2026-11-28)

Current Windows and Linux desktop-preview source supports `intralink workspace --choose`. The shared native selector lists existing outbound paired devices with up to 128 records, eight per page, and up to eight selections. In Screen mode it uses saved routes only, no input announcement scan or misleading input availability status; each CLIENT must separately approve screen sharing. Continue selects devices without granting any new capability, then the existing read-only workspace and negotiated receiver resource ceilings apply. The selected vault remains locked. The screen picker supports the same global codec/negotiation, resolution/FPS ceilings, auto-profile and fullscreen options; `--device-limit` is intentionally exclusive with `--choose` (use explicit names for per-device overrides). Existing CLI `--device NAME` and Windows input-only `input workspace --choose` are preserved. No combined screen/input mode, global hook, native physical edge transfer, automatic connection to unknown hosts or wire change. Tested native generated-window rendering of screen and input states, not physical remote screen sessions. See benchmarks/kvm-signed-pairing-screen-selector-20261128.txt.

Corrected exact candidate emulator PID 18932 exit 0 (43.22s): installed exact final Preview.15 Debug and instrumentation APK; SIGNED_PAIRING_PASS and DASHBOARD_UX_PASS, both INSTRUMENTATION_CODE -1; default JNI onboarding, AVC buffer/SPS, software decoder fixture 6+4 frames exact 12441600 YUV bytes and Surface RGBA/JPEG passed, code -1. MediaProjection null and no app services. No physical devices used. Candidate artifact hashes unchanged. Existing Gradle update advisory and absent release signing remain.

Final optimized Windows source 086b45570f21b08889c2573b0936d9808c458aee: PID 13584 exit 0 in 148.96s; version and screen/input workspace help passed. Exact executable dist/windows-screen-selector-local-20261128/intralink.exe, 15881728 bytes SHA256 2f20ea132267410504461d92fb52528cd53215f67e236e0c9a220116fb75f7fe independently rechecked. Android candidate CI 46123708360, portable desktop 46123710355 and Linux X11 46123712448 dispatched for feature commit 086b455; results not yet qualified. No new physical device qualification. Preview.15 signed enrollment/image QR path and screen selector are implemented and locally verified; camera scanning, physical topology/DPI and simultaneous screen/input session manager remain open.

## DPI-aware geometry editor and focused topology pad (2026-11-28)

The current Windows input-preview build adds an independent proportional geometry mode, not a change to the earlier 3x3 spatial layout. To configure without opening a listener or connection, run:

    intralink input topology --device workstation --device notebook

To review the geometry and open a separately approved foreground input workspace:

    intralink input workspace --choose --geometry
    intralink input workspace --device workstation --device notebook --geometry --lan

The BASE metadata is read from the one primary XCap monitor (ID, reported current oriented pixel width/height, effective scale factor rounded to whole percent, and clockwise rotation). No display pixels are captured by the editor. The BASE is anchored at logical (0,0) and cannot be edited. This is OS-reported scale, not physical PPI or a measurement of physical millimeters. Each CLIENT has one primary screen; remote geometry is explicitly user-entered and must be rechecked if it changes. Placeholder 1280x720 cards are marked UNSET and cannot be saved before Apply. Enter current oriented pixel width/height, scale percent (50-400), rotation (0/90/180/270), and signed logical X/Y; the already-oriented width/height are not rotated again. The core converts each dimension into common logical units using rounded pixels * 100 / scale, validates bounds and non-overlap, and projects proportional rectangles with a common integer ratio. Click a field and type digits (negative only for X/Y), Tab to the next field, Backspace/Delete, Apply CLIENT to commit the exact draft. Click a card or Prev/Next to select; drag a CLIENT with a clipped visual ghost, then release to snap near a truly shared edge, preserving tangential offset. The BASE cannot be dragged. Invalid overlap/drop leaves the previous geometry intact; unsaved field edits are discarded when selecting another card. Every selected screen must have a shared-edge path to BASE and fit the viewport before Save. Gaps can be reviewed/edited but cannot make a disconnected selected device operable. Reset returns to clearly unconfirmed defaults; Cancel/Escape closes without writing. Portal intensity is saved independently for this geometry arrangement.

The separate versioned local `.kvm-topology` sidecar is bounded to 3072 bytes and stores public endpoint identities, monitor ID, pixel dimensions, effective scale, orientation, logical positions and visual portal preference. The exclusive vault lock covers all editor work; strict canonical parsing, complete identity set validation, regular-file checks and same-directory atomic replacement are mandatory. Reordering selected CLIENTs does not change their saved placement. A changed BASE identity/monitor metadata or exact peer set does not restore old geometry. Invalid files are explicitly reported and only an intentional valid Save replaces a regular file. This is plaintext local presentation metadata, not authenticated remote monitor data, routes, grant authority or a guarantee against an attacker controlling the OS account. The prior .kvm-layout is unchanged.

After review/Save and existing local session approval, the geometry pad starts SAFE. It maps pointer samples in the visible proportional canvas to the corresponding logical screen, including full normalized endpoints. Click BASE or press F9 while inside BASE and otherwise neutral to arm (BASE metadata rechecked at arming). Crossing uses the first exit of the straight segment between samples with exact rational intersection of the shared edge and the actual destination rectangle; no diagonal corner exit, gap, skipped screen or unavailable CLIENT may activate a host. On crossing, old Deactivate is acknowledged before the 80ms dwell. Any held key/button, uncertain path or second crossing before activation disarms. Destination Activate and the initial one-pixel-inset normalized Move are acknowledged while the source window remains focused, neutral and within the intended destination. A guard failure closes the workspace; no stale held input is forwarded. Once activated, normal input inside that screen uses existing ordered input records; an invalid crossing releases and disarms. F12 releases, Escape closes, focus loss fails closed. Full/reduced/off 220ms portal patch remains a local canvas cue and does not alter input coordinates. The new mode uses no global hooks or actual desktop-edge interception; no destination compositor effect. Only BASE primary metadata is measured, not multi-monitor-per-device or authenticated remote display metadata. Native physical edge source/sink, continuous topology-change monitoring, Linux geometry UI, Android OS-wide input, camera scan and simultaneous screen/input remain separate pending gates.

See benchmarks/kvm-geometry-topology-20261128.txt for exact local regression, native metadata/render and loopback QUIC evidence. No physical CLIENTs were used in this iteration. Preserve public preview.4 and exact previous Android/Desktop candidates; no production claim.

Final optimized Windows geometry source da8acf5749dcd4e80eeed8a1054526f567c4de10: PID 12076 exit 0 in 133.77s; version, topology and input workspace help passed. Exact executable dist/windows-geometry-kvm-local-20261128/intralink.exe, 16004096 bytes, SHA256 63e570d32c51c1a05370ae82effae6bc95f479ed45259af5a85b822f7712700f independently verified. Rust CI 46132401367, portable desktop candidate CI 46132426988 and Linux X11 candidate CI 46132429315 dispatched for feature revision da8acf5; final results pending. No physical CLIENT tests or public release. Geometry mode uses a local projected pad only, not global desktop edges; the inset is one logical pixel. Remote observed/negotiated display geometry, native edge adapters and hybrid ownership remain open.

## Authenticated primary-display metadata (input/2) (2026-11-28)

Windows input-preview supports an explicit second input ALPN, `intralink/input/2`. CLIENT: `intralink input host --bind HOST_PRIVATE_IPV4:45100 --controller base --seconds 300 --advertise-lan --display-geometry`. The local owner reviews the observed primary monitor dimensions, scale and rotation and separately approves input access before the native stop indicator and endpoint open. Only the approved pinned BASE receives the metadata. The host advertises the distinct input-2 protocol hint (no geometry in mDNS). Legacy input/1 and previous Android and X11 clients are unchanged.

BASE: `intralink input workspace --choose --geometry --detect-displays` (or explicit --device names and optional --lan). The selector discovers only input-2 advertisements and uses existing pinned identities and saved private routes. After local approval, connect all selected hosts, display bounded waiting progress for up to 25 seconds, and require valid metadata from each current session. No silent fallback to input/1. The eight-byte display record consists of four big-endian u16 fields: current oriented pixel width, height, whole-percent effective OS scale, and rotation 0/90/180/270. Invalid bounds/lengths and wrong version/identity fail closed. Separate exact v2 hello/ready markers and ALPN; existing 12-byte input event, sequence, ACK, duration, queue, and owner consent policy remain unchanged. Data is authenticated to the paired QUIC peer, not a remote hardware attestation.

The BASE editor opens while the connections are inactive and only idle heartbeats run. Read-only CLIENT dimensions are populated from the current live pinned session. Positions and portal intensity remain editable. Saved placement is reused only if identity set, BASE metadata and all received CLIENT dimensions match. Otherwise show a new arrangement without overwriting previous preferences until explicit Save. No persisted file supplies trusted live metadata. The existing manual offline editor remains available. All selected sessions must stay connected during review, Save and geometry-pad operation; cancellation, timeout or a lost session closes the owned workers and endpoint. F12/Escape cancels the review; the live pad remains SAFE until separately armed at BASE. The Windows CLIENT rechecks its primary monitor metadata before binding, periodically (500 ms polling cadence, not hard real-time), and before activation; the BASE rechecks at arming and periodically. A detected change or enumeration failure stops the session and uses existing owned-input cleanup rather than silently applying a new coordinate transform. F12 is also checked during destination admission. No continuous remote monitor renegotiation, OS-level physical-edge source, multi-monitor-per-device metadata, display capture, global input hooks or destination compositor effect. Production/physical verification of monitor changes, timing, and cross-device input remains pending. Linux/Android geometry adapters remain future work; their existing input/1 flows are preserved.

Final optimized Windows source 3f3330f20a13acea288239531bf4005cf9057e21: PID 7048 exit 0 in 123.53s; version, input host and workspace help passed. Exact executable dist/windows-authenticated-displays-local-20261128/intralink.exe, 16045568 bytes, SHA256 9865be0461d68873b538db01d16d671792a31312a4dfdac5be6b0ce3617c69b3 independently rechecked. Previous da8acf5 packages verified; new CI 46134228112, 46134229235, 46134231588 not yet qualified. No physical cross-device acceptance, no public release. Next: native consented physical-edge source and destination cursor/portal, then shared screen/input session ownership; maintain pinned capability boundaries and preserve input/1 Android/Linux. Monitor metadata authentication is not hardware attestation; periodic change detection requires physical validation.

## Native physical edge calibration and destination cue (2026-11-28)

On Windows input-preview, first save the exact local paired-device topology using the existing topology editor. Then run `intralink input edge-check --device NAME --seconds 30` (repeat --device, 1-8 CLIENTs; duration 5-120 seconds). The read-only diagnostic holds the existing vault lock, uses the identity-matched local topology and checks that the one physical primary monitor agrees with the BASE metadata. Explicit local terminal approval and a fresh focused START CHECK click are required before cursor sampling. The topmost indicator displays a countdown and last valid proposed CLIENT. Approaching a true shared outer edge from the interior and dwelling 80 ms proposes a destination; corners, gaps, stale samples, excessive tangential drift and starting at an edge do not. The physical-to-logical conversion preserves endpoints under fractional OS scale. No keyboard capture, cursor warp/clipping, input injection, endpoint, network message, or persisted pointer history is created by this diagnostic. It deliberately permits the indicator to lose focus while the owner moves across the local desktop; close/minimize, focused Escape/F12, Stop, timeout, monitor mismatch or failed query ends it. It refuses multiple local physical monitors rather than confuse a real OS neighbor with a remote screen. The user may test the saved geometry before any remote session; a proposal is not activation and does not verify CLIENT readiness.

For a separately approved Windows CLIENT input/2 session, add `--entry-portal full` or `--entry-portal reduced` to `input host --bind HOST_PRIVATE_IPV4:45100 --controller base --display-geometry`. Omit the option for OFF. The host allocates one hidden owned layered popup and private 32-bit memory surface before opening the listener. The first accepted Move after each ordered Activate schedules the 220 ms local premultiplied translucent ring/swirl, centered on the approved normalized destination projected to physical pixels. Heartbeats do not retrigger it; key/button/wheel before the first Move cancels the pending cue. Deactivate, End, local stop and cleanup hide it; no new wire record or authority. Full/reduced size 89x89 / 53x53 physical pixels; reused surface, 16ms minimum update interval, no screenshot or desktop pixel read, no global hook, no cursor hiding/warping, no focus acquisition. The layered popup is click-through and nonactivating. Its physical placement uses a scoped per-monitor DPI context restored synchronously. Portal mode also selects the cue used for edge-check proposals. The effect is a locally generated translucent animation, not actual distortion of other apps. The host refuses unsupported multiple local monitors when this option is used; geometry and physical monitor rechecks remain required. The host indicator now refuses minimized/hidden windows. Existing input/1 and input/2 event/ACK formats and grants remain intact; Linux/Android host paths unchanged.

Native physical coordinate conversion, read-only intent detection and destination compositor overlay are implemented. Actual global interception, suppressing local delivery while a CLIENT owns input, native return-to-BASE, physical multi-monitor routing and two-device acceptance remain separate open gates; do not claim global edge switching. No new dependency versions or Cargo.lock changes; existing Windows bindings add GDI, HiDPI and WindowsAndMessaging features. Evidence: benchmarks/kvm-native-edge-portal-20261128.txt.

Final regression PID 8288 exit 0 (114.95s): 137 core, 83 desktop unit tests (6 ignored), 16 CLI tests, explicit native edge indicator PASS, strict no-default Clippy, fmt and unchanged Cargo.lock. Native Windows crate strict Clippy and explicit physical monitor/portal tests passed earlier. Source bab022b17ec97fab8af6bc87aa8e5282a0b7f7bb pushed. Exact Debug development candidate dist/windows-native-edge-debug-local-20261128/intralink.exe, 37307392 bytes SHA256 7c36ae081c3405e55526e10048612be41f5902084700e8d7e564b5298af9eca4 independently verified; version and both new CLI help checks passed. Debug only, not an optimized public release. Rust CI 46135212979, portable candidates 46135213754 and X11 candidates 46135215595 started on feature revision, results not yet qualified. No physical CLIENT acceptance or global capture. Next implement owner-consented native source input ownership and actual desktop edge transfer with bounded release/revocation; keep read-only edge check and existing pad independent.

## Physical desktop edge handoff preview (Windows, 2026-11-28)

Use Windows CLIENT input/2 listeners with separate explicit owner consent, for example `intralink input host --bind HOST_PRIVATE_IPV4:45100 --controller base --advertise-lan --display-geometry --entry-portal full`. On the Windows BASE, use `intralink input workspace --choose --geometry --detect-displays --desktop-edges` (or explicit --device names, optionally --lan). The added mode is explicit; manual, spatial, window geometry and read-only edge-check are retained. Requires one physical BASE primary display, all selected pinned input/2 peers, verified live display metadata and reviewed connected geometry. No input/1 downgrade. In the local indicator click ARM EDGES after releasing local keys/buttons. The local desktop remains usable in LOCAL/ARMED: only physical cursor coordinates are sampled in memory, with a boolean current-key/button neutrality check at proposed handoff, no captured key identities/text outside the temporary foreground surface. No history is retained.

When an interior approach and 80 ms outer-edge dwell yields an approved shared edge, request an owned visible borderless WS_POPUP foreground surface covering the BASE's exact physical primary monitor. Creation and geometry queries use a synchronous scoped per-monitor DPI context. The normal Windows focus API may refuse: show CONFIRM/CANCEL, require a fresh complete focused local click within 8 seconds or stop without remote activation. Never bypass Windows foreground restrictions. Before every activation and entry Move acknowledgment verify foreground window ownership, pointer hit test, neutral input, live indicator and session deadline. No cursor warp before acknowledged activation and entry. Once active, physical position samples relative to the center of the temporary surface drive a common logical pointer with fractional carry; recenter only while the surface owns foreground and the destination point. The mode polls accelerated cursor motion, not lossless raw device events. A 100 ms sampling stall, unsupported/reserved key, focus/geometry loss, invalid sample, revoked/failed session, indicator closure, timeout, F12 or Escape while the control window is focused stops forwarding and closes the owned QUIC workers. Ordinary system shortcuts cannot be globally intercepted by this foreground-only preview; Alt/Super/lock toggles and unsupported keys are not forwarded. F1-F9 work as remote keys in this mode. No cursor hiding, clipping, global hooks, services, elevation or video capture.

The relative cursor cannot cross gaps, skip a device, or transfer a held key/button. An acknowledged crossing has an 80 ms cooldown from completed admission. Old Deactivate ACK precedes new Activate and entry Move ACK. Return to BASE uses the acknowledged normalized entry coordinates and destroys the temporary capture surface after local placement. System focus restoration is left to Windows. Local indicator arm wait <=60 seconds, armed session <=300 seconds in addition to each CLIENT's session lease. Physical monitor/peer metadata rechecked at 500 ms cadence and on local activation. Local failure/stop drops the surface before disconnect; receiver-owned input release occurs through the existing transport/session cleanup, not a guarantee of instantaneous release across network loss. Exact two-host loopback test and native small-window geometry checks are not a physical acceptance test. The test observed Windows refusing foreground acquisition in the remote-run context; the human confirmation and actual full-screen/warp path remain unqualified. This is a temporary foreground source (it covers BASE during remote control), not transparent global desktop KVM, nor a lossless raw-input source. No new permissions, dependency versions or wire formats. Next: physical acceptance, raw relative motion and truly transparent source ownership, simultaneous screen/input, Linux/Android native adapters, terminal-free workflow.

Final optimized Windows source f2bc2aa96ae633902a1854f5b1433e20728c78da: PID 16664 exit 0 (142.71s); version and workspace help passed. Exact executable dist/windows-desktop-edge-handoff-local-20261128/intralink.exe, 16163328 bytes SHA256 d492783c65b76cca7d635fd5713d6dad1b402007cf529ed5bd55a4e701c9ac54 independently verified. New Rust CI 46136391909, portable candidates 46136393455 and X11 46136395982 initiated, final qualification pending. Previous bab022b packages independently downloaded and verified PID 3396 exit 0 (39.89s): Windows ZIP dist/native-edge-ci-46135213754/windows, 7582037 bytes SHA256 cb772f63611869bd2f98d938500316d2ce034cd73007476d9f06220bbf9a71e8, 605 payloads, binary SHA256 1bdcbe7a42bc10a47c6a0e02447e7b9eb0992a55b34cba6653e6489adc8b3d33. Linux TAR.GZ dist/native-edge-ci-46135213754/linux, 7980689 bytes SHA256 ad647c31da68e55faead70925bd33f8e55fe4a8c89eaaba1f16f4ab4273bd9eb, 687 payloads, binary SHA256 f03e3fcaa42f0e643b59107c2f8201885534c205dac0f319fba228138e461fd5. Linux X11 TAR.GZ dist/native-edge-x11-ci-46135215595, 8108673 bytes SHA256 5c03057863843ca15b2cd4b850b5fafa6eaa06c497ea0632b65898765a7b4652, 687 payloads, binary SHA256 28c177f31474905ab80c4685fb8c2cf7672ea98df24d09e67a597d23471a455a. Independent provenance review remains for enum-assoc 1.4.2 and Linux drm-fourcc 2.2.0. Prior packages are not current handoff source. No public promotion, physical CLIENT, human confirmation, full-screen capture or real cursor warp qualified. The foreground surface is a temporary Windows-only preview; transparent raw input remains pending.

## Foreground Raw Input and compact control preview (Windows, 2026-11-28)

The existing --desktop-edges mode is unchanged by default. Add --raw-motion to select the experimental foreground mouse Raw Input source, or add both --raw-motion --compact-control to use a 640x360 physical-pixel panel instead of the full-screen surface:

    intralink input workspace --choose --geometry --detect-displays --desktop-edges --raw-motion --compact-control

Every prerequisite is explicit, including current pinned input/2 CLIENT metadata, local approval and separate arm. The compact panel is placed within the primary BASE monitor around the physical entry point; it does not cover the rest of the desktop. Windows foreground refusal still requires the bounded local confirmation. No global hooks, keyboard raw registration, background capture, cursor clipping, elevation, or new wire records. The temporary owned surface remains necessary for exclusive foreground input. It recenters the local cursor only after the acknowledged activation/entry and while the pointer remains inside the owned window. Fast motion escaping the compact panel, focus loss, unsupported device packet, queue overflow, geometry change, stop, or session loss fails closed. This is not transparent global KVM.

Raw mouse registration uses HID generic desktop page 1, mouse usage 2, with DEVNOTIFY requested, no background/sink flags and no NOLEGACY. The native reader refuses existing process registrations, installs a same-thread owned-window subclass with static TLS state, validates foreground WM_INPUT and exact fixed-size mouse records, rejects absolute/unknown flags and deltas beyond +/-4096, and stores only up to 128 ordered nonzero relative samples with a button-activity bit. The Windows registration readback can normalize DEVNOTIFY to zero; the receiver accepts only zero or DEVNOTIFY, exact mouse identity/class and HWND, never sink or other registration flags. No device handle or input history is retained. Focus loss, destruction and delivered device-change notifications invalidate the batch. Registration and subclass cleanup are scoped to the actual owned target; the raw receiver drops before the window. The observed native registry/lifecycle tests use a hidden generated window and never read hardware input.

The existing virtual pointer processes the raw counts in order with fractional BASE DPI conversion (default one raw count is treated as one BASE physical pixel equivalent, not the OS acceleration profile), stops at the first shared-edge proposal, and discards the remaining transition samples rather than replaying them against another owner. In-screen motion is presented as the final position for a UI tick. Button activity in the batch prevents crossing; keyboard/button/wheel forwarding still uses existing focused-window snapshots, not lossless raw ordered button/key events. No claim of every HID type, high polling-rate qualification or end-to-end latency. The old polled mode remains selectable explicitly by omitting the new flags; no silent fallback on raw error. At return, old Deactivate ACK precedes raw reader cleanup and cursor placement inside the approved primary monitor; compact mode can return outside its small panel. A native test verified exact compact window geometry at actual DPI, but Windows refused automatic foreground in the remote-run test; human confirmation, actual hardware WM_INPUT delivery, high-speed motion, cursor return and cross-device handoff remain unqualified. Keep public release unchanged until physical and packaging gates pass. Next: transparent native source and fully ordered button/key handling, simultaneous screen and input manager, Linux/Android adapters, terminal-free UI.

Final optimized Windows source 3daee9b8a6b927b48d7ee3a5f38bf9cedc5df207: PID 3472 exit 0 (153.89s); version and workspace help passed. Exact executable dist/windows-raw-compact-kvm-local-20261128/intralink.exe, 16186368 bytes SHA256 2dcd89fe9082cff0aed86671616113c64f5e604afffb5218ca86e46c99ae5451 independently verified. New CI 46137454788 Rust, 46137455612 portable, 46137457948 X11 initiated, not yet qualified. Prior f2bc2aa CI packages independently recovered and verified PID 7376 exit 0 (11.79s): Windows ZIP dist/physical-handoff-ci-46136393455/windows, 7604774 bytes SHA256 ce3dc3a0b379199068ac4512aa8da8d01948ef019eb9b4745c6efbe1ac2744ea, 605 payloads; Linux TAR.GZ dist/physical-handoff-ci-46136393455/linux, 7983140 bytes SHA256 cffdcc8957836c726d7e219b142e9bc7df67bf189a85d17fac7ca2708798bf67, 687 payloads; Linux X11 dist/physical-handoff-x11-ci-46136395982, 8110513 bytes SHA256 4a643a1e149f3597c656d2cb23281b0d52bbaa26b2543ec33267d5bebe2e6bb7, 687 payloads. Original independent notice provenance review for enum-assoc and drm-fourcc remains. Prior packages are not current Raw Input source. No physical CLIENT acceptance, hardware WM_INPUT, human focus confirmation, or transparent global input qualification. No public release promotion.


## Current desktop session coexistence (2026-11-28)

The original exclusive encrypted-profile lock remains mandatory for mutations and legacy/Android commands. Current Windows and Linux desktop commands may hold one shared read-only profile lease per independently approved capability, with exclusive screen/input lane locks. See [SESSION-COEXISTENCE.md](SESSION-COEXISTENCE.md) for exact operation, constraints and scope; this supersedes earlier desktop-only exclusive-session statements. Test evidence: benchmarks/kvm-session-coexistence-20261128.txt. Combined viewer-control UI and physical acceptance remain pending.

Final source 352b6e1871bcf5691cef59fb50c5e041c07f4257 (CLI fix 2228decaddbef968647862874b0b3ccbf3812d3c) pushed and verified. PID 9712 exit 0 (112.75s): exact portable Windows features 85 app tests (8 ignored), 19 CLI tests, no-default and desktop-only Clippy, full vault 16/16, dual-capability QUIC 2/2, fmt and unchanged Cargo.lock. PID 18228 exit 0 (145.73s): optimized Windows executable dist/windows-dual-capability-local-20261128/intralink.exe, 16199168 bytes, SHA256 e436dac0916bd07ea2850250430dc01639c53b23b47a5841a3fc8ad48de81969 independently rechecked; version, share-desktop and input workspace help passed. Rust CI 46138650743, portable 46138651861, X11 46138654187 initiated; final results pending. No native simultaneous screen/input acceptance or Android rebuild; no public promotion. Next combined viewer-control UX with independent controls and resource/latency qualification.


## Unified Windows BASE control (2026-11-28)

Current Windows input-preview adds `control-desktop --choose --input-port PORT` for one paired CLIENT, with a single foreground window/unlock and independent screen/input/2 start/stop/arm. See [UNIFIED-CONTROL.md](UNIFIED-CONTROL.md) for exact operating scope, primary monitor confirmation, coordinate mapping, local safety guards and test evidence. Separate CLIENT listeners, physical acceptance, authenticated video-source binding, unified multi-device control and Linux/Android UI remain open.

Final optimized Windows source 4d40277d9403ff1495175fc255da401733bdc26f: PID 18708 exit 0 (127.86s), version and control-desktop help passed. Executable dist/windows-unified-control-local-20261128/intralink.exe, 16341504 bytes SHA256 06ac963d23acc74c95950cdeeaa282a60431bbb45c3dacca6783d7f3178d1678 independently rechecked. Final PID 3752 exact portable full-feature regression 92 app tests passed (10 ignored), 20 CLI, native unified workers and both dual-capability transport tests passed. New Rust CI 46139626941, portable 46139628456 and X11 46139631028 initiated; qualification pending. Prior coexistence source 352b6e1 packages independently recovered and verified by PID 20212 exit 0 (14.47s): Windows ZIP dist/dual-capability-ci-46138651861/windows, 7621070 bytes SHA256 624c5e5d38e1153bf42b046b2de7ad81658ebaeca95d81bb0a6f15e76b30833b, 605 verified payloads; Linux TAR.GZ dist/dual-capability-ci-46138651861/linux, 7991136 bytes SHA256 3ab8cb04e2b4e98b1cc20deddfb4aabe575ffbcfb904c76ee5545071077de39b, 687 payloads; Linux X11 TAR.GZ dist/dual-capability-x11-ci-46138654187, 8118651 bytes SHA256 5f4cd840fa8de09514e32a71d911a62624728cf6118cbb421ea8a89b360f040f, 687 payloads. Independent notice provenance review for enum-assoc and drm-fourcc remains open. No new public release or physical acceptance. Next unified CLIENT-side host launcher and authenticated binding of captured monitor identity to input geometry, then multi-device and Linux/Android UI.


## Unified Windows CLIENT (2026-11-28)

Current Windows input-preview supports `client-desktop --controller BASE --bind PRIVATE_IPV4:SCREEN_PORT --input-port INPUT_PORT` with one local review/unlock, separate capability approvals and stop-only session dashboard. See [UNIFIED-CLIENT.md](UNIFIED-CLIENT.md) for one-primary-monitor scope, independent worker lifecycle, guards and evidence. This supersedes the earlier separate-CLIENT-command requirement for Windows. The BASE still explicitly verifies the primary because the existing screen protocol has no authenticated monitor binding. Linux/Android, multi-monitor, terminal-free and physical acceptance remain open.

Final optimized Windows candidate for feature f44606aa8e38d442f4bf35845417634120a201b4: PID 18628 exit 0 (157.14s); version, client-desktop and control-desktop help passed. Executable dist/windows-unified-client-final-local-20261128/intralink.exe, 16585216 bytes SHA256 1c169ca3b7249c432398a2e9848018446d79beceb3268c1590b62d996b93ebad independently rechecked. Build started after final production CLI grouping; subsequent source adjustment was test-only. CI Rust 46141035501, portable 46141036256 and X11 46141038425 initiated; results pending. Main feature pushed and verified. No new public release, native physical capture/injection test, Linux/Android combined UI or monitor wire binding. Next: explicit authenticated video/input source binding, then integrated multi-device and native Linux/Android workflows.


## Authenticated display binding (2026-11-28)

Current Windows unified BASE/CLIENT supports explicit `--bound-display` on both endpoints, requiring v13 bounded video and input/3 with one fresh pinned display assertion. Direct visual control no longer requires manual matching in this mode; independent local approval and explicit ARM INPUT remain mandatory. Previous modes unchanged. See [DISPLAY-BINDING.md](DISPLAY-BINDING.md) for exact wire, trust boundary, safety and evidence; physical acceptance and other platform/multi-device workflows remain open.

Final optimized source 79c324f31a3484bf7a6bb16a31d50d36d39bf3de: PID 19872 exit 0 (159.21s); version and both bound flags verified. Executable dist/windows-bound-display-local-20261128/intralink.exe, 16668160 bytes SHA256 65a495d50c5360cd1ff0eb7677c152554ce9e083071344aed7a8e057e43ffbf4 independently verified. Rust CI 46142171507, portable 46142172498, X11 46142174561 in progress at observation. Previous f44606a verified archive evidence PID 17400: Windows ZIP dist/unified-client-ci-46141036256/windows, 7742822 bytes SHA256 9e96b7472893ecac50388b811813d30dde3d0281e98d691a5dccbd9caec5751d, 605 payloads; Linux TAR.GZ dist/unified-client-ci-46141036256/linux, 7992534 bytes SHA256 112be17c0e73fde5b4229f04708eb9db3061f44c7717b1b4f5fec48578a8aa81, 687 payloads; X11 dist/unified-client-x11-ci-46141038425, 8121709 bytes SHA256 0694d1aea9706b9f23ef8e5df09b09435333d4e1c8cdee3bcbab39a1efc971fe, 687 payloads. Prior notice provenance review enum-assoc/drm-fourcc remains. No public release promotion or new Android build. Detailed next-model mission: docs/SUPER_PROMPT_INTRALINK.md.

## 2026-11-28 - Bound protocol negative qualification and multi-CLIENT control

Source commits pushed directly to main: `5c16ef139e7839ec99fc18909d3486d107ee6370` (wrong/truncated/malformed binding/echo, unapproved identity, exact ALPN mismatch in both directions) and `06217b57f42ce6bdddf54e98549767d0d19a1997` (multi-CLIENT foreground control, safe ownership transfer, geometry epoch). The latter extends `control-desktop --choose --input-port 45101 --bound-display` to up to eight distinct paired CLIENTs. Each slot keeps its own approved lanes, binding and decoder, and the selected slot reuses one composite canvas. Use F12 release, DEVICES overview, select and explicitly arm. No new owner if release ACK is lost; close the workspace on uncertain ownership. No automatic start, privilege changes, wire changes or new dependencies. Single-client path and previous input/spatial/edge/portal modes preserved. Integrated persistent geometry and transparent physical edge transfer are still open.

Final local regression PID 17748 exit 0: 98 app tests (14 ignored), 22 CLI, 143 core, 16 vault, 72 transport unit and 12 transport integration (7 binding, 2 coexistence, 3 multi-host), four explicitly invoked safe native fixtures passed. Full portable Windows, desktop-only and no-default strict clippy/fmt passed. Earlier strict transport clippy and 7 negative/positive binding tests PID 6524 passed. The native two-CLIENT fixture uses distinct generated pixels and real pinned QUIC, memory-only input; lost release ACK blocked the next activation. Neither native windows nor loopback imply physical input acceptance. No physical capture or injection in this delivery. No sustained 1080p60 measurement.

Prior exact 79c324f source CI Rust 46142171507, portable 46142172498 and X11 46142174561 all SUCCESS. Recovered and verified all three archives including SHA-256, outer/inner manifests, exact Git revision and notice provenance. Android Preview.15 unchanged: all 10 candidate manifest hashes matched; unsigned release APK/AAB remain unsigned. New CI Rust 46143583055, portable 46143632075, X11 46143634421 dispatched on exact source 06217b5. Details, paths, hashes and build evidence: `benchmarks/kvm-multi-client-control-20261128.txt`. Use `docs/MULTI-CLIENT-CONTROL.md` for current workflow. Independent notice review and all physical/production gates remain open; do not promote an older or unqualified candidate. Next: persistent combined topology/ownership integration, safe physical-edge and arrival/return UX; Linux/Android adapters and GUI setup.

Final optimized source 06217b57f42ce6bdddf54e98549767d0d19a1997: PID 21408 exit 0 (169.50s), version and new CLI help verified. Local EXE dist/windows-multi-client-control-local-20261128-06217b57f42c/intralink.exe, 16704000 bytes SHA256 50cdc20e3f5d1baa0614bf094f59b087e44d2f7a80bd68b2944f0e41e274d1f8. Native Windows inventory PID 2704 exit 0, 320 dependencies and 589 notice files. Local ZIP dist/windows-multi-client-zip-local-20261128-06217b57f42c/intralink-0.22.0-windows-x64-06217b57f42c-candidate.zip, 7783648 bytes SHA256 2ee3e8471a1ebabb80a13b348ebc4c7b8ea6f00e4def923c200040a45633c29a, 605 verified payloads, 606 total entries; exact embedded binary/revision matched. Unsigned and not physically qualified. See benchmark record for prior archive and Android hashes. Do not substitute earlier Linux artifacts for the new source; CI is pending.

## 2026-11-28 - Integrated spatial layout and physical KVM phase

Source `4079033949bf60a95193e5d417255becb7dee5f5` pushed directly to main. In the multi-CLIENT `control-desktop --choose --input-port PORT --bound-display` preview, start all independently approved input/3 lanes, release visual control, return to DEVICES and use LAYOUT. The existing topology editor uses current authenticated geometry and the same persistent identity-bound preference; MAP/CARDS toggles proportional layout vs live previews. Fresh session identifiers and BASE observation are reviewed in memory, not saved as grants. KVM starts the existing compact Raw Input foreground engine with the same input slots and separate explicit ARM EDGES. The visual gates remain SAFE and screen workers remain connected at background priority while presentation is paused. Normal stop destroys native capture before bounded Deactivate ACK; on uncertainty cancel all before cleanup, never promote another owner. Close/minimize parent or indicator stops the mode. Wheel activity blocks handoff. Ordinary workspace shutdown now releases the selected owner before passive End ACKs. No global hook, new permission, new wire format or new dependency. Existing standalone modes preserved.

Final local PID 20300 exit 0: 100 app tests (15 ignored by default), 22 CLI and six explicit safe native fixtures passed, strict full portable/desktop-only/no-default Clippy and fmt pass. Two-client fixture verifies persisted map and current session invalidation, blocked physical admission when visual input active, lost ACK and disconnect; new shutdown fixture verifies second CLIENT Deactivate before first passive End. Generated native windows and real pinned QUIC memory-only events, no physical capture or input injection. Python packaging verifier 4/4 passed. New candidate docs include six additional KVM/combined-session manuals. See `benchmarks/kvm-unified-spatial-20261128.txt` for exact evidence, prior artifact hashes and CI details.

Prior 06217b5 Rust/portable/X11 CI all SUCCESS; downloaded exact Windows, Linux and X11 packages independently verified. New source 4079033 CI Rust 46144916640, portable 46144937270, X11 46144939643 started. Preserve prior Android Preview.15 APK/AAB, no Android changes or signing. No new public release. Review outstanding enum-assoc/drm-fourcc notice provenance independently.

Next: improve discreet physical departure/arrival portal and real device acceptance without new global authority; then native Linux/Android adaptation. Linux X11 existing NativeInput checks one RandR monitor covering root and local X11 only, but Geometry currently has width/height only and no trusted scale/rotation/monitor binding. Do not advertise input/3 geometry from guessed values. Qualify an explicit native display metadata adapter and local approval, retain legacy input/1 and CPU-only X11/portable split; do not silently use XWayland. Android Preview.15 remains app-only input, requires native permission and separate consent for any wider scope. Full terminal-free setup, actual physical hardware, mixed BASE monitors, performance and production qualification remain open.

### Windows x64 local candidate, exact revision 4079033949bf60a95193e5d417255becb7dee5f5
- Build/packaging PID 18112 exited 0 (303.90 s). Release EXE version 0.22.0, CLI help checked. `dist/windows-unified-spatial-local-20261128-4079033949bf/intralink.exe`: 16,744,448 bytes; SHA-256 `06744976cc6d54784efa18e604f3b0a16ae20f6fb81a96b194bb6744d5438fd7`.
- `dist/windows-unified-spatial-zip-local-20261128-4079033949bf/intralink-0.22.0-windows-x64-4079033949bf-candidate.zip`: 7,831,472 bytes; SHA-256 `4370e8c98157526c086cc6955c5584cb4382542a8ddf4ef1ef294ec643e487c2`; verifier accepted 611/612 archive entries (one manifest), 320 dependency packages, 589 notice files. Notice inventory under `dist/windows-unified-spatial-notices-local-20261128-4079033949bf/`. Independent enum-assoc 1.4.2 notice review still required. Candidate only; no public release or physical qualification.

## 2026-11-28 - Acknowledged physical transition feedback

Functional source `049bd03b342ecf69c69bdfa76ce643b1c1258374` pushed on main. The physical capture panel now presents an acknowledged entry marker and bounded local 220ms swirl using saved FULL/REDUCED/OFF. The actual OS pointer is not hidden or forced visible. Native arrival at BASE occurs only after acknowledged Deactivate, checked cursor return and capture destruction; the overlay is hidden before a new capture. CLIENT optional entry-portal full/reduced expands after the first native accepted Move and contracts at the last accepted Move after Deactivate. Release cue does not certify another owner. End, invalidation or cleanup hides it. Native generated premultiplied pixels clip to the approved monitor, including negative origins. Optional visual failure disables only that cue, not the already accepted input ACK. No capture overlaid by a native portal, global hook, new permission, wire change, or new dependency. See the Native transition cue refinement in KVM-EXPERIENCE.md.

PID 21016 exit 0: six Windows adapter tests, explicit native arrival/departure no-focus-change and expiry test passed. PID 21600 exit 0: 102 desktop tests, 22 CLI, four explicitly invoked native generated-window/loopback fixtures passed, including three cue modes and exact pixel restoration, multi-client ownership, owner-first shutdown and independently stopped CLIENT lanes. Strict Clippy full portable app and adapter, desktop-only and no-default, fmt passed. No physical input injection/cursor warp in tests. No physical handoff or sustained performance qualification. Prior source 4079033 Rust/portable/X11 all SUCCESS, three exact CI archives independently verified and preserved; see `benchmarks/kvm-transition-cues-20261128.txt` for paths and hashes. New CI Rust 46146335757, portable 46146359714, X11 46146362223 started against 049bd03. Android unchanged and unsigned release candidates preserved. Review pending enum-assoc/drm-fourcc independently. Next implement real X11 native geometry adapter and native Linux combined workflow, with explicit local geometry review, pinned input/3 binding and no guessed DPI or rotation, or qualify physical Windows UX on real owner-authorized devices when available. Preserve all current Windows modes; Android permissioned system-wide input and terminal-free setup remain pending. No new public release.

### Windows x64 local candidate, exact revision 049bd03b342ecf69c69bdfa76ce643b1c1258374
- Build/packaging PID 22132 exited 0 (141.59s); Release version and client-desktop help verified. `dist/windows-transition-cues-local-20261128-049bd03b342e/intralink.exe`: 16,754,176 bytes; SHA-256 `98ea6aeeef096781fced3628b2491949d13b292af5f372dc511d4aa026a7c086`.
- `dist/windows-transition-cues-zip-local-20261128-049bd03b342e/intralink-0.22.0-windows-x64-049bd03b342e-candidate.zip`: 7,838,454 bytes; SHA-256 `8445bbc355e72bf1b95f659b9a8e476a34feaa2097bb2b424c61715ee607ee42`; 611 verified payloads, 320 dependency packages, 589 notice files. Native notice inventory under `dist/windows-transition-cues-notices-local-20261128-049bd03b342e/`. Independent enum-assoc review remains open. Candidate only, unsigned; no public release or physical qualification.

## 2026-11-28 - Linux authenticated X11 input and device roster

Functional source commits `fc367a5f1e10be338c360e48c582033829a8c540` and `475246247428ffdd24713ac5bbcd2a9610c21f71` pushed directly to main. X11 now exposes read-only `input display-info`, and explicit `input host --bound-display` / `input workspace --bound-display` for pinned input/3. Native RandR checks identify a single active output and exact root/CRTC/mode geometry with identity transforms and no panning/reflection/cloning/ambiguity. Scale 100 describes the verified native coordinate domain, not universal desktop UI scaling or physical DPI. Geometry is rechecked after local approval, before activation, periodically and on RandR events; invalidation fails closed. Legacy input/1 and Windows workflows remain intact. Input-only bindings do not confer video permission. The native focused pad now presents up to eight current paired-device cards, authenticated resolution/orientation and connection/owner status. Select only a currently presented matching binding; an observed held selection key across roster replacement cannot authorize the new state. Old owner release must be acknowledged before another activation. No new dependencies or wire format.

Local Linux-target adapter checks and strict Clippy passed (PIDs 18392, 24532, 21696); Windows portable Clippy and 22 CLI tests passed (PID 24532). Full Linux app cross-check on Windows blocked by unavailable cross C compiler (ring, PID 9224); native CI for fc367a5 passed strict lint/adapter tests, actual XTEST input/stop, CPU-only Linux host/workspace, pinned QUIC input/3 with actual isolated Xvfb sink. Latest 4752462 X11 CI 46148188608 passed strict lint/adapter tests and native XTEST source/sink including new roster fixture; full app/build/package steps still in progress at observation. First X11 run 46147877932 full portable step in progress; first Rust run 46147877085 started. Latest Rust 46148187344 and portable 46148211589 started. Check exact final results and independently verify downloaded archives before promotion. Prior exact 049bd03 Rust/portable/X11 all SUCCESS; recovered three verified archives, not the new X11 source. All evidence and full artifact hashes: `benchmarks/kvm-x11-bound-20261128.txt`.

Next: finish combined Linux CLIENT capture/input with same fresh v13/input/3 assertion and separate local approvals, then native Linux unified BASE visual control, topology and physical edge workflow. Do not claim Wayland or multi-output support from this adapter. Android Preview.15 unchanged. Actual physical hardware/cross-OS acceptance, transparent permissioned input, latency/FPS qualification, terminal-free setup, independent notice review and release signing remain open. No public promotion.

## 2026-11-28 - Native Linux bound combined CLIENT and vault lock regression

Functional commits `896a7de81dbbfb243dd924602b470737680e8dbc` (native X11 combined CLIENT) and `8b949cb1ff6ddf01a6565d9ad71357a3ad199f88` (explicit vault lock release), pushed directly to main. With Linux desktop-preview + input-x11-preview, `client-desktop --bound-display` opens a native XCB review/stop panel with full pinned identity and exact observed RandR output. Both approvals initially off, no listeners/native capture before explicit confirmation. One fresh nonce for v13 and input/3; independent grants/ports/capability locks and stop-only live phase. Native screen capture uses persistent direct approved XCB root, 24/32-depth TrueColor in 32bpp, checked actual masks/order/stride/dimensions, no xcap fallback. Shared encoder and screen worker, separate native input adapter; bounded UI leases, stop and geometry guards. Legacy/Windows preserved. See UNIFIED-CLIENT.md and DISPLAY-BINDING.md.

Local Linux-target native adapter strict Clippy, 102 Windows app tests, 22 CLI and explicit Windows combined dual-lane fixture all passed. Native X11 CI 46149466947 on 896a7de passed strict adapter tests and disposable Xvfb generated actual root capture and independent grant/revoke tests, CPU-only X11 app and native input/3 QUIC sink. Full combined app test and release gate still in progress at observation; verify exact outcomes. Prior general Rust CI 46147877085 Linux and 46148187344 macOS failed an existing invalid-capability-path lease test. Corrected successful lock lifetime with explicit unlock in RAII Drop (including partial acquisition), plausible inherited descriptor cause; added deterministic Unix duplicate-open-description regression. PID 14908 strict Clippy and 16/16 Windows vault tests passed; native Unix fix qualification pending. No new dependencies or Cargo.lock changes. Final 8b949cb runs Rust 46149639613, portable 46149640422 and X11 46149768212 initiated. Previous fc367a5 and 4752462 X11 CIs successful and archives independently verified; 4752462 Linux portable job successful and archive verified. These are not the combined CLIENT build. Exact paths/hashes, limitations and evidence: `benchmarks/kvm-x11-combined-20261128.txt`.

Next priority: verify combined Linux CLIENT test/build and vault Unix gate before changing more code; then implement Linux BASE unified visual control against matching v13/input/3, retaining explicit consent and input source boundary. Native Linux physical edge/topology, Wayland, Android permission-aware integration, terminal-free setup, real-device latency/1080p60/multi-monitor qualification and public release/signing remain open. No physical capture/injection in this round (native Xvfb only). Android unchanged. No new public release. Preserve notice-review markers.

### Windows x64 local candidate, exact functional revision 8b949cb1ff6ddf01a6565d9ad71357a3ad199f88
- PID 9304 release build/package exited 0 (143.89s); version/client-desktop help checked. `dist/windows-x11-combined-shared-local-20261128-8b949cb1ff6d/intralink.exe`: 16,765,952 bytes; SHA-256 `c084d6047bdec03ae82cb5f5af533d1a806c65b2ffac924936871a98a468d446`.
- `dist/windows-x11-combined-shared-zip-20261128-8b949cb1ff6d/intralink-0.22.0-windows-x64-8b949cb1ff6d-candidate.zip`: 7,844,388 bytes; SHA-256 `b98fdacd4e53a235de6452c4df568eb7572e1c156b2995de0a701eccb0615857`; 611 verified payloads; 320 dependencies and 589 notice files. Native notice inventory under `dist/windows-x11-combined-shared-notices-20261128-8b949cb1ff6d/`. Independent enum-assoc review open. Candidate only; no public release or physical qualification.

## 2026-11-28 - Native Linux unified BASE

Functional source `c5e26d00f8e97e12e17bfc13a8f7e86a40519552`, followed by `3c9c8c27bcc15f01c39b5de300558d5b2b86a3b1` on main. With opt-in desktop-preview,input-x11-preview, explicit `control-desktop --bound-display --choose` (or repeated --device) implements one to eight pinned CLIENT slots, independent v13 and input/3 lanes, single selected foreground owner, checked native XCB pixmap presentation and exact projected content region. Ordered native XKB/button/motion input, fresh local arm, matching binding + frame epoch + freshness, guarded Activate and Move ACK, release before owner change; loss of release ACK cancels all input workers. Fixed 960x540 native window; one genuine identity-transform X11 output, no global input/grab, no fallback. Existing modes retained; no dependency/wire change. See UNIFIED-CONTROL.md and `benchmarks/kvm-x11-unified-base-20261128.txt`.

PID 21656: 102 Windows app tests, 22 CLI, explicit native multi-client fixture and desktop-only strict Clippy passed. Linux-target adapter strict lint passed. Initial X11 CI 46150755334 passed adapter, actual isolated XTEST and pixmap fixture, CPU-only app and input/3 QUIC sink; failed combined app because sample_recent was Windows-gated and Linux CLI boolean lint. Corrected in 3c9c8c2, PID 25172 strict Windows lint/fmt and freshness test pass. Corrected X11 46151089996, Rust 46151090185, portable 46151194951 dispatched; combined BASE native fixture and final package still unqualified at observation. Previous exact 8b949cb Rust/portable/X11 all SUCCESS (Unix vault regression now passes); prior CLIENT and portable archives independently verified. Local Windows c5e26d0 build/package passed PID 2584, 611 verified payloads; exact executable/archive hashes in benchmark. Preserve candidates; do not call initial-source artifact latest corrected source.

Next: check corrected native X11 combined BASE fixture and all exact-source CI, correct failures before promotion, verify package hashes. Then native Linux spatial layout/physical edge integration, Android permission-aware workflow and terminal-free setup. Real authorized physical handoff, mixed monitors/Wayland, latency and sustained changed-frame FPS, independent notice review and release signing remain open. Android Preview.15 unchanged, no new public release.

### Final follow-up: Linux-only fixture lint

Corrected X11 run 46151089996 finished FAILURE in the combined step only: strict Clippy flagged await_holding_lock at control_x11_tests.rs:338 despite explicit drop(h). All prior steps (adapter lint/tests, actual XTEST/pixmap, CPU-only host/workspace and pinned input/3 native sink) passed. The first test-only edit 9e94dad broadened the scope unintentionally; c6c1614a8a46655a626c984b660e5fa36840caa9 restores every original fixture branch and confines only the release/activation history assertion to its own lexical scope. Compared the final test file against 3c9c8c2: only braces/indentation and removal of explicit drop(h) in that assertion differ. fmt and diff check passed. No functional source change since 3c9c8c2. Exact latest test-corrected X11 run 46151382297 dispatched; intermediate run 46151359793 is superseded and must not qualify final code. Full combined Linux BASE test/build/package remains pending. Previous portable 46151194951 tests/builds the same functional code before the Linux-only fixture correction; do not label its archive as a later commit. Continue by inspecting 46151382297 and correcting any remaining qualification failures before promotion.

## 2026-11-28 - Native Linux reviewed spatial layout

Functional source `bd0c73d86ef54c9d26d2081f5ba37943e4e162e2` pushed to main. The X11 combined multi-CLIENT BASE now offers LAYOUT and MAP/CARDS in the SAFE overview, reusing the same identity-bound topology store and portal preference as Windows. Native ordered drag/drop, fixed BASE, authenticated read-only geometry, edge snapping, invalid drop preservation and connected/displayable SAVE. Draft/review invalidation compares full current RandR observation and exact binding set including fresh nonces. Saved preference is not authority; map selection opens a viewer only. No Linux physical capture or portal effect yet; CUE PREF is stored only. See UNIFIED-CONTROL.md and MULTI-CLIENT-CONTROL.md.

PID 20604 exit 0: 102 Windows app + 22 CLI tests, two explicit native fixtures (multi-client and authenticated geometry), strict portable Clippy. PID 26860 exit 0: desktop-only/no-default Clippy. PID 6648 exit 0: optimized Windows bd0c73d EXE and ZIP, 611 verified payloads. Prior c5e26d0 portable CI 46150917271 SUCCESS; recovered/verified both archives. Exact artifacts/hashes in benchmarks/kvm-x11-spatial-review-20261128.txt. Prior corrected c6c1614 X11 run 46151382297 passed adapter/XTEST/CPU-only/input/3 steps; combined step still in progress. New bd0c73d X11 46152057462 in progress; Rust 46152056358 initiated. Linux-specific editor tests/native fixture not qualified yet. No physical injection or desktop capture in Windows fixtures. Android unchanged; no new public release.

Next: inspect exact corrected BASE and spatial CI results/logs, fix all failures and verify archives. Only then integrate native Linux physical edge ownership using the reviewed topology. Preserve existing Windows/legacy modes, all candidates, local consent and release ACK barriers. Android permission-aware control, terminal-free setup, multiple local outputs/Wayland, actual physical hardware latency/FPS, independent notices and signing remain pending.

## 2026-11-28 - Native Linux foreground physical-edge KVM

Functional commits `26412b85d4ea5186d723d358042320e1b3396936` (X11 atomic store dependency fix) and `2c9a0cc0a0346b1f91b7d05608e52e083d897692` (physical preview) pushed to main. Reviewed SAFE KVM button now opens exact managed single-root fullscreen source with explicit local ARM EDGES. Shared EdgeDetector/VirtualPointer, ordered core X11 pointer displacement, checked neutral recenter/return within owned surface; no forced focus/global hook/grab/raw-motion claim. Deactivate/Activate/first Move ACK barriers, no held/wheel crossing or remainder replay; stop drops source before final release, uncertainty cancels all workers. Parent stays open, video background, visual gates SAFE. Shared local 220ms entry cue respects FULL/REDUCED/OFF; no native Linux CLIENT overlay. See UNIFIED-CONTROL.md and benchmarks/kvm-x11-physical-20261128.txt.

Prior corrected BASE X11 46151382297 SUCCESS, portable 46151194951 and Rust 46151090185 SUCCESS; exact X11 and portable archives verified and preserved (PID 5136). Spatial bd0c73d CI 46152057462 failed unresolved tempfile; corrected 26412b8 CI 46152964327 passed adapter/XTEST/CPU-only/input/3 native sink; combined step pending at observation. Latest physical X11 46153578721 passed strict adapter lint/tests and actual isolated Xvfb source/sink including physical geometry/scoped neutral warp/focus guard; combined app/fixture still pending. New Rust 46153578103 queued. Windows 102 app/22 CLI, strict portable and native Linux-target adapter Clippy passed. Windows optimized build PID 16704 started; exact result separately recorded. No physical hardware qualification, no public promotion. No new package or wire change.

Next: inspect exact CI and repair failures before adding features, verify archives; then native Linux CLIENT arrival/release cue and real permissioned desktop-wide/physical acceptance, Android permission-aware integration, terminal-free setup. Multiple local outputs, Wayland, measured latency/FPS, independent license notice and signing gates remain open. Preserve Windows/Android candidates and current security boundaries.

### Windows x64 local candidate, exact physical source 2c9a0cc0a0346b1f91b7d05608e52e083d897692
- PID 16704 exit 0 (102.73s); optimized build, version and control-desktop help checked. `dist/windows-x11-physical-shared-local-20261128-2c9a0cc0a034/intralink.exe`: 16,764,928 bytes; SHA-256 `59e05ae26ed1304650f09b55d4db3a0773be2ce3ac47da4c93066a0f0acf6d46`.
- `dist/windows-x11-physical-shared-zip-20261128-2c9a0cc0a034/intralink-0.22.0-windows-x64-2c9a0cc0a034-candidate.zip`: 7,849,320 bytes; SHA-256 `fe3398db6eb009696bd3d7a91fae58952506269dc4d9627938e915a08562228c`; 611 verified payloads, 320 dependencies, 589 notices. Candidate contains Windows shared refactor, not Linux-only physical surface. Independent enum-assoc review remains open.
- Final observed X11 physical CI 46153578721: strict adapter, actual native isolated Xvfb source/sink including checked neutral warp, CPU-only host/workspace, pinned input/3 native sink all passed; combined app/fixtures/build/package still in progress. Spatial correction CI 46152964327 combined step also still in progress. No physical hardware qualification or public promotion.

## 2026-11-28 - Native Linux CLIENT transition cues

Functional source `9f4aa743101a7b7c4c3887dd93994b6fa37b295d`; physical test correction `2901b4c0c97b4fcf5d2a802b27dbcff137e1482d`. The Linux bound CLIENT/standalone host now offers locally selected optional `--entry-portal full|reduced|off`, OFF default; shared core accepted-event gate (Windows policy retained), SHAPE 1.1 input-empty clipped ring, transparent center, 220ms arrival expansion/release contraction, stop-window/frame exclusion, separate visual connection/latest-only atomic mailbox/350ms UI lease. No underlying capture, warp, focus request, new authority, dependency package or wire change. Optional visual failure does not fail native input acceptance. Not an alpha-blended distortion of third-party desktop pixels. See INPUT-SHARING.md, UNIFIED-CLIENT.md and benchmarks/kvm-x11-client-cues-20261128.txt.

Prior spatial 26412b8 X11 46152964327 SUCCESS, exact candidate verified PID 21804. Physical 2c9a0cc CI 46153578721 native two-CLIENT transition sequence reached release/activation checks but failed extreme-coordinate assertion; canonical entry is inset one logical pixel. Corrected fixture checks exact first Move from reviewed topology.cross, no runtime change. Corrected run 46154076251 combined step in progress at observation. New 9f4aa74 X11 46154560679 strict adapter and native Xvfb step SUCCESS; CPU-only and combined/package pending. Rust 46154559672 and portable 46154563220 initiated. Local strict Clippy, core 144/app 102/CLI 22 passed. Optimized Windows exact revision PID 25292 exit 0; 611 verified payloads, archive paths/hashes in benchmark. Preserve prior candidates and notices. No actual physical hardware qualification or public release; Android unchanged.

Next: qualify exact corrected physical and full latest X11 CI and verify archives before any promotion. Then continue permission-aware desktop-wide KVM and Android, terminal-free setup. Actual hardware/WM, multi-output/Wayland, latency/FPS, independent notice/signing gates remain open.

### Final physical candidate qualification

Corrected 2901b4c X11 CI 46154076251 finished SUCCESS. Native fixture logs explicitly contain NATIVE_X11_PHYSICAL_EDGE_PASS (BASE/right CLIENT/BASE/left CLIENT, confirmed ownership, native Xvfb only) and NATIVE_X11_SPATIAL_REVIEW_PASS. Exact archive recovered and independently verified PID 26516 exit 0 (7.11s): dist/x11-physical-corrected-ci-46154076251/intralink-0.22.0-linux-x64-x11-input-2901b4c0c97b-candidate.tar.gz; 8366271 bytes; SHA256 862821ae3952156df73ffe7360315b7f579d101caf05808920e4839a53a6707f; 693 verified payloads; binary 19874616 bytes SHA256 c8880ef64bd6b5f085f64b680d99350aa43c8ef237fb3414a3dc61773ff4e5eb. This qualifies the foreground physical source in isolated CI, not actual physical hardware or latest 9f4aa74 CLIENT cue package. Latest X11 46154560679 still in progress. Preserve both source checkpoints and verify latest exact archive before promotion.


## 2026-11-28 - Two real Windows endpoints and explicit online combined preview

Functional transport dde0db47441da29adea08ecc0c7eadccbacc0cfd; Windows combined app 12edeec9c0a20ff7fbcf00af61fcd7699fc24a4e. Both pushed main. Prior 9f4aa74 Rust 46154559672/X11 46154560679/portable 46154563220 SUCCESS; exact Windows package verified on both computers. New Rust 46165571908, portable 46165572058, X11 46165574690 and standalone paired fixture 46164816547 started; inspect exact results, do not assume success. Local transport 74 unit + 12 integration passed (PID 20592); app strict Clippy and 22 existing CLI + 1 new online CLI passed (PID 25396). New full app binary tests PID 23960: passed; see final output.

Actual two-device direct private UDP test timed out on both distinct subnets (ICMP also timed out); no firewall or router edits. Actual relay-only fixture PASSED on both Windows devices: 60 changed generated Full HD frames / 124416000 exact pixels / 45276 payload bytes / 25 ordered memory input records; ACK 12 samples p50 85.764ms p95/p99 99.897ms. Ephemeral public IDs only; no real desktop transfer/injection or saved pairing created. WGC owned-window changed FPS local BASE 37.92 CPU/51.34 GPU-scale, CLIENT 29.22/30.13. Different samples, not sustained 60FPS or end-to-end latency. See benchmarks/two-windows-lan-online-20261128.txt. All fixture sessions ended.

Online mode requires explicit HTTPS relay, one shared registration per identity, v13/input/3 and independent scopes, no direct sockets/address lookup/fallback, bounded routing with pinned peer. Windows combined preview --online-relay with --bound-display; one selected CLIENT only. Existing direct LAN preserved. Same locally approved screen/input dashboard and SAFE viewer; relay metadata disclosure; no persisted or unattended authority. See docs/ONLINE-REMOTE-PREVIEW.md. Remote tool command shell is noninteractive; complete actual screen + native input acceptance requires owner locally unlock and approve both endpoints. Do not bypass this boundary. Next verify new candidate and deploy exact same build to both, pair via signed workflow with fresh test vault if needed, test direct on same reachable LAN and real online desktop + ordered input/release; then sustained capture FPS/latency and previous KVM/Android/Wayland/GUI/signing gates. No public promotion.

## 2026-11-28 - Two-device independent online lifecycle and owner acceptance

Functional dcfec07d4b7b8dac52c095cee90ec6d5947b276d fixes pending local scope cancellation waking dispatch while waiting for a peer, no attempt consumed, and adds explicit screen-first/input-drop network fixtures. Both passed over actual relay between the two Windows devices (each 60 Full HD generated frames, 124416000 exact pixels, 45276 payload bytes). Screen-first input activation/move/release after video FIN, 19 records; input-drop exact two owned memory releases after drop without End, 15 records, complete video. Initial 12 ACK samples respectively p50/p95/p99 97.286/119.370/119.370ms and 98.488/118.869/118.869ms. Not native input or desktop presentation qualification. All test processes ended. 75 transport unit + 12 integration and strict Clippy passed.

868bdefd42a6bce5d65c9ab8313f9cb566aac490 packages the optional local PowerShell owner acceptance menu and online documentation. Hash checked before each operation, separate OwnerAcceptance test vault, local terminal and genuine local signed pairing/approval. Syntax and source hash verified on both. Python verifier 4/4. No OS/security settings changed, no saved real peer grants created. Full continuation: docs/NEXT-MODEL-PROMPT-TWO-WINDOWS.md. Benchmarks/two-windows-lan-online-20261128.txt contains exact prior and new artifact/fixture evidence.


### Final Windows candidate for the owner-operated acceptance cycle

Local optimized build of exact 868bdefd42a6bce5d65c9ab8313f9cb566aac490 PID 13632 completed exit 0 (276.78s). Version 0.22.0 and both online/bound CLI help checked. EXE: dist/windows-online-owner-local-20261128-868bdefd42a6/intralink.exe, 16992768 bytes, SHA256 4ef11f15d197cc0810f7fa3c621e5c35dd1ae4c5542c6c3709a4a8a27f476bc2. ZIP: dist/windows-online-owner-zip-20261128-868bdefd42a6/intralink-0.22.0-windows-x64-868bdefd42a6-candidate.zip, 7932216 bytes, SHA256 84d138797579844dd936e6260ea51c20b00b7488b73141b4c9d924eea95bcd1f, independently rechecked; 613 verified payloads, 614 total archive entries, 320 dependency packages, 589 notice files; menu and online documentation included. Unsigned development candidate, enum-assoc review remains. Exact 12edeec portable 46165572058 and X11 46165574690 both SUCCESS at final observation; Rust 46165571908 in progress. Latest 868bdef portable 46166189555 and X11 46166192133 in progress, Rust 46166187048 queued; dcfec07 fixture 46165924358 in progress/Rust 46165923706 queued. Do not equate earlier packages or initiated CI with final qualification.

The CLIENT has the same menu source at exact 868bdef (syntax/hash verified) and the prior verified 9f4aa74 Windows product; the newest product binary was built and packaged locally on BASE only in this cycle. Retrieve the identical exact 868bdef CI Windows archive on both machines after successful package validation. Do not report new product deployment to CLIENT or actual desktop control yet. Both real-network lifecycle fixtures ended successfully on both machines. Positive direct LAN and real owner-approved desktop capture/native input are still pending. See NEXT-MODEL-PROMPT-TWO-WINDOWS.md for full continuation.

## 2026-11-28 - Three real endpoints, direct LAN and bounded cadence

Functional revision bf958625b9cecd7751d0e36cd66d1149d28363b6 pushed to main. Both Windows devices independently verified and extracted the identical 868bdef CI Windows package (46166189555); Linux Mint 22.3 x86_64 independently verified and extracted the exact 868bdef X11 CI candidate (46166192133). All three version checks pass. Preserve existing profiles; no system-wide install or release promotion.

Native Linux locked Release of exact dcfec07 paired fixture completed. Windows BASE to Linux CLIENT direct LAN normal, screen-first and input-drop passed on both physical machines; reverse Linux BASE to Windows CLIENT explicit relay-only normal passed. Each session 60 changed generated 1080p frames, 124416000 exact checked pixels and 45276 payload bytes. Ordered memory input counts 25/18/15/25. Initial 12 ACK samples p50/p95 ms 20.483/33.858, 34.844/181.086, 14.245/37.346, 81.081/98.074. Screen-first retained input, input-drop retained video and yielded two owned memory releases. All processes exited zero; no OS injection, no screen capture, no actual spatial hardware control. Previous two Windows relay fixtures passed; Windows-to-Windows direct across separate subnets remains blocked. No firewall/router/security changes. Linux physical XRandR monitors=0; real owner-approved display requires genuine supported active output. Remote command shell cannot provide local interactive consent; do not bypass.

New desktop-media-check --seconds 1..30 (exclusive with explicit --samples) records changed submissions per complete second including zero, worst second, repeats, no-update counts and max stage duration; old sample mode preserved. PID 18712 exit 0: fmt, strict portable WGC Clippy, 103 app tests (16 ignored) + 24 CLI tests, locked Release. Native BASE 20-second CPU scale 751 changed/798 native, 37.52 changed FPS, worst second 29; GPU scale 1068 changed/1102 native, 53.37 changed FPS, worst second 51, 7 no-updates and 34 repeats. Actual exit 0. Both Windows prior 180-sample owned-window runs passed; BASE 49.69/53.09 and CLIENT 29.76/30.09 changed FPS CPU/GPU scale. Native dimensions differ; GPU scale is optional and WGC capture is itself GPU-backed. These are local generated-window submissions, not physical screen presentation, latency or sustained remote certification. No production capture/scheduler/wire changes.

Exact new local Windows candidate verified: 16997888-byte EXE SHA256 a1f0aff4f4835769c323ddb441c8ce4f38c669f347e82e673bc32c5ca1ab78a3; 7933939-byte ZIP SHA256 13faed304fc0cc0dedab37bc5e928e5c21b58bfaf6a839e64466aad1dc4ad091; 613 payloads, 320 dependencies, enum-assoc review open. Exact paths, per-second series, fixture and package evidence in benchmarks/three-device-lan-relay-20261128.txt. CI dcfec07 Rust and paired fixture SUCCESS. New Rust 46168037908 and portable 46168059032 started at bf958625; verify final status and exact archive before deploying latest diagnostic to CLIENT. No new dependency, permission, public release or Android build.

Next priority: owner-operated acceptance with the already verified identical Windows candidates, genuine signed pairing, locally approved separate capabilities and emergency stop; qualify Windows-Linux native LAN when Linux has a supported active output. Verify physical cursor, ordered ownership, separate lane stops, stale bindings, actual keyboard/mouse and spatial edge transitions with explicit owner confirmation. Do not automate real consent. Repeat 20-30s exact-source measurements on both Windows, compare source update cadence, native readback and per-stage tails, then controlled repeated remote sessions and longer bounded soak. Keep CPU fallback, preserve quality; do not enable experimental pipelining/staged readback/native AVC without evidence. No 1080p60 claim until sustained physical acceptance. See the updated continuation prompts.


## 2026-11-28 - Explicit native X11 online control and cross-device cadence

Functional d4e52283a2d7bbda322be573242697608c3b5492 on main. Linux X11 BASE and CLIENT now implement the same explicit single-peer HTTPS relay mode and bound v13 screen/input/3 negotiation as Windows. Separate local approval, cancellation and endpoint ownership; no direct fallback, global hook, hidden permission or saved unattended grant. CLIENT checks still-approved lanes after registration and keeps the shared endpoint alive for the sibling. BASE requires one explicit peer in online mode and starts SAFE. Existing direct LAN, multi-peer spatial mode and CPU alternatives preserved. Added isolated Xvfb routed shared-endpoint native screen/input tests and Linux online CLI coverage. No dependency or wire change.

Windows exact-source strict lint and 127 tests passed (16 ignored by default), five separately selected safe generated-window native tests passed, optimized local Windows build/packaging passed. Linux exact-source all-target check passed; strict lint and fmt with project-pinned Rust 1.96 passed. Linux native release suite and dedicated Xvfb routed lifecycle suite launched on actual ProLiant in isolated extracted test sysroot, PID 95090; inspect final exit before claiming completion. Linux Rust 1.99 Clippy reports 12 pre-existing chunks_exact_to_as_chunks lints; no suppressions added. Physical XRandR remains zero; no physical display or owner-approved actual control proven. X11 CI 46168883731 passed adapter, disposable XTEST, CPU-only workspace/host and pinned actual native input sink; combined stage in progress at checkpoint. Rust 46168883795 and portable 46168886816 in progress. Exact CI IDs and build hashes in benchmarks/x11-online-three-device-20261128.txt.

Prior exact bf958625 portable/Rust CI succeeded. Identical bf958625 Windows CI candidate verified and extracted on both Windows devices; independent 20s CLIENT owned-window CPU-scale/GPU-scale run passed: 29.95/30.01 changed FPS; 600/601 changed frames, worst second 29 each. Read-only CIM reports CLIENT 4K at 30Hz and BASE 4K at 120Hz; consistent with the source cadence cap, not proof of sole causation. No hardware, driver, display mode or firewall settings changed. Recommend owner select supported 60Hz or higher, then repeat identical diagnostic. Prior BASE local-build measurements are not same-binary CI results. No sustained remote 1080p60 claim.

Next: inspect exact final Linux and CI outcomes, distribute exact matching platform candidates after verification. Owner-operated signed pairing and local approval remain mandatory for physical Windows/Linux desktop, keyboard and mouse; Linux requires supported active display. Validate both independent stop orders, emergency stop, disconnect release, stale binding, spatial edges and multiple monitors with owner. Then repeat 20-30s remote cadence/latency, longer bounded soak, Android and official Wayland permissions, signing and independent notice review. Never promote unsigned candidates or claim complete readiness before these gates.

## 2026-11-28 - Shared online multi-CLIENT workspace

Functional b1fa830106f37c2c2b58ce7276e38ddd0d8b1d27 enables Windows and X11 BASE repeated --device or graphical --choose with one explicit HTTPS relay and bound v13/input/3, up to eight distinct paired CLIENTs. Complete local peer/route review, shared outbound registration, independent per-peer lane/decoder/binding, safe owner release and existing background viewer priority. No direct fallback, new wire, permissions or dependencies. Online card selection only: physical spatial phase explicitly blocked by both topology guards; existing LAN KVM preserved. Updated optional PowerShell acceptance menu supports unique local CLIENT aliases, graphical selection and 20s local WGC diagnostic; still interactive and hash checked.

Prior d4e5228 native Linux suite 109 tests + two explicit Xvfb CLIENT tests passed (PID 95090 exit 0), Rust/portable/X11 CIs 46168883795/46168886816/46168883731 SUCCESS. Independently verified and extracted prior identical Windows CI packages on both machines and exact X11 CI package on ProLiant. New b1fa830 Windows 128 automated tests (16 ignored), strict Clippy/fmt, five explicit safe native fixtures, optimized build and package passed. Linux pinned Rust 1.96 strict Clippy, 109 Release tests (10 ignored), five explicit native Xvfb combined tests (CLIENT direct/routed, BASE ordered owner/binding, physical edges, spatial review) passed. Xvfb is not physical acceptance. Exact new CI Rust 46170150132, paired fixture 46170150694, X11 46170153740, portable 46170156616 pending at last observation.

Three actual endpoints exercised the opt-in generated multi-peer relay diagnostic. Initial run failed with Windows CLIENT input idle expiry, BASE connection loss and Linux cancellation. Identified a fixture synchronization risk: waiting for both handshakes before sending heartbeat and synchronous pixel verification in the same task. Corrected BASE fixture only: independent video tasks, per-peer connect/heartbeat while waiting on readiness and acknowledged release, unchanged 500ms interactive ACK and host idle bounds. Retest passed all three processes: 120 changed 1920x1080 frames, 248832000 exact pixels, 90552 media bytes, 21+17 ordered memory input records, one BASE relay registration, distinct fresh fixture binding per peer, first End acknowledged before second activation, sibling ACK after End. BASE active elapsed 8.795s. This is real network, generated media/memory input, not native physical or sustained FPS evidence. Both CLIENTs used the original b1fa830 diagnostic (unchanged client logic); BASE used corrected fixture. No firewall, driver, OS settings, real vault or consent changes. See benchmarks/online-cohort-three-device-20261128.txt for exact source, failures and hashes.

Next: verify exact final CI candidates and qualify actual local owner-operated physical Windows/Linux screen and input, use active supported RandR output, repeat the real network cohort test under controlled load and compare sustained presentation/ACK latency. Physical online spatial handoff, 1080p60, terminal-free GUI, Android system input/online, Wayland, signing and independent notices remain separate gates. Do not claim eight-device runtime or production readiness from a configured limit. Preserve all earlier candidates.

Final local owner-menu candidate at exact package revision 9a522b539aa9dd80de45dd0fe021665ccf2430e9: PID 17828 exit 0. Locked Release 0.41s; git comparison confirmed all production application/library inputs unchanged from b1fa830. Executable SHA256 d568af42f5b53a463731fff91dbfdc396e3e91c39a3f6d80ebbe391298e94afd (17014784 bytes). Archive dist/windows-online-cohort-menu-zip-20261128-9a522b539aa9/intralink-0.22.0-windows-x64-9a522b539aa9-candidate.zip, SHA256 575e25db0d0c884be55af3ef7be320f823006a36a94a0b2eb3acd5b3f76c9c61 (7943484 bytes), 613 verified payloads, 320 dependency packages; updated menu included. Unsigned development candidate, not a public release. Corrected diagnostic CI 46170880775 launched. Prior CI remains separately tracked.

## 2026-11-28 — Explicit Tailscale / Headscale transport

Functional commit 9f8b4c47d4460ac2f6dd91ef1f3ef9b639598284. Windows and X11 BASE/CLIENT support explicit --tailnet with existing bound v13/input/3 shared-endpoint lifecycle and up to eight reviewed peers. Local Tailscale status is bounded and checked (Running, native TUN, self IPv4, visible peer literal address); exact overlay socket, no public bind/discovery/relay fallback; signed pairing and separate local approval remain mandatory. No automatic VPN enrollment or replacement of existing LAN/relay routes. Docs HEADSCALE.md, policy generator and menu options 9/10. No new crate or wire revision; Cargo.lock unchanged. Physical online spatial handoff remains blocked deliberately.

Windows 145 core + 88 transport + 131 application tests, strict Clippy, five separately selected generated-window native tests passed. Linux pinned strict all-target Clippy and Release paired fixture passed. Full optimized Windows and Linux app release outcomes and new CIs remain pending at this checkpoint; do not claim a verified package before checking exact-source completion and fresh inventory. Prior b1fa830 four CIs and corrected 9a522b5 fixture CI passed.

Actual isolated Headscale 0.29.8 and Tailscale 1.104.7 lab on ProLiant: native TUN, three ephemeral nodes, private TLS CA, restricted policy visibility, all three generated-media QUIC scenarios passed (normal, screen-first, input-drop). 180 full-HD changed frames, 373248000 exact pixels, 61 ordered memory input records, two owned releases on disconnect. PID 117661 exit 0. Not three geographically separate machines, native capture/input, WAN performance or sustained 1080p60. No host VPN/configuration installed or changed; public Headscale service not deployed. Exact evidence, checksum and local lab path in benchmarks/headscale-tailnet-20261128.txt.

Next: finish exact-source build/CI gates and verify artifacts. Choose an owner-controlled public HTTPS Headscale origin and provision with verified certificates and least privilege; enroll actual endpoints locally and use separately reviewed signed tailnet pairing. Validate real physical display/input/stop orders and WAN route (direct/DERP) with owner. Preserve existing security and test limits, then spatial handoff, sustained FPS/latency, GUI, Android/Wayland and signed releases. Do not reconfigure host network or authenticate on owner's behalf without authorization.

## 2026-11-28 - Private DERP deployment and two-CLIENT Tailnet qualification

44e3531850aa71b4e8ad848724d44509f42ce569 adds per-lane cancellable Tailnet revalidation (exact socket, current visible nonexpired peer), cached path classification, multi-peer fixture with per-peer literal route, offline Headscale 0.29.8 dedicated server generator and isolated direct/DERP integration runner. No dependency or wire change. Generator creates a new config, deny-all policy, hardened systemd unit and pinned version metadata; native configtest both ACME/files and relocated unit verification passed. No production credentials, DNS/TLS issuance, service install or public origin created. See HEADSCALE.md.

Actual lab: DIRECT and forced private DERP each passed three paired lifecycle scenarios plus two simultaneous CLIENTs. Real native TUN, Headscale policy allowed authorized UDP and denied excluded node, explicit ping paths for both peers, one shared BASE endpoint with separate QUIC connections, release before second ownership, sibling ACK after End. 600 generated Full HD frames, 1244160000 exact pixels, 180 memory input records, no final failures. Not physical remote input/capture, WAN latency, eight-device scaling or sustained 1080p60. Both lab sessions cleaned and host networking unchanged. Exact evidence: benchmarks/headscale-private-derp-20261128.txt.

Prior 9f8b4c4 Windows and Linux Release app gates passed (Linux 112 tests); exact prior CI Windows package independently verified/extracted on both Windows machines. Current 44e3531 Windows 134 tests, strict Clippy, optimized build, fresh notices and verified package 616 payloads passed. Linux strict pinned Clippy and exact Release network fixture passed. Current native Linux full suite and exact new CI still to verify. New Windows local package is unsigned; do not promote. Exact CI IDs and hashes in benchmark.

Next priority: choose actual owner-controlled public HTTPS Headscale server and hostname, deploy dedicated instance after verifying DNS/TLS and service privileges, enroll actual devices using their own local Tailscale clients, then signed IntraLink pairing and local screen/input consent. Test direct/DERP across real networks and physical KVM, compare sustained cadence and latency. Transparent spatial Tailnet handoff, fully graphical setup, Android/Wayland and signing/notice review remain separate gates. No actual host network or VPN change without owner approval.

## 2026-11-28 - Explicit Tailnet spatial KVM preview

Functional 0889d27891ec2e3df519e88a70328f96252b5e11 introduces --tailnet-edges for 2-8 selected peers, only with --tailnet --bound-display. Default online card selection and Iroh relay unchanged; actual local topology review, visible ARM and independent pinned capability grants required. Existing successful input ACK samples (<=200ms, <=1.5s old) gate preview opening, fresh ARM and first BASE crossing. No additional network probes; 500ms existing event deadline, ownership release-before-activate, stale gesture, binding and UI lease guards unchanged. If admission fails before activation stay SAFE/re-arm. This is a preview, not production physical WAN certification.

Windows 137 app/CLI tests (16 ignored), strict Clippy and 5 selected native generated-window regression tests passed. Exact optimized local Windows candidate built and independently verified: 616 files, 320 dependencies, unsigned. Linux pinned strict Clippy and exact Release network fixture passed. Current full Linux Release and Xvfb native suite PID 126917 still running at checkpoint; prior 44e3531 X11 CI candidate verified on ProLiant. Exact new CI and artifact hashes in benchmarks/tailnet-spatial-preview-20261128.txt.

Actual Headscale/Tailscale isolated direct and forced private DERP lab both passed all five scenarios, including new logical spatial cohort: exact left/right entry coordinates, relative cursor and return to BASE, acknowledged release before next owner, independent sibling ACK and correct binding. Total 840 generated Full HD frames, 1741824000 exact pixels, 206 ordered memory input records. Actual network tunnel and generated geometry, not physical screen/input, WAN latency or sustained 1080p60. Host network unchanged and lab processes cleaned. No real Headscale public server or actual VPN enrollment.

Next: inspect current Linux native and CI final results, qualify local actual owner-operated Windows/Linux physical KVM (Linux requires active supported RandR output), choose public trusted owner-controlled Headscale HTTPS origin and enroll endpoints. Then physical direct/DERP WAN qualification, sustained video, terminal-free GUI including explicit preview, Android/Wayland and signed production releases. Preserve CPU path and all existing local grants, fail-closed ownership, docs and test boundaries.

## 2026-11-28 - Native direct peer rendezvous

Functional 590061d8395fe13fcb45d3e45bf10b30fc055737. Added explicit --native-peer with --online-relay HTTPS_ORIGIN and --bound-display, independent of external VPN/Tailscale. Reuse locked Rust Iroh endpoint-ID rendezvous and NAT traversal instead of importing Tailscale Go VPN. Not Headscale control-protocol compatibility; existing Tailnet option retained. Both ends admit only selected direct IP path before application streams, event-driven weak path monitoring closes on observed path loss, no deliberate fallback. Not atomic zero-relay-packet policy. No new grant, wire revision or external crate version. Separate public Iroh bootstrap needed for new discovery/renegotiation; established stable direct link need not carry media through central. Native mode card selection only. Private rendezvous generator and Windows menu option 11, docs NATIVE-PEER.md.

Real three physical endpoints confirmed all four direct QUIC lanes, two clients simultaneously, 120 generated Full HD frames, 248832000 exact pixels, 39 ordered memory records, owner barrier and sibling ACK; Windows-Windows screen-first independently passed 60 more frames and 24 records. Actual private HTTPS Iroh 1.5.0 relay tested in unprivileged isolated namespace; relay-only admission denied, both peers selected IP, actual local relay child stopped, same connection exchanged 20480 bytes and 20 ACKs afterward. No persistent VPN or host networking changes, personal capture or actual native input. Private generator relocated config TLS startup and unit verify pass.

Windows 89 transport + 138 app tests passed, final transport strict Clippy and exact three optimized fixture builds passed; Linux exact pinned strict Clippy, local relay outage test passed. Previous 0889d27 Linux 118 automated and five native Xvfb tests now confirmed. Current full native app Release and CI qualification pending as recorded. Exact hashes/results in benchmarks/native-peer-rendezvous-20261128.txt. Next public owner-controlled HTTPS Iroh origin/allowlist, actual owner-approved physical KVM and sustained FPS, native P2P spatial preview qualification, Android/Wayland and signed releases. Do not claim full production readiness or literal Tailscale source inclusion.

## 2026-11-28 - Native direct peer spatial KVM and independent admission

Functional 2e011a01f4b5536bc9fb871555f94a70842c1f26 implements explicit BASE --native-edges with --native-peer --online-relay HTTPS_ORIGIN --bound-display and 2-8 paired clients. Shared topology review, visible fresh ARM, input/3 binding, <=200ms last successful ACK / <=1.5s sample age, 500ms event budget and fail-closed release-before-activate preserved. Native direct admissions run concurrently in bounded JoinSet with local revoke/expiry independent of sibling. Native monitor closes on missed history or loss of selected IP; native controller checks direct before send and nonterminal ACK commit. Existing LAN, Tailnet, relay-only and native card selection unchanged. No new dependency/protocol, no zero-relay-byte guarantee. Windows BASE menu option12.

Exact Windows 139 app tests +90 transport tests, five selected native generated-window tests, strict Clippy and verified optimized unsigned package 618 payloads passed. Linux exact pinned strict Clippy, 120 release app tests +five isolated Xvfb regression tests passed. Actual three-device native P2P spatial generated fixture in both left/right arrangements passed, then reverse Linux->Windows input-drop passed with two owned releases and independent video. 300 changed Full HD frames, 622080000 exact pixels,41 ordered memory records,8/8 processes. No actual physical desktop capture/control or sustained WAN FPS claim. Prior native P2P CI candidate independently verified/extracted on all three machines; new exact Windows local package verified, new CIs still pending. Full evidence and hashes: benchmarks/native-peer-spatial-20261128.txt.

Next: inspect current CIs, deploy matching verified artifacts, choose owner-controlled HTTPS Iroh origin with public identity allowlist, native pairing no-IP UX, physical local acceptance and actual WAN KVM. Isolated forced path-loss/migration and repeat exact relay outage test after stricter guard, sustained 1080p60, Android/Wayland, terminal-free UX and signed production releases remain pending. Preserve all approvals, no VPN installation, no system network/display changes.

## 2026-11-28 - Native identity-only pairing

Functional 6497478847560754a76605762935a6b26b36ed31 adds a strict typed
native route with no remote host or port, v2 signed IL2I/IL2A invitations,
independent signature domain and exact v1 compatibility. Windows/X11
combined and spatial mode admit native-only outbound grants exclusively
in explicit native transport; UI selector filters incompatible grants.
The Windows owner menu now defaults to native invitation while retaining
the address mode. No fake addresses or new dependencies. Existing
directional grants, local consent, capability revocation and direct-path
guards preserved. Android LAN-only enrollment explicitly rejects v2.
Do not downgrade a vault containing a new native record.

Windows 166 tests passed, 16 ignored, three strict Clippy profiles and
script syntax passed. Linux pinned strict Clippy passed on identical
functional patch. Previous exact 2e011a0 CI candidates independently
verified and extracted on both Windows hosts and Linux; all prior CIs
passed. New Windows optimized Release and independently verified unsigned
candidate passed (618 payloads, 320 dependencies); exact archive and
binary hashes in benchmarks/native-identity-pairing-20261128.txt. Linux
Release/relay-outage results still require confirmation. Do not label
earlier candidates as v2.

Next: finish exact Release and isolated relay-outage gates, test direct
path loss/migration and renegotiation; deploy trusted owner-controlled
public Iroh rendezvous with allowlist, qualify actual locally consented
physical Windows/X11 KVM and sustained video across WAN; native Android
transport/enrollment, Wayland, terminal-free UX, license review and
release signing remain pending. No silent fallback or OS network changes.

## 2026-11-28 - Native path fencing and cancellation

Functional 9d547b02e9244111ce469e993d4e5e589c1b3a42 adds an irreversible
native admission token for the exact routed screen/input connection.
The observer invalidates it on path loss/uncertainty; host and controller
check at input delivery/ACK, capture/transmit and view/presentation
boundaries. No wire protocol or dependency changes. Follow-up closes an
in-progress input send on future cancellation even if the controller
object is retained. Local active() is false when fenced; it must never
be interpreted as acknowledged remote release.

Prior 0f561cc exact CI checks all passed and verified Windows/X11 candidates
were extracted on the three devices. Initial 9d547b0 Windows full suite
234 passed, optimized Release built; Linux pinned Release 215 passed.
The extended raw-QUIC idle close assumption failed in the isolated lab:
peer close notification is not guaranteed within five seconds. Corrected
the test to exercise the actual input/3 API and existing 500ms budget.
Real HTTPS bootstrap shutdown and possible network-change notification,
20480 raw bytes/20 ACKs, 23 input records, exact two memory-owned releases,
and fencing after actual endpoint shutdown passed (PID 181794). The
0.003ms observed next-command return after shutdown is not physical
disconnect-to-release latency. No actual WAN IP change or UDP loss tested.

Follow-up Windows strict lint, 235 tests and optimized Release passed.
Linux pinned strict lint and 216 Release tests passed. Exact Windows
candidate independently verified (618 payloads).
See benchmarks/native-path-fencing-20261128.txt for exact counts,
candidate hashes, prior failed gate and process outcomes. Android v2
remains explicitly unsupported until a real native route is integrated;
start with a distinct owner-approved native diagnostic capability before
enabling signed identity-only Android enrollment. Remaining: fresh
rendezvous registration and actual isolated path migration/loss test,
public owner-controlled Iroh origin, physical KVM/WAN and 1080p60,
Android, Wayland, terminal-free UX, legal flags and signed releases.

## 2026-11-28 - Native diagnostic and Android preview.16

Base 205a9da published, previous fencing exact Release gates passed.
Add shared native-probe/1 only (no screen or input ALPN), desktop
native-probe command and Android explicit origin + pinned peer request,
signed identity-only v2 invitation and QR UI. Preserve prior LAN and
Android screen/input boundaries. Correct root Clap stack regression
with flattened native diagnostic command group; 244 Windows tests
passed and final strict transport lint passed. Actual isolated HTTPS
Linux lab passed forbidden ALPN isolation, permitted native probe,
bootstrap outage and input fencing. ARM64/x86_64 Android native
strict Clippy/Release complete. Gradle Debug/instrumentation compiled;
check final PID 23656 before claiming APK/AAB/lint qualification.
See benchmarks/android-native-probe-preview16-20261128.txt for exact
hashes, failed gates and corrected results. New Android v2 instrumentation
has not run; no connected Android device/dedicated AVD observed.
Next: qualify exact package/permissions/notices and real Android
native diagnostic and signed pairing with an owner-approved peer;
implement native screen and app-only input adapters under separate
consent and session ownership. Then actual cross-device WAN tests,
physical KVM, 1080p60 and release signing. Do not silently enable
media, system-wide input, background sessions or alternate routing.

Preview.16 final native/Gradle/JVM gate PID 23656 exit0; candidate
validator PID 29380 exit0. Retained dist/android-native-probe-preview16-final-20261128,
exact hashes in benchmark. The existing Android Gradle plugin upgrade
advisory and unsigned release are open. No physical runtime qualification.
Feature eeccaa1ad1dfc71dde014b9cd7fd8ae28d0106b7.

## 2026-11-28 - Native screen-only Android preview.17

Consolidated the local native-workspace / Android v13 screen-only source
against base 83a865db. New default-display observation is checked before
attachment and at JNI capture boundaries, including changed-frame encoding
completion; incompatible or unavailable geometry cancels the exact approval.
No extra platform permission or input ALPN, no automatic reconnect.
Android app-canvas input remains LAN-only. The desktop viewer requires an
explicit trusted HTTPS origin and pinned peer, direct route and v13 binding.

Prior Windows pixel regression PID 29900 passed; earlier Android PID 26612
completed. The Linux qualification worktree initially failed on legacy
Capture::Frame, corrected to Capture::AdaptiveFrame with height; all six
changed Rust blobs matched Windows after the surgical sync. New strict
Linux Release gate PID 200336 exit0: 228 passed, 11 ignored. Windows PID
30280: 247 passed, 17 ignored; full, desktop-only and no-default strict
Clippy and Rustfmt passed, optimized production build still running.
Android final cached build PID 30856 exit0, both ABI strict Clippy/Release,
Gradle Debug, instrumentation, Release APK/AAB, lint and actual compiled
host JVM policy passed. Earlier redundant cold cache build PID 24404
was canceled by this cycle to avoid blocking the desktop build; no other
project processes were stopped.

Candidate validator now binds packaged native library hashes to the exact
generated or reproducibly NDK-stripped output. Two automated negative
packaging tests and a real previous Preview.16 APK rejection passed.
New CI checks the actual host lan-fixture screen regression; the feature
is not enabled in Android distribution builds. No Cargo.lock changes.

Pending: final Android archive validation, Windows optimized binary and
separate Linux production feature builds (PID 209932), archive provenance
and exact revision CI. No Android attached to BASE, ADB absent on other
two machines. No physical Android native capture or WAN certification,
public owner-controlled HTTPS Iroh origin, system input, signing, Wayland
or sustained 1080p60 proof. Do not use a prior candidate as the new one.
See benchmarks/native-screen-preview17-20261128.txt for observed gates.

Preview.17 functional fc90c52048c38ea310de54093dab879e9a1cdb43 pushed
and remote hash verified. Final Android package PID 24440 exit0,
retained dist/android-native-screen-preview17-final-20261128; both ABIs
match exact NDK-stripped build, all 10 candidate checksums independently
verified. Clean source at validation, unchanged five permissions,
unsigned Release, existing AGP advisory. Exact hashes and five hosted
workflow IDs in benchmarks/native-screen-preview17-20261128.txt.
At observation Windows optimized build PID 30280, inventory PID 26660
and Linux production builds PID 209932 still running. Do not treat the
Linux host-test executable (lan-fixture enabled) as a release candidate.
Recheck their actual exit codes, package only exact functional revision,
validate fresh hosted candidates and preserve earlier ones.

Follow-up: Windows PID 30280 completed exit 0, optimized Release binary SHA256 0add41f85bf1c0741b08152e763fce6e60074782fe9d7f8a2c923eed7e948e7d; version and native-workspace help passed. Windows notice PID 26660 exit 0: 320 dependencies, 589 notice files. Linux PID 209932 X11 production executable built, version/help passed; SHA256 9c558b12486e848c5a790239aa7c586fb0d3ed658ecfef7f396c780a6256e51c. Portable Linux build and desktop archive verification remain pending at observation.

Windows package follow-up: PID 29880 exit 0. Verified unsigned archive dist/windows-native-screen-preview17-final-20261128/intralink-0.22.0-windows-x64-b1b0d4c20268-candidate.zip, revision b1b0d4c20268fa5573d16953439cf682290fe5b6 (functional code fc90c52 unchanged), SHA256 59234647ba178a06c9bf507966b1bc488dc8d26e04548183292423a99eff9cd3, 619 archive entries, 320 dependencies; enum-assoc 1.4.2 license review remains required. Linux X11 executable passed build/version/help, portable still compiling PID 209932; Linux archives and hosted CI not yet qualified. Next: verify exact-source Linux candidates and hosted workflows, then owner-approved physical native-screen LAN/WAN and performance gates. No distribution promotion.

## 28 November 2026 - Android Preview.18 native app-only canvas

Preview.17 production Linux portable and X11 archives now validated;
all five exact-source hosted CI workflows passed and all downloaded
desktop archives and ten Android hashes verified. Preserve the prior
candidates. See benchmarks/native-screen-preview17-20261128.txt.

Preview.18 implements a distinct intralink/native-canvas/1 handshake and
60-second app-only scope, signed pinned identity, direct route admission
and explicit local Android approval; no screen/physical display binding,
system input, geometry, automatic reconnect or relay fallback. BASE
Windows/X11 focused manual pad via input native-canvas --device NAME
--online-relay HTTPS_ORIGIN, F1 activates, F12 releases, Escape closes.
Android native canvas is a separate action and retains foreground stop,
locked-vault revalidation and exclusive local session reservation. No
new permissions, dependencies, JNI symbols or Cargo.lock change.
Owner-operated Windows menu now includes native screen and canvas actions.

First targeted listener test exposed unsupported ALPN consuming a single
accept; bounded 8 attempts/120-second absolute deadline fixed it.
Windows PID 25320 exit0: targeted QUIC/Android policy, all 25 CLI tests.
Windows PID 30204: Rustfmt, three strict Clippy profiles and 250 tests
passed (17 ignored); optimized production build pending. Linux PID
216472 exit0: 231 optimized tests passed (11 ignored), strict Clippy.
Exact 16 changed app/crate blobs verified on Linux. Android PID 21708
both strict Clippy/Release ABI builds passed, Gradle/JVM/package pending.
Isolated real HTTPS relay lab PID 218626 building; inspect result, do not
assume success. Read benchmarks/native-canvas-preview18-20261128.txt.
No public release promotion; continue exact candidate qualification and
owner-approved physical Android/native LAN and WAN when available.

Preview.18 functional dc5ae4f2f990fa6efb4e49e4d7808a53059a0645
published and remote main confirmed. Android final PID 21708 exit 0
and validation PID 27916 exit 0: exact-source clean candidate,
both ABIs, Gradle/lint/JVM and all ten checksums passed, retained
dist/android-native-canvas-preview18-final-20261128. Release unsigned;
existing AGP advisory remains. Windows notice inventory PID 32412
exit 0, 320 dependencies and 589 notices. Five exact-source workflows
queued; IDs recorded in benchmarks/native-canvas-preview18-20261128.txt.
Recheck Windows optimized production build PID 30204 and Linux HTTPS
lab PID 218626; package only successful exact-source production binaries.
Linux production portable/X11 candidate qualification for Preview.18
still pending; Preview.17 candidates remain preserved and qualified.

## 28 November 2026 - Preview.19 Android local app canvas delivery

Preview.18 Windows production ZIP verified, 618 payloads. Isolated HTTPS
lab passed, including 24 exact native canvas records and 20 heartbeats
after real rendezvous process stop; no physical Android or geographic WAN.
Linux X11 executable compiled; portable build PID 224779 and X11 archive
PID 228494 pending at observation. Five Preview.18 hosted CI workflows
still running. See benchmarks/native-canvas-preview18-20261128.txt.

Preview.19 Kotlin-only: per-approval JNI target and revocable ticket,
deadline checked before and after application, stale cleanup isolated,
pure canonical state reducer, independent wheel axes, no heartbeat redraw.
Scrollable shared-style approval and expanded active canvas; local Stop
retained. Existing Rust protocol, direct fencing, vault and permission
scope unchanged. Build PID 13704 exit0 both ABI strict Clippy/Release;
final PID 30972 exit0 Gradle, instrumentation compile, lint, JVM policy
and javap method signature. New explicit canvasLifecycle=true device test
compiled but not run: no Android connected or dedicated AVD found.
Package validation and exact-source hosted Android CI still pending at
observation. See benchmarks/canvas-lifecycle-preview19-20261128.txt.
Do not promote public release or claim OS input/physical qualification.

Preview.19 functional 569702e7d6ab52d8aa22efc66acbe6725af57577 published
and remote main verified. Android candidate PID 17768 exit 0 and all
ten checksums verified: dist/android-canvas-lifecycle-preview19-final-20261128.
Both native ABI hashes match Preview.18, five permissions unchanged,
Release unsigned, existing AGP advisory. Android CI 46187646995,
Rust 46187614159 pending at observation. New lifecycle fixture compiled,
not run physically. Preview.18 Linux X11 and portable production
builds and archive verification completed (PIDs 224779, 228494, 230083).
All local desktop candidates verified; unchanged Rust/desktop source
in Preview.19. Hosted Preview.18 paired fixture and X11 passed; other
jobs and exact hosted downloads still need confirmation. Prioritize
real Android fixture/owner-approved screen and app-only canvas tests,
trusted public rendezvous, physical KVM and measured sustained video.
Do not infer physical or system-level input acceptance from host tests.

## 28 November 2026 - Preview.20 shared native app transport

Preview.18 all five exact hosted workflows and downloaded desktop
archives/Android ten checksums verified. Preview.19 Android CI passed;
hosted archive check and Rust CI pending at observation.

Preview.20 introduces NativeAppScopes, a dedicated direct-only app
router for independent read-only v13 and native canvas on the same
endpoint. Existing standalone Android workers use it. App expiration
drops only unused scopes and preserves consumed admissions, with
explicit pending admission cleanup. New QUIC tests passed both stop
orders and last-attempt sibling isolation (PID 3084 exit0, 5 tests and
Android screen pixel test). Input worker extracted, ready callback
only after actual endpoint bind, new explicit native/LAN 17-event
Android acceptance with both scroll axes, strict instrumentation
success and negative CLI argument tests. No added permissions,
dependency or wire change. Android remains one local session.
Final Windows PID 31164, Android PID 28348, Linux Release tests and
expanded real HTTPS lab PID 241941 running. See
benchmarks/native-app-preview20-20261128.txt. Do not claim combined
Android runtime, system input or physical qualification.

Final Windows strict Clippy (full, desktop-only, no-default) and 255 tests
passed, zero failures, 17 ignored, PID 31164; optimized build pending.
Preview.19 hosted Android candidate PID 22140 exit 0, all ten checksums
and exact source manifest verified at dist/preview19-exact-ci-569702e.
Linux strict Clippy passed (PID 241941); Release tests/lab pending.

Preview.20 functional 8da57e60188e5d0953b071a3f79e7380b4c14f38
published. Windows 255 tests and all strict Clippy profiles passed.
Linux exact 236 Release tests and strict Clippy passed; extended real
HTTPS lab failed on third video demand after successful shared
admission and relay-stop second frame. Test-only correction continuously
services generated capture requests while other lanes complete, without
changing production timeouts. Windows correction strict Clippy passed;
Linux retest PID 249836 running at observation. Do not count lab as
passed until actual retest completion. Android final PID 28348 exit 0
and archive validation PID 33612 exit 0, all ten checksums; retained
dist/android-native-app-preview20-final-20261128, exact clean revision
8da57e6. Both ABI, Gradle, lint, JVM and compiled JNI signatures passed.
Unsigned Release and existing AGP advisory. Exact hosted five CI IDs
in benchmarks/native-app-preview20-20261128.txt, still in progress.
Preview.19 hosted Android archive and both workflows passed.
Recheck Windows production build/example PID 31164, notice PID 29632,
Linux retest PID 249836 and complete exact desktop packaging. No Android
attached and no combined runtime, system input, WAN or public release.

Windows final qualification: PID 31164 exited 0 (623.59s), including optimized
intralink and Android input acceptance example builds. Notice inventory PID
29632 exited 0 (320 dependencies, 589 notice files). Package verification
PID 500 exited 0: 618 verified payload entries, 619 total entries; unsigned
Windows archive dist/windows-native-app-preview20-final-20261128/intralink-0.22.0-windows-x64-15a564fb3379-candidate.zip,
manifest revision 15a564fb3379c4a4c1a4a383a56af6ca81b4037e (functional revision
8da57e6 unchanged by test-only correction), binary SHA256
fd56642bb4a3eb3c19ce601a2c0c2febe2c0cd93e10de0e5e0e7ba85f768db38,
archive SHA256 609c2dd51f6927279fe723d015942c0244aa450224f84bf3a41bb12944f3b404.
License review enum-assoc 1.4.2 remains required. Linux retest PID 249836
strict Clippy passed; release compilation still running at last observation.
No physical Android, combined runtime or public release qualification.

## 28 November 2026 - Preview.21 combined native app runtime

Preview.20 isolated HTTPS retest passed, 3 exact frames, 24 canvas
records and 20 post-rendezvous-stop heartbeat ACKs, screen survives
canvas End. Windows/Linux production packages and all five exact
hosted workflows passed; hosted downloads PID 29568 pending.

Preview.21 typed combined exclusive reservation, two independent native
reviewed requests and direct admissions, one vault/endpoint, two
attached blocking JNI workers. Android combined local checkbox and
system MediaProjection consent, independent Stop buttons; screen
15s visible, canvas 60s app-only. Projection cleanup ends the service
even while the foreground canvas continues. No OS input, navigation,
new permission/dependency or wire change. Desktop native-canvas
--with-screen opens separate read-only viewer and focused pad with
one registration; owner menu option 15. Four combined host tests
PID 17012 passed. Kotlin compile and host JVM PID 23532 passed;
final Android build PID 30276, Windows full tests/build PID 30104,
Linux corrected Release tests PID 262345 pending. Strict Windows and
Linux full/input-only Clippy passed after fixing platform call issues.
No Android attached; sharedConsent=true compiled instrumentation
requires device execution. See benchmarks/shared-app-preview21-20261128.txt.
No public release; preserve previous candidates and explicit owner consent.

Preview.21 validation follow-up (functional revision 9d81261db79685f3bb6d4bee7950c223c8fd94b0):
Windows PID 30104: 260 passed, 0 failed, 17 ignored; all requested strict Clippy profiles passed. Release compilation still running at last observation.
Android PID 30276: final two-ABI strict Clippy/Release, Gradle APK/AAB, instrumentation compile, host JVM and JNI signature checks passed, exit 0 (314.11s).
Candidate validator PID 34108 passed; dist/android-shared-app-preview21-final-20261128 has exact clean revision and independently verified all 10 hashes. Release unsigned, physical_runtime_qualified=false, public_release=false; lint AndroidGradlePluginVersion advisory remains. Candidate scope summary retains prior standalone wording; combined runtime is documented here and in ANDROID.md, and scope metadata should be updated in the next validation revision.
Linux staged Rust comparison to exact functional revision passed; PID 262345 strict full and input-only checks passed; Release tests running at last observation.
Preview.20 hosted candidate download verification PID 29568 exit 0, all archives and Android ten hashes verified.
Exact Preview.21 CI run IDs: Rust 46191263835; Android 46191296449; portable 46191298848; X11 46191300992; paired fixture 46191303716. All dispatched; not yet qualified.
Physical Android, dual-window usability, WAN, sustained 1080p60, signature and legal-review gates remain open.

## 28 November 2026 - Preview.22 capture fencing and native Android fixture

Preview.21 Windows optimized Release and 260 tests, Linux 241 Release
tests all passed, strict Clippy passed. Exact Windows 618-entry package
verified at dist/windows-shared-app-preview21-final-20261128. Linux local
production build/package PID 274096 still running. Preview.21 hosted
paired fixture passed, other jobs pending. See prior benchmark.

Preview.22 production Android capture adapter checks all successful
responses including Repeat/NoUpdate/End before delivery; combined
screen finish callback (ZJJ)Z reports actual cleanup, failure cancels
the group. Correct combined scope metadata and exact instrumentation
package/runner/target verification. New sharedNative=true fixture:
explicit test device and trusted native route, disposable vault,
generated 960x540 pixels and actual app canvas over production combined
JNI; eight ordered records, exact changed marker after canvas End,
cleanup/revocation. Controller example android_shared_acceptance and
tools/verify_android_shared.py --confirm-test-device. Host oracle and
Python checks passed; Android 14 host tests passed. Check final Android
PID 25912, exact optimized controller PID 22432, prior Linux PID 274096
and CI. No Android attached, generated fixture and actual MediaProjection
not run. No system-wide input, real WAN, sustained 1080p60 or signed
production claim. See benchmarks/shared-native-preview22-20261128.txt.

Final Preview.22 functional fd1780d0d5b065edaf083836030e762617971f31
published and remote main verified. Android both ABI strict Clippy,
Release, Gradle, lint, host JVM, compiled JNI signature and packaging
passed (PIDs 25912 and 12196 exit0); candidate exact clean revision
and all 10 hashes verified at dist/android-shared-native-preview22-final-20261128.
Unsigned Release, AGP advisory; no device runtime. Host Android 14
tests passed and actual Compact fixture oracle passed, optimized BASE
acceptance example verified (PIDs 22432, 25744, 33196 exit0).
Preview.21 local Windows/X11/portable production candidates all
verified; Linux PID 274096 exit0. Preview.22 does not change desktop
production code, retain Preview.21 candidates. Preview.21 hosted
Rust, Android, X11 and paired fixture passed; portable pending.
Exact Preview.22 Rust CI 46192295859, Android CI 46192320521 pending
at observation. All paths, hashes and evidence in benchmarks.
New standalone mission: docs/CONTINUATION_PREVIEW22.md.

## 2026-11-28 - Preview.22 hosted qualification follow-up

Exact Rust 46192295859, Android 46192320521 and Preview.21 portable
46191298848 all succeeded at their expected source revisions. Nine
outer CI artifact digests verified; Android 10/10 hosted and 10/10
local checksums, portable Windows 618 and Linux 700 payload entries
verified; 13 local Python qualification tests passed. See
benchmarks/preview22-hosted-qualification-20261128.txt for hashes and
limits. Retain all earlier candidates. No runtime source change.
Three desktop machines online, but BASE ADB device and mDNS lists
empty; retry of the previously owner-authorized endpoint timed out.
No APK install, input, capture or physical qualification. Obtain the
current authorized test-device serial/IP:port; a trusted owner-provided
HTTPS rendezvous is still required for native fixture testing.
Gradle advisory, legal review, actual MediaProjection, OS input, WAN,
physical KVM, sustained 1080p60 and production signing remain open.

## 2026-11-28 - Preview.22 physical Android qualification

Supersedes the earlier ADB blocker. Exact ordinary Preview.22 debug/test
APKs installed on authorized TB373FU (API36 ARM64); hashes checked on
device. Both sharedConsent and canvasLifecycle, JNI/AVC/SPS/Surface
fixtures, and local generated hardware encoder passed. Four physical
LAN app-canvas sessions each confirmed 17 records, release and revocation.
Actual owner-approved LAN MediaProjection and Windows viewer passed:
802 changed/802 presented frames, first 159ms, total 15085ms, active
14909ms, 5579281 bytes, no withheld frame, projection/service closure.
Not native WAN, combined runtime, OS-wide control or sustained 1080p60.
Fixed bounded app-only dashboard scroll in physical screen acceptance;
added exact installed-candidate verification and regression tests
to CI. 18 Android Python tests and four-device-fixture final rerun passed.
See benchmarks/preview22-physical-qualification-20261128.txt for details,
hashes, failures and scope. Runtime source and Cargo.lock unchanged.
Retain exact candidate and do not alter its manifest or promote release.
Next: obtain owner-controlled HTTPS Iroh origin for nativeInput and
sharedNative, qualify actual combined session and both stop orders,
rotation/lock/cancel, then physical KVM/WAN and legal/signing gates.

## 2026-11-28 - Preview.23 reviewed-display lifecycle

Android versionCode 220023, Preview.23 source extends the prior native
full-display observation to all LAN screen requests and navigation.
It validates the default display, geometry, density, scale and rotation
before OS consent and before service admission; watches display events,
rechecks at virtual display creation and existing JNI capture boundaries.
Optional navigation or canvas consent is consumed at each permission
request. No Rust runtime, Cargo.lock, wire or permission change.
New screenLifecycle=true fixture uses actual device geometry and checks
local registry mismatch, cancellation before claim, stale isolation,
navigation attachment and cleanup ownership; no projection or network.
Compiled Kotlin host policy and all 31 Python tests, cargo fmt passed.
At this checkpoint full Android Debug/test build PID 23736 was still
running; inspect exact outcome and validate both APKs before installing
on the authorized tablet. No physical Preview.23 pass or new signed
candidate claimed. Preserve Preview.22 artifacts and physical evidence.
See benchmarks/android-display-lifecycle-preview23-20261128.txt.
Next: finish exact-source build, local fixture and real owner-approved
screen/rotation/lock tests, then native shared runtime with an explicitly
owner-trusted HTTPS rendezvous, sustained media and OS-input policy.

## 2026-11-28 - Preview.24 one-shot OS consent return

Preview.23 exact ordinary Debug/test pair installed and physically
passed five local fixture groups, including new screenLifecycle. See
benchmarks/android-display-lifecycle-preview23-20261128.txt.
Preview.24 changes the Activity to a process-unique bounded request code
per OS screen permission attempt. A pure Kotlin gate rejects stale,
unrelated, duplicate, expired and non-monotonic results and never wraps
the 16-bit code range. Expiration remains enforced before service handoff;
the previous geometry, checkbox, foreground and JNI safeguards remain.
No new permission, wire, Rust source or dependency. Preview.24 Debug/test,
both Release native ABIs (unchanged Rust), lint and compiled host JVM passed
PID 32040; final host policy and 33 Python tests/fmt PID 23396 passed.
Owner-assisted denial-only tool checks optional scope reset and idle
projection, never sends the temporary CLIENT identity to the BASE.
Previous Preview.23 denial attempt aborted safely; do not claim denial
accepted. Inspect exact new candidate and tablet tests before promoting.
Existing Gradle advisory, production signing/legal review, physical
rotation/lock, native combined session and trusted rendezvous remain.

## 2026-11-28 - Preview.24 exact physical candidate confirmed

Functional revision 0819068e9d4d01f9b00e992d7c8b364da553c497.
Local candidate dist/android-consent-fence-preview24-final-20261128
full Debug/test/unsigned Release APK/AAB and all ten hashes verified,
unchanged native ABIs and matching notice graphs. Installed exact pair
on authorized TB373FU API36 ARM64. All five physical local fixtures,
17-record LAN app input (max ACK 30634us) and owner-approved actual
LAN MediaProjection passed. 783 changed/presented frames, first 791ms,
total 15412ms, active 14597ms, 5453670 encoded bytes, clean closure.
See benchmarks/android-consent-fence-preview24-20261128.txt.
Previous Preview.23 denial-only attempt did not pass; actual denial,
rotation/lock and independent real stop tests remain open. Native combined
physical/WAN requires an explicitly owner-trusted HTTPS rendezvous.
No OS-wide input or 1080p60 certification, no signing or public release.
Exact prior Rust CI 46196991587 succeeded; current 46197905026 and
Android candidate 46198053597 in progress at observation. Preserve
candidate and previous artifacts; do not rewrite candidate metadata.

## 2026-11-28 - Preview.25 guided connection UX

Android versionCode 220025. Secure signed pairing is primary, BASE/CLIENT
menus provide role-specific steps, public canonical BASE QR/copy and
typed selected-image import. Existing manual/QR/identity verification
and Rust signed protocol retained. LAN actions grouped first; direct
internet P2P options explicitly expandable, with app-only scope and
trusted rendezvous description. Signed offer/reply displays next step
and countdown. No new permissions, dependency, wire or Rust runtime.
Full Android Debug/test/unsigned Release APK/AAB build and host JVM
passed, 33 Python tests passed. Exact debug hash verified and installed
on physical TB373FU/API36 ARM64. First local five groups passed; extended
connectionUx fixture final actual device run passed rendered/PNG
BASE QR, role-specific widgets, invalid kinds, no-address native form,
preserved LAN form, read-only review, complete real signed v2 exchange
and replay rejection with isolated disposable profiles. No real user
vault/clipboard/camera/network touched. See
benchmarks/android-guided-connection-preview25-20261128.txt.
Finalize exact clean candidate packaging and complete physical verifier;
actual owner-operated cross-device signed pairing, QR image-provider/
optical scanning, native combined WAN (trusted HTTPS origin), OS-wide
input, rotation/lock/denial and sustained 1080p60 remain open.

## 2026-11-28 - Preview.25 exact candidate follow-up

Functional revision 09e6ab31672527d98e944c0d375a5b1730e6ca13.
Retain dist/android-guided-connection-preview25-final-20261128; complete
candidate validator, both native ABIs and ten hashes passed. Exact
Preview.25 debug/test installed on authorized TB373FU API36 ARM64.
Six physical local fixture groups passed including complete disposable
signed v2 QR exchange, plus actual LAN app input 17 records, max ACK
21105us. Generated AVC 120/120 in 2030ms; no sustained 1080p60 claim.
The actual owner-assisted screen test reached pairing and permission
but no approved foreground projection was observed before timeout;
repeat it, do not claim Preview.25 real projection acceptance.
Previous Preview.24 exact hosted Rust/Android both succeeded; current
Rust 46198925968 and Android 46199005773 in progress at observation.
No desktop runtime change, live camera scanning, real WAN, OS-wide
input, signing or public release. Next prioritize graphical bilateral
desktop/Android pairing and simplified route setup, actual native
combined session with trusted rendezvous, and real stop/rotation/lock.
See benchmarks/android-guided-connection-preview25-20261128.txt.

## 2026-11-29 - Desktop guided signed pairing wizard

Starting clean main 2c7428c672680f72335b8a7593cebcc314133333.
Preview.25 Android hosted Rust 46198925968 and Android 46199005773
succeeded. New desktop-preview pairing-wizard provides graphical
create/unlock, BASE/CLIENT role actions, hidden local passphrases,
typed public BASE card/offer/reply paste, signed native or LAN
invites, full identity review and QR with explicit copy. Existing
CLI/session capabilities preserved; no automatic connection.
Windows/X11 extracted-package launchers added, with Linux executable
mode verification. Text-only arboard 3.6.1 pinned; only six added
lock packages, no version updates, both Android graphs unaffected.
Strict Clippy desktop and full Windows WGC/input passed; 69 unit
and 13 CLI tests passed (3 explicit graphical/discovery tests ignored).
Actual Windows generated review/QR presentation passed separately.
Windows notices generated (326 dependencies, 599 notice files),
clipboard-win exact upstream license retained; enum-assoc review
remains. Full optimized Windows build PID 35660 still in progress
at this checkpoint. See benchmarks/desktop-guided-pairing-20261129.txt.
Next: finish exact Windows candidate and Linux qualification; real
bilateral GUI clipboard/QR pairing with owner, then graphical session
home and simplified trusted rendezvous. No new Android runtime or
OS-wide input; actual Preview.25 projection consent remains open.

## 2026-11-29 - Exact desktop candidate follow-up

Functional 62e72e72ede82ea6c5e74ef4a78073f8786abe11 pushed to main.
Full Windows WGC/input/resource-monitor optimized Release PID 35660
exit 0. Exact archive verified independently (PID 35444 exit 0):
dist/desktop-guided-pairing-windows-20261129/intralink-0.22.0-windows-x64-62e72e72ede8-candidate.zip
SHA256 0bcd0bc0b8ad0032310b964f5f332bccf77c0e341c028acc6b0400a691db119d
630 checked payload entries (631 including manifest), 326 dependencies.
Binary SHA256 430cbc8ffd7e8c0e120b0bc8da010fc8af974377c8a7426eb9a229111a740a2b
17616384 bytes. Actual Release pairing-wizard opened its native role
selection window against an absent disposable vault, closed normally,
and cancellation left no vault. This is not a bilateral UI exchange.
33 Python tests passed. Linux exact detached checkout strict Clippy
desktop-preview,input-x11-preview passed with Rust 1.96.0 and the
existing isolated PipeWire/Clang sysroot after initial missing
pkg-config and stdbool.h failures. No system changes. Linux full
test suite PID 316085 compiling at observation. Hosted Rust workflow
46200962546 pending at observation. Previous Preview.25 hosted Rust
46198925968 and Android 46199005773 succeeded; no new APK.
Next: inspect pending Linux tests/CI, complete bilateral real GUI
pairing/clipboard, graphical session selection and trusted rendezvous,
owner-approved physical Android/desktop capture and input, sustained
performance. Preserve existing artifacts; no production promotion.

## 2026-11-29 - Guided desktop screen home

Starting clean main 07ac0321867a6e788d6bfc7cf26977130e0f64fd.
Prior 62e72e7 exact Linux pinned Clippy and complete tests passed:
103 unit +17 CLI +6 online +4 X11 =130; 10 ignored. Hosted Rust
46200962546 success. New guided launcher opens Your Devices and
integrates existing read-only BASE workspace for 1-8 paired CLIENTs.
Private IPv4 LAN or explicit trusted HTTPS native P2P; no automatic
origin, fallback, listener, input, wire or dependency change.
Reload authenticated profile under fresh screen lease and reject
identity/role change; choose actual pinned peers, complete full
identity/route review, then register. Existing v12/v13 Compact worker,
1080p60 ceiling, adaptive priority, independent stops. Guided
overview opens first, visible registration state and cancellation,
local focused complete-click guard, return to locked home. Static
forms redraw on changes. Existing CLI TTY guards preserved.
Windows desktop strict and full Windows WGC/input Clippy passed.
Desktop tests 74 unit +13 CLI +1 duration passed, 4 ignored before
final generated test addition. Final full Windows Clippy passed;
two explicit real native generated tests passed: 3 review pages/
24 submissions and 2 pinned loopback 540p Compact sources, 2 exact
frames and cleanup. 33 Python tests and final full Windows suite
123 unit +26 CLI +1 duration +6 online =156 passed, 18 ignored.
Optimized Windows build pending at observation; inspect PID 22132.
See benchmarks/desktop-guided-screen-home-20261129.txt.
Next: finish exact Windows and Linux/CI checks, complete graphical
CLIENT share and combined input/KVM with fresh scope approval,
owner-operated bilateral pairing and physical screen/WAN. Existing
Android Preview.25 unchanged, no OS-wide input or 60 FPS claim.

## 2026-11-29 - Guided home published and cross-platform check

Functional revision 34b99ad821bc9a1cbe066a2ab864cca669b8e006 pushed
to main. Windows full-feature 156 Rust tests, 33 Python, strict
Clippy and two explicit native generated review/transport tests passed.
Linux exact detached revision in IntraLink-guided-pairing-qualification-20261129
passed pinned Rust 1.96.0 desktop-preview,input-x11-preview strict
Clippy (PID 330018); focused Linux tests still compiling at this
observation. Windows optimized full candidate build PID 22132
still compiling. Hosted Rust 46203439759 started. Prior hosted
46201413403 (07ac032) completed successfully.
Preserve the prior verified Windows package 62e72e7; do not claim
the new Release is packaged until the build and archive verifier
complete. See benchmarks/desktop-guided-screen-home-20261129.txt.
Next priorities: graphical CLIENT share, combined authorized KVM
launch, actual bilateral device UX and trusted native WAN.

## 2026-11-29 - Guided CLIENT LAN sharing and strict media CI fix

Starting main eb2cac71203441fbd9c5f143f2e06a26c59a9191. Previous
34b99ad Windows Release completed, binary preserved at
dist/desktop-guided-screen-home-34b99ad-build-20261129/intralink.exe,
SHA256 f1d3a1be3bd124e3eeb71b7ca36e3021116d9ca8909cb0e79bcf561565e3dd62.
Previous Linux focused tests passed (3 tests, 2 explicit native
ignored). Hosted 46203439759/46203543424 failed media-core on all
platforms because ReleaseClick was imported but unused by rustc
standalone media_harness; other jobs succeeded at the first run.
Moved gesture policy to desktop/local_click.rs, no warning suppression.
Actual standalone Windows media harness 121/121 passed (PID 23164).
New guided_host.rs and share_runtime.rs: explicit CLIENT LAN share,
inbound BASE, actual local private IPv4 chooser reused during LAN
invite, actual selected display, backend and complete graphical
review, same existing bounded read-only engine, waiting/sharing
indicator, latched stop, native visibility guard in full Windows.
No new wire, input authority or dependency package/version; if-addrs
0.15.0 existing package now direct desktop edge. Portable/X11
minimize/lock and actual capture must still be separately qualified.
Windows strict Clippy portable/full, 160 full app tests (127 unit,
26 CLI, 1 duration, 6 online; 20 ignored), 2 explicit native review/
indicator tests (3 interfaces, 1 display; 8 and 8+8 submissions;
capture=false) and 33 Python tests, fmt passed. Release PID 35084
compiling at observation. See benchmarks/desktop-guided-client-lan-20261129.txt.
Next: exact new release, Linux and hosted CI; owner-operated physical
LAN capture/stop between paired devices; native graphical CLIENT
share and explicit combined KVM home. Android Preview.25 unchanged.

## 2026-11-29 - Guided CLIENT exact candidate and continuation

Functional revision 4430e9513f2077bd561c3c745869d123eb73acc5.
Windows optimized full Release PID 35084 exit0 (4m09s).
Candidate independently verified PID 30956 exit0:
dist/desktop-guided-client-lan-windows-20261129/intralink-0.22.0-windows-x64-4430e9513f20-candidate.zip
Archive SHA256 f3783e9718acf108cc28d91b2e0fb8f22f464a2b279d867351f384298223b063
Binary SHA256 87dead416f29d4c0f211a850ec241e13c6dd36811742fe8e6bf3bb0ab2205be9
17739264 bytes, 630 payloads (631 entries including manifest),
326 dependencies, 599 notice files. Existing enum-assoc review.
Linux exact detached 4430e95 PID 416403 exit0: pinned 1.96.0 strict
Clippy desktop-preview,input-x11-preview; 121 standalone media and
139 app/CLI tests (112 unit +17 CLI +6 online +4 X11; 14 ignored).
CI 46241782203 media-core Windows/Linux/macOS success, rest pending
at observation. Original Release help described pairing only; fixed
text in this follow-up, 13 actual CLI smoke tests PID 9780 exit0.
Candidate is exact 4430e95 before help-only follow-up; do not claim a
new Release hash for that minor change. No real physical capture/input
or Android source change. Read docs/SUPER_PROMPT_NEXT_20261129.md for
the consolidated next mission, evidence, risks and ordered priorities.
Next graphical native CLIENT and independently authorized combined KVM,
physical bilateral GUI, stop/minimize/lock/WAN, 1080p60 qualification.

## 2026-11-29 - Ordered reassembly and real codec dependency checkpoint

Functional revision 6a95c4d27c82d1aec13e67ec11937d4d898ab2a4. Added
feature-gated window with ordered manifest admission, bounded global encoded
payload budget, out-of-order canonical fragments, exact duplicate checks,
one missing bitmap repair request, profile barrier and ordered keyframe/delta
commit. No production wire change. Real pinned QUIC stream codec test and
actual primary cut/lost ACK/repeated repair faults on existing fixture.
Windows/Linux strict gates both passed 115 tests, 1 ignored; new generated
Release artifacts preserved, both 600-record loopbacks reconciled exactly.
See docs/STRIPED-TRANSPORT.md and benchmarks/striped-window-20261129.txt.
Iroh 1.5.0 public path observations and noq 1.5.0 affinity inspected;
not yet a verified independent-route scheduler. Continue with explicit
versioned negotiated multi-record fixture, global sender/receiver credit,
wire repair and commit receipts, timer/cancellation ownership, telemetry,
codec/profile/resync and physical KVM gates. Android unavailable. Read
SUPER_PROMPT_CONTINUIDADE_WINDOW_20261129.md.

## 2026-11-29 - Negotiated ordered-window wire and path observations

Functional revision 117f1939284427adffddd03d12d486b95beee238.
Integrated ordered reassembly into a separate real authenticated
two-connection fixture (four global credits; new v2 ALPN; original five
modes preserved). Four new modes include true 540p Compact keyframe/delta
encoding and exact staged pixel validation. Bounded concurrent readers,
ordered manifests/admission/ACK, selective missing-fragment bitmap repair,
irreversible secondary retirement, cancellation/deadline ownership and
terminal primary failure/repeated repair/lost ACK. Bounded public Iroh
path observations, no route selection. Both platforms 119 pass + one
ignored, exact source hashes, optimized loopback all nine modes.
Windows/Linux physical attempt reached fresh pin exchange and ready
barrier but failed to establish primary; both exit1, cause unknown.
Preserve all binaries and do not claim independent NICs, adaptive
scheduling, 1080p60, eight physical devices, JPEG or WAN qualification.
Read SUPER_PROMPT_CONTINUIDADE_WIRE_20261129.md and
benchmarks/striped-wire-20261129.txt. Next: authorized LAN retry,
negotiated adaptive lane assignment with bounded hysteresis and
time-based observations, continuous credit window, profile/JPEG/resync,
physical capture/presentation and KVM gates. Android unavailable.

## 2026-11-29 - Adaptive allocation v3 checkpoint

Functional revision 3ab2efa966c37f611d06709d2318a8792fdcd43e.
Four separate v3 experimental modes negotiate bounded fragment shares
between two already authenticated connections. Hysteresis and
confidence use observed lane timing and real QUIC path stats; invalid
samples revert to equal allocation, secondary failure overrides the
policy and triggers only missing-fragment recovery. Exact assignment
reconciliation and sender confidence counters; no route migration.
Existing nine modes, fixed four-credit bound, Compact source/decoder
validation and production protocols preserved. Refactored fixture
configuration and terminal report into stripe_fixture_config.rs.
Windows and Linux each 126 tests pass + one ignored; strict gates,
optimized binaries and 13-mode loopback pass. The last physical LAN
attempt (v2) remains failed; not repeated in this cycle. No proof of
distinct NIC aggregation, continuous sliding credit, JPEG, profile
epochs, actual 1080p60, eight physical devices or WAN.
Read SUPER_PROMPT_CONTINUIDADE_ADAPTIVE_20261129.md and
benchmarks/striped-adaptive-20261129.txt. Next: improve streaming
credit/buffer ownership, measured tail latency, explicit epoch and
resync, verify current authorized physical route and compare repeated
equal/adaptive runs under controlled conditions. Android unavailable.

## 2026-11-29 - Continuous sliding window v4 checkpoint

Functional revision 85e1f296714d3e6342fa57ba373655ff0fb4a86b.
Four isolated v4 modes use independent authenticated per-record streams,
exact admission/echo and ordered receipts, a single four-record window
with per-ACK refill, detached payload reservations, selective missing
secondary fragment repair with FIN fencing, bounded workers/deadlines,
and encoded/RGB buffer reuse. No v3 adaptive training on overlapping
record intervals. All 13 earlier modes preserved. 134 tests pass plus
one ignored on each Windows/Linux, strict gates, Release and all 17
loopback modes. Both stress cases pass with 1196 or 124 refills/reuses.
The previously approved physical LAN pair was verified still assigned,
and four bilateral cutover runs now passed: v4 generated 240 records,
v4 Compact 24 verified decoded frames, v3 adaptive 240 and v2 fixed
240. The earlier failed v2 handshake remains historical evidence; its
cause is not established. Do not infer sustained 1080p60, distinct
interfaces or general WAN readiness from these tests.
Read SUPER_PROMPT_CONTINUIDADE_SLIDING_20261129.md and
benchmarks/striped-sliding-20261129.txt. Next: admission round-trip
overlap, nonoverlapping adaptive sampling, bounded profile epochs/JPEG
and explicit keyframe resync, real presentation and authorized KVM.
Android remains unavailable.

## 2026-11-29 - Continuous adaptive allocation v5 checkpoint

Functional revision c318c8693e21e335d9d7421bc0131c49d669f62b.
Four separate v5 modes combine v4 per-record continuous credits with
v3 share policy. Immutable admitted masks and bounded advisory lane
service timings; nonoverlapping QUIC observation intervals over four
healthy ordered completions, confidence/hysteresis and warmup on
share changes. Earlier masks and repair eligibility remain unchanged.
Add p99 local ACK intervals, share counts and confidence. Split
sliding driver, policy and tests; all modified files below 800 lines.
All 17 prior modes preserved. Windows/Linux each 140 tests pass and
one ignored, strict gates, Release all 21 modes and stress.
A 144-record QUIC inversion session changed share three times
and delivered all records. Physical v5 cutover and Compact cutover
passed after one initial generated handshake timeout. Do not erase
the failure or infer a physical adaptation decision from those runs
(no share change in either physical success). Loopback benefit
relative to v4 not consistent, short Compact remains slower.
Read SUPER_PROMPT_CONTINUIDADE_CONTINUOUS_ADAPTIVE_20261129.md and
benchmarks/striped-continuous-adaptive-20261129.txt.
Next: admission overlap, service-cost calibration/robustness,
explicit profile epochs and JPEG/keyframe resync, native pipeline
and authorized KVM. Android unavailable. No subagent tool was
available in this cycle; Windows/Linux validation ran in parallel.

## 2026-11-29 — Parallel admission and real JPEG product checkpoint

Functional revision 29f5fc222e09f0386f728ec5ae493db8dce8261f.
Parallel v4/v5 lane binding strictly after manifest/echo; unchanged
ALPNs, credits, deadlines, retirement, immutable masks and selective
repair. Admission phase percentiles added; no claim of removed echo RTT.
Production desktop drains ordered receipts before admission, after full
credit wait and before pacing; latest background priority suppresses
false quality pressure; invalid/closed receipt stream terminal.
Fixed pipeline shares drain. Real Encoder/Decoder 33-record authenticated
bounded v12 JPEG regression crosses 1080p/720p/1080p with correct order,
geometry and sampled color validation before ACK. All eight Rust blobs
identical across Windows/Linux, below 800 lines; no dependencies changed.
143 transport tests pass per OS, one ignored; 35 cases per OS pass.
Windows/Linux product 191/172 pass, 25/16 ignored, strict Clippy.
Mixed-binary physical LAN tests (new host/old viewer generated 240,
old host/new viewer Compact 24) pass with exact repair and no share
changes. Prior candidates unchanged. Windows native generated-window
1080p diagnostic with staged readback and precise pacing completed
1200 records, 1187 changed, 56.81 validated changed decode FPS,
worst complete second 44; capture-to-validated-decode p50/p95/p99/max
30.779/37.974/44.011/141.557 ms. Not physical presentation or 60 FPS.
See benchmarks/striped-parallel-admission-20261129.txt for exact
measurements, artifact hashes, desktop builds, failed initial Compact
command and Linux system dependency retry. No Android, independent NIC,
WAN, physical KVM or stripe promotion qualification.
Read SUPER_PROMPT_CONTINUIDADE_PARALLEL_ADMISSION_20261129.md.
Next: real opt-in media adapter, versioned preauthorized admission,
profile epoch/keyframe barriers, calibrated lane timing, native graphics
cadence and authorized KVM. Autonomous subagent tool unavailable;
actual Windows/Linux work and bilateral sessions parallelized.

## Bound local pacing and credit policy (20261129)

Functional revision f8196ca322d2188cb33f56a0fbff5745e5982575.
Prior CI 46319018663 successful. Local typed cap 1..8 applies to opt-in
bound v14 only; wire ceiling remains eight. CLIENT --media-window on
Windows/Linux and explicit --precise-pacing for Windows WGC build.
No default changes, no new wire fields, no global timer setting.
Local intentional low cap does not imply congestion; ordered receipts,
absolute bounds, consent, identity, input/3 separation and stop preserved.
148 core and 154 transport tests per OS; app Windows 195, Linux 176;
975 regular executions, plus targeted/native tests. Rust 1.96.0, fmt and
strict Clippy passed. 14 modified Rust blobs match; lockfile unchanged.
30 Windows + 12 Linux Release JPEG scenarios (7560 validated records).
Windows visual v14 Tokio8/precise8 33.180/58.383 median FPS; precise2
58.336. Dense precise8/precise2 FPS 55.960/57.931, p95 116.606/35.130 ms.
Linux dense Tokio8/Tokio2 FPS 36.488/36.139, p95 173.525/68.476 ms.
Separate native timer comparison on second Windows, 720 waits:
Tokio/native p50 31.048/17.104 ms. No sustained 60 FPS or physical
presentation claim. Builds Release passed Windows/Linux; candidates
preserved at dist/bound-local-policy-qualification-20261129 and
~/IntraLink-candidates/bound-local-policy-qualification-20261129.
See benchmarks/desktop-bound-local-policy-20261129.txt for raw results,
test counts, errors, PIDs and SHA256. Next: authorized bilateral LAN,
dense decode optimization, adaptive credit calibration, native 1200
record qualification, versioned v15 recovery and physical KVM.
Read SUPER_PROMPT_CONTINUIDADE_BOUND_LOCAL_POLICY_20261129.md.
Autonomous subagent tool unavailable; effective work on three devices.

## 2026-11-30 — retired presentation canvas + bilateral JPEG LAN
Functional commit d7fc10fb4faf41f14d71f1a572c874bf6191f501. Retain at most one bounded retired surface; reclaim exclusively owned allocation for complete keyframes; keep snapshot immutability, delta COW, ordering and failure invalidation. Microbenchmark: 239/240 reuses, median 1353.435 -> 276.318 ms on second Windows (surface-only; not JPEG decode acceleration). Up to ~8 MiB additional retained capacity per surface.
Private authorized Windows/Linux LAN: corrected 40 paired cases, 2400 generated JPEG frames, 792627450 matching logical bytes. First nine-case attempt failed at ALPN transition; corrected fixture uses distinct ephemeral identities for each ALPN on both roles. Root cause not isolated in product; no security downgrade. Window 1 consistently limits throughput. Window 2 useful tradeoff; dense still ~20-23 active FPS with 2-8 credits. No consistent v14 superiority, no defaults changed. No physical capture/display/input or RTT measurement in this fixture.
Prior CI 46322605179 success. Rust 1.96.0, fmt and strict Clippy pass. Regular tests core 150 + transport 154 per OS, application Windows 196/Linux 177: 981 total, zero failures. Native combined Windows and isolated Xvfb regressions both pass; Release builds 0.22.0 both pass. Candidate binaries and corrected LAN executables preserved in Windows dist/retired-canvas-lan-isolated-qualification-20261130 and Linux ~/IntraLink-candidates/retired-canvas-lan-isolated-qualification-20261130. SHA256 and detailed measurements in benchmarks/desktop-retired-canvas-lan-20261130.txt.
Next: instrument receipts/RTT, decoder stages and queues; optimize dense codec/packing; real LAN Compact/Tiles/JPEG comparisons with fidelity and complete-second metrics; sustained native 1200-record test, v15 recovery/resync separate, physical KVM and Android qualification. See SUPER_PROMPT_CONTINUIDADE_RETIRED_CANVAS_LAN_20261130.md. Autonomous subagent tool unavailable; work distributed across three real devices.

## 2026-11-30 — observed ordered media receipts + checked JPEG restart decode
Functional commit 14c4508c3accbe41d7dbaa3ed658431363cfda80. New local opt-in observed bound host API returns existing Stats plus bounded HostMediaTelemetry after successful ordered drain: application ACK read/queue/capture/write/credit waits and selected direct QUIC RTT/counter deltas. No remote timestamps, wire/default/credit/quality changes. Checked narrow restart plan avoids redundant full-frame JPEG decoder preflight; same bounded strip decoder and atomic output; preserve full-image fallback and current packing. Rejected blanket RGB packing changes after independent A/B. 1440 exact-pixel preflight comparisons; small dense total gain only.
Physical private LAN: 40 completed paired cases, 2400 split JPEGs, 792627450 reconciled logical bytes and 2400 ordered ACKs. Dense v14 cap8->2 ACK p95 A Windows->Linux 298.192->122.783 ms; B Linux->Windows 363.705->118.912 ms. These are application observations, not physical presentation or RTT. Selected RTT p50 A34.325->25.354 ms, B27.281->21.941 ms. Linux dense cap2 decode stage ~27.56 ms + pack ~3.64 ms, Windows ~9.05 + 1.62. Initial copied executable path timed out; original known target paths worked, no firewall change or proven root cause. No sustained 60 FPS or general protocol superiority claim.
Prior CI 46326067788 passed. Rust 1.96.0, fmt + strict Clippy including scalar; core 150 + transport 158 per OS; app 197 Windows/178 Linux = 991 ordinary successes plus two native stop-order successes. Exact ten Rust source hashes match across both hosts; Cargo.lock unchanged. Windows Release 0.22.0 passed and preserved. Detailed qualification and hashes: benchmarks/desktop-receipt-decode-20261130.txt. Next: measured adaptive credits, entropy decode / safe packing, real LAN Compact/Tiles/JPEG, sustained 1200-record native run, separate v15 recovery/resync, physical KVM and Android gates. Read docs/SUPER_PROMPT_CONTINUIDADE_RECEIPT_DECODE_20261130.md. Autonomous subagent tool unavailable; three-device task distribution completed.
Linux Release 0.22.0 also passed, CLI/ldd verified; both candidates retained at receipt-decode-qualification-20261130 in respective candidate directories.

## 2026-11-30 - Adaptive v14 credit admission qualification
Functional revision d0a009ef338bc2789d6e6769052711ae636ad8ed. Explicit CLIENT --adaptive-media-window for direct private-LAN bound v14 JPEG; reviewed --media-window cap >=2, independent bounded byte admission, immutable ordered credit authority and strict drain, no protocol/default changes. Deterministic transitions and native stop order validated. Primary Windows/Linux 1005 ordinary test executions plus Windows scalar 109 =1114, all passed; two explicit native tests passed. Release Windows/Linux 0.22.0 preserved; exact artifact hashes and complete raw evidence in benchmarks/desktop-adaptive-credit-20261130.txt. Prior hosted run 46329257109 had one lost runner communication failure; corresponding local scalar gate passed.
Physical LAN 24 cases / 4320 generated JPEG records / 1426729410 payload bytes matched in both directions. Dense ACK p95 fixed8/fixed2/adaptive8 A=347.4415/143.4375/124.2585 ms and B=347.249/126.3115/138.612 ms. All eight adaptive cases stayed at two credits, no actual dynamic transitions in LAN. Keep opt-in, not default; fixed2 remains valid and no consistent adaptive advantage over fixed2. Dense throughput approximately 19-21 active FPS; no physical 60 FPS claim. No live UX metrics yet. Next: comparative Compact/Tiles/JPEG and temporal codec qualification, calibrated dynamic-window workload, then v15 and physical KVM; Android pending device. Continuation: docs/SUPER_PROMPT_CONTINUIDADE_ADAPTIVE_CREDIT_20261130.md. Preserve existing worktrees and artifacts.

## 2026-11-30 - Compact palette and ordered codec qualification branch
Functional commit d4154a71b89a5afe8648e047f3b07052aa90df4a, branch qualification/codec-comparison-20261130. The permanent Windows main device went offline after applying the Compact change and passing 19 media tests. Subsequent write/read calls timed out; inspect dirty state before synchronizing. All final sources on fresh Linux worktree ~/IntraLink-codec-comparison-qualification-20261130. Previous main CI 46374942226 success; main intentionally not advanced before Windows and physical LAN qualification. Do not reset/overwrite prior worktrees.
Compact validated byte-wise palette indices and fixed-width unpack preserve the original wire/pixels. Standalone A/B exact bytes and pixels: six palette counts, 30k operations/trial, three repeats per version; substantial isolated speedups Linux/second Windows. Real ordered codec diagnostic v13 JPEG/Tiles/Compact, v14 JPEG, generated static/local/dense, separate physical LAN and loopback. Linux loopback 24/24 cases, 1440 records (968 changed/472 repeat), 286776058 payload bytes matched; Local JPEG 8657565, Tiles 1187427, Compact 187388 bytes (all 60 source records exact, ~97.8% less than JPEG for this fixture). Dense all fallback JPEG 31034970 bytes; no end-to-end 60 FPS or physical network qualification. External H264 NVENC/x264 generated 1080p60 120-frame encode/decode on second Windows passed; not native integration.
Linux full core151/transport165/app179=495 regular passed, strict Clippy/fmt and native Xvfb stop orders passed. Second Windows exact standalone 7 tests plus microbenchmark. See benchmarks/desktop-codec-comparison-20261130.txt for raw results, hashes, limitations and final candidates. Next: restore and inspect Windows, qualify branch on Windows and actual bilateral LAN, merge normally after gates, implement explicitly versioned bounded temporal codec, continue v15 recovery and physical KVM. New prompt docs/SUPER_PROMPT_CONTINUIDADE_CODEC_COMPARISON_20261130.md. No autonomous subagent tool; three devices used.
Linux Release 0.22.0 completed and CLI/ldd gates passed; candidates in ~/IntraLink-candidates/codec-comparison-qualification-20261130. Linux VAAPI initialization via existing libva failed at driver open, no successful VAAPI capability qualification. See detailed report for exact scope.

## 2026-11-30 - Region-aware tile surface reuse and same-source temporal comparison
Functional commit 434ae9ec7bfd8ead0f9930f4c5878f7e5d336deb on qualification/tile-recycle-20261130 (base 6294d0e). Main unchanged 4782362; Windows permanent worktree retains exact original dirty compact.rs; primary returned online. Previous branch Windows full 514 regular tests/native/Release passed; both new physical LAN directions deadline before first frame, changed private address .134 verified but root cause unknown, no firewall/route modifications. New code uses validated fixed-size dirty tile mask and one released retired allocation; preserves snapshot immutability, bounded memory, geometry, ordered delta validation, ACK semantics and generic/keyframe fallback. New core155 each, app199 Windows/180 Linux =689 regular successes, native stop-order both pass, strict fmt/Clippy, 10 Rust source hashes match. A/B 120 records 1080p surface only: Linux 1/16 tiles 292.569->3.323/245.646->8.832 ms, Windows 262.635->1.893/210.981->2.397 ms. Actual Linux loopback 24 cases, 1440 records/968 changed/472 repeat/286776058 bytes exact counters and decoded reference fingerprints. Local Compact decode/surface p50 49us vs 3827us previous run; Tiles 41.5us vs 3780us. Separate run, not end-to-end or general FPS acceleration. External H264 same-source comparison (four exact RGB fingerprints) 240 frames, NVENC/x264 nominal8/16M all decode, but RGB PSNR17.38-20.60dB vs JPEG29.42dB; not quality matched, do not promote. Windows product candidate 0.22.0 and Linux optimized test candidate preserved. New Linux product Release rebuild and current transport/scalar gates pending before main promotion. Report benchmarks/desktop-tile-recycle-20261130.txt and benchmarks/temporal-dense-external-20261130.json. Next diagnose authorized physical LAN, compare higher-fidelity temporal profiles, safe v15 recovery, native physical KVM. Prompt docs/SUPER_PROMPT_CONTINUIDADE_TILE_RECYCLE_TEMPORAL_20261130.md. No autonomous subagent tool; actual three-device work.


## 2026-11-30 — LAN isolation, external high-fidelity matrix and v15 sender model
Qualification branch remains qualification/tile-recycle-20261130. Input HEAD e046eee4934e905719401cdca04c6d665fa7181d; new code/benchmark head 831903531907069835c2f58117dedbced2be98cf, published normal fast-forward. See benchmarks/desktop-lan-hifi-v15-20261130.txt for exact evidence, benchmarks/temporal-dense-hifi-20261130.json for raw results and docs/SUPER_PROMPT_CONTINUIDADE_LAN_HIFI_V15_20261130.md for continuation.
6586ccc fixes native-input-only geometry feature gates; 1cd5bea adds explicit QUIC stage errors, eight independent surface regression and opt-in experimental v15 SendWindow; 8319035 expands external H264 quality matrix. Core 156 + transport 168 pass per platform (648 combined), strict Windows Clippy, scalar desktop gate pass. Physical pinned QUIC probes timed out both directions; independent UDP control each sent36/received0, neighbor resolution Unreachable/FAILED, ping 100% loss both directions. Actual root cause not proven; no network changes. H264 best 22.378466 dB vs historical JPEG Q75 29.422 dB, no promotion. New CI run 46406208763 queued when checked. No sustained physical 1080p60, production v15 wire, or new Release binary qualified. Autonomous CLI attempts failed; no completed agents. Historical HANDOFF reviewed in relevant sections, not completely before edits. Main and existing dirty Compact file preserved; no main merge.


## 2026-11-30 — v15 receiver grammar, RGB exact quality and 1080p density qualification
Functional head fb5039db5cfea63c27f97d50b0274166e5489bcc on qualification/tile-recycle-20261130. 6a29987 adds ReceiveWindow and fixed context-bound v1 binary grammar (no advertised ALPN/driver/FIN proof); 155448e expands density tests; fb5039d adds external libx264rgb QP matrix. 13 targeted v15 pass; core157 + transport178 each OS=670 ordinary successes, no failures, strict Windows/Linux core/transport Clippy/fmt, Windows native app Clippy. Previous CI46406208763 SUCCESS; new CI46410211071 status see report. Four real independent Codex agents completed (HANDOFF 2050 lines fully read, relevant security/transport docs, surface benchmark, codec, architecture review). LAN blocked below app: both gateway/DHCP 192.168.1.1 reachable but different gateway MACs; peer neighbor failed, Linux old .151 entry matches i9 MAC; capture permission denied, no escalation or config change. Root cause unproven; verify physical topology. 84 trials x120 1080p surface updates (10080) exact current/retained pixels; held1 median 1 tile169.957->1.752ms, full grid220.598->111.031ms; not FPS. RGB QP18 48.03dB/81.75MB, QP12 55.25dB/100.75MB, QP0 exact/158.76MB in one nominal second; none bandwidth-efficient vs JPEG, no runtime change. Windows Release 0.22.0 exact fb5039d SHA256 CF86FD57604CE929049D3CC739DE716C2209E0DA6858AD0D344DBE66C61D1E08; native generated WGC staged precise1200 records/1178 changed,56.89 validated changed decode FPS, worst complete second47, p95 26.767ms; local loopback not presentation/physical 60. Linux base Release 62084d1 preserved; new exact Linux Release pending. Report benchmarks/desktop-v15-rgb-density-20261130.txt; raw benchmarks/tile-surface-density-20261130.txt and benchmarks/temporal-quality-compare-20261130.json. Next prompt docs/SUPER_PROMPT_CONTINUIDADE_V15_RGB_DENSITY_20261130.md. No main merge, preserve dirty Compact file and all candidates.

### 2026-11-30 — authenticated QUIC v15 lab, RGB sweep, unique-surface fast path
Functional head `2f525845cafae7af4e1a9e5e261a7c8101c7b439` on `qualification/tile-recycle-20261130` (commits `af60fe6`, `71d68e7`, `2f52584`). Four Codex agents completed; central review and mixed-ALPN negative test integrated. Windows/Linux each: 159 core, 186 transport, 21 targeted v15 (included in transport), strict Clippy/format pass. Windows latest application 199 and native precise stop-order pass. Total 889 regular passes; Linux base application 180/native/Release qualified separately at fb5039d, not latest. Authenticated real Iroh loopback repair of 17 missing secondary FIN bytes and 32785 reset bytes; production v15 still disabled. 20,160 exact pixel comparisons; sequential microbench no causal speedup guarantee. External RGB fast QP36: 33.405 dB/21.381 MB versus historical JPEG Q75 29.422 dB/31.035 MB, but encode wall ~17.25 FPS. LAN ARP unresolved. Prior CI 46410211071 passed; new 46413460809 pending at last check. Main untouched. Read `benchmarks/desktop-v15-quic-rgb-fastpath-20261130.txt` and `docs/SUPER_PROMPT_CONTINUIDADE_V15_QUIC_RGB_FASTPATH_20261130.md`; next: independent negotiated v15 handshake/retirement and adversarial multi-record integration, QP refinement, exact latest product Release and Linux native/application, LAN topology check before physical media.

### 2026-11-30 — negotiated v15 session, four-record repair, eight native workspace surfaces, NVENC RGB
Functional HEAD e14202016e5fb14f4e46d3eaca77956bdc23ef35 on qualification/tile-recycle-20261130. Commits d0c09db (independent TLS exporter negotiation and exact retirement exchange), 278c59b (separate four-record sliding proof), 138c6aa (external GPU RGB + refined CPU QP), e142020 (eight real authenticated workspace surfaces). Four Codex agents completed. Windows/Linux 29 targeted v15 pass + strict Clippy, generated native eight-workspace test passes Windows and isolated Xvfb Linux; eight independent 1080p surfaces, one native window, one frame each, exact pixels and retained snapshots; not eight physical windows or sustained FPS. Single-record negotiated and pre-shared sliding are distinct test-only fixtures; integrate before production. RTX3090 HEVC Rext gbrp full range QP28 37.289597dB/2592953B, 807.25ms encode/885.869ms CPU decode for 60 generated frames separately; 91.65% fewer bytes vs historic JPEG29.422dB/31034970B. Repeated four-phase source favors temporal reuse; no runtime codec, live WAN, physical LAN, production v15 or sustained 1080p60 qualified. CPU veryfast39 matched PSNR29.538dB/16239434B. Linux exact base cbe87ca app180/native Xvfb/Release passed; latest Release Windows0.22.0 SHA256 7B71CFCF1BCA7C98AD80AFD4354F91786716A25D4B25E182A545A6536898A14F, Linux latest status see report. Previous CI46413460809 success; new46418078419 status see report. LAN unresolved, no network changes. Main preserved. Report benchmarks/desktop-v15-negotiated-sliding-nvenc-20261130.txt and prompt docs/SUPER_PROMPT_CONTINUIDADE_HEVC_V15_SLIDING_20261130.md. Next: integrate negotiated sliding authority, independent peer/adversarial and bounded real media, longer nonrepeating RGB HEVC comparison and capability/containment, real workspace cadence and owner-authorized topology check.

Closing: both exact e142020 Release0.22.0 candidates passed; Linux SHA256 9aeb09d011466b09fbc502806ae5a070c900a90d5a18badb93e8cfd0eb5176a5, Windows hash above. Prior candidates preserved. Native 8-surface exact qualification both OS; latest full ordinary/physical gate not repeated. See detailed report and continuation.

### 2026-11-30 — integrated v15 + nonrepeating media + native lifecycle

Qualification branch advanced through fd1dece, 6fce9bb, 76ce65b, 54f46db, 0b237c9. Main untouched. At 0b237c9, Windows/Linux strict application Clippy and both native eight-workspace tests passed independently, including 29 presentations, exact pixels, eight retained snapshots and independent sibling stop. Initial Linux source-stop deadline corrected with precomputation, explicit producer cancellation and preserved original error. Transport targeted Windows/Linux: 35 v15 + 8 HEVC tests each passed before fixture-only follow-up. Base Linux full ordinary 533 passed, not newest revision. HEVC nonrepeating 120 distinct frames: QP32 272037115 B vs JPEG Q75 299784796 B with +0.556 dB, only 17.65 concurrent FPS; retain separate favorable repetitive evidence. Genuine NVENC structural preflight fixture is test-only. WGC e142020 baseline 1200-record runs passed: precise 55.93 vs standard 45.23 verified changed decode FPS. Physical LAN ARP unresolved. 1200-frame nonrepeating benchmark launched on RTX 3090, report not yet verified (PID 29596); check before duplicate run. New exact-code CI 46430859793 dispatched, not yet passed. No new release or production v15 activation. Full report benchmarks/desktop-v15-integrated-nonrepeating-20261130.txt; raw benchmarks/nonrepeating-120-20261130.json; continuation docs/SUPER_PROMPT_CONTINUIDADE_V15_INTEGRATED_NONREPEATING_20261130.md.

### 2026-11-30 — continuous v15 credit / adaptive evidence / CUVID RGB

Functional head a162f62a8fbd986f9fe20ac11a9961d9ac0214e6; commits 68ecb8a,5818121,3974c79,a162f62. Four agents attempted, sandbox setup failed for all; central implementation through RDC, no agent deliverables. New test-only primary-stream v15 QUIC continuous: 24 exact synthetic records, four global credits/131140 bytes, 19 refills while outstanding, negotiated TLS context, oldest admission deadline, ordered ACK/FIN, silent/reordered receipt fail closed. 2 tests each OS. Separate from prior two-lane six-record retirement/repair lab; combine next. Test-only content policy 5 each OS: exact UI Compact, temporal fresh same-source evidence, capability, streak, drained validated keyframe epoch. Prior dense1200 HEVC failed probe timeout300s, negative raw preserved; corrected single-pass probe and 8 Python tests. UI120 HEVC28 668047B/44.2209dB vs JPEG17280206B/44.1868dB, 41.37 concurrent fps; mixed120 HEVC32 136190986B/25.8315dB vs JPEG158261631B/25.2770dB, 26.77fps. Both raw verified. CUVID explicit RGB planar parity with CPU for 120 generated FullHD frames; ordinary YUV conversion wrong; GPU decode+hash28.64fps vs CPU29.74, no acceleration claim. Full base 6091f42 suites 1113 passes combined (Windows566/Linux547); latest targeted 14 passes and repeated native 12 passes, strict Clippy and fmt. CI46430859793 SUCCESS; new46437561866 queued at last query. UI1200 still active RTX3090 PID8592, no report; check status before duplicate. Main intact, physical LAN ARP unresolved. No release or production enablement. Report benchmarks/desktop-v15-continuous-cuvid-adaptive-20261130.txt; prompt docs/SUPER_PROMPT_CONTINUIDADE_V15_CONTINUOUS_CUVID_20261130.md.

### 2026-11-30 — continuous striped v15, explicit GBR and CUVID throughput

Functional head cbf3bda8b595e5b623bc9692809c197672a23b3f; commits a251925,5bbc4f4,b6e0df9,cbf3bda. Test-only continuous striped distinct ALPN, exact pinned TLS exporter/stream0+4, 24 generated records, 4 credits/131140 bytes, FIN repair34B (later complete before older), RESET repair68B, 19 primary-only refills while three outstanding, exact retirement/echo/ordered ACK/FIN and oldest deadline. Windows/Linux 39 targeted v15 each passed, Core171 each passed, strict Clippy/fmt; 420 exact-code ordinary/targeted passes, no full latest app/transport suite. Linux prior exact base da46958 full ordinary554. GBR cfg(test) adapter explicit 8-bit Rext444 identity/full range, CPU gbrp or CUVID raw yuv444p, exact RGB24 planes, checked extents/strides/padding, 4 tests. Adaptive gate eight tests, matching source digest/frame extent, monotonic clock and stop latch on revoked/invalid evidence. UI1200 external validated: JPEG173897253B44.155dB vs HEVC28 7112664B44.481dB, 54.43 concurrent GPUencode+CPUdecode FPS. Separate testsrc1200 CPU/CUVID ordered plane hashes match; null decode without hash CPU694.6–704.9fps, CUVID624.4–625.8fps; no GPU advantage or end-to-end claim. Two Python tests. Raw reports published and transfer hashes verified. Four attempted agents blocked on sandbox write/exec; central implemented through RDC. Prior CI46437561866 success, new46441924475 queued at last query. Main intact, LAN ARP unresolved. No new release or production switch. Report benchmarks/desktop-v15-striped-gbr-throughput-20261130.txt; prompt docs/SUPER_PROMPT_CONTINUIDADE_V15_STRIPED_GBR_20261130.md.

### 2026-11-30 — steady dual-stream refill and packed GBR pipeline

Functional head 1fb08425ccbb9a8f7ca27d52aef1056089b27e91; commits 95b96bc,0f19c2b,b630564,1fb0842. New test-only steady striped0x1526 uses concurrent per-record two-stream reads/writes; 24 records, four global credits131140B, 23 dual records/19 dual refills no loss, FIN8 repairs32768B after2 dual refills, Reset15 repairs17B after9 dual refills, exact retirement/receipt/FIN, three late negative scenarios fail closed. Not independent paths or cross-record asynchronous worker scheduling. Windows/Linux 41 v15 each pass, strict Clippy/fmt, Linux native two eight-workspace tests pass. Linux base74b9902 transport212/app180 + Release0.22.0 SHA256 002d4bc3e80e01a3b7c6b5df25d1ad2d9258fc2a73df0500300be57021b8222a, Windows b630564 Release0.22.0 SHA256 75c95769d3f414de4f3827e9ef1ee0972aa874c0ba7bf610bf683f6b34414468. External NVENC+CPU/CUVID+NumPy GBR packed file benchmark: 3360 verified decoded frames across10 runs, UI1200 buffered55.268/55.883fps, pack p95 4.911/4.558ms, worst post-startup complete sec40/29. Incremental120 UI CPU43.576/CUVID41.579fps vs buffered38.868/38.418; mixed CUVID42.076 vs38.066. Exact CPU decoded parity, not source losslessness or real presentation. Python5 tests pass. Prior CI46441924475 overall failure (15 success, macOS resource-monitor cancelled), serial recovery_v15 gate added; new CI46446266527 in progress. One read-only agent partial audit, central implementation. Main untouched, LAN ARP unresolved. No production activation. Report benchmarks/desktop-v15-steady-striped-gbr-20261130.txt; prompt docs/SUPER_PROMPT_CONTINUIDADE_V15_STEADY_GBR_20261130.md.

### 2026-11-30 — async v15 workers, memory-sink GBR and native generated submission

Functional HEAD e6f35363aea89fb98f347278b4e17dc6ddd14a61; commits 2f7b59d,4d298be,21284eb,e6f3536. Test-only profile0x1527 independent bounded secondary workers, 24 records/4 credit/131140 logical bytes, 19 refills, 11 out-of-order completions and exact ordered publication/FIN/joins. Wrong-sequence/stall injected and authority released explicitly. Recovery after late secondary failure still separate steady profile. Windows/Linux Core172 each plus 2 async tests each pass at exact functional head, Clippy/fmt strict. Linux 43 v15 at 4d298be; Linux base e16699d Core171+Transport214. Generated memory sink UI1200 CPU70.105/CUVID74.547fps, no decoded frame files, separate replay exact parity, not timed-byte verification in discard. Digest120 timed hashes exact; mixed120 below60. Native Windows opt-in gbr-qualification actual NVENC+CPU/CUVID planes, Rust GBR24 and minifb window120 updates Release51.050fps, pack+verify p95 11.568ms, present call p95 5.738ms; not physical scanout or transport. One read-only agent audited; cleanup/injection assertions improved. Six Python tests passed, raw reports hash-verified. Prior CI46446266527 success; new46452658758 queued last check. Main untouched, LAN ARP unresolved. No new product release or production switch. Read benchmarks/desktop-v15-async-gbr-native-20261130.txt and docs/SUPER_PROMPT_CONTINUIDADE_V15_ASYNC_GBR_NATIVE_20261130.md.


### 2026-11-30 — asynchronous v15 late retirement and live-copy accounting

Functional head 6efd994dff174e8c912509f548c4f3b18feb9eaa after 005c4aa. Both Windows/Linux exact source six async tests and strict Clippy/fmt. 1200 clean records, 1195 refills,599 reordered, sender/receiver copy peaks65570/32785B with limit196608B and zero live copies. 24-record test-only recovery profile 0x1529 FIN/reset at oldest8/14, four exact missing-secondary repairs/65570B each,13/7 post-retirement refills,24 ordered receipts. Partial payload, wrong sequence, stall terminal. Worker join before retirement, no new secondary; not total RSS or production. Linux full transport218 at 005c4aa only. CI46456995389 queued; LAN unresolved; no GBR change or new product candidate. See benchmarks/desktop-v15-async-repair-budget-20261130.txt and docs/SUPER_PROMPT_CONTINUIDADE_V15_ASYNC_REPAIR_20261130.md. Main preserved.


### 2026-11-30 — owner clarification: WAN is the active qualification environment

The owner confirmed that the machines are physically distant; no shared local LAN is available. The private ARP failure is expected for this environment and is not the active development blocker. Native Internet P2P, not physical LAN troubleshooting, is the current P0. Existing locked optimized paired-network fixture at 7f788d1 proved both directions between Windows i9 and Linux ProLiant using explicit European Iroh bootstrap, selected direct screen/input on both peers, 60 generated Full HD frames and 25 memory input records per session. ACK p50 4.020/3.174ms versus explicit relay reference 97.626ms; all three sessions exit0. Initial Debug run reached direct admission but failed, cause unestablished. Not sustained FPS, real desktop/input or v15 WAN qualification. See benchmarks/desktop-wan-native-relay-20261130.txt for hashes, PIDs, metrics and limits. Next long bidirectional WAN tests with realistic payloads and v15 isolated recovery qualification. LAN only when co-located equipment is available; preserve network and approval boundaries.


### 2026-11-30 — prolonged generated WAN media qualification

Functional head 108f7070df9ebe34e3fcd04a9f77a43a502d8abe. Opt-in lan-fixture example wan_media_acceptance: existing v13 Compact screen-only, 1080p60 ceiling, 2..=1200 records, UI/mixed/dense synthetic plans, exact pixel/ordered ACK/host telemetry. Windows/Linux strict transport Clippy/fmt, 2 targeted tests each, Release fixture builds. Seven actual WAN sessions exit0 both peers: six native both directions (UI1200 each, mixed120/dense120 each) and one explicit relay UI1200. 4080 exact frames/8460288000 pixel checks. Native UI between-frame FPS Linux->Windows56.068, Windows->Linux34.093; dense36.543/47.895; UI relay56.083 but issue-to-ACK p50 88.176 vs direct11.716ms and credit8 vs3. Dense observed QUIC losses1/30 with no pixel/ACK failure; not v15. No 60 sustained, actual capture/present/input or production claim. See benchmarks/desktop-wan-long-media-20261130.txt and benchmarks/wan-media-raw-20261130.txt. Next: precise pacing A/B and dense codec cost, long mixed/dense, v15 separate WAN recovery qualification and third device. LAN future only. CI46460921711 queued at observation. Main preserved.


### 2026-11-30 — precise diagnostic WAN pacing

Functional b294a52cfcc514c4e275f5d180d3d1473e062723, feature-gated sender-local standard/precise waiter, bounded worker, monotonic deadline/cancellation/join, no new dependencies or production defaults. Windows/Linux strict transport Clippy/fmt, 3 targeted tests each, Release example. Six native 1200-frame WAN sessions, 7200 exact Full HD frames/102368112 payload bytes, all roles exit0. Windows->Linux UI standard35.323 -> precise58.641 FPS, timer overshoot p50 13.866 ->0.389ms, worst post-start second33 ->58; reverse56.023 ->59.259 FPS, overshoot1.143 ->0.185ms, worst54 ->59. Dense1200 precise44.172/56.330 FPS Linux/Windows send, exact ACK/pixels despite observed loss6/148, Linux encode p50 18.982ms with no pacing waits; Windows dense 28 credit waits. No sustained60 or production/v15 WAN claim. Sequential single A/B, not exclusive causal attribution. Report benchmarks/desktop-wan-pacing-20261130.txt, raw benchmarks/wan-pacing-raw-20261130.txt. Next optimize exact dense encoding, startup and credit pressure, repeat pacing A/B and long mixed, isolated v15 WAN recovery. LAN future only. CI46464004746 queued at observation. Main preserved.


### 2026-11-30 — exact Compact short-run acceleration and prolonged WAN

Functional 78a7e4ed2ade999674cd25c94953b1963ef92f3f: bounded prefix-gated short-run proof, exact format/bytes and legacy fallback, no dependency/wire change. Release 122400 tile median banded Linux1380.618->295.180ms, Windows442.645->97.924ms, palette Linux1918.402->1988.019ms (+3.6%), Windows588.812->589.967ms. Initial unguarded Windows regression corrected before commit. Core173, WAN3, async_striped6 per OS, strict Clippy/fmt, Release fixture. Four direct WAN1200 sessions, 4800 frames and105730388 bytes exact, dense Linux->Windows59.176fps (prior44.172, encode18.982->8.901ms), reverse58.639fps, mixed59.440/58.550fps. Windows dense193 observed losses with exact completion, existing QUIC, not v15. Worst post-start seconds56/58/58/58. Reverse startup3.29–6.26s remains. No sustained60 or production claim; no full latest Transport/App/scalar/Release product. CI46466662457 queued. Report benchmarks/desktop-compact-fast-runs-20261130.txt, raw benchmarks/compact-fast-runs-raw-20261130.txt and continuation docs/SUPER_PROMPT_CONTINUIDADE_COMPACT_WAN_V15_20261130.md. Main preserved, WAN P0.


### 2026-11-30 — prolonged v15 recovery over direct WAN (generated only)

Functional fb46b46d0fb54782a33fc11f8d4f4c17b11dddc6. Shared prior v15 framing and async controller, new loopback long repair 0x152a and opt-in feature wan-v15-fixture profile0x152b. 1200 exact generated records per session, actual boundary FIN101/reset601/FIN1195, 65,570B repair each, four global credits, 1195 refills, 2s per-admission/15s session, zero retained copies. Partial header/payload terminal after99. Four real WAN sessions direct both ends, all roles exit0: Linux->Windows FIN101 10.923s sender, Windows->Linux reset601 8.289s, Linux->Windows clean7.349s, Windows->Linux FIN1195 7.001s. 4800 records/157368000 logical bytes, not video. Linux peak RSS14208–14784KiB, copied peaks<=65570B, copy cap196608B (not total memory). One QUIC connection/two streams, not physical multipath. Deterministic sender injection only, no spontaneous loss or hostile WAN peer qualification. Windows exact50 tests; Linux50 before mechanical Peer relocation, final exact Clippy/no-default check and Release WAN build. CI46470940956 queued. No production change, main preserved. See benchmarks/desktop-wan-v15-recovery-20261130.txt, raw and new continuation prompt.

Final exact Linux async_striped rerun PID1086073 exit0: 9 passed, 0 failed (45.19s test phase). Long FIN101/reset601/FIN1195 took10083/9650/10179ms, all1200 exact, four repairs65570B, refills1097/597/3; partial header/payload terminal99. This supersedes any impression that async tests were only run before Peer relocation. Full 50-suite Linux was before mechanical relocation; exact final targeted suite and all four WAN runs afterward.


### 2026-11-30 — v15 receiver-initiated STOP observed independently over WAN

Functional 997116c756f214fe72df3284f343653dfc1c914f. New opt-in 0x152c profile, sender Observe without fault position; receiver StopAt only before a scheduled fragment. Exact QUIC STOP_SENDING code required independently by sender worker before matching retirement/repair; no application message alone. Old profiles unchanged, receiver controller extracted. First test run11/12 per OS due diagnostic action-event race, fixed worker-owned atomic evidence without relaxing authorization; final12/12 per OS, strict Clippy/fmt, Linux no-default check, Release examples. Local STOP101/601/1195 all1200 exact, false retirement and wrong code terminal, clean passes. Actual WAN Linux->Windows STOP601 7894/7850ms and Windows->Linux STOP1195 11882/11917ms, 2400 exact records,78684000 logical bytes, each65570 repair bytes, no emitter injection, credits4, max copied65570B, zero retained. Linux peak RSS14592KiB. One connection/two streams, scripted receiver boundary only, not spontaneous path failure or physical multipath/production. CI46473546206 queued; main and Cargo.lock preserved. Report benchmarks/desktop-wan-v15-observed-stop-20261130.txt and raw logs. Next independent malformed-peer tests and genuine path admission.


### 2026-11-30 — observed v15 independent hostile-peer gate

Functional a4b8a89dfc02ab7d78a7d3be03cd5d453a567f50. Hardened 0x152c: exact valid STOP plus retirement only at oldest even8..1194, full four credits and next=oldest+4. New independently serialized QUIC peer (653 lines), 18 attack scenarios across two tests per OS; terminal release and no invalid publication. Duplicate repair rejected after first valid fragment, corrupt repair rejected before receipt. Final55/55 filtered v15 each OS, strict transport Clippy/fmt/no-default checks/Release example. Two exact WAN regressions STOP101 Linux->Windows9221/9218ms, STOP1195 Windows->Linux11199/11198ms; 2400 records78684000 logical B,131140 repair B, max copied65570B, Linux RSS14400KiB, zero retained. Prior CI46473546206 success; current46476259712 queued. Physical inventory only: one active physical uplink/default IPv4 route per machine, no verified independent path; no third-device traffic, no network modifications. Preserve main/Cargo.lock. See benchmarks/desktop-wan-v15-adversarial-20261130.txt and raw logs. Next new-profile independent malformed handshake/End/FIN and variable extent/mask, real path admission and native product gates.


### 2026-11-30 — observed v15 malformed admission and live replay gate

Qualification commit fef3952303027bf5df62f050548e53a3bcf12594 expands the independently serialized 0x152c hostile-peer suite from 18 to 31 scenarios across four Rust tests. Eight malformed opening/binding cases admit zero credit; actual observed STOP without retirement, premature repair, silent repair and primary reset with full outstanding window remain terminal. Two live authenticated QUIC connections with identical pins derive distinct contexts; stale secondary binding rejects the second without credit/receipts/copies, while the first confirms another ordered record before deliberate reset. Both release and join. Final exact 57/57 filtered v15 each Windows/Linux, strict Clippy/fmt/no-default check and unchanged Release fixture hashes. No runtime/product change, no new WAN sessions or physical multipath. Xeon online but matching fixture absent in inspected directories; no cohort yet. Claude OAuth expired; Codex model inaccessible; zero independent agents completed. Prior CI46476259712 failed (15 success, macOS media-core cancelled), current46479962857 queued. See benchmarks/desktop-v15-admission-replay-20261130.txt, raw output and docs/SUPER_PROMPT_CONTINUIDADE_V15_ADMISSION_REPLAY_20261130.md. Main and lock preserved.

## 2026-11-30 — V15 independent terminal qualification
- Qualification commit `cc976700bc7f3a4d2afb4041c8938f7e9e032675`; test-only new `recovery_v15_terminal_adversary.rs` (188 lines) and +18 lines in observed adversary. Eight new independent terminal cases in both roles; 39 total adversarial scenarios in six tests per platform. All scenarios first transfer 1200 exact receipts; invalid End/EndReceipt fails closed, no repair or successful completion, resources released and workers joined. The invalid End case checks zero EndReceipt bytes.
- Full filtered V15: Windows 59/59 (137.56s), Linux 59/59 (226.43s). Targeted 2/2 each. Both platforms fmt, strict clippy, no-default check, Release fixture build exit0; Release binaries unchanged. Identical staged patch SHA256 and tree confirmed. No runtime change or new WAN result. Raw evidence and summary: `benchmarks/wan-v15-terminal-raw-20261130.txt`, `benchmarks/wan-v15-terminal-report-20261130.txt`.
- CI 46485452300 dispatched; queued when checked. Previous two runs each 15 success / 1 cancelled macOS media-core, overall failure, cause not established. Ordinary workspace suite initiated both OS, completion not claimed in this entry.
- Only one active physical interface verified per machine. Physical multipath, third-device cohort, media and production qualification remain open. No completed independent agent (configured Codex model unavailable); coordinator self-review only. Follow `docs/SUPER_PROMPT_CONTINUIDADE_V15_TERMINAL_20261130.md`.

Follow-up, same tested code cc97670: Windows ordinary workspace PID21908 completed exit0 in 397.69s process time; 356 passed, 0 failed, 8 ignored across 23 result groups. Linux ordinary PID1140833 still in progress at observation. Do not equate this with native/product release qualification.

## Canonical continuation document policy (2026-11-30)
At the owner's request, retired 45 superseded standalone prompt files from this qualification branch and consolidated active instructions into docs/SUPER_PROMPT_INTRALINK.md. Historical references in this handoff and benchmark records refer to the preserved versions in Git at 8458148a045df089ec3d3a3aa76f53e2512c8f96. Keep future continuity updates in the canonical file; do not generate dated duplicates. No benchmark or release artifact was removed.

## 2026-11-30 — independent V15 terminal failure after observed STOP recovery
Code f7f1c232511fa25cb1fe1f5351d9a82d1507c0a1. Test-only extension adds ten terminal fault cases after exact STOP9/retirement8/repair and two entirely silent terminal controls without recovery. Each of the 20 terminal cases confirms 1200 records; recovered cases prove 4 repairs/65570B and 1189 primary refills, no successful terminal completion and released authority/copies/workers. 51 adversarial scenarios across eight Rust tests per platform. Disjoint 4 targeted + 57 remaining V15 tests passed per OS (61/61 each). Fmt, strict Clippy, no-default and Release fixture both pass; binary hashes unchanged. Earlier ordinary Linux cc97670 suite exit0 (364 passed, 15 ignored), Windows 356 passed, 8 ignored. CI 46488513418 dispatched for exact code; 46485452300 queued last observation. Independent Codex review unavailable; coordinator self-review only. No runtime, WAN, physical multipath, real media or product release claim. See benchmarks/wan-v15-recovered-terminal-report-20261130.txt and raw logs. Next: independently serialized sender-side admission and replay of control/data/retirement between already admitted connections; then route admission and cohort. Maintain only docs/SUPER_PROMPT_INTRALINK.md.

## 2026-11-30 — V15 responder admission, live admitted replay and verified cohort packaging
Code d1878b3ad34eef20872956ebfb3e13b8f6dd9b59. 14 sender-side malformed reply/binding/FIN and six independently serialized replay cases between live admitted connections (admit, primary/secondary fragments, receipt, retirement, repair) passed in both roles; no premature credit for admission, no invalid receipt/repair on replay, original connection progresses after rejection, resources released. 71 adversarial scenarios in 11 tests per OS, 64/64 filtered V15 tests per OS, strict Clippy/fmt/no-default/Release pass, fixture hashes unchanged. Package verifier ten Python tests per OS, actual prior Windows fixture checked by revision and SHA256. Existing paired-network-fixture workflow now supports opt-in wan_v15 artifact, default unchanged. Previous CI 46488513418 all 16 jobs success; new CI 46492148662 and package run 46492154757 dispatched. No new real WAN/cohort/physical multipath/media qualification. See benchmarks/wan-v15-admitted-replay-report-20261130.txt and raw logs. Next: verify artifact download on both Windows machines, conduct three-device generated WAN cohort if feasible; implement independent route admission and remaining bounded property/terminal replay tests. Maintain only docs/SUPER_PROMPT_INTRALINK.md.

### 2026-11-30 — Compact local phase qualification
Added test-only generated RGB benchmark and regular exact-output check. Linux 18 trials across six workloads, 30,600 tiles each, 555,143,850 exact pixel comparisons; separate validation/clear/decode/compare timings. Prior banded encode repeat median 1104.811/287.535 ms, palette 1523.822/1518.783 ms. Core 174 passed, 3 ignored on each OS, fmt and strict Core Clippy passed. Windows timing not compared under other builds. No runtime, transport, dependency or product change. See benchmarks/compact-decode-phases-20261130.txt.

### 2026-11-30 — Compact fixed-group palette decode
Safe fixed-array unpack with separate tail; no change to palette validation, encoder, wire or dependencies. Same-process Release A/B: Windows 2.67–3.60x and Linux 2.72–3.81x on 2/3/4/8/16-color synthetic tiles. Both Core suites 175 passed/4 ignored, strict Core Clippy and fmt pass; explicit benchmark pass, 7,401,948,780 repeated exact pixel comparisons across both OS, no mismatches. See benchmarks/compact-palette-decode-ab-20261130.txt. This is local codec performance, not sustained FPS or full product qualification.

### 2026-11-30 — Compact word-group palette validation
Safe portable eight-byte index validation with scalar tail; 3/8-color bit masks and general per-byte range checks, unchanged length/padding/encoder/decoder/wire. 1,152,000 scalar parity cases per OS plus zero checks. A/B 13,219,200 synthetic tile validations across both OS, identical consumed lengths; incomplete palette Linux 4.28–6.92x and Windows 5.13–6.33x on measured counts. Complete 2/4/16-color paths unchanged logically, minor control timing differences. Both Core suites 176 passed/5 ignored, strict Clippy and fmt pass, explicit Release A/B pass. See benchmarks/compact-palette-validation-ab-20261130.txt. Not full-frame or WAN FPS.

### 2026-11-30 — Compact local Full HD pipeline
Added test-only full_hd_qualification.rs: actual keyframe/delta APIs, five generated scenes, explicit existing budget rejection, exact full canvas checks and independent phase timings. Release 120 deltas per scene, 600 deltas + 5 keyframes per OS; 2,509,056,000 exact pixel comparisons across Windows/Linux, zero mismatch. Observed unpaced local loop FPS UI/mixed/dense runs/dense palette/high-cardinality sparse: Windows 487.941/324.464/127.519/105.242/452.859; Linux 148.036/111.044/42.196/28.812/132.200. Both Core suites 178 passed/6 ignored; fmt, strict Core Clippy and Release benchmark passed. The numbers include verification diagnostics; no WAN, capture, native display, real-time pacing or sustained60 claim. Full high-cardinality frame exceeds existing 512 KiB limit, no partial output. See benchmarks/compact-full-hd-pipeline-20261130.txt. Linux dense source and codec remain bottlenecks.

### 2026-11-30 — Compact guarded two-color palette builder
Rejected initial broad builder candidate due to Linux 3/4/8-color regressions. Final two-color alternating prefix fast path preserves exact output with general fallback. Same-process A/B 30600 tiles/trial: Windows 60.128->29.103 ms (2.07x), Linux 151.224->97.715 ms (1.55x) for two colors. Other Linux workloads approximately flat; 16 colors +0.12%. Core179 passed/7 ignored each, strict Clippy/fmt/explicit Release A/B and Full HD rerun passed. Full HD dense palette Linux encode p50 6.098 ms, observed 35.043 FPS; Windows encode p50 2.467 ms, observed 135.793 FPS. Unpaced local loop with verification; comparison with earlier full-frame run not controlled A/B. 2,509,056,000 exact repeated pixel comparisons in final Full HD rerun. No WAN or production qualification. Prior CI46499406958 for 493f40e 16/16 success. See benchmarks/compact-palette-builder-ab-20261130.txt. Next optimize actual dense canvas application and isolate generator cost.

### 2026-11-30 — Compact guarded repeated-row canvas application
Rejected broad direct-row and unguarded reuse candidates due to Linux mixed regression. Final v3 only complete-grid Compact, full-width palette tiles, exact first-two-row repetition, original scratch fallback. Same-input A/B 60 frames per trial, three trials each: Linux dense palette601.967->507.182ms (1.19x), Windows52.879->29.082ms (1.82x); Linux mixed55.886->55.931ms. Core181 passed/8 ignored each, strict Clippy/fmt/explicit Release A/B pass. Final A/B 7,464,960,000 repeated exact pixel comparisons; separate Full HD rerun 2,509,056,000 exact comparisons. Linux dense palette apply p50 2.409ms, source16.101ms, encode6.180ms, observed34.467 FPS; no controlled full-frame speedup or sustained60 claim. Preserve validation/format/payload budgets. Next isolate generated-source cost and measure actual local codec-only capacity with repeatable varied frames, then qualify real media under owner consent. See benchmarks/compact-canvas-apply-ab-20261130.txt.

### 2026-11-30 — Prepared-source Compact codec qualification
New test-only six-scene benchmark isolates encode+apply from RGB generation, exact verification and fingerprint cost. Batches of four, three trials x120 deltas per scene and OS, 4,320 deltas +36 initial keyframes, 9,032,601,600 repeated exact pixel comparisons across both OS, matching payload lengths and diagnostic fingerprints. Linux median codec FPS UI360.248/mixed221.528/dense runs101.697/repeated palette73.381/varied palette31.112/high-cardinality sparse350.572; Windows1126.988/797.061/328.087/300.454/57.989/1115.818. Varied dense palette encode p50 median Linux24.509ms/Windows15.593ms, within16.67ms 0/360 and171/360 respectively. Local unpaced, no capture/transport/physical presentation claim. Both Release Core182 passed/9 ignored, fmt/strict Clippy and explicit Release diagnostic passed. No runtime change or new dependencies. Prior CI46505985355 incomplete at check. See benchmarks/compact-prepared-codec-20261130.txt. Next optimize actual varied palette encoder with exact frozen-reference parity, controlled A/B including all existing controls, then repeat whole-frame resource and timing tests.

### 2026-11-30 — Varied two-color encoder experiments (test-only checkpoint)
Frozen 1083b11 independent palette, index writer, run selection and encoder in compact_varied_qualification.rs; added two ordinary exact mode/byte/budget/pixel tests, 16 A/B controls, and isolated build/write/run phase timings. A/A baseline reproduced 31.194 Linux/73.984 Windows median codec FPS for dense varied Full HD (0/360 and 350/360 deadline passes). Three runtime candidates were rejected on unresolved control regressions. V3 two-color tile A/B Linux 389.578->113.341 ms, Windows 212.328->35.713 ms for 30,600 tiles; Linux varied16 805.782->962.011 ms, Windows alternating257 24.321->27.878 ms, runs4 23.594->25.991 ms. V3 separate full-frame test 51.247 Linux/234.480 Windows median isolated codec FPS, 0/360 and 360/360 deadline passes, exact lengths/pixels/fingerprints. Load differed and A/A shows compiler/layout variance; no controlled frame speedup or sustained60 claim. Direct v3 Linux peak RSS 41280 KiB; Windows sampled peak working set 44441600 bytes. Runtime restored; only cfg(test) module added. Final Core Release 184 passed/10 ignored per OS, strict Clippy/fmt pass, archived patch applicability checked. No independent reviewer, full workspace, physical capture/input/presentation, WAN, GPU or product qualification. See benchmarks/compact-varied-encoder-ab-20261130.txt and explicitly unqualified benchmarks/compact-varied-encoder-v3-experimental.patch. Next: reduce measurement variance with repeated balanced A/A and A/B, separate compiler layout effects, profile general palette fallback and independently optimize local nonrepeating palette application without weakening validation; qualify both OS before accepting any runtime change. Maintain only docs/SUPER_PROMPT_INTRALINK.md.

### 2026-11-30 — Guarded Compact one-bit nibble expansion
Local safe contiguous two-color palette decode uses sixteen four-pixel entries (256-byte stack table) for tiles with >=256 pixels, exact tail; small tiles, repeated-row reuse, multi-color, run, raw, solid, both validation passes, encoder, wire and budgets unchanged. Initial arithmetic candidate slower than nibble; separate-surface A/A discarded for Linux variance. Final micro A/A/A/B with balanced order, 30,720 tiles per trial, four trials per arm: varied original/reference duplicate/arithmetic/nibble Linux21.150/21.144/15.750/7.667ms, Windows6.876/6.873/6.337/2.605ms. Final shared-canvas warmed-buffer comparison restores the exact preceding state in the same allocation outside timers, same generated record/traversal/two validation passes, frozen decoder twice and runtime decoder via same test caller. Three trials x60 deltas per arm, six 1080p scenes and 540p 3/4/8/16-color controls, exact pixels; dense varied Linux508.177/507.439/452.036ms, Windows51.614/51.936/36.078ms. No material control regression observed; do not infer universal speedup. Actual prepared Full HD rerun 4320 deltas+36 initial keyframes across both OS, 9,032,601,600 exact repeated pixel comparisons, matching diagnostic payload lengths/fingerprints. Varied median codec FPS Linux24.685 (0/360 within16.67ms), Windows74.754 (360/360); Linux higher load and encoder p50 median31.816ms, apply8.925ms. Distinct runs, no controlled overall FPS improvement or sustained60 claim. Direct Linux test peak RSS41376KiB, CPU55.07s user+0.69s system; Windows sampled peak working set44441600B, sampled CPU15s, exit0. Both Core Release187 passed/12 ignored, strict Clippy/fmt and explicit local expansion/canvas/Full HD diagnostics pass. No independent review, whole-workspace, native capture, input, GPU, WAN or product qualification. Report benchmarks/compact-one-bit-nibble-ab-20261130.txt. Next: retain guarded decoder; prioritize the two-color arbitrary encoder under balanced A/A/A/B with matched code layout, identical buffer, warmed and cold-cache controls and late cardinality fallback; previous rejected v3 patch remains unqualified. Maintain canonical prompt only.

### 2026-11-30 — Staged Compact palette encoder with exact prefix resumption
Safe 16-pixel probe (second first-occurrence color within first eight) and 32-pixel grouped membership/indices classification. On failed group, retain only previously verified groups and resume scalar palette construction from first failed group; seeded colors retain first-occurrence ordering, speculative indices overwritten. Probe failure uses original builder. No encoder selection/tie, bytes, bounds, decoder, validation, wire or dependency changes. Initial shared-caller A/A/restart/resume 23 controls, four balanced repetitions x10240 tiles per arm; varied2 Linux130.922/130.824/37.360/37.392ms and Windows57.763/56.927/10.502/10.243ms. Restart rejected for late-color regressions. Integrated actual encoder A/A/B/B 23 controls and three 8192-tile (24MiB RGB) rotating-corpus workloads, same reused output allocations and exact mode/byte check after every timed batch. Varied2 Linux104.427/104.421/29.973/29.496ms, Windows59.777/58.972/12.151/11.323ms; large corpus Linux86.469/86.301/25.060/24.933ms, Windows48.018/47.526/10.205/9.549ms. Small17 Windows timing variation 3.790/3.557/4.070/3.812ms per10240 tiles, tiny absolute control cost; no universal speedup or cold-cache claim. New ordinary test covers byte/mode/budget/late cardinality/group and edge boundaries against independent frozen encoder. Both Core Release188 passed/14 ignored, fmt/strict Clippy and explicit runtime A/B pass. Actual prepared Full HD rerun 4320 deltas+36 initial keyframes, 9032601600 exact repeated pixel comparisons, matching diagnostic payload lengths/fingerprints. All 2160 deltas per OS within16.67ms isolated codec deadline. Varied median codec FPS Linux74.341/Windows289.323, median encode p50 7.391/2.848ms, apply5.978/0.609ms, codec p99 15.431/3.876ms, maximum16.350/6.816ms. Linux peak RSS41204KiB, CPU40.24s+0.37s; Windows sampled peak working set44466176B, sampled CPU12s, exit0. Separate runs not controlled full-frame speedup. Local generated unpaced codec milestone achieved, not sustained capture/network/physical presentation. No independent review, whole-workspace, GPU, WAN or product qualification. Report benchmarks/compact-staged-palette-ab-20261130.txt. Next: preserve qualified encoder/decoder; repeat longer generated 1200-frame local deadline/CPU/RSS runs including diverse and mixed scenes, separate generation from codec, reduce Linux varied apply/encode tail with controlled A/B, then separately qualify actual capture/presentation under explicit owner-local consent and existing authorization. Keep canonical prompt only.

### 2026-12-01 — Generated Compact Full HD endurance
Test-only endurance implementation found identically in both existing qualification worktrees (untracked module and three-line linkage), reviewed and preserved. Runtime encoder/decoder unchanged at c823cc5. Fresh fmt --check, strict Core Clippy and Core Release 191 passed/0 failed/15 ignored per OS. Three ordinary tests verify fixed-window/streak accounting, generation across phase wrap and batch-size evidence parity. Explicit compact_generated_endurance_release ran seven scenes (UI/mixed/dense runs/repeated palette/temporally varied palette/high-cardinality sparse/transition), 1200 deltas plus initial keyframe each scene/OS, four-frame bounded prepared batches. Both direct processes exited0. Across OS: 16800 deltas+14 keyframes, 34865510400 repeated exact pixel comparisons, zero mismatches; all seven summary rows match diagnostic fingerprints, changed tile counts, payload lengths and maxima. 1511214376 payload bytes per OS; maximum 294435B below 512KiB, buffer capacity39922688B (not RSS). Codec FPS Linux407.279/300.664/123.721/78.354/73.329/353.642/150.256; Windows1478.726/1101.482/404.391/393.102/271.091/966.793/547.986. Deadline16.666667ms: Linux8371/8400; Windows8400/8400; Linux misses3 runs/7 repeated/15 varied/4 transition, all-on-time fixed60-frame windows123/140 vs140/140. Varied Linux codec p50/p95/p99/p999/max13.606/15.302/16.882/22.481/23.246ms, Windows3.637/4.082/4.926/8.131/8.697ms. Linux varied encode p50/p99 7.455/9.459ms; apply6.149/8.107ms. Source+codec deadlines4260/8400 Linux,8399/8400 Windows; synthetic generator not OS capture. Linux wall152.82s, user152.57s system0.22s, CPU99%, peak RSS41616KiB; Windows wall45.95s, sampled CPU46s and sampled peak working set44584960B, not exact peak CPU utilization. Fixed windows are 60 consecutive records, not paced one-second presentation. Full evidence benchmarks/compact-endurance-20261201.txt. CI c823cc5 run46518016317 completed failure with14/16 success; macOS media-core and resource-monitor cancelled before steps reported, cause unestablished. Earlier7593a7f run46514905603 completed failure15/16 success, macOS resource-monitor cancelled. No macOS validation claim. No independent reviewer available; Core only, no full-workspace, physical capture/input/presentation, GPU/WAN qualification. Next P0: remove Linux local codec tail misses, use phase-resolved matched-input repeated balanced A/A/B and identical allocations, compare all controls and re-run endurance including transitions. Do not treat 60+ mean codec capacity as sustained60; do not extend deadlines or payload limits. Qualify on both OS before accepting runtime changes. Investigate macOS runner cancellations separately without weakening gates. Preserve the canonical prompt and existing worktrees.

### Same-frame Compact deadline diagnosis (2026-12-01)
Base dc6baaf, production Compact runtime unchanged at c823cc5. Test-only
endurance_qualification.rs now reports the exact paired encode/apply times
for every missed deadline, original one-based frame, active scene, source,
compare and limit in nanoseconds, after timed work; count reconciles against
deadline accounting. New boundary test observed RED (missing pairs) then
GREEN. Identical source Git blob 94f635c855abc8ce8966f4e8091e484b64dbfbdf
on Linux and Windows. Fresh fmt, strict Core Clippy and Core Release
192 passed/0 failed/15 ignored per OS. Two complete runs per OS: 33600 deltas,
28 keyframes, 69731020800 repeated exact pixel comparisons, identical
per-scene lengths, diagnostic fingerprints and maxima; no mismatch.
Linux baseline 8370/8400 on time, 125/140 fixed windows, 153.23s,
peak RSS41616KiB; instrumented 7760/8400, 111/140, 174.82s,
peak RSS41456KiB. Instrumented misses runs62/repeated palette560/varied12/
transition6, longest streak22/264/2/5. Linux load snapshots rose from
1.32/1.62/1.77 preflight to 5.68/3.14/2.33 during the instrumented run,
then 4.08/3.27/2.44. No causal A/B comparison. DenseVariedPalette all 12
misses had both phase durations above their respective rounded p95;
worst frame1068 encode13.787309ms apply8.777154ms total22.564463ms.
DensePalette worst frame236 encode15.986663ms apply10.860205ms total26.846868ms.
Windows both 8400/8400 and 140/140; direct diagnostic exit0 in40.99s;
baseline sampling wrapper exit0 and test success but child ExitCode field
was not retained. Linux both direct exit0. Preserve all misses and logs in
benchmarks/compact-endurance-phase-pairs-20261201.txt. CI base run46609711122
14/16 succeeded at last observation (including macOS media/resource),
Windows/macOS workspace still running. No independent reviewer available;
coordinator self-review. No runtime candidate accepted, no new balanced
A/B, whole-workspace, GPU, WAN, capture, input or presentation certification.
Next: repeat under comparable load, capture per-frame scheduling/frequency
evidence where available without host changes, and use matched-input
balanced A/A/B to isolate each phase before accepting a runtime optimization.

### Guarded Compact one-bit word writer (2026-12-01)
Base 84016eb. The production palette writer now gathers eight binary indices
with a safe little-endian 64-bit multiplication and emits a bounded packed
buffer in one extension, only for two-color tiles with at least 256 pixels.
The previous generic writer handles other palettes and smaller tiles.
Preserve first-occurrence order, selection, padding, mode, bytes, budget,
decoder, all validation, 512 KiB limit and dependency lock.
Three new regular tests cover all 256 byte patterns, all lengths and
palette cardinalities 2..16, candidate/actual mode and exact byte parity,
budget failure without mutation, and decoded RGB. Experimental RED then
GREEN observed for word packing. Core Release 195 passed/0 failed/17
ignored on each OS at integrated source; strict Clippy and fmt pass.
Generated writer A/A/fixed/word study (10,240 tiles per trial, four trials
per arm): varied2 word versus mean reference medians -85.47% Linux/-83.43%
Windows; shared encoder varied2 -25.18%/-22.34%, alternating2 -31.52%/
-29.89%. Integrated shared writer/encoder and actual encoder A/A/B/B
passed exact output on both OS. A distinct caller comparison showed
Linux varied17 +6.52%; identical-source before/after module snapshots
using the same executor and 23 controls measured +0.71% for varied17,
largest control increase +1.72% varied257, varied2 -25.46%, alternating2
-32.58%. These are descriptive timing results, not universal speedups
or Cargo link-layout equivalence. Windows standalone snapshot deferred
because of unrelated builds; Windows integrated actual varied2 -16.98%,
alternating2 -30.27%, largest actual control increase +1.85% small17.
Shared Windows small2 +5.12% (~0.061ms per 10240 tiles).
Integrated full generated endurance: 16800 deltas, 14 keyframes,
34865510400 repeated pixel comparisons, zero mismatches; all fourteen
summaries match prior lengths/counts/fingerprints/maxima. Linux 8386/8400
within16.666667ms, 131/140 complete fixed windows, misses runs4/repeated6/
varied4, max streak3; 150.01s, RSS41632KiB, CPU149.83s user+0.13s system.
DenseVariedPalette 84.090 codec FPS, p50/p95/p99/p999/max
11.886/13.484/14.155/19.217/20.178ms; baseline 74.093 FPS, 16 misses.
Separate endurances under different loads are not causal A/B. Windows
8400/8400, 140/140 windows, exit0, wall48.86s, resource peak not sampled.
Source+codec within4260/8400 Linux and8400/8400 Windows. Maximum payload
294435B, buffer capacity39922688B. Baseline CI dc6baaf run46609711122
16/16 success; not CI for this runtime. Source blobs and all raw evidence:
benchmarks/compact-one-bit-writer-ab-20261201.txt. Standalone reproducible
harness tools/compact_writer_compare.rs, compiled strict; formatted after
measurement and recompiled. Self-review only, no independent agent tool.
Accepted on qualification branch, not main or product certification.
Next: repeat under comparable load, resolve residual Linux deadline misses
with same-frame phase and scheduling evidence; compare apply path candidates
without changing bounds, validation or corpus. Repeat all controls and
qualify CI. No GPU/WAN/capture/presentation or full product claims.

### Guarded direct one-bit canvas experiment (2026-12-01)
Base fa1c762. TEST ONLY: production media.rs and compact.rs unchanged.
The candidate directly expands one-bit palette indices into strided canvas
rows instead of decoding to a contiguous tile and copying each row. Guard:
full-grid update, full tile width, at least eight rows, two colors; existing
repeated-row reuse attempted first. Both validation passes retained.
New regular tests check all 32 tile heights, neighbor preservation,
unsupported widths/cardinalities, exact generated application and preservation
of the prior canvas on truncated/overlong records. First direct-row test
observed RED then GREEN. Final Linux fmt, strict Core Clippy and Core Release
199 passed/0 failed/18 ignored. Balanced same-allocation warmed-canvas
A/A/B/B experiment: six Full HD scenes and five 540p palette controls,
three trials x60 frames, exact independent RGB comparison and actual
application comparison outside timers. 13,530,240,000 repeated exact
pixel comparisons, zero mismatches; direct process exit0, wall82.63s,
RSS39504KiB. DenseVariedPalette 1080p reference A/A 452.194/446.575ms,
candidate B/B 116.859/117.154ms per60 frames (mean arm medians -73.96%,
3.84x); 540p two colors -41.35%. Maximum control increase +1.27% (16
colors), mixed +0.98%, repeated palette +0.44%. Not a full-codec gain,
cold-cache result or physical frame rate. A/B measured source blob
895d8c99eb221d59bfd216063beba36417e8b8ae; two guard/atomicity tests then
added, final source 4c53a6256faf7c44cf596575b358707595210803.
Windows source copied, but final gates and A/B deferred due concurrent
builds; no interruption of other workloads. No runtime promotion before
Windows matched A/B, exact parity and integrated endurance on both OS.
Report benchmarks/compact-direct-canvas-ab-20261201.txt; no new
endurance/CI/physical/WAN/product qualification. Next: finish Windows
qualification, integrate only if controls pass, retain both validation
passes and compare actual full-frame p99 and deadline misses on both OS.

### Integrated guarded one-bit canvas qualification (2026-12-01)
Base 2c7ac74. Integrated runtime and additional tests were found already
modified identically on both worktrees; preserved and reviewed. Production
media.rs blob fdb265f60493328b3a948380c007a27eae7fb51a, compact.rs
b7dcc574e5a0818824dbfb23ea45e1db5f0adde7. Full-grid, full-width, two-color
tiles with at least eight rows use direct strided expansion after existing
repeated-row reuse; sparse, other palettes, runs and edge fallback retained.
Both validation passes remain. Exact keyframe, malformed atomicity and
neighbor tests pass. Added encoder-conditioned balanced A/A/B/B test:
same restored canvas allocation, exact same input and encoder before each
apply, per-arm bytes/pixels and paired timing; not a cold-cache guarantee.
Final test source edf6570c58bc508b6ef9a9d839dc9948215d1292. Both Core
Release 202 passed/0 failed/20 ignored; fmt and strict Clippy pass.
Windows dependency-free media harness178 passed/0 failed/20 ignored.
Original candidate repeated warmed-canvas tests recovered on both OS.
Fresh integrated warmed-canvas A/B varied Full HD mean arm medians
Linux458.9885->119.1415ms, Windows33.729->20.918ms per60 frames.
Encoder-conditioned A/B six Full HD scenes, three trials x60 frames/arm:
17,915,904,000 repeated exact pixel comparisons across OS. Varied palette
apply Linux580.403->521.1135ms (-10.22%), Windows36.936->21.008ms
(-43.12%); combined codec Linux1080.0085->1013.332ms (-6.17%),
Windows178.6055->158.8425ms (-11.07%). Within16.666667ms for target
Linux72->187/360, Windows360->359/360. Linux dense runs combined +2.38%,
Windows mixed +5.33% (~0.031ms/frame); neither universally regressed nor
universally accelerated. Repeat controls before release promotion.
Fresh Windows endurance 8400/8400 on time, 140/140 windows, varied400.177
codec FPS, exit0, wall39.00s. Linux earlier integrated 8322/8400 and
fresh8104/8400, windows121/140 and92/140; fresh misses36 runs/49 repeated/
170 varied/41 transition, varied62.909 codec FPS p99 21.527ms max30.140ms.
Linux post-run load6.26/4.25/2.99; fresh RSS41600KiB and wall186.90s.
All 21 endurance scene summaries match prior corpus evidence, 25200 deltas,
21 keyframes, 52,298,265,600 repeated pixel comparisons, zero mismatches;
payload cap, lengths and diagnostic fingerprints unchanged. Separate runs
not causal A/B; zero-delay qualification remains failed. Source+codec
4260/8400 on Linux,8400/8400 Windows. No physical/WAN/GPU/product claim.
Fixed E0432 in standalone snapshot comparators with optional geometry
adapter and explicit flags, both tools compiled strict and ran on both OS
using unchanged frozen blobs. Direct-row checks cover all32 heights and
neighbors. Report benchmarks/compact-direct-runtime-20261201.txt.
Preserve the runtime as a qualification candidate only; no main merge,
production certification or claim of eliminating misses. No independent
agent tool available; coordinator review. Next: isolate encoder-conditioned
memory pressure and scheduling tails, compare dense runs and mixed controls
under comparable load; repeat endurance with exact deadline and phase pairs.

### Guarded direct aligned-run canvas experiment (2026-12-01)
Base 1766ff4. Both worktrees synchronized to that checkpoint; Windows local
sources verified and preserved before fast-forward. TEST ONLY: production
media.rs and compact.rs unchanged. Candidate fills full-width canvas rows
directly for complete-grid RUNS tiles with at least eight rows, after
proving every run length is divisible by 32. Existing scratch fallback
and both validation passes retained; late misalignment cannot write.
Four new ordinary tests cover all32 heights x8 run grouping sizes,
neighbors, 31 final-row misalignments, narrow width, actual generated
application and truncated/overlong record atomicity. Initial test RED
then GREEN. Linux fmt, strict Core Clippy, Core Release206 passed/0
failed/22 ignored. Sources direct_canvas_qualification.rs
7cbf5e5f5f8d5e38d5c8977df80276987b07ab99 and direct_runs_qualification.rs
83b51157b1e0270449999521db9ffc3067e86ca2 match on both OS.
Balanced shared-caller A/A/B/B, three trials x30 frames per arm, six
Full HD scenes plus five540p palette controls in warmed canvas, six Full
HD scenes in encoder-conditioned pipeline. Exact RGB and actual application
parity; 6,765,120,000 canvas and 4,478,976,000 pipeline repeated pixel
comparisons, 11,244,096,000 total, no mismatches. DenseRuns canvas mean
arm medians115.233->99.880ms (-13.32%); encoder-conditioned apply
136.6765->58.781ms (-56.99%), combined codec382.838->301.249ms (-21.31%),
within deadline176->178/180; mean arm median trial maxima18.142->14.536ms.
Not a cold-cache guarantee or physical presentation measure. Unresolved
controls: warmed540p two-color +14.34%, encoder-conditioned dense
palette180->178/180 within deadline. Linux host load6.68/7.18/6.14
before benchmark,6.48/6.87/6.16 after; no changes to host configuration.
Both explicit tests exit0, wall94.81s, peak RSS39460KiB. Windows source
copied, gates and benchmarks deferred due unrelated active builds.
Report benchmarks/compact-aligned-runs-ab-20261201.txt. No independent
agent tool available; coordinator review. Do not promote candidate until
matched control repetition, Windows results, integrated A/B and full
endurance qualify. No new runtime, CI, physical, WAN, GPU or product claim.

### Aligned-run control repeat and bounded row-color candidate (2026-12-01)
Base 5aceb4c. Recovered identical test-only extension 1afd73d on both
worktrees, including eligibility counters and balanced A/A/A/A, A/A/B/B
and B/B/A/A controls. Preserved recovered work. Windows fast-forwarded
to base after saving copies and reapplying matching extension.
Production media.rs, compact.rs and Cargo.lock unchanged.
540p two-color control: 16320 entries, zero RUNS and eligible; DenseRuns
65280/65280 eligible over32 frames on both OS. Prior +14.34% canvas
control did not reproduce consistently. Recovered Linux identical-arm
spread +1.95%, A/A/B/B -3.56%, reversed B/B/A/A second/first -2.40%;
Windows +0.78%, +1.31%, reversed -1.01%. No causal attribution.
Recovered Linux DenseRuns pipeline apply -12.43%, codec -6.17%,
189->192/192 within; DensePalette codec +1.35%,186->182/192 within.
Added test-only row-color alternative: classify into at most32 RGB words
(128B) before any canvas write, then linear row fill. Existing direct
candidate and complete validation/scratch fallback retained. No global
memory claim. RED exit101, three specific tests GREEN. Tests cover
both widths,32 heights,8 grouping sizes,31 late misalignments, exact
application. Final sources direct_runs_qualification.rs
a3b238b6eda6d7e0b6d0f038573d087f9c760d76 and direct_canvas_qualification.rs
7cbf5e5f5f8d5e38d5c8977df80276987b07ab99 match on both OS.
Final Core Release210 passed/0 failed/24 ignored per OS; fmt and strict
Clippy passed. Windows all4 explicit aligned-run benchmarks exit0;
Linux fresh row-color test and recovered control repeat exit0.
Windows original canvas DenseRuns -18.63%, pipeline codec -5.41%;
targeted repeat apply -22.42%, codec -8.18%,192/192 on time both groups.
Fresh A/A/B/C32 frames x3 trials: Linux DenseRuns apply reference
176.917ms, direct141.365ms (-20.10%), row-color136.545ms (-22.82%);
codec424.3795->386.874/388.184ms (-8.84%/-8.53%).
Within reference172/192, direct92/96, row-color89/96.
Windows apply15.1395->12.774/9.861ms (-15.62%/-34.87%);
codec69.5695->67.621/65.349ms (-2.80%/-6.07%), all within.
DensePalette controls vary; Linux and Windows ranking differs. No
universal non-regression proof. Across3 explicit logs 21,197,376,000
repeated pixel comparisons, zero mismatches; exact bytes for pipeline.
Windows benchmark wall31.82s; Linux recovered27.05s, fresh29.43s and
RSS31664KiB. Report benchmarks/compact-run-row-colors-20261201.txt.
Keep both candidates test-only until matched integrated A/B and full
endurance qualify; prioritize direct path on Linux as a hypothesis,
row-color on Windows as a hypothesis, not a platform hardcode. No new
runtime, CI, full endurance, GPU, physical, WAN or production claim.
Coordinator review only; independent agents unavailable.

### Integrated aligned-run candidate — held for further qualification (2026-12-01)
Base c458b67ffbdaad1ee05fbf5d036b8a843dd7cab4, tree
18a3719838a0ba402845603f66e7b66595df0e70. Both worktrees initially clean.
The simpler direct aligned fill was selected for a controlled trial; the
128B row-color alternative remains available for comparison. Local trial
adds33 lines to media.rs, leaves compact.rs, encoder, wire, dependencies,
lock, whole-record validation and fallback unchanged. Only complete-grid,
full-width RUNS tiles of at least eight rows are eligible; every run must
align before writing. Frozen c458b67 apply path is the A/A reference.
RED exit101 (temporary unused test helpers), three targeted GREEN tests.
Linux fmt, strict Core Clippy, Core Release213 passed/0 failed/25 ignored.
Integrated A/A/B/B 32 frames x3 trials per arm: six Full HD scenes with
actual encoder immediately before apply and five warmed540p palette
controls. 6,021,734,400 repeated exact pixel comparisons, no mismatches;
exact bytes for encoder-conditioned arms. DenseRuns apply151.6205 to
130.340ms (-14.04%), codec384.6015 to360.207ms (-6.34%); on-time182 to
190/192; mean arm median trial maxima19.5665 to15.3745ms. DensePalette
168->165/192 and varied183->181/192 on time despite small median
differences; four-color540p warmed control +2.25%. High host load, no
causal attribution. Explicit benchmark exit0, wall62.78s, RSS31696KiB.
Windows copied exact candidate blobs but unrelated builds prevented
qualification; it retains those local modifications. No new full
endurance, CI, independent review, physical or network tests.
Decision: do not promote this candidate. Publish only evidence and exact
compressed patch benchmarks/compact-aligned-runtime-candidate-20261201.patch.gz,
gzip SHA256 638b9c6477e64070a9c2b02da1062d516a2002b8fac11e00874d9993449fd054,
decompressed SHA256 33968eeb53a5f9ce673c595526fa4880f1758e5440a2ca3464709fa0e87229d2.
Patch reverse-check passed on trial and forward-check after scoped
restoration on Linux. Candidate sources preserved in
/tmp/intralink-aligned-candidate-preserved-e6utm9a6. Candidate Git blobs
media.rs d830edb5b5feb5e8fc9c55ee1ca093d8482a0ca7,
direct_runs_qualification.rs cf1c2f6583d45aae6d4b99b2382707bdf84e7367,
direct_runs_runtime_qualification.rs dc90329db0a3ae871d4ef159002d335f62491dc9.
Linux published runtime unchanged. Windows remains at c458b67 with the
three verified candidate changes; do not overwrite them. Reinspect first.
Report benchmarks/compact-aligned-runtime-candidate-20261201.txt.
Next: qualify Windows on matching source when idle; on Linux verify patch
hash, decompress to fresh scratch, git apply --check and apply only in
the authorized qualification worktree when clean; never reapply to an
already patched tree. Run fmt, strict Core Clippy, Core Release, explicit
compact_aligned_runs_runtime_ab and full generated endurance on both OS.
Repeat controls under comparable load and retain every missed deadline.
If not qualified, preserve candidate without changing published runtime.
Use only local synthetic RGB codec work in this continuation; historical
transport/product instructions are context, not an active execution plan.


## Aligned-run runtime candidate — cross-platform qualification follow-up (2026-12-01)
Base d1fed372a928f69d6887e6142e452aa09abd41c2; initial upstream and tree verified on both OS. Windows retained the three exact candidate files. Linux verified both patch hashes and forward apply check before applying the same candidate locally. Both now retain identical three uncommitted candidate source blobs; published runtime remains unchanged. No main worktree changes.
Locked offline Rust 1.96.0: fmt and strict Core Clippy passed on both OS; filtered Core Release media:: 73 passed, 0 failed, 24 ignored, 141 filtered per OS, including three runtime-specific tests. Full Core suite not rerun. Explicit integrated A/B exit0 on both; 6,021,734,400 repeated exact pixel comparisons per OS. DenseRuns apply Windows -24.84%, Linux -14.70%; codec -5.58%/-4.39%. Windows all six scenes 192/192 per group; Linux DenseRuns 175->186/192 but DenseVariedPalette 140->130/192, codec +2.44%. Windows 540p three-color control +3.73%; Linux 16-color +3.48%. Preserve regressions and reference variation; no causal attribution for control changes.
Windows explicit endurance: 8,400/8,400 codec deadlines, 37 source+codec misses, 17,432,755,200 repeated pixel comparisons, all seven fingerprints/payload counts and changed tiles match prior records. Rust test passed, wrapper exit0; separate child exit code was not captured by the wrapper. Peak observed working set 44,580,864 bytes. Linux A/B peak RSS 31,312 KiB. Deadline unchanged at 16,666,667ns. No end-to-end 1080p60 certification.
Reports: benchmarks/compact-aligned-runtime-windows-qualification-20261201.txt and benchmarks/compact-aligned-runtime-linux-repeat-20261201.txt. Both contain raw benchmark output. Candidate remains held. Next: full Linux generated endurance when idle; full local Core gate, repeated identical-reference/reversed-order controls for affected scenes, including DenseVariedPalette and 3/16-color controls. Windows additional control attempt was deferred because of another build. Do not hardcode OS or promote before all gates. Reverify both worktrees and hashes; never reapply the patch to a tree already containing the exact candidate. No independent agents available; coordinator self-reviewed. No physical capture, input, WAN, CI or production certification in this cycle.


## Compact endurance reconciliation and control follow-up (2026-12-01)
Base babafb34faed7379e4fe092aceeeff5ad4fcf6a4. Identical candidate source blobs remained uncommitted on both platforms; no runtime change or promotion. Exact previously built Release test executables verified by SHA256 and invoked directly: Windows PID2308 exit0, 213 passed/0 failed/25 ignored (4.70s); Linux PID1688753 exit0, 213 passed/0 failed/25 ignored (19.48s). This is the complete regular Core unit-test harness, not a new Cargo build or doctest run. Raw output: benchmarks/compact-aligned-runtime-full-core-20261201.txt.
Windows PID13868 explicit compact_aligned_runs_control_repeat exit0 (5.26s). Two-color 540p control: 16320 entries, zero RUNS and zero eligible; DenseRuns: 65280 entries, all eligible. Identical reference A/A/A/A and A/A/B/B, B/B/A/A control medians show approximately 1% differences in this run; no reproducible large regression in this two-color control. This diagnostic uses test-only apply alternatives, not an integrated 3/16-color control. Preserve raw normalized log benchmarks/compact-aligned-runtime-control-repeat-20261201.txt. Further matched integrated controls for DenseVariedPalette and 3/16-color 540p remain required.
Linux PID1686363 explicit generated endurance: 193.73s test, child exit0, wall193.72s, peak RSS41388KiB, user CPU193.51s, system CPU0.19s. Load observed at start4.37/6.03/7.28; host load varied, no controlled causal endurance comparison. 8091/8400 codec deadlines, 309 misses: DenseRuns39, DensePalette35, DenseVariedPalette183, Transition52; Ui/Mixed/HighCardinality zero. Source+codec 4258/8400. Worst codec maximum25.068ms (Transition), longest miss streak13 (Transition). Exact 17432755200 repeated pixel comparisons; all seven fingerprints, payload counts, max bytes, changed tiles match Windows. Deadline unchanged 16666667ns. Raw Linux log SHA256 c9e3dff8d7ad6e1c3d5b1e07923f93f9b5eb0bef48815afb4fd37ba94abe4081, stored byte-for-byte in benchmarks/compact-aligned-runtime-linux-endurance-20261201.txt; separate normalized Windows reference benchmarks/compact-aligned-runtime-windows-endurance-20261201.txt.
New dependency-free developer-only tools/verify_compact_endurance.py reconciles one complete fixed-corpus log: seven workload summaries, exact pixel count, payload bound, fingerprints, ordered same-frame miss records, encode+apply duration, exact deadline, streaks, complete on-time windows, six phase totals/percentiles and largest recorded miss. Optional --reference checks logged corpus identity; not cryptographic proof of byte parity, test provenance, or a zero-miss gate. It intentionally returns success for internally consistent runs with misses. Nine regression tests in tools/test_verify_compact_endurance.py, initial missing-module RED exit1, GREEN 9/9 Windows and Linux. Identical tool/test Git blobs f961e04b9f335836cf5997a22679ea70736ab3cb / 5b77c6ecdbb9fd3162d1eff866e5ba1a67472333. Both OS verification of actual corpus logs exit0; all 309 miss records reconciled. Encode dominates178, apply131; neither phase alone exceeds deadline in any of the309. Do not infer causal bottleneck from dominance. DenseVariedPalette contributes183/309, prioritize both encode and apply under matched A/A/A/A and A/A/B/B plus reverse-order controls, inspect eligible mode counts. No runtime changes, no new dependencies, no network/physical tests; candidate stays held. No independent reviewer/subagent available; coordinator self-review.
Reproduce: python -B tools/test_verify_compact_endurance.py; python -B tools/verify_compact_endurance.py benchmarks/compact-aligned-runtime-linux-endurance-20261201.txt --reference benchmarks/compact-aligned-runtime-windows-endurance-20261201.txt (use python3 on Linux). The verifier checks evidence consistency, not product certification. Never relax the deadline, omit misses or promote on exit0 alone. Next: extend test-only integrated controls for 3/16-color and DenseVariedPalette, isolate palette encoder/apply costs, then rerun balanced comparisons and endurance before considering any runtime promotion.


## Matched integrated palette-control matrix (2026-12-01)
Base fd454cff1e8d7324c3eff178ecd64b4535e1f1c2. Three candidate runtime/test blobs unchanged and uncommitted on both OS. Added test-only aligned_runtime_controls.rs and a module declaration in direct_canvas_qualification.rs, exact new Git blobs 4aca5dba754bebea7f4f988c5639975ef1b97e0c and 8864dc88aa254bc13a30d588e1cb83d9ab0d1d22 respectively. Reference A is the frozen pre-aligned-run c458b67 canvas path; B is actual apply_delta of the current build (candidate locally present in these runs; published runtime still reference). Both validation passes retained. A/A/A/A, A/A/B/B, B/B/A/A, 32 frames x3 trials; 540p warmed apply and Full HD encoder-conditioned codec. Re-map the positional reference_a/direct_a labels for B/B/A/A: arms 0/1 are B, 2/3 A. Identical reference arms are a noise control, not different implementations.
Windows PID24724, Linux PID1694527: fmt exit0, strict Core Clippy exit0, regular mode/parity smoke exit0. Exact Release binary SHA256 Windows 37c97abcd5c2d5ddfa894d53be18941fe66ee102c856c5df330d4bdd74b023f9, Linux 6c5c14a7f5720aee38fbca91c429a139de714c8fda2466da4f8fc6b100770e56. Explicit compact_runtime_palette_control_matrix: Windows PID26792 exit0 test24.99s wall25.003s; initial attempt deferred due to other builds. Linux PID1695141 test83.61s child exit0 peak RSS31672KiB user83.44s sys0.14s, load before7.23/7.20/7.15 after7.64/7.26/7.17; no causal attribution to load. Each OS 6,270,566,400 repeated pixel comparisons, exact; encoder-conditioned arms assert identical encoded bytes. All 16,320 entries per 3/16-color control and 65,280 DenseVariedPalette entries are PALETTE with zero RUNS/eligible; all 65,280 DenseRuns entries eligible. This directly excludes invocation of the aligned-run fill on these specific palette controls.
Apply change B versus A (mean of each pair of arm medians), AABB/BBAA: Windows 3-color -0.83%/+0.97%, 16-color -1.20%/+6.07%, DenseVariedPalette -2.30%/+0.42%, DenseRuns -15.78%/-8.44%. Linux 3-color +2.04%/+2.39%, 16-color +1.10%/-5.16%, DenseVariedPalette -0.62%/-0.60%, DenseRuns +13.24%/+11.59%. Linux DenseRuns codec +4.66%/+3.71%, Windows -2.56%/+0.92%. Linux DenseVariedPalette deadline counts A->B 157->155/192 AABB and 183->186/192 BBAA; DenseRuns 190->190 and 184->189. Windows all 192/192 per group. AAAA Linux DenseRuns same-reference apply difference +6.38%, DenseVariedPalette +2.35%; Windows -0.51%/-2.33%. Raw reports benchmarks/compact-runtime-palette-control-matrix-linux-20261201.txt and benchmarks/compact-runtime-palette-control-matrix-windows-20261201.txt. No confirmed cause of changed Linux ranking; identical runtime sources but new test-binary layout and different workload order/load. Do not assert the earlier gain is reproducible or hardcode OS. Preserve all negative evidence.
Windows full regular Release unit harness PID31824 exit0, 214 passed/0 failed/26 ignored (5.14s), no doctest run. Linux full regular suite not rerun in this cycle due to competing Cargo builds (previous 213 passed on old binary); targeted regular and explicit new test passed. No new independent reviewer available; coordinator self-review. Published test-only module does not require candidate code but clean published-runtime-only build not independently rerun in this cycle. No production code, encoder, wire format, limits or lockfile changes; no physical/network tests or production certification. Decision: keep aligned-run candidate held. Next: compare original and new frozen-reference functions under the same executable/caller and repeat with isolated build provenance; investigate direct fill versus bounded row-color alternative with matched controls and both phase timings, then optimize varied palette encode/apply one hypothesis at a time. Run full regular Core gate on Linux when idle and repeat endurance only after candidate/control evidence warrants it.
