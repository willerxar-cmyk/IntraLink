//! Graphical setup, signed pairing and explicitly reviewed screen sessions.
//! Reuse existing vault, capability leases and foreground engines; no implicit access.
use super::{
    pairing::{CodePanel, approve_window},
    pairing_form::{self, Kind},
};
use crate::enrollment::{Review, ReviewStage, ReviewTime, now};
use anyhow::{Context, Result, ensure};
use intralink_core::{Role, pair_card::Card};
use intralink_vault::{Direction, Invitation, PairingRoute, Peer, Profile, Route, Vault};
use std::path::Path;
use zeroize::Zeroizing;

const TTL: u64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    BaseCard,
    Accept,
    NativeInvite,
    LanInvite,
    Confirm,
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Self::BaseCard => "1 / SHOW MY BASE CONNECTION QR",
            Self::Accept => "2 / ACCEPT CLIENT INVITATION",
            Self::NativeInvite => "1 / CREATE DIRECT P2P INVITATION",
            Self::LanInvite => "1 / CREATE LOCAL NETWORK INVITATION",
            Self::Confirm => "3 / CONFIRM SIGNED BASE REPLY",
        }
    }
}

fn actions(role: Role) -> Vec<Action> {
    let mut actions = Vec::new();
    if role.can_initiate() {
        actions.extend([Action::BaseCard, Action::Accept]);
    }
    if role.can_receive() {
        actions.extend([Action::NativeInvite, Action::LanInvite, Action::Confirm]);
    }
    actions
}

fn password(cb: &mut Option<arboard::Clipboard>) -> Result<Zeroizing<String>> {
    pairing_form::entry(
        "UNLOCK LOCAL IDENTITY",
        "ENTER YOUR VAULT PASSPHRASE (12 OR MORE BYTES)",
        Kind::Password,
        cb,
    )
}

