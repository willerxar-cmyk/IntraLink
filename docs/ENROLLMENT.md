# Offline enrollment v1 (development preview)

This is a locally authorized exchange for diagnostic-only grants, not a bearer token, remote enrollment service, account invitation or production identity protocol. The operators verify both full public IDs independently, using a trusted channel. A self-signed offer only proves possession of its stated key, not ownership by a particular person.

## State transition

1. The controller exposes its public identity using `identity`. The host operator verifies it, enters an explicitly chosen DNS/IP and port, and creates an offer (`invite`). The encrypted host vault now holds one pending body; it does not authorize incoming sessions yet.
2. The controller operator pastes the offer (`accept-invite`), checks both identities and route, confirms locally, and saves an outbound grant and consumed nonce. The controller signs the exact same invitation body under an acceptance-specific signature domain. It returns this code to the host.
3. The host operator uses `confirm-invite`, verifies the controller signature and expiry and approves locally. The signed acceptance body must equal the pending body. A successful save atomically consumes the pending offer and adds the inbound grant.
4. An offer can be replaced or canceled. Revoke existing grants separately. If the acceptance is lost, canceled or expired, revoke the controller-side outbound grant and begin a fresh exchange. Do not interpret a local outbound grant as proof that the host confirmed it.

Offer and acceptance start with `IL1I.` and `IL1A.` respectively, followed by unpadded URL-safe Base64 of a strict JSON document: `invitation` plus `signature`. The signature is a 64-byte Ed25519 signature encoded as unpadded URL-safe Base64. The versioned invitation contains host ID, controller ID, DNS/IP route, port, a random 16-byte nonce, creation and expiration in Unix UTC seconds, and version. The signed bytes are the domain prefix `intralink/enrollment/v1/`, the exact code prefix, a NUL byte, and Rust serde JSON serialization of the typed invitation. The receiver reserializes the typed fields to verify the signature. This is a Rust implementation format; cross-language canonicalization and protocol stability are not promised. No private key or bearer password appears in the code.

Bounds: 2,048 bytes of input code, TTL 60–900 seconds (default 300), one pending offer per profile, at most 128 recent consumed nonces on the controller. The clock must be synchronized; no future-created or expired invitation is accepted. Local approval is checked before mutation is saved, and expiry is checked again at the mutation. No replay protection across old vault restores or malicious clock rollback; both need explicit production defenses. Host revocation remains local. Both endpoints must remove outdated grants after recovery. Code text/QR is signed but not encrypted and discloses public IDs, route and timestamps; keep it off public channels. The QR can be generated in terminal text or the opt-in native graphical window described below. Camera scanning and mobile signed enrollment are not included. Copy the exact text if a QR cannot be read reliably.

Authorization remains restricted to the fixed probe. The new grants do not enable file access, remote terminal, remote desktop or input. The host still needs the local operator to start a one-shot listener. Before enabling additional capabilities: compile and run all tests, fuzz code parsing, exercise expiry/replay/cancel/replace with real vaults, audit signature validation and recovery, and implement explicit capability policy.

## Graphical signed enrollment (2026-11-28)

Desktop-preview Windows/X11 builds accept the opt-in `--gui` flag for `invite`, `accept-invite`, `confirm-invite` and `connection-card`. The graphical review presents both complete 64-digit hex identities, full validated routing host (up to 253 ASCII bytes, wrapped without truncation), UDP port, validity/expiry, scope and local peer label. Exact lowercase/case-sensitive values are also printed in the terminal; the compact bitmap font renders labels and hexadecimal digits in uppercase. Confirm identity ownership independently over a trusted channel; a self-signed code does not establish human ownership. Check the verification box or release Space, then use the distinct confirmation button or release Enter. Escape, Cancel, window close or deadline aborts without saving; loss of window focus clears verification and held-control state. Already-held, mixed mouse/key or overlapping gestures cannot approve. New invitation review lasts at most 300 seconds; existing invitation review also stops at actual expiry. The signed accept/confirm code is verified by the existing Rust vault and checked again at mutation. No network access, listener, camera, clipboard read, screen/input authorization or new protocol is introduced by these windows.

