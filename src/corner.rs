//! The hot corner: the pointer resting in the screen's top-left corner opens the panel, after a delay set
//! in Settings -> Tweaks (0.5 s by default; 0 opens it as the pointer comes in).
//!
//! While the panel is hidden the window takes input only there (SDL_WEBOS_INPUT_REGION), so the
//! compositor reports the pointer coming in (ENTER), moving inside and going out (LEAVE). The remote's
//! pointer may fall asleep without a LEAVE, and a key means the user is busy with the app below: both
//! end a wait. After the panel closes the corner does nothing until the pointer has left it, or it would
//! open again under a pointer still resting there.

/// The corner's side, layout pixels (1920×1080).
pub const SIZE: f32 = 32.0;
/// How long the pointer rests there by default, milliseconds (Tweaks -> Corner delay).
pub const DWELL_MS: f32 = 500.0;

#[derive(Debug)]
pub struct Dwell {
    /// When the pointer came to rest in the corner.
    since: Option<f32>,
    /// Whether a rest counts (false from a close until the pointer leaves).
    armed: bool,
    /// How long the pointer rests there, milliseconds.
    ms: f32,
}

impl Default for Dwell {
    fn default() -> Self {
        Dwell { since: None, armed: true, ms: DWELL_MS }
    }
}

pub fn inside(x: f32, y: f32) -> bool {
    x < SIZE && y < SIZE
}

impl Dwell {
    /// The delay, milliseconds; 0 opens the panel as the pointer comes in.
    pub fn set_ms(&mut self, ms: f32) {
        self.ms = ms.max(0.0);
    }

    /// The pointer moved to (`x`, `y`), layout pixels.
    pub fn motion(&mut self, x: f32, y: f32, now: f32) {
        if !inside(x, y) {
            self.since = None;
            self.armed = true;
        } else if self.armed && self.since.is_none() {
            self.since = Some(now);
        }
    }

    /// The pointer came into the window's input region: from outside it, so the corner counts again.
    pub fn enter(&mut self) {
        self.armed = true;
    }

    /// The pointer left the window's input region.
    pub fn leave(&mut self) {
        self.since = None;
        self.armed = true;
    }

    /// A key: the user is at the app below.
    pub fn cancel(&mut self) {
        self.since = None;
    }

    /// The panel closed: no rest counts until the pointer has gone out of the corner.
    pub fn disarm(&mut self) {
        self.since = None;
        self.armed = false;
    }

    /// How far the wait is, 0..1, while the pointer rests in the corner.
    pub fn progress(&self, now: f32) -> Option<f32> {
        self.since.map(|t| if self.ms <= 0.0 { 1.0 } else { ((now - t) / self.ms).clamp(0.0, 1.0) })
    }

    pub fn due(&self, now: f32) -> bool {
        self.progress(now).is_some_and(|p| p >= 1.0)
    }

    /// When the wait ends, for the loop's timeout.
    pub fn due_at(&self) -> Option<f32> {
        self.since.map(|t| t + self.ms)
    }
}

/// The input region (SDL_WEBOS_INPUT_REGION) of the corner in the window's pixels, for a window
/// `w`×`h` drawn at the 1920×1080 layout.
pub fn region(w: i32, h: i32) -> String {
    let cw = (SIZE * w as f32 / crate::ui::LAYOUT_W).ceil().max(1.0) as i32;
    let ch = (SIZE * h as f32 / crate::ui::LAYOUT_H).ceil().max(1.0) as i32;
    format!("0,0,{cw},{ch}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_seconds_at_rest() {
        let mut d = Dwell::default();
        d.set_ms(2000.0);
        d.motion(10.0, 10.0, 100.0);
        assert_eq!(d.progress(1100.0), Some(0.5));
        assert!(!d.due(2000.0));
        d.motion(5.0, 2.0, 1500.0);
        assert!(d.due(2100.0), "moving inside the corner keeps the wait");
        assert_eq!(d.due_at(), Some(2100.0));
    }

    #[test]
    fn the_delay_is_set() {
        let mut d = Dwell::default();
        d.motion(1.0, 1.0, 100.0);
        assert!(!d.due(599.0));
        assert!(d.due(600.0), "0.5 s by default");
        assert_eq!(d.due_at(), Some(600.0));
        let mut d = Dwell::default();
        d.set_ms(0.0);
        d.motion(1.0, 1.0, 100.0);
        assert_eq!(d.progress(100.0), Some(1.0));
        assert!(d.due(100.0), "0: at once");
        d.disarm();
        d.motion(1.0, 1.0, 200.0);
        assert!(!d.due(300.0), "still not after a close");
    }

    #[test]
    fn leaving_keys_and_closing() {
        let mut d = Dwell::default();
        d.set_ms(2000.0);
        d.motion(10.0, 10.0, 0.0);
        d.motion(40.0, 10.0, 500.0);
        assert_eq!(d.progress(600.0), None, "out of the corner");
        d.motion(10.0, 10.0, 1000.0);
        d.leave();
        assert!(!d.due(5000.0), "left the window's region");
        d.motion(1.0, 1.0, 6000.0);
        d.cancel();
        assert!(!d.due(9000.0), "a key ends the wait");
        d.motion(1.0, 1.0, 9000.0);
        assert!(d.due(11000.0), "a new rest after the key");
        d.disarm();
        d.motion(1.0, 1.0, 12000.0);
        assert!(!d.due(20000.0), "the pointer still in the corner after a close");
        d.enter();
        d.motion(1.0, 1.0, 21000.0);
        assert!(d.due(23000.0), "back in from outside");
    }

    #[test]
    fn region_in_window_pixels() {
        assert_eq!(region(1920, 1080), "0,0,32,32");
        assert_eq!(region(1280, 720), "0,0,22,22");
        assert_eq!(region(3840, 2160), "0,0,64,64");
    }
}
