//! The panel in the top-left corner, after LG's Quick Settings: a header with the settings, power and
//! close buttons, a wide tile for the preset, then tiles of two columns, each with its name, its value
//! and under it the dots of its choices or the bar of its level. Eco is the TV's own energy saving,
//! shown as the TV last said and set on it directly.
//!
//! The remote: the arrows move the focus, OK presses a button or switches a toggle, and on a choice
//! (the preset, the tint, Eco) or a level it holds the tile: then ◀ ▶ change it and OK or Back let go.
//! Back closes the panel. The pointer: hovering moves the focus, a click is OK (on a level's bar it
//! sets the level where it points), the wheel changes what is under it, a click beside the panel
//! closes it.

use crate::clock::hhmm;
use crate::ease;
use crate::prefs::{self, on_accent, Kind, Palette, Prefs, ECO};
use crate::sdl::FRect;
use crate::shade;
use crate::strings::{seconds, t, tf};
use crate::ui::{contains, rect, Ui, LAYOUT_H, LAYOUT_W, NO_TF, W400, W600, W700};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Settings,
    Power,
    Quit,
    Preset,
    Dim,
    Tint,
    Strength,
    Eco,
    Schedule,
    Autostart,
    From,
    To,
}

use Item::*;

/// The focus moves over these rows.
const ROWS: &[&[Item]] =
    &[&[Settings, Power, Quit], &[Preset], &[Dim, Tint], &[Strength, Eco], &[Schedule, Autostart], &[From, To]];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
}

/// What a key or the pointer changed, for the app to act on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    None,
    /// The focus or the hold moved: draw again.
    Moved,
    /// The layer's look (preset, dimming, tint, strength).
    Look,
    /// The layer on or off.
    Power,
    /// The TV's energy saving changed: the app writes it to the TV.
    Eco,
    /// The schedule: on or off, or its times.
    Schedule,
    /// Autostart asked to switch (it goes through root; the app changes the setting when it is done).
    Autostart,
    /// The Settings window.
    Settings,
    Close,
    Quit,
}

impl Item {
    /// Held with OK, changed with ◀ ▶: the choices and the levels.
    fn holds(self) -> bool {
        matches!(self, Preset | Tint | Eco) || self.level().is_some()
    }

    /// The setting of a level.
    fn level(self) -> Option<&'static str> {
        Some(match self {
            Dim => "dim",
            Strength => "strength",
            From => "from",
            To => "to",
            _ => return None,
        })
    }

    /// Levels drawn as a bar, which a click sets.
    fn has_bar(self) -> bool {
        matches!(self, Dim | Strength)
    }
}

// The layout, at 1920×1080.
const X0: f32 = 48.0;
const Y0: f32 = 48.0;
const W: f32 = 600.0;
const PAD: f32 = 24.0;
const GAP: f32 = 16.0;
const HEAD_H: f32 = 64.0;
const PILL_H: f32 = 96.0;
const TILE_H: f32 = 124.0;
const TILE_R: f32 = 20.0;
const ENTER_MS: f32 = 240.0;
const FADE_MS: f32 = 200.0;

/// What the panel shows of the TV's own state.
#[derive(Clone, Copy, Debug, Default)]
pub struct TvState {
    /// Start with TV is being switched (through root).
    pub autostart_busy: bool,
    /// The TV has told its energy saving since the app started (else Eco is drawn faint).
    pub eco_known: bool,
}

pub struct Panel {
    row: usize,
    col: usize,
    /// The column the focus goes back to on a row of two.
    col_mem: usize,
    /// A level is held: ◀ ▶ change it.
    pub held: bool,
    /// Where the last frame put each item, for the pointer.
    targets: Vec<(Item, FRect)>,
    area: FRect,
    /// When the entrance started.
    open_at: f32,
}

impl Default for Panel {
    fn default() -> Self {
        Panel { row: 1, col: 0, col_mem: 0, held: false, targets: Vec::new(), area: rect(X0, Y0, W, 0.0), open_at: 0.0 }
    }
}

