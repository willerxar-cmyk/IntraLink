//! Experimental v15 binary grammar. No advertised ALPN, I/O driver or grant.
//! A future authenticated session owner must establish the exact fresh
//! context and real lane identity before using these codecs. The session
//! identifier and profile fields prevent accidental cross-session reuse;
//! they are not authentication or proof of local permission.
use crate::stripe_window::{FrameKind, Manifest};
use anyhow::{Result, bail, ensure};
use intralink_core::desktop::{MAX_FRAME_BYTES, MAX_FRAMES};

const VERSION: u8 = 1;
const CONTROL_MAGIC: &[u8; 4] = b"IR15";
const FRAGMENT_MAGIC: &[u8; 4] = b"IF15";
pub const CONTROL_BYTES: usize = 52;
pub const FRAGMENT_HEADER_BYTES: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Admit {
        manifest: Manifest,
        secondary_mask: u64,
    },
    Receipt {
        sequence: usize,
        epoch: u32,
    },
    Repair {
        sequence: usize,
        epoch: u32,
        mask: u64,
    },
    EpochOpen {
        last: usize,
        epoch: u32,
    },
    End {
        last: usize,
        epoch: u32,
    },
    EndReceipt {
        last: usize,
        epoch: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FragmentHeader {
    pub sequence: usize,
    pub epoch: u32,
    pub index: usize,
    pub length: usize,
}

/// An immutable local context for one explicitly approved profile. Profile
/// changes require a separately negotiated context; an epoch is not itself
/// permission to change codec, geometry, lane count or resource limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireContext {
    session: [u8; 16],
    profile: u32,
    fragment_bytes: usize,
}

impl WireContext {
    pub fn new(session: [u8; 16], profile: u32, fragment_bytes: usize) -> Result<Self> {
        ensure!(
            session != [0; 16]
                && profile != 0
                && (MAX_FRAME_BYTES.div_ceil(64)..=MAX_FRAME_BYTES).contains(&fragment_bytes),
            "Invalid v15 wire context"
        );
        Ok(Self {
            session,
            profile,
            fragment_bytes,
        })
    }

    fn sequence(sequence: usize, epoch: u32) -> Result<u32> {
        ensure!(
            (1..=MAX_FRAMES).contains(&sequence) && epoch != 0,
            "Invalid v15 wire sequence or epoch"
        );
        Ok(sequence.try_into()?)
    }

    fn prefix(&self, out: &mut [u8], magic: &[u8; 4], tag: u8) {
        out[..4].copy_from_slice(magic);
        out[4] = VERSION;
        out[5] = tag;
        out[8..24].copy_from_slice(&self.session);
        out[24..28].copy_from_slice(&self.profile.to_be_bytes());
    }

    fn check_prefix(&self, raw: &[u8], length: usize, magic: &[u8; 4]) -> Result<()> {
        ensure!(
            raw.len() == length
                && &raw[..4] == magic
                && raw[4] == VERSION
                && raw[6..8] == [0; 2]
                && raw[8..24] == self.session
                && raw[24..28] == self.profile.to_be_bytes(),
            "Invalid v15 wire envelope or session"
        );
        Ok(())
    }

    /// Parse fixed-size canonical controls before any record allocation.
    /// State-dependent legality (credit, order, exact repair mask, epoch
    /// barrier, FIN) remains the authority's responsibility.
    pub fn encode_control(&self, control: Control) -> Result<[u8; CONTROL_BYTES]> {
        let (tag, sequence, epoch, length, base, mask) = match control {
            Control::Admit {
                manifest,
                secondary_mask,
            } => {
                ensure!(
                    (1..=MAX_FRAME_BYTES).contains(&manifest.length),
                    "Invalid v15 manifest extent"
                );
                let count = manifest.length.div_ceil(self.fragment_bytes);
                let expected = u64::MAX >> (64 - count);
                ensure!(
                    secondary_mask & !expected == 0,
                    "Invalid v15 manifest assignment"
                );
                let (tag, base) = match manifest.kind {
                    FrameKind::Keyframe => (1, 0),
                    FrameKind::Delta { base } => {
                        ensure!(
                            base != 0 && base.checked_add(1) == Some(manifest.sequence),
                            "Invalid v15 manifest base"
                        );
                        (2, base)
                    }
                };
                (
                    tag,
                    manifest.sequence,
                    manifest.epoch,
                    manifest.length,
                    base,
                    secondary_mask,
                )
            }
            Control::Receipt { sequence, epoch } => (3, sequence, epoch, 0, 0, 0),
            Control::Repair {
                sequence,
                epoch,
                mask,
            } => {
                ensure!(mask != 0, "Empty v15 repair mask");
                (4, sequence, epoch, 0, 0, mask)
            }
            Control::EpochOpen { last, epoch } => {
                ensure!(epoch > 1, "Invalid v15 next epoch");
                (5, last, epoch, 0, 0, 0)
            }
            Control::End { last, epoch } => (6, last, epoch, 0, 0, 0),
            Control::EndReceipt { last, epoch } => (7, last, epoch, 0, 0, 0),
        };
        let sequence = Self::sequence(sequence, epoch)?;
        let length = u32::try_from(length)?;
        let base = u32::try_from(base)?;
        let mut out = [0; CONTROL_BYTES];
        self.prefix(&mut out, CONTROL_MAGIC, tag);
        out[28..32].copy_from_slice(&sequence.to_be_bytes());
        out[32..36].copy_from_slice(&epoch.to_be_bytes());
        out[36..40].copy_from_slice(&length.to_be_bytes());
        out[40..44].copy_from_slice(&base.to_be_bytes());
        out[44..52].copy_from_slice(&mask.to_be_bytes());
        Ok(out)
    }

