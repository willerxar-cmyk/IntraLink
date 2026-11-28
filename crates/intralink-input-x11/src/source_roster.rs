//! Bounded local presentation only; roster labels cannot select or grant input.
use anyhow::{Result, ensure};
use intralink_core::{display_binding::DisplayBinding, input::MAX_SLOTS};
use xcb::{Connection, x};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceState {
    Connecting,
    Ready,
    Active,
    Closed,
}
impl DeviceState {
    fn label(self) -> &'static str {
        match self {
            Self::Connecting => "CONNECTING",
            Self::Ready => "READY",
            Self::Active => "ACTIVE",
            Self::Closed => "ENDED",
        }
    }
}

/// Local paired alias and current worker state; never a persisted grant.
pub struct DeviceStatus<'a> {
    pub name: &'a str,
    pub state: DeviceState,
    pub binding: Option<DisplayBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Card {
    title: String,
    detail: String,
    footer: String,
    // Include full session identity in equality even when visible geometry
    // is unchanged. A new approval requires a new presented roster.
    binding: Option<DisplayBinding>,
}

fn label(name: &str) -> String {
    // X11 core text is byte-oriented. Sanitize only the visual alias; never
    // change the paired identity, stored name or route.
    name.chars()
        .take(22)
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '?'
            }
        })
        .collect()
}

impl Card {
    fn new(index: usize, row: &DeviceStatus<'_>, bound: bool) -> Result<Self> {
        let live = matches!(row.state, DeviceState::Ready | DeviceState::Active);
        ensure!(
            !bound || !live || row.binding.is_some(),
            "Ready bound row lacks current metadata"
        );
        ensure!(
            live || row.binding.is_none(),
            "Inactive row cannot display stale binding"
        );
        ensure!(
            bound || row.binding.is_none(),
            "Legacy row cannot claim a binding"
        );
        let title = format!("F{}  {}", index + 1, label(row.name));
        let (detail, footer) = match row.binding {
            Some(binding) => {
                let d = binding.display();
                (
                    format!(
                        "{}x{} / {}% / {} deg",
                        d.width, d.height, d.scale, d.rotation
                    ),
                    format!(
                        "{} | AUTH INPUT/3 | ID {}",
                        row.state.label(),
                        binding.monitor()
                    ),
                )
            }
            None if bound => (
                if row.state == DeviceState::Closed {
                    "NO LIVE DISPLAY"
                } else {
                    "WAITING FOR PINNED DISPLAY"
                }
                .into(),
                row.state.label().into(),
            ),
            None => ("LEGACY INPUT/1".into(), row.state.label().into()),
        };
        Ok(Self {
            title,
            detail,
            footer,
            binding: row.binding,
        })
    }
}

pub(super) fn prepare(rows: &[DeviceStatus<'_>], bound: bool) -> Result<Vec<Card>> {
    ensure!(
        (1..=MAX_SLOTS).contains(&rows.len()),
        "Invalid X11 roster size"
    );
    ensure!(
        rows.iter()
            .filter(|r| r.state == DeviceState::Active)
            .count()
            <= 1,
        "More than one active input owner"
    );
    rows.iter()
        .enumerate()
        .map(|(index, row)| Card::new(index, row, bound))
        .collect()
}

pub(super) fn paint(
    conn: &Connection,
    window: x::Window,
    gc: x::Gcontext,
    cards: &[Card],
) -> Result<()> {
    let drawable = x::Drawable::Window(window);
    // 2 columns x 4 rows; always retain the top local stop instructions.
    let rects: Vec<_> = (0..cards.len())
        .map(|i| x::Rectangle {
            x: 16 + (i % 2) as i16 * 392,
            y: 110 + (i / 2) as i16 * 77,
            width: 376,
            height: 69,
        })
        .collect();
    if !rects.is_empty() {
        conn.send_and_check_request(&x::PolyRectangle {
            drawable,
            gc,
            rectangles: &rects,
        })?;
    }
    // Batch small checked X11 drawing requests before waiting on the server.
    let mut cookies = Vec::with_capacity(cards.len() * 3);
    for (card, rect) in cards.iter().zip(rects) {
        for (offset, text) in [(17, &card.title), (35, &card.detail), (53, &card.footer)] {
            cookies.push(conn.send_request_checked(&x::ImageText8 {
                drawable,
                gc,
                x: rect.x + 8,
                y: rect.y + offset,
                string: text.as_bytes(),
            }));
        }
    }
    for cookie in cookies {
        conn.check_request(cookie)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use intralink_core::display_geometry::Display;
    fn binding() -> DisplayBinding {
        DisplayBinding::new(
            [1; 32],
            42,
            Display {
                width: 3840,
                height: 2160,
                scale: 175,
                rotation: 90,
            },
        )
        .unwrap()
    }
    #[test]
    fn roster_is_bounded_sanitized_and_never_labels_stale_geometry_as_ready() -> Result<()> {
        let data = binding();
        let rows = [
            DeviceStatus {
                name: "Cliente\n\u{00e7} abcdefghijklmnopqrstuvwxyz",
                state: DeviceState::Active,
                binding: Some(data),
            },
            DeviceStatus {
                name: "Waiting",
                state: DeviceState::Connecting,
                binding: None,
            },
        ];
        let cards = prepare(&rows, true)?;
        assert!(cards[0].title.is_ascii() && !cards[0].title.contains('\n'));
        assert!(cards[0].title.len() <= 26);
        assert_eq!(cards[0].detail, "3840x2160 / 175% / 90 deg");
        assert!(cards[0].footer.contains("ACTIVE | AUTH INPUT/3 | ID 42"));
        assert!(!cards[1].footer.contains("AUTH"));
        assert!(prepare(&rows, false).is_err());
        let absent = [DeviceStatus {
            name: "Unknown",
            state: DeviceState::Ready,
            binding: None,
        }];
        assert!(prepare(&absent, true).is_err());
        assert!(prepare(&absent, false).is_ok());
        let two_active = [
            DeviceStatus {
                name: "A",
                state: DeviceState::Active,
                binding: Some(data),
            },
            DeviceStatus {
                name: "B",
                state: DeviceState::Active,
                binding: Some(data),
            },
        ];
        assert!(prepare(&two_active, true).is_err());
        let stale = [DeviceStatus {
            name: "Ended",
            state: DeviceState::Closed,
            binding: Some(data),
        }];
        assert!(prepare(&stale, true).is_err());
        assert!(prepare(&[], true).is_err());
        let nine: Vec<_> = (0..9)
            .map(|_| DeviceStatus {
                name: "Host",
                state: DeviceState::Connecting,
                binding: None,
            })
            .collect();
        assert!(prepare(&nine, true).is_err());
        Ok(())
    }
}
