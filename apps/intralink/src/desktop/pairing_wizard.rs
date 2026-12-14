//! Graphical setup, signed pairing and explicitly reviewed screen sessions.
//! Runs inside a single persistent native window (`app_shell::Scope`) with
//! System Tray integration: closing the window parks IntraLink in the tray
//! (left-click reopens, right-click offers Open or Quit).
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

const SESSION_IDLE_SECS: u64 = 1800;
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
            Self::LanInvite => "2 / CREATE LOCAL NETWORK INVITATION",
            Self::Confirm => "3 / CONFIRM SIGNED BASE REPLY",
        }
    }

    fn home_label(self) -> &'static str {
        match self {
            Self::BaseCard => "SHOW MY BASE QR AND CONNECTION CARD",
            Self::Accept => "ACCEPT CLIENT INVITATION CODE",
            Self::NativeInvite => "CREATE DIRECT P2P INVITATION (INTERNET)",
            Self::LanInvite => "CREATE LOCAL NETWORK INVITATION (LAN)",
            Self::Confirm => "CONFIRM SIGNED BASE REPLY",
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

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Controller => "BASE",
        Role::Host => "CLIENT",
        Role::Hybrid => "HYBRID",
    }
}

fn root_close_label() -> &'static str {
    if super::app_shell::has_tray() {
        "HIDE TO TRAY"
    } else {
        "EXIT APP"
    }
}

enum SetupStep {
    Role,
    Name(Role),
    Passphrase(Role, String),
    ReviewCreate(Role, String, Zeroizing<String>),
}

