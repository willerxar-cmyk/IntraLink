//! Local saved-link management. This module never opens a network session.
//! It consumes a reviewed exact grant or outstanding signed invitation only
//! while the caller owns the exclusive authenticated vault.
use super::{
    pairing::{ACCENT, INK, MUTED, label},
    pairing_form,
    screen_review::approve_local_page,
};
use anyhow::{Context, Result, ensure};
use intralink_vault::{Direction, Invitation, Peer, Profile, Vault};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    Link(Peer),
    Pending(Invitation),
}

fn entries(profile: &Profile) -> Vec<Entry> {
    let mut peers = profile.peers().to_vec();
    peers.sort_by(|a, b| {
        a.name()
            .to_ascii_lowercase()
            .cmp(&b.name().to_ascii_lowercase())
            .then_with(|| a.name().cmp(b.name()))
    });
    let mut result = peers.into_iter().map(Entry::Link).collect::<Vec<_>>();
    if let Some(invite) = profile.pending_invite() {
        result.insert(0, Entry::Pending(invite.clone()));
    }
    result
}

fn role_label(direction: Direction) -> &'static str {
    match direction {
        Direction::Inbound => "BASE",
        Direction::Outbound => "CLIENT",
    }
}

fn entry_label(entry: &Entry) -> Result<String> {
    match entry {
        Entry::Link(peer) => {
            let id = peer.identity()?.to_string();
            Ok(format!(
                "{} / {} / {}",
                role_label(peer.direction()),
                peer.name(),
                &id[id.len() - 8..]
            ))
        }
        Entry::Pending(invite) => {
            let id = invite.controller()?.to_string();
            Ok(format!("PENDING INVITATION / BASE {}", &id[id.len() - 8..]))
        }
    }
}

struct Review {
    heading: &'static str,
    name: String,
    id: String,
    route: String,
    explanation: &'static str,
    consequence: &'static str,
    action: &'static str,
}

fn review(entry: &Entry) -> Result<Review> {
    let result = match entry {
        Entry::Link(peer) => Review {
            heading: "REVIEW LOCAL LINK REMOVAL",
            name: format!("{} / {}", role_label(peer.direction()), peer.name()),
            id: peer.identity()?.to_string(),
            route: peer.pairing_route().map_or_else(
                || "INBOUND PIN / NO SAVED ADDRESS".into(),
                ToString::to_string,
            ),
            explanation: match peer.direction() {
                Direction::Inbound => "THIS BASE WILL NO LONGER BE AUTHORIZED TO CONNECT HERE",
                Direction::Outbound => {
                    "THIS DEVICE WILL NO LONGER INITIATE SESSIONS TO THIS CLIENT"
                }
            },
            consequence: "LOCAL ONLY / OTHER DEVICE MUST REMOVE ITS OWN LINK",
            action: "REMOVE LINK",
        },
        Entry::Pending(invite) => Review {
            heading: "REVIEW INVITATION CANCELLATION",
            name: format!("PENDING OFFER / EXPIRES UNIX {}", invite.expires()),
            id: invite.controller()?.to_string(),
            route: invite.route().to_string(),
            explanation: "THE OLD SIGNED REPLY CANNOT COMPLETE THIS LOCAL INVITATION",
            consequence: "NO EXISTING GRANT REMOVED / CREATE A NEW OFFER TO PAIR",
            action: "CANCEL INVITE",
        },
    };
    ensure!(
        result.id.len() == 64 && result.id.is_ascii(),
        "Unreviewable identity"
    );
    ensure!(
        result.route.is_ascii() && result.route.len() <= 288,
        "Unreviewable saved route"
    );
    Ok(result)
}

