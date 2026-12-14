//! Local-only device overview. Render thumbnails at a bounded cadence, not at the media rate.
use intralink_core::{
    overview::{self, HEIGHT, Layout, Rect, WIDTH},
    presentation::Snapshot,
    telemetry::Rates,
    workspace::MAX_DEVICES,
};

const BACKGROUND: u32 = 0x101923;
const CARD: u32 = 0x243344;
const SELECTED: u32 = 0x177467;
const BUTTON: u32 = 0x304256;
const FOREGROUND: u32 = 0xeaf0f5;
const MUTED: u32 = 0xaabccc;
const ACTIVE: u32 = 0x176c55;
const INACTIVE: u32 = 0x4a5563;

pub(super) struct Overview {
    pub layout: Layout,
    pixels: Vec<u32>,
    sequences: [usize; MAX_DEVICES],
}

impl Overview {
    pub fn new(count: usize) -> Option<Self> {
        Some(Self {
            layout: Layout::new(count)?,
            pixels: Vec::new(),
            sequences: [0; MAX_DEVICES],
        })
    }

    pub fn clear(&mut self) {
        self.pixels.fill(BACKGROUND);
        self.sequences.fill(0);
    }

    pub fn sequence(&self, index: usize) -> usize {
        self.sequences.get(index).copied().unwrap_or(0)
    }

    // Forget the previous session before a slot can be reused.
    pub fn invalidate(&mut self, index: usize) {
        if let Some(sequence) = self.sequences.get_mut(index) {
            *sequence = 0;
        }
        if let Some(card) = self.layout.card(index) {
            let _ = overview::fill(&mut self.pixels, card.preview, 0x111c28);
        }
    }
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    pub fn begin(&mut self, all_live: bool, fullscreen: bool) {
        self.pixels.resize(WIDTH * HEIGHT, BACKGROUND);
        let _ = overview::fill(
            &mut self.pixels,
            Rect {
                x: 0,
                y: 0,
                w: WIDTH,
                h: 52,
            },
            BACKGROUND,
        );
        text(
            &mut self.pixels,
            (12, 11),
            "INTRALINK / DEVICES",
            3,
            30,
            FOREGROUND,
        );
        text(
            &mut self.pixels,
            (12, 36),
            "SELECT A SCREEN OR TOGGLE ITS SESSION",
            1,
            60,
            MUTED,
        );
        button(
            &mut self.pixels,
            overview::MODE,
            if all_live { "ALL LIVE" } else { "ADAPTIVE" },
            if all_live { ACTIVE } else { BUTTON },
        );
        button(
            &mut self.pixels,
            overview::FULLSCREEN,
            if fullscreen { "WINDOWED" } else { "FULLSCREEN" },
            BUTTON,
        );
        button(&mut self.pixels, overview::BACK, "BACK", BUTTON);
    }

    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    pub fn control_pixels(&mut self) -> &mut [u32] {
        &mut self.pixels
    }

    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    pub fn begin_control(&mut self) {
        self.pixels.resize(WIDTH * HEIGHT, BACKGROUND);
        overview::fill(
            &mut self.pixels,
            Rect {
                x: 0,
                y: 0,
                w: WIDTH,
                h: 52,
            },
            BACKGROUND,
        );
        text(
            &mut self.pixels,
            (12, 11),
            "INTRALINK / CONTROL WORKSPACE",
            2,
            60,
            FOREGROUND,
        );
        text(
            &mut self.pixels,
            (12, 33),
            "SELECT A CLIENT / SCREEN AND INPUT REQUIRE SEPARATE APPROVALS",
            1,
            120,
            MUTED,
        );
        button(&mut self.pixels, overview::BACK, "BACK", BUTTON);
    }

    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    pub fn control_card(
        &mut self,
        index: usize,
        name: &str,
        selected: bool,
        state: CardState<'_>,
        lanes: (&str, &str),
    ) {
        self.card_with_status(index, name, selected, state, None, false);
        let Some(card) = self.layout.card(index) else {
            return;
        };
        button(&mut self.pixels, card.toggle, "OPEN", BUTTON);
        let footer = Rect {
            x: card.outer.x,
            y: card.preview.y + card.preview.h,
            w: card.outer.w,
            h: card.outer.y + card.outer.h - card.preview.y - card.preview.h,
        };
        overview::fill(
            &mut self.pixels,
            footer,
            if selected { SELECTED } else { CARD },
        );
        text(
            &mut self.pixels,
            (footer.x + 8, footer.y + 7),
            &format!("SCREEN {} / INPUT {}", lanes.0, lanes.1),
            1,
            (footer.w - 16) / 6,
            FOREGROUND,
        );
    }

