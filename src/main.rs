//! WebOCU Shades: a dimming and tint layer over whatever the TV shows, and a small panel in the
//! top-left corner after LG's Quick Settings to set it. A native webOS app (Rust + SDL2): one
//! full-screen window that the compositor keeps over the other apps, a floating window that takes no
//! focus. While the panel is hidden the window takes input only in a 32 px corner, so the remote and
//! the pointer reach the app below; resting the pointer there (0.5 s, Settings -> Tweaks), a click
//! there, or launching the app again opens the panel. The panel's ⚙ opens the Settings window
//! (language, app mode and the app list; theme, transparency, the panel's entrance; window type,
//! corner delay, Shades check interval), built as webocu-dock's. At start a ring shows in that corner at
//! once and shrinks into it, to say where the panel is.
//!
//!   webocu-shades [params-json]                    on the TV (the app manager passes them)
//!   webocu-shades --sim <fixtures|sample> [--noroot] [--boot] [--prefs file.json]   desktop simulator
//!   webocu-shades --sim ... --shot out.png [KEYS]                                   one frame to a PNG
//!
//! Launch params (and env): boot true (start without the panel: the autostart daemon), probe true
//! (SHADES_PROBE=1), windowType floating|overlay|popup|... (SHADES_WINDOW_TYPE; else appinfo.json's
//! defaultWindowType, which Tweaks -> Window type writes, else overlay), props
//! "needFocus=false;name=value" the shell surface's properties, needFocus set to true while the panel
//! is out (SHADES_PROPS), region corner|none|full while hidden (SHADES_REGION), focus toggle|none
//! (SHADES_FOCUS), reshow close,minimize (SHADES_RESHOW).

// Drawing helpers take a position, a size, a colour and an opacity each: more than clippy's seven.
#![allow(clippy::too_many_arguments)]

#[macro_use]
mod log;
mod apps;
mod clock;
#[cfg(target_arch = "arm")]
mod compat;
mod corner;
mod ease;
mod ident;
mod luna;
mod menu;
mod paint;
mod panel;
mod prefs;
mod schedule;
mod sdl;
mod shade;
mod strings;
mod text;
mod tv;
mod ui;

use apps::{App, ListState};
use corner::Dwell;
use ident::Ident;
use menu::{MKey, Menu, Out};
use panel::{Act, Key, Panel, TvState};
use prefs::{Prefs, HAND_AT, OFF_BY_SCHEDULE, RUNNING};
use schedule::{Schedule, Step};
use serde_json::Value;
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use strings::{t, tf};
use tv::{Fail, Msg, Source};
use ui::{rect, Dialog, Ui, LAYOUT_H, LAYOUT_W};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// How long the first start waits for the TV's language (as the app, then as root); English after.
const LOCALE_BUDGET: Duration = Duration::from_millis(1500);
/// The schedule looks at the clock this often.
const SCHEDULE_MS: f32 = 30_000.0;
/// Eco is written to the TV this long after it stops changing (◀ ▶ held down).
const ECO_MS: f32 = 400.0;
/// The start ring: whole this long, then it shrinks into the corner in INTRO_MS.
const INTRO_HOLD_MS: f32 = 500.0;
const INTRO_MS: f32 = 450.0;
const SAVE_MS: f32 = 500.0;
/// The focus trick (needFocus true, then false) at most this often.
const REFOCUS_MS: f32 = 1000.0;
/// The window is shown again after the compositor closed or minimised it at most this often; closed
/// again sooner, the app ends (the autostart daemon may start it again).
const RESHOW_MS: f32 = 10_000.0;
/// The Settings window's background is baked on a worker this long after the panel opens (after its
/// entrance), so ⚙ opens it at once.
const PREBAKE_MS: f32 = 1500.0;

#[derive(Debug, Default, Clone)]
struct Opts {
    sim: Option<String>,
    noroot: bool,
    shot: Option<(String, Vec<String>)>,
    prefs: Option<String>,
    probe: bool,
    boot: bool,
    window_type: String,
    props: String,
    region: String,
    focus: String,
    reshow: String,
}

fn parse_opts() -> Opts {
    let args: Vec<String> = std::env::args().skip(1).collect();
    parse_args(&args, |k| std::env::var(k).ok())
}

/// The command line and the launch params, then the environment over them, then the defaults.
fn parse_args(args: &[String], env: impl Fn(&str) -> Option<String>) -> Opts {
    let mut o = Opts::default();
    let (mut wt, mut props, mut region, mut focus, mut reshow) = (None, None, None, None, None);
    let mut i = 0;
    while i < args.len() {
        let next = args.get(i + 1).cloned();
        match args[i].as_str() {
            "--sim" => {
                o.sim = Some(next.unwrap_or_else(|| "sample".into()));
                i += 1;
            }
            "--noroot" => o.noroot = true,
            "--boot" => o.boot = true,
            "--probe" => o.probe = true,
            "--prefs" => {
                o.prefs = next;
                i += 1;
            }
            "--shot" => {
                o.shot = Some((next.unwrap_or_else(|| "shot.png".into()), args[(i + 2).min(args.len())..].to_vec()));
                break;
            }
            a if a.trim_start().starts_with('{') => {
                if let Ok(v) = serde_json::from_str::<Value>(a) {
                    let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
                    let b = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
                    o.probe |= b("probe");
                    o.boot |= b("boot");
                    wt = s("windowType").or(wt);
                    props = s("props").or(props);
                    region = s("region").or(region);
                    focus = s("focus").or(focus);
                    reshow = s("reshow").or(reshow);
                }
            }
            _ => {}
        }
        i += 1;
    }
    o.probe |= env("SHADES_PROBE").is_some_and(|v| v == "1");
    let pick = |name: &str, given: Option<String>, def: &str| env(name).or(given).unwrap_or_else(|| def.into());
    // Empty: appinfo.json's defaultWindowType (main).
    o.window_type = env("SHADES_WINDOW_TYPE").or(wt).unwrap_or_default();
    o.props = pick("SHADES_PROPS", props, "needFocus=false");
    o.region = pick("SHADES_REGION", region, "corner");
    o.focus = pick("SHADES_FOCUS", focus, "toggle");
    o.reshow = pick("SHADES_RESHOW", reshow, "close");
    o
}

/// The value of _WEBOS_WINDOW_TYPE for a short name ("card" leaves the compositor's default).
fn window_type_property(t: &str) -> Option<String> {
    match t {
        "" | "card" => None,
        s if s.starts_with("_WEBOS_") => Some(s.to_string()),
        s => Some(format!("_WEBOS_WINDOW_TYPE_{}", s.to_ascii_uppercase())),
    }
}

/// The surface properties `props` ("name=value;name=value") with needFocus set to `focus`.
fn with_focus(props: &str, focus: bool) -> String {
    let rest = props.split(';').map(str::trim).filter(|p| !p.is_empty() && !p.starts_with("needFocus="));
    std::iter::once(format!("needFocus={focus}")).chain(rest.map(str::to_string)).collect::<Vec<_>>().join(";")
}

/// The input region (SDL_WEBOS_INPUT_REGION) while the panel is hidden, for a window `w`×`h`.
fn hidden_region(mode: &str, w: i32, h: i32) -> String {
    match mode {
        "none" => "none".into(),
        "full" => String::new(),
        _ => corner::region(w, h),
    }
}