fn paint(canvas: &mut [u32], record: &Review, remaining: u64) {
    label(canvas, 48, 20, "INTRALINK / SAVED LINKS", 2, ACCENT);
    label(canvas, 48, 52, record.heading, 3, INK);
    label(canvas, 48, 103, &record.name, 2, INK);
    label(canvas, 48, 134, &record.id, 2, INK);
    label(canvas, 48, 165, "SAVED ROUTING DETAILS", 1, MUTED);
    for (i, line) in record.route.as_bytes().chunks(72).enumerate() {
        label(
            canvas,
            48,
            187 + i * 20,
            std::str::from_utf8(line).expect("validated ASCII"),
            2,
            INK,
        );
    }
    label(canvas, 48, 290, record.explanation, 2, INK);
    label(canvas, 48, 319, record.consequence, 2, ACCENT);
    label(
        canvas,
        48,
        350,
        "NO SESSION IS OPENED / NEW PAIRING REQUIRES EXPLICIT APPROVAL",
        1,
        MUTED,
    );
    label(
        canvas,
        48,
        382,
        &format!("REVIEW {remaining} S LEFT"),
        1,
        MUTED,
    );
}

#[allow(dead_code)]
pub(super) fn run(vault: &Vault, profile: &Profile, password: &[u8]) -> Result<()> {
    let records = entries(profile);
    ensure!(!records.is_empty(), "No local links or pending invitation");
    // Up to 128 links plus one pending invitation. Keep the list bounded
    // by separating the pending offer from the paged link selector.
    let has_pending = matches!(records.first(), Some(Entry::Pending(_)));
    let links = &records[usize::from(has_pending)..];
    let selected = if has_pending && !links.is_empty() {
        let action = pairing_form::choose(
            "MANAGE SAVED LINKS",
            "LOCAL ONLY / NO ONLINE PRESENCE OR REMOTE AUTHORITY",
            &["REVIEW SAVED DEVICES", "REVIEW PENDING INVITATION"],
        )?;
        if action == 1 {
            &records[0]
        } else {
            choose_link(links)?
        }
    } else if has_pending {
        &records[0]
    } else {
        choose_link(links)?
    };
    let reviewed = review(selected)?;
    approve_local_page(
        "IntraLink | Review local link management",
        Instant::now() + Duration::from_secs(300),
        reviewed.action,
        |canvas, remaining| paint(canvas, &reviewed, remaining),
    )?;
    match selected {
        Entry::Link(peer) => vault.revoke_reviewed(password, peer)?,
        Entry::Pending(invite) => vault.cancel_reviewed_invite(password, invite)?,
    }
    Ok(())
}

fn next_backup_path(vault_path: &Path) -> Result<PathBuf> {
    let parent = vault_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    for suffix in 0u32..64 {
        let name = if suffix == 0 {
            format!("intralink-backup-{stamp}.vault")
        } else {
            format!("intralink-backup-{stamp}-{suffix}.vault")
        };
        let candidate = parent.join(name);
        if !candidate.try_exists()? {
            return Ok(candidate);
        }
    }
    anyhow::bail!("Could not allocate a fresh non-clobbering backup filename")
}