fn place(item: Item) -> (usize, usize) {
    for (r, row) in ROWS.iter().enumerate() {
        if let Some(c) = row.iter().position(|i| *i == item) {
            return (r, c);
        }
    }
    (1, 0)
}

impl Panel {
    pub fn focus(&self) -> Item {
        ROWS[self.row][self.col]
    }

    /// The panel comes out: the focus on ⏻, nothing held.
    pub fn open(&mut self, now: f32) {
        self.open_on(now, Power);
    }

    /// The panel comes out with the focus on `item` (⚙, back from Settings).
    pub fn open_on(&mut self, now: f32, item: Item) {
        let (row, col) = place(item);
        *self = Panel {
            row,
            col,
            col_mem: col,
            targets: std::mem::take(&mut self.targets),
            area: self.area,
            open_at: now,
            ..Panel::default()
        };
    }

    /// Where the panel ends on the right, for what is drawn beside it.
    pub fn right(&self) -> f32 {
        X0 + W
    }

    pub fn animating(&self, now: f32) -> bool {
        now < self.open_at + ENTER_MS
    }

    fn go(&mut self, d: i64) -> Act {
        let row = (self.row as i64 + d).clamp(0, ROWS.len() as i64 - 1) as usize;
        if row == self.row {
            return Act::None;
        }
        self.row = row;
        self.col = self.col_mem.min(ROWS[row].len() - 1);
        Act::Moved
    }

    fn side(&mut self, d: i64) -> Act {
        let col = (self.col as i64 + d).clamp(0, ROWS[self.row].len() as i64 - 1) as usize;
        if col == self.col {
            return Act::None;
        }
        self.col = col;
        self.col_mem = col;
        Act::Moved
    }

    pub fn key(&mut self, k: Key, p: &mut Prefs) -> Act {
        let item = self.focus();
        if self.held {
            match k {
                Key::Left => return nudge(item, -1, p),
                Key::Right => return nudge(item, 1, p),
                Key::Ok | Key::Back => {
                    self.held = false;
                    return Act::Moved;
                }
                Key::Up | Key::Down => self.held = false,
            }
        }
        match k {
            Key::Up => self.go(-1),
            Key::Down => self.go(1),
            Key::Left => self.side(-1),
            Key::Right => self.side(1),
            Key::Ok => self.activate(item, p),
            Key::Back => Act::Close,
        }
    }