/// The start ring `t` ms into its time: its offset from the corner, its diameter and its opacity,
/// whole at first (as the corner's wait ends it), then shrinking into the corner; None when it is gone.
fn intro_ring(t: f32) -> Option<(f32, f32, f32)> {
    if t >= INTRO_HOLD_MS + INTRO_MS {
        return None;
    }
    let p = ((t - INTRO_HOLD_MS) / INTRO_MS).clamp(0.0, 1.0);
    let k = 1.0 - p * p * p;
    Some((4.0 * k, 40.0 * k, (1.0 - p * p).max(0.0)))
}

/// What the Settings window needs, out of Main's own fields (so that the menu can be borrowed beside them).
macro_rules! menu_ctx {
    ($m:ident) => {
        menu::Ctx {
            prefs: &mut $m.prefs,
            version: VERSION,
            window_type: &$m.appinfo_type,
            apps: &$m.apps,
            apps_state: $m.apps_state,
        }
    };
}

struct Main {
    win: *mut sdl::Window,
    ren: *mut sdl::Renderer,
    ui: Ui,
    panel: Panel,
    menu: Menu,
    /// The Settings window is out (over the layer, instead of the panel).
    menu_open: bool,
    /// When to bake the Settings window's background ahead.
    prebake_at: Option<f32>,
    dwell: Dwell,
    /// What appinfo.json says of the window type (Tweaks -> Window type).
    appinfo_type: String,
    /// This app's id (left out of the list, and no change when it is in the foreground).
    own_id: String,
    /// General -> Applications: the list (the cache of the last start until it is read again).
    apps: Vec<App>,
    apps_state: ListState,
    /// Where the list is kept between starts (none in the simulator).
    apps_cache: Option<String>,
    /// Read since the start; being read; a toast when it comes (Read the list again).
    apps_read: bool,
    apps_busy: bool,
    apps_toast: bool,
    /// The foreground app as last polled ("" for none), and whether the layer may show over it.
    foreground: Option<String>,
    layer_ok: bool,
    /// The poller asks while this is set (the app mode needs it); it is started once.
    watch: Arc<AtomicBool>,
    watching: bool,
    schedule: Schedule,
    source: Source,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    opts: Opts,
    start: Instant,
    prefs: Prefs,
    lang: &'static str,
    /// The window's size in pixels, for the corner's input region.
    win_size: (i32, i32),
    /// The panel is out.
    open: bool,
    /// The screen is off or the screen saver is up: nothing is painted (a painted window keeps the
    /// backlight on).
    dark: bool,
    /// Where the pointer was last, layout pixels (for the wheel).
    pointer: (f32, f32),
    last_input: f32,
    save_at: Option<f32>,
    schedule_at: f32,
    /// The schedule was on at the last look (its toast is for switching it on).
    schedule_was_on: bool,
    offset: Option<i32>,
    /// When to write Eco to the TV (after ◀ ▶ stop).
    eco_at: Option<f32>,
    /// Eco is being read or written.
    eco_busy: bool,
    /// The TV has told its energy saving since the start.
    eco_known: bool,
    /// When the start ring's time began.
    intro_at: f32,
    autostart_busy: bool,
    /// General -> Reset settings asks here first; it has every key while it is up.
    dialog: Option<Dialog>,
    refocus_at: Option<f32>,
    reshown_at: Option<f32>,
    /// The loop ends; `user_quit`: the user closed the app (✕), so the daemon leaves it closed.
    quit: bool,
    user_quit: bool,
    dirty: bool,
    frames: u64,
}

impl Main {
    fn now(&self) -> f32 {
        self.start.elapsed().as_secs_f32() * 1000.0
    }

    fn apply_language(&mut self) {
        let lang = self.prefs.language(|| luna::tv_locale(LOCALE_BUDGET));
        strings::set_language(lang);
        if lang != self.lang {
            self.lang = lang;
            self.ui.forget_texts();
        }
    }

    /// A setting of the Settings window changed: the language, the theme and the transparency
    /// follow, and it is saved.
    fn apply_prefs(&mut self) {
        self.apply_language();
        self.ui.set_palette(self.prefs.palette());
        self.ui.opacity = self.prefs.opacity();
        self.dwell.set_ms(self.prefs.corner_ms());
        self.update_filter();
        self.schedule_save();
        self.dirty = true;
    }

    /// General -> Applications wants the list: read it once a start, or again when asked.
    fn refresh_apps(&mut self, asked: bool) {
        self.apps_toast |= asked;
        if self.apps_busy || (self.apps_read && !asked) {
            return;
        }
        self.apps_busy = true;
        if self.apps.is_empty() {
            self.apps_state = ListState::Loading;
        }
        let (id, cache) = (self.own_id.clone(), self.apps_cache.clone());
        self.spawn(move |s, tx| s.apps(&id, cache.as_deref(), tx));
    }

    /// The app mode: whether the foreground app is to be watched, and the layer over it.
    fn update_filter(&mut self) {
        let need = apps::filtering(self.prefs.choice("appMode"), self.prefs.any_app_on());
        self.watch.store(need, Ordering::Relaxed);
        if need && !self.watching {
            self.watching = true;
            let watch = self.watch.clone();
            self.spawn(move |s, tx| s.watch_foreground(watch, tx));
        }
        self.update_layer();
    }

    fn update_layer(&mut self) {
        let mode = self.prefs.choice("appMode");
        let ok = if !apps::filtering(mode, self.prefs.any_app_on()) {
            true
        } else {
            let p = &self.prefs;
            apps::layer_allowed(mode, self.foreground.as_deref(), &self.own_id, |id| p.app_on(id))
                .unwrap_or(self.layer_ok)
        };
        if ok != self.layer_ok {
            log!(
                "app mode: layer {} over '{}'",
                if ok { "shown" } else { "hidden" },
                self.foreground.as_deref().unwrap_or("?")
            );
            self.layer_ok = ok;
            self.dirty = true;
        }
    }

    fn schedule_save(&mut self) {
        if self.prefs.dirty && self.save_at.is_none() {
            self.save_at = Some(self.now() + SAVE_MS);
        }
    }

    fn spawn(&self, job: impl FnOnce(&Source, &Sender<Msg>) + Send + 'static) {
        let (source, tx) = (self.source.clone(), self.tx.clone());
        std::thread::spawn(move || job(&source, &tx));
    }

    fn report(&mut self, fail: &Fail) {
        let key = match fail {
            Fail::NeedRoot(why) => {
                log!("no root: {why}");
                "toast.needRoot"
            }
            Fail::Failed(why) => {
                log!("failed: {why}");
                "toast.failed"
            }
        };
        self.ui.toast(&t(key), self.now());
        self.dirty = true;
    }

