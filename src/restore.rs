// Attribute a return only after Windows reports the window visible.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Source { Icon, Notification, Other }

#[derive(Default)]
pub struct Tracker {
    hidden: bool,
    pressed: Option<std::time::Instant>,
    pending: Option<Source>,
    last: Option<Source>,
    hides: u32,
    activations: u32,
    completed: u32,
    notifications: u32,
    other_returns: u32,
}

impl Tracker {
    pub fn hide(&mut self) {
        if !self.hidden { self.hides += 1; }
        self.hidden = true;
        self.pressed = None;
        self.pending = None;
    }
    pub fn press(&mut self, minimized: bool) {
        self.pressed = (self.hidden || minimized).then(std::time::Instant::now);
    }
    pub fn activate(&mut self, minimized: bool) {
        self.activations += 1;
        let recent = self.pressed.take().is_some_and(|t| t.elapsed().as_secs() < 2);
        if self.hidden || minimized {
            self.pending.get_or_insert(Source::Icon);
        } else if recent && self.last == Some(Source::Other) {
            // Windows can make the window visible between button-down and button-up.
            self.other_returns -= 1;
            self.completed += 1;
            self.last = Some(Source::Icon);
        }
    }
    pub fn notification(&mut self, minimized: bool) {
        self.pressed = None;
        if self.hidden || minimized {
            self.pending.get_or_insert(Source::Notification);
        }
    }
    pub fn visible(&mut self) {
        if !self.hidden && self.pending.is_none() { return; }
        let source = self.pending.take().unwrap_or(Source::Other);
        match source {
            Source::Icon => self.completed += 1,
            Source::Notification => self.notifications += 1,
            Source::Other => self.other_returns += 1,
        }
        self.last = Some(source);
        self.hidden = false;
    }
    pub fn summary(&self) -> String {
        let result = match (self.pending, self.hidden, self.last) {
            (Some(_), _, _) => "Waiting for window",
            (_, true, _) => "Waiting for tray click",
            (_, _, Some(Source::Icon)) => "Yes (tray icon)",
            (_, _, Some(Source::Notification)) => "Notification click",
            (_, _, Some(Source::Other)) => "Other return (source unconfirmed)",
            _ if self.activations > 0 => "Window already visible",
            _ => "Not tested",
        };
        format!(
            "{result}\nTray hides: {} | Icon activations: {} | Confirmed restores: {}\nNotification restores: {} | Other returns: {}",
            self.hides, self.activations, self.completed, self.notifications, self.other_returns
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
        assert_eq!(t.other_returns, 0);
    }
    #[test]
    fn counts_distinct_sources_and_reports_latest() {
        let mut t = Tracker::default();
        t.hide();
        t.activate(true);
        t.visible();
        t.hide();
        t.notification(true);
        t.visible();
        t.visible();
        assert!(t.summary().starts_with("Notification click"));
        t.hide();
        t.visible();
        assert!(t.summary().starts_with("Other return"));
        assert_eq!((t.completed, t.notifications, t.other_returns), (1, 1, 1));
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
