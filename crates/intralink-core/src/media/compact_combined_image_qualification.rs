//! Combined local generated image corpus. No production integration.
use super::super::super::super::super::image_qualification::{Pattern, image_matrix_with_methods};
use super::*;

// Isolate incremental gains with two identical references in each suite.
const COMBINED: [Encoder; 4] = [
    static_reference,
    static_reference,
    split::<256>,
    candidate::<256, 0>,
];
const REJECTION: [Encoder; 4] = [
    split::<256>,
    split::<256>,
    candidate::<256, 0>,
    candidate::<256, 1>,
];

#[test]
fn combined_local_image_candidates_preserve_mixed_and_edge_rasters() {
    for (width, height) in [(97, 79), (257, 127)] {
        image_matrix_with_methods(width, height, Pattern::Diverse, COMBINED, "combined_smoke");
        image_matrix_with_methods(
            width,
            height,
            Pattern::Diverse,
            REJECTION,
            "rejection_smoke",
        );
    }
}

#[test]
#[ignore = "explicit local generated independent-image candidate comparison"]
fn compact_combined_generated_image_matrix() {
    for (width, height, pattern) in [
        (960, 540, Pattern::Colors(2)),
        (960, 540, Pattern::Colors(4)),
        (960, 540, Pattern::Colors(16)),
        (960, 540, Pattern::Colors(17)),
        (960, 540, Pattern::Diverse),
        (97, 79, Pattern::Diverse),
        (1920, 1080, Pattern::Mixed),
        (1920, 1080, Pattern::Diverse),
    ] {
        image_matrix_with_methods(width, height, pattern, COMBINED, "combined");
        image_matrix_with_methods(width, height, pattern, REJECTION, "rejection");
    }
}
