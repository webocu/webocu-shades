//! The Settings window behind the panel's ⚙, built as webocu-dock's (its menu.rs): a rail of sections
//! and the rows of the open one. The rows are option keys (prefs::OPTS holds their kinds, labels and
//! hints); the window changes the settings itself and tells the caller what to do next.
//!
//! The remote: on the rail ▲ ▼ pick a section, ▶ or OK go into it, Back closes the window. In a
//! section ▲ ▼ move, OK switches a toggle, opens a choice's list (OK on a value picks it) or takes a
//! slider (◀ ▶ move it, OK or Back let go), ◀ or Back go back to the rail. The pointer: hovering moves the focus, a click is OK, the wheel scrolls,
//! a click outside the window leaves Settings and the panel.

use crate::apps::{App, ListState};
use crate::ease::{self, Glide};
use crate::prefs::{accent_rgb, opt, Kind, Prefs};
use crate::sdl::FRect;
use crate::strings::{t, tf};
use crate::ui::{rect, BackKey, Ui, NO_TF, W400, W600};
use serde_json::Value;

/// The row that writes appinfo.json instead of a setting.
const WINDOW_TYPE: &str = "appWindowType";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    /// An option, by its key.
    Opt(&'static str),
    /// A heading over rows.
    Group(&'static str),
    /// A level down: General -> Applications.
    Apps,
    /// Applications -> Read the list again.
    Refresh,
    /// General -> Reset settings (asks first).
    Reset,
    /// App `i` of the list, with its switch.
    App(usize),
    /// A line of About, or what stands for the list while there is none, by its index.
    Info(usize),
}

use Row::*;

static COMMON: &[Row] = &[Opt("appLanguage"), Opt("appMode"), Apps, Reset];
static LOOK: &[Row] = &[
    Opt("appDarkMode"),
    Opt("appContrast"),
    Opt("appAccent"),
    Opt("appTransparency"),
    Opt("appEffect"),
    Opt("appAutoHide"),
];
static TWEAKS: &[Row] = &[Opt("appWindowType"), Opt("appCornerDelay"), Opt("appWatchStep")];

/// The rail: id and glyph; titles, short labels and subtitles are `section.<id>[.short|.sub]`.
const SECTIONS: [(&str, &str); 4] = [("common", "common"), ("look", "look"), ("tweaks", "tweaks"), ("about", "about")];

/// What the window needs from the rest of the app.
pub struct Ctx<'a> {
    pub prefs: &'a mut Prefs,
    pub version: &'static str,
    /// What appinfo.json says of the window type (Tweaks -> Window type shows it, not a setting).
    pub window_type: &'a str,
    /// General -> Applications.
    pub apps: &'a [App],
    pub apps_state: ListState,
}

