//! The settings: one table of every option (its kind and default) and the values the user chose, kept
//! as JSON in the app's data folder on the TV (/media/developer is writable from the Developer Mode
//! jail and outlives a reinstall; the autostart daemon reads `running` there as root). `eco` is the
//! TV's own setting: the table keeps the last value read from the TV. A few keys are the app's own
//! bookkeeping, not options: the TV's language, and whether the app is meant to be running.

use crate::paint::Colour;
use crate::shade::{self, Look, PRESETS, TINTS};
use serde_json::{Map, Value};

pub enum Kind {
    Toggle(bool),
    /// The values, the default, and how a value is labelled: the key `<prefix>.<value>`, or "" for
    /// the value itself.
    Choice(&'static [&'static str], &'static str, &'static str),
    /// min, max, step, default
    Slider(i64, i64, i64, i64),
}

/// An option: its key, the label and hint of its row in Settings (empty for the panel's own, which
/// the panel labels itself), its kind.
pub struct Opt {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub kind: Kind,
}

macro_rules! opt {
    ($key:literal, $kind:expr) => {
        Opt { key: $key, label: "", hint: "", kind: $kind }
    };
    ($key:literal, $label:literal, $hint:literal, $kind:expr) => {
        Opt { key: $key, label: $label, hint: $hint, kind: $kind }
    };
}
use Kind::*;

/// The app's languages; `auto` is the TV's (Prefs::language).
pub const LANGUAGES: &[&str] = &["auto", "en", "ru", "de", "es", "fr", "pl", "sr", "uk"];

/// The TV's energy saving levels the panel's Eco tile steps through.
pub const ECO: &[&str] = &["off", "min", "med", "max"];

/// The panel's entrance, as webocu-dock's.
pub const EFFECTS: &[&str] = &["edge", "opposite", "top", "bottom", "fade", "pop", "none"];

/// Tweaks -> Window type: the values of appinfo.json's defaultWindowType (scripts/window-type.sh has
/// the same list). The row shows what appinfo.json says, not a stored value.
pub const WINDOW_TYPES: &[&str] = &["popup", "overlay", "card", "minimal", "home", "system_ui"];

/// Appearance -> Hide the panel after, seconds without a key.
pub const AUTO_HIDE: &[&str] = &["3", "5", "10", "20", "30", "60"];

/// The schedule turned the layer off (End): Start may turn it on again. A hand on ⏻ clears it.
pub const OFF_BY_SCHEDULE: &str = "offBySchedule";
/// When a hand last set the layer (⏻, a look), in seconds since the epoch: the schedule leaves the
/// layer so until its next boundary, also when the app starts again.
pub const HAND_AT: &str = "handAt";

/// Tweaks -> Corner delay, seconds.
pub const CORNER_DELAYS: &[&str] = &["0", "0.3", "0.5", "0.7", "1", "2", "3"];

/// Tweaks -> Shades check interval: how often the autostart daemon looks, in seconds. The daemon reads
/// "appWatchStep" from the settings file itself (scripts/autostart.sh has the same list and default).
pub const WATCH_STEPS: &[&str] = &["0.1", "0.2", "0.5", "1", "2", "3"];

/// Where Prefs::language keeps the TV's language it found.
const TV_LANGUAGE: &str = "tvLanguage";
/// false once the user closed the app (✕): the autostart daemon then leaves it closed.
pub const RUNNING: &str = "running";