fn setup(
    path: &Path,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<(Vault, Profile, Zeroizing<String>)> {
    let mut step = SetupStep::Role;
    loop {
        step = match step {
            SetupStep::Role => {
                let selected = pairing_form::choose_device_role(root_close_label())?;
                let role = if selected == 0 {
                    Role::Controller
                } else {
                    Role::Host
                };
                SetupStep::Name(role)
            }
            SetupStep::Name(role) => match pairing_form::entry(
                &format!("{} / NAME THIS DEVICE", role_name(role)),
                "CHOOSE A SHORT NAME YOU WILL RECOGNIZE",
                Kind::DeviceName,
                cb,
            ) {
                Ok(name) => SetupStep::Passphrase(role, name.trim().to_owned()),
                Err(err) if err.is::<pairing_form::Canceled>() => SetupStep::Role,
                Err(err) => return Err(err),
            },
            SetupStep::Passphrase(role, name) => match pairing_form::entry(
                "CREATE VAULT PASSWORD",
                "HIDDEN BY DEFAULT / SHOW PASSWORD MAY SIMPLIFY SOME CHARACTERS",
                Kind::Password,
                cb,
            ) {
                Ok(pass) => SetupStep::ReviewCreate(role, name, pass),
                Err(err) if err.is::<pairing_form::Canceled>() => SetupStep::Name(role),
                Err(err) => return Err(err),
            },
            SetupStep::ReviewCreate(role, name, pass) => {
                let profile = Profile::new_named(role, &name)?;
                let summary = format!(
                    "ROLE: {} / DEVICE: {} / NO REMOTE ACCESS APPROVED YET",
                    role_name(role),
                    profile.device_name().unwrap_or(&name)
                );
                match pairing_form::choose(
                    "CREATE LOCAL IDENTITY",
                    &summary,
                    &["CREATE IDENTITY AND OPEN DASHBOARD"],
                ) {
                    Ok(_) => {
                        let vault = Vault::lock(path)?;
                        vault.initialize(&profile, pass.as_bytes())?;
                        return Ok((vault, profile, pass));
                    }
                    Err(err) if err.is::<pairing_form::Canceled>() => {
                        SetupStep::Passphrase(role, name)
                    }
                    Err(err) => return Err(err),
                }
            }
        };
    }
}

fn unlock_vault(
    path: &Path,
    cb: &mut Option<arboard::Clipboard>,
    cached_pass: &mut Option<(Zeroizing<String>, std::time::Instant)>,
) -> Result<(Vault, Profile, Zeroizing<String>)> {
    loop {
        let pass = match cached_pass.as_ref() {
            Some((saved, _)) => saved.clone(),
            None => pairing_form::entry_with_back(
                "UNLOCK LOCAL IDENTITY",
                "ENTER YOUR VAULT PASSWORD (12 OR MORE UTF-8 BYTES)",
                Kind::Password,
                cb,
                root_close_label(),
                false,
            )?,
        };
        let vault = match Vault::lock(path) {
            Ok(vault) => vault,
            Err(_) => {
                drop(pass);
                eprintln!("Local vault unavailable; review local vault state");
                pairing_form::choose_root(
                    "LOCAL VAULT IN USE",
                    "CLOSE OTHER ACTIVE SESSIONS OR VAULT COMMANDS, THEN RETRY",
                    &["RETRY UNLOCK"],
                    root_close_label(),
                )?;
                continue;
            }
        };
        match vault.load(pass.as_bytes()) {
            Ok(profile) => {
                *cached_pass = Some((pass.clone(), std::time::Instant::now()));
                return Ok((vault, profile, pass));
            }
            Err(_) => {
                eprintln!("Vault unlock rejected; review password and local vault state");
                *cached_pass = None;
                drop(pass);
                drop(vault);
                pairing_form::choose_root(
                    "COULD NOT UNLOCK VAULT",
                    "CHECK YOUR PASSWORD AND LOCAL VAULT / THEN TRY AGAIN",
                    &["TRY AGAIN"],
                    root_close_label(),
                )?;
            }
        }
    }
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
        "PRESS CTRL+V TO PASTE THE PUBLIC CARD FROM THE BASE",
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
        "PRESS CTRL+V TO PASTE THE COMPLETE SIGNED CODE",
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
            Self::Manage => "VAULT SETTINGS, LINKS AND BACKUP",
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HomeSelection {
    Route(HomeAction),
    PairAction(Action),
}

fn direct_home_entries(profile: &Profile) -> Option<Vec<(HomeSelection, &'static str)>> {
    if profile.peers().is_empty() {
        match profile.role() {
            Role::Controller => {
                return Some(vec![
                    (
                        HomeSelection::PairAction(Action::BaseCard),
                        Action::BaseCard.home_label(),
                    ),
                    (
                        HomeSelection::PairAction(Action::Accept),
                        Action::Accept.home_label(),
                    ),
                    (
                        HomeSelection::Route(HomeAction::Manage),
                        HomeAction::Manage.label(),
                    ),
                ]);
            }
            Role::Host => {
                return Some(vec![
                    (
                        HomeSelection::PairAction(Action::NativeInvite),
                        Action::NativeInvite.home_label(),
                    ),
                    (
                        HomeSelection::PairAction(Action::LanInvite),
                        Action::LanInvite.home_label(),
                    ),
                    (
                        HomeSelection::PairAction(Action::Confirm),
                        Action::Confirm.home_label(),
                    ),
                    (
                        HomeSelection::Route(HomeAction::Manage),
                        HomeAction::Manage.label(),
                    ),
                ]);
            }
            Role::Hybrid => {}
        }
    }
    let mut list = home_actions(profile);
    if !list.contains(&HomeAction::Manage) {
        list.push(HomeAction::Manage);
    }
    (list.len() <= 5).then(|| {
        list.into_iter()
            .map(|action| (HomeSelection::Route(action), action.label()))
            .collect()
    })
}

fn dashboard_heading(profile: &Profile) -> String {
    let role = role_name(profile.role());
    match profile.device_name() {
        Some(name) if !name.trim().is_empty() => {
            let clean: String = name
                .chars()
                .map(super::overview::fold_glyph_char)
                .filter(|c| c.is_ascii_graphic() || *c == ' ')
                .take(24)
                .collect();
            if clean.trim().is_empty() {
                format!("INTRALINK {role} DASHBOARD")
            } else {
                format!("{role} / {}", clean.trim().to_ascii_uppercase())
            }
        }
        _ => format!("INTRALINK {role} DASHBOARD"),
    }
}

fn dashboard_detail(profile: &Profile) -> String {
    let clients = profile
        .peers()
        .iter()
        .filter(|peer| peer.direction() == Direction::Outbound)
        .count();
    let bases = profile.peers().len() - clients;
    let id = profile.public_id().to_string();
    let links = match profile.role() {
        Role::Controller if clients == 0 => "NO SAVED CLIENTS".into(),
        Role::Host if bases == 0 => "NO SAVED BASES".into(),
        Role::Controller if clients == 1 => "1 SAVED CLIENT".into(),
        Role::Controller => format!("{clients} SAVED CLIENTS"),
        Role::Host if bases == 1 => "1 SAVED BASE".into(),
        Role::Host => format!("{bases} SAVED BASES"),
        Role::Hybrid => format!("SAVED: {clients} CLIENTS / {bases} BASES"),
    };
    format!("ID {} / {links} / NOT LIVE STATUS", &id[..12])
}

fn choose_home(profile: &Profile, detail: &str) -> Result<HomeSelection> {
    let heading = dashboard_heading(profile);
    let close_label = if super::app_shell::has_tray() {
        "HIDE TO TRAY"
    } else {
        "LOCK AND EXIT"
    };
    if let Some(entries) = direct_home_entries(profile) {
        let labels = entries.iter().map(|(_, label)| *label).collect::<Vec<_>>();
        let index = pairing_form::choose_root(&heading, detail, &labels, close_label)?;
        return Ok(entries[index].0);
    }
    let mut actions = home_actions(profile);
    if !actions.contains(&HomeAction::Manage) {
        actions.push(HomeAction::Manage);
    }
    let grouped = groups(&actions);
    let labels = grouped
        .iter()
        .map(|group| group.label())
        .collect::<Vec<_>>();
    loop {
        let selected = grouped[pairing_form::choose_root(&heading, detail, &labels, close_label)?];
        match selected {
            HomeGroup::Pair => return Ok(HomeSelection::Route(HomeAction::Pair)),
            HomeGroup::Manage => return Ok(HomeSelection::Route(HomeAction::Manage)),
            HomeGroup::Connect | HomeGroup::Receive => {
                let choices = actions
                    .iter()
                    .copied()
                    .filter(|a| a.group() == selected)
                    .collect::<Vec<_>>();
                let sub_labels = choices.iter().map(|a| a.label()).collect::<Vec<_>>();
                let title = if selected == HomeGroup::Connect {
                    "CONNECT TO CLIENTS"
                } else {
                    "ALLOW LOCAL ACCESS"
                };
                match pairing_form::choose(
                    title,
                    "SELECT A CAPABILITY / NO SESSION STARTS YET",
                    &sub_labels,
                ) {
                    Ok(choice) => return Ok(HomeSelection::Route(choices[choice])),
                    Err(err) if err.is::<pairing_form::Canceled>() => continue,
                    Err(err) => return Err(err),
                }
            }
        }
    }
}

fn is_fatal_window_exit(err: &anyhow::Error) -> bool {
    err.is::<super::app_shell::WindowClosed>() || err.is::<super::app_shell::QuitApp>()
}

fn run_pairing_action(
    action: Action,
    vault: Vault,
    mut profile: Profile,
    pass: Zeroizing<String>,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<()> {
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
        panel.show_copy(&code, heading, detail, expires, cb)?;
    } else if let Err(err) = pairing_form::choose(
        "PAIRING SAVED",
        "DEVICE LINKED / SESSION ACCESS STILL REQUIRES LOCAL APPROVAL",
        &["RETURN TO DASHBOARD"],
    ) && is_fatal_window_exit(&err)
    {
        return Err(err);
    }
    Ok(())
}

fn error_banner(_error: &anyhow::Error) -> &'static str {
    "CHECK INPUT, EXPIRATION OR SAVED STATE AND TRY AGAIN"
}

pub(crate) fn run(path: &Path) -> Result<()> {
    super::require_graphical_environment()?;
    let _shell = super::app_shell::Scope::enter_with_tray();
    let mut cb = None;
    let mut cached_pass: Option<(Zeroizing<String>, std::time::Instant)> = None;
    loop {
        if cached_pass
            .as_ref()
            .is_some_and(|(_, since)| since.elapsed().as_secs() >= SESSION_IDLE_SECS)
        {
            cached_pass = None;
        }
        let (vault, profile, pass) = if path.try_exists()? {
            match unlock_vault(path, &mut cb, &mut cached_pass) {
                Ok(unlocked) => unlocked,
                Err(error) if error.is::<super::app_shell::QuitApp>() => return Ok(()),
                Err(error)
                    if error.is::<pairing_form::Canceled>()
                        || error.is::<super::app_shell::WindowClosed>() =>
                {
                    if super::app_shell::wait_in_tray_or_exit() {
                        continue;
                    }
                    return Ok(());
                }
                Err(error) => return Err(error),
            }
        } else {
            match setup(path, &mut cb) {
                Ok((vault, profile, pass)) => {
                    cached_pass = Some((pass.clone(), std::time::Instant::now()));
                    (vault, profile, pass)
                }
                Err(error) if error.is::<super::app_shell::QuitApp>() => return Ok(()),
                Err(error)
                    if error.is::<pairing_form::Canceled>()
                        || error.is::<super::app_shell::WindowClosed>() =>
                {
                    if super::app_shell::wait_in_tray_or_exit() {
                        continue;
                    }
                    return Ok(());
                }
                Err(error) => return Err(error),
            }
        };

        let detail = dashboard_detail(&profile);
        let home_choice = match choose_home(&profile, &detail) {
            Ok(choice) => choice,
            Err(error) if error.is::<super::app_shell::QuitApp>() => return Ok(()),
            Err(error)
                if error.is::<pairing_form::Canceled>()
                    || error.is::<super::app_shell::WindowClosed>() =>
            {
                drop((profile, pass, vault));
                if super::app_shell::wait_in_tray_or_exit() {
                    continue;
                }
                return Ok(());
            }
            Err(error) => return Err(error),
        };

        let outcome = dispatch_home(home_choice, path, vault, profile, pass, &mut cb);
        match outcome {
            Ok(()) => {
                if let Some((_, since)) = &mut cached_pass {
                    *since = std::time::Instant::now();
                }
            }
            Err(error) if error.is::<super::app_shell::QuitApp>() => return Ok(()),
            Err(error) if error.is::<super::app_shell::WindowClosed>() => {
                if super::app_shell::wait_in_tray_or_exit() {
                    continue;
                }
                return Ok(());
            }
            Err(error) if error.is::<pairing_form::Canceled>() => {
                if let Some((_, since)) = &mut cached_pass {
                    *since = std::time::Instant::now();
                }
            }
            Err(error) => {
                let summary = error_banner(&error);
                eprintln!("Action not completed: {summary}");
                match pairing_form::choose(
                    "ACTION NOT COMPLETED",
                    summary,
                    &["RETURN TO DASHBOARD"],
                ) {
                    Err(close_err) if close_err.is::<super::app_shell::QuitApp>() => return Ok(()),
                    Err(close_err) if close_err.is::<super::app_shell::WindowClosed>() => {
                        if super::app_shell::wait_in_tray_or_exit() {
                            continue;
                        }
                        return Ok(());
                    }
                    _ => {}
                }
                if let Some((_, since)) = &mut cached_pass {
                    *since = std::time::Instant::now();
                }
            }
        }
    }
}

fn dispatch_home(
    selection: HomeSelection,
    path: &Path,
    vault: Vault,
    profile: Profile,
    pass: Zeroizing<String>,
    cb: &mut Option<arboard::Clipboard>,
) -> Result<()> {
    let selection = match selection {
        HomeSelection::PairAction(action) => {
            return run_pairing_action(action, vault, profile, pass, cb);
        }
        HomeSelection::Route(route) => route,
    };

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
                if let Err(err) = pairing_form::choose(
                    summary,
                    "LOCAL ENCRYPTED VAULT UPDATED / NO NEW REMOTE ACCESS",
                    &["RETURN TO DASHBOARD"],
                ) && is_fatal_window_exit(&err)
                {
                    return Err(err);
                }
            }
            Err(error) if error.is::<pairing_form::Canceled>() || is_fatal_window_exit(&error) => {
                return Err(error);
            }
            Err(_) => {
                eprintln!("Local management change could not be confirmed");
                if let Err(err) = pairing_form::choose(
                    "CHECK LOCAL VAULT",
                    "CHANGE COULD NOT BE CONFIRMED / REVIEW SAVED STATE",
                    &["RETURN TO DASHBOARD"],
                ) && is_fatal_window_exit(&err)
                {
                    return Err(err);
                }
            }
        }
        return Ok(());
    }

    if selection == HomeAction::Pair {
        let choices = actions(profile.role());
        let labels: Vec<_> = choices.iter().map(|a| a.label()).collect();
        let action = choices[pairing_form::choose(
            "CONNECT A DEVICE",
            "PAIRING DOES NOT START SCREEN SHARING OR INPUT",
            &labels,
        )?];
        return run_pairing_action(action, vault, profile, pass, cb);
    }

    let native = if matches!(
        selection,
        HomeAction::NativeScreens | HomeAction::ShareNative
    ) {
        let chosen = super::guided_rendezvous::select_or_enter(profile.trusted_rendezvous(), cb)?;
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
        crate::local::run_async(|| super::guided_host::run(path, pass, identity, role, native, cb))
    } else {
        crate::local::run_async(|| {
            super::workspace::run_graphical(path, pass, identity, role, native)
        })
    };
    match result {
        Ok(()) => Ok(()),
        Err(error) if error.is::<pairing_form::Canceled>() || is_fatal_window_exit(&error) => {
            Err(error)
        }
        Err(error) => {
            let (title, detail) = super::session_notice::guidance(&error);
            eprintln!("Guided device session: {title} / {detail}");
            if let Err(err) = pairing_form::choose(title, detail, &["RETURN TO DASHBOARD"])
                && is_fatal_window_exit(&err)
            {
                return Err(err);
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_banner_uses_fixed_copy_for_private_error_details() {
        let first = anyhow::anyhow!("synthetic private detail A");
        let second = anyhow::anyhow!("synthetic private detail B");
        assert_eq!(error_banner(&first), error_banner(&second));
        assert_eq!(
            error_banner(&first),
            "CHECK INPUT, EXPIRATION OR SAVED STATE AND TRY AGAIN"
        );
    }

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
    fn fresh_base_and_client_dashboards_expose_immediate_direct_actions() -> Result<()> {
        let base = Profile::new_named(Role::Controller, "Estacao-Base")?;
        let base_entries = direct_home_entries(&base).expect("Direct BASE dashboard");
        assert_eq!(
            base_entries.iter().map(|(sel, _)| *sel).collect::<Vec<_>>(),
            vec![
                HomeSelection::PairAction(Action::BaseCard),
                HomeSelection::PairAction(Action::Accept),
                HomeSelection::Route(HomeAction::Manage),
            ]
        );
        assert_eq!(dashboard_heading(&base), "BASE / ESTACAO-BASE");

        let client = Profile::new_named(Role::Host, "Notebook-Remoto")?;
        let client_entries = direct_home_entries(&client).expect("Direct CLIENT dashboard");
        assert_eq!(
            client_entries
                .iter()
                .map(|(sel, _)| *sel)
                .collect::<Vec<_>>(),
            vec![
                HomeSelection::PairAction(Action::NativeInvite),
                HomeSelection::PairAction(Action::LanInvite),
                HomeSelection::PairAction(Action::Confirm),
                HomeSelection::Route(HomeAction::Manage),
            ]
        );
        assert_eq!(dashboard_heading(&client), "CLIENT / NOTEBOOK-REMOTO");
        Ok(())
    }

    #[test]
    fn dashboard_heading_folds_latin_diacritics_and_falls_back_for_non_ascii_symbols() -> Result<()>
    {
        let sao_paulo = Profile::new_named(Role::Controller, "Estação São Paulo")?;
        assert_eq!(dashboard_heading(&sao_paulo), "BASE / ESTACAO SAO PAULO");

        let no_dagua = Profile::new_named(Role::Host, "Nó d'Água")?;
        assert_eq!(dashboard_heading(&no_dagua), "CLIENT / NO D'AGUA");

        let latin = Profile::new_named(Role::Hybrid, "Árvore Çãéíõúñÿ 24-Caracteres-Extras")?;
        assert_eq!(
            dashboard_heading(&latin),
            "HYBRID / ARVORE CAEIOUNY 24-CARAC"
        );

        let symbols_only = Profile::new_named(Role::Controller, "⚡ ★ 東京")?;
        assert_eq!(dashboard_heading(&symbols_only), "INTRALINK BASE DASHBOARD");
        Ok(())
    }
    #[test]
    fn dashboard_detail_reports_saved_links_not_live_presence() -> Result<()> {
        let mut base = Profile::new(Role::Controller);
        let client = Profile::new(Role::Host);
        assert!(dashboard_detail(&base).ends_with("NO SAVED CLIENTS / NOT LIVE STATUS"));
        assert!(dashboard_detail(&client).ends_with("NO SAVED BASES / NOT LIVE STATUS"));
        assert!(
            dashboard_detail(&Profile::new(Role::Hybrid))
                .ends_with("SAVED: 0 CLIENTS / 0 BASES / NOT LIVE STATUS")
        );
        base.add_peer(Peer::new_with_route(
            "client",
            client.public_id(),
            Direction::Outbound,
            Some(PairingRoute::native_peer()),
        )?)?;
        assert!(dashboard_detail(&base).ends_with("1 SAVED CLIENT / NOT LIVE STATUS"));
        Ok(())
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
        assert!(direct_home_entries(&client).is_some());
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
        assert!(direct_home_entries(&base).is_some());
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