    fn handle_msg(&mut self, m: Msg) {
        match m {
            Msg::Offset(off) => {
                log!("UTC offset {off} min");
                self.offset = Some(off);
                self.check_schedule();
            }
            Msg::EcoRead(r) => {
                self.eco_busy = false;
                match r {
                    // Not over a level the user is choosing now.
                    Ok(level) if self.eco_at.is_none() => {
                        log!("energy saving {level}");
                        self.prefs.set("eco", level.as_str().into());
                        self.eco_known = true;
                        self.schedule_save();
                    }
                    Ok(_) => {}
                    Err(f) => log!("energy saving: {f:?}"),
                }
                self.dirty = true;
            }
            Msg::EcoWrote(r) => {
                self.eco_busy = false;
                match r {
                    Ok(()) => self.eco_known = true,
                    Err(f) => {
                        self.report(&f);
                        // What the TV keeps, back on the tile.
                        self.eco_known = false;
                        if self.eco_at.is_none() {
                            self.read_eco();
                        }
                    }
                }
                self.dirty = true;
            }
            Msg::Baked(key, img) => self.ui.put_background(key, &img),
            Msg::WindowType(Ok(v)) => {
                log!("appinfo.json: defaultWindowType {v}");
                self.appinfo_type = v;
                self.ui.toast(&t("toast.windowType"), self.now());
                self.dirty = true;
            }
            Msg::WindowType(Err(f)) => self.report(&f),
            Msg::Apps(r) => {
                self.apps_busy = false;
                let toast = std::mem::take(&mut self.apps_toast);
                match r {
                    Ok(list) => {
                        self.apps = list;
                        self.apps_state = ListState::Ready;
                        self.apps_read = true;
                        if toast {
                            self.ui.toast(&t("apps.refreshed"), self.now());
                        }
                    }
                    Err(f) => {
                        self.apps_state = if self.apps.is_empty() { ListState::Failed } else { ListState::Ready };
                        if toast {
                            self.report(&f);
                        } else {
                            log!("apps: {f:?}");
                        }
                    }
                }
                self.dirty = true;
            }
            Msg::Foreground(id) => {
                self.foreground = Some(id);
                self.update_layer();
            }
            Msg::Autostart { asked, result } => {
                self.autostart_busy = false;
                match result {
                    Ok(on) => {
                        log!("autostart {}", if on { "on" } else { "off" });
                        self.prefs.set("autostart", on.into());
                        self.schedule_save();
                        if asked {
                            let key = if on { "toast.autostartOn" } else { "toast.autostartOff" };
                            self.ui.toast(&t(key), self.now());
                        }
                    }
                    Err(f) if asked => self.report(&f),
                    Err(f) => log!("autostart status: {f:?}"),
                }
                self.dirty = true;
            }
        }
    }

    fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            self.handle_msg(m);
        }
    }

    // ---------------------------------------------------------------- the layer ---

    /// The layer went on or off or changed its look: drawn again and saved.
    fn layer_changed(&mut self) {
        self.dirty = true;
        self.schedule_save();
    }

    /// The TV's energy saving asked for, unless a read or a write is on its way.
    fn read_eco(&mut self) {
        if !self.eco_busy {
            self.eco_busy = true;
            self.spawn(|s, tx| s.read_eco(tx));
        }
    }

    /// The level on the Eco tile written to the TV; while the TV answers an earlier request it waits.
    fn write_eco(&mut self) {
        if self.eco_busy {
            return;
        }
        self.eco_at = None;
        let level = self.prefs.choice("eco");
        log!("energy saving -> {level}");
        self.eco_busy = true;
        self.spawn(move |s, tx| s.write_eco(level, tx));
    }

    fn check_schedule(&mut self) {
        self.schedule_at = self.now() + SCHEDULE_MS;
        let p = &self.prefs;
        let (enabled, from, to) = (p.on("schedule"), p.num("from") as u32, p.num("to") as u32);
        let first = self.schedule.first();
        let Some(inside) = self.schedule.check(enabled, clock::now(self.offset), from, to) else { return };
        // Started again before the next boundary after a hand: the layer stays as the hand set it.
        if let Some(at) = self.prefs.map_i64(HAND_AT).filter(|_| first) {
            let offset = self.offset.unwrap_or_else(clock::libc_offset);
            if !schedule::crossed(at, clock::utc_now(), offset, from, to) {
                log!("schedule: left as set by hand at {}", clock::hhmm(clock::minute_of_day(at, offset) as i64));
                return;
            }
        }
        let by_schedule = self.prefs.map_bool(OFF_BY_SCHEDULE);
        match schedule::step(inside, first, self.prefs.on("on"), by_schedule) {
            Step::Keep => {}
            Step::TurnOn => {
                log!("schedule: layer on");
                self.prefs.set("on", true.into());
                self.prefs.remove(OFF_BY_SCHEDULE);
                self.prefs.remove(HAND_AT);
                self.layer_changed();
            }
            Step::TurnOff => {
                log!("schedule: layer off");
                self.prefs.set("on", false.into());
                self.prefs.set(OFF_BY_SCHEDULE, true.into());
                self.prefs.remove(HAND_AT);
                self.layer_changed();
            }
            Step::Remind => {
                log!("schedule: Start, the layer was switched off by hand");
                let time = clock::hhmm(self.prefs.num("from"));
                self.ui.toast(&tf("toast.scheduleOff", &[("time", &time)]), self.now());
                self.dirty = true;
            }
        }
    }

    /// The TV's power state (the patch's POWR event): nothing is painted while the screen is dark.
    fn power(&mut self, state: i32) {
        let dark = matches!(state, sdl::POWER_SCREEN_OFF | sdl::POWER_SCREEN_SAVER);
        log!("power state {state}");
        if dark != self.dark {
            self.dark = dark;
            if dark {
                self.close_panel("screen off");
                self.ui.toast = None;
            }
            self.dirty = true;
        }
    }

    // ---------------------------------------------------------------- the panel ---

    /// The focus policy and the input region for the panel out or hidden.
    fn set_surface(&mut self, open: bool) {
        let props = with_focus(&self.opts.props, open);
        let region =
            if open { String::new() } else { hidden_region(&self.opts.region, self.win_size.0, self.win_size.1) };
        log!("surface: {props}, input region '{region}'");
        sdl::set_hint("SDL_WEBOS_SURFACE_PROPS", &props);
        sdl::set_hint("SDL_WEBOS_INPUT_REGION", &region);
    }

    fn open_panel(&mut self, why: &str) {
        let now = self.now();
        self.last_input = now;
        self.dwell.cancel();
        if self.open {
            return;
        }
        log!("panel open ({why})");
        self.open = true;
        self.panel.open(now);
        self.prebake_at = Some(now + PREBAKE_MS);
        // Eco as the TV has it now (its own menu may have changed it).
        if self.eco_at.is_none() {
            self.read_eco();
        }
        self.set_surface(true);
        self.dirty = true;
    }

    fn close_panel(&mut self, why: &str) {
        if !self.open {
            return;
        }
        log!("panel closed ({why})");
        self.open = false;
        self.menu_open = false;
        self.dialog = None;
        self.prebake_at = None;
        self.panel.held = false;
        self.dwell.disarm();
        self.set_surface(false);
        if self.prefs.dirty {
            self.prefs.save();
            self.save_at = None;
        }
        self.dirty = true;
    }

    /// The app manager launched us again (the launcher, a key bound to the app, make tv-launch).
    fn relaunch(&mut self) {
        log!("relaunch");
        unsafe { sdl::SDL_RaiseWindow(self.win) };
        self.open_panel("relaunch");
    }

    /// The window has the focus, or a key, while the panel is hidden: some compositors give a new
    /// window the remote though it asked for no focus, and setting needFocus again hands it back.
    fn refocus(&mut self, why: &str) {
        let now = self.now();
        if self.open || self.opts.focus != "toggle" || self.refocus_at.is_some_and(|t| now - t < REFOCUS_MS) {
            return;
        }
        self.refocus_at = Some(now);
        log!("refocus ({why}): needFocus true, then false");
        sdl::set_hint("SDL_WEBOS_SURFACE_PROPS", &with_focus(&self.opts.props, true));
        sdl::set_hint("SDL_WEBOS_SURFACE_PROPS", &with_focus(&self.opts.props, false));
    }

    /// The compositor closed or minimised the window: show it again (its shell surface made anew, as
    /// the patched Wayland_ShowWindow does), when `reshow` asks for it.
    fn reshow(&mut self, why: &str) {
        let wanted = self.opts.reshow.split(',').any(|w| w.trim() == why);
        let now = self.now();
        if !wanted {
            if why == "close" {
                log!("closed by the compositor");
                self.quit = true;
            }
            return;
        }
        if self.reshown_at.is_some_and(|t| now - t < RESHOW_MS) {
            log!("{why} again within {RESHOW_MS} ms");
            if why == "close" {
                self.quit = true;
            }
            return;
        }
        self.reshown_at = Some(now);
        log!("{why}: showing the window again");
        unsafe {
            sdl::SDL_HideWindow(self.win);
            sdl::SDL_ShowWindow(self.win);
        }
        self.dirty = true;
    }

    /// The Settings window's background baked on a worker, unless it is baked already.
    fn prebake(&mut self) {
        self.prebake_at = None;
        if let Some((key, job)) = menu::prebake(&self.ui) {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Baked(key, job()));
                sdl::wake();
            });
        }
    }

    /// ⚙: the Settings window instead of the panel, on the rail, the section it showed last.
    fn open_menu(&mut self) {
        log!("settings");
        self.menu.reopen(self.now());
        self.menu_open = true;
        self.panel.held = false;
        self.dirty = true;
    }

    /// What the Settings window asks for after a key or the pointer.
    fn menu_out(&mut self, out: Out) {
        match out {
            Out::None => {}
            Out::Moved => self.dirty = true,
            Out::Changed => self.apply_prefs(),
            Out::Close => {
                log!("settings closed");
                self.menu_open = false;
                // The panel's own wait starts again from here.
                self.last_input = self.now();
                self.panel.open_on(self.now(), panel::Item::Settings);
                self.dirty = true;
            }
            Out::Leave => self.close_panel("a click beside Settings"),
            Out::Refresh { asked } => {
                self.refresh_apps(asked);
                self.dirty = true;
            }
            Out::Reset => {
                self.ui.dialog_btns = None;
                self.dialog = Some(Dialog {
                    text: t("app.confirmReset"),
                    confirm: t("dialog.confirm"),
                    on_confirm: false,
                    opened: self.now(),
                });
                self.dirty = true;
            }
            Out::WindowType(v) => {
                log!("window type {v}");
                self.spawn(move |s, tx| s.window_type(v, tx));
                self.dirty = true;
            }
        }
    }

    fn act(&mut self, act: Act) {
        match act {
            Act::None => {}
            Act::Settings => self.open_menu(),
            Act::Moved => self.dirty = true,
            Act::Look => {
                // A new look is for seeing: the layer comes on.
                self.prefs.set("on", true.into());
                self.prefs.remove(OFF_BY_SCHEDULE);
                self.prefs.set(HAND_AT, clock::utc_now().into());
                self.layer_changed();
            }
            Act::Power => {
                // A hand on ⏻: the schedule no longer turns the layer back on by itself, and leaves it
                // so until its next boundary.
                self.prefs.remove(OFF_BY_SCHEDULE);
                self.prefs.set(HAND_AT, clock::utc_now().into());
                self.layer_changed();
            }
            Act::Eco => {
                self.eco_at = Some(self.now() + ECO_MS);
                self.schedule_save();
                self.dirty = true;
            }
            Act::Schedule => {
                let on = self.prefs.on("schedule");
                if on && !self.schedule_was_on {
                    let (from, to) = (clock::hhmm(self.prefs.num("from")), clock::hhmm(self.prefs.num("to")));
                    self.ui.toast(&tf("toast.scheduleOn", &[("from", &from), ("to", &to)]), self.now());
                }
                self.schedule_was_on = on;
                // Switched on (or off): the schedule sets the layer now, whatever a hand did before.
                self.prefs.remove(HAND_AT);
                self.schedule.reset();
                self.check_schedule();
                self.dirty = true;
                self.schedule_save();
            }
            Act::Autostart => {
                if !self.autostart_busy {
                    let arg = if self.prefs.on("autostart") { "off" } else { "on" };
                    log!("autostart {arg} asked");
                    self.autostart_busy = true;
                    self.spawn(move |s, tx| s.autostart(arg, true, tx));
                    self.dirty = true;
                }
            }
            Act::Close => self.close_panel("back"),
            Act::Quit => {
                log!("quit (the user)");
                self.quit = true;
                self.user_quit = true;
            }
        }
    }

    // ------------------------------------------------------------------- input ---

    fn key(&mut self, sym: i32, scancode: i32, repeat: bool) {
        let sim = self.source.is_sim();
        if sim && !repeat && sym == sdl::K_R {
            return self.relaunch();
        }
        if sim && !repeat && sym == sdl::K_P {
            return self.power(if self.dark { sdl::POWER_ACTIVE } else { sdl::POWER_SCREEN_OFF });
        }
        if !self.open {
            // The window has the remote though the panel is hidden: the user is at the app below.
            log!("key {sym}/{scancode} while hidden");
            self.dwell.cancel();
            self.refocus("key");
            return;
        }
        self.last_input = self.now();
        let k = match sym {
            sdl::K_UP => Key::Up,
            sdl::K_DOWN => Key::Down,
            sdl::K_LEFT => Key::Left,
            sdl::K_RIGHT => Key::Right,
            sdl::K_RETURN | sdl::K_KP_ENTER => Key::Ok,
            sdl::K_AC_BACK | sdl::K_ESCAPE | sdl::K_BACKSPACE => Key::Back,
            _ if scancode == sdl::SCANCODE_WEBOS_BACK => Key::Back,
            _ => return,
        };
        if repeat && matches!(k, Key::Ok | Key::Back) {
            return;
        }
        if self.dialog.is_some() {
            return self.dialog_key(k);
        }
        if self.menu_open {
            let mk = match k {
                Key::Up => MKey::Up,
                Key::Down => MKey::Down,
                Key::Left => MKey::Left,
                Key::Right => MKey::Right,
                Key::Ok => MKey::Ok,
                Key::Back => MKey::Back,
            };
            let now = self.now();
            let out = self.menu.key(mk, &mut menu_ctx!(self), now);
            return self.menu_out(out);
        }
        let act = self.panel.key(k, &mut self.prefs);
        self.act(act);
    }

    /// The dialog's keys: ◀ Cancel, ▶ Confirm, OK takes the one in focus, Back cancels.
    fn dialog_key(&mut self, k: Key) {
        let Some(d) = &mut self.dialog else { return };
        match k {
            Key::Left => d.on_confirm = false,
            Key::Right => d.on_confirm = true,
            Key::Ok => {
                let yes = d.on_confirm;
                self.dialog = None;
                if yes {
                    self.reset();
                }
            }
            Key::Back => self.dialog = None,
            _ => {}
        }
        self.dirty = true;
    }

    /// General -> Reset settings, confirmed: the defaults, applied at once.
    fn reset(&mut self) {
        log!("settings reset");
        self.prefs.reset();
        self.apply_prefs();
        self.layer_changed();
        self.ui.toast(&t("toast.reset"), self.now());
    }

    fn pointer_moved(&mut self, x: i32, y: i32) {
        let (x, y) = (x as f32, y as f32);
        self.pointer = (x, y);
        let now = self.now();
        if let Some(d) = &mut self.dialog {
            self.last_input = now;
            if let Some(yes) = self.ui.dialog_hit(x, y) {
                if d.on_confirm != yes {
                    d.on_confirm = yes;
                    self.dirty = true;
                }
            }
        } else if self.menu_open {
            self.last_input = now;
            let out = self.menu.pointer(x, y, false, &mut menu_ctx!(self), now);
            self.menu_out(out);
        } else if self.open {
            self.last_input = now;
            let act = self.panel.pointer(x, y, false, &mut self.prefs);
            self.act(act);
        } else {
            let resting = self.dwell.progress(now).is_some();
            self.dwell.motion(x, y, now);
            if resting != self.dwell.progress(now).is_some() {
                self.dirty = true;
            }
        }
    }

    fn click(&mut self, x: i32, y: i32) {
        let (x, y) = (x as f32, y as f32);
        self.pointer = (x, y);
        if self.dialog.is_some() {
            self.last_input = self.now();
            // A click on a button takes it; beside them it cancels.
            let yes = self.ui.dialog_hit(x, y);
            self.dialog = None;
            if yes == Some(true) {
                self.reset();
            }
            self.dirty = true;
        } else if self.menu_open {
            let now = self.now();
            self.last_input = now;
            let out = self.menu.pointer(x, y, true, &mut menu_ctx!(self), now);
            self.menu_out(out);
        } else if self.open {
            self.last_input = self.now();
            let act = self.panel.pointer(x, y, true, &mut self.prefs);
            self.act(act);
        } else if corner::inside(x, y) {
            self.open_panel("corner click");
        } else {
            log!("click at {x},{y} while hidden");
        }
    }

    fn wheel(&mut self, dy: i32) {
        if self.menu_open && dy != 0 {
            let now = self.now();
            self.last_input = now;
            self.menu.wheel(dy, now);
            self.dirty = true;
        } else if self.open && dy != 0 {
            self.last_input = self.now();
            let act = self.panel.wheel(self.pointer.0, self.pointer.1, dy, &mut self.prefs);
            self.act(act);
        }
    }

    fn window_event(&mut self, w: u8) {
        let name = match w {
            sdl::WINDOWEVENT_SHOWN => "shown",
            sdl::WINDOWEVENT_HIDDEN => "hidden",
            sdl::WINDOWEVENT_EXPOSED => "exposed",
            sdl::WINDOWEVENT_SIZE_CHANGED => "size changed",
            sdl::WINDOWEVENT_MINIMIZED => "minimized",
            sdl::WINDOWEVENT_RESTORED => "restored",
            sdl::WINDOWEVENT_ENTER => "enter",
            sdl::WINDOWEVENT_LEAVE => "leave",
            sdl::WINDOWEVENT_FOCUS_GAINED => "focus gained",
            sdl::WINDOWEVENT_FOCUS_LOST => "focus lost",
            sdl::WINDOWEVENT_CLOSE => "close",
            _ => "",
        };
        if !name.is_empty() && !self.opts.probe {
            log!("window: {name}");
        }
        match w {
            sdl::WINDOWEVENT_ENTER => self.dwell.enter(),
            sdl::WINDOWEVENT_LEAVE => self.dwell.leave(),
            sdl::WINDOWEVENT_FOCUS_GAINED => self.refocus("focus"),
            sdl::WINDOWEVENT_CLOSE => self.reshow("close"),
            sdl::WINDOWEVENT_MINIMIZED => self.reshow("minimize"),
            sdl::WINDOWEVENT_SIZE_CHANGED => {
                let (mut w, mut h) = (0, 0);
                unsafe { sdl::SDL_GetWindowSize(self.win, &mut w, &mut h) };
                if (w, h) != self.win_size && w > 0 && h > 0 {
                    log!("window {w}x{h}");
                    self.win_size = (w, h);
                    if !self.open {
                        self.set_surface(false);
                    }
                }
            }
            _ => {}
        }
        self.dirty = true;
    }

    fn event(&mut self, e: &sdl::Event) {
        if self.opts.probe {
            let (k, w, s, c) = (e.kind(), e.window_event(), e.key_sym(), e.user_code());
            log!("event 0x{k:x} win={w} key={s} code={c:x} x={} y={} at {:.0}", e.mouse_x(), e.mouse_y(), self.now());
        }
        match e.kind() {
            sdl::QUIT => {
                log!("quit (SDL)");
                self.quit = true;
            }
            sdl::KEYDOWN => self.key(e.key_sym(), e.key_scancode(), e.key_repeat()),
            sdl::MOUSEMOTION => self.pointer_moved(e.mouse_x(), e.mouse_y()),
            sdl::MOUSEBUTTONDOWN if e.mouse_button() == 1 => self.click(e.mouse_x(), e.mouse_y()),
            sdl::MOUSEWHEEL => self.wheel(e.wheel_y()),
            sdl::WINDOWEVENT => self.window_event(e.window_event()),
            sdl::APP_DIDENTERBACKGROUND => log!("app: background"),
            sdl::APP_DIDENTERFOREGROUND => log!("app: foreground"),
            sdl::USEREVENT if e.user_code() == sdl::CODE_RELAUNCH => self.relaunch(),
            sdl::USEREVENT if e.user_code() == sdl::CODE_POWER => self.power(e.user_data1()),
            sdl::WAKE => self.drain(),
            _ => {}
        }
    }

    // ----------------------------------------------------------------- drawing ---

    fn draw(&mut self, now: f32) {
        self.ui.tick(now);
        let look = self.prefs.look();
        let shown = self.prefs.on("on") && !self.dark && self.layer_ok;
        let whole = rect(0.0, 0.0, LAYOUT_W, LAYOUT_H);
        // Transparency is the panels': the picture, the layer and the corner's ring stay whole.
        self.ui.opacity = 1.0;
        if self.source.is_sim() {
            // The desktop window is opaque: the picture, then the layer blended over it.
            self.ui.clear([0, 0, 0, 255]);
            if !self.dark {
                self.ui.draw_backdrop();
            }
            if shown {
                self.ui.fill(whole, shade::straight(&look), 1.0);
            }
        } else if self.opts.probe {
            self.ui.clear(if self.dark { [0; 4] } else { [77, 0, 0, 77] });
        } else {
            // The compositor blends the window premultiplied: the layer is the clear colour itself.
            self.ui.clear(if shown { shade::premultiplied(&look) } else { [0; 4] });
        }
        if self.dark {
            return;
        }
        if self.opts.probe {
            self.ui.fill(rect(0.0, 0.0, corner::SIZE, corner::SIZE), [255, 255, 255, 180], 1.0);
        }
        let accent = self.ui.pal.accent;
        if let Some(p) = self.dwell.progress(now).filter(|_| !self.open) {
            // The wait in the corner: a ring that grows until the panel comes.
            let d = 14.0 + 26.0 * p;
            self.ui.rrect(rect(4.0, 4.0, d, d), d / 2.0, 3.0, accent, 0.4 + 0.6 * p);
        } else if let Some((o, d, a)) = intro_ring(now - self.intro_at) {
            if d >= 1.0 {
                self.ui.rrect(rect(o, o, d, d), d / 2.0, 3.0_f32.min(d / 2.0), accent, a);
            }
        }
        self.ui.opacity = self.prefs.opacity();
        if self.menu_open {
            self.menu.draw(&mut self.ui, &menu_ctx!(self), now);
        } else if self.open {
            let tv = TvState { autostart_busy: self.autostart_busy, eco_known: self.eco_known };
            self.panel.draw(&mut self.ui, &self.prefs, now, tv);
        }
        if let Some(d) = &self.dialog {
            self.ui.opacity = 1.0;
            self.ui.draw_dialog(d, now);
        }
        let min_x = if self.open && !self.menu_open { self.panel.right() + 24.0 } else { 0.0 };
        self.ui.draw_toast(now, min_x);
    }

    fn frame(&mut self) {
        let now = self.now();
        self.draw(now);
        unsafe { sdl::SDL_RenderPresent(self.ren) };
        if self.frames == 0 {
            log!("first frame");
        }
        self.frames += 1;
        self.dirty = false;
    }

    fn animating(&self, now: f32) -> bool {
        let resting = !self.open && self.dwell.progress(now).is_some();
        let opening = if self.menu_open { self.menu.animating(now) } else { self.open && self.panel.animating(now) };
        let asking = self.dialog.as_ref().is_some_and(|d| now - d.opened < 160.0);
        let intro = intro_ring(now - self.intro_at).is_some();
        !self.dark && (opening || asking || self.ui.toast_animating(now) || resting || intro)
    }

    /// When the panel hides for want of a key (Appearance -> Hide the panel after). The Settings
    /// window stays until it is closed.
    fn idle_at(&self) -> Option<f32> {
        (self.open && !self.menu_open).then_some(self.last_input + self.prefs.auto_hide_ms())
    }

    fn timers(&mut self, now: f32) {
        if self.save_at.is_some_and(|t| now >= t) {
            self.save_at = None;
            self.prefs.save();
        }
        if self.idle_at().is_some_and(|t| now >= t) {
            self.close_panel("idle");
        }
        if now >= self.schedule_at {
            self.check_schedule();
        }
        if self.eco_at.is_some_and(|t| now >= t) {
            self.write_eco();
        }
        if !self.open && self.dwell.due(now) {
            self.open_panel("corner");
        }
        if self.prebake_at.is_some_and(|t| now >= t) {
            self.prebake();
        }
        if self.ui.toast_due().is_some_and(|t| now >= t) {
            self.dirty = true;
        }
    }

    fn run(&mut self) {
        let mut e = sdl::Event::zeroed();
        while !self.quit {
            let now = self.now();
            self.timers(now);
            if self.animating(now) || self.dirty {
                self.frame();
                while !self.quit && unsafe { sdl::SDL_PollEvent(&mut e) } != 0 {
                    self.event(&e);
                }
                continue;
            }
            // Idle: sleep until an event, a worker's answer or the next timer.
            let mut wait = self.schedule_at - now;
            for at in [
                self.idle_at(),
                self.save_at,
                // A write waiting for the TV's last answer waits for its message, not the clock.
                self.eco_at.filter(|_| !self.eco_busy),
                self.dwell.due_at(),
                self.ui.toast_due(),
                self.prebake_at,
            ]
            .into_iter()
            .flatten()
            {
                wait = wait.min(at - now);
            }
            if unsafe { sdl::SDL_WaitEventTimeout(&mut e, wait.clamp(10.0, SCHEDULE_MS) as i32) } != 0 {
                self.event(&e);
                while !self.quit && unsafe { sdl::SDL_PollEvent(&mut e) } != 0 {
                    self.event(&e);
                }
            }
            self.drain();
        }
    }

    /// The end: an Eco change not yet written goes now, and whether the daemon may start the app again.
    fn finish(&mut self) {
        if self.eco_at.is_some() {
            let level = self.prefs.choice("eco");
            log!("energy saving -> {level} (at exit)");
            if let Err(e) = self.source.write_eco_now(level) {
                log!("energy saving: {e:?}");
            }
        }
        if self.user_quit {
            self.prefs.set(RUNNING, false.into());
        }
        if self.prefs.dirty {
            self.prefs.save();
        }
    }

    // ------------------------------------------------------------- screenshots ---

    /// The workers' answers that are due (the simulator answers at once).
    fn settle(&mut self, wait: Duration) {
        while let Ok(m) = self.rx.recv_timeout(wait) {
            self.handle_msg(m);
        }
    }

    /// --shot: the panel out, then the keys (U D L R, O = OK, B = Back, H = hide the panel, P = screen
    /// off/on, W = the timers that are due, then wait for the workers, M<x>,<y> = the pointer, C = a click,
    /// F<id> = the foreground app, I = the start ring from
    /// here, T<ms> = the frame that long after the last key, else every transition finished), saved as
    /// a PNG.
    fn shot(&mut self, out: &str, keys: &[String]) {
        let set_clock = |m: &mut Main, at: f32| m.start = Instant::now() - Duration::from_millis(at as u64);
        let mut at = 0.0;
        set_clock(self, at);
        if !self.opts.boot {
            self.open_panel("shot");
        }
        self.settle(Duration::from_millis(300));
        let (mut capture, mut pointer) = (None, (0, 0));
        for k in keys {
            // A frame between the keys, as on the TV (the panel learns where its tiles are from one).
            self.draw(at + 999.0);
            at += 1000.0;
            set_clock(self, at);
            let sym = match k.as_str() {
                "U" => sdl::K_UP,
                "D" => sdl::K_DOWN,
                "L" => sdl::K_LEFT,
                "R" => sdl::K_RIGHT,
                "O" => sdl::K_RETURN,
                "B" => sdl::K_ESCAPE,
                "H" => {
                    self.close_panel("shot");
                    continue;
                }
                "P" => {
                    self.power(if self.dark { sdl::POWER_ACTIVE } else { sdl::POWER_SCREEN_OFF });
                    continue;
                }
                "W" => {
                    let now = self.now();
                    self.timers(now);
                    self.settle(Duration::from_millis(1500));
                    continue;
                }
                s if s.starts_with('F') => {
                    // The foreground app, as the poller would see it.
                    if let Source::Sim(sim) = &self.source {
                        sim.lock().unwrap().foreground = s[1..].to_string();
                    }
                    self.handle_msg(Msg::Foreground(s[1..].to_string()));
                    continue;
                }
                "I" => {
                    self.intro_at = at;
                    continue;
                }
                "C" => {
                    self.click(pointer.0, pointer.1);
                    self.settle(Duration::from_millis(300));
                    continue;
                }
                s if s.starts_with('T') => {
                    capture = s[1..].parse::<f32>().ok();
                    continue;
                }
                s if s.starts_with('M') => {
                    if let Some((x, y)) = s[1..].split_once(',') {
                        pointer = (x.parse().unwrap_or(0), y.parse().unwrap_or(0));
                        self.pointer_moved(pointer.0, pointer.1);
                    }
                    continue;
                }
                _ => continue,
            };
            self.key(sym, 0, false);
            self.settle(Duration::from_millis(300));
        }
        self.draw(at);
        set_clock(self, at + capture.unwrap_or(10_000.0));
        let now = self.now();
        self.draw(now);
        let (w, h) = (LAYOUT_W as i32, LAYOUT_H as i32);
        let mut img = paint::Rgba::new(w, h);
        let px = img.px.as_mut_ptr() as *mut _;
        if unsafe { sdl::SDL_RenderReadPixels(self.ren, std::ptr::null(), sdl::PIXELFORMAT_RGBA32, px, w * 4) } != 0 {
            log!("read pixels: {}", sdl::error());
            std::process::exit(1);
        }
        for p in img.px.chunks_mut(4) {
            p[3] = 255;
        }
        match paint::encode_png(&img).map(|b| std::fs::write(out, b)) {
            Ok(Ok(())) => log!("wrote {out}"),
            Ok(Err(e)) => log!("{out}: {e}"),
            Err(e) => log!("{out}: {e}"),
        }
    }
}