pub static OPTS: &[Opt] = &[
    opt!("on", Toggle(true)),
    opt!("preset", Choice(PRESETS, "night", "preset")),
    // The custom look (preset "custom").
    opt!("dim", Slider(0, 90, 5, 40)),
    opt!("tint", Choice(TINTS, "amber", "tint")),
    opt!("strength", Slider(0, 80, 5, 30)),
    // The TV's energy saving, as it was read last (some firmwares say auto).
    opt!("eco", Choice(&["off", "min", "med", "max", "auto"], "off", "energy")),
    opt!("schedule", Toggle(false)),
    // Minutes since midnight.
    opt!("from", Slider(0, 1425, 15, 21 * 60)),
    opt!("to", Slider(0, 1425, 15, 7 * 60)),
    opt!("autostart", Toggle(false)),
    // Settings (the window behind the panel's ⚙), as in webocu-dock.
    opt!("appLanguage", "app.language", "app.language.hint", Choice(LANGUAGES, "auto", "lang")),
    opt!("appMode", "app.mode", "app.mode.hint", Choice(&["black", "white"], "black", "app.mode")),
    opt!("appDarkMode", "app.darkMode", "app.darkMode.hint", Toggle(true)),
    opt!("appContrast", "app.contrast", "app.contrast.hint", Toggle(false)),
    opt!("appAccent", "app.accent", "app.accent.hint", Choice(ACCENT_NAMES, "amber", "accent")),
    opt!("appTransparency", "app.transparency", "app.transparency.hint", Slider(0, 70, 5, 0)),
    opt!("appEffect", "app.effect", "app.effect.hint", Choice(EFFECTS, "edge", "app.effect")),
    opt!("appAutoHide", "app.autoHide", "app.autoHide.hint", Choice(AUTO_HIDE, "20", "#sec")),
    opt!(
        "appWindowType",
        "tweaks.windowType",
        "tweaks.windowType.hint",
        Choice(WINDOW_TYPES, "overlay", "tweaks.windowType")
    ),
    opt!("appCornerDelay", "tweaks.cornerDelay", "tweaks.cornerDelay.hint", Choice(CORNER_DELAYS, "0.5", "#sec")),
    opt!("appWatchStep", "tweaks.watchStep", "tweaks.watchStep.hint", Choice(WATCH_STEPS, "1", "#sec")),
];

pub fn opt(key: &str) -> &'static Opt {
    OPTS.iter().find(|o| o.key == key).unwrap_or_else(|| panic!("no option {key}"))
}

/// The accent colours, as webocu-dock has them.
pub const ACCENT_NAMES: &[&str] = &[
    "red", "orange", "amber", "yellow", "lime", "green", "emerald", "teal", "cyan", "azure", "blue", "violet",
    "purple", "orchid", "magenta", "pink", "gray", "silver", "slate", "white", "black", "crimson", "gold", "mint",
    "sky", "indigo", "rose", "coral",
];
const ACCENT_RGB: [u32; 28] = [
    0xff3b30, 0xff7a1a, 0xffab00, 0xffd400, 0xc6e300, 0x3ddc57, 0x00c88a, 0x00bfae, 0x00d5ff, 0x1f8dff, 0x4560ff,
    0x7a5cff, 0xa855f7, 0xd946ef, 0xf21b9c, 0xff5c8a, 0x9ca3af, 0xd1d5db, 0x64748b, 0xf5f5f5, 0x1f1f1f, 0xdc2626,
    0xf59e0b, 0x10b981, 0x0ea5e9, 0x6366f1, 0xf43f5e, 0xfb7185,
];

/// An accent's colour; an unknown name is amber, the default.
pub fn accent_rgb(name: &str) -> Colour {
    let i = ACCENT_NAMES.iter().position(|n| *n == name).unwrap_or(2);
    let v = ACCENT_RGB[i];
    [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]
}

/// What draws over the accent (the lit ⏻): near-black on a light accent, white on a dark one.
pub fn on_accent(c: Colour) -> Colour {
    let l = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
    if l >= 140.0 {
        [16, 20, 28, 255]
    } else {
        [255, 255, 255, 255]
    }
}

/// The colours of a theme: webocu-dock's (the web panels' CSS variables), with the panel's tiles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub panel1: Colour,
    pub panel2: Colour,
    pub rail: Colour,
    pub tile: Colour,
    pub tile_hot: Colour,
    pub text: Colour,
    pub dim: Colour,
    pub mute: Colour,
    /// Text on the focused row (on the accent, in the contrast themes).
    pub hot: Colour,
    pub line: Colour,
    pub focus: Colour,
    pub hover: Colour,
    pub hover_soft: Colour,
    pub track: Colour,
    pub track_hot: Colour,
    pub knob: Colour,
    pub toast: Colour,
    /// The dialog: what dims the window behind it, and its red Confirm.
    pub scrim: Colour,
    pub danger_bg: Colour,
    pub danger_text: Colour,
    pub accent: Colour,
    pub dark: bool,
    pub contrast: bool,
}

/// The red of the dialog's Confirm, as webocu-dock's.
pub const DANGER: Colour = [0xe0, 0x57, 0x4d, 255];

