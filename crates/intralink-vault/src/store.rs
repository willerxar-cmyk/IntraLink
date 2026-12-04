//! Shared read-only capability leases; exclusive authenticated ciphertext writes.
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use tempfile::NamedTempFile;

use crate::{Invitation, Peer, Profile, RoleChange, envelope};

pub struct Vault {
    path: PathBuf,
    _lock: HeldLock,
}

/// A read-only profile lease for one explicitly approved desktop capability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionKind {
    Screen,
    Input,
}

impl SessionKind {
    fn suffix(self) -> &'static str {
        match self {
            Self::Screen => ".screen-session.lock",
            Self::Input => ".input-session.lock",
        }
    }
}

/// Holds an exclusive capability lock and a shared profile lock for its
/// entire lifetime. There is deliberately no initialize/save/rename/revoke
/// method on this type. Existing exclusive Vault users remain incompatible
/// with any running session, including older binaries and Android.
pub struct SessionVault {
    path: PathBuf,
    // Drop the capability lease before releasing the shared profile lease.
    _capability: HeldLock,
    _profile: HeldLock,
}

/// Own a successfully acquired lock. Explicit unlock before closing the
/// descriptor also releases the flock if a concurrent process spawn briefly
/// duplicated its open file description before close-on-exec. Never unlock
/// a file for which acquisition failed.
struct HeldLock(File);
impl HeldLock {
    fn shared(file: File) -> Result<Self> {
        fs2::FileExt::try_lock_shared(&file)
            .context("Vault is being edited or used by an exclusive command")?;
        Ok(Self(file))
    }

    fn exclusive(file: File) -> Result<Self> {
        fs2::FileExt::try_lock_exclusive(&file)?;
        Ok(Self(file))
    }
}
impl Drop for HeldLock {
    fn drop(&mut self) {
        if let Err(error) = fs2::FileExt::unlock(&self.0) {
            eprintln!("Local vault unlock failed: {error}");
        }
        // The handle is still closed by File's destructor.
    }
}

struct LockPaths {
    path: PathBuf,
    profile: PathBuf,
}

impl LockPaths {
    fn resolve(path: &Path) -> Result<Self> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent).context("Could not create vault directory")?;
        let parent = parent
            .canonicalize()
            .context("Could not resolve vault directory")?;
        let filename = path.file_name().context("Vault requires a file name")?;
        let path = parent.join(filename);
        reject_symlink(&path)?;
        let profile = sidecar(&path, ".lock")?;
        Ok(Self { path, profile })
    }
}

fn sidecar(path: &Path, suffix: &str) -> Result<PathBuf> {
    let mut filename = path
        .file_name()
        .context("Vault requires a file name")?
        .to_os_string();
    filename.push(suffix);
    Ok(path.with_file_name(filename))
}

fn open_lock(path: &Path) -> Result<File> {
    reject_symlink(path)?;
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options
        .open(path)
        .context("Could not open local vault lock")?;
    ensure!(
        lock.metadata()?.is_file(),
        "Vault lock must be a regular file"
    );
    Ok(lock)
}

fn load_profile(path: &Path, password: &[u8]) -> Result<Profile> {
    reject_symlink(path)?;
    let file = File::open(path).context("Could not open vault; initialize it first")?;
    ensure!(file.metadata()?.is_file(), "Vault must be a regular file");
    let mut bytes = Vec::new();
    file.take(envelope::MAX_FILE_SIZE as u64 + 1)
        .read_to_end(&mut bytes)?;
    envelope::open(&bytes, password)
}

impl SessionVault {
    pub fn lock(path: &Path, kind: SessionKind) -> Result<Self> {
        let paths = LockPaths::resolve(path)?;
        // All callers acquire the original profile lock first. A mutating
        // command can never interleave between capability admission and read.
        let profile = HeldLock::shared(open_lock(&paths.profile)?)?;
        // Do not create a session lane for an uninitialized profile.
        ensure!(
            paths.path.is_file(),
            "Could not open vault; initialize it first"
        );
        let capability = HeldLock::exclusive(open_lock(&sidecar(&paths.path, kind.suffix())?)?)
            .with_context(|| {
                format!("{kind:?} capability already in use; stop the other local command")
            })?;
        Ok(Self {
            path: paths.path,
            _capability: capability,
            _profile: profile,
        })
    }

