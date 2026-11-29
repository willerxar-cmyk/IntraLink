//! Isolated generated local vault and actual X11 review interaction.
//! Never run the driver on the user's normal desktop.
use super::*;
use intralink_core::Role;
use intralink_vault::{Direction, PairingRoute};
use std::{process::Command, thread};

fn xdo(args: &[&str]) -> Result<String> {
    let output = Command::new("xdotool").args(args).output()?;
    ensure!(
        output.status.success(),
        "Local fixture driver {:?}: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

fn find_window(pattern: &str) -> Result<String> {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Ok(id) = xdo(&["search", "--onlyvisible", "--name", pattern])
            && !id.is_empty()
            && id.lines().count() == 1
        {
            return Ok(id);
        }
        ensure!(
            Instant::now() < deadline,
            "Expected fixture window not available: {pattern}"
        );
        thread::sleep(Duration::from_millis(30));
    }
}

fn click(window: &str, x: &str, y: &str) -> Result<()> {
    xdo(&["windowfocus", "--sync", window])?;
    xdo(&["mousemove", "--window", window, x, y])?;
    thread::sleep(Duration::from_millis(100));
    xdo(&["mousedown", "1"])?;
    thread::sleep(Duration::from_millis(120));
    xdo(&["mouseup", "1"])?;
    thread::sleep(Duration::from_millis(120));
    Ok(())
}

const MENU: &str = r"^IntraLink \| Secure connection$";
const REVIEW: &str = r"^IntraLink \| Review local link management$";

fn driver(approve: bool) -> Result<()> {
    let menu = find_window(MENU)?;
    click(&menu, "180", "178")?;
    let review = find_window(REVIEW)?;
    if !approve {
        click(&review, "130", "487")?;
        return Ok(());
    }
    // A confirmation without prior verification must not commit.
    click(&review, "780", "489")?;
    ensure!(
        find_window(REVIEW)? == review,
        "Unverified confirmation closed review"
    );
    click(&review, "200", "423")?;
    click(&review, "780", "489")?;
    Ok(())
}

fn interact(vault: &Vault, profile: &Profile, password: &[u8], approve: bool) -> Result<()> {
    let thread = thread::spawn(move || {
        let result = driver(approve);
        if result.is_err() {
            for title in [REVIEW, MENU] {
                if let Ok(id) = xdo(&["search", "--onlyvisible", "--name", title])
                    && !id.is_empty()
                    && id.lines().count() == 1
                {
                    let _ = xdo(&["windowfocus", "--sync", &id]);
                    let _ = xdo(&["keydown", "Escape"]);
                    thread::sleep(Duration::from_millis(120));
                    let _ = xdo(&["keyup", "Escape"]);
                }
            }
        }
        result
    });
    let result = super::run(vault, profile, password);
    let driven = thread
        .join()
        .map_err(|_| anyhow::anyhow!("Local fixture driver panicked"))?;
    driven?;
    if approve {
        result
    } else {
        ensure!(
            result.is_err_and(|error| error.is::<pairing_form::Canceled>()),
            "Canceled review unexpectedly succeeded"
        );
        Ok(())
    }
}

#[test]
#[ignore = "requires dedicated authenticated Xvfb; generated vault and local review only"]
fn native_xvfb_guided_link_removal_requires_separate_review() -> Result<()> {
    let display = std::env::var("DISPLAY")?;
    ensure!(
        std::env::var("INTRALINK_X11_TEST_DISPLAY").as_deref() == Ok(display.as_str()),
        "Dedicated Xvfb required"
    );
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("links.vault");
    let password = b"generated fixture passphrase";
    let mut profile = Profile::new(Role::Hybrid);
    let id = Profile::new(Role::Hybrid).public_id();
    let inbound = Peer::new("a-base", id, Direction::Inbound, None)?;
    let outbound = Peer::new_with_route(
        "z-client",
        id,
        Direction::Outbound,
        Some(PairingRoute::native_peer()),
    )?;
    profile.add_peer(inbound)?;
    profile.add_peer(outbound.clone())?;
    let vault = Vault::lock(&path)?;
    vault.initialize(&profile, password)?;
    let original = std::fs::read(&path)?;
    interact(&vault, &profile, password, false)?;
    assert_eq!(std::fs::read(&path)?, original);
    interact(&vault, &profile, password, true)?;
    assert_ne!(std::fs::read(&path)?, original);
    let loaded = vault.load(password)?;
    assert_eq!(loaded.public_id(), profile.public_id());
    assert_eq!(loaded.role(), profile.role());
    assert_eq!(loaded.peers(), &[outbound]);
    println!(
        "GUIDED_LINK_NATIVE_PASS cancel_bytes_unchanged=true unverified_confirm_rejected=true directional_removal=true"
    );
    Ok(())
}