const fn a(r: u8, g: u8, b: u8, alpha: f32) -> Colour {
    [r, g, b, (alpha * 255.0 + 0.5) as u8]
}

impl Palette {
    pub fn new(dark: bool, contrast: bool, accent: Colour) -> Palette {
        let (k, w) = ([0, 0, 0, 255], [255, 255, 255, 255]);
        match (dark, contrast) {
            (true, false) => Palette {
                // A little more see-through than dock's: the panel lies over the picture.
                panel1: a(16, 20, 28, 0.9),
                panel2: a(10, 13, 19, 0.94),
                rail: a(8, 10, 15, 0.6),
                tile: a(255, 255, 255, 0.08),
                tile_hot: a(255, 255, 255, 0.16),
                text: [0xf2, 0xf5, 0xf9, 255],
                dim: [0x9a, 0xa4, 0xb4, 255],
                mute: [0x66, 0x70, 0x7f, 255],
                hot: w,
                line: a(255, 255, 255, 0.08),
                focus: w,
                hover: a(255, 255, 255, 0.1),
                hover_soft: a(255, 255, 255, 0.08),
                track: a(255, 255, 255, 0.2),
                track_hot: a(255, 255, 255, 0.32),
                knob: w,
                toast: a(5, 7, 11, 0.88),
                scrim: a(3, 5, 8, 0.62),
                danger_bg: a(224, 87, 77, 0.22),
                danger_text: [0xff, 0xd9, 0xd5, 255],
                accent,
                dark,
                contrast,
            },
            (false, false) => Palette {
                panel1: a(245, 247, 250, 0.95),
                panel2: a(232, 236, 242, 0.97),
                rail: a(216, 222, 232, 0.72),
                tile: a(16, 22, 32, 0.06),
                tile_hot: a(16, 22, 32, 0.12),
                text: [0x10, 0x16, 0x20, 255],
                dim: [0x46, 0x50, 0x5f, 255],
                mute: [0x6b, 0x74, 0x80, 255],
                hot: k,
                line: a(16, 22, 32, 0.12),
                focus: [0x10, 0x16, 0x1f, 255],
                hover: a(16, 22, 32, 0.1),
                hover_soft: a(16, 22, 32, 0.07),
                track: a(16, 22, 32, 0.22),
                track_hot: a(16, 22, 32, 0.34),
                knob: w,
                toast: a(247, 249, 252, 0.94),
                scrim: a(16, 22, 32, 0.42),
                danger_bg: a(224, 87, 77, 0.18),
                danger_text: [0x7d, 0x1a, 0x12, 255],
                accent,
                dark,
                contrast,
            },
            // High contrast: black on white or white on black, the focus in the accent.
            _ => {
                let (bg, fg) = if dark { (k, w) } else { (w, k) };
                let fg_a = |alpha: f32| [fg[0], fg[1], fg[2], (alpha * 255.0 + 0.5) as u8];
                Palette {
                    panel1: bg,
                    panel2: bg,
                    rail: bg,
                    tile: fg_a(0.12),
                    tile_hot: fg_a(0.24),
                    text: fg,
                    dim: fg,
                    mute: if dark { [0xd0, 0xd0, 0xd0, 255] } else { [0x30, 0x30, 0x30, 255] },
                    hot: k,
                    line: if dark { a(255, 255, 255, 0.4) } else { a(0, 0, 0, 0.55) },
                    focus: accent,
                    hover: accent,
                    hover_soft: accent,
                    track: if dark { a(255, 255, 255, 0.45) } else { a(0, 0, 0, 0.5) },
                    track_hot: if dark { a(255, 255, 255, 0.7) } else { a(0, 0, 0, 0.75) },
                    knob: if dark { w } else { k },
                    toast: bg,
                    scrim: if dark { a(0, 0, 0, 0.8) } else { a(255, 255, 255, 0.8) },
                    danger_bg: [0x7d, 0x1a, 0x12, 255],
                    danger_text: w,
                    accent,
                    dark,
                    contrast,
                }
            }
        }
    }
}

pub struct Prefs {
    map: Map<String, Value>,
    path: Option<String>,
    /// Changed since the last save.
    pub dirty: bool,
}

impl Prefs {
    /// The settings in `path` (none: defaults that are never saved, as in screenshots).
    pub fn load(path: Option<String>) -> Prefs {
        let map = path
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        Prefs { map, path, dirty: false }
    }