    /// OK on an item.
    fn activate(&mut self, item: Item, p: &mut Prefs) -> Act {
        match item {
            Settings => Act::Settings,
            Power => {
                p.toggle("on");
                Act::Power
            }
            Quit => Act::Quit,
            Schedule => {
                p.toggle("schedule");
                Act::Schedule
            }
            Autostart => Act::Autostart,
            i if i.holds() => {
                self.held = !self.held;
                Act::Moved
            }
            _ => Act::None,
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<(Item, FRect)> {
        self.targets.iter().find(|(_, r)| contains(r, x, y)).copied()
    }

    /// The pointer at (`x`, `y`), and whether it clicked there.
    pub fn pointer(&mut self, x: f32, y: f32, click: bool, p: &mut Prefs) -> Act {
        let Some((item, r)) = self.hit(x, y) else {
            return if click && !contains(&self.area, x, y) { Act::Close } else { Act::None };
        };
        let mut act = Act::None;
        if item != self.focus() {
            let (row, col) = place(item);
            (self.row, self.col, self.col_mem) = (row, col, col);
            self.held = false;
            act = Act::Moved;
        }
        if !click {
            return act;
        }
        if item.has_bar() {
            return set_from_bar(item, (x - r.x - 20.0) / (r.w - 40.0), p);
        }
        self.activate(item, p)
    }

    /// The wheel over (`x`, `y`): `dy` steps, positive away from the user.
    pub fn wheel(&mut self, x: f32, y: f32, dy: i32, p: &mut Prefs) -> Act {
        let item = self.hit(x, y).map(|(i, _)| i).unwrap_or(self.focus());
        nudge(item, dy.signum() as i64, p)
    }

    // ------------------------------------------------------------------ drawing ---

    pub fn draw(&mut self, ui: &mut Ui, p: &Prefs, now: f32, tv: TvState) {
        let pal = ui.pal;
        let inner = W - 2.0 * PAD;
        let delay = p.choice("appCornerDelay");
        let hint = if delay == "0" { t("panel.hint.now") } else { tf("panel.hint", &[("sec", &seconds(delay))]) };
        let hint = ui.wrap(&hint, 20.0, W400, inner);
        let rows = (ROWS.len() - 2) as f32;
        let grid_h = rows * TILE_H + (rows - 1.0) * GAP;
        let h = PAD + HEAD_H + GAP + PILL_H + GAP + grid_h + GAP + hint.len() as f32 * 26.0 + PAD;
        self.area = rect(X0, Y0, W, h);
        let (tf, alpha) = entrance(p.choice("appEffect"), now - self.open_at, h);
        ui.set_tf(tf);
        ui.panel_back(self.area, 28.0, alpha);
        self.targets.clear();
        let focus = self.focus();
        let on = p.on("on");

        // The header: the name, the state (or what the focused button does), the two buttons.
        let (x, y) = (X0 + PAD, Y0 + PAD);
        ui.put(&t("app.title"), 36.0, W700, x, y + 34.0, pal.text, alpha);
        let preset = t(&format!("preset.{}", p.choice("preset")));
        let state = match focus {
            Settings => t("btn.settings"),
            Power => t("btn.power"),
            Quit => t("btn.quit"),
            _ if on => format!("{} · {preset}", t("state.on")),
            _ => t("state.off"),
        };
        let state = ui.ellipsize(&state, 22.0, W400, inner - 3.0 * HEAD_H - 3.0 * GAP);
        ui.put(&state, 22.0, W400, x, y + 60.0, pal.dim, alpha);
        let quit = rect(X0 + W - PAD - HEAD_H, y, HEAD_H, HEAD_H);
        let power = rect(quit.x - GAP - HEAD_H, y, HEAD_H, HEAD_H);
        let settings = rect(power.x - GAP - HEAD_H, y, HEAD_H, HEAD_H);
        for (item, r) in [(Settings, settings), (Power, power), (Quit, quit)] {
            let lit = item == Power && on;
            let fill = if lit {
                pal.accent
            } else if focus == item {
                pal.tile_hot
            } else {
                pal.tile
            };
            ui.rrect(r, r.h / 2.0, 0.0, fill, alpha);
            let (glyph, size) = match item {
                Settings => ("app", 34.0),
                Power => ("power", 36.0),
                _ => ("x", 32.0),
            };
            let g = rect(r.x + (r.w - size) / 2.0, r.y + (r.h - size) / 2.0, size, size);
            ui.glyph(glyph, g, if lit { on_accent(pal.accent) } else { pal.text }, alpha);
            self.ring(ui, &pal, item, r, r.h / 2.0, alpha);
            self.targets.push((item, r));
        }

        // The preset: a wide tile, its name and a dot for each preset.
        let pill = rect(x, y + HEAD_H + GAP, inner, PILL_H);
        ui.rrect(pill, 24.0, 0.0, if focus == Preset { pal.tile_hot } else { pal.tile }, alpha);
        let name_w = ui.measure(&preset, 34.0, W600);
        let colour = if on { pal.text } else { pal.dim };
        ui.put(&preset, 34.0, W600, pill.x + (pill.w - name_w) / 2.0, pill.y + 52.0, colour, alpha);
        let at = shade::PRESETS.iter().position(|v| *v == p.choice("preset")).unwrap_or(0);
        dots(ui, &pal, pill.x + pill.w / 2.0, pill.y + 76.0, pill.w - 40.0, shade::PRESETS.len(), at, alpha);
        self.ring(ui, &pal, Preset, pill, 24.0, alpha);
        self.targets.push((Preset, pill));

        // The tiles.
        let tw = (inner - GAP) / 2.0;
        let mut ty = pill.y + PILL_H + GAP;
        for row in &ROWS[2..] {
            for (c, item) in row.iter().enumerate() {
                let r = rect(x + c as f32 * (tw + GAP), ty, tw, TILE_H);
                self.tile(ui, p, *item, r, alpha, tv);
                self.targets.push((*item, r));
            }
            ty += TILE_H + GAP;
        }

        // How to open it again.
        let mut base = ty + 20.0;
        for line in &hint {
            ui.put(line, 20.0, W400, x, base, pal.mute, alpha);
            base += 26.0;
        }
        ui.set_tf(NO_TF);
    }

    /// The focus ring round an item: the theme's focus colour, the accent while the item is held.
    fn ring(&self, ui: &mut Ui, pal: &Palette, item: Item, r: FRect, radius: f32, alpha: f32) {
        if self.focus() == item {
            let c = if self.held { pal.accent } else { pal.focus };
            ui.rrect(r, radius, 3.0, c, alpha);
        }
    }

    fn tile(&self, ui: &mut Ui, p: &Prefs, item: Item, r: FRect, alpha: f32, tv: TvState) {
        let pal = ui.pal;
        let focused = self.focus() == item;
        let held = focused && self.held;
        ui.rrect(r, TILE_R, 0.0, if focused { pal.tile_hot } else { pal.tile }, alpha);
        let title = t(match item {
            Dim => "tile.dim",
            Tint => "tile.tint",
            Strength => "tile.strength",
            Eco => "tile.eco",
            Schedule => "tile.schedule",
            Autostart => "tile.autostart",
            From => "tile.from",
            _ => "tile.to",
        });
        let (x, w) = (r.x + 20.0, r.w - 40.0);
        let title = ui.ellipsize(&title, 22.0, W400, w);
        ui.put(&title, 22.0, W400, x, r.y + 36.0, pal.dim, alpha);
        let look = p.look();
        let state = |v: bool| t(if v { "state.on" } else { "state.off" });
        // The value, whether it counts now (else it is drawn faint), and what goes under it.
        let (value, live) = match item {
            Dim => (format!("{}%", look.dim), true),
            Tint => (t(&format!("tint.{}", look.tint)), true),
            Strength => (format!("{}%", look.strength), look.tint != "none"),
            Eco => (t(&format!("energy.{}", p.choice("eco"))), tv.eco_known),
            Schedule => (state(p.on("schedule")), true),
            Autostart => (state(p.on("autostart")), !tv.autostart_busy),
            From => (hhmm(p.num("from")), p.on("schedule")),
            _ => (hhmm(p.num("to")), p.on("schedule")),
        };
        let colour = if held {
            pal.accent
        } else if live {
            pal.text
        } else {
            pal.mute
        };
        let switch = matches!(item, Schedule | Autostart);
        let room = if switch {
            w - 76.0
        } else if item == Tint {
            w - 40.0
        } else {
            w
        };
        // A long value (Don't change, in some languages) takes a smaller size before it is cut.
        let px = [32.0, 28.0, 24.0].into_iter().find(|px| ui.measure(&value, *px, W600) <= room).unwrap_or(24.0);
        let value = ui.ellipsize(&value, px, W600, room);
        ui.put(&value, px, W600, x, r.y + 80.0, colour, alpha);
        match item {
            Tint => {
                let c = shade::tint_rgb(look.tint);
                let sw = rect(x + w - 28.0, r.y + 52.0, 28.0, 28.0);
                if look.tint == "none" {
                    ui.rrect(sw, 14.0, 2.0, pal.dim, alpha);
                } else {
                    ui.rrect(sw, 14.0, 0.0, [c[0], c[1], c[2], 255], alpha);
                }
                let at = shade::TINTS.iter().position(|v| *v == look.tint).unwrap_or(0);
                dots(ui, &pal, r.x + r.w / 2.0, r.y + 102.0, w, shade::TINTS.len(), at, alpha);
            }
            Eco => {
                // Auto (some firmwares) is none of the steps: no dot lit.
                let at = ECO.iter().position(|v| *v == p.choice("eco")).unwrap_or(usize::MAX);
                dots(ui, &pal, r.x + r.w / 2.0, r.y + 102.0, w, ECO.len(), at, alpha);
            }
            Dim | Strength => {
                let key = item.level().unwrap_or("dim");
                let v = if item == Dim { look.dim } else { look.strength };
                if let Kind::Slider(min, max, _, _) = prefs::opt(key).kind {
                    let min = min.max(0);
                    if v >= min {
                        let frac = (v - min) as f32 / (max - min) as f32;
                        let bar = rect(x, r.y + 98.0, w, 6.0);
                        ui.rrect(bar, 3.0, 0.0, pal.track, alpha);
                        let fill = if live { pal.accent } else { pal.mute };
                        ui.rrect(rect(x, bar.y, (w * frac).max(6.0), 6.0), 3.0, 0.0, fill, alpha);
                    }
                }
            }
            Schedule | Autostart => {
                let v = p.on(if item == Schedule { "schedule" } else { "autostart" });
                let (sw, sh) = (60.0, 32.0);
                let s = rect(x + w - sw, r.y + 54.0, sw, sh);
                ui.rrect(
                    s,
                    sh / 2.0,
                    0.0,
                    if v { pal.accent } else { pal.track },
                    alpha * if live { 1.0 } else { 0.5 },
                );
                let kd = sh - 8.0;
                let kx = s.x + 4.0 + if v { sw - 8.0 - kd } else { 0.0 };
                ui.rrect(rect(kx, s.y + 4.0, kd, kd), kd / 2.0, 0.0, pal.knob, alpha);
            }
            _ => {}
        }
        self.ring(ui, &pal, item, r, TILE_R, alpha);
    }
}

/// A held tile changed by `by` steps (◀ ▶, the wheel): the preset and the tint go round their
/// values, Eco and a level move within their range. The look's values first make the preset the
/// custom look; Start and End go round the clock.
fn nudge(item: Item, by: i64, p: &mut Prefs) -> Act {
    match item {
        Preset => {
            p.cycle("preset", by);
            return Act::Look;
        }
        Tint => {
            p.customise();
            p.cycle("tint", by);
            return Act::Look;
        }
        Eco => {
            // Auto counts as Off.
            let at = ECO.iter().position(|v| *v == p.choice("eco")).unwrap_or(0) as i64;
            let to = ECO[(at + by).clamp(0, ECO.len() as i64 - 1) as usize];
            if to == p.choice("eco") {
                return Act::None;
            }
            p.set("eco", to.into());
            return Act::Eco;
        }
        _ => {}
    }
    let Some(key) = item.level() else { return Act::None };
    match item {
        From | To => {
            let v = (p.num(key) + by * 15).rem_euclid(24 * 60);
            p.set(key, v.into());
            Act::Schedule
        }
        _ => {
            p.customise();
            if p.nudge(key, by) {
                Act::Look
            } else {
                Act::Moved
            }
        }
    }
}

/// A click on a level's bar at `frac` (0..1) of its width sets the level there.
fn set_from_bar(item: Item, frac: f32, p: &mut Prefs) -> Act {
    let Some(key) = item.level() else { return Act::None };
    let Kind::Slider(min, max, step, _) = prefs::opt(key).kind else { return Act::None };
    let steps = ((max - min) as f32 * frac.clamp(0.0, 1.0) / step as f32).round() as i64;
    p.customise();
    p.set(key, (min + steps * step).into());
    Act::Look
}

/// Where the entrance has the panel `t` ms after it began (Appearance -> Entrance effect, as
/// webocu-dock's): translation, scale and the scale's origin, and its opacity. The panel comes from
/// behind its edge (the left) by default; from the right, the top or the bottom; or fades, or grows a
/// little from its edge. `h`: the panel's height.
fn entrance(effect: &str, t: f32, h: f32) -> ([f32; 5], f32) {
    if effect == "none" {
        return (NO_TF, 1.0);
    }
    let k = 1.0 - ease::out_quart((t / ENTER_MS).clamp(0.0, 1.0));
    let alpha = (t / FADE_MS).clamp(0.0, 1.0);
    let tf = match effect {
        "opposite" => [(LAYOUT_W - X0) * k, 0.0, 1.0, 0.0, 0.0],
        "top" => [0.0, -(h + Y0) * k, 1.0, 0.0, 0.0],
        "bottom" => [0.0, (LAYOUT_H - Y0) * k, 1.0, 0.0, 0.0],
        "fade" => NO_TF,
        "pop" => [0.0, 0.0, 1.0 - 0.15 * k, X0, Y0 + h / 2.0],
        _ => [-(W + X0) * k, 0.0, 1.0, 0.0, 0.0],
    };
    (tf, alpha)
}

/// A row of `n` dots centred on `cx` within `room` pixels, the `at`-th lit and larger (LG's choice
/// indicator); many values close up.
fn dots(ui: &mut Ui, pal: &Palette, cx: f32, cy: f32, room: f32, n: usize, at: usize, alpha: f32) {
    let step = dot_step(room, n);
    let x0 = cx - (n as f32 - 1.0) * step / 2.0;
    for i in 0..n {
        let (d, c) = if i == at { (10.0, pal.text) } else { (7.0, pal.track) };
        let x = x0 + i as f32 * step;
        ui.rrect(rect(x - d / 2.0, cy - d / 2.0, d, d), d / 2.0, 0.0, c, alpha);
    }
}

/// The dots' spacing: 16 px, less when `n` of them (the lit one 10 px wide) would not fit `room`.
fn dot_step(room: f32, n: usize) -> f32 {
    if n < 2 {
        return 16.0;
    }
    ((room - 10.0) / (n as f32 - 1.0)).floor().min(16.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel() -> (Panel, Prefs) {
        let mut pn = Panel::default();
        pn.open_on(0.0, Preset);
        (pn, Prefs::load(None))
    }

    #[test]
    fn opens_on_power() {
        let mut pn = Panel::default();
        pn.open(0.0);
        assert_eq!(pn.focus(), Power, "the layer's switch first");
        pn.open_on(0.0, Settings);
        assert_eq!(pn.focus(), Settings, "back from Settings: on ⚙");
    }

    #[test]
    fn focus_moves_over_the_rows() {
        let (mut pn, mut p) = panel();
        assert_eq!(pn.focus(), Preset);
        assert_eq!(pn.key(Key::Up, &mut p), Act::Moved);
        assert_eq!(pn.focus(), Settings);
        assert_eq!(pn.key(Key::Up, &mut p), Act::None, "the top");
        pn.key(Key::Right, &mut p);
        assert_eq!(pn.focus(), Power);
        pn.key(Key::Right, &mut p);
        assert_eq!(pn.focus(), Quit);
        assert_eq!(pn.key(Key::Right, &mut p), Act::None, "the right end");
        pn.key(Key::Down, &mut p);
        assert_eq!(pn.focus(), Preset, "a row of one");
        pn.key(Key::Down, &mut p);
        assert_eq!(pn.focus(), Tint, "the column remembered");
        for _ in 0..9 {
            pn.key(Key::Down, &mut p);
        }
        assert_eq!(pn.focus(), To, "the bottom");
        assert_eq!(pn.key(Key::Back, &mut p), Act::Close);
        pn.open_on(0.0, Settings);
        assert_eq!(pn.focus(), Settings, "back from Settings");
        pn.key(Key::Down, &mut p);
        pn.key(Key::Down, &mut p);
        assert_eq!(pn.focus(), Dim);
    }

    #[test]
    fn choices_toggles_and_levels() {
        let (mut pn, mut p) = panel();
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Moved, "OK takes the preset");
        assert!(pn.held);
        assert_eq!(p.choice("preset"), "night", "and changes nothing");
        assert_eq!(pn.key(Key::Right, &mut p), Act::Look);
        assert_eq!(p.choice("preset"), "cinema");
        pn.key(Key::Left, &mut p);
        assert_eq!(pn.key(Key::Left, &mut p), Act::Look);
        assert_eq!(p.choice("preset"), "custom", "round the start");
        pn.key(Key::Right, &mut p);
        pn.key(Key::Right, &mut p);
        assert_eq!(p.choice("preset"), "cinema");
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Moved, "OK lets go");
        assert!(!pn.held);
        pn.key(Key::Down, &mut p);
        assert_eq!(pn.focus(), Dim);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Moved);
        assert!(pn.held);
        assert_eq!(pn.key(Key::Right, &mut p), Act::Look);
        assert_eq!(p.choice("preset"), "custom", "a hand on the dimming");
        assert_eq!(p.look().dim, 30, "Cinema's 25 + 5");
        assert_eq!(pn.key(Key::Back, &mut p), Act::Moved, "Back lets go first");
        assert!(!pn.held);
        pn.key(Key::Right, &mut p);
        assert_eq!(pn.focus(), Tint);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Moved, "OK takes the tint");
        assert_eq!(p.choice("tint"), "none", "and changes nothing");
        assert_eq!(pn.key(Key::Right, &mut p), Act::Look);
        assert_eq!(p.choice("tint"), "warm", "none -> warm");
        pn.key(Key::Left, &mut p);
        assert_eq!(pn.key(Key::Left, &mut p), Act::Look);
        assert_eq!(p.choice("tint"), "sepia", "round the start");
        assert_eq!(pn.focus(), Tint, "◀ ▶ change the held tint, not the focus");
        assert_eq!(pn.key(Key::Back, &mut p), Act::Moved);
        assert_eq!(pn.key(Key::Left, &mut p), Act::Moved, "let go, ◀ moves");
        assert_eq!(pn.focus(), Dim);
        pn.key(Key::Right, &mut p);
        pn.key(Key::Down, &mut p);
        assert_eq!(pn.focus(), Eco);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Moved, "OK takes Eco");
        assert_eq!(pn.key(Key::Left, &mut p), Act::None, "at Off already");
        assert_eq!(pn.key(Key::Right, &mut p), Act::Eco);
        assert_eq!(p.choice("eco"), "min");
        pn.key(Key::Right, &mut p);
        assert_eq!(pn.key(Key::Right, &mut p), Act::Eco);
        assert_eq!(p.choice("eco"), "max");
        assert_eq!(pn.key(Key::Right, &mut p), Act::None, "Max is the end");
        p.set("eco", "auto".into());
        assert_eq!(pn.key(Key::Right, &mut p), Act::Eco);
        assert_eq!(p.choice("eco"), "min", "Auto counts as Off");
        assert_eq!(pn.key(Key::Down, &mut p), Act::Moved, "Down lets go and moves");
        assert_eq!(pn.focus(), Autostart);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Autostart);
        assert!(!p.on("autostart"), "the app switches it when root has done it");
        pn.key(Key::Left, &mut p);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Schedule);
        assert!(p.on("schedule"));
        pn.key(Key::Down, &mut p);
        pn.key(Key::Ok, &mut p);
        assert_eq!(pn.key(Key::Left, &mut p), Act::Schedule);
        assert_eq!(p.num("from"), 21 * 60 - 15);
        p.set("to", 0.into());
        pn.key(Key::Back, &mut p);
        pn.key(Key::Right, &mut p);
        pn.key(Key::Ok, &mut p);
        pn.key(Key::Left, &mut p);
        assert_eq!(p.num("to"), 24 * 60 - 15, "round the clock");
    }

    #[test]
    fn settings_power_and_quit() {
        let (mut pn, mut p) = panel();
        pn.key(Key::Up, &mut p);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Settings);
        pn.key(Key::Right, &mut p);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Power);
        assert!(!p.on("on"));
        pn.key(Key::Right, &mut p);
        assert_eq!(pn.key(Key::Ok, &mut p), Act::Quit);
    }

    #[test]
    fn pointer_and_wheel() {
        let (mut pn, mut p) = panel();
        let dim = rect(72.0, 300.0, 268.0, TILE_H);
        let tint = rect(356.0, 300.0, 268.0, TILE_H);
        pn.targets = vec![(Preset, rect(72.0, 150.0, 552.0, PILL_H)), (Dim, dim), (Tint, tint)];
        pn.area = rect(X0, Y0, W, 800.0);
        assert_eq!(pn.pointer(100.0, 320.0, false, &mut p), Act::Moved);
        assert_eq!(pn.focus(), Dim);
        assert_eq!(pn.pointer(100.0, 320.0, false, &mut p), Act::None, "still there");
        // A click at the bar's middle: 45 of 0..90.
        assert_eq!(pn.pointer(dim.x + dim.w / 2.0, 400.0, true, &mut p), Act::Look);
        assert_eq!(p.look().dim, 45);
        assert_eq!(pn.wheel(100.0, 320.0, 1, &mut p), Act::Look);
        assert_eq!(p.look().dim, 50);
        assert_eq!(pn.wheel(100.0, 160.0, -1, &mut p), Act::Look, "the wheel over the preset");
        assert_eq!(p.choice("preset"), "cool", "the one before Custom");
        assert_eq!(pn.pointer(400.0, 320.0, true, &mut p), Act::Moved, "a click takes the tint");
        assert!(pn.held && pn.focus() == Tint);
        assert_eq!(pn.wheel(400.0, 320.0, 1, &mut p), Act::Look);
        assert_eq!(p.choice("tint"), "cyan", "Cool's blue, then cyan");
        assert_eq!(pn.pointer(600.0, 700.0, true, &mut p), Act::None, "inside the panel, on nothing");
        assert_eq!(pn.pointer(1200.0, 700.0, true, &mut p), Act::Close, "beside the panel");
    }

    #[test]
    fn entrances() {
        for e in prefs::EFFECTS {
            let (tf, alpha) = entrance(e, ENTER_MS, 800.0);
            assert_eq!((tf[0], tf[1], tf[2], alpha), (0.0, 0.0, 1.0, 1.0), "{e}: in place at the end");
        }
        let at = |e| entrance(e, 0.0, 800.0);
        assert_eq!(at("edge"), ([-(W + X0), 0.0, 1.0, 0.0, 0.0], 0.0), "behind the left edge");
        assert!(at("opposite").0[0] >= LAYOUT_W - X0, "behind the right edge");
        assert_eq!(at("top").0[1], -(800.0 + Y0));
        assert!(Y0 + at("bottom").0[1] >= LAYOUT_H, "under the bottom");
        assert_eq!(at("fade"), (NO_TF, 0.0));
        assert_eq!(at("pop").0, [0.0, 0.0, 0.85, X0, Y0 + 400.0]);
        assert_eq!(at("none"), (NO_TF, 1.0), "at once");
    }

    #[test]
    fn dots_fit() {
        assert_eq!(dot_step(512.0, 10), 16.0);
        let step = dot_step(228.0, shade::TINTS.len());
        assert!(step < 16.0 && 15.0 * step + 10.0 <= 228.0, "{step}");
        assert_eq!(dot_step(100.0, 1), 16.0);
    }
}