    pub fn card(
        &mut self,
        index: usize,
        name: &str,
        selected: bool,
        state: CardState<'_>,
        rates: Option<Rates>,
    ) {
        self.card_with_status(index, name, selected, state, rates, false);
    }

    pub fn card_with_status(
        &mut self,
        index: usize,
        name: &str,
        selected: bool,
        state: CardState<'_>,
        rates: Option<Rates>,
        no_update: bool,
    ) {
        let Some(card) = self.layout.card(index) else {
            return;
        };
        let outer = card.outer;
        let preview = card.preview;
        let background = if selected { SELECTED } else { CARD };
        // Draw only the chrome around the thumbnail. When the decoder owns
        // the surface lock, preserve the previous complete thumbnail in-place.
        for rect in [
            Rect {
                x: outer.x,
                y: outer.y,
                w: outer.w,
                h: preview.y - outer.y,
            },
            Rect {
                x: outer.x,
                y: preview.y,
                w: preview.x - outer.x,
                h: preview.h,
            },
            Rect {
                x: preview.x + preview.w,
                y: preview.y,
                w: outer.x + outer.w - preview.x - preview.w,
                h: preview.h,
            },
            Rect {
                x: outer.x,
                y: preview.y + preview.h,
                w: outer.w,
                h: outer.y + outer.h - preview.y - preview.h,
            },
        ] {
            let _ = overview::fill(&mut self.pixels, rect, background);
        }
        if selected {
            let marker = Rect {
                x: outer.x + 2,
                y: card.toggle.y,
                w: 3,
                h: card.toggle.h,
            };
            let _ = overview::fill(&mut self.pixels, marker, FOREGROUND);
        }
        let available = card.toggle.x.saturating_sub(outer.x + 12) / 12;
        let title = card_title(index, name, available);
        let origin = (outer.x + 8, outer.y + 10);
        text(&mut self.pixels, origin, &title, 2, available, FOREGROUND);
        match state {
            CardState::Live(snapshot) => {
                if snapshot.sequence() != self.sequence(index) {
                    if overview::thumbnail(
                        &mut self.pixels,
                        preview,
                        snapshot.pixels(),
                        snapshot.dimensions(),
                    ) {
                        self.sequences[index] = snapshot.sequence();
                    } else {
                        self.invalidate(index);
                    }
                }
            }
            CardState::Retain if self.sequence(index) > 0 => {}
            _ => self.invalidate(index),
        }
        // Only a thumbnail still on this card can be described as a last frame.
        let has_frame = self.sequence(index) != 0;
        let (toggle, color, message) = match &state {
            CardState::Inactive => ("OFF", INACTIVE, "DISCONNECTED"),
            CardState::Closing => ("WAIT", BUTTON, "CLOSING"),
            // A session waiting for its first frame can still be stopped.
            CardState::Waiting | CardState::Retain if !has_frame => {
                ("STOP", BUTTON, "WAITING FOR FRAME")
            }
            _ if !has_frame => ("ON", BUTTON, "WAITING FOR FRAME"),
            _ => ("ON", ACTIVE, ""),
        };
        button(&mut self.pixels, card.toggle, toggle, color);
        if !has_frame {
            let max = preview.w.saturating_sub(16) / 12;
            text(
                &mut self.pixels,
                (preview.x + 8, preview.y + 12),
                message,
                2,
                max,
                MUTED,
            );
        }
        let label = state.footer(rates, no_update, has_frame);
        let max = outer.w.saturating_sub(16) / 6;
        text(
            &mut self.pixels,
            (outer.x + 8, preview.y + preview.h + 7),
            &label,
            1,
            max,
            FOREGROUND,
        );
    }
}

pub(super) enum CardState<'a> {
    Inactive,
    Closing,
    Waiting,
    Retain,
    Live(&'a Snapshot),
}