    /// The same settings, never written back (screenshots read a prefs file and leave it alone).
    pub fn without_file(self) -> Prefs {
        Prefs { path: None, ..self }
    }

    /// Writes the file whole (a new file renamed over the old one).
    pub fn save(&mut self) {
        self.dirty = false;
        let Some(path) = &self.path else { return };
        if let Some(dir) = std::path::Path::new(path).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = format!("{path}.new");
        let text = Value::Object(self.map.clone()).to_string();
        if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)) {
            crate::log!("settings {path}: {e}");
        }
    }

    pub fn set(&mut self, key: &str, v: Value) {
        if self.map.get(key) != Some(&v) {
            self.map.insert(key.to_string(), v);
            self.dirty = true;
        }
    }

    pub fn remove(&mut self, key: &str) {
        if self.map.remove(key).is_some() {
            self.dirty = true;
        }
    }

    /// General -> Reset settings: everything back to the defaults, the app switches too. What stands
    /// for the TV stays (the autostart link, the energy saving it reported), and so does "running",
    /// so that the autostart daemon still knows the app was not closed by the user.
    pub fn reset(&mut self) {
        let keep: Vec<(String, Value)> = ["autostart", "eco", RUNNING]
            .iter()
            .filter_map(|k| self.map.get(*k).map(|v| (k.to_string(), v.clone())))
            .collect();
        self.map.clear();
        self.map.extend(keep);
        self.dirty = true;
    }

    /// The language to show: the chosen one, or for `auto` the TV's, asked once (`detect`) and kept
    /// under `tvLanguage`, English when the TV could not tell quickly.
    pub fn language(&mut self, detect: impl FnOnce() -> Result<String, String>) -> &'static str {
        let choice = self.choice("appLanguage");
        if choice != "auto" {
            self.remove(TV_LANGUAGE);
            return choice;
        }
        let kept = self.map.get(TV_LANGUAGE).and_then(Value::as_str);
        if let Some(code) = kept.and_then(|k| crate::strings::LANGS.iter().copied().find(|l| *l == k)) {
            return code;
        }
        let code = match detect() {
            Ok(tag) => {
                crate::log!("TV language {tag}");
                crate::strings::from_locale(&tag)
            }
            Err(e) => {
                crate::log!("TV language unknown, English: {e}");
                "en"
            }
        };
        self.set(TV_LANGUAGE, code.into());
        code
    }

    /// A flag kept beside the options (not one of them): false when it is not there.
    pub fn map_bool(&self, key: &str) -> bool {
        self.map.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    /// A number kept beside the options: None when it is not there.
    pub fn map_i64(&self, key: &str) -> Option<i64> {
        self.map.get(key).and_then(Value::as_i64)
    }

    pub fn on(&self, key: &str) -> bool {
        let Toggle(def) = opt(key).kind else { panic!("{key} is no toggle") };
        self.map.get(key).and_then(Value::as_bool).unwrap_or(def)
    }

    /// The stored value when it is one of the option's, else its default.
    pub fn choice(&self, key: &str) -> &'static str {
        let Choice(values, def, _) = opt(key).kind else { panic!("{key} is no choice") };
        let stored = self.map.get(key).and_then(Value::as_str);
        stored.and_then(|s| values.iter().copied().find(|v| *v == s)).unwrap_or(def)
    }

    /// The stored number held to the slider's range and steps.
    pub fn num(&self, key: &str) -> i64 {
        let Slider(min, max, step, def) = opt(key).kind else { panic!("{key} is no slider") };
        match self.map.get(key).and_then(Value::as_f64) {
            Some(v) => (min + ((v - min as f64) / step as f64).round() as i64 * step).clamp(min, max),
            None => def,
        }
    }

    /// The theme's colours (Settings → Appearance).
    /// General -> Applications: whether app `id` is switched on (off until switched, a new app too).
    pub fn app_on(&self, id: &str) -> bool {
        self.map.get(&format!("app:{id}")).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn set_app_on(&mut self, id: &str, on: bool) {
        self.set(&format!("app:{id}"), Value::Bool(on));
    }

    /// Whether any app is switched on.
    pub fn any_app_on(&self) -> bool {
        self.map.iter().any(|(k, v)| k.starts_with("app:") && v.as_bool() == Some(true))
    }

    /// Appearance -> Hide the panel after, milliseconds.
    pub fn auto_hide_ms(&self) -> f32 {
        self.choice("appAutoHide").parse::<f32>().unwrap_or(20.0) * 1000.0
    }

    /// Tweaks -> Corner delay, milliseconds.
    pub fn corner_ms(&self) -> f32 {
        self.choice("appCornerDelay").parse::<f32>().unwrap_or(0.5) * 1000.0
    }

    pub fn palette(&self) -> Palette {
        Palette::new(self.on("appDarkMode"), self.on("appContrast"), accent_rgb(self.choice("appAccent")))
    }

    /// How opaque the panels are (Settings → Appearance → Transparency), 0.3..1.
    pub fn opacity(&self) -> f32 {
        (100 - self.num("appTransparency")) as f32 / 100.0
    }

    /// What the layer looks like now: the preset's look, or the custom one.
    pub fn look(&self) -> Look {
        shade::preset(self.choice("preset")).unwrap_or(Look {
            dim: self.num("dim"),
            tint: self.choice("tint"),
            strength: self.num("strength"),
        })
    }

    /// Before a hand changes dimming, tint or strength: a preset becomes the custom look it stands
    /// for, so the change starts from what is on the screen.
    pub fn customise(&mut self) {
        if let Some(l) = shade::preset(self.choice("preset")) {
            self.set("dim", l.dim.into());
            self.set("tint", l.tint.into());
            self.set("strength", l.strength.into());
            self.set("preset", "custom".into());
        }
    }

    /// The next (or previous) value of a choice, round the end.
    pub fn cycle(&mut self, key: &str, by: i64) {
        let Choice(values, ..) = opt(key).kind else { panic!("{key} is no choice") };
        let i = values.iter().position(|v| *v == self.choice(key)).unwrap_or(0) as i64;
        let n = values.len() as i64;
        self.set(key, values[(i + by).rem_euclid(n) as usize].into());
    }

    /// A slider moved by `steps`, held to its range; whether it moved.
    pub fn nudge(&mut self, key: &str, steps: i64) -> bool {
        let Slider(min, max, step, _) = opt(key).kind else { panic!("{key} is no slider") };
        let (old, new) = (self.num(key), (self.num(key) + steps * step).clamp(min, max));
        self.set(key, new.into());
        old != new
    }

    pub fn toggle(&mut self, key: &str) {
        let v = !self.on(key);
        self.set(key, v.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_validation() {
        let mut p = Prefs::load(None);
        assert!(p.on("on"));
        assert_eq!(p.choice("preset"), "night");
        assert_eq!(p.choice("eco"), "off");
        assert_eq!(p.opacity(), 1.0, "opaque until asked");
        p.set("appTransparency", serde_json::json!(12));
        assert_eq!(p.num("appTransparency"), 10);
        p.set("appTransparency", serde_json::json!(95));
        assert_eq!(p.opacity(), 0.3, "held to 70%");
        p.set("eco", "auto".into());
        assert_eq!(p.choice("eco"), "auto", "the TV's auto is kept");
        p.set("eco", "screen_off".into());
        assert_eq!(p.choice("eco"), "off");
        assert_eq!((p.num("from"), p.num("to")), (1260, 420));
        p.set("dim", serde_json::json!(93));
        assert_eq!(p.num("dim"), 90, "held to the range");
        p.set("strength", serde_json::json!(12));
        assert_eq!(p.num("strength"), 10, "snapped to a step");
        p.set("tint", "beige".into());
        assert_eq!(p.choice("tint"), "amber", "an unknown value is the default");
        assert_eq!((p.choice("appEffect"), p.corner_ms()), ("edge", 500.0));
        p.set("appCornerDelay", "0".into());
        assert_eq!(p.corner_ms(), 0.0);
        p.set("appCornerDelay", "2".into());
        assert_eq!(p.corner_ms(), 2000.0);
        assert_eq!(p.choice("appMode"), "black");
        assert!(!p.app_on("netflix") && !p.any_app_on(), "every app off at first");
        p.set_app_on("netflix", true);
        assert!(p.app_on("netflix") && p.any_app_on());
        p.set_app_on("netflix", false);
        assert!(!p.any_app_on());
        for o in OPTS {
            match o.kind {
                Choice(values, def, _) => assert!(values.contains(&def), "{}", o.key),
                Slider(min, max, step, def) => {
                    assert!(min <= def && def <= max && (def - min) % step == 0, "{}", o.key)
                }
                Toggle(_) => {}
            }
        }
    }

    #[test]
    fn presets_and_custom() {
        let mut p = Prefs::load(None);
        assert_eq!(p.look(), shade::preset("night").unwrap());
        p.cycle("preset", 1);
        assert_eq!(p.choice("preset"), "cinema");
        p.cycle("preset", -2);
        assert_eq!(p.choice("preset"), "custom", "round the start");
        p.cycle("preset", -8);
        assert_eq!(p.choice("preset"), "cinema");
        // A hand on the dimming: the custom look starts from Cinema's.
        p.customise();
        assert!(p.nudge("dim", 1));
        assert_eq!(p.choice("preset"), "custom");
        assert_eq!(p.look(), Look { dim: 30, tint: "none", strength: 0 });
        p.customise();
        assert_eq!(p.look(), Look { dim: 30, tint: "none", strength: 0 }, "custom stays custom");
        assert!(!p.nudge("strength", -1), "at the bottom already");
        p.set("dim", 90.into());
        assert!(!p.nudge("dim", 1));
    }

    #[test]
    fn language_once_and_bookkeeping() {
        let mut p = Prefs::load(None);
        assert_eq!(p.language(|| Ok("uk-UA".into())), "uk");
        assert_eq!(p.language(|| panic!("asked again")), "uk", "kept");
        p.set("appLanguage", "de".into());
        assert_eq!(p.language(|| panic!("not asked for a chosen language")), "de");
    }

    #[test]
    fn themes() {
        let mut p = Prefs::load(None);
        let dark = p.palette();
        assert!(dark.dark && !dark.contrast);
        assert_eq!(dark.accent, [0xff, 0xab, 0x00, 255], "amber, the panel's colour before themes");
        assert_eq!(dark.tile, [255, 255, 255, 20]);
        p.set("appDarkMode", false.into());
        p.set("appAccent", "teal".into());
        let light = p.palette();
        assert!(!light.dark);
        assert_eq!(light.text, [0x10, 0x16, 0x20, 255]);
        assert_eq!(light.accent, accent_rgb("teal"));
        p.set("appContrast", true.into());
        let hc = p.palette();
        assert_eq!((hc.panel1, hc.text, hc.focus), ([255; 4], [0, 0, 0, 255], accent_rgb("teal")));
        assert_eq!(accent_rgb("nope"), accent_rgb("amber"));
        assert_eq!(ACCENT_NAMES.len(), ACCENT_RGB.len());
        assert_eq!(on_accent(accent_rgb("amber")), [16, 20, 28, 255]);
        assert_eq!(on_accent(accent_rgb("black")), [255; 4]);
        assert_eq!(on_accent(accent_rgb("indigo")), [255; 4]);
    }

    #[test]
    fn reset_keeps_the_tv() {
        let mut p = Prefs::load(None);
        p.set("tint", "blue".into());
        p.set("appCornerDelay", "2".into());
        p.set_app_on("netflix", true);
        p.set("autostart", true.into());
        p.set("eco", "max".into());
        p.set(RUNNING, true.into());
        p.reset();
        assert_eq!(p.choice("tint"), "amber");
        assert_eq!(p.corner_ms(), 500.0);
        assert!(!p.app_on("netflix"));
        assert!(p.on("autostart"), "the link on the TV is still there");
        assert_eq!(p.choice("eco"), "max");
        assert_eq!(p.map.get(RUNNING), Some(&Value::Bool(true)));
        assert!(p.dirty);
    }

    #[test]
    fn save_and_load() {
        let path = std::env::temp_dir().join(format!("shades-prefs-{}.json", std::process::id()));
        let path = path.to_string_lossy().into_owned();
        let mut p = Prefs::load(Some(path.clone()));
        p.set("tint", "blue".into());
        p.set(RUNNING, false.into());
        p.save();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(r#""running":false"#), "the daemon greps for this: {text}");
        let q = Prefs::load(Some(path.clone()));
        assert_eq!(q.choice("tint"), "blue");
        let _ = std::fs::remove_file(path);
    }
}
