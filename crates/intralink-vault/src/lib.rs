//! Local, password-encrypted identities and bilateral diagnostic grants.
#![forbid(unsafe_code)]

#[cfg(test)]
mod backup_tests;
mod envelope;
mod invitation;
mod profile;
#[cfg(test)]
mod session_lease_tests;
mod store;

pub use invitation::{Invitation, MAX_CODE_BYTES, MAX_TTL_SECONDS};
pub use profile::{
    Direction, NativeRoute, PairingRoute, Peer, Profile, RoleChange, Route,
    validate_rendezvous_origin,
};
pub use store::{SessionKind, SessionVault, Vault};