impl CardState<'_> {
    fn footer(&self, rates: Option<Rates>, no_update: bool, has_frame: bool) -> String {
        match self {
            Self::Inactive => "SESSION INACTIVE".to_owned(),
            Self::Closing => "SESSION CLOSING".to_owned(),
            _ if !has_frame => "NO FRAME AVAILABLE".to_owned(),
            _ if no_update => "LAST FRAME / NO NEW SAMPLE".to_owned(),
            _ => rates.map_or_else(
                || "RX / DEC / VIEW - MEASURING".to_owned(),
                |rate| {
                    format!(
                        "RX {:.0} DEC {:.0} VIEW {:.0} / {:.1} MBPS",
                        rate.received_fps, rate.decoded_fps, rate.presented_fps, rate.payload_mbps
                    )
                },
            ),
        }
    }
}

fn card_title(index: usize, name: &str, max: usize) -> String {
    let mut title = format!("{} ", index + 1);
    title.truncate(max);
    let room = max - title.len();
    let count = name.chars().count();
    if count <= room {
        return title + name;
    }
    let keep = room.saturating_sub(3);
    title.extend(name.chars().take(keep / 2));
    title.extend("...".chars().take(room));
    title.extend(name.chars().skip(count - keep.div_ceil(2)));
    title
}

fn button(canvas: &mut [u32], rect: Rect, label: &str, color: u32) {
    let _ = overview::fill(canvas, rect, color);
    let chars = label.chars().count().min(rect.w / 12);
    let x = rect.x + (rect.w - chars * 12) / 2;
    let y = rect.y + rect.h.saturating_sub(14) / 2;
    text(canvas, (x, y), label, 2, chars, FOREGROUND);
}

/// Small built-in bitmap labels for the experimental viewer. Common Latin
/// diacritics fold to their base uppercase letter; unsupported characters show '?'.
pub(super) fn fold_glyph_char(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'A',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ç' | 'Ç' => 'C',
        'ñ' | 'Ñ' => 'N',
        'ý' | 'ÿ' | 'Ý' | 'Ÿ' => 'Y',
        other => other.to_ascii_uppercase(),
    }
}

pub(crate) fn text(
    canvas: &mut [u32],
    origin: (usize, usize),
    value: &str,
    scale: usize,
    max: usize,
    color: u32,
) {
    for (i, character) in value.chars().take(max).enumerate() {
        let x = origin.0 + i * 6 * scale;
        for (row, mask) in glyph(fold_glyph_char(character)).iter().enumerate() {
            for col in 0..5 {
                if mask & (1 << (4 - col)) != 0 {
                    let _ = overview::fill(
                        canvas,
                        Rect {
                            x: x + col * scale,
                            y: origin.1 + row * scale,
                            w: scale,
                            h: scale,
                        },
                        color,
                    );
                }
            }
        }
    }
}

fn last_frame_label(width: usize) -> (usize, &'static str) {
    const FULL: &str = "LAST FRAME / NO NEW NATIVE SAMPLE";
    let scale = if width >= 1280 { 3 } else { 2 };
    let message = if width >= 16 + FULL.len() * 6 * scale {
        FULL
    } else {
        "LAST FRAME / NO UPDATE"
    };
    (scale, message)
}

/// Reuse one viewer-owned scratch canvas only while a notice is displayed.
/// Do not modify the ordered decoder surface or count a notice as a frame.
pub(super) fn last_frame_banner(
    pixels: &[u32],
    dimensions: (usize, usize),
    output: &mut Vec<u32>,
) -> std::io::Result<()> {
    let (width, height) = dimensions;
    if width < 320 || height < 40 || width.checked_mul(height) != Some(pixels.len()) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Invalid notice canvas",
        ));
    }
    output.clear();
    output.extend_from_slice(pixels);
    let (scale, message) = last_frame_label(width);
    let band = 7 * scale + 16;
    output[..width * band].fill(0x593a0e);
    for (i, c) in message.chars().take((width - 16) / (6 * scale)).enumerate() {
        let x = 8 + i * 6 * scale;
        for (row, mask) in glyph(c).iter().enumerate() {
            for col in 0..5 {
                if mask & (1 << (4 - col)) != 0 {
                    for dy in 0..scale {
                        let offset = (8 + row * scale + dy) * width + x + col * scale;
                        output[offset..offset + scale].fill(FOREGROUND);
                    }
                }
            }
        }
    }
    Ok(())
}

