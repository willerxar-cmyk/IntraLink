# Target matrix and release status

## Published release and source scope

The public `v0.23.0` release lists Windows x64 standalone `.exe` (console-free `windows` subsystem launch with System Tray integration) and portable ZIP, Linux x86_64 portable and opt-in X11-input TAR.GZ archives, and Android `0.23.0` (`versionCode 230002`) APK and candidate ZIP. It succeeds the historical `v0.22.0` release tag (`e19dc18`), whose archived assets belong strictly to that earlier snapshot. Package availability is not proof of installation, trusted third-party signing, production certification, physical multi-device acceptance, or support for other architectures.

The Android `0.23.0` build targets `arm64-v8a` and `x86_64` with minimum SDK 26. The screen preview requires Android 12L (API 32) or later; input stays within the approved app canvas, and production distribution signing and physical runtime qualification of the published APK remain open.

The platform targets and preview checkpoints below include historical results and planned targets. They are not a current supported-platform or physical-qualification matrix. See [README](../README.md) and [current build guidance](https://github.com/willerxar-cmyk/IntraLink/blob/main/docs/BUILD-VALIDATION.md) for current scope.

## Historical and planned targets

Preview.4 desktop candidates: Windows x64 passed local native generated-window diagnostics; Linux x86_64 passed native Ubuntu 24.04 CI strict lint, tests, Release, CLI execution, ldd, inventory and archive verification. Physical multi-device KVM and Linux real X11/Wayland capture remain unqualified. Optional native X11 receiving-host and focused BASE controller adapters are implemented in source and under qualification; the public preview.4 does not include them. Android preview.5 candidate with manual pairing and one-shot diagnostics passed local build/package checks. Release signing, physical Android acceptance, screen and input capabilities remain pending. See [DESKTOP.md](DESKTOP.md), [ONBOARDING.md](ONBOARDING.md) and [RELEASE-PREVIEW.md](RELEASE-PREVIEW.md).

| Platform | Controller | Host approach | Targets |
|---|---|---|---|
| Windows | GUI / CLI | Windows.Graphics.Capture or DXGI; documented input APIs; user-session process | x86_64, i686, aarch64 MSVC |
| Linux X11 | GUI / CLI | X11 capture and authorized input | x86_64, aarch64, i686, armv7 GNU |
| Linux Wayland | GUI / CLI | XDG ScreenCast/RemoteDesktop portals and PipeWire; compositor consent | same, subject to desktop support |
| macOS | GUI / CLI | ScreenCaptureKit, accessibility permissions and authorized event APIs | x86_64, aarch64 Apple Darwin |
| Android | GUI | MediaProjection with foreground service and local consent, permitted accessibility gestures if approved | aarch64, armv7, x86_64, i686 Android |
| iOS/iPadOS | GUI | OS-provided user-approved screen-sharing APIs only; no general OS-wide input injection | aarch64 Apple iOS |
| Headless Linux / Raspberry Pi | CLI, GUI where available | permitted resource and terminal modules; screen only if an appropriate graphical session exists | x86_64, aarch64, armv7 |

32-bit targets require independent dependency and GUI audits; modern macOS/iOS do not support 32-bit application distribution. Some mobile devices do not support all native ABIs. Android capture consent and foreground service behavior depend on the Android version; Google Play requires accurate accessibility declaration, disclosure and consent where applicable. iOS app sandbox/background restrictions prevent offering desktop-equivalent arbitrary remote control or system-wide unattended access via ordinary App Store APIs. Do not bypass protections.

Desktop packaging plan: signed MSI/MSIX or EXE, signed/notarized DMG, DEB/RPM/AppImage where supported. Android signed AAB and optional APK; iOS signed IPA through Apple's approved distribution mechanisms. App store developer accounts, signing infrastructure and optional relay hosting may incur costs even though the IntraLink protocol has no subscription. Cross-compilation alone is not a test of installation, capture, permissions or runtime behavior. Use native runners and real devices for every supported combination.


Android preview.6 local consented AVC encoder diagnostic passed local compilation/package gates and host pure-policy tests. Remote video/input, physical runtime, hosted preview.6 result and release signing remain pending. Linux X11 receiving runtime passed isolated Xvfb, corrected source gate pending. See ANDROID.md and INPUT-SHARING.md.

## X11 native-pixel binding source checkpoint

The optional Linux X11 input adapter now has a read-only native RandR observation and an explicit input-only input/3 host and focused controller. Single verified one-to-one output only, no guessed DPI or cross-version fallback. Native Xvfb and physical qualification are distinct gates; see INPUT-SHARING.md and the latest benchmark for observed results. The portable desktop candidate remains independent of the opt-in X11 input feature. Combined visual control, multi-monitor and physical edge source on Linux remain open.

## Linux combined CLIENT source checkpoint

Opt-in Linux desktop + X11 now provides `client-desktop --bound-display` with
native one-shot local review and independently revoked v13 screen and input/3
lanes sharing one fresh verified RandR binding. Capture is direct checked
native root pixels (single-output, 32bpp TrueColor), CPU encoder and existing
QUIC; no Wayland fallback or GPU requirement. Native Linux combined BASE,
physical/multiple-monitor KVM, and production acceptance remain open. See
UNIFIED-CLIENT.md and exact benchmark/CI evidence.


## Linux combined BASE source checkpoint

The optional desktop + X11 input build now offers a native focused
`control-desktop --bound-display` workspace with up to eight independently
approved pinned CLIENTs. It reuses v13 screen decoding and input/3, with
an ordered XKB event source, checked XCB presentation, exact displayed
content mapping and one acknowledged input owner. See UNIFIED-CONTROL.md.
Fixed native X11 geometry only; physical spatial KVM, Wayland, Android
and real-device acceptance remain separate work.

## Linux spatial review source checkpoint

The native X11 combined BASE adds a SAFE-only local display editor and
proportional reviewed map, sharing the Windows identity-bound geometry
preference format. Current authenticated input/3 geometry is required;
the saved arrangement cannot grant control. The editor supports bounded
snapped placement, explicit save and fresh session invalidation. Native
Linux physical edge transfer, transparent capture, multiple local outputs,
Wayland and actual hardware acceptance remain separate gates.

## Linux physical foreground source checkpoint

Linux X11 combined BASE source now includes a reviewed fullscreen physical
edge preview. It uses checked native single-root window geometry, ordered
core pointer displacement (not raw mouse input), bounded neutral warps inside
the owned surface, shared edge/virtual pointer geometry, release/activate/Move
ACK barriers, and the local acknowledged transition cue. No global hooks or
grabs. Real compositor/WM and hardware qualification, seamless desktop-wide
ownership, Android system input, multiple outputs and Wayland are not implied.

## Native Linux X11 online source checkpoint (2026-11-28)

Combined Linux X11 BASE/CLIENT now implement the explicit single-CLIENT
relay-only bound v13/input/3 path using the same online transport and viewer
workers as Windows. The native CLIENT retains independent local approval,
lease checks and native release; no online multi-CLIENT KVM, global hooks,
Wayland or Android online UI. Native check on the physical Linux server
passed all targets; exact native runtime and strict pinned CI results are
recorded in APP-VALIDATION.md and benchmark reports. A root without active physical RandR output is not
a supported physical KVM target. No system-wide display configuration was changed.

## Online cohort source checkpoint

Windows and X11 combined BASE support up to eight paired online CLIENT cards
through a shared explicit relay endpoint. The same per-peer native CLIENT
approval, software media and input/3 bindings apply. Physical online spatial
handoff, Wayland, Android online UI and production qualification remain open.
Check exact source/runtime evidence; the selection ceiling is not measured
eight-device performance.
