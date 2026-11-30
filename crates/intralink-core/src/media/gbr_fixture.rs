//! Generated-only proof of a specifically approved HEVC RGB plane contract.
//! No decoder, runtime codec, capability negotiation or color conversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    CpuGbrp,
    CuvidRaw444,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    HevcRext,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matrix {
    IdentityGbr,
    Bt709,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    Full,
    Limited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Gbrp,
    Yuv444p,
    Yuv420p,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub backend: Backend,
    pub codec: Codec,
    pub matrix: Matrix,
    pub range: Range,
    pub format: Format,
    pub bits: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Profile,
    Geometry,
    Stride,
    Extent,
}

#[derive(Clone, Copy)]
struct Plane<'a> {
    bytes: &'a [u8],
    stride: usize,
}

struct Planes<'a> {
    width: usize,
    height: usize,
    g: Plane<'a>,
    b: Plane<'a>,
    r: Plane<'a>,
    profile: Profile,
}

struct Packed<'a> {
    bytes: &'a mut [u8],
    stride: usize,
}

fn approved(p: Profile) -> bool {
    p.codec == Codec::HevcRext
        && p.matrix == Matrix::IdentityGbr
        && p.range == Range::Full
        && p.bits == 8
        && matches!(
            (p.backend, p.format),
            (Backend::CpuGbrp, Format::Gbrp) | (Backend::CuvidRaw444, Format::Yuv444p)
        )
}

fn extent(rows: usize, row: usize, stride: usize, len: usize) -> Result<(), Error> {
    if stride < row {
        return Err(Error::Stride);
    }
    // Require the exact caller-described buffer, including padding on the
    // last row. Reject trailing or truncated storage before changing output.
    if stride.checked_mul(rows) != Some(len) {
        return Err(Error::Extent);
    }
    Ok(())
}

fn interleave(src: Planes<'_>, dst: Packed<'_>) -> Result<(), Error> {
    if !approved(src.profile) {
        return Err(Error::Profile);
    }
    if !(1..=3840).contains(&src.width) || !(1..=2160).contains(&src.height) {
        return Err(Error::Geometry);
    }
    let row = src.width.checked_mul(3).ok_or(Error::Geometry)?;
    // Validate all input planes and the output before modifying a byte.
    for plane in [src.g, src.b, src.r] {
        extent(src.height, src.width, plane.stride, plane.bytes.len())?;
    }
    extent(src.height, row, dst.stride, dst.bytes.len())?;
    for y in 0..src.height {
        let g = &src.g.bytes[y * src.g.stride..y * src.g.stride + src.width];
        let b = &src.b.bytes[y * src.b.stride..y * src.b.stride + src.width];
        let r = &src.r.bytes[y * src.r.stride..y * src.r.stride + src.width];
        let out = &mut dst.bytes[y * dst.stride..y * dst.stride + row];
        for (x, pixel) in out.chunks_exact_mut(3).enumerate() {
            pixel.copy_from_slice(&[r[x], g[x], b[x]]);
        }
    }
    Ok(())
}

#[cfg(test)]
fn profile(backend: Backend) -> Profile {
    Profile {
        backend,
        codec: Codec::HevcRext,
        matrix: Matrix::IdentityGbr,
        range: Range::Full,
        format: match backend {
            Backend::CpuGbrp => Format::Gbrp,
            Backend::CuvidRaw444 => Format::Yuv444p,
        },
        bits: 8,
    }
}

/// Pack an already profile-verified, contiguous generated GBR frame. This
/// does not inspect a compressed stream or authorize a decoder or wire mode.
pub fn interleave_generated_gbr24(
    width: usize,
    height: usize,
    profile: Profile,
    raw: &[u8],
    packed: &mut [u8],
) -> Result<(), Error> {
    if !approved(profile) {
        return Err(Error::Profile);
    }
    if !(1..=3840).contains(&width) || !(1..=2160).contains(&height) {
        return Err(Error::Geometry);
    }
    let pixels = width.checked_mul(height).ok_or(Error::Geometry)?;
    let bytes = pixels.checked_mul(3).ok_or(Error::Extent)?;
    if raw.len() != bytes || packed.len() != bytes {
        return Err(Error::Extent);
    }
    let (g, rest) = raw.split_at(pixels);
    let (b, r) = rest.split_at(pixels);
    interleave(
        src(
            width,
            height,
            [
                Plane {
                    bytes: g,
                    stride: width,
                },
                Plane {
                    bytes: b,
                    stride: width,
                },
                Plane {
                    bytes: r,
                    stride: width,
                },
            ],
            profile,
        ),
        Packed {
            bytes: packed,
            stride: width * 3,
        },
    )
}

fn src<'a>(width: usize, height: usize, planes: [Plane<'a>; 3], profile: Profile) -> Planes<'a> {
    Planes {
        width,
        height,
        g: planes[0],
        b: planes[1],
        r: planes[2],
        profile,
    }
}

