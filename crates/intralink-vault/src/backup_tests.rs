use anyhow::Result;
use intralink_core::Role;

use crate::{Direction, PairingRoute, Peer, Profile, Route, Vault, validate_rendezvous_origin};

#[test]
fn trusted_rendezvous_persists_canonical_origin_and_clears_cleanly() -> Result<()> {
    assert_eq!(
        validate_rendezvous_origin("https://Relay.Example.org:8443")?,
        "https://relay.example.org:8443/"
    );
    assert_eq!(
        validate_rendezvous_origin("https://relay.example.org:443/")?,
        "https://relay.example.org/"
    );
    assert_eq!(
        validate_rendezvous_origin("https://[fd00::1]:8443")?,
        "https://[fd00::1]:8443/"
    );
    for invalid in [
        "",
        "http://relay.example.org",
        "https://relay.example.org/path",
        "https://user:pass@relay.example.org",
        "https://relay.example.org:0",
        "https://relay.example.org:0443",
        "https://0.0.0.0:8443",
    ] {
        assert!(validate_rendezvous_origin(invalid).is_err(), "{invalid}");
    }

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("profile.vault");
    let pass = b"generated-backup-test-passphrase";
    let vault = Vault::lock(&path)?;
    vault.initialize(&Profile::new_named(Role::Controller, "Escritório")?, pass)?;
    assert_eq!(
        vault
            .set_trusted_rendezvous(pass, Some("https://relay.intralink.example:8443"))?
            .as_deref(),
        Some("https://relay.intralink.example:8443/")
    );
    assert_eq!(
        vault.load(pass)?.trusted_rendezvous(),
        Some("https://relay.intralink.example:8443/")
    );
    assert!(
        vault
            .set_trusted_rendezvous(b"wrong-passphrase-123", None)
            .is_err()
    );
    assert_eq!(vault.set_trusted_rendezvous(pass, None)?, None);
    assert_eq!(vault.load(pass)?.trusted_rendezvous(), None);
    Ok(())
}

#[test]
fn encrypted_backup_roundtrip_preserves_identity_grants_and_refuses_overwrite() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source_path = dir.path().join("active.vault");
    let backup_path = dir.path().join("backups").join("active-backup.vault");
    let restored_path = dir.path().join("restored").join("profile.vault");
    let pass = b"generated-vault-backup-passphrase";

    let mut profile = Profile::new_named(Role::Hybrid, "Estação Principal")?;
    let expected_id = profile.public_id();
    let peer_id = Profile::new(Role::Host).public_id();
    profile.add_peer(Peer::new_with_route(
        "remote-node",
        peer_id,
        Direction::Outbound,
        Some(PairingRoute::native_peer()),
    )?)?;

    let vault = Vault::lock(&source_path)?;
    vault.initialize(&profile, pass)?;
    vault.set_trusted_rendezvous(pass, Some("https://bootstrap.example.net"))?;

    assert!(
        vault
            .export_backup(b"wrong-passphrase-123", &backup_path)
            .is_err()
    );
    assert!(!backup_path.exists());
    assert!(vault.export_backup(pass, &source_path).is_err());

    let exported_id = vault.export_backup(pass, &backup_path)?;
    assert_eq!(exported_id, expected_id);
    // Refuses to clobber an existing backup file.
    assert!(vault.export_backup(pass, &backup_path).is_err());
    drop(vault);

    // Wrong password or tampered backup never creates destination vault.
    assert!(Vault::import_backup(&backup_path, &restored_path, b"wrong-passphrase-123").is_err());
    assert!(!restored_path.exists());

    let imported_id = Vault::import_backup(&backup_path, &restored_path, pass)?;
    assert_eq!(imported_id, expected_id);
    // Refuses to overwrite an existing destination vault.
    assert!(Vault::import_backup(&backup_path, &restored_path, pass).is_err());

    let restored = Vault::lock(&restored_path)?.load(pass)?;
    assert_eq!(restored.public_id(), expected_id);
    assert_eq!(restored.device_name(), Some("Estação Principal"));
    assert_eq!(
        restored.trusted_rendezvous(),
        Some("https://bootstrap.example.net/")
    );
    assert_eq!(
        restored
            .peer("remote-node", Direction::Outbound)?
            .identity()?,
        peer_id
    );
    Ok(())
}

#[test]
fn vault_persists_valid_routable_origins_and_rejects_unroutable_or_malformed_hosts() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source_path = dir.path().join("hardened.vault");
    let backup_path = dir.path().join("hardened-backup.vault");
    let restored_path = dir.path().join("restored-hardened.vault");
    let pass = b"generated-hardened-vault-passphrase";

    let mut profile = Profile::new_named(Role::Hybrid, "Gateway Local")?;
    for (alias, host) in [
        ("loopback-node", "localhost"),
        ("relay-domain", "relay-01.intralink.example"),
        ("mapped-lan", "::ffff:192.168.1.10"),
        ("ula-node", "fd00::1"),
    ] {
        profile.add_peer(Peer::new(
            alias,
            Profile::new(Role::Host).public_id(),
            Direction::Outbound,
            Some(Route::new(host, 45100)?),
        )?)?;
    }
    for invalid_route_host in [
        "255.255.255.255",
        "0.1.2.3",
        "fe80::1",
        "[fe80::1]",
        "::ffff:0.0.0.0",
        "::ffff:255.255.255.255",
        "192.168.1.999",
        "192.168.01.10",
        "10.0.0.256",
        "10.0.0.1.2",
        "12345",
    ] {
        assert!(
            Route::new(invalid_route_host, 45100).is_err(),
            "{invalid_route_host}"
        );
    }

    let vault = Vault::lock(&source_path)?;
    vault.initialize(&profile, pass)?;

    for (raw, canonical) in [
        (
            "https://[::ffff:192.168.1.10]:8443",
            "https://[::ffff:192.168.1.10]:8443/",
        ),
        ("https://[fd00::1]:8443", "https://[fd00::1]:8443/"),
    ] {
        assert_eq!(
            vault.set_trusted_rendezvous(pass, Some(raw))?.as_deref(),
            Some(canonical)
        );
        assert_eq!(vault.load(pass)?.trusted_rendezvous(), Some(canonical));
    }

    let before = std::fs::read(&source_path)?;
    for invalid_origin in [
        "https://255.255.255.255:8443",
        "https://[fe80::1]:8443",
        "https://[::ffff:0.0.0.0]:8443",
        "https://192.168.1.999:8443",
    ] {
        assert!(
            vault
                .set_trusted_rendezvous(pass, Some(invalid_origin))
                .is_err(),
            "{invalid_origin}"
        );
    }
    assert_eq!(std::fs::read(&source_path)?, before);
    assert_eq!(
        vault.load(pass)?.trusted_rendezvous(),
        Some("https://[fd00::1]:8443/")
    );

    vault.export_backup(pass, &backup_path)?;
    drop(vault);

    Vault::import_backup(&backup_path, &restored_path, pass)?;
    let restored = Vault::lock(&restored_path)?.load(pass)?;
    assert_eq!(
        restored.trusted_rendezvous(),
        Some("https://[fd00::1]:8443/")
    );
    assert_eq!(
        restored
            .peer("mapped-lan", Direction::Outbound)?
            .route()
            .map(Route::host),
        Some("::ffff:192.168.1.10")
    );
    assert_eq!(
        restored
            .peer("relay-domain", Direction::Outbound)?
            .route()
            .map(Route::host),
        Some("relay-01.intralink.example")
    );
    Ok(())
}