    pub fn load(&self, password: &[u8]) -> Result<Profile> {
        load_profile(&self.path, password)
    }
}

impl Vault {
    pub fn lock(path: &Path) -> Result<Self> {
        let paths = LockPaths::resolve(path)?;
        let lock = HeldLock::exclusive(open_lock(&paths.profile)?).context(
            "Vault already in use; close active screen/input sessions or the other local command",
        )?;
        Ok(Self {
            path: paths.path,
            _lock: lock,
        })
    }

    pub fn initialize(&self, profile: &Profile, password: &[u8]) -> Result<()> {
        self.write(profile, password, false)
    }

    pub fn load(&self, password: &[u8]) -> Result<Profile> {
        load_profile(&self.path, password)
    }

    /// Authenticate the current ciphertext before replacing it. A normal save
    /// must preserve the installation identity and role; key rotation or a
    /// passphrase change requires a separate, explicitly authorized operation.
    pub fn save(&self, profile: &Profile, password: &[u8]) -> Result<()> {
        let current = self.load(password)?;
        ensure!(
            current.public_id() == profile.public_id(),
            "Cannot replace vault identity"
        );
        ensure!(
            current.role() == profile.role(),
            "Cannot replace vault role"
        );
        drop(current);
        self.write(profile, password, true)
    }

    /// Explicit authenticated role transition, independent of ordinary save.
    /// The caller reviews the expected impact while holding the same vault lock.
    pub fn change_role(&self, password: &[u8], expected: RoleChange) -> Result<RoleChange> {
        let mut current = self.load(password)?;
        let impact = current.role_change_impact(expected.next);
        ensure!(
            impact == expected,
            "Role change impact changed; review it again"
        );
        if impact.previous != impact.next {
            current.apply_role_change(impact.next);
            self.write(&current, password, true)?;
        }
        Ok(impact)
    }

    /// Remove exactly the locally reviewed grant under the exclusive vault
    /// lock. Never trust an alias alone or replace replay receipts.
    pub fn revoke_reviewed(&self, password: &[u8], expected: &Peer) -> Result<()> {
        let mut current = self.load(password)?;
        ensure!(
            current.peer(expected.name(), expected.direction())? == expected,
            "Reviewed peer changed; review again"
        );
        current.revoke(expected.name())?;
        self.write(&current, password, true)
    }

    /// Cancel only the reviewed outstanding offer, including its nonce.
    /// A replaced offer must never be canceled by an old review.
    pub fn cancel_reviewed_invite(&self, password: &[u8], expected: &Invitation) -> Result<()> {
        let mut current = self.load(password)?;
        ensure!(
            current.pending_invite() == Some(expected),
            "Outstanding invitation changed; review again"
        );
        current.cancel_invite()?;
        self.write(&current, password, true)
    }

    /// Rename without accepting a replacement identity or role from the caller.
    pub fn rename_device(&self, password: &[u8], name: &str) -> Result<()> {
        let mut current = self.load(password)?;
        current.rename_device(name)?;
        self.write(&current, password, true)
    }

    /// Persist or clear the owner-reviewed HTTPS rendezvous bootstrap origin.
    pub fn set_trusted_rendezvous(
        &self,
        password: &[u8],
        origin: Option<&str>,
    ) -> Result<Option<String>> {
        let mut current = self.load(password)?;
        current.set_trusted_rendezvous(origin)?;
        let saved = current.trusted_rendezvous().map(ToOwned::to_owned);
        self.write(&current, password, true)?;
        Ok(saved)
    }

