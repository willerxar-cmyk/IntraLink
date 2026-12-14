# IntraLink

**One workspace. Your devices. Direct, authenticated connections.**

IntraLink is an independent Rust remote-access project designed for a single controller, several computers, and optional host/controller roles on the same device. It uses Iroh QUIC with pinned device identities, without a mandatory account, directory or commercial relay.

[Download desktop release](https://github.com/willerxar-cmyk/IntraLink/releases) · [Quick start](#quick-start) · [Security](docs/SECURITY.md)

> **IntraLink 0.23.0 (Windows x64, Linux x86_64 X11, and Android 12L+ preview).** End-to-end authenticated QUIC (`iroh 1.5.0`) with `#![forbid(unsafe_code)]` across core/transport/vault/application crates, Argon2id + ChaCha20Poly1305 (`ILVAULT2`) local identity encryption, encrypted vault backup/restore, hardened IP/DNS route and saved HTTPS Rendezvous origin validation, unified >= 3.20:1 sRGB active control contrast, 60 FPS high-resolution WGC pacing, adaptive `MotionPolicy` (~24 Mbps soft target with automatic lossless `Compact` base recovery), and an optional embedded Authenticode certificate-entry check (`--require-signed`). Screen and input permissions remain strictly independent and session-scoped.

## What works today

| Capability | Status |
|---|---|
| Direct encrypted QUIC, pinned identities, encrypted local vault | Implemented; automated and loopback tests |
| Manual pairing, signed invitations, local grant revocation | Implemented |
| Windows screen-view host and viewer | Preview; generated-window native and loopback validation |
| Software Compact/Tiles/JPEG, 540p–1080p, up to 60 FPS target | Implemented; no NVIDIA codec required |
| Workspace with up to eight independent device slots, fullscreen, overview | Preview; three-host loopback validated, physical device matrix open |
| Adaptive resolution/quality and explicit bounded profile negotiation | Implemented in supported matching wire profiles |
| Input-only mouse, keyboard, wheel, up to eight hosts | Experimental Windows preview; focused pad, explicit F-key or spatial zone switching, physical acceptance open |
| Seamless physical desktop edge switching and simultaneous Hybrid control | In development; not a global hook or unattended control |
| macOS, Wayland and iOS host/controller adapters; Android system-wide input | Not qualified or distributed as supported capabilities in this release |

The Windows portable build uses optional WGC/D3D11 capture and scaling; the software codec does not require CUDA, NVENC or a dedicated NVIDIA card. The scalar CPU codec path remains separately tested. No background service, unattended control, arbitrary shell or automatic firewall changes.

## Choose your device role

- **BASE** (`controller`) on desktop can request screen viewing or input. In the Android preview, BASE is for connection tests.
- **CLIENT** (`host`) is where you decide what to share and can stop sharing. On an Android CLIENT, input stays inside the IntraLink test canvas.

In desktop-preview builds, the [guided launcher](docs/ONBOARDING.md) opens a role chooser for a new profile or an unlock screen for an existing one. You can choose a role without sharing a display. In the standalone chooser, hovering only highlights a role. Choosing a role, unlocking a profile or selecting a paired device does not approve a session. Screen sharing and input each need fresh approval on the CLIENT.

### Pairing and session status in current source

- **Paired** means the device is saved. It can still be offline. Check the active session to see what is being shared.
- An Android public connection card or its QR code contains a device ID but no password or access permission. Verify the full device identity independently. Before sharing logs or screenshots with support, remove device IDs, connection cards, QR codes and invitation codes.
- On Android, the public BASE QR description names **Copy BASE connection card** as an alternative to scanning. The signed pairing QR description names **Copy signed code**.
- **Code display** counts down how long the code stays visible. **Invitation lifetime** starts when the invite is created. The countdown alone cannot tell you whether the invite is still valid. The signed code notice says that closing the page neither cancels an issued invite nor revokes a saved pairing.
- In the [screen-only overview](docs/WORKSPACE.md#screen-only-overview-labels), **NO FRAME AVAILABLE** means the card has no image to show. **LAST FRAME / NO NEW SAMPLE** marks an older thumbnail. A **LAST FRAME** banner over the viewer image carries the same warning.
- **READ ONLY** describes the app-canvas viewer. **NO FRESH UPDATE** means the picture may be stale. Neither label tells you whether a separate input session has ended.
- The Android combined preview notice asks you to keep private content hidden. It describes input as limited to the app canvas and screen sharing as covering the approved full display. The two stop labels read **Stop screen sharing** and **Stop app canvas input**.
- **SESSION CLOSING** means the screen session is still ending. The CLIENT reports **SCREEN** and **INPUT** separately. **STOPPING** means the corresponding stop request is pending.
- If BASE cannot confirm that remote input has stopped, stop input on the CLIENT and verify local control before retrying.

For a [hard-to-read label](docs/WORKSPACE.md#reporting-a-hard-to-read-label), describe what you can read and where it appears. Leave screenshots and real device names out of the report.

### Release and qualification status

The public `v0.23.0` release declares Rust workspace version `0.23.0` and Android `0.23.0` (version code `230002`), succeeding the historical [v0.22.0 release record](docs/RELEASE-PREVIEW.md) at `e19dc18` (Rust workspace `0.22.0`, Android `0.22.0-preview.25` / version code `220025`). Check the exact build revision and SHA-256 manifest to confirm whether an installed package includes the [v0.23.0 changes and notices](CHANGELOG.md). Role selection, guided keyboard shortcuts, and accessibility still need testing on physical devices. Automated CI and static checks of English Android text cannot verify how copy wraps on screen or how TalkBack reads it on hardware.

Unit regression tests check the calculated sRGB contrast of active desktop button backgrounds (`0x097668` green and `0xb34153` red, >= 3.20:1 against panel backgrounds and >= 5.04:1 against button text) across the pairing wizard, forms, device picker, screen review, and control canvas. Calculated contrast ratios alone cannot determine whether labels are clipped or easy to read on a physical display.

| Platform | [Packages listed for v0.23.0](docs/PLATFORMS.md) | Qualification limits |
|---|---|---|
| Windows x64 | Standalone GUI executable (console-free launch + System Tray) and portable ZIP | Build and package checks do not establish physical multi-device KVM behavior or third-party publisher trust. |
| Linux x86_64 | Portable and opt-in X11-input TAR.GZ archives | Native physical desktop and KVM testing remain open; Wayland is not qualified. |
| Android | `0.23.0` (`versionCode 230002`) APK and candidate ZIP | Screen preview requires Android 12L+. Production signing and physical testing of the published APK remain unconfirmed. |

Android source and candidate build/validation instructions: [ANDROID.md](docs/ANDROID.md). Preview.6 CI passed local identity, manual pairing, foreground authenticated diagnostics and local consented AVC encoder build/package gates. The shared Rust [AVC packetizer](docs/AVC-PACKETIZER.md) passed host and authenticated diagnostic loopback tests. Preview.7 adds direct-buffer Rust NAL observation, with actual local encoder output tested on a dedicated emulator. Preview.8 adds output SPS/CSD and PTS observations; the [bounded AVC producer and local exact-mode policy](docs/AVC-PRODUCER.md) passed diagnostic tests, and preview.9 tested local sync-frame observation and a native software decoder. [Physical Windows/Android LAN acceptance](docs/ANDROID-LAN-ACCEPTANCE.md) validates generated Compact frames and diagnostic probes on the actual network; [Preview.10 experimental read-only screen sharing](docs/ANDROID-SCREEN-PREVIEW.md) is implemented with independent foreground consent; owner-approved physical MediaProjection and graphical Windows preview passed; extended performance, lifecycle and distribution qualification remain pending. [Portable motion preview.12](docs/PORTABLE-MOTION.md) adds payload-aware JPEG policy, exact Compact recovery and reusable desktop JPEG output, with generated physical comparisons and native AVC admission diagnostics. [Preview.13 connection cards and KVM experience](docs/KVM-EXPERIENCE.md) introduce simplified public-field exchange, a foreground Android app-only input canvas with a visible cursor, and rearrangeable Windows spatial input zones with a short edge portal. Current source adds named device cards, a saved Windows spatial arrangement and portal preference, and an Android card-first dashboard. System-wide Android input and physical desktop-edge qualification remain open. The experimental Android app-canvas and read-only screen modes are described separately below.

## Native combined app screen and canvas (current source)

Android preview.21 adds a separately consented simultaneous screen and
app-canvas session over one native direct endpoint. Windows/X11 BASE:

    intralink input native-canvas --device NAME --online-relay HTTPS_ORIGIN --with-screen

The read-only viewer and focused pad are separate windows, independently
stoppable. Android requires an explicit canvas checkbox and fresh
MediaProjection consent. Visible preview only, no system-wide input or
navigation. See [ANDROID.md](docs/ANDROID.md) and the physical test gates.

## Native app-only canvas (current source)

Android preview.18 adds a separately approved native app canvas, with a
visible cursor and the existing local test text. On Windows/X11 BASE,
run input native-canvas --device NAME --online-relay HTTPS_ORIGIN after
signed native identity-only pairing. F1 activates, F12 releases and
Escape closes. No physical monitor binding, video grant, OS input,
automatic reconnection or relay fallback. See [ANDROID.md](docs/ANDROID.md).

## Native screen-only workspace (current source)

For Android preview.17 source, use the CLIENT's separate
`Share screen over native P2P` action (Android 12L+) with an explicitly reviewed HTTPS rendezvous and system
MediaProjection approval. On Windows/Linux BASE, use
`intralink native-workspace --device NAME --online-relay HTTPS_ORIGIN` or
`--choose`. Direct pinned v13 screen sessions only; no input, automatic
reconnect or relay-only media. Physical native Android/WAN acceptance and
authorized signing remain open. See [ANDROID.md](docs/ANDROID.md).

## Multi-CLIENT control workspace (current source)

On Windows, `intralink control-desktop --choose --input-port 45101 --bound-display` can select up to eight paired CLIENTs. One BASE overview shows independent screen/input states; select a card, start approved lanes, and explicitly ARM INPUT. Use F12 to release and DEVICES to switch after acknowledged release. Nonselected live screens run at background priority. The same workspace now offers LAYOUT, MAP/CARDS and an explicitly armed compact foreground physical KVM mode after all selected bound input sessions are live and the display layout is reviewed. Screen workers remain independent while physical input owns the session. This is a foreground preview, not transparent global KVM. See [multi-CLIENT control](docs/MULTI-CLIENT-CONTROL.md).

## Authenticated display binding (current source)

Append `--bound-display` on both `client-desktop` and `control-desktop` to require v13 bounded video and input/3. Independent locally approved pinned channels carry the same fresh primary display binding, removing manual matching in that explicit mode; ARM INPUT is still required. No downgrade or hardware attestation. See [display binding](docs/DISPLAY-BINDING.md).

## Unified Windows CLIENT (current source)

Use `intralink client-desktop --controller base --bind CLIENT_PRIVATE_IPV4:45100 --input-port 45101` to locally review screen, input/2 or both in one CLIENT dashboard before either listener opens. The session window becomes stop-only, with independent stops. One primary monitor and separate pinned connections; use `control-desktop` on BASE. See [unified CLIENT](docs/UNIFIED-CLIENT.md).

## Unified Windows control (current source)

With independently approved screen and input/2 CLIENT listeners on distinct ports, use `intralink control-desktop --choose --input-port 45101` or `--device NAME`. One BASE window and vault unlock, separate START/STOP controls, explicit primary-monitor review and ARM INPUT before direct video control. Screen-only and input-only are also available. See [unified control](docs/UNIFIED-CONTROL.md) for scope and safety.

## Simultaneous screen and input (current source)

Windows/Linux desktop preview can now open one independently approved screen command and one input command with the same encrypted profile. Keep separate listener ports and use `input workspace --device NAME --input-port PORT` for an alternate input port. Both share a read-only profile lease and use exclusive per-capability reservations; stop both before changing grants. See [session coexistence](docs/SESSION-COEXISTENCE.md) for commands, limits and validation.

## Raw Input and compact control preview (current source)

On Windows, append `--raw-motion --compact-control` to the authenticated `input workspace --choose --geometry --detect-displays --desktop-edges` command to select the experimental compact 640x360 physical-pixel foreground panel. Use only `--raw-motion` for full-screen Raw Input. No background capture, global hooks or cursor clipping. Physical input acceptance remains open.

## Physical desktop edge handoff preview (current source)

On Windows use `input workspace --choose --geometry --detect-displays --desktop-edges` with independently approved input/2 CLIENTs. Review the layout, explicitly arm the local indicator, and approach a shared physical edge. An owned temporary foreground surface captures local input only while remote; if Windows refuses focus, confirm locally or the handoff is canceled. Return through the shared edge after release ACK. F12/Escape stops in the focused control window. This is an experimental foreground source, not transparent global hooks or a physically qualified production release.

## Physical edge calibration and arrival cue (current source)

On Windows, use `input edge-check --device NAME` after saving the exact selected topology. Explicitly start the finite read-only check to validate real desktop edges without opening a connection. On an authorized Windows input/2 CLIENT, optionally add `--entry-portal full` or `--entry-portal reduced` to the input host command to show a small nonactivating arrival animation. These are preparation for global physical switching, not a global input hook.

## Authenticated display detection (current source)

On a Windows CLIENT, explicitly enable `input host --display-geometry` with the existing bind/controller arguments and local approval. On the Windows BASE, `input workspace --choose --geometry --detect-displays` receives the selected pinned hosts' current primary display metadata and opens the proportional editor. Review positions and save; the workspace starts SAFE. No fallback to input/1 or new input grants. The legacy manual geometry mode remains available.

## Display topology (current source)

On Windows, `input topology --device NAME` opens the offline proportional display editor. It reads the primary BASE metadata, asks for actual CLIENT dimensions/scale, and saves a reviewed identity-bound layout. `input workspace --choose --geometry` reviews this arrangement before opening the focused, input-only workspace. Pointer handoff uses real shared logical edges with the existing independent session approval and ACK ordering. This remains a window-scoped preview, not a physical desktop hook. See [input sharing](docs/INPUT-SHARING.md).

## Choose connected devices (current source)

For read-only screen sharing, Windows/Linux desktop-preview now supports `workspace --choose`. Choose up to eight previously paired CLIENTs; the screen picker uses saved routes, not input availability announcements. Each CLIENT still approves its own screen session.

On each paired CLIENT, explicitly approve an input listener with `input host --bind HOST_PRIVATE_IPV4:45100 --controller base --advertise-lan`. On a Windows BASE, use `input workspace --choose` to open the native selector, choose up to eight paired CLIENTs, continue through local approval and review the saved spatial layout. Announcements are untrusted route hints, not authenticated readiness; the existing saved route remains usable. The BASE must explicitly arm its pad. Linux X11 supports `input workspace --device NAME --lan` with the same discovery boundary. The opt-in X11 build also provides `input display-info` and explicit input-only `--bound-display` on host/workspace with verified single-output native RandR geometry and pinned input/3. Use paired private routes in bound mode; no downgrade or implied video match. See [input sharing](docs/INPUT-SHARING.md). These features are in current source, not the public Preview.4.

## Graphical pairing (current source)

Use `connection-card --gui` to show an unsigned public connection card. For signed bilateral enrollment, use `invite --gui`, `accept-invite --gui` and `confirm-invite --gui` with the existing required parameters. Review both full identities and approve each operation locally. The QR carries the full signed code, not permission to start a screen or input session. Passwords and pasted code entry remain in the terminal. See [secure enrollment](docs/ENROLLMENT.md). These newer source features are not included in public Preview.4.

## Install on Linux (experimental)

Download the Linux x86_64 TAR.GZ and verify the published SHA-256 manifest. Extract into a private user-owned directory. This candidate was built and tested on Ubuntu 24.04; system libraries are not bundled. Check the included linux-runtime-libraries.txt for the native dependency list. On Ubuntu, the runtime libraries include libgbm1 and libxcb1. An active supported X11 session is required for the desktop viewer; Wayland is not qualified. Do not enable global input permissions or run with elevated privileges.

From the extracted directory:

    ./intralink --version
    ./intralink --help
    ./intralink setup

The public Linux preview.4 does not include input KVM. Later opt-in X11 receiving host and focused BASE adapters passed isolated Xvfb and native Linux candidate CI (see [INPUT-SHARING.md](docs/INPUT-SHARING.md)); they are not included in the public preview.4. Physical KVM, Wayland and physical desktop-edge input remain pending. The native CI gate tests the actual binary and transport; it is not a physical desktop acceptance test. Read the license provenance notes included in the package.

## Install

1. Open [Releases](https://github.com/willerxar-cmyk/IntraLink/releases) and select the intended Windows or Linux x64 release. The `v0.23.0` packaging is published as a regular GitHub release; its experimental capabilities and physical qualification limits still apply. The Windows instructions below use PowerShell.
2. On Windows, download the portable ZIP; on Linux, use the TAR.GZ for the intended variant. Verify SHA-256 against the release manifest and extract to a user-owned directory. No installer or administrator rights required. Verify the archive hash, executable provenance and expected publisher signature before execution. An embedded certificate entry alone does not establish a valid publisher signature. The published Windows `.exe` is a stand-alone application, not evidence of an installer. A separately identified installable package is not qualified by the portable package checks.
3. Open PowerShell in that directory and run:

```powershell
.\intralink.exe --version
.\intralink.exe --help
.\intralink.exe desktop-profile-check --pipeline
```

The last command uses an owned, labeled local test window, not your real monitor. The executable and license notices are included together. Do not bypass operating-system security warnings or install third-party driver packages merely to run this preview.

## Quick start

Use two devices on the same trusted private LAN. In the commands below, replace `HOST_IP`, `HOST_PUBLIC_ID`, `CONTROLLER_PUBLIC_ID` and `DISPLAY_ID` with actual values. Use a strong passphrase when prompted; no passwords or private keys belong in command arguments or on GitHub.

### 1. Create identities and pair

On the host:

```powershell
.\intralink.exe init --role host
.\intralink.exe identity
```

On the central/controller computer:

```powershell
.\intralink.exe init --role controller
.\intralink.exe identity
```

Exchange and independently verify the **complete public IDs**. On the host:

```powershell
.\intralink.exe pair --name central --direction inbound --peer-id CONTROLLER_PUBLIC_ID
```

On the controller:

```powershell
.\intralink.exe pair --name workstation --direction outbound --peer-id HOST_PUBLIC_ID --host HOST_IP --port 45100
```

Type `APPROVE` locally when asked. A saved pairing identifies an allowed peer; it does not authorize unattended screen or input access. The encrypted vault is stored in the OS application data directory by default; use `--vault PATH` before the command for a separate profile. An existing profile can use `identity`, `devices`, `backup-vault --output PATH`, `restore-vault --input PATH`, and `set-rendezvous --origin https://relay.example.org` without recreating it.

### 2. Test the direct connection

Host:

```powershell
.\intralink.exe listen --bind HOST_IP:45100 --controller central
```

Controller:

```powershell
.\intralink.exe connect --device workstation
```

Approve on the host and connect promptly. A successful probe verifies the pinned peer identity; it grants no desktop or input authority. This one-shot listener closes after the probe.

### 3. View an approved screen

Host: choose the actual display shown by `displays`. Use a disposable display without sensitive content.

```powershell
.\intralink.exe displays
.\intralink.exe share-desktop --bind HOST_IP:45100 --controller central --monitor DISPLAY_ID --capture wgc --height 720 --fps 30 --seconds 300
```

Controller:

```powershell
.\intralink.exe view-desktop --device workstation
```

Approve each host session locally. Stop using Escape or the visible sharing window; Ctrl+C terminates the foreground process. If WGC is unavailable, start a new explicitly approved session using `--capture snapshot`; there is no silent fallback. Start at 720p30 for the initial physical test and raise to 1080p60 only if the devices can sustain it. Matching codec/protocol options are required on both sides.

### 4. Connect multiple devices

Repeat pairing and local sharing approval on each additional host; use each host's actual LAN route. Then start:

```powershell
.\intralink.exe workspace --device workstation --device notebook --device server --fullscreen
```

Tab opens the overview. F1–F8 switch slots, F9 toggles the selected slot, F10 changes adaptive/all-live mode, F11 toggles fullscreen, F12 selects the next local monitor. Escape closes the overview or workspace. Every slot has independent media state and cancellation. A new host session requires fresh approval. The current video viewer is read-only. Input is a separate capability and does not become enabled by viewing a screen.

### 5. Try input-only software KVM (experimental Windows build)

Use the separately labeled build with `input-preview`. On each distinct paired host, close any existing screen listener using the same vault and port, then run:

```powershell
.\intralink.exe input host --bind HOST_IP:45100 --controller central --seconds 300
```

Approve keyboard/mouse access explicitly on the host. A red stop window remains visible. On the central computer:

```powershell
.\intralink.exe input workspace --device workstation --device notebook --spatial
```

In current source, arrange the named devices while SAFE. The last layout and portal preference are saved for the same authenticated BASE and exact CLIENT set, independent of selection order. Review the layout and click START or press F9 from the local BASE card. RESET restores defaults. Move the pointer between regions with keys/buttons released. F12 disarms and returns local; Escape closes. Omit `--spatial` for explicit F1–F8 selection. No screen transmission is required. This is a focused in-window KVM, not global desktop-edge switching. **Physical keyboard/mouse acceptance on two real devices is still pending**; use only on distinct, nonsensitive, owner-approved private-LAN desktops. See [INPUT-SHARING.md](docs/INPUT-SHARING.md) and [input queue and cancellation](docs/INPUT-QUEUE.md).

See [desktop options](docs/DESKTOP.md), [workspace](docs/WORKSPACE.md), [signed invitations](docs/ENROLLMENT.md), [networking](docs/NETWORKING.md), and [protocol compatibility](docs/PROTOCOL.md). A reachable direct UDP route is required. DNS does not bypass NAT/CGNAT or restrictive firewalls; internet exposure is not qualified.

## Build from source

For comparable CI results, use Rust 1.96.0, Cargo, rustfmt, Clippy and the native prerequisites documented in [BUILD-VALIDATION.md](docs/BUILD-VALIDATION.md). The checked-in Cargo.lock is authoritative.

```powershell
cargo fmt --all -- --check
cargo test --locked --workspace --features intralink/desktop-preview,intralink/jpeg-parallel,intralink/resource-monitor
cargo clippy --locked --workspace --all-targets --features intralink/wgc-preview,intralink/jpeg-parallel,intralink/resource-monitor -- -D warnings
cargo build --locked --release -p intralink --no-default-features --features wgc-preview,jpeg-simd,jpeg-parallel,resource-monitor
```

For a Windows/X11 software desktop build, use `desktop-preview` rather than `wgc-preview`. On Windows, add `input-preview` only when explicitly testing the foreground input mode. Omit `jpeg-simd` to test scalar encoding. Optional NVIDIA and VA-API diagnostics are not the standard portable release.

## Architecture and development

- `intralink-core`: portable protocol, media, pacing, workspace and policy.
- `intralink-transport`: authenticated Iroh QUIC and bounded session state.
- `intralink-vault`: encrypted local profiles and directional grants.
- `intralink-d3d11`: isolated optional Windows graphics boundary.
- `intralink-input-win`: isolated, optional Windows input application boundary.
- `intralink-input-x11`: Linux X11 platform module.
- `intralink-android`: Android platform module.
- `apps/intralink`: foreground CLI and native preview windows.

This workspace inventory describes source organization, not platform qualification or published binary availability.

See [historical validation notes](docs/APP-VALIDATION.md), [performance](docs/PERFORMANCE.md), [architecture](docs/ARCHITECTURE.md), [changelog](CHANGELOG.md), [security](docs/SECURITY.md), and [build validation](docs/BUILD-VALIDATION.md). Raw measurements are preserved in `benchmarks/`. The fixed 1080p60 setting is a ceiling, not a promise; capture, delivered frames and presentation are different measurements.

## License

Project source: [MPL-2.0](LICENSE). IntraLink is an independent implementation. Third-party components retain their respective licenses and original notices; review the release dependency/license inventory before distribution.

Please report security concerns responsibly without publishing credentials, peer IDs, enrollment codes, or private screen content. Do not use IntraLink on devices you do not own or administer with explicit authorization.

### Self-hosted remote networking

The combined Windows and native X11 input-enabled previews support explicit
`--tailnet` over a locally enrolled Tailscale/Headscale network, preserving
signed peer pinning and independent local approvals. See
[Headscale/Tailscale setup](docs/HEADSCALE.md) for the dedicated policy generator,
operator workflow and qualification boundaries. Existing LAN and explicit
relay modes remain independent.

### Native direct peer preview

The explicit --native-peer flag uses the existing Rust QUIC rendezvous and
NAT traversal on a selected HTTPS Iroh bootstrap service, without an external
VPN. See [native peer connectivity](docs/NATIVE-PEER.md) for mode boundaries,
direct admission and self-hosting requirements. Headscale/Tailscale remains a
separate supported overlay.

## Identity-only native pairing (desktop source)

For a new native P2P pairing, the CLIENT can create a signed invitation
without a local, public or virtual IP address:

    intralink invite --controller-id BASE_PUBLIC_ID --native-peer --gui

BASE accepts the signed IL2I code and returns IL2A; CLIENT confirms it
with the existing accept/confirm flow. The graphical review shows both
identities and native routing intent; the device selector exposes the
pairing only for explicit native P2P control. The session still requires
a separately selected trusted Iroh HTTPS rendezvous, matching identities
and independent local capability approvals. Legacy address invitations and
vaults remain compatible. Android preview.16 introduced v2 enrollment and a separate foreground native diagnostic. Screen and app-canvas sessions were LAN-only in that preview. See
[offline enrollment](docs/ENROLLMENT.md) and [native peers](docs/NATIVE-PEER.md).

## Graphical setup and secure pairing

In desktop-preview Windows/X11 builds, open Start-IntraLink.cmd in the
extracted Windows candidate or run ./start-intralink.sh in X11 Linux.
The equivalent command is intralink pairing-wizard. Create or unlock
the local identity in a graphical form, choose the role-specific action,
then copy/paste a public BASE card or signed invitation/reply. The QR
display includes a Copy Code action; compare full identities locally
and explicitly confirm. No terminal credential or code entry is required
for this wizard. Existing CLI and graphical session commands remain
available; the wizard does not automatically start screen or input access.

The graphical pairing-wizard launcher now also opens the guided screen
home. After local unlock, BASE chooses View Screens / Local Wi-Fi or LAN
or Internet Direct P2P, selects 1-8 saved CLIENTs and reviews all pinned
identities and the exact route. The LAN action accepts saved private
numeric IPv4 routes only; native P2P requires an explicitly owner-trusted
HTTPS origin. Each CLIENT must separately approve screen sharing.
The existing read-only workspace opens its per-device overview first.
Close the window or press Escape to stop the guided workspace; return
to the home and check its actual lock state before another action. Screen and input remain separately authorized.

On a paired desktop CLIENT, the same launcher now offers Share My Screen /
Local Wi-Fi or LAN. Choose the intended BASE, an active local private IPv4
address (use the address/port saved on BASE), the display and the supported
capture backend. Review the full peer identity, display geometry and
scope. Review the displayed session-duration limit and owner-visible Stop indicator; BASE still chooses and starts its
own read-only viewing session. No terminal password entry or command is
required for the guided LAN flow. Other modes require their own local review and explicit consent.