A generated QR uses the complete existing signed offer/acceptance, integer module scaling and a four-module quiet zone. Generate the QR before the local encrypted write; after successful save print the exact code and show the window. The window closes at actual expiry or at most five minutes. A presentation failure after saving is reported explicitly and does not claim a rollback. The public `connection-card --gui` uses the same renderer but is prominently labeled unsigned and no access grant. Closing a displayed code does not revoke an issued offer or saved grant; use the existing cancel/revoke commands when needed. Passwords remain in the local no-echo terminal; after saving, the password and profile are dropped before displaying the code. The local vault lock stays held until the window closes. Existing terminal text and terminal `--qr` workflows remain; `--qr` and `--gui` are mutually exclusive. No native camera reader or mobile signed-invite integration yet: transfer the exact text through a trusted channel or use an independently trusted reader and paste the payload, never a shortened identity. Android's existing unsigned connection-card workflow remains separate. This is a graphical review/QR display, not a completely terminal-free wizard.

Example: after both devices have exchanged and verified full public identities, use on CLIENT `intralink invite --controller-id BASE_PUBLIC_ID --host CLIENT_PRIVATE_IPV4 --port 45100 --gui`; transfer the signed offer. On BASE `intralink accept-invite --name client --gui`; transfer the signed acceptance. On CLIENT `intralink confirm-invite --name base --gui`. The three operations create only the existing directional pairing records. Each actual session still needs its separately authorized capability. See benchmarks/kvm-graphical-pairing-20261128.txt.

## Preview.15 signed enrollment and QR image import (2026-11-28)

Android now uses the exact existing Rust Ed25519 offline invitation protocol (IL1I offer / IL1A acceptance). The dashboard's Signed pairing / QR code action opens a non-exported FLAG_SECURE activity. CLIENT creates an offer targeted at a BASE public identity (paste its public card or enter the exact ID), with a reviewed canonical private IPv4 route and nonzero port, or confirms the returned signed acceptance. BASE imports a targeted offer and signs the reply; Hybrid can choose both roles. Cancel pending invite never revokes existing grants. Native inspectEnrollment is read-only and does not unlock a vault; native commitEnrollment reopens the existing encrypted vault, checks the exact reviewed local identity, signature, code kind, role, private route, label, time after password derivation and pending/replay state before saving. The UI displays full identities, route and expiry, requires a separate verification checkbox and Apply with a fresh password. Password fields are wiped, including the JNI byte array. The same shared exclusive vault lock prevents concurrent changes. No network listener, session permission or remote input authority is opened. Role/pairing state is never accepted from a remote caller. The parent dashboard relocks on resume.

The signed code is displayed using a native Rust-generated QR matrix with integer scaling and a four-module white quiet zone, expires with the invitation or a five-minute monotonic display cap, and can be copied explicitly as sensitive clipboard text. Closing or backgrounding the code page does not cancel an issued offer or saved grant; if the acceptance is lost, revoke the outbound grant and start again. No code or image is logged or retained as a new file. The QR reader uses an explicit system image chooser, not camera permission, storage permission, or a background clipboard reader. Only a selected content URI is opened, temporarily allowing the nonsecret import form to pause. Maximum 8 MiB encoded input, PNG/JPEG/WebP, source dimensions <=4096 per axis, sampled <=2048 per axis, at most 4 Mi pixels, one detected signed QR payload <=2048 ASCII bytes. Decoding is on the owned worker; cancel/close discards stale results, and native signature/identity/expiry review is still mandatory. Platform provider cancellation is cooperative. Import never automatically approves. Live camera scanning and physical optical capture remain pending.

The pinned qrcode 0.14.1 crate was already present in Cargo.lock and is reused for Android encoding; one new dependency edge, no changed Rust versions. The Android-only QR reader uses com.google.zxing:core:3.5.3, no transitives, JAR and child/parent POM SHA256 pinned in tools/android_jvm_notices.py, inherited Apache-2.0 declaration verified, original LICENSE/NOTICE preserved from exact upstream Git blobs. The candidate validator compares the actual JVM artifact/POM digests and exact native locked graphs and checks the new non-exported activity plus JNI export allowlist. The existing five Android permissions are unchanged. No additional Maven runtime packages besides the QR decoder. Evidence: benchmarks/kvm-signed-pairing-screen-selector-20261128.txt. Preview.15 is an unsigned local distribution candidate; camera, physical bilateral pairing and production signing remain open.

