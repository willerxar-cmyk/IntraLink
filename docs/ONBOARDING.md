# Local device onboarding

## Understand the three local states

### Local role

Choose the role for the device in front of you.

- **BASE** (Controller) is where you request access to another device.
- **CLIENT** (Host) is where you review requests and decide what to share.

The CLI still supports existing advanced Hybrid profiles.

Moving the pointer over a card can highlight it but does not choose a
role. Selecting a card sets the role for local setup only. Neither
action authorizes a connection or screen capture. Screen sharing and
input each require separate approval on the CLIENT.

### Saved permission

A saved permission identifies the approved device and what it may do.
It does not tell you whether a session is active. Sharing a network
with another device gives it no permission.

The local identity password protects encrypted device credentials.
Unlocking the profile does not approve screen sharing or input.
Keep passwords and invitation codes out of logs and support messages.

### Active session

An active session shows which locally approved capabilities are in use.
The person at the CLIENT must be able to identify and stop each one
locally. Hiding or closing the home dashboard does not confirm that
access has ended.

## Local setup options

- **Guided wizard** — In v0.22.0 desktop-preview builds, the launcher
  and no-argument invocation open the wizard for a new profile or the
  unlock screen for an existing profile. The wizard has its own local
  forms and persistent home.
- **Legacy standalone chooser** — The chooser reads input only while
  its local window has focus. Use `1` or `2` to choose a role and
  `Escape` to cancel. After you select a role, the terminal asks for a
  device name and prompts twice for a passphrase without displaying
  it. The final `APPROVE` confirms local identity creation.
- **CLI-only builds** — The same two role choices appear in the terminal.

Plain `setup` requires an interactive terminal and a new profile.
A noninteractive invocation cannot create an identity. Setup never
overwrites an existing profile, grants another device access, or
starts discovery, capture or a listener.

Commands (Windows uses intralink.exe):

    intralink setup
    intralink setup --role base --name Workstation
    intralink identity
    intralink set-role --role client
    intralink rename-device --name Studio

The role aliases `base` and `client` also work with `init` and `set-role`.
Advanced CLI roles are `controller`, `host` and `hybrid`. Pair and start
each capability using the existing explicitly approved commands.

## Authenticated role migration

The local passphrase and exclusive vault lock are required. Review previous/new role, count of grants to revoke and whether an outstanding invitation will be canceled; type APPROVE to proceed. Compatible grants, durable public identity, name and invitation replay receipts survive. Incompatible grants are revoked, never silently converted or restored. A changed role invalidates any outstanding invitation. The ordinary save API still rejects identity or role changes. No-op migrations leave ciphertext unchanged.

The optional UTF-8 device_name field is stored inside the existing authenticated encrypted envelope. Legacy unnamed schema-1 profiles load normally. Historical controller invitation receipts remain inert in a host-only profile, preventing replay if it later becomes a controller. Older readers may reject named profiles or host-only historical receipts. Do not downgrade a migrated vault; keep a private encrypted backup and review grants when restoring. No new wire format or automatic remote authority.

## Qualification

The vault tests verify wrong password, stale impact, compatible and revoked grants, pending invite invalidation, replay after role roundtrip, identity, name persistence, no-op and ordinary save rejection. CLI smoke tests reject noninteractive setup without creating a vault. The desktop rendering tests cover role card hit areas, hover highlighting, labels and the on-screen notice. Native interactive use and accessibility of the chooser are not yet physically qualified.

## Guided desktop setup and pairing (2026-11-29)

Windows/X11 desktop-preview builds now provide the explicit
pairing-wizard command, also invoked by the extracted candidate's
Start-IntraLink.cmd or start-intralink.sh launcher. The existing
terminal setup and CLI remain unchanged. First run selects BASE/CLIENT,
local name, one masked passphrase, then an explicit
creation action.

**Accessibility.** The role shortcuts `1` and `2` described above
apply to the focused standalone chooser. Do not assume they also work
in the guided wizard.

A role is selected locally; an active shareable monitor is checked later, not during role selection. The absence of an active display does not grant permission to capture another source. Existing vaults are opened only after local password
entry. Local identity creation or unlock does not start a global input hook, remote listener, discovery or unattended grant. The GUI accepts Unicode letters and numbers in local device names. The bitmap preview may simplify accented letters or display a question mark. The dashboard heading shows up to 24 printable ASCII characters from the name, or a generic role title if none remain. The password form measures UTF-8 bytes;
the original CLI remains available for other supported names or input
methods. The home can remain unlocked between actions; verify the lock state and do not assume that returning to it or hiding it locks the profile. Keep the local identity protected.

## Guided desktop home (2026-11-29)

After local setup or unlock, the dashboard shows the device ID prefix and
saved link counts. These counts do not indicate which devices are online.
A new profile displays its role-specific pairing actions rather than an
automatic discovery result. BASE/HYBRID additionally see only
the screen route actions supported by their saved outbound grants.
For the guided LAN action, select private numeric IPv4 CLIENT routes.
For internet/direct P2P, type or explicitly paste the owner-trusted HTTPS
rendezvous; no automatic provider, saved credentials or route downgrade.
Select up to eight paired CLIENTs and complete the separate review
before registration. The existing receiver workspace opens with its
waiting/live/stopped overview, not an assumed connection. Each CLIENT
still approves sharing separately. Close/Escape ends the guided
workspace. Closing or hiding the workspace does not confirm that access
has ended on the CLIENT. On return to the dashboard, verify the local
identity lock state. Every screen or input capability requires its own approval.

## Guided desktop CLIENT LAN sharing

After setup/unlock, CLIENT or Hybrid with a saved inbound BASE grant
also sees Share My Screen / Local Wi-Fi or LAN. Select an approved BASE
from paged saved entries, then select a local private IPv4 interface,
using the same CLIENT address/port that BASE saved during pairing.
The default port is 45100; advanced selection allows another explicit
port on a currently eligible local address. The same interface chooser
is used during signed LAN invitation creation. No external probe,
network discovery or system network setting is changed.
Select the actual locally enumerated display and a supported concrete
capture backend. Review the complete BASE identity and the exact
display/route, then verify and explicitly start the single screen-only
session. The full Windows build shows waiting/sharing and a local
click/Escape/close stop indicator, with existing native visibility
checking. The read-only portable builds retain window-open/stop checks;
minimized-window and physical lock/suspend behavior still need
platform-specific qualification. After stopping, confirm the home and local identity lock state. Other capabilities must be independently reviewed and approved.

## Grouped home and saved-device administration

The graphical desktop home now shows up to four categories:
Connect to your CLIENTs; Share screen or allow control; Pair a device;
Manage saved links. Categories reflect the unlocked role and saved
directional pins, never presence. HYBRID no longer paginates the main
home. Select the capability in its group; the combined route chooser
only offers LAN when saved private IPv4 CLIENT routes exist, direct
native when outbound pins exist, and spatial native when at least two
outbound CLIENT pins exist. The CLIENT still chooses its own active
local interface or explicit trusted HTTPS origin. Each session is
separately reviewed under the existing read-only capability leases.

Manage saved links lists the local devices and, when present, the
outstanding invitation separately. Device cards have direction and
identity suffix; the removal review includes full identity, exact saved
route and local consequence. Verify the details, then explicitly
Remove Link or Cancel Invite. Close/cancel without a commit preserves
the encrypted vault. Changes are local only: the other device may
retain its own grant and may need independent removal. Stop all active
screen/input sessions before modifying links. The app reports that
the local vault is unavailable when its exclusive lock is busy.
No new session, automatic remote grant or background discovery.