pub(super) fn run_with_vault_settings(
    vault: &Vault,
    vault_path: &Path,
    profile: &Profile,
    password: &[u8],
    cb: &mut Option<arboard::Clipboard>,
) -> Result<&'static str> {
    let has_records = !entries(profile).is_empty();
    let mut actions = Vec::new();
    if has_records {
        actions.push("REVIEW SAVED LINKS OR INVITE");
    }
    actions.push("DEFAULT HTTPS RENDEZVOUS");
    actions.push("EXPORT ENCRYPTED VAULT BACKUP");
    let selected = pairing_form::choose(
        "MANAGE LINKS AND VAULT",
        "LOCAL ENCRYPTED PROFILE / NO REMOTE SESSION",
        &actions,
    )?;
    let chosen = actions[selected];
    match chosen {
        "REVIEW SAVED LINKS OR INVITE" => {
            run(vault, profile, password)?;
            Ok("LOCAL LINK OR INVITE UPDATED")
        }
        "DEFAULT HTTPS RENDEZVOUS" => {
            let saved = super::guided_rendezvous::configure_default(
                vault,
                profile.trusted_rendezvous(),
                password,
                cb,
            )?;
            Ok(if saved.is_some() {
                "DEFAULT HTTPS RENDEZVOUS SAVED"
            } else {
                "SAVED HTTPS RENDEZVOUS CLEARED"
            })
        }
        _ => {
            let destination = next_backup_path(vault_path)?;
            let filename = destination
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("intralink-backup.vault")
                .to_owned();
            approve_local_page(
                "IntraLink | Export encrypted vault backup",
                Instant::now() + Duration::from_secs(300),
                "EXPORT BACKUP",
                |canvas, remaining| {
                    label(canvas, 48, 20, "INTRALINK / VAULT BACKUP", 2, ACCENT);
                    label(canvas, 48, 52, "EXPORT ENCRYPTED BACKUP", 3, INK);
                    label(canvas, 48, 108, &profile.public_id().to_string(), 2, INK);
                    label(canvas, 48, 152, "NEW ARCHIVE IN VAULT DIRECTORY", 1, MUTED);
                    label(canvas, 48, 178, &filename, 2, INK);
                    label(
                        canvas,
                        48,
                        250,
                        "SEALED WITH ARGON2ID + CHACHA20POLY1305 (ILVAULT2)",
                        2,
                        INK,
                    );
                    label(
                        canvas,
                        48,
                        282,
                        "KEEP BOTH THIS FILE AND YOUR PASSPHRASE SAFE",
                        2,
                        ACCENT,
                    );
                    label(
                        canvas,
                        48,
                        382,
                        &format!("REVIEW {remaining} S LEFT"),
                        1,
                        MUTED,
                    );
                },
            )?;
            vault.export_backup(password, &destination)?;
            Ok("ENCRYPTED VAULT BACKUP EXPORTED")
        }
    }
}

fn choose_link(links: &[Entry]) -> Result<&Entry> {
    let labels = links.iter().map(entry_label).collect::<Result<Vec<_>>>()?;
    let selected = pairing_form::choose_list(
        "SAVED DEVICES",
        "SELECT ONE LINK TO REVIEW AND REMOVE",
        &labels,
    )?;
    links
        .get(selected)
        .context("Invalid reviewed link selection")
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::{Role, overview};
    use intralink_vault::{PairingRoute, Route};

    #[test]
    fn review_keeps_full_pin_direction_and_long_route() -> Result<()> {
        let id = Profile::new(Role::Host).public_id();
        let long_host = [
            "a".repeat(63),
            "b".repeat(63),
            "c".repeat(63),
            "d".repeat(61),
        ]
        .join(".");
        let peer = Peer::new(
            "x".repeat(48).as_str(),
            id,
            Direction::Outbound,
            Some(Route::new(&long_host, 65535)?),
        )?;
        let entry = Entry::Link(peer);
        let record = review(&entry)?;
        assert_eq!(record.id, id.to_string());
        assert!(record.route.contains(&long_host));
        assert_eq!(record.route.as_bytes().chunks(72).count(), 4);
        assert!(entry_label(&entry)?.len() <= 69);
        let mut canvas = vec![0; overview::WIDTH * overview::HEIGHT];
        paint(&mut canvas, &record, 120);
        assert!(canvas.contains(&ACCENT));
        Ok(())
    }

    #[test]
    fn management_lists_both_directions_and_pending_without_granting() -> Result<()> {
        let mut profile = Profile::new(Role::Hybrid);
        let id = Profile::new(Role::Hybrid).public_id();
        profile.add_peer(Peer::new_with_route(
            "Z-client",
            id,
            Direction::Outbound,
            Some(PairingRoute::native_peer()),
        )?)?;
        profile.add_peer(Peer::new("a-base", id, Direction::Inbound, None)?)?;
        let base = Profile::new(Role::Controller).public_id();
        profile.create_invite_with_route(base, PairingRoute::native_peer(), 1000, 300)?;
        let records = entries(&profile);
        assert_eq!(records.len(), 3);
        assert_eq!(review(&records[0])?.id, base.to_string());
        assert_eq!(review(&records[1])?.name, "BASE / a-base");
        assert_eq!(review(&records[2])?.name, "CLIENT / Z-client");
        assert_eq!(profile.peers().len(), 2);
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
#[path = "guided_links_native_tests.rs"]
mod native_tests;
