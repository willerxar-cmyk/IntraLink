//! Explicit local vault backup, restore and trusted HTTPS rendezvous commands.
//! Passphrases are always read from the interactive no-echo terminal; existing
//! vault or backup files are never overwritten.
use std::path::{Path, PathBuf};

use anyhow::{Result, ensure};
use clap::Subcommand;
use intralink_vault::{Vault, validate_rendezvous_origin};

use crate::local::{approve, prompt_password};

#[derive(Subcommand)]
pub(crate) enum VaultCommand {
    /// Export an authenticated encrypted backup (`ILVAULT2`) without overwriting files.
    BackupVault {
        /// Destination file path (must not already exist).
        #[arg(long)]
        output: PathBuf,
    },
    /// Restore an encrypted vault backup into a new local vault file.
    RestoreVault {
        /// Source backup file created with `backup-vault` or guided backup.
        #[arg(long)]
        input: PathBuf,
    },
    /// Save or clear the default owner-trusted HTTPS rendezvous bootstrap origin.
    SetRendezvous {
        /// Explicit HTTPS origin (`https://host[:port]`).
        #[arg(long, required_unless_present = "clear", conflicts_with = "clear")]
        origin: Option<String>,
        /// Clear any saved default HTTPS rendezvous origin.
        #[arg(long)]
        clear: bool,
    },
}

impl VaultCommand {
    pub(crate) fn run(self, vault_path: &Path) -> Result<()> {
        match self {
            Self::BackupVault { output } => backup_vault(vault_path, &output),
            Self::RestoreVault { input } => restore_vault(&input, vault_path),
            Self::SetRendezvous { origin, clear } => {
                set_rendezvous(vault_path, origin.as_deref(), clear)
            }
        }
    }
}

fn backup_vault(vault_path: &Path, output: &Path) -> Result<()> {
    ensure!(
        !output.try_exists()?,
        "Backup destination already exists; choose a new file path"
    );
    let vault = Vault::lock(vault_path)?;
    let password = prompt_password()?;
    let profile = vault.load(password.as_bytes())?;
    println!("Public identity: {}", profile.public_id());
    println!("Backup destination: {}", output.display());
    drop(profile);
    approve(
        "Export an authenticated encrypted copy of this local vault? Keep both the backup file and passphrase safe.",
    )?;
    let id = vault.export_backup(password.as_bytes(), output)?;
    println!(
        "Encrypted vault backup written for {id}: {}",
        output.display()
    );
    Ok(())
}

fn restore_vault(input: &Path, vault_path: &Path) -> Result<()> {
    ensure!(
        input.is_file(),
        "Backup archive not found or not a regular file"
    );
    ensure!(
        !vault_path.try_exists()?,
        "Local vault already exists; refusing to overwrite existing identity"
    );
    let password = prompt_password()?;
    approve(
        "Restore this encrypted backup into a new local vault? Existing files are never overwritten.",
    )?;
    let id = Vault::import_backup(input, vault_path, password.as_bytes())?;
    println!("Restored local vault for public identity: {id}");
    Ok(())
}

fn set_rendezvous(vault_path: &Path, origin: Option<&str>, clear: bool) -> Result<()> {
    let canonical = match (origin, clear) {
        (Some(raw), false) => Some(validate_rendezvous_origin(raw)?),
        (None, true) => None,
        _ => anyhow::bail!("Specify either --origin https://host[:port] or --clear"),
    };
    let vault = Vault::lock(vault_path)?;
    let password = prompt_password()?;
    let profile = vault.load(password.as_bytes())?;
    println!("Local identity: {}", profile.public_id());
    match &canonical {
        Some(next) => println!("New default HTTPS rendezvous: {next}"),
        None => println!("Clearing saved default HTTPS rendezvous."),
    }
    drop(profile);
    approve(
        "Save this local HTTPS rendezvous preference? Peer approval is still required per session.",
    )?;
    match vault.set_trusted_rendezvous(password.as_bytes(), canonical.as_deref())? {
        Some(saved) => println!("Saved default HTTPS rendezvous: {saved}"),
        None => println!("Cleared saved HTTPS rendezvous."),
    }
    Ok(())
}
