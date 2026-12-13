//! Local X11 CLIENT panel presentation. No grant decisions.
use super::*;

impl ClientPanel {
    fn text(&self, x: i16, y: i16, text: &str, bg: usize) -> Result<()> {
        self.conn.send_and_check_request(&x::ChangeGc {
            gc: self.gc,
            value_list: &[
                x::Gc::Foreground(self.colors[1]),
                x::Gc::Background(self.colors[bg]),
            ],
        })?;
        self.conn.send_and_check_request(&x::ImageText8 {
            drawable: x::Drawable::Window(self.window),
            gc: self.gc,
            x,
            y,
            string: ascii(text, 112).as_bytes(),
        })?;
        Ok(())
    }
    fn button(&self, rect: Rect, title: &str, detail: &str, color: usize) -> Result<()> {
        self.conn.send_and_check_request(&x::ChangeGc {
            gc: self.gc,
            value_list: &[x::Gc::Foreground(self.colors[color])],
        })?;
        self.conn.send_and_check_request(&x::PolyFillRectangle {
            drawable: x::Drawable::Window(self.window),
            gc: self.gc,
            rectangles: &[rect.native()],
        })?;
        self.text(rect.x + 10, rect.y + 18, title, color)?;
        self.text(rect.x + 10, rect.y + 36, detail, color)
    }
    pub(super) fn paint(&self) -> Result<()> {
        self.conn.send_and_check_request(&x::ClearArea {
            exposures: false,
            window: self.window,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        })?;
        let d = self.observed.display;
        self.text(16, 20, "INTRALINK / CLIENT / NATIVE X11", 0)?;
        self.text(
            16,
            40,
            &format!("BASE: {}", ascii(&self.details.name, 64)),
            0,
        )?;
        self.text(16, 58, &format!("PINNED ID: {}", self.details.identity), 0)?;
        self.text(
            16,
            78,
            &format!(
                "OUTPUT {} / {}x{} / ROT {} / NATIVE PIXELS",
                self.observed.monitor, d.width, d.height, d.rotation
            ),
            0,
        )?;
        self.text(
            16,
            96,
            &format!(
                "SCREEN {}  INPUT {}",
                self.details.screen_route, self.details.input_route
            ),
            0,
        )?;
        self.text(16, 114, &self.details.profile, 0)?;
        match self.phase {
            Phase::Review(s) => {
                self.button(
                    SCREEN,
                    if s.screen {
                        "SCREEN SELECTED"
                    } else {
                        "ALLOW SCREEN"
                    },
                    "Entire root / recipient may save",
                    if s.screen { 3 } else { 2 },
                )?;
                self.button(
                    INPUT,
                    if s.input {
                        "INPUT SELECTED"
                    } else {
                        "ALLOW INPUT"
                    },
                    "Mouse and keyboard / local owner",
                    if s.input { 3 } else { 2 },
                )?;
                self.text(
                    16,
                    234,
                    "No listener or capture yet. Close sensitive windows first.",
                    0,
                )?;
                self.button(
                    CONFIRM,
                    "CONFIRM AND START",
                    "Review each choice before confirming",
                    if s.any() { 3 } else { 2 },
                )?;
                self.button(CLOSE, "CANCEL", "No new approval", 4)?;
            }
            Phase::Live(s) => {
                self.button(
                    SCREEN,
                    if s.screen {
                        "STOP SCREEN"
                    } else {
                        "SEE SCREEN STATUS"
                    },
                    self.status[0].label(),
                    if s.screen { 4 } else { 2 },
                )?;
                self.button(
                    INPUT,
                    if s.input {
                        "STOP INPUT"
                    } else {
                        "SEE INPUT STATUS"
                    },
                    self.status[1].label(),
                    if s.input { 4 } else { 2 },
                )?;
                self.text(
                    16,
                    234,
                    "Approvals locked. Close, hide or obscure panel to stop all.",
                    0,
                )?;
                self.button(
                    CONFIRM,
                    "APPROVALS LOCKED",
                    "New session needs fresh review",
                    2,
                )?;
                self.button(CLOSE, "STOP ALL", "Any key here stops", 4)?;
            }
            Phase::Closed => {}
        }
        Ok(())
    }
}