/// What the caller does after a key or the pointer.
#[derive(Debug, PartialEq)]
pub enum Out {
    None,
    /// Draw again.
    Moved,
    /// A setting changed: apply them all.
    Changed,
    /// Back from the rail: the window goes, the panel comes back.
    Close,
    /// A click outside the window: the window and the panel go.
    Leave,
    /// Tweaks -> Window type picked: write it into appinfo.json.
    WindowType(&'static str),
    /// The list of apps is wanted: Applications opened (`asked` false), or Read the list again.
    Refresh {
        asked: bool,
    },
    /// General -> Reset settings: ask, then reset.
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MKey {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
}

/// An entry of the list on screen: a row, or a value of the open choice.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Row(Row),
    Choice(&'static str, usize),
}

pub struct Menu {
    pub opened: f32,
    section: usize,
    rail: bool,
    /// In General -> Applications, a level down.
    in_apps: bool,
    focus: usize,
    expanded: Option<&'static str>,
    /// A slider is taken: ◀ ▶ move it.
    held: bool,
    scroll: Glide,
    /// Bring the focused row into view at the next frame.
    reveal: bool,
    content_h: f32,
    bar_at: f32,
    /// Where the pointer can land, as last drawn: a row (its focus index) or a section of the rail.
    targets: Vec<(FRect, Option<usize>, Option<usize>)>,
}

const WIN: FRect = FRect { x: 320.0, y: 160.0, w: 1280.0, h: 760.0 };
const RAIL_W: f32 = 132.0;
const HEAD_H: f32 = 160.0;
const ROWS_TOP: f32 = 321.0;
const ROWS_H: f32 = 524.7;
const PANE_X: f32 = 453.0;
const PANE_W: f32 = 1146.0;
const X0: f32 = 493.0;
const X1: f32 = 1559.0;
const ROW_H: f32 = 96.0;
const LABEL_PX: f32 = 30.0;
const LABEL_LH: f32 = 39.0;

/// About: (heading, text) lines.
fn about_lines(version: &str) -> Vec<(bool, String)> {
    let mut v = vec![
        (false, format!("{}: WebOCU Shades", t("info.app"))),
        (false, format!("{}: {version}", t("info.version"))),
    ];
    for (head, text) in [
        ("", "WebOCU — WebOS Custom UI. A dimming and tint layer over whatever a webOS TV shows, drawn natively (Rust, SDL2)."),
        ("Author", "etix"),
        ("License", "MIT License — free to use, modify and distribute, with attribution"),
        ("Uses", "SDL-webOS 2.30 (zlib), the png, ab_glyph and serde_json crates (MIT/Apache-2.0), Lucide icons (ISC), the TV's LG Smart UI fonts"),
        ("Project", "https://github.com/webocu/webocu-shades"),
        ("Application ID", "webocu.shades"),
    ] {
        if !head.is_empty() {
            v.push((true, head.to_uppercase()));
        }
        v.push((false, text.to_string()));
    }
    v
}

/// The window's background, to bake ahead on a worker; None when it is baked already.
pub fn prebake(ui: &Ui) -> Option<(BackKey, impl FnOnce() -> crate::paint::Rgba + Send)> {
    let (w, h) = (WIN.w as i32, WIN.h as i32);
    (!ui.has_background(w, h)).then(|| ui.background_job(w, h, RAIL_W as i32))
}

impl Menu {
    pub fn new(now: f32) -> Menu {
        Menu {
            opened: now,
            section: 0,
            rail: true,
            in_apps: false,
            focus: 0,
            expanded: None,
            held: false,
            scroll: Glide::new(0.0),
            reveal: false,
            content_h: 0.0,
            bar_at: -1e9,
            targets: Vec::new(),
        }
    }

    /// Opened again: on the rail, the section it showed last.
    pub fn reopen(&mut self, now: f32) {
        let section = self.section;
        *self = Menu::new(now);
        self.section = section;
    }

    fn rows(&self, ctx: &Ctx) -> Vec<Row> {
        if self.in_apps {
            // The list as last read (the cache from the last start while a new one comes), or what
            // stands for it.
            let mut v = vec![Refresh];
            if ctx.apps.is_empty() {
                v.push(Info(0));
            } else {
                v.push(Group("apps.list"));
                v.extend((0..ctx.apps.len()).map(App));
            }
            return v;
        }
        match SECTIONS[self.section].0 {
            "common" => COMMON.to_vec(),
            "look" => LOOK.to_vec(),
            "tweaks" => TWEAKS.to_vec(),
            _ => (0..about_lines(ctx.version).len()).map(Info).collect(),
        }
    }

    fn items(&self, ctx: &Ctx) -> Vec<Item> {
        let mut out = Vec::new();
        for r in self.rows(ctx) {
            out.push(Item::Row(r));
            if let (Opt(key), Some(open)) = (r, self.expanded) {
                if key == open {
                    if let Kind::Choice(values, ..) = opt(key).kind {
                        out.extend((0..values.len()).map(|i| Item::Choice(key, i)));
                    }
                }
            }
        }
        out
    }

    fn focusable(i: &Item) -> bool {
        !matches!(i, Item::Row(Info(_)) | Item::Row(Group(_)))
    }

    /// The focused item (an index into items()), if any.
    fn current(&self, items: &[Item]) -> Option<usize> {
        items.iter().enumerate().filter(|(_, i)| Self::focusable(i)).nth(self.focus).map(|(n, _)| n)
    }

    fn focus_on(&mut self, items: &[Item], n: usize) {
        self.focus = items[..n].iter().filter(|i| Self::focusable(i)).count();
    }

    fn enter_section(&mut self, s: usize) {
        self.section = s;
        self.in_apps = false;
        self.expanded = None;
        self.held = false;
        self.focus = 0;
        self.scroll.set(0.0);
    }

    pub fn key(&mut self, k: MKey, ctx: &mut Ctx, now: f32) -> Out {
        if self.rail {
            return match k {
                MKey::Up | MKey::Down => {
                    let n = SECTIONS.len();
                    self.enter_section((self.section + if k == MKey::Up { n - 1 } else { 1 }) % n);
                    Out::Moved
                }
                MKey::Right | MKey::Ok => {
                    self.rail = false;
                    self.focus = 0;
                    self.reveal = true;
                    Out::Moved
                }
                MKey::Back => Out::Close,
                _ => Out::None,
            };
        }
        let items = self.items(ctx);
        let cur = self.current(&items);
        let count = items.iter().filter(|i| Self::focusable(i)).count();
        // A slider taken with OK.
        if self.held {
            match (cur.map(|n| items[n]), k) {
                (Some(Item::Row(Opt(key))), MKey::Left | MKey::Right) => {
                    if let Kind::Slider(min, max, step, _) = opt(key).kind {
                        let old = ctx.prefs.num(key);
                        let v = (old + if k == MKey::Left { -step } else { step }).clamp(min, max);
                        if v == old {
                            return Out::None;
                        }
                        ctx.prefs.set(key, Value::from(v));
                        return Out::Changed;
                    }
                    self.held = false;
                }
                (_, MKey::Up | MKey::Down) => self.held = false,
                (_, MKey::Ok | MKey::Back) => {
                    self.held = false;
                    return Out::Moved;
                }
                _ => self.held = false,
            }
        }
        match k {
            MKey::Up | MKey::Down => {
                let up = k == MKey::Up;
                if count > 0 && cur.is_some() && ((up && self.focus > 0) || (!up && self.focus + 1 < count)) {
                    self.focus = if up { self.focus - 1 } else { self.focus + 1 };
                    self.reveal = true;
                } else {
                    // Past the ends, or nothing to stand on (About): the page scrolls by 60% of the view.
                    let max = (self.content_h - ROWS_H).max(0.0);
                    let y = (self.scroll.target() + if up { -0.6 } else { 0.6 } * ROWS_H).clamp(0.0, max);
                    self.scroll.go(y, now, 180.0, ease::ease_out);
                    self.bar_at = now;
                }
                Out::Moved
            }
            MKey::Left | MKey::Back => {
                if k == MKey::Back && self.expanded.is_some() {
                    // Back closes the open list first, the focus back on its row.
                    let key = self.expanded.take();
                    let items = self.items(ctx);
                    let at = items.iter().position(|it| matches!(it, Item::Row(Opt(o)) if Some(*o) == key));
                    self.focus_on(&items, at.unwrap_or(0));
                    self.reveal = true;
                    return Out::Moved;
                }
                self.expanded = None;
                if self.in_apps {
                    // Back up to the row that opened the level.
                    self.in_apps = false;
                    let items = self.items(ctx);
                    let at = items.iter().position(|it| matches!(it, Item::Row(Apps)));
                    self.focus_on(&items, at.unwrap_or(0));
                    self.scroll.set(0.0);
                    self.reveal = true;
                } else {
                    self.rail = true;
                }
                Out::Moved
            }
            MKey::Ok => match cur.map(|n| items[n]) {
                Some(Item::Row(Apps)) => {
                    self.in_apps = true;
                    self.expanded = None;
                    self.focus = 0;
                    self.scroll.set(0.0);
                    Out::Refresh { asked: false }
                }
                Some(Item::Row(Refresh)) => Out::Refresh { asked: true },
                Some(Item::Row(Reset)) => Out::Reset,
                Some(Item::Row(App(i))) => {
                    let Some(app) = ctx.apps.get(i) else { return Out::None };
                    let on = !ctx.prefs.app_on(&app.id);
                    ctx.prefs.set_app_on(&app.id, on);
                    Out::Changed
                }
                Some(Item::Row(Opt(key))) => match opt(key).kind {
                    Kind::Toggle(_) => {
                        let on = !ctx.prefs.on(key);
                        ctx.prefs.set(key, Value::Bool(on));
                        Out::Changed
                    }
                    Kind::Choice(..) => {
                        self.expanded = if self.expanded == Some(key) { None } else { Some(key) };
                        self.reveal = true;
                        Out::Moved
                    }
                    Kind::Slider(..) => {
                        self.held = true;
                        Out::Moved
                    }
                },
                Some(Item::Choice(key, i)) => {
                    let Kind::Choice(values, ..) = opt(key).kind else { return Out::None };
                    let before = Self::value_now(key, ctx);
                    if key != WINDOW_TYPE {
                        ctx.prefs.set(key, Value::String(values[i].to_string()));
                    }
                    self.expanded = None;
                    let items = self.items(ctx);
                    let at = items.iter().position(|it| matches!(it, Item::Row(Opt(k)) if *k == key));
                    self.focus_on(&items, at.unwrap_or(0));
                    self.reveal = true;
                    match key {
                        WINDOW_TYPE if before == values[i] => Out::Moved,
                        WINDOW_TYPE => Out::WindowType(values[i]),
                        _ => Out::Changed,
                    }
                }
                _ => Out::None,
            },
            MKey::Right => Out::None,
        }
    }

    /// The pointer over the window: the focus follows it over the rows and the rail; a click is OK
    /// there, and outside the window it leaves.
    pub fn pointer(&mut self, x: f32, y: f32, click: bool, ctx: &mut Ctx, now: f32) -> Out {
        let inside = |r: &FRect| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        if !inside(&WIN) {
            return if click { Out::Leave } else { Out::None };
        }
        let Some(&(_, row, section)) = self.targets.iter().find(|(r, ..)| inside(r)) else { return Out::None };
        let before = (self.rail, self.focus, self.section);
        if let Some(s) = section {
            if s != self.section {
                self.enter_section(s);
            }
            self.held = false;
            self.rail = true;
            return if (self.rail, self.focus, self.section) != before { Out::Moved } else { Out::None };
        }
        if let Some(f) = row {
            if self.held && f != self.focus {
                self.held = false;
            }
            self.rail = false;
            self.focus = f;
            if click {
                return self.key(MKey::Ok, ctx, now);
            }
        }
        if (self.rail, self.focus, self.section) != before {
            Out::Moved
        } else {
            Out::None
        }
    }

    /// The wheel scrolls the page by a quarter of the view.
    pub fn wheel(&mut self, dy: i32, now: f32) {
        let max = (self.content_h - ROWS_H).max(0.0);
        let y = (self.scroll.target() - dy.signum() as f32 * 0.25 * ROWS_H).clamp(0.0, max);
        self.scroll.go(y, now, 180.0, ease::ease_out);
        self.bar_at = now;
    }

    // ------------------------------------------------------------------- texts ---

    /// How a choice's value reads: `<prefix>.<value>`, the value itself, or seconds (`#sec`). A
    /// window type appinfo.json has that the list has not reads as it is.
    fn value_label(key: &str, value: &str) -> String {
        let Kind::Choice(values, _, prefix) = opt(key).kind else { return String::new() };
        match prefix {
            "" => value.to_string(),
            "#sec" if value == "off" => t("unit.off"),
            "#sec" => crate::strings::seconds(value),
            _ if !values.contains(&value) => value.to_string(),
            _ => t(&format!("{prefix}.{value}")),
        }
    }

    /// A choice's value now: what appinfo.json says for the window type, else the setting.
    fn value_now(key: &str, ctx: &Ctx) -> String {
        if key == WINDOW_TYPE {
            ctx.window_type.to_string()
        } else {
            ctx.prefs.choice(key).to_string()
        }
    }

    /// The text at the right of a row: a choice's value; for Applications, how many are on.
    fn status(row: Row, ctx: &Ctx) -> String {
        match row {
            Opt(key) if matches!(opt(key).kind, Kind::Choice(..)) => Self::value_label(key, &Self::value_now(key, ctx)),
            Apps => {
                let n = ctx.apps.iter().filter(|a| ctx.prefs.app_on(&a.id)).count();
                tf("apps.count", &[("n", &n.to_string())])
            }
            _ => String::new(),
        }
    }

    fn label(row: Row, ctx: &Ctx) -> String {
        match row {
            Opt(k) => t(opt(k).label),
            Group(k) => t(k).to_uppercase(),
            Apps => t("apps.title"),
            Refresh => t("apps.refresh"),
            Reset => t("app.reset"),
            App(i) => ctx.apps.get(i).map(|a| a.title.clone()).unwrap_or_default(),
            Info(_) => String::new(),
        }
    }

    fn hint(&self, items: &[Item]) -> String {
        let back = format!("   ·   {}", t("hint.back"));
        if self.rail {
            return t("hint.openSection") + &back;
        }
        let Some(n) = self.current(items) else { return t("hint.scroll") + &back };
        match items[n] {
            Item::Row(Opt(k)) if !opt(k).hint.is_empty() => t(opt(k).hint),
            Item::Row(Apps) => t("apps.hint"),
            Item::Row(Refresh) => t("apps.refresh.hint"),
            Item::Row(Reset) => t("app.reset.hint"),
            Item::Row(App(_)) => t("apps.app.hint"),
            Item::Choice(..) => t("hint.pickOption") + &back,
            _ => t("hint.changeValue") + &back,
        }
    }

    // ------------------------------------------------------------------ drawing ---

    fn height(&self, ui: &Ui, item: Item, ctx: &Ctx, label_w: f32) -> f32 {
        match item {
            Item::Row(Group(_)) => 26.0 + 22.0 * 1.3 + 8.0,
            Item::Row(Info(i)) => {
                let (head, text) = self.info(i, ctx);
                let px = if head { 22.0 } else { 25.0 };
                24.0 + ui.wrap(&text, px, W400, X1 - X0).len() as f32 * px * 1.3 + if head { 14.0 } else { 0.0 }
            }
            Item::Choice(..) => 68.0 + 8.0,
            Item::Row(r) => {
                let lines = ui.wrap(&Self::label(r, ctx), LABEL_PX, W400, label_w).len().max(1) as f32;
                if matches!(r, Opt(k) if matches!(opt(k).kind, Kind::Slider(..))) {
                    22.0 + lines * LABEL_LH + 16.0 + 8.0 + 22.0
                } else {
                    ROW_H.max(lines * LABEL_LH)
                }
            }
        }
    }

    /// A line of About; in Applications, what stands for the list while there is none.
    fn info(&self, i: usize, ctx: &Ctx) -> (bool, String) {
        if self.in_apps {
            let key = match ctx.apps_state {
                ListState::Loading => "apps.loading",
                ListState::Failed => "apps.failed",
                ListState::Ready => "apps.empty",
            };
            return (false, t(key));
        }
        about_lines(ctx.version).get(i).cloned().unwrap_or_default()
    }

    pub fn animating(&self, now: f32) -> bool {
        now < self.opened + 200.0 || self.scroll.moving(now) || (now - self.bar_at) < 3400.0
    }

    pub fn draw(&mut self, ui: &mut Ui, ctx: &Ctx, now: f32) {
        let pal = ui.pal;
        let k = ((now - self.opened) / 160.0).clamp(0.0, 1.0);
        let s = 0.96 + 0.04 * ease::out_quart(((now - self.opened) / 200.0).clamp(0.0, 1.0));
        ui.set_tf([0.0, 0.0, s, WIN.x + WIN.w / 2.0, WIN.y + WIN.h / 2.0]);
        ui.background(WIN, RAIL_W as i32, k);
        // The rail's right edge and the line under the heading.
        ui.fill(rect(WIN.x + RAIL_W, WIN.y + 1.0, 1.0, WIN.h - 2.0), pal.line, k);
        ui.fill(rect(WIN.x + 1.0, WIN.y + HEAD_H, WIN.w - 2.0, 1.0), pal.line, k);
        ui.glyph(
            "app",
            rect(WIN.x + 1.0 + (RAIL_W - 1.0 - 48.0) / 2.0, WIN.y + (HEAD_H - 48.0) / 2.0, 48.0, 48.0),
            pal.accent,
            k,
        );
        self.draw_rail(ui, k);

        // The heading of the pane.
        let id = SECTIONS[self.section].0;
        let (title, sub) = if self.in_apps {
            (t("apps.title"), t("apps.sub"))
        } else {
            (t(&format!("section.{id}")), t(&format!("section.{id}.sub")))
        };
        let w = X1 - X0;
        let line = ui.ellipsize(&title, 42.0, W600, w);
        let b = ui.baseline(42.0, W600, 42.0 * 1.3);
        ui.put(&line, 42.0, W600, X0, WIN.y + 1.0 + 44.0 + b, pal.text, k);
        let line = ui.ellipsize(&sub, 24.0, W400, w);
        let b = ui.baseline(24.0, W400, 24.0 * 1.3);
        ui.put(&line, 24.0, W400, X0, WIN.y + 1.0 + 44.0 + 42.0 * 1.3 + 8.0 + b, pal.mute, k);

        // The rows, scrolled inside their view.
        let items = self.items(ctx);
        let cur = self.current(&items);
        let mut y = 12.0;
        let mut places = Vec::with_capacity(items.len());
        for (n, item) in items.iter().enumerate() {
            let value_w = self.value_width(ui, *item, ctx);
            let h = self.height(ui, *item, ctx, X1 - X0 - value_w);
            places.push((y, h, value_w));
            y += h;
            if matches!(item, Item::Choice(..)) && !matches!(items.get(n + 1), Some(Item::Choice(..))) {
                y += 10.0; // the list's bottom padding is 18: the last value's gap is 8 of it
            }
            if matches!(item, Item::Row(Opt(_))) && matches!(items.get(n + 1), Some(Item::Choice(..))) {
                y += 8.0;
            }
        }
        self.content_h = y + 12.0;
        let max = (self.content_h - ROWS_H).max(0.0);
        if std::mem::take(&mut self.reveal) {
            if let Some(n) = cur {
                // The focused row (with its open list when it fits) into view, 12px clear of the edges.
                let (top, _, _) = places[n];
                let mut bottom = top + places[n].1;
                let mut last = n;
                while matches!(items.get(last + 1), Some(Item::Choice(..))) && self.expanded.is_some() {
                    last += 1;
                }
                if last > n && places[last].0 + places[last].1 - top + 30.0 <= ROWS_H {
                    bottom = places[last].0 + places[last].1 + 18.0;
                }
                let mut s = self.scroll.target();
                if top - 12.0 < s {
                    s = top - 12.0;
                } else if bottom + 12.0 > s + ROWS_H {
                    s = bottom + 12.0 - ROWS_H;
                }
                let s = s.clamp(0.0, max);
                if (s - self.scroll.target()).abs() > 0.5 {
                    self.scroll.go(s, now, 180.0, ease::ease_out);
                    self.bar_at = now;
                }
            }
        }
        let scroll = self.scroll.at(now, ease::ease_out).min(max);
        ui.clip(Some(rect(PANE_X, ROWS_TOP, PANE_W, ROWS_H)));
        self.targets.retain(|t| t.2.is_some());
        let mut focus = 0;
        for (n, item) in items.iter().enumerate() {
            let (top, h, value_w) = places[n];
            let ry = ROWS_TOP + top - scroll;
            if Self::focusable(item) {
                let y0 = ry.max(ROWS_TOP);
                let y1 = (ry + h).min(ROWS_TOP + ROWS_H);
                if y1 > y0 {
                    self.targets.push((rect(PANE_X, y0, PANE_W, y1 - y0), Some(focus), None));
                }
                focus += 1;
            }
            if ry + h < ROWS_TOP || ry > ROWS_TOP + ROWS_H {
                continue;
            }
            self.draw_item(ui, ctx, *item, rect(PANE_X, ry, PANE_W, h), value_w, cur == Some(n) && !self.rail, k);
        }
        ui.clip(None);
        // The scroll bar: there only while it moves, then gone after 3 s.
        let bar = if now - self.bar_at < 3000.0 { 1.0 } else { 1.0 - ((now - self.bar_at - 3000.0) / 400.0).min(1.0) };
        if max > 0.0 && bar > 0.0 {
            let track = rect(PANE_X + PANE_W - 12.0, ROWS_TOP + 6.0, 6.0, ROWS_H - 12.0);
            ui.rrect(track, 3.0, 0.0, pal.track, k * bar);
            let share = (ROWS_H / self.content_h).max(0.1);
            let th = track.h * share;
            let ty = track.y + scroll / max * (track.h - th);
            ui.rrect(rect(track.x, ty, 6.0, th), 3.0, 0.0, pal.mute, k * bar);
        }
        // The hint line.
        let hint = ui.ellipsize(&self.hint(&items), 21.0, W400, w);
        let b = ui.baseline(21.0, W400, 21.0 * 1.3);
        ui.put(&hint, 21.0, W400, X0, ROWS_TOP + ROWS_H + 18.0 + b, pal.mute, k);
        ui.set_tf(NO_TF);
    }

    fn draw_rail(&mut self, ui: &mut Ui, k: f32) {
        self.targets.clear();
        let pal = ui.pal;
        let x = WIN.x + 1.0;
        let w = RAIL_W - 1.0;
        for (i, (id, icon)) in SECTIONS.iter().enumerate() {
            // About stands at the bottom of the rail, under a line.
            let y =
                if *id == "about" { WIN.y + WIN.h - 1.0 - 28.0 - 116.0 } else { ROWS_TOP + 18.0 + i as f32 * 116.0 };
            if *id == "about" {
                ui.fill(rect(x, y, w, 1.0), pal.line, k);
            }
            self.targets.push((rect(x, y, w, 116.0), None, Some(i)));
            let active = i == self.section;
            let focused = active && self.rail;
            let colour = if focused {
                pal.hot
            } else if active {
                pal.text
            } else {
                pal.mute
            };
            if focused {
                ui.fill(rect(x, y, w, 116.0), pal.hover, k);
            }
            if active {
                ui.rrect(rect(x, y + 22.0, 5.0, 72.0), 2.5, 0.0, pal.accent, k);
            }
            let top = y + (116.0 - (40.0 + 6.0 + 17.0 * 1.3)) / 2.0;
            ui.glyph(icon, rect(x + (w - 40.0) / 2.0, top, 40.0, 40.0), colour, k);
            let label = ui.ellipsize(&t(&format!("section.{id}.short")), 17.0, W400, w - 28.0);
            let lw = ui.measure(&label, 17.0, W400);
            let b = ui.baseline(17.0, W400, 17.0 * 1.3);
            ui.put(&label, 17.0, W400, x + (w - lw) / 2.0, top + 46.0 + b, colour, k);
            if focused {
                ui.rrect(rect(x + 8.0, y + 6.0, w - 16.0, 116.0 - 12.0), 14.0, 3.0, pal.focus, k);
            }
        }
    }

    /// The width the right side of a row takes (value, switch).
    fn value_width(&self, ui: &Ui, item: Item, ctx: &Ctx) -> f32 {
        match item {
            Item::Row(Opt(key)) => match opt(key).kind {
                Kind::Toggle(_) => 72.0 + 20.0,
                Kind::Slider(..) => 0.0,
                Kind::Choice(..) => {
                    let v = Self::status(Opt(key), ctx);
                    let swatch = if key == "appAccent" { 40.0 } else { 0.0 };
                    (ui.measure(&v, 28.0, W400) + swatch).min(330.0) + 20.0
                }
            },
            Item::Row(r @ Apps) => {
                let s = Self::status(r, ctx);
                ui.measure(&s, 28.0, W400).min(330.0) + 16.0 + ui.measure("›", 28.0, W400) + 20.0
            }
            Item::Row(App(_)) => 72.0 + 20.0,
            _ => 0.0,
        }
    }

    fn switch(ui: &mut Ui, x: f32, cy: f32, on: bool, alpha: f32) {
        let pal = ui.pal;
        ui.rrect(rect(x, cy - 18.0, 72.0, 36.0), 18.0, 0.0, if on { pal.accent } else { pal.track }, alpha);
        ui.rrect(rect(x + 4.0 + if on { 36.0 } else { 0.0 }, cy - 14.0, 28.0, 28.0), 14.0, 0.0, pal.knob, alpha);
    }

    fn draw_item(&self, ui: &mut Ui, ctx: &Ctx, item: Item, r: FRect, value_w: f32, focused: bool, k: f32) {
        let pal = ui.pal;
        match item {
            Item::Row(Group(key)) => {
                let b = ui.baseline(22.0, W400, 22.0 * 1.3);
                ui.put(&t(key).to_uppercase(), 22.0, W400, X0, r.y + 26.0 + b, pal.mute, k);
                return;
            }
            Item::Row(Info(i)) => {
                let (head, text) = self.info(i, ctx);
                let (px, colour, top) =
                    if head { (22.0, pal.mute, r.y + 12.0 + 14.0) } else { (25.0, pal.dim, r.y + 12.0) };
                let b = ui.baseline(px, W400, px * 1.3);
                for (n, line) in ui.wrap(&text, px, W400, X1 - X0).iter().enumerate() {
                    ui.put(line, px, W400, X0, top + n as f32 * px * 1.3 + b, colour, k);
                }
                return;
            }
            Item::Choice(key, i) => {
                let Kind::Choice(values, ..) = opt(key).kind else { return };
                let o = rect(X0, r.y, X1 - X0, 68.0);
                let selected = Self::value_now(key, ctx) == values[i];
                if focused {
                    ui.rrect(o, 12.0, 0.0, pal.hover, k);
                }
                let colour = if focused {
                    pal.hot
                } else if selected {
                    pal.text
                } else {
                    pal.dim
                };
                let mut x = X0 + 24.0;
                if key == "appAccent" {
                    Self::swatch(ui, x, o.y + 34.0, values[i], k);
                    x += 26.0 + 14.0;
                }
                let b = ui.baseline(27.0, W400, 68.0);
                let label = ui.ellipsize(&Self::value_label(key, values[i]), 27.0, W400, X1 - x - 70.0);
                ui.put(&label, 27.0, W400, x, o.y + b, colour, k);
                if selected {
                    let check = if focused && pal.contrast { pal.hot } else { pal.accent };
                    let cw = ui.measure("✓", 26.0, W400);
                    ui.put("✓", 26.0, W400, X1 - 24.0 - cw, o.y + ui.baseline(26.0, W400, 68.0), check, k);
                }
                if focused {
                    ui.rrect(o, 12.0, 3.0, pal.focus, k);
                }
                return;
            }
            Item::Row(_) => {}
        }
        let Item::Row(row) = item else { return };
        let held = focused && self.held;
        if focused {
            ui.fill(r, pal.hover_soft, k);
        }
        let text_colour = if focused && pal.contrast { pal.hot } else { pal.text };
        let lines = ui.wrap(&Self::label(row, ctx), LABEL_PX, W400, X1 - X0 - value_w);
        let block = lines.len().max(1) as f32 * LABEL_LH;
        let slider = matches!(row, Opt(key) if matches!(opt(key).kind, Kind::Slider(..)));
        let top = if slider { r.y + 22.0 } else { r.y + (r.h - block) / 2.0 };
        let b = ui.baseline(LABEL_PX, W400, LABEL_LH);
        for (n, line) in lines.iter().enumerate() {
            ui.put(line, LABEL_PX, W400, X0, top + n as f32 * LABEL_LH + b, text_colour, k);
        }
        let cy = r.y + r.h / 2.0;
        let value_colour = if focused { text_colour } else { pal.dim };
        let vb = ui.baseline(28.0, W400, 28.0 * 1.3);
        let kind = match row {
            Opt(key) => Some((key, &opt(key).kind)),
            _ => None,
        };
        match row {
            Apps => {
                let chevron = ui.measure("›", 28.0, W400);
                let y = cy - 28.0 * 1.3 / 2.0 + vb;
                ui.put("›", 28.0, W400, X1 - chevron, y, if focused { pal.text } else { pal.mute }, k);
                let s = ui.ellipsize(&Self::status(row, ctx), 28.0, W400, 330.0);
                let w = ui.measure(&s, 28.0, W400);
                ui.put(&s, 28.0, W400, X1 - chevron - 16.0 - w, y, value_colour, k);
            }
            App(i) => {
                let on = ctx.apps.get(i).is_some_and(|a| ctx.prefs.app_on(&a.id));
                Self::switch(ui, X1 - 72.0, cy, on, k);
            }
            _ => {}
        }
        let Some((key, kind)) = kind else {
            if focused {
                ui.rrect(rect(PANE_X + 24.0, r.y + 6.0, PANE_W - 48.0, r.h - 12.0), 14.0, 3.0, pal.focus, k);
            }
            return;
        };
        match *kind {
            Kind::Toggle(_) => Self::switch(ui, X1 - 72.0, cy, ctx.prefs.on(key), k),
            Kind::Choice(..) => {
                let s = ui.ellipsize(&Self::status(row, ctx), 28.0, W400, 330.0);
                let w = ui.measure(&s, 28.0, W400);
                ui.put(&s, 28.0, W400, X1 - w, cy - 28.0 * 1.3 / 2.0 + vb, value_colour, k);
                if key == "appAccent" {
                    Self::swatch(ui, X1 - w - 14.0 - 26.0, cy, ctx.prefs.choice(key), k);
                }
            }
            Kind::Slider(min, max, _, _) => {
                let ratio = (ctx.prefs.num(key) - min) as f32 / (max - min) as f32;
                let track = rect(X0, top + block + 16.0, X1 - X0, 8.0);
                ui.rrect(track, 4.0, 0.0, if held { pal.track_hot } else { pal.track }, k);
                ui.rrect(rect(track.x, track.y, track.w * ratio, 8.0), 4.0, 0.0, pal.accent, k);
                let d = if held { 32.5 } else { 26.0 };
                let kx = track.x + track.w * ratio;
                ui.rrect(rect(kx - d / 2.0, track.y + 4.0 - d / 2.0, d, d), d / 2.0, 0.0, pal.knob, k);
            }
        }
        if focused {
            let ring = if held { pal.accent } else { pal.focus };
            ui.rrect(rect(PANE_X + 24.0, r.y + 6.0, PANE_W - 48.0, r.h - 12.0), 14.0, 3.0, ring, k);
        }
    }

    fn swatch(ui: &mut Ui, x: f32, cy: f32, accent: &str, k: f32) {
        let r = rect(x, cy - 13.0, 26.0, 26.0);
        ui.rrect(r, 13.0, 0.0, accent_rgb(accent), k);
        let line = ui.pal.line;
        ui.rrect(r, 13.0, 1.0, line, k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::{ACCENT_NAMES, LANGUAGES};

    fn ctx(prefs: &mut Prefs) -> Ctx<'_> {
        Ctx { prefs, version: "0", window_type: "overlay", apps: &[], apps_state: ListState::Loading }
    }

    #[test]
    fn reset_asks() {
        let mut p = Prefs::load(None);
        let mut c = ctx(&mut p);
        let mut m = Menu::new(0.0);
        m.key(MKey::Right, &mut c, 0.0);
        for _ in 0..3 {
            m.key(MKey::Down, &mut c, 0.0);
        }
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Reset, "the last row of General");
        assert!(!c.prefs.dirty, "nothing yet: the dialog asks first");
    }

    #[test]
    fn app_mode_and_the_list() {
        let mut p = Prefs::load(None);
        let list = vec![
            App { id: "com.webos.app.livetv".into(), title: "Live TV".into() },
            App { id: "netflix".into(), title: "Netflix".into() },
        ];
        let mut c = ctx(&mut p);
        let mut m = Menu::new(0.0);
        m.key(MKey::Right, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(Menu::status(Opt("appMode"), &c), "Blacklist");
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(Menu::status(Apps, &c), "0 on");
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Refresh { asked: false }, "into Applications");
        assert!(m.in_apps);
        assert_eq!(m.rows(&c), [Refresh, Info(0)], "loading");
        assert_eq!(m.info(0, &c).1, "Loading…");
        c.apps = &list;
        c.apps_state = ListState::Ready;
        assert_eq!(m.rows(&c), [Refresh, Group("apps.list"), App(0), App(1)]);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Refresh { asked: true }, "Read the list again");
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Changed, "the heading is skipped: Netflix");
        assert!(c.prefs.app_on("netflix") && !c.prefs.app_on("com.webos.app.livetv"));
        assert_eq!(Menu::status(Apps, &c), "1 on");
        assert_eq!(m.key(MKey::Back, &mut c, 0.0), Out::Moved, "back up a level");
        assert!(!m.in_apps && !m.rail);
        assert_eq!(m.focus, 2, "on Applications");
        assert_eq!(m.key(MKey::Left, &mut c, 0.0), Out::Moved);
        assert!(m.rail);
    }