    /// Export a freshly sealed authenticated copy (`ILVAULT2`) to a new path.
    /// Never overwrites an existing file or follows symlinks.
    pub fn export_backup(&self, password: &[u8], destination: &Path) -> Result<iroh::EndpointId> {
        let profile = self.load(password)?;
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent).context("Could not create backup directory")?;
        let parent = parent
            .canonicalize()
            .context("Could not resolve backup directory")?;
        let filename = destination
            .file_name()
            .context("Backup path requires a file name")?;
        let resolved = parent.join(filename);
        ensure!(
            resolved != self.path,
            "Backup destination must differ from the active vault path"
        );
        reject_symlink(&resolved)?;
        ensure!(
            !resolved.try_exists()?,
            "Backup destination already exists; refusing to overwrite"
        );
        let bytes = envelope::seal(&profile, password)?;
        let mut staging = NamedTempFile::new_in(&parent).context("Could not stage vault backup")?;
        staging.write_all(&bytes)?;
        staging.as_file().sync_all()?;
        staging.persist_noclobber(&resolved).map_err(|_| {
            anyhow::anyhow!("Could not write backup; existing file is never overwritten")
        })?;
        Ok(profile.public_id())
    }

    /// Authenticate an encrypted backup archive and initialize a new local vault
    /// without overwriting any existing profile.
    pub fn import_backup(
        source: &Path,
        destination: &Path,
        password: &[u8],
    ) -> Result<iroh::EndpointId> {
        let profile = load_profile(source, password)?;
        ensure!(
            !destination.try_exists()?,
            "Destination vault already exists; refusing to overwrite"
        );
        let target = Self::lock(destination)?;
        ensure!(
            source.canonicalize()? != target.path,
            "Backup source and destination must be distinct files"
        );
        target.initialize(&profile, password)?;
        Ok(profile.public_id())
    }

    fn write(&self, profile: &Profile, password: &[u8], replace: bool) -> Result<()> {
        reject_symlink(&self.path)?;
        let bytes = envelope::seal(profile, password)?;
        let parent = self.path.parent().context("Missing vault directory")?;
        let mut staging = NamedTempFile::new_in(parent).context("Could not stage vault update")?;
        staging.write_all(&bytes)?;
        staging.as_file().sync_all()?;
        if replace {
            staging
                .persist(&self.path)
                .map_err(|_| anyhow::anyhow!("Could not replace vault"))?;
        } else {
            staging.persist_noclobber(&self.path).map_err(|_| {
                anyhow::anyhow!("Could not create vault; existing vault is never overwritten")
            })?;
        }
        #[cfg(unix)]
        File::open(parent)?
            .sync_all()
            .context("Vault was written, but directory sync failed")?;
        Ok(())
    }
}