#[test]
fn explicit_cpu_and_cuvid_contracts_have_identical_rgb() {
    let g = [1, 2, 3];
    let b = [4, 5, 6];
    let r = [7, 8, 9];
    let planes = [
        Plane {
            bytes: &g,
            stride: 3,
        },
        Plane {
            bytes: &b,
            stride: 3,
        },
        Plane {
            bytes: &r,
            stride: 3,
        },
    ];
    for backend in [Backend::CpuGbrp, Backend::CuvidRaw444] {
        let mut out = [0; 9];
        interleave(
            src(3, 1, planes, profile(backend)),
            Packed {
                bytes: &mut out,
                stride: 9,
            },
        )
        .unwrap();
        assert_eq!(out, [7, 1, 4, 8, 2, 5, 9, 3, 6]);
    }
}

#[test]
fn odd_widths_and_independent_padding_match_scalar_reference() {
    for width in [1, 3, 17, 1919] {
        let h = 3;
        let strides = [width + 1, width + 5, width + 9];
        let inputs = std::array::from_fn::<_, 3, _>(|i| {
            (0..strides[i] * h)
                .map(|n| ((n * 73 + i * 19) % 256) as u8)
                .collect::<Vec<_>>()
        });
        let planes = std::array::from_fn(|i| Plane {
            bytes: &inputs[i],
            stride: strides[i],
        });
        let stride = width * 3 + 7;
        let mut out = vec![0xa5; stride * h];
        interleave(
            src(width, h, planes, profile(Backend::CuvidRaw444)),
            Packed {
                bytes: &mut out,
                stride,
            },
        )
        .unwrap();
        for y in 0..h {
            for x in 0..width {
                let expected = [
                    inputs[2][y * strides[2] + x],
                    inputs[0][y * strides[0] + x],
                    inputs[1][y * strides[1] + x],
                ];
                assert_eq!(&out[y * stride + x * 3..y * stride + x * 3 + 3], &expected);
            }
            assert!(
                out[y * stride + width * 3..(y + 1) * stride]
                    .iter()
                    .all(|v| *v == 0xa5)
            );
        }
    }
}

#[test]
fn all_profile_mismatches_reject_before_mutating_output() {
    let input = [3u8; 2];
    let planes = [Plane {
        bytes: &input,
        stride: 2,
    }; 3];
    let p = profile(Backend::CuvidRaw444);
    for invalid in [
        Profile {
            format: Format::Gbrp,
            ..p
        },
        Profile {
            format: Format::Yuv420p,
            ..p
        },
        Profile {
            matrix: Matrix::Bt709,
            ..p
        },
        Profile {
            range: Range::Limited,
            ..p
        },
        Profile { bits: 10, ..p },
        Profile {
            codec: Codec::Other,
            ..p
        },
        Profile {
            backend: Backend::CpuGbrp,
            ..p
        },
    ] {
        let mut out = [0xa5; 6];
        assert_eq!(
            interleave(
                src(2, 1, planes, invalid),
                Packed {
                    bytes: &mut out,
                    stride: 6
                }
            ),
            Err(Error::Profile)
        );
        assert_eq!(out, [0xa5; 6]);
    }
}

#[test]
fn bad_geometry_stride_and_extents_are_atomic() {
    let input = [9u8; 4];
    let planes = [Plane {
        bytes: &input,
        stride: 2,
    }; 3];
    let p = profile(Backend::CpuGbrp);
    for (w, h) in [(0, 2), (2, 0), (3841, 1), (1, 2161), (usize::MAX, 2)] {
        let mut out = [0xa5; 12];
        assert_eq!(
            interleave(
                src(w, h, planes, p),
                Packed {
                    bytes: &mut out,
                    stride: 6
                }
            ),
            Err(Error::Geometry)
        );
        assert_eq!(out, [0xa5; 12]);
    }
    for bad in [
        Plane {
            bytes: &input,
            stride: 1,
        },
        Plane {
            bytes: &input[..3],
            stride: 2,
        },
        Plane {
            bytes: &input,
            stride: usize::MAX,
        },
    ] {
        let mut out = [0xa5; 12];
        assert!(
            interleave(
                src(2, 2, [planes[0], planes[1], bad], p),
                Packed {
                    bytes: &mut out,
                    stride: 6
                }
            )
            .is_err()
        );
        assert_eq!(out, [0xa5; 12]);
    }
    for stride in [5, 7, usize::MAX] {
        let mut out = [0xa5; 12];
        assert!(
            interleave(
                src(2, 2, planes, p),
                Packed {
                    bytes: &mut out,
                    stride
                }
            )
            .is_err()
        );
        assert_eq!(out, [0xa5; 12]);
    }
    let mut out = [0xa5; 13];
    assert_eq!(
        interleave(
            src(2, 2, planes, p),
            Packed {
                bytes: &mut out,
                stride: 6
            }
        ),
        Err(Error::Extent)
    );
    assert_eq!(out, [0xa5; 13]);
}

#[test]
fn contiguous_generated_adapter_exact_and_atomic() {
    let raw = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    let mut packed = [0; 9];
    interleave_generated_gbr24(3, 1, profile(Backend::CuvidRaw444), &raw, &mut packed).unwrap();
    assert_eq!(packed, [7, 1, 4, 8, 2, 5, 9, 3, 6]);
    let previous = packed;
    assert_eq!(
        interleave_generated_gbr24(3, 1, profile(Backend::CuvidRaw444), &raw[..8], &mut packed),
        Err(Error::Extent)
    );
    assert_eq!(packed, previous);
}
