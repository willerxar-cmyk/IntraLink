# Unified Windows CLIENT dashboard (preview)

The Windows CLIENT now has a single local window and a single vault unlock for independently approved screen and input/2 services. The BASE may use the unified control window described in [UNIFIED-CONTROL.md](UNIFIED-CONTROL.md).

On the CLIENT, using an existing verified inbound pairing and actual private IPv4:

    intralink client-desktop --controller base --bind CLIENT_PRIVATE_IPV4:45100 --input-port 45101 --entry-portal full

On the BASE:

    intralink control-desktop --choose --input-port 45101

The saved BASE outbound route must identify the screen port. The separate input port is a session-only route override; both transports pin the same existing identity. Choose the codec and view protocol options that both endpoints explicitly support. The combined CLIENT supports the existing fixed/adaptive/negotiated/bounded software view profiles and concrete snapshot/WGC/WGC-GPU backends (subject to the build's native capabilities). Defaults: Compact, 1080p ceiling, 60 FPS ceiling, adaptive JPEG quality ceiling 75, 300 seconds. The existing separate capture calibration/Auto and pipeline paths remain available via share-desktop. No new ALPN or wire format.

## Local approval and operation

One local interactive terminal is still required to unlock the vault and select the existing BASE by name. The combined command reserves both screen and input lanes read-only for its entire lifetime. A visible topmost dashboard displays the full pinned BASE identity, primary display geometry and separate UDP routes/profile. Both permissions start OFF; no endpoint, screenshot, input injection or portal is created during review. Choose ALLOW SCREEN, ALLOW INPUT or both, then START APPROVED SERVICES. Each action requires a complete focused local click. Cancel, Escape, close, minimize or review timeout prevents startup. Only the explicitly selected listeners are created, and only after the stop-only phase has been presented.

After startup there is deliberately no start/re-authorize action in the same window. An already authorized remote input session must not be able to add a new screen/input permission through dashboard clicks. Reopen the command and perform a new local review for a new session. STOP SCREEN and STOP INPUT act independently; STOP ALL, Escape, close or minimize stop both. A listener accepts at most one pinned approved BASE with the existing bounded acceptance/session deadlines. A failed lane is reported without silently reopening it. Input ACTIVE is distinct from connected but inactive; its existing ordered native sink acknowledges only accepted records. The native sink releases only owned held input on stop/failure, before independent network cleanup. No service, elevation, hook, background capture without a visible approved indicator, or new persistent grant is introduced. As with other remote-control previews, use a nonsensitive, attended desktop and trusted private LAN; remote OS-wide control is not a sandbox.

## Monitor and capture boundary

Initial combined-host support is limited to exactly one physical primary monitor. Read-only primary observation, physical bounds, and the complete existing native capture identity (monitor ID, name, size, origin and rotation) are checked against local approval. Both capabilities target that same primary; the UI checks the observation/identity every 500 ms and before activation, and the screen worker also checks primary metadata and the existing capture identity. Geometry mismatch or a failed query stops instead of silently switching the capture/control target. This is local correspondence, not an authenticated cross-channel monitor binding. The BASE still needs its explicit same-primary verification for direct video control because existing screen ALPNs do not carry the source monitor identity. Physical hotplug/rotation/scale acceptance remains open.

The screen lane uses the existing HostDisplay/HostCapture, Encoder, adaptive quality and resolution policies with bounded one-request transport demand. Capture and encoding are constructed on a blocking worker only after the authenticated media request; the native input sink and owner dashboard stay on their creating UI thread. The screen worker checks a visible-window and one-second UI-pulse lease before capture, through native checks and before publishing a result. STOP SCREEN signals cancellation before joining; no deliberate new capture publication after the stop checks. The native OS capture call cannot necessarily be preempted, and in-flight QUIC frames may already have been sent. Input stop discards unaccepted deliveries, releases native held input, then independently joins/closes network work without blocking the screen UI loop. Stopping either lane never grants or automatically activates the other. Shutdown signals both before joining. No measured 1080p60/latency or native simultaneous capture/injection certification.

Validation uses a real native dashboard with generated states and real pinned same-identity QUIC loopback workers; the screen fixture uses generated RGB pixels and the production software encoder, not captured desktop content. Input uses only Activate/Heartbeat/Deactivate records, which have no native injected payload. The tests verify both stop orders and continuing work on the other lane, not actual human mouse/keyboard input or a physical remote device. See benchmarks/kvm-unified-client-20261128.txt. Windows only for this integrated CLIENT; Android and Linux retain existing commands/UI. Multi-monitor, authenticated screen/input binding, terminal-free onboarding, multi-CLIENT integrated viewer and physical qualification are still pending.


## Authenticated display binding (2026-11-28)

Current Windows unified BASE/CLIENT supports explicit `--bound-display` on both endpoints, requiring v13 bounded video and input/3 with one fresh pinned display assertion. Direct visual control no longer requires manual matching in this mode; independent local approval and explicit ARM INPUT remain mandatory. Previous modes unchanged. See [DISPLAY-BINDING.md](DISPLAY-BINDING.md) for exact wire, trust boundary, safety and evidence; physical acceptance and other platform/multi-device workflows remain open.