    pub fn decode_control(&self, raw: &[u8]) -> Result<Control> {
        self.check_prefix(raw, CONTROL_BYTES, CONTROL_MAGIC)?;
        let sequence = u32::from_be_bytes(raw[28..32].try_into()?) as usize;
        let epoch = u32::from_be_bytes(raw[32..36].try_into()?);
        let length = u32::from_be_bytes(raw[36..40].try_into()?) as usize;
        let base = u32::from_be_bytes(raw[40..44].try_into()?) as usize;
        let mask = u64::from_be_bytes(raw[44..52].try_into()?);
        let control = match raw[5] {
            1 | 2 => Control::Admit {
                manifest: Manifest {
                    sequence,
                    epoch,
                    length,
                    kind: if raw[5] == 1 {
                        FrameKind::Keyframe
                    } else {
                        FrameKind::Delta { base }
                    },
                },
                secondary_mask: mask,
            },
            3 => Control::Receipt { sequence, epoch },
            4 => Control::Repair {
                sequence,
                epoch,
                mask,
            },
            5 => Control::EpochOpen {
                last: sequence,
                epoch,
            },
            6 => Control::End {
                last: sequence,
                epoch,
            },
            7 => Control::EndReceipt {
                last: sequence,
                epoch,
            },
            _ => bail!("Unknown v15 control tag"),
        };
        ensure!(
            raw == self.encode_control(control)?,
            "Noncanonical v15 control"
        );
        Ok(control)
    }

    /// A fragment header carries no peer-controlled lane label. The future
    /// driver obtains the lane from its authenticated connection/stream
    /// binding. The receiver must additionally check the exact manifest
    /// extent before copying a payload into a reassembly buffer.
    pub fn encode_fragment(&self, header: FragmentHeader) -> Result<[u8; FRAGMENT_HEADER_BYTES]> {
        let sequence = Self::sequence(header.sequence, header.epoch)?;
        ensure!(
            header.index < 64 && (1..=self.fragment_bytes).contains(&header.length),
            "Invalid v15 fragment bounds"
        );
        let mut out = [0; FRAGMENT_HEADER_BYTES];
        self.prefix(&mut out, FRAGMENT_MAGIC, header.index as u8);
        out[28..32].copy_from_slice(&sequence.to_be_bytes());
        out[32..36].copy_from_slice(&header.epoch.to_be_bytes());
        out[36..40].copy_from_slice(&(header.length as u32).to_be_bytes());
        Ok(out)
    }

