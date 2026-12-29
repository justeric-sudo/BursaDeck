// Count only icon activations that bring a hidden or minimized window back.
#[derive(Default)]
pub struct Tracker {
    hidden: bool,
    pressed: bool,
    pending: bool,
    hides: u32,
    activations: u32,
    completed: u32,
    other_returns: u32,
}

impl Tracker {
    pub fn hide(&mut self) {
        if !self.hidden {
            self.hides += 1;
        }
        self.hidden = true;
        self.pressed = false;
        self.pending = false;
    }
    pub fn press(&mut self, minimized: bool) {
        self.pressed = self.hidden || minimized;
    }
    pub fn activate(&mut self, minimized: bool) {
        self.activations += 1;
        self.pending |= self.hidden || minimized || self.pressed;
        self.pressed = false;
    }
    pub fn visible(&mut self) {
        if self.pending {
            self.completed += 1;
        } else if self.hidden {
            self.other_returns += 1;
        }
        self.pending = false;
        self.hidden = false;
    }
    pub fn summary(&self) -> String {
        let result = if self.pending {
            "Waiting for window"
        } else if self.hidden {
            "Waiting for tray click"
        } else if self.completed > 0 {
            "Yes"
        } else if self.other_returns > 0 {
            "Window returned without confirmed tray click"
        } else if self.activations > 0 {
            "Window already visible"
        } else {
            "Not tested"
        };
        format!(
            "{result}\nTray hides: {} | Icon activations: {} | Confirmed restores: {}",
            self.hides, self.activations, self.completed
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visible_click_is_not_a_restore() {
        let mut t = Tracker::default();
        assert!(t.summary().starts_with("Not tested"));
        t.activate(false);
        t.visible();
        assert_eq!(t.completed, 0);
    }
    #[test]
    fn wait_for_visible_and_count_once() {
        let mut t = Tracker::default();
        t.hide();
        t.activate(false);
        assert_eq!(t.completed, 0);
        t.visible();
        t.visible();
        t.activate(false);
        t.visible();
        assert_eq!(t.completed, 1);
    }
    #[test]
    fn window_returns_between_press_and_release() {
        let mut t = Tracker::default();
        t.hide();
        t.press(true);
        t.visible();
        t.activate(false);
        t.visible();
        assert_eq!(t.completed, 1);
    }
    #[test]
    fn other_return_does_not_arm_visible_click() {
        let mut t = Tracker::default();
        t.hide();
        t.visible();
        t.press(false);
        t.activate(false);
        t.visible();
        assert_eq!(t.completed, 0);
        t.activate(true);
        t.visible();
        assert_eq!(t.completed, 1);
    }
}