pub(super) fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        ' ' => [0; 7],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        '/' => [1, 2, 2, 4, 8, 8, 16],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ':' => [0, 12, 12, 0, 12, 12, 0],
        '[' => [14, 8, 8, 8, 8, 8, 14],
        ']' => [14, 2, 2, 2, 2, 2, 14],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '=' => [0, 0, 31, 0, 31, 0, 0],
        ',' => [0, 0, 0, 0, 4, 4, 8],
        '\'' => [4, 4, 8, 0, 0, 0, 0],
        '%' => [24, 25, 2, 4, 8, 19, 3],
        '#' => [10, 10, 31, 10, 31, 10, 10],
        '@' => [14, 17, 23, 21, 23, 16, 14],
        _ => [14, 17, 1, 2, 4, 0, 4],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::presentation::{PresentationSurface, SurfaceError};

    fn assert_label(
        panel: &Overview,
        (x, y): (usize, usize),
        value: &str,
        scale: usize,
        ink: u32,
        background: u32,
    ) {
        let mut expected = vec![background; WIDTH * HEIGHT];
        text(&mut expected, (x, y), value, scale, value.len(), ink);
        for row in y..y + 7 * scale {
            let start = row * WIDTH + x;
            let area = start..start + value.len() * 6 * scale;
            assert!(
                panel.pixels()[area.clone()] == expected[area],
                "{value}, row {row}"
            );
        }
    }

    fn assert_toggle(panel: &Overview, toggle: Rect, label: &str) {
        let origin = (
            toggle.x + (toggle.w - 12 * label.len()) / 2,
            toggle.y + (toggle.h - 14) / 2,
        );
        assert_label(panel, origin, label, 2, FOREGROUND, BUTTON);
    }

    #[test]
    fn selected_card_has_a_marker_that_clears_on_deselection() {
        let mut panel = Overview::new(8).unwrap();
        panel.begin(false, false);
        let card = panel.layout.card(7).unwrap();
        let start = card.outer.x + 2;
        assert!(start + 3 <= card.preview.x);
        for selected in [true, false] {
            panel.card(7, "sample", selected, CardState::Waiting, None);
            let ink = if selected { FOREGROUND } else { CARD };
            for y in card.toggle.y..card.toggle.y + card.toggle.h {
                let x = y * WIDTH + start;
                assert_eq!(&panel.pixels()[x..x + 3], &[ink; 3]);
            }
        }
    }

    #[test]
    fn empty_preview_does_not_claim_a_live_or_previous_frame() {
        let mut panel = Overview::new(8).unwrap();
        panel.begin(false, false);
        let card = panel.layout.card(7).unwrap();
        let footer = (card.outer.x + 8, card.preview.y + card.preview.h + 7);
        let mut surface = PresentationSurface::default();
        surface
            .update::<SurfaceError>(1, (2, 2), |pixels| {
                pixels.resize(4, 0xff00ff);
                Ok(())
            })
            .unwrap();
        let snapshot = surface.snapshot_after(0).unwrap();
        let rates = Some(Rates::default());
        panel.card(7, "sample", false, CardState::Live(&snapshot), None);
        for no_update in [false, true] {
            panel.card_with_status(7, "sample", false, CardState::Retain, None, no_update);
            let expected = if no_update {
                "LAST FRAME / NO NEW SAMPLE"
            } else {
                "RX / DEC / VIEW - MEASURING"
            };
            assert_label(&panel, footer, expected, 1, FOREGROUND, CARD);
        }
        panel.invalidate(7);
        for no_update in [false, true] {
            for state in [CardState::Retain, CardState::Waiting] {
                panel.card_with_status(7, "sample", false, state, rates, no_update);
                assert_label(&panel, footer, "NO FRAME AVAILABLE", 1, FOREGROUND, CARD);
                let preview = (card.preview.x + 8, card.preview.y + 12);
                assert_label(&panel, preview, "WAITING FOR FRAME", 2, MUTED, 0x111c28);
                assert_toggle(&panel, card.toggle, "STOP");
            }
        }
        panel.card(7, "sample", false, CardState::Closing, None);
        assert_toggle(&panel, card.toggle, "WAIT");
    }

    #[cfg(any(
        all(target_os = "windows", feature = "input-preview"),
        all(target_os = "linux", feature = "input-x11-preview")
    ))]
    #[test]
    fn workspace_notice_explains_separate_approvals() {
        let mut panel = Overview::new(1).unwrap();
        panel.begin_control();
        let notice = "SELECT A CLIENT / SCREEN AND INPUT REQUIRE SEPARATE APPROVALS";
        assert!(12 + notice.len() * 6 <= overview::BACK.x);
        assert_label(&panel, (12, 33), notice, 1, MUTED, BACKGROUND);
        panel.control_card(0, "sample", true, CardState::Waiting, ("OFF", "OFF"));
        assert_toggle(&panel, panel.layout.card(0).unwrap().toggle, "OPEN");
    }

    #[test]
    fn small_footer_text_has_sufficient_contrast_on_both_card_backgrounds() {
        fn luminance(rgb: u32) -> f64 {
            let linear = |shift: u32| {
                let c = f64::from((rgb >> shift) & 255) / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
        }
        for background in [CARD, SELECTED] {
            let contrast = (luminance(FOREGROUND) + 0.05) / (luminance(background) + 0.05);
            assert!(contrast >= 4.5, "footer contrast {contrast:.2}");
        }
    }

    #[test]
    fn closing_is_not_reported_as_inactive_or_overridden_by_stale_metrics() {
        for no_update in [false, true] {
            let rates = Some(Rates::default());
            for has_frame in [false, true] {
                assert_eq!(
                    CardState::Closing.footer(rates, no_update, has_frame),
                    "SESSION CLOSING"
                );
                assert_eq!(
                    CardState::Inactive.footer(rates, no_update, has_frame),
                    "SESSION INACTIVE"
                );
            }
        }
    }

    #[test]
    fn last_frame_notice_fits_at_minimum_width_and_both_scale_boundaries() {
        let full = "LAST FRAME / NO NEW NATIVE SAMPLE";
        let compact = "LAST FRAME / NO UPDATE";
        let threshold = 16 + full.len() * 12;
        assert_eq!(last_frame_label(320), (2, compact));
        assert_eq!(last_frame_label(threshold - 1), (2, compact));
        assert_eq!(last_frame_label(threshold), (2, full));
        assert_eq!(last_frame_label(1279), (2, full));
        assert_eq!(last_frame_label(1280), (3, full));
        for width in 320..=1280 {
            let (scale, message) = last_frame_label(width);
            assert!(16 + message.len() * 6 * scale <= width);
        }
    }

    #[test]
    fn local_notice_preserves_original_pixels_and_reuses_scratch() {
        let pixels = vec![0x123456; 960 * 540];
        let mut scratch = Vec::new();
        last_frame_banner(&pixels, (960, 540), &mut scratch).unwrap();
        assert!(scratch[..960 * 30].contains(&FOREGROUND));
        assert_eq!(&scratch[960 * 30..], &pixels[960 * 30..]);
        assert!(pixels.iter().all(|p| *p == 0x123456));
        let ptr = scratch.as_ptr();
        last_frame_banner(&pixels, (960, 540), &mut scratch).unwrap();
        assert_eq!(ptr, scratch.as_ptr());
        assert!(last_frame_banner(&pixels, (1, 1), &mut scratch).is_err());
    }

    #[test]
    fn disconnected_card_removes_all_previous_pixels() {
        const SAMPLE: u32 = 0xff00ff;
        let mut panel = Overview::new(3).unwrap();
        assert!(panel.pixels().is_empty());
        panel.begin(false, true);
        let mut surface = PresentationSurface::default();
        surface
            .update::<SurfaceError>(1, (2, 2), |pixels| {
                pixels.resize(4, SAMPLE);
                Ok(())
            })
            .unwrap();
        let snapshot = surface.snapshot_after(0).unwrap();
        panel.card(0, "host-1", true, CardState::Live(&snapshot), None);
        assert!(panel.pixels().contains(&SAMPLE));
        panel.card(1, "host-2", false, CardState::Waiting, None);
        panel.card(2, "host-3", false, CardState::Inactive, None);
        panel.card(0, "host-1", true, CardState::Closing, None);
        assert!(!panel.pixels().contains(&SAMPLE));
        panel.card(0, "host-1", true, CardState::Inactive, None);
        assert!(!panel.pixels().contains(&SAMPLE));
        panel.clear();
        assert!(panel.pixels().iter().all(|pixel| *pixel == BACKGROUND));
    }

    #[test]
    fn card_title_preserves_distinct_suffixes_within_budget() {
        let tiny = [0, 1, 2, 3, 4, 5].map(|w| card_title(7, "ÁRVORE01", w));
        assert_eq!(tiny, ["", "8", "8 ", "8 .", "8 ..", "8 ..."]);
        assert_eq!(card_title(7, "ÁRVORE01", 9), "8 ÁR...01");
        assert_eq!(card_title(7, "ÁRVORE02", 9), "8 ÁR...02");
        assert_eq!(card_title(7, "ÁRVORE01", 10), "8 ÁRVORE01");
    }

    #[test]
    fn all_supported_card_counts_render_in_one_reusable_canvas() {
        assert!(Overview::new(0).is_none());
        assert!(Overview::new(9).is_none());
        for count in 1..=8 {
            let mut panel = Overview::new(count).unwrap();
            panel.begin(true, false);
            let before = panel.pixels().as_ptr();
            let name = "Very-long-device-name-12345-ó";
            for index in 0..count {
                panel.card(index, name, index == 0, CardState::Waiting, None);
            }
            if let Some(card) = panel.layout.card(7) {
                let origin = (card.outer.x + 8, card.outer.y + 10);
                assert_label(&panel, origin, "8 VERY-L...12345-O", 2, FOREGROUND, CARD);
                assert_toggle(&panel, card.toggle, "STOP");
            }
            assert_eq!(panel.pixels().len(), WIDTH * HEIGHT);
            panel.begin(false, true);
            assert_eq!(panel.pixels().as_ptr(), before);
            assert!(!panel.pixels().iter().all(|pixel| *pixel == BACKGROUND));
        }
    }

    #[test]
    fn busy_decoder_retains_thumbnail_but_session_restart_invalidates_it() {
        const FIRST: u32 = 0xff00ff;
        const NEXT: u32 = 0x00ffff;
        let mut panel = Overview::new(1).unwrap();
        let mut surface = PresentationSurface::default();
        surface
            .update::<SurfaceError>(1, (2, 2), |pixels| {
                pixels.resize(4, FIRST);
                Ok(())
            })
            .unwrap();
        panel.begin(false, true);
        let snapshot = surface.snapshot_after(0).unwrap();
        panel.card(0, "host", true, CardState::Live(&snapshot), None);
        assert_eq!(panel.sequence(0), 1);
        assert!(panel.pixels().contains(&FIRST));
        panel.begin(true, false);
        panel.card(
            0,
            "host",
            false,
            CardState::Retain,
            Some(Rates {
                received_fps: 60.0,
                ..Rates::default()
            }),
        );
        assert!(panel.pixels().contains(&FIRST));
        panel.invalidate(0);
        panel.card(0, "host", false, CardState::Retain, None);
        assert_eq!(panel.sequence(0), 0);
        assert!(!panel.pixels().contains(&FIRST));
        let mut surface = PresentationSurface::default();
        surface
            .update::<SurfaceError>(1, (2, 2), |pixels| {
                pixels.resize(4, NEXT);
                Ok(())
            })
            .unwrap();
        let snapshot = surface.snapshot_after(0).unwrap();
        panel.card(0, "host", true, CardState::Live(&snapshot), None);
        assert!(panel.pixels().contains(&NEXT));
        panel.card(0, "host", true, CardState::Waiting, None);
        assert!(!panel.pixels().contains(&NEXT));
    }

    #[test]
    fn latin_diacritics_and_punctuation_fold_without_unknown_glyphs() {
        let unknown = glyph('?');
        for c in "São Paulo + Estação (Nó=1, d'Água) SALA#01 SALA@01".chars() {
            assert_ne!(glyph(fold_glyph_char(c)), unknown, "missing {c:?}");
        }
        let [hash, at] = ['#', '@'].map(|c| glyph(fold_glyph_char(c)));
        assert_ne!(hash, at);
        assert!(hash.iter().chain(&at).all(|row| (1..=31).contains(row)));
        assert_eq!(glyph('\u{2603}'), unknown);
        assert_eq!(fold_glyph_char('ç'), 'C');
        assert_eq!(fold_glyph_char('ã'), 'A');
        assert_eq!(fold_glyph_char('é'), 'E');
        assert_eq!(fold_glyph_char('í'), 'I');
        assert_eq!(fold_glyph_char('õ'), 'O');
        assert_eq!(fold_glyph_char('ú'), 'U');
        assert_eq!(fold_glyph_char('ñ'), 'N');
        assert_eq!(['ý', 'ÿ', 'Ý', 'Ÿ'].map(fold_glyph_char), ['Y'; 4]);
    }
}