fn reject_symlink(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => ensure!(
            !metadata.file_type().is_symlink() && metadata.is_file(),
            "Vault and lock paths must be regular files"
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("Could not inspect local vault path"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Direction, PairingRoute, Route};
    use intralink_core::Role;

    #[cfg(unix)]
    #[test]
    fn explicit_unlock_releases_even_a_duplicated_open_description() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("profile.lock");
        let shared = HeldLock::shared(open_lock(&path)?)?;
        let duplicate = shared.0.try_clone()?;
        assert!(HeldLock::exclusive(open_lock(&path)?).is_err());
        drop(shared);
        let exclusive = HeldLock::exclusive(open_lock(&path)?)?;
        let other_duplicate = exclusive.0.try_clone()?;
        assert!(HeldLock::shared(open_lock(&path)?).is_err());
        drop(exclusive);
        let next = HeldLock::shared(open_lock(&path)?)?;
        drop((next, duplicate, other_duplicate));
        Ok(())
    }

    #[test]
    fn native_pairing_persists_identity_without_addresses_and_rejects_replay() -> Result<()> {
        use crate::PairingRoute;
        let directory = tempfile::tempdir()?;
        let password = b"temporary fixture passphrase";
        let host_path = directory.path().join("host.vault");
        let controller_path = directory.path().join("controller.vault");
        let mut host = Profile::new(Role::Host);
        let controller = Profile::new(Role::Controller);
        let mut wrong_controller = Profile::new(Role::Controller);
        let (host_id, controller_id) = (host.public_id(), controller.public_id());
        let offer =
            host.create_invite_with_route(controller_id, PairingRoute::native_peer(), 1000, 300)?;
        assert!(
            wrong_controller
                .accept_invite("host", &offer, 1001)
                .is_err()
        );
        Vault::lock(&host_path)?.initialize(&host, password)?;
        Vault::lock(&controller_path)?.initialize(&controller, password)?;
        drop((host, controller));
        let reply = {
            let vault = Vault::lock(&controller_path)?;
            let mut profile = vault.load(password)?;
            assert_eq!(profile.public_id(), controller_id);
            let reply = profile.accept_invite("host", &offer, 1001)?;
            vault.save(&profile, password)?;
            reply
        };
        {
            let vault = Vault::lock(&host_path)?;
            let mut profile = vault.load(password)?;
            assert_eq!(profile.public_id(), host_id);
            assert!(profile.peers().is_empty());
            profile.confirm_invite("base", &reply, 1002)?;
            assert_eq!(
                profile.peer("base", Direction::Inbound)?.identity()?,
                controller_id
            );
            vault.save(&profile, password)?;
        }
        {
            let vault = Vault::lock(&controller_path)?;
            let profile = vault.load(password)?;
            let peer = profile.peer("host", Direction::Outbound)?;
            assert_eq!(peer.identity()?, host_id);
            assert_eq!(peer.pairing_route(), Some(&PairingRoute::native_peer()));
            assert!(peer.route().is_none());
            let expected = peer.clone();
            let stale = Peer::new_with_route(
                "host",
                host_id,
                Direction::Outbound,
                Some(Route::new("192.168.1.20", 45100)?.into()),
            )?;
            assert!(vault.revoke_reviewed(password, &stale).is_err());
            vault.revoke_reviewed(password, &expected)?;
        }
        assert!(
            Vault::lock(&controller_path)?
                .load(password)?
                .accept_invite("host", &offer, 1003)
                .is_err()
        );
        assert!(
            Vault::lock(&host_path)?
                .load(password)?
                .confirm_invite("base", &reply, 1003)
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn reviewed_management_is_directional_and_cancels_only_exact_offer() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("local.vault");
        let password = b"generated local fixture";
        let mut profile = Profile::new(Role::Hybrid);
        let identity = profile.public_id();
        let other = Profile::new(Role::Hybrid).public_id();
        let outbound = Peer::new_with_route(
            "client",
            other,
            Direction::Outbound,
            Some(PairingRoute::native_peer()),
        )?;
        let inbound = Peer::new("base", other, Direction::Inbound, None)?;
        profile.add_peer(outbound.clone())?;
        profile.add_peer(inbound.clone())?;
        let mut target = Profile::new(Role::Controller);
        let first = profile.create_invite_with_route(
            target.public_id(),
            PairingRoute::native_peer(),
            1000,
            300,
        )?;
        let stale = Invitation::inspect_offer(&first, 1001)?;
        let offer = profile.create_invite_with_route(
            target.public_id(),
            PairingRoute::native_peer(),
            1001,
            300,
        )?;
        let reply = target.accept_invite("client", &offer, 1002)?;
        let expected = profile.pending_invite().context("Missing offer")?.clone();
        let vault = Vault::lock(&path)?;
        vault.initialize(&profile, password)?;
        let before = fs::read(&path)?;
        assert!(
            vault
                .revoke_reviewed(b"incorrect password", &inbound)
                .is_err()
        );
        assert!(vault.cancel_reviewed_invite(password, &stale).is_err());
        assert_eq!(fs::read(&path)?, before);
        vault.revoke_reviewed(password, &inbound)?;
        vault.cancel_reviewed_invite(password, &expected)?;
        assert!(vault.revoke_reviewed(password, &inbound).is_err());
        assert!(vault.cancel_reviewed_invite(password, &expected).is_err());
        drop(vault);
        let screen = SessionVault::lock(&path, SessionKind::Screen)?;
        assert!(Vault::lock(&path).is_err());
        drop(screen);
        let input = SessionVault::lock(&path, SessionKind::Input)?;
        assert!(Vault::lock(&path).is_err());
        drop(input);
        let vault = Vault::lock(&path)?;
        let mut persisted = vault.load(password)?;
        assert_eq!(persisted.public_id(), identity);
        assert_eq!(persisted.role(), Role::Hybrid);
        assert_eq!(persisted.peers(), &[outbound]);
        assert!(persisted.pending_invite().is_none());
        assert!(persisted.confirm_invite("target", &reply, 1003).is_err());
        Ok(())
    }

    #[test]
    fn pending_offer_and_replay_state_survive_vault_reopen() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let password = b"local test passphrase";
        let host_path = directory.path().join("host.vault");
        let controller_path = directory.path().join("controller.vault");
        let mut host = Profile::new(Role::Host);
        let controller = Profile::new(Role::Controller);
        let offer = host.create_invite(
            controller.public_id(),
            Route::new("localhost", 45100)?,
            1000,
            300,
        )?;
        Vault::lock(&host_path)?.initialize(&host, password)?;
        Vault::lock(&controller_path)?.initialize(&controller, password)?;
        drop(host);
        drop(controller);
        let acceptance = {
            let vault = Vault::lock(&controller_path)?;
            let mut controller = vault.load(password)?;
            let acceptance = controller.accept_invite("host", &offer, 1010)?;
            controller.revoke("host")?;
            vault.save(&controller, password)?;
            acceptance
        };
        {
            let vault = Vault::lock(&host_path)?;
            let mut host = vault.load(password)?;
            host.confirm_invite("controller", &acceptance, 1020)?;
            host.revoke("controller")?;
            vault.save(&host, password)?;
        }
        assert!(
            Vault::lock(&host_path)?
                .load(password)?
                .confirm_invite("controller", &acceptance, 1030)
                .is_err()
        );
        assert!(
            Vault::lock(&controller_path)?
                .load(password)?
                .accept_invite("host", &offer, 1030)
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn persistent_identity_and_revocation() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("profile.vault");
        let password = b"local test passphrase";
        let owner = Profile::new(Role::Controller);
        let host_id;
        {
            let vault = Vault::lock(&path)?;
            let mut profile = Profile::new(Role::Host);
            host_id = profile.public_id();
            profile.add_peer(Peer::new(
                "owner",
                owner.public_id(),
                Direction::Inbound,
                None,
            )?)?;
            vault.initialize(&profile, password)?;
            assert!(
                vault
                    .initialize(&Profile::new(Role::Host), password)
                    .is_err()
            );
            assert!(Vault::lock(&path).is_err());
        }
        {
            let vault = Vault::lock(&path)?;
            let mut profile = vault.load(password)?;
            assert_eq!(profile.public_id(), host_id);
            assert_eq!(
                profile.peer("owner", Direction::Inbound)?.identity()?,
                owner.public_id()
            );
            profile.revoke("owner")?;
            vault.save(&profile, password)?;
        }
        let vault = Vault::lock(&path)?;
        let profile = vault.load(password)?;
        assert_eq!(profile.public_id(), host_id);
        assert!(profile.peer("owner", Direction::Inbound).is_err());
        Ok(())
    }

    #[test]
    fn authenticated_role_changes_preserve_identity_and_replay_state() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("profile.vault");
        let password = b"local test passphrase";
        let vault = Vault::lock(&path)?;
        let mut local = Profile::new_named(Role::Hybrid, "Workstation")?;
        let mut remote = Profile::new(Role::Hybrid);
        let another = Profile::new(Role::Controller);
        let route = Route::new("localhost", 45100)?;
        let offer = remote.create_invite(local.public_id(), route.clone(), 1000, 300)?;
        local.accept_invite("remote", &offer, 1010)?;
        local.add_peer(Peer::new(
            "owner",
            another.public_id(),
            Direction::Inbound,
            None,
        )?)?;
        let pending = local.create_invite(remote.public_id(), route, 1011, 300)?;
        let acceptance = remote.accept_invite("local", &pending, 1012)?;
        let identity = local.public_id();
        vault.initialize(&local, password)?;
        let impact = local.role_change_impact(Role::Host);
        assert_eq!(impact.revoked_grants, 1);
        assert!(impact.canceled_invite);
        let original = fs::read(&path)?;
        assert!(vault.change_role(b"wrong test passphrase", impact).is_err());
        assert_eq!(fs::read(&path)?, original);
        let stale = RoleChange {
            revoked_grants: 0,
            ..impact
        };
        assert!(vault.change_role(password, stale).is_err());
        assert_eq!(fs::read(&path)?, original);
        assert_eq!(vault.change_role(password, impact)?, impact);
        let mut client = vault.load(password)?;
        assert_eq!(client.public_id(), identity);
        assert_eq!(client.device_name(), Some("Workstation"));
        assert_eq!(client.role(), Role::Host);
        assert!(client.peer("owner", Direction::Inbound).is_ok());
        assert!(client.peer("remote", Direction::Outbound).is_err());
        assert!(client.confirm_invite("late", &acceptance, 1013).is_err());
        let next = client.role_change_impact(Role::Controller);
        assert_eq!(next.revoked_grants, 1);
        vault.change_role(password, next)?;
        let mut base = vault.load(password)?;
        assert_eq!(base.public_id(), identity);
        assert!(base.peers().is_empty());
        assert!(base.accept_invite("replay", &offer, 1014).is_err());
        let unchanged = fs::read(&path)?;
        vault.change_role(password, base.role_change_impact(Role::Controller))?;
        assert_eq!(fs::read(&path)?, unchanged);
        vault.rename_device(password, "Desk 2")?;
        assert_eq!(vault.load(password)?.device_name(), Some("Desk 2"));
        assert_eq!(vault.load(password)?.public_id(), identity);
        let renamed = fs::read(&path)?;
        assert!(vault.rename_device(password, "bad\nname").is_err());
        assert_eq!(fs::read(&path)?, renamed);
        Ok(())
    }

    #[test]
    fn normal_save_still_rejects_role_changes() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("profile.vault");
        let password = b"local test passphrase";
        let vault = Vault::lock(&path)?;
        let mut profile = Profile::new(Role::Host);
        vault.initialize(&profile, password)?;
        let original = fs::read(&path)?;
        profile.apply_role_change(Role::Hybrid);
        assert!(vault.save(&profile, password).is_err());
        assert_eq!(fs::read(&path)?, original);
        Ok(())
    }

    #[test]
    fn save_rejects_wrong_password_and_identity_without_overwriting() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("profile.vault");
        let password = b"local test passphrase";
        let vault = Vault::lock(&path)?;
        let profile = Profile::new(Role::Host);
        vault.initialize(&profile, password)?;
        let original = fs::read(&path)?;
        assert!(vault.save(&profile, b"different test passphrase").is_err());
        assert_eq!(fs::read(&path)?, original);
        assert!(vault.save(&Profile::new(Role::Host), password).is_err());
        assert_eq!(fs::read(&path)?, original);
        assert_eq!(vault.load(password)?.public_id(), profile.public_id());
        Ok(())
    }

    #[test]
    fn save_rejects_corrupted_existing_ciphertext() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("profile.vault");
        let password = b"local test passphrase";
        let vault = Vault::lock(&path)?;
        let profile = Profile::new(Role::Controller);
        vault.initialize(&profile, password)?;
        let mut damaged = fs::read(&path)?;
        *damaged.last_mut().context("Missing authentication tag")? ^= 1;
        fs::write(&path, &damaged)?;
        assert!(vault.save(&profile, password).is_err());
        assert_eq!(fs::read(&path)?, damaged);
        Ok(())
    }
}
