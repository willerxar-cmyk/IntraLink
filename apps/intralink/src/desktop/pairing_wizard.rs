//! Graphical local setup and signed pairing using the existing encrypted
//! vault and enrollment protocol. No listener, session or implicit grant.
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
            let field = pairing_form::entry(
                "LOCAL NETWORK ADDRESS",
                "ENTER THIS CLIENT PRIVATE IPV4 / PORT OPTIONAL",
                Kind::PrivateRoute,
                cb,
            )?;
            let local = pairing_form::private_route(&field).context("Invalid private IPv4")?;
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

pub(crate) fn run(path: &Path) -> Result<()> {
    super::require_graphical_environment()?;
    let mut cb = None;
    // Exactly one local action per unlock. No second unlock after creating
    // an identity, and no decrypted profile/password while displaying a code.
    let (vault, mut profile, pass) = if path.try_exists()? {
        let pass = password(&mut cb)?;
        let vault = Vault::lock(path)?;
        let profile = match vault.load(pass.as_bytes()) {
            Ok(profile) => profile,
            Err(error) => {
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
        (vault, profile, pass)
    } else {
        setup(path, &mut cb)?
    };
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
            let (code, panel, expires) = create_invite(&mut profile, action, &mut cb)?;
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
            let result = receive_code(&mut profile, action, &mut cb)?;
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
        if let Err(error) = panel.show_copy(&code, heading, detail, expires, &mut cb) {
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
