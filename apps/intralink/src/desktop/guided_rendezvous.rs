//! Owner-reviewed HTTPS rendezvous selector and persistence helper.
//! Resolves a saved profile origin or `INTRALINK_RENDEZVOUS_URL` without
//! implicit connection or relay fallback; newly entered origins can be saved.
use anyhow::Result;
use intralink_transport::online::RelayRoute;
use intralink_vault::{Vault, validate_rendezvous_origin};

use super::pairing_form::{self, Kind};

pub(super) struct SelectedRendezvous {
    pub(super) route: RelayRoute,
    pub(super) persist: Option<String>,
}

fn validated_candidate(raw: &str) -> Option<(String, RelayRoute)> {
    let canonical = validate_rendezvous_origin(raw).ok()?;
    let route = pairing_form::rendezvous(&canonical).ok()?;
    Some((canonical, route))
}

pub(super) fn resolve_default(saved: Option<&str>, env_override: Option<&str>) -> Option<String> {
    if let Some(origin) = saved.and_then(|s| validated_candidate(s).map(|(c, _)| c)) {
        return Some(origin);
    }
    env_override.and_then(|s| validated_candidate(s).map(|(c, _)| c))
}

pub(super) fn short_origin(origin: &str) -> String {
    let stripped = origin
        .strip_prefix("https://")
        .unwrap_or(origin)
        .trim_end_matches('/');
    if stripped.len() <= 38 {
        stripped.to_owned()
    } else {
        format!("{}...", &stripped[..35])
    }
}

fn prompt_new_origin(cb: &mut Option<arboard::Clipboard>) -> Result<(String, RelayRoute)> {
    let entered = pairing_form::entry(
        "TRUSTED HTTPS RENDEZVOUS",
        "ENTER OR PASTE HTTPS ORIGIN (SAVED FOR NEXT TIME)",
        Kind::Rendezvous,
        cb,
    )?;
    let canonical = validate_rendezvous_origin(&entered)?;
    let route = pairing_form::rendezvous(&canonical)?;
    Ok((canonical, route))
}

pub(super) fn select_or_enter(
    saved: Option<&str>,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<SelectedRendezvous> {
    let env_raw = std::env::var("INTRALINK_RENDEZVOUS_URL").ok();
    if let Some(known) = resolve_default(saved, env_raw.as_deref()) {
        let reuse_label = format!("USE SAVED / {}", short_origin(&known));
        let choice = pairing_form::choose(
            "HTTPS RENDEZVOUS SERVER",
            "DIRECT P2P BOOTSTRAP / PEER APPROVAL STILL REQUIRED",
            &[&reuse_label, "ENTER ANOTHER HTTPS ORIGIN"],
        )?;
        if choice == 0 {
            let route = pairing_form::rendezvous(&known)?;
            let persist = if saved != Some(known.as_str()) {
                Some(known)
            } else {
                None
            };
            return Ok(SelectedRendezvous { route, persist });
        }
    }
    let (canonical, route) = prompt_new_origin(cb)?;
    Ok(SelectedRendezvous {
        route,
        persist: Some(canonical),
    })
}

pub(super) fn configure_default(
    vault: &Vault,
    current: Option<&str>,
    password: &[u8],
    cb: &mut Option<arboard::Clipboard>,
) -> Result<Option<String>> {
    if let Some(existing) = current {
        let detail = format!("CURRENT / {}", short_origin(existing));
        let choice = pairing_form::choose(
            "DEFAULT HTTPS RENDEZVOUS",
            &detail,
            &["SET NEW HTTPS ORIGIN", "CLEAR SAVED ORIGIN"],
        )?;
        if choice == 1 {
            return vault.set_trusted_rendezvous(password, None);
        }
    }
    let (canonical, _) = prompt_new_origin(cb)?;
    vault.set_trusted_rendezvous(password, Some(&canonical))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_origin_takes_precedence_and_invalid_env_is_ignored() {
        assert_eq!(
            resolve_default(
                Some("https://Relay.Example.org:8443"),
                Some("https://other.example.org")
            )
            .as_deref(),
            Some("https://relay.example.org:8443/")
        );
        assert_eq!(
            resolve_default(None, Some("https://beta.intralink.example:443")).as_deref(),
            Some("https://beta.intralink.example/")
        );
        assert_eq!(resolve_default(None, Some("http://insecure.example")), None);
        assert_eq!(
            resolve_default(None, Some("https://bad.example/path")),
            None
        );
        assert_eq!(
            short_origin("https://relay.example.org:8443/"),
            "relay.example.org:8443"
        );
    }
}