    pub fn decode_fragment(&self, raw: &[u8]) -> Result<FragmentHeader> {
        self.check_prefix(raw, FRAGMENT_HEADER_BYTES, FRAGMENT_MAGIC)?;
        let header = FragmentHeader {
            sequence: u32::from_be_bytes(raw[28..32].try_into()?) as usize,
            epoch: u32::from_be_bytes(raw[32..36].try_into()?),
            index: raw[5] as usize,
            length: u32::from_be_bytes(raw[36..40].try_into()?) as usize,
        };
        ensure!(
            raw == self.encode_fragment(header)?,
            "Noncanonical v15 fragment"
        );
        Ok(header)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: usize = MAX_FRAME_BYTES.div_ceil(64);
    fn context() -> WireContext {
        WireContext::new([7; 16], 4, F).unwrap()
    }

    fn admission(kind: FrameKind, sequence: usize, length: usize, mask: u64) -> Control {
        Control::Admit {
            manifest: Manifest {
                sequence,
                epoch: 1,
                length,
                kind,
            },
            secondary_mask: mask,
        }
    }

    #[test]
    fn all_canonical_controls_and_maximum_mask_round_trip() -> Result<()> {
        let ctx = context();
        for value in [
            admission(FrameKind::Keyframe, 1, MAX_FRAME_BYTES, u64::MAX),
            admission(FrameKind::Delta { base: 1 }, 2, F + 1, 2),
            Control::Receipt {
                sequence: 2,
                epoch: 1,
            },
            Control::Repair {
                sequence: 2,
                epoch: 1,
                mask: 2,
            },
            Control::EpochOpen { last: 2, epoch: 2 },
            Control::End { last: 3, epoch: 2 },
            Control::EndReceipt { last: 3, epoch: 2 },
        ] {
            let encoded = ctx.encode_control(value)?;
            assert_eq!(ctx.decode_control(&encoded)?, value);
            assert!(ctx.decode_control(&encoded[..CONTROL_BYTES - 1]).is_err());
            assert!(
                ctx.decode_control(&[encoded.as_slice(), &[0]].concat())
                    .is_err()
            );
        }
        Ok(())
    }

    #[test]
    fn rejects_cross_session_profile_version_and_reserved_fields() -> Result<()> {
        let ctx = context();
        let other = WireContext::new([8; 16], 4, F)?;
        let other_profile = WireContext::new([7; 16], 5, F)?;
        let frame = ctx.encode_control(Control::Receipt {
            sequence: 1,
            epoch: 1,
        })?;
        assert!(other.decode_control(&frame).is_err());
        assert!(other_profile.decode_control(&frame).is_err());
        for (offset, value) in [
            (0, 0),
            (4, 2),
            (5, 255),
            (6, 1),
            (7, 1),
            (8, 0),
            (24, 1),
            (31, 0),
            (35, 0),
            (39, 1),
            (43, 1),
            (51, 1),
        ] {
            let mut bad = frame;
            bad[offset] = value;
            assert!(
                ctx.decode_control(&bad).is_err(),
                "Accepted invalid field at {offset}"
            );
        }
        assert!(WireContext::new([0; 16], 1, F).is_err());
        assert!(WireContext::new([1; 16], 0, F).is_err());
        assert!(WireContext::new([1; 16], 1, F - 1).is_err());
        Ok(())
    }

    #[test]
    fn rejects_noncanonical_manifest_and_control_combinations() -> Result<()> {
        let ctx = context();
        for invalid in [
            admission(FrameKind::Keyframe, 0, 1, 0),
            admission(FrameKind::Keyframe, MAX_FRAMES + 1, 1, 0),
            admission(FrameKind::Keyframe, 1, 0, 0),
            admission(FrameKind::Keyframe, 1, MAX_FRAME_BYTES + 1, 0),
            admission(FrameKind::Keyframe, 1, 1, 2),
            admission(FrameKind::Delta { base: 0 }, 1, 1, 0),
            admission(FrameKind::Delta { base: 1 }, 3, 1, 0),
            Control::Repair {
                sequence: 1,
                epoch: 1,
                mask: 0,
            },
            Control::EpochOpen { last: 1, epoch: 1 },
            Control::End { last: 1, epoch: 0 },
        ] {
            assert!(ctx.encode_control(invalid).is_err());
        }
        let mut raw = ctx.encode_control(admission(FrameKind::Keyframe, 1, 1, 0))?;
        raw[43] = 1;
        assert!(ctx.decode_control(&raw).is_err());
        raw[43] = 0;
        raw[51] = 2;
        assert!(ctx.decode_control(&raw).is_err());
        Ok(())
    }

    #[test]
    fn fragment_bounds_are_checked_without_payload_allocation() -> Result<()> {
        let ctx = context();
        let header = FragmentHeader {
            sequence: 1,
            epoch: 1,
            index: 63,
            length: F,
        };
        let raw = ctx.encode_fragment(header)?;
        assert_eq!(ctx.decode_fragment(&raw)?, header);
        assert!(
            ctx.decode_fragment(&raw[..FRAGMENT_HEADER_BYTES - 1])
                .is_err()
        );
        assert!(
            ctx.decode_fragment(&[raw.as_slice(), &[0]].concat())
                .is_err()
        );
        for (offset, value) in [(4, 0), (5, 64), (6, 1), (8, 0), (31, 0), (35, 0), (36, 1)] {
            let mut bad = raw;
            bad[offset] = value;
            assert!(ctx.decode_fragment(&bad).is_err());
        }
        assert!(
            WireContext::new([8; 16], 4, F)?
                .decode_fragment(&raw)
                .is_err()
        );
        assert!(
            ctx.encode_fragment(FragmentHeader {
                length: 0,
                ..header
            })
            .is_err()
        );
        assert!(
            ctx.encode_fragment(FragmentHeader {
                length: F + 1,
                ..header
            })
            .is_err()
        );
        Ok(())
    }
}
