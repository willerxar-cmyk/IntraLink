//! Local foreground gesture policy; independent of the media renderer.
/// Shared local complete-click policy. A press held when entering a
/// window, a drag across controls or a focus transition cannot activate it.
pub(super) struct ReleaseClick<A> {
    ready: bool,
    down: bool,
    pressed: Option<A>,
}
impl<A> Default for ReleaseClick<A> {
    fn default() -> Self {
        Self {
            ready: false,
            down: false,
            pressed: None,
        }
    }
}
impl<A: Copy + PartialEq> ReleaseClick<A> {
    pub(super) fn step(&mut self, focused: bool, down: bool, at: Option<A>) -> Option<A> {
        if !focused {
            *self = Self::default();
            return None;
        }
        if !self.ready {
            self.ready = !down;
            self.down = down;
            return None;
        }
        let result = if down && !self.down {
            self.pressed = at;
            None
        } else if !down && self.down {
            self.pressed.take().filter(|a| Some(*a) == at)
        } else {
            None
        };
        self.down = down;
        result
    }
}
