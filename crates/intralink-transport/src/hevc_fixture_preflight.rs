//! Test-only structural preflight for one synthetic HEVC Annex-B fixture.
//!
//! This validates framing, bounds, NAL headers, and the exact VPS/SPS/PPS/[prefix SEI]/IDR
//! shape below. It does not parse HEVC syntax, prove access-unit boundaries or
//! decoder safety, or qualify any encoder. Passing bytes must never be treated
//! as safe input to a real decoder.

#![cfg(test)]

const START_CODE: [u8; 4] = [0, 0, 0, 1];
const VPS: u8 = 32;
const SPS: u8 = 33;
const PPS: u8 = 34;
const IDR_W_RADL: u8 = 19;
const PREFIX_SEI: u8 = 39;
const REQUIRED_NALS: usize = 4;

const HARD_MAX_ACCESS_UNIT_BYTES: usize = 2 * 1024 * 1024;
const HARD_MAX_NAL_UNITS: usize = 16;
const HARD_MAX_NAL_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Caps {
    max_access_unit_bytes: usize,
    max_nal_units: usize,
    max_nal_bytes: usize,
}

impl Caps {
    fn new(
        max_access_unit_bytes: usize,
        max_nal_units: usize,
        max_nal_bytes: usize,
    ) -> Result<Self, Error> {
        let caps = Self {
            max_access_unit_bytes,
            max_nal_units,
            max_nal_bytes,
        };
        caps.validate()?;
        Ok(caps)
    }

