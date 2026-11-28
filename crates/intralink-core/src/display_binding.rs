//! Fixed session-scoped display assertion shared by independently approved
//! pinned video and input channels. Not a hardware attestation or grant.
use crate::display_geometry::{DISPLAY_BYTES, Display};

pub const VIEW_ALPN: &[u8] = b"intralink/view/13-bound";
pub const INPUT_ALPN: &[u8] = b"intralink/input/3-bound";
pub const INPUT_HELLO: &[u8; 8] = b"ILKVM3\0\0";
pub const INPUT_READY: &[u8; 8] = b"ILKVMOK3";
pub const BINDING_BYTES: usize = 32 + 4 + DISPLAY_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayBinding {
    nonce: [u8; 32],
    monitor: u32,
    display: Display,
}
impl DisplayBinding {
    pub fn new(nonce: [u8; 32], monitor: u32, display: Display) -> Option<Self> {
        if nonce == [0; 32] {
            return None;
        }
        display.logical()?;
        Some(Self {
            nonce,
            monitor,
            display,
        })
    }
    pub fn monitor(self) -> u32 {
        self.monitor
    }
    pub fn display(self) -> Display {
        self.display
    }
    pub fn encode(self) -> [u8; BINDING_BYTES] {
        let mut bytes = [0; BINDING_BYTES];
        bytes[..32].copy_from_slice(&self.nonce);
        bytes[32..36].copy_from_slice(&self.monitor.to_be_bytes());
        bytes[36..].copy_from_slice(
            &self
                .display
                .encode()
                .expect("DisplayBinding validated at construction"),
        );
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let bytes: [u8; BINDING_BYTES] = bytes.try_into().ok()?;
        Self::new(
            bytes[..32].try_into().ok()?,
            u32::from_be_bytes(bytes[32..36].try_into().ok()?),
            Display::decode(&bytes[36..])?,
        )
    }
}

/// The caller additionally verifies that both channels are currently live
/// and pinned to the same approved host. Equal dimensions alone never match.
pub fn same_session(screen: Option<DisplayBinding>, input: Option<DisplayBinding>) -> bool {
    screen.is_some() && screen == input
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(nonce: u8, monitor: u32) -> DisplayBinding {
        DisplayBinding::new(
            [nonce; 32],
            monitor,
            Display {
                width: 3840,
                height: 2160,
                scale: 175,
                rotation: 0,
            },
        )
        .unwrap()
    }
    #[test]
    fn canonical_binding_and_strict_length_geometry_nonce() {
        let binding = fixture(1, 42);
        let bytes = binding.encode();
        assert_eq!(DisplayBinding::decode(&bytes), Some(binding));
        assert_eq!(&bytes[32..36], &42u32.to_be_bytes());
        assert!(DisplayBinding::decode(&bytes[..43]).is_none());
        assert!(DisplayBinding::decode(&[0; 44]).is_none());
        let mut invalid = bytes;
        invalid[40..42].copy_from_slice(&0u16.to_be_bytes());
        assert!(DisplayBinding::decode(&invalid).is_none());
    }
    #[test]
    fn matching_requires_same_approval_monitor_and_all_geometry() {
        let a = fixture(1, 42);
        assert!(same_session(Some(a), Some(a)));
        for b in [
            fixture(2, 42),
            fixture(1, 43),
            DisplayBinding::new(
                [1; 32],
                42,
                Display {
                    scale: 150,
                    ..a.display
                },
            )
            .unwrap(),
            DisplayBinding::new(
                [1; 32],
                42,
                Display {
                    rotation: 90,
                    ..a.display
                },
            )
            .unwrap(),
        ] {
            assert!(!same_session(Some(a), Some(b)));
        }
        assert!(!same_session(None, None));
        assert!(!same_session(Some(a), None));
        assert!(!same_session(None, Some(a)));
    }
}