fn setup(
    path: &Path,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<(Vault, Profile, Zeroizing<String>)> {
    let role = match pairing_form::choose(
        "CHOOSE THIS DEVICE ROLE",
        "BASE CONTROLS / CLIENT RECEIVES",
        &["BASE / CONTROL OTHER DEVICES", "CLIENT / RECEIVE CONTROL"],
    )? {
        0 => Role::Controller,
        _ => Role::Host,
    };
    let name = pairing_form::entry(
        "NAME THIS DEVICE",
        "CHOOSE A SHORT NAME YOU WILL RECOGNIZE",
        Kind::DeviceName,
        cb,
    )?;
    let pass = password(cb)?;
    let repeat = pairing_form::entry(
        "REPEAT PASSPHRASE",
        "CONFIRM YOUR LOCAL VAULT PASSPHRASE",
        Kind::Password,
        cb,
    )?;
    ensure!(*pass == *repeat, "Passphrases do not match");
    drop(repeat);
    let profile = Profile::new_named(role, &name)?;
    pairing_form::choose(
        "CREATE LOCAL IDENTITY",
        "NO DEVICE OR REMOTE ACCESS IS APPROVED",
        &["CREATE ENCRYPTED IDENTITY"],
    )?;
    let vault = Vault::lock(path)?;
    vault.initialize(&profile, pass.as_bytes())?;
    Ok((vault, profile, pass))
}

fn base_card(profile: &Profile) -> Result<String> {
    ensure!(
        profile.role().can_initiate(),
        "Only BASE can show this card"
    );
    Ok(Card::new(&profile.public_id().to_string(), None)
        .context("Invalid local identity")?
        .encode())
}

fn create_invite(
    profile: &mut Profile,
    action: Action,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<(String, CodePanel, u64)> {
    ensure!(
        profile.role().can_receive(),
        "Only CLIENT can create an invitation"
    );
    let card = pairing_form::entry(
        "ADD THE BASE CONNECTION CARD",
        "COPY THE PUBLIC CARD FROM THE OTHER DEVICE",
        Kind::BaseCard,
        cb,
    )?;
    let base = Card::parse(&card).context("Invalid BASE card")?;
    ensure!(base.route().is_none(), "Expected a BASE card");
    let controller = base.identity().parse()?;
    ensure!(
        controller != profile.public_id(),
        "Self-enrollment is forbidden"
    );
    let route = match action {
        Action::NativeInvite => PairingRoute::native_peer(),
        Action::LanInvite => {
            let local = super::guided_host::choose_local_route(cb)?;
            Route::new(&local.ip().to_string(), local.port())?.into()
        }
        _ => anyhow::bail!("Invalid invitation action"),
    };
    approve_window(&Review {
        stage: ReviewStage::Issue,
        host: profile.public_id(),
        controller,
        route: &route,
        time: ReviewTime::New(TTL),
        name: None,
    })?;
    let created = now()?;
    let offer = profile.create_invite_with_route(controller, route, created, TTL)?;
    let expires = Invitation::inspect_offer(&offer, created)?.expires();
    let panel = CodePanel::new(&offer)?;
    Ok((offer, panel, expires))
}

fn receive_code(
    profile: &mut Profile,
    action: Action,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<Option<(String, CodePanel, u64)>> {
    let (stage, direction, title) = match action {
        Action::Accept => (
            ReviewStage::Accept,
            Direction::Outbound,
            "PASTE CLIENT INVITATION",
        ),
        Action::Confirm => (
            ReviewStage::Confirm,
            Direction::Inbound,
            "PASTE BASE SIGNED REPLY",
        ),
        _ => anyhow::bail!("Invalid signed-code action"),
    };
    let code = pairing_form::entry(
        title,
        "COPY THE COMPLETE SIGNED CODE FROM THE OTHER DEVICE",
        if action == Action::Accept {
            Kind::Offer
        } else {
            Kind::Reply
        },
        cb,
    )?;
    let invite = match action {
        Action::Accept => {
            ensure!(
                profile.role().can_initiate(),
                "Only BASE accepts invitations"
            );
            let invite = Invitation::inspect_offer(&code, now()?)?;
            ensure!(
                invite.controller()? == profile.public_id(),
                "Offer targets another BASE"
            );
            invite
        }
        Action::Confirm => {
            ensure!(profile.role().can_receive(), "Only CLIENT confirms replies");
            let invite = Invitation::inspect_acceptance(&code, now()?)?;
            ensure!(
                invite.host()? == profile.public_id(),
                "Reply targets another CLIENT"
            );
            invite
        }
        _ => unreachable!(),
    };
    let name = pairing_form::entry(
        "NAME THE OTHER DEVICE",
        "USE LETTERS / DIGITS / DASH OR UNDERSCORE",
        Kind::PeerName,
        cb,
    )?;
    let (id, route) = if direction == Direction::Outbound {
        (invite.host()?, Some(invite.route().clone()))
    } else {
        (invite.controller()?, None)
    };
    Peer::new_with_route(&name, id, direction, route)?;
    approve_window(&Review {
        stage,
        host: invite.host()?,
        controller: invite.controller()?,
        route: invite.route(),
        time: ReviewTime::Expires(invite.expires()),
        name: Some(&name),
    })?;
    if action == Action::Accept {
        let reply = profile.accept_invite(&name, &code, now()?)?;
        let panel = CodePanel::new(&reply)?;
        invite.check_time(now()?)?;
        Ok(Some((reply, panel, invite.expires())))
    } else {
        profile.confirm_invite(&name, &code, now()?)?;
        Ok(None)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HomeAction {
    LocalScreens,
    NativeScreens,
    ShareLocal,
    ShareNative,
    Control,
    AllowControl,
    Pair,
    Manage,
}

fn combined_available() -> bool {
    cfg!(any(
        all(
            target_os = "windows",
            feature = "input-preview",
            feature = "wgc-preview"
        ),
        all(target_os = "linux", feature = "input-x11-preview")
    ))
}

fn home_actions(profile: &Profile) -> Vec<HomeAction> {
    let mut choices = Vec::new();
    if profile.role().can_initiate() {
        if profile
            .peers()
            .iter()
            .any(super::device_picker::supports_private_screen)
        {
            choices.push(HomeAction::LocalScreens);
        }
        if profile
            .peers()
            .iter()
            .any(|peer| peer.direction() == Direction::Outbound)
        {
            choices.push(HomeAction::NativeScreens);
            if combined_available() {
                choices.push(HomeAction::Control);
            }
        }
    }
    if profile.role().can_receive()
        && profile
            .peers()
            .iter()
            .any(|peer| peer.direction() == Direction::Inbound)
    {
        choices.push(HomeAction::ShareLocal);
        if combined_available() {
            choices.push(HomeAction::AllowControl);
        }
        if super::guided_host::native_available() {
            choices.push(HomeAction::ShareNative);
        }
    }
    choices.push(HomeAction::Pair);
    if !profile.peers().is_empty()
        || profile.pending_invite().is_some()
        || profile.trusted_rendezvous().is_some()
    {
        choices.push(HomeAction::Manage);
    }
    choices
}

impl HomeAction {
    fn label(self) -> &'static str {
        match self {
            Self::LocalScreens => "VIEW SCREENS / LOCAL WI-FI OR LAN",
            Self::NativeScreens => "VIEW SCREENS / INTERNET DIRECT P2P",
            Self::ShareLocal => "SHARE MY SCREEN / LOCAL WI-FI OR LAN",
            Self::ShareNative => "SHARE MY SCREEN / INTERNET DIRECT P2P",
            Self::Control => "CONTROL DEVICES / SCREEN AND KEYBOARD",
            Self::AllowControl => "ALLOW CONTROL / INDEPENDENT APPROVAL",
            Self::Pair => "PAIR A DEVICE / SECURE QR AND CODES",
            Self::Manage => "MANAGE SAVED LINKS & VAULT",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HomeGroup {
    Connect,
    Receive,
    Pair,
    Manage,
}
impl HomeGroup {
    fn label(self) -> &'static str {
        match self {
            Self::Connect => "CONNECT TO YOUR CLIENTS",
            Self::Receive => "SHARE SCREEN OR ALLOW CONTROL",
            Self::Pair => HomeAction::Pair.label(),
            Self::Manage => HomeAction::Manage.label(),
        }
    }
}
impl HomeAction {
    fn group(self) -> HomeGroup {
        match self {
            Self::LocalScreens | Self::NativeScreens | Self::Control => HomeGroup::Connect,
            Self::ShareLocal | Self::ShareNative | Self::AllowControl => HomeGroup::Receive,
            Self::Pair => HomeGroup::Pair,
            Self::Manage => HomeGroup::Manage,
        }
    }
}

fn groups(actions: &[HomeAction]) -> Vec<HomeGroup> {
    [
        HomeGroup::Connect,
        HomeGroup::Receive,
        HomeGroup::Pair,
        HomeGroup::Manage,
    ]
    .into_iter()
    .filter(|group| actions.iter().any(|action| action.group() == *group))
    .collect()
}

fn choose_home(profile: &Profile, detail: &str) -> Result<HomeAction> {
    let actions = home_actions(profile);
    let groups = groups(&actions);
    let labels = groups.iter().map(|group| group.label()).collect::<Vec<_>>();
    loop {
        let selected = groups[pairing_form::choose("YOUR DEVICES", detail, &labels)?];
        match selected {
            HomeGroup::Pair => return Ok(HomeAction::Pair),
            HomeGroup::Manage => return Ok(HomeAction::Manage),
            HomeGroup::Connect | HomeGroup::Receive => {
                let choices = actions
                    .iter()
                    .copied()
                    .filter(|a| a.group() == selected)
                    .collect::<Vec<_>>();
                let mut labels = choices.iter().map(|a| a.label()).collect::<Vec<_>>();
                labels.push("BACK TO YOUR DEVICES");
                let title = if selected == HomeGroup::Connect {
                    "CONNECT TO CLIENTS"
                } else {
                    "ALLOW LOCAL ACCESS"
                };
                let choice = pairing_form::choose(
                    title,
                    "SELECT A CAPABILITY / NO SESSION STARTS YET",
                    &labels,
                )?;
                if let Some(action) = choices.get(choice) {
                    return Ok(*action);
                }
            }
        }
    }
}

pub(crate) fn run(path: &Path) -> Result<()> {
    super::require_graphical_environment()?;
    let mut cb = None;
    let mut cached_pass: Option<(Zeroizing<String>, std::time::Instant)> = None;
    loop {
        if cached_pass
            .as_ref()
            .is_some_and(|(_, since)| since.elapsed().as_secs() >= TTL)
        {
            cached_pass = None;
        }
        match run_action(path, &mut cb, &mut cached_pass) {
            Ok(()) => {}
            Err(error) if error.is::<pairing_form::Canceled>() => return Ok(()),
            Err(error) => return Err(error),
        }
        // Vault file lock is already released before any QR display or session.
        // Allow immediate return to home within the bounded idle window, or explicit lock.
        match pairing_form::choose(
            "INTRALINK / HOME",
            "ACTION FINISHED / VAULT FILE LOCK RELEASED",
            &["RETURN TO HOME", "LOCK VAULT & EXIT"],
        ) {
            Ok(0) => {
                if let Some((_, since)) = &mut cached_pass {
                    *since = std::time::Instant::now();
                }
            }
            Ok(_) => return Ok(()),
            Err(error) if error.is::<pairing_form::Canceled>() => return Ok(()),
            Err(error) => return Err(error),
        }
    }
}

fn run_action(
    path: &Path,
    cb: &mut Option<arboard::Clipboard>,
    cached_pass: &mut Option<(Zeroizing<String>, std::time::Instant)>,
) -> Result<()> {
    let (vault, mut profile, pass) = if path.try_exists()? {
        let pass = match cached_pass.as_ref() {
            Some((saved, _)) => saved.clone(),
            None => password(cb)?,
        };
        let vault = match Vault::lock(path) {
            Ok(vault) => vault,
            Err(error) => {
                drop(pass);
                eprintln!("Local vault unavailable: {error:#}");
                pairing_form::choose(
                    "LOCAL VAULT NOT AVAILABLE",
                    "CLOSE ACTIVE SCREEN / INPUT SESSIONS OR OTHER VAULT ACTIONS",
                    &["BACK"],
                )?;
                return Ok(());
            }
        };
        let profile = match vault.load(pass.as_bytes()) {
            Ok(profile) => profile,
            Err(error) => {
                *cached_pass = None;
                drop(pass);
                drop(vault);
                let _ = pairing_form::choose(
                    "COULD NOT UNLOCK",
                    "CHECK PASSPHRASE AND LOCAL VAULT",
                    &["CLOSE"],
                );
                return Err(error);
            }
        };
        *cached_pass = Some((pass.clone(), std::time::Instant::now()));
        (vault, profile, pass)
    } else {
        let (vault, profile, pass) = setup(path, cb)?;
        *cached_pass = Some((pass.clone(), std::time::Instant::now()));
        (vault, profile, pass)
    };
    let role = match profile.role() {
        Role::Controller => "BASE",
        Role::Host => "CLIENT",
        Role::Hybrid => "HYBRID",
    };
    let clients = profile
        .peers()
        .iter()
        .filter(|peer| peer.direction() == Direction::Outbound)
        .count();
    let bases = profile.peers().len() - clients;
    let detail = format!("{role} / {clients} SAVED CLIENTS / {bases} SAVED BASES / NOT CONNECTED");
    let selection = choose_home(&profile, &detail)?;
    if selection == HomeAction::Manage {
        let result = super::guided_links::run_with_vault_settings(
            &vault,
            path,
            &profile,
            pass.as_bytes(),
            cb,
        );
        drop((profile, pass, vault));
        match result {
            Ok(summary) => {
                let _ = pairing_form::choose(
                    summary,
                    "LOCAL ENCRYPTED VAULT UPDATED / NO NEW REMOTE ACCESS",
                    &["DONE"],
                );
            }
            Err(error) if error.is::<pairing_form::Canceled>() => {}
            Err(error) => {
                eprintln!("Local management: {error:#}");
                pairing_form::choose(
                    "CHECK LOCAL VAULT",
                    "CHANGE COULD NOT BE CONFIRMED / REVIEW SAVED STATE",
                    &["BACK"],
                )?;
            }
        }
        return Ok(());
    }

    if selection != HomeAction::Pair {
        let native = if matches!(
            selection,
            HomeAction::NativeScreens | HomeAction::ShareNative
        ) {
            let chosen =
                super::guided_rendezvous::select_or_enter(profile.trusted_rendezvous(), cb)?;
            if let Some(origin) = &chosen.persist {
                let _ = vault.set_trusted_rendezvous(pass.as_bytes(), Some(origin));
            }
            Some(chosen.route)
        } else {
            None
        };
        #[cfg(any(
            all(target_os = "windows", feature = "input-preview"),
            all(target_os = "linux", feature = "input-x11-preview")
        ))]
        let routes = super::guided_control::RouteOptions::from_profile(
            &profile,
            selection == HomeAction::AllowControl,
        );
        let identity = profile.public_id();
        let role = profile.role();
        drop(profile);
        drop(vault);
        let result = if matches!(selection, HomeAction::Control | HomeAction::AllowControl) {
            #[cfg(any(
                all(target_os = "windows", feature = "input-preview"),
                all(target_os = "linux", feature = "input-x11-preview")
            ))]
            {
                let unlock = super::guided_control::Unlock::new(pass, identity, role);
                crate::local::run_async(|| {
                    super::guided_control::run(
                        path,
                        unlock,
                        selection == HomeAction::AllowControl,
                        routes,
                        cb,
                    )
                })
            }
            #[cfg(not(any(
                all(target_os = "windows", feature = "input-preview"),
                all(target_os = "linux", feature = "input-x11-preview")
            )))]
            {
                anyhow::bail!("Combined desktop control is unavailable in this build")
            }
        } else if matches!(selection, HomeAction::ShareLocal | HomeAction::ShareNative) {
            crate::local::run_async(|| {
                super::guided_host::run(path, pass, identity, role, native, cb)
            })
        } else {
            crate::local::run_async(|| {
                super::workspace::run_graphical(path, pass, identity, role, native)
            })
        };
        match result {
            Ok(()) => {}
            Err(error) if error.is::<pairing_form::Canceled>() => {}
            Err(error) => {
                eprintln!("Guided device session: {error:#}");
                let (title, detail) = super::session_notice::guidance(&error);
                pairing_form::choose(title, detail, &["BACK"])?;
            }
        }
        return Ok(());
    }
    let choices = actions(profile.role());
    let labels: Vec<_> = choices.iter().map(|a| a.label()).collect();
    let action = choices[pairing_form::choose(
        "CONNECT A DEVICE",
        "PAIRING DOES NOT START SCREEN SHARING OR INPUT",
        &labels,
    )?];
    let output = match action {
        Action::BaseCard => {
            let code = base_card(&profile)?;
            let panel = CodePanel::new(&code)?;
            Some((code, panel, None, "PUBLIC BASE QR", "SEND TO THE CLIENT"))
        }
        Action::NativeInvite | Action::LanInvite => {
            let (code, panel, expires) = create_invite(&mut profile, action, cb)?;
            vault.save(&profile, pass.as_bytes())?;
            Some((
                code,
                panel,
                Some(expires),
                "SIGNED INVITE",
                "NEXT / BASE ACCEPTS",
            ))
        }
        Action::Accept | Action::Confirm => {
            let result = receive_code(&mut profile, action, cb)?;
            vault.save(&profile, pass.as_bytes())?;
            result.map(|(code, panel, expires)| {
                (
                    code,
                    panel,
                    Some(expires),
                    "SIGNED REPLY",
                    "NEXT / CLIENT CONFIRMS",
                )
            })
        }
    };
    drop(profile);
    drop(pass);
    drop(vault);
    if let Some((code, panel, expires, heading, detail)) = output {
        if let Err(error) = panel.show_copy(&code, heading, detail, expires, cb) {
            return Err(
                error.context("Code display failed; any saved grant or invitation is unchanged")
            );
        }
    } else {
        // Confirmation is already persisted. Closing this notice is not a
        // rollback and never opens a remote session.
        let _ = pairing_form::choose(
            "PAIRING SAVED",
            "SESSION ACCESS STILL REQUIRES LOCAL APPROVAL",
            &["DONE"],
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roles_expose_only_their_local_actions() {
        assert_eq!(
            actions(Role::Controller),
            vec![Action::BaseCard, Action::Accept]
        );
        assert_eq!(
            actions(Role::Host),
            vec![Action::NativeInvite, Action::LanInvite, Action::Confirm]
        );
        assert_eq!(actions(Role::Hybrid).len(), 5);
        assert!(base_card(&Profile::new(Role::Host)).is_err());
    }
    #[test]
    fn home_route_actions_reflect_saved_grants_without_claiming_connectivity() -> Result<()> {
        let mut base = Profile::new(Role::Controller);
        let mut client = Profile::new(Role::Host);
        assert_eq!(home_actions(&base), vec![HomeAction::Pair]);
        assert_eq!(home_actions(&client), vec![HomeAction::Pair]);
        client.add_peer(Peer::new(
            "base",
            base.public_id(),
            Direction::Inbound,
            None,
        )?)?;
        let mut expected = vec![HomeAction::ShareLocal];
        if combined_available() {
            expected.push(HomeAction::AllowControl);
        }
        if super::super::guided_host::native_available() {
            expected.push(HomeAction::ShareNative);
        }
        expected.extend([HomeAction::Pair, HomeAction::Manage]);
        assert_eq!(home_actions(&client), expected);
        base.add_peer(Peer::new_with_route(
            "native",
            client.public_id(),
            Direction::Outbound,
            Some(PairingRoute::native_peer()),
        )?)?;
        let mut expected_base = vec![HomeAction::NativeScreens];
        if combined_available() {
            expected_base.push(HomeAction::Control);
        }
        expected_base.extend([HomeAction::Pair, HomeAction::Manage]);
        assert_eq!(home_actions(&base), expected_base);
        base.add_peer(Peer::new(
            "public",
            Profile::new(Role::Host).public_id(),
            Direction::Outbound,
            Some(Route::new("8.8.8.8", 45100)?),
        )?)?;
        assert_eq!(home_actions(&base), expected_base);
        base.add_peer(Peer::new(
            "lan",
            Profile::new(Role::Host).public_id(),
            Direction::Outbound,
            Some(Route::new("192.168.1.10", 45100)?),
        )?)?;
        expected_base.insert(0, HomeAction::LocalScreens);
        assert_eq!(home_actions(&base), expected_base);
        Ok(())
    }
    #[test]
    fn hybrid_home_is_grouped_and_empty_profile_has_only_pairing() -> Result<()> {
        let mut hybrid = Profile::new(Role::Hybrid);
        assert_eq!(groups(&home_actions(&hybrid)), vec![HomeGroup::Pair]);
        let peer = Profile::new(Role::Hybrid).public_id();
        hybrid.add_peer(Peer::new(
            "client",
            peer,
            Direction::Outbound,
            Some(Route::new("192.168.1.20", 45100)?),
        )?)?;
        hybrid.add_peer(Peer::new("base", peer, Direction::Inbound, None)?)?;
        assert_eq!(
            groups(&home_actions(&hybrid)),
            vec![
                HomeGroup::Connect,
                HomeGroup::Receive,
                HomeGroup::Pair,
                HomeGroup::Manage
            ]
        );
        hybrid.revoke("client")?;
        hybrid.revoke("base")?;
        let controller = Profile::new(Role::Controller).public_id();
        hybrid.create_invite_with_route(controller, PairingRoute::native_peer(), 1000, TTL)?;
        assert_eq!(
            groups(&home_actions(&hybrid)),
            vec![HomeGroup::Pair, HomeGroup::Manage]
        );
        Ok(())
    }

    #[test]
    fn public_card_matches_android_and_signed_native_exchange() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let base_path = directory.path().join("base.vault");
        let client_path = directory.path().join("client.vault");
        let password = b"generated-test-passphrase-only";
        let base_vault = Vault::lock(&base_path)?;
        let client_vault = Vault::lock(&client_path)?;
        base_vault.initialize(&Profile::new(Role::Controller), password)?;
        client_vault.initialize(&Profile::new(Role::Host), password)?;
        let mut base = base_vault.load(password)?;
        let mut client = client_vault.load(password)?;
        let card = Card::parse(&base_card(&base)?).context("BASE card")?;
        assert!(card.route().is_none());
        assert_eq!(card.identity(), base.public_id().to_string());
        let offer = client.create_invite_with_route(
            card.identity().parse()?,
            PairingRoute::native_peer(),
            1000,
            TTL,
        )?;
        client_vault.save(&client, password)?;
        assert!(client_vault.load(password)?.peers().is_empty());
        let reply = base.accept_invite("client", &offer, 1001)?;
        base_vault.save(&base, password)?;
        client = client_vault.load(password)?;
        client.confirm_invite("base", &reply, 1002)?;
        client_vault.save(&client, password)?;
        client = client_vault.load(password)?;
        base = base_vault.load(password)?;
        assert_eq!(client.peers()[0].identity()?, base.public_id());
        assert!(base.peers()[0].pairing_route().unwrap().is_native());
        assert!(base.accept_invite("client2", &offer, 1003).is_err());
        assert!(client.confirm_invite("base2", &reply, 1003).is_err());
        Ok(())
    }
}