## Native identity-only enrollment v2 (desktop source)

Windows and X11 desktop candidates support a separate signed routing intent:

    intralink invite --controller-id BASE_PUBLIC_ID --native-peer --gui

This command is run on CLIENT. BASE locally imports the exact offer with
accept-invite --name client --gui; CLIENT verifies and confirms the signed
acceptance with confirm-invite --name base --gui. The CLI rejects an
invocation combining --native-peer with --host or --port. The
ordinary address form and its signatures remain unchanged.

V2 uses IL2I. and IL2A., version 2 in the signed body, and
{"kind":"native_peer"} instead of the address/port object. Its signature
domain is intralink/enrollment/v2/<prefix> followed by NUL and the canonical
typed invitation serialization. Prefix, signed version, route shape,
signature and kind must agree. Unknown, mixed or malformed route shapes
are rejected. The BASE persists the typed native route and pinned CLIENT
ID, not a network address. CLIENT continues to save a directional inbound
identity grant without routing metadata; a listener always needs its own
explicit local session/route approval. The same bounded pending invite,
expiry, consumed nonce, revocation and local review flow applies.

V1 retains the original field order, JSON route shape, signature domain and
prefixes; old encrypted schema-1 vaults load without a rewrite or identity
rotation. Old software cannot read a new native route/pending v2 invite:
do not downgrade a vault that contains one. Android preview.16 source adds
explicit identity-only signed pairing and bounded QR image import for both
versions. Its native route is used only by the new foreground native
diagnostic, not by screen/input workers. See NATIVE-PEER.md for route admission.

Preview.17 source adds an explicitly reviewed Android v13 native screen-only
session using the existing pinned inbound grant. V2 enrollment still grants
neither capture nor input by itself; Android MediaProjection and a fresh
local approval are required. Android app-canvas input remains LAN-only.

## Android Preview.25 guided public identity transfer

BASE can show the exact canonical public ILC1:BASE card in its secure
pairing menu as a locally generated QR or explicit copy action.
CLIENT can import this card from a selected QR image in either the LAN
or identity-only signed invitation form. The shared QR decoder enforces
a separate BASE_CARD kind, strict canonical parsing and no client
routing fields, without weakening signed-message parsing. Public cards
are unsigned identity hints; independent full-identity verification
and Rust signed issue/accept/confirm remain mandatory. Signed QR pages
show remaining display time and next role-specific action. No new
protocol, permission or network session. The local fixture verifies
the real v2 signed exchange on physical Android with isolated vaults.

## Desktop guided signed wizard (2026-11-29)

Run intralink pairing-wizard (or the graphical package launcher).
BASE chooses Show my BASE connection QR, transfers the canonical
ILC1:BASE card to the intended CLIENT, then reopens the wizard to
accept the signed offer. CLIENT chooses a direct P2P invitation
(identity-only v2, no address) or local-network invitation (private
IPv4, default port 45100 or explicit port), pastes the BASE card,
reviews the full identities and transfers the signed offer. BASE
pastes the exact offer, names the CLIENT, reviews and signs a reply.
CLIENT pastes the reply, names the BASE and confirms. The same
Profile/Vault and Invitation operations enforce signature, identity,
role, freshness, canonical routes, nonce and replay rules. QR/code
display construction precedes writes. The final code display expires
and permits explicit Copy Code only; no automatic clipboard read.
Windows requests exclusion from clipboard history/cloud monitoring;
X11 clipboard ownership may require keeping the QR window open until
paste. A copied code is not encrypted and may remain in the clipboard;
transfer only to the intended owner. A local grant alone is not proof
that the other device confirmed it. The wizard does not open a session.

## Reviewed local revocation and pending invitation cancellation

The desktop Manage Saved Links action uses the same exclusive Vault
as signed enrollment. Its two independent local gestures review and
confirm the removal of a single exact directional pin. The backend
authenticates the current ciphertext and compares alias, direction,
identity and route against the complete reviewed Peer before writing.
Canceling a pending invitation compares the complete Invitation,
including nonce, route and expiry; a stale review cannot cancel a
replacement. Removing a grant does not erase replay receipts or the
opposite-direction pin. The old signed reply cannot complete a canceled
local pending offer. A remote device's already saved grant is not
modified by this operation. No change to vault schema or wire format.