/// --probe: the renderer, the window and what the jail shows, into the log.
fn probe(ren: *mut sdl::Renderer, opts: &Opts, win: (i32, i32)) {
    let mut info = sdl::RendererInfo {
        name: std::ptr::null(),
        flags: 0,
        num_texture_formats: 0,
        texture_formats: [0; 16],
        max_texture_width: 0,
        max_texture_height: 0,
    };
    let (mut ow, mut oh) = (0, 0);
    unsafe {
        sdl::SDL_GetRendererInfo(ren, &mut info);
        sdl::SDL_GetRendererOutputSize(ren, &mut ow, &mut oh);
    }
    let name = match info.name.is_null() {
        true => String::new(),
        false => unsafe { std::ffi::CStr::from_ptr(info.name).to_string_lossy().into_owned() },
    };
    log!(
        "probe: SDL {} video {} renderer {name} flags 0x{:x} output {ow}x{oh} window {}x{}",
        sdl::version(),
        sdl::video_driver(),
        info.flags,
        win.0,
        win.1
    );
    log!(
        "probe: windowType {} props '{}' region {} focus {} reshow {} boot {}",
        opts.window_type,
        opts.props,
        opts.region,
        opts.focus,
        opts.reshow,
        opts.boot
    );
    unsafe { log!("probe: uid {} gid {} pid {}", libc::getuid(), libc::getgid(), libc::getpid()) };
    for k in ["APPID", "XDG_RUNTIME_DIR", "WAYLAND_DISPLAY", "LD_LIBRARY_PATH"] {
        log!("probe: env {k}={}", std::env::var(k).unwrap_or_default());
    }
}