    #[test]
    fn rail_and_back() {
        let mut p = Prefs::load(None);
        let mut c = ctx(&mut p);
        let mut m = Menu::new(0.0);
        assert_eq!(SECTIONS[m.section].0, "common");
        assert_eq!(m.key(MKey::Down, &mut c, 0.0), Out::Moved);
        assert_eq!(SECTIONS[m.section].0, "look");
        assert_eq!(m.key(MKey::Up, &mut c, 0.0), Out::Moved);
        assert_eq!(m.key(MKey::Up, &mut c, 0.0), Out::Moved, "the rail wraps");
        assert_eq!(SECTIONS[m.section].0, "about");
        assert_eq!(m.key(MKey::Left, &mut c, 0.0), Out::None);
        assert_eq!(m.key(MKey::Back, &mut c, 0.0), Out::Close);
        m.reopen(5.0);
        assert!(m.rail);
        assert_eq!(SECTIONS[m.section].0, "about", "opened again on the last section");
    }

    #[test]
    fn language_list() {
        let mut p = Prefs::load(None);
        let mut c = ctx(&mut p);
        let mut m = Menu::new(0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Moved, "into General");
        assert!(!m.rail);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Moved, "Language opens its list");
        assert_eq!(m.expanded, Some("appLanguage"));
        assert_eq!(m.items(&c).len(), 4 + LANGUAGES.len(), "Language and its list, App mode, Applications, Reset");
        m.key(MKey::Down, &mut c, 0.0); // TV settings
        m.key(MKey::Down, &mut c, 0.0); // English
        m.key(MKey::Down, &mut c, 0.0); // Русский
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Changed);
        assert_eq!(c.prefs.choice("appLanguage"), "ru");
        assert!(m.expanded.is_none());
        assert_eq!(m.focus, 0, "back on the row");
        m.key(MKey::Ok, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Back, &mut c, 0.0), Out::Moved, "Back closes the list first");
        assert!(m.expanded.is_none() && !m.rail && m.focus == 0);
        assert_eq!(m.key(MKey::Back, &mut c, 0.0), Out::Moved);
        assert!(m.rail);
    }

    #[test]
    fn theme_toggles_and_accent() {
        let mut p = Prefs::load(None);
        let mut c = ctx(&mut p);
        let mut m = Menu::new(0.0);
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Right, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Changed, "Dark mode flips");
        assert!(!c.prefs.on("appDarkMode"));
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Changed, "Contrast flips");
        assert!(c.prefs.on("appContrast"));
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Moved, "Accent opens its list");
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Changed);
        assert_eq!(c.prefs.choice("appAccent"), ACCENT_NAMES[0]);
        assert_eq!(m.focus, 2, "back on Accent");
        assert_eq!(m.key(MKey::Left, &mut c, 0.0), Out::Moved);
        assert!(m.rail);
    }

    #[test]
    fn transparency_slider() {
        let mut p = Prefs::load(None);
        let mut c = ctx(&mut p);
        let mut m = Menu::new(0.0);
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Right, &mut c, 0.0);
        for _ in 0..3 {
            m.key(MKey::Down, &mut c, 0.0);
        }
        assert_eq!(m.items(&c)[m.focus], Item::Row(Opt("appTransparency")));
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Moved, "OK takes the slider");
        assert!(m.held);
        assert_eq!(m.key(MKey::Left, &mut c, 0.0), Out::None, "at 0 already");
        assert_eq!(m.key(MKey::Right, &mut c, 0.0), Out::Changed);
        assert_eq!(c.prefs.num("appTransparency"), 5);
        for _ in 0..20 {
            m.key(MKey::Right, &mut c, 0.0);
        }
        assert_eq!(c.prefs.num("appTransparency"), 70, "the end");
        assert!(!m.rail, "◀ ▶ move the slider, not the focus");
        assert_eq!(m.key(MKey::Back, &mut c, 0.0), Out::Moved, "Back lets go first");
        assert!(!m.held && !m.rail);
        m.key(MKey::Ok, &mut c, 0.0);
        assert_eq!(m.key(MKey::Up, &mut c, 0.0), Out::Moved, "Up lets go and moves");
        assert!(!m.held && m.focus == 2);
        assert_eq!(m.key(MKey::Left, &mut c, 0.0), Out::Moved);
        assert!(m.rail);
    }

    #[test]
    fn tweaks() {
        let mut p = Prefs::load(None);
        let mut c = ctx(&mut p);
        let mut m = Menu::new(0.0);
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(SECTIONS[m.section].0, "tweaks");
        m.key(MKey::Right, &mut c, 0.0);
        assert_eq!(Menu::status(Opt("appWindowType"), &c), "Overlay", "what appinfo.json says");
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Moved, "Window type opens its list");
        m.key(MKey::Down, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Moved, "overlay again: nothing to write");
        m.key(MKey::Ok, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::WindowType("popup"));
        assert!(!c.prefs.dirty, "not a setting");
        assert_eq!(m.focus, 0, "back on the row");
        c.window_type = "floating";
        assert_eq!(Menu::status(Opt("appWindowType"), &c), "floating", "an older install's type, as it is");
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(Menu::status(Opt("appCornerDelay"), &c), "0.5 s");
        m.key(MKey::Ok, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Changed);
        assert_eq!(c.prefs.corner_ms(), 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(Menu::status(Opt("appWatchStep"), &c), "1 s");
        m.key(MKey::Ok, &mut c, 0.0);
        m.key(MKey::Down, &mut c, 0.0);
        assert_eq!(m.key(MKey::Ok, &mut c, 0.0), Out::Changed);
        assert_eq!(c.prefs.choice("appWatchStep"), "0.1");
        assert_eq!(Menu::status(Opt("appWatchStep"), &c), "0.1 s");
    }

    #[test]
    fn pointer_outside_leaves() {
        let mut p = Prefs::load(None);
        let mut c = ctx(&mut p);
        let mut m = Menu::new(0.0);
        assert_eq!(m.pointer(100.0, 100.0, false, &mut c, 0.0), Out::None);
        assert_eq!(m.pointer(100.0, 100.0, true, &mut c, 0.0), Out::Leave);
        m.targets =
            vec![(rect(321.0, 339.0, 131.0, 116.0), None, Some(1)), (rect(PANE_X, 340.0, PANE_W, 96.0), Some(0), None)];
        assert_eq!(m.pointer(380.0, 400.0, false, &mut c, 0.0), Out::Moved, "a section");
        assert_eq!(SECTIONS[m.section].0, "look");
        assert_eq!(m.pointer(900.0, 380.0, true, &mut c, 0.0), Out::Changed, "a click on Dark mode");
        assert!(!m.rail && !c.prefs.on("appDarkMode"));
    }

    #[test]
    fn every_choice_reads() {
        // English: the language is global and the tests leave it alone.
        assert_eq!(Menu::value_label("appLanguage", "auto"), "TV settings");
        assert_eq!(Menu::value_label("appLanguage", "uk"), "Українська");
        assert_eq!(Menu::value_label("appAccent", "teal"), "Teal");
        assert_eq!(Menu::value_label("appEffect", "top"), "Slide from the top");
        assert_eq!(Menu::value_label("appWindowType", "system_ui"), "System UI (danger!)");
        assert_eq!(Menu::value_label("appCornerDelay", "0.7"), "0.7 s");
        assert_eq!(Menu::value_label("appWatchStep", "0.1"), "0.1 s");
        for key in
            ["appLanguage", "appAccent", "appEffect", "appAutoHide", "appWindowType", "appCornerDelay", "appWatchStep"]
        {
            let Kind::Choice(values, ..) = opt(key).kind else { panic!("{key}") };
            for v in values {
                let s = Menu::value_label(key, v);
                let raw = s.starts_with(&format!("{key}.")) || s.contains("windowType.") || s.contains("effect.");
                assert!(!raw, "{key} {v}: {s}");
            }
        }
    }
}