    fn validate(self) -> Result<(), Error> {
        if !(1..=HARD_MAX_ACCESS_UNIT_BYTES).contains(&self.max_access_unit_bytes)
            || !(1..=HARD_MAX_NAL_UNITS).contains(&self.max_nal_units)
            || !(1..=HARD_MAX_NAL_BYTES).contains(&self.max_nal_bytes)
            || self.max_nal_bytes > self.max_access_unit_bytes
        {
            return Err(Error::InvalidCaps);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct StructuralSummary {
    access_unit_bytes: usize,
    nal_extents: [usize; REQUIRED_NALS],
    prefix_sei_extent: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Error {
    InvalidCaps,
    AccessUnitExtent,
    NonCanonicalStartCode,
    NalCount,
    NalExtent,
    ForbiddenBit,
    LayerId,
    TemporalId,
    UnsupportedNalType(u8),
    DuplicateParameterSet(u8),
    ParameterSetOrder,
    MultipleVcl,
    MissingParameterSet,
    MissingVcl,
}

/// Validate a complete, synthetic fixture without allocation or retained state.
/// A failure returns no prefix summary and cannot partially accept an AU.
fn preflight(bytes: &[u8], caps: Caps) -> Result<StructuralSummary, Error> {
    preflight_shape(bytes, caps, false)
}

// Separate narrow fixture variant: at most one prefix SEI after PPS and before
// IDR. Its payload is not parsed. This does not grant decoder admission.
fn preflight_shape(
    bytes: &[u8],
    caps: Caps,
    allow_prefix_sei: bool,
) -> Result<StructuralSummary, Error> {
    caps.validate()?;
    if bytes.is_empty() || bytes.len() > caps.max_access_unit_bytes {
        return Err(Error::AccessUnitExtent);
    }
    if !bytes.starts_with(&START_CODE) {
        return Err(Error::NonCanonicalStartCode);
    }

    let mut offset = 0;
    let mut count = 0;
    let mut parameter_sets = 0_u8;
    let mut next_parameter_set = VPS;
    let mut saw_vcl = false;
    let mut nal_extents = [0; REQUIRED_NALS];
    let mut required_count = 0;
    let mut prefix_sei_extent = None;

    while offset < bytes.len() {
        if count == caps.max_nal_units {
            return Err(Error::NalCount);
        }
        let nal_start = offset
            .checked_add(START_CODE.len())
            .ok_or(Error::NalExtent)?;
        let next = find_start_code(bytes, nal_start)?;
        let nal_end = next.unwrap_or(bytes.len());
        let nal = bytes.get(nal_start..nal_end).ok_or(Error::NalExtent)?;
        if !(3..=caps.max_nal_bytes).contains(&nal.len()) {
            return Err(Error::NalExtent);
        }

        let first = nal[0];
        let second = nal[1];
        if first & 0x80 != 0 {
            return Err(Error::ForbiddenBit);
        }
        let nal_type = (first >> 1) & 0x3f;
        let layer_id = ((first & 1) << 5) | (second >> 3);
        if layer_id != 0 {
            return Err(Error::LayerId);
        }
        if second & 7 == 0 {
            return Err(Error::TemporalId);
        }

        match nal_type {
            VPS | SPS | PPS => {
                let bit = 1 << (nal_type - VPS);
                if parameter_sets & bit != 0 {
                    return Err(Error::DuplicateParameterSet(nal_type));
                }
                if saw_vcl || nal_type != next_parameter_set {
                    return Err(Error::ParameterSetOrder);
                }
                parameter_sets |= bit;
                next_parameter_set += 1;
            }
            PREFIX_SEI if allow_prefix_sei => {
                if parameter_sets != 0b111 || saw_vcl || prefix_sei_extent.is_some() {
                    return Err(Error::ParameterSetOrder);
                }
                prefix_sei_extent = Some(nal.len());
            }
            IDR_W_RADL => {
                if saw_vcl {
                    return Err(Error::MultipleVcl);
                }
                if parameter_sets != 0b111 {
                    return Err(Error::MissingParameterSet);
                }
                saw_vcl = true;
            }
            unsupported => return Err(Error::UnsupportedNalType(unsupported)),
        }

        if nal_type != PREFIX_SEI {
            if required_count == REQUIRED_NALS {
                return Err(Error::NalCount);
            }
            nal_extents[required_count] = nal.len();
            required_count += 1;
        }
        count += 1;
        match next {
            Some(next) => offset = next,
            None => break,
        }
    }

    if parameter_sets != 0b111 {
        return Err(Error::MissingParameterSet);
    }
    if !saw_vcl {
        return Err(Error::MissingVcl);
    }
    if required_count != REQUIRED_NALS
        || count != REQUIRED_NALS + usize::from(prefix_sei_extent.is_some())
    {
        return Err(Error::NalCount);
    }
    Ok(StructuralSummary {
        access_unit_bytes: bytes.len(),
        nal_extents,
        prefix_sei_extent,
    })
}

fn find_start_code(bytes: &[u8], from: usize) -> Result<Option<usize>, Error> {
    let Some(last) = bytes.len().checked_sub(3) else {
        return Ok(None);
    };
    for candidate in from..=last {
        if bytes.get(candidate..candidate + 4) == Some(START_CODE.as_slice()) {
            if candidate > 0 && bytes[candidate - 1] == 0 {
                return Err(Error::NonCanonicalStartCode);
            }
            return Ok(Some(candidate));
        }
        if bytes.get(candidate..candidate + 3) == Some(&START_CODE[1..]) {
            return Err(Error::NonCanonicalStartCode);
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAP_BYTES: usize = 256;

    fn caps() -> Caps {
        Caps::new(CAP_BYTES, REQUIRED_NALS, 32).unwrap()
    }

    fn append_nal(bytes: &mut Vec<u8>, nal_type: u8, payload: &[u8]) {
        bytes.extend_from_slice(&START_CODE);
        bytes.extend_from_slice(&[nal_type << 1, 1]);
        bytes.extend_from_slice(payload);
    }

    fn fixture() -> Vec<u8> {
        let mut bytes = Vec::new();
        for (nal_type, payload) in [(VPS, 0x91), (SPS, 0xa2), (PPS, 0xb4), (IDR_W_RADL, 0xc8)] {
            append_nal(&mut bytes, nal_type, &[payload]);
        }
        bytes
    }

    #[test]
    fn accepts_only_the_exact_single_generated_fixture_shape() {
        let bytes = fixture();
        assert_eq!(
            preflight(&bytes, caps()),
            Ok(StructuralSummary {
                access_unit_bytes: bytes.len(),
                nal_extents: [3; REQUIRED_NALS],
                prefix_sei_extent: None,
            })
        );

        // Payload syntax is intentionally not interpreted by this structural gate.
        let mut structurally_valid_but_unparsed = bytes;
        structurally_valid_but_unparsed[6] = 0xff;
        assert!(preflight(&structurally_valid_but_unparsed, caps()).is_ok());
    }

    #[test]
    fn rejects_every_truncated_prefix_and_noncanonical_start_code() {
        let bytes = fixture();
        for end in 0..bytes.len() {
            assert!(
                preflight(&bytes[..end], caps()).is_err(),
                "accepted prefix {end}"
            );
        }

        let mut short = bytes.clone();
        short.remove(0);
        assert_eq!(preflight(&short, caps()), Err(Error::NonCanonicalStartCode));
        let mut long = bytes.clone();
        long.insert(0, 0);
        assert_eq!(preflight(&long, caps()), Err(Error::NonCanonicalStartCode));
        let mut interior_short = bytes.clone();
        interior_short.remove(7);
        assert_eq!(
            preflight(&interior_short, caps()),
            Err(Error::NonCanonicalStartCode)
        );
        let mut interior_long = bytes;
        interior_long.insert(7, 0);
        assert_eq!(
            preflight(&interior_long, caps()),
            Err(Error::NonCanonicalStartCode)
        );
    }

    #[test]
    fn rejects_duplicate_or_misordered_parameter_sets_and_multiple_vcl() {
        let mut duplicate = Vec::new();
        for nal_type in [VPS, SPS, SPS, PPS, IDR_W_RADL] {
            append_nal(&mut duplicate, nal_type, &[1]);
        }
        assert_eq!(
            preflight(&duplicate, Caps::new(CAP_BYTES, 8, 32).unwrap()),
            Err(Error::DuplicateParameterSet(SPS))
        );

        let mut misordered = Vec::new();
        for nal_type in [SPS, VPS, PPS, IDR_W_RADL] {
            append_nal(&mut misordered, nal_type, &[1]);
        }
        assert_eq!(
            preflight(&misordered, caps()),
            Err(Error::ParameterSetOrder)
        );

        let mut multiple_vcl = fixture();
        append_nal(&mut multiple_vcl, IDR_W_RADL, &[1]);
        assert_eq!(
            preflight(&multiple_vcl, Caps::new(CAP_BYTES, 8, 32).unwrap()),
            Err(Error::MultipleVcl)
        );
    }

    #[test]
    fn rejects_invalid_headers_and_unsupported_types() {
        for (index, mask, expected) in [
            (4, 0x80, Error::ForbiddenBit),
            (4, 0x01, Error::LayerId),
            (5, 0x08, Error::LayerId),
        ] {
            let mut bytes = fixture();
            bytes[index] |= mask;
            assert_eq!(preflight(&bytes, caps()), Err(expected));
        }
        let mut temporal_id_zero = fixture();
        temporal_id_zero[5] = 0;
        assert_eq!(preflight(&temporal_id_zero, caps()), Err(Error::TemporalId));

        for unsupported in [0, 35, 48, 63] {
            let mut bytes = fixture();
            bytes[25] = unsupported << 1;
            assert_eq!(
                preflight(&bytes, caps()),
                Err(Error::UnsupportedNalType(unsupported))
            );
        }
    }

    #[test]
    fn rejects_caps_and_all_three_budget_overruns_before_acceptance() {
        assert_eq!(Caps::new(0, 4, 3), Err(Error::InvalidCaps));
        assert_eq!(
            Caps::new(HARD_MAX_ACCESS_UNIT_BYTES + 1, 4, 3),
            Err(Error::InvalidCaps)
        );

        let bytes = fixture();
        assert_eq!(
            preflight(&bytes, Caps::new(bytes.len() - 1, 4, 3).unwrap()),
            Err(Error::AccessUnitExtent)
        );
        assert_eq!(
            preflight(&bytes, Caps::new(CAP_BYTES, 3, 3).unwrap()),
            Err(Error::NalCount)
        );
        assert_eq!(
            preflight(&bytes, Caps::new(CAP_BYTES, 4, 2).unwrap()),
            Err(Error::NalExtent)
        );
    }

    #[test]
    fn malformed_suffix_never_accepts_a_valid_prefix() {
        let mut bytes = fixture();
        append_nal(&mut bytes, 63, &[1]);
        assert_eq!(
            preflight(&bytes, Caps::new(CAP_BYTES, 8, 32).unwrap()),
            Err(Error::UnsupportedNalType(63))
        );
    }

    #[test]
    fn actual_generated_nvenc_idr_shape_requires_explicit_prefix_sei_profile() {
        let bytes =
            include_bytes!("../../../benchmarks/fixtures/hevc-nvenc-rgb-320x240-20261130.hevc");
        assert_eq!(bytes.len(), 9887);
        let idr = &bytes[..9545];
        let cap = Caps::new(16 * 1024, 5, 16 * 1024).unwrap();
        assert_eq!(
            preflight(idr, cap),
            Err(Error::UnsupportedNalType(PREFIX_SEI))
        );
        assert_eq!(
            preflight_shape(idr, cap, true),
            Ok(StructuralSummary {
                access_unit_bytes: 9545,
                nal_extents: [23, 59, 9, 9425],
                prefix_sei_extent: Some(9),
            })
        );
        // No partial acceptance of the concatenated two-AU stream.
        assert!(preflight_shape(bytes, Caps::new(16 * 1024, 8, 16 * 1024).unwrap(), true).is_err());
        assert!(preflight_shape(&bytes[9545..], cap, true).is_err());
        let mut duplicate = idr[..116].to_vec();
        duplicate.extend_from_slice(&idr[103..116]);
        duplicate.extend_from_slice(&idr[116..]);
        assert_eq!(
            preflight_shape(
                &duplicate,
                Caps::new(16 * 1024, 8, 16 * 1024).unwrap(),
                true
            ),
            Err(Error::ParameterSetOrder)
        );
    }

    #[test]
    fn deterministic_fuzz_like_mutations_are_total_and_bounded() {
        let original = fixture();
        let mut seed = 0x6a09_e667_f3bc_c909_u64;
        for _ in 0..512 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let mut bytes = original.clone();
            let index = seed as usize % bytes.len();
            bytes[index] ^= ((seed >> 32) as u8).max(1);
            if let Ok(summary) = preflight(&bytes, caps()) {
                assert_eq!(summary.access_unit_bytes, bytes.len());
                assert_eq!(summary.nal_extents, [3; REQUIRED_NALS]);
            }
        }

        for length in 0..=CAP_BYTES {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let byte = seed as u8;
            let bytes = vec![byte; length];
            assert!(preflight(&bytes, caps()).is_err());
        }
    }
}