fn main() {
    let mut opts = parse_opts();
    let on_tv = opts.sim.is_none();
    let shot = opts.shot.is_some();
    let ident = if on_tv { Ident::on_tv() } else { Ident::new(ident::DEFAULT_ID.into(), ident::exe_dir()) };
    if on_tv {
        log::to_file(&ident.log);
    }
    log!(
        "WebOCU Shades {VERSION} as {} pid {} args {:?}",
        ident.id,
        std::process::id(),
        std::env::args().skip(1).collect::<Vec<_>>()
    );

    // The window type: the launch param's, else what appinfo.json says (Tweaks -> Window type).
    let appinfo_type = on_tv
        .then(|| std::fs::read_to_string(format!("{}/appinfo.json", ident.jail_dir)).ok())
        .flatten()
        .and_then(|s| ident::appinfo_window_type(&s))
        .unwrap_or_else(|| "overlay".into());
    if opts.window_type.is_empty() {
        opts.window_type = appinfo_type.clone();
    }
    log!("window type {} (appinfo.json: {appinfo_type})", opts.window_type);
    // General -> Applications: the list of the last start, beside the settings.
    let apps_cache = on_tv.then(|| {
        let dir = std::path::Path::new(&ident.prefs).parent().map(|d| d.to_string_lossy().into_owned());
        format!("{}/apps.json", dir.unwrap_or_else(|| ".".into()))
    });

    let source = match on_tv {
        true => Source::Tv { root_dir: ident.root_dir.clone(), jail_dir: ident.jail_dir.clone() },
        false => Source::sim(!opts.noroot),
    };
    if on_tv {
        // SDL-webOS registers the app with the app manager under APPID: a copy's own.
        if std::env::var_os("APPID").is_none() {
            std::env::set_var("APPID", &ident.id);
        }
        if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
            std::env::set_var("XDG_RUNTIME_DIR", "/tmp/xdg");
        }
    }
    let mut prefs = Prefs::load(if on_tv { Some(ident.prefs.clone()) } else { opts.prefs.clone() });
    if shot {
        prefs = prefs.without_file();
    } else {
        // The autostart daemon starts the app again while this says so.
        prefs.set(RUNNING, true.into());
        prefs.save();
    }
    let open_at_start = !opts.boot;

    sdl::set_hint("SDL_RENDER_SCALE_QUALITY", "1");
    sdl::set_hint("SDL_WEBOS_ACCESS_POLICY_KEYS_BACK", "true");
    sdl::set_hint("SDL_VIDEO_EGL_ALLOW_TRANSPARENCY", "1");
    // An app that is always up: the TV's screen saver may come (SDL refuses it by default), the
    // remote's pointer keeps its own sleep time, and a compositor's close ends no loop by itself.
    sdl::set_hint("SDL_VIDEO_ALLOW_SCREENSAVER", "1");
    sdl::set_hint("SDL_WEBOS_CURSOR_SLEEP_TIME", "keep");
    sdl::set_hint("SDL_QUIT_ON_LAST_WINDOW_CLOSE", "0");
    if let Some(prop) = window_type_property(&opts.window_type) {
        sdl::set_hint("SDL_WEBOS_WINDOW_TYPE", &prop);
    }
    // Before the window: the compositor reads the focus policy when it maps the surface.
    sdl::set_hint("SDL_WEBOS_SURFACE_PROPS", &with_focus(&opts.props, open_at_start));
    let region = if open_at_start { String::new() } else { hidden_region(&opts.region, 1920, 1080) };
    sdl::set_hint("SDL_WEBOS_INPUT_REGION", &region);
    if unsafe { sdl::SDL_Init(sdl::INIT_VIDEO | sdl::INIT_EVENTS) } != 0 {
        log!("SDL_Init: {}", sdl::error());
        std::process::exit(1);
    }
    // An alpha channel in the window's surface: the layer is see-through.
    unsafe { sdl::SDL_GL_SetAttribute(sdl::GL_ALPHA_SIZE, 8) };
    let (w, h, flags) = match (on_tv, shot) {
        (true, _) => (1920, 1080, sdl::WINDOW_FULLSCREEN),
        (_, true) => (1920, 1080, 0),
        _ => (1280, 720, sdl::WINDOW_RESIZABLE),
    };
    let title = CString::new("WebOCU Shades").unwrap();
    let win = unsafe { sdl::SDL_CreateWindow(title.as_ptr(), 0, 0, w, h, flags) };
    if win.is_null() {
        log!("SDL_CreateWindow: {}", sdl::error());
        std::process::exit(1);
    }
    let rflags = if shot { sdl::RENDERER_SOFTWARE } else { sdl::RENDERER_ACCELERATED | sdl::RENDERER_PRESENTVSYNC };
    let mut ren = unsafe { sdl::SDL_CreateRenderer(win, -1, rflags) };
    if ren.is_null() && !shot {
        log!("accelerated renderer: {}; trying any", sdl::error());
        ren = unsafe { sdl::SDL_CreateRenderer(win, -1, 0) };
    }
    if ren.is_null() {
        log!("SDL_CreateRenderer: {}", sdl::error());
        std::process::exit(1);
    }
    let (mut ww, mut wh, mut alpha) = (0, 0, -1);
    unsafe {
        sdl::SDL_RenderSetLogicalSize(ren, LAYOUT_W as i32, LAYOUT_H as i32);
        sdl::SDL_SetRenderDrawBlendMode(ren, sdl::BLENDMODE_BLEND);
        sdl::SDL_GetWindowSize(win, &mut ww, &mut wh);
        sdl::SDL_GL_GetAttribute(sdl::GL_ALPHA_SIZE, &mut alpha);
    }
    log!(
        "SDL {} video {} window {ww}x{wh} alpha {alpha} type {} props '{}' region {}",
        sdl::version(),
        sdl::video_driver(),
        opts.window_type,
        opts.props,
        opts.region
    );
    // The corner in the window's own pixels, if it is not the 1920×1080 guessed above.
    if !open_at_start && ww > 0 && wh > 0 && (ww, wh) != (1920, 1080) {
        sdl::set_hint("SDL_WEBOS_INPUT_REGION", &hidden_region(&opts.region, ww, wh));
    }

    let font_dirs: Vec<String> = match &opts.sim {
        None => vec!["/usr/share/fonts".into()],
        Some(d) => {
            vec![
                format!("{d}/fs/usr/share/fonts"),
                "/usr/share/fonts/truetype/dejavu".into(),
                "/usr/share/fonts".into(),
            ]
        }
    };
    let Some(fonts) = text::Fonts::find(&font_dirs) else {
        log!("no font in {font_dirs:?}");
        std::process::exit(1);
    };
    log!("fonts: {}", fonts.faces.iter().map(|f| f.path.as_str()).collect::<Vec<_>>().join(" / "));

    let mut ui = Ui::new(ren, fonts, prefs.palette());
    if !on_tv {
        let b = ui::backdrop();
        ui.backdrop = sdl::Tex::from_rgba(ren, b.w, b.h, &b.px);
    }
    let (tx, rx) = channel();
    let schedule_was_on = prefs.on("schedule");
    let mut m = Main {
        win,
        ren,
        ui,
        panel: Panel::default(),
        menu: Menu::new(0.0),
        menu_open: false,
        prebake_at: None,
        dwell: Dwell::default(),
        appinfo_type,
        own_id: ident.id.clone(),
        apps: apps_cache
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| apps::from_json(&s))
            .unwrap_or_default(),
        apps_state: ListState::Loading,
        apps_cache,
        apps_read: false,
        apps_busy: false,
        apps_toast: false,
        foreground: None,
        layer_ok: true,
        watch: Arc::new(AtomicBool::new(false)),
        watching: false,
        schedule: Schedule::default(),
        source,
        tx,
        rx,
        opts,
        start: Instant::now(),
        prefs,
        lang: "",
        win_size: (ww.max(1), wh.max(1)),
        open: false,
        dark: false,
        pointer: (LAYOUT_W, LAYOUT_H),
        last_input: 0.0,
        save_at: None,
        schedule_at: 0.0,
        schedule_was_on,
        offset: None,
        eco_at: None,
        eco_busy: false,
        eco_known: false,
        // Before the shots' clock: their start ring is gone unless a key (I) asks for it.
        intro_at: if shot { -1e9 } else { 0.0 },
        autostart_busy: false,
        dialog: None,
        refocus_at: None,
        reshown_at: None,
        quit: false,
        user_quit: false,
        dirty: true,
        frames: 0,
    };
    m.ui.opacity = m.prefs.opacity();
    m.dwell.set_ms(m.prefs.corner_ms());
    m.update_filter();
    if !shot {
        // At once, before the TV's language is asked (up to LOCALE_BUDGET at the first start): the
        // layer and the start ring.
        m.frame();
    }
    m.apply_language();
    if m.opts.probe {
        probe(ren, &m.opts, m.win_size);
        let o = &m.opts;
        let text = format!("probe: {} / {} / {}", o.window_type, o.props, o.region);
        m.ui.toast(&text, 0.0);
        if let Some(t) = &mut m.ui.toast {
            t.hide_at = None;
        }
    }
    if let Some((out, keys)) = m.opts.shot.clone() {
        m.shot(&out, &keys);
        return;
    }
    m.spawn(|s, tx| s.offset(tx));
    m.autostart_busy = true;
    m.spawn(|s, tx| s.autostart("status", false, tx));
    m.check_schedule();
    if open_at_start {
        m.open_panel("start");
    } else {
        m.read_eco();
    }
    // The ring shrinks from now, seen whole however long the start took.
    m.intro_at = m.now();
    m.run();
    log!("exit");
    m.finish();
    // Textures first, while their renderer is alive: SDL_Quit destroys the renderer and frees every
    // texture it holds, and a Tex dropped after that frees one twice.
    drop(m);
    unsafe {
        sdl::SDL_DestroyRenderer(ren);
        sdl::SDL_DestroyWindow(win);
        sdl::SDL_Quit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn params_env_and_defaults() {
        let o = parse_args(&[], |_| None);
        assert_eq!((o.window_type.as_str(), o.props.as_str(), o.region.as_str()), ("", "needFocus=false", "corner"));
        assert_eq!((o.focus.as_str(), o.reshow.as_str(), o.boot, o.probe), ("toggle", "close", false, false));
        let p =
            r#"{"probe":true,"boot":true,"windowType":"overlay","props":"keepWindowOnAppSwitch=true","region":"none"}"#;
        let o = parse_args(&args(&[p]), |_| None);
        assert!(o.probe && o.boot);
        assert_eq!(
            (o.window_type.as_str(), o.props.as_str(), o.region.as_str()),
            ("overlay", "keepWindowOnAppSwitch=true", "none")
        );
        let o = parse_args(&args(&[p]), |k| (k == "SHADES_WINDOW_TYPE").then(|| "popup".into()));
        assert_eq!(o.window_type, "popup", "the environment over the params");
        let o = parse_args(&args(&["--sim", "fixtures", "--boot", "--shot", "x.png", "H", "T500"]), |_| None);
        assert_eq!(o.sim.as_deref(), Some("fixtures"));
        assert!(o.boot);
        assert_eq!(o.shot, Some(("x.png".into(), args(&["H", "T500"]))));
    }

    #[test]
    fn surface_properties_and_regions() {
        assert_eq!(with_focus("needFocus=false", true), "needFocus=true");
        assert_eq!(
            with_focus(" keepWindowOnAppSwitch=true ;needFocus=true;", false),
            "needFocus=false;keepWindowOnAppSwitch=true"
        );
        assert_eq!(with_focus("", false), "needFocus=false");
        assert_eq!(hidden_region("corner", 1920, 1080), "0,0,32,32");
        assert_eq!(hidden_region("none", 1920, 1080), "none");
        assert_eq!(hidden_region("full", 1920, 1080), "");
        assert_eq!(window_type_property("floating").as_deref(), Some("_WEBOS_WINDOW_TYPE_FLOATING"));
        assert_eq!(window_type_property("card"), None);
        assert_eq!(window_type_property("_WEBOS_WINDOW_TYPE_OVERLAY").as_deref(), Some("_WEBOS_WINDOW_TYPE_OVERLAY"));
    }

    #[test]
    fn the_start_ring() {
        assert_eq!(intro_ring(0.0), Some((4.0, 40.0, 1.0)), "whole at once");
        assert_eq!(intro_ring(INTRO_HOLD_MS), Some((4.0, 40.0, 1.0)));
        let (o, d, a) = intro_ring(INTRO_HOLD_MS + INTRO_MS / 2.0).unwrap();
        assert!(o < 4.0 && d < 40.0 && d > 0.0 && a < 1.0 && a > 0.0, "{o} {d} {a}");
        let (o, d, _) = intro_ring(INTRO_HOLD_MS + INTRO_MS - 1.0).unwrap();
        assert!(o < 0.1 && d < 1.0, "into the corner: {o} {d}");
        assert_eq!(intro_ring(INTRO_HOLD_MS + INTRO_MS), None);
        assert_eq!(intro_ring(1e9), None);
    }
}
