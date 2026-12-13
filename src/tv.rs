//! The TV: its energy saving (Eco), the autostart link (scripts/autostart.sh as root), the app's window
//! type in its appinfo.json (scripts/window-type.sh as root), the apps and the inputs (Settings ->
//! General -> Applications), the foreground app (polled while the app mode needs it) and its UTC
//! offset. Every call runs on a worker thread and answers through a Msg.
//!
//! Each request goes the way the other webocu apps' go: the TV's endpoint as the app itself (a
//! Developer Mode app in its jail), and when the TV refuses, the same request as root through the
//! Homebrew Channel (luna-send run by its exec). When root is not to be had the answer says so, and the
//! panel shows "Root privileges required". Service names and setting categories moved between
//! firmwares, so several are tried in turn.
//!
//! The simulator has no bus: Source::Sim answers like a TV, with or without root (--noroot).

use crate::apps::{self, App};
use crate::luna::{self, Exec};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CALL: Duration = Duration::from_secs(5);
/// The foreground app is asked this often while the app mode needs it.
const FOREGROUND_POLL: Duration = Duration::from_secs(2);
const LAUNCH_POINTS: [&str; 2] = [
    "luna://com.webos.service.applicationmanager/listLaunchPoints",
    "luna://com.webos.applicationManager/listLaunchPoints",
];
const INPUTS: &str = "luna://com.webos.service.eim/getAllInputStatus";
const FOREGROUND: &str = "luna://com.webos.service.applicationmanager/getForegroundAppInfo";
const ROOT: Duration = Duration::from_secs(20);

const SETTINGS: [&str; 2] = ["luna://com.webos.settingsservice", "luna://com.webos.service.settings"];
const CATEGORIES: [&str; 3] = ["picture", "aiPicture", "other"];
/// The picture setting of the TV's energy saving: off, min, med, max (auto on some firmwares).
const ECO_KEY: &str = "energySaving";

/// Why a request did not happen.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// The TV refused the app, and root was not to be had either.
    NeedRoot(String),
    /// Asked (as root, or as the app), and the TV said no.
    Failed(String),
}

pub enum Msg {
    /// The TV's offset from UTC, minutes.
    Offset(i32),
    /// The TV's energy saving level.
    EcoRead(Result<String, Fail>),
    /// An energy saving level written (or not).
    EcoWrote(Result<(), Fail>),
    /// The autostart link is there (true) or not, after `on`, `off` or `status`; `asked`: the user
    /// switched it (status checks answer quietly).
    Autostart { asked: bool, result: Result<bool, Fail> },
    /// General -> Applications: the list, or why there is none.
    Apps(Result<Vec<App>, Fail>),
    /// The foreground app changed ("" for none).
    Foreground(String),
    /// Tweaks -> Window type: what appinfo.json says now, after window-type.sh.
    WindowType(Result<String, Fail>),
    /// The Settings window's background, baked ahead on a worker.
    Baked(crate::ui::BackKey, crate::paint::Rgba),
}

/// The simulator's TV.
pub struct SimTv {
    pub root: bool,
    energy: String,
    autostart: bool,
    /// The foreground app (`make shot` sets it with F<id>).
    pub foreground: String,
}

#[derive(Clone)]
pub enum Source {
    Tv { root_dir: String, jail_dir: String },
    Sim(Arc<Mutex<SimTv>>),
}

fn send(tx: &Sender<Msg>, m: Msg) {
    let _ = tx.send(m);
    crate::sdl::wake();
}

/// A request: the URI and its payload.
type Cand = (String, String);

fn cand(uri: impl Into<String>, payload: Value) -> Cand {
    (uri.into(), payload.to_string())
}

/// Every (service, category) pair for a picture setting, in the order they are tried.
fn setting_cands(method: &str, payload: impl Fn(&str) -> Value) -> Vec<Cand> {
    SETTINGS
        .iter()
        .flat_map(|s| CATEGORIES.iter().map(move |c| (s, c)))
        .map(|(s, c)| cand(format!("{s}/{method}"), payload(c)))
        .collect()
}

/// The bus as the app has it, and root through the Homebrew Channel: the two ways a request goes
/// (replaced in the tests).
pub struct Bus<'a> {
    pub direct: &'a dyn Fn(&str, &str) -> Result<Value, String>,
    pub root: &'a dyn Fn(&str) -> Result<Exec, String>,
}

fn tv_direct(uri: &str, payload: &str) -> Result<Value, String> {
    luna::call(uri, payload, CALL).and_then(|r| luna::ok(&r))
}

fn tv_root(command: &str) -> Result<Exec, String> {
    luna::root_exec(command, ROOT)
}

const TV_BUS: Bus = Bus { direct: &tv_direct, root: &tv_root };

impl Bus<'_> {
    /// The candidates through luna-send as root, in one exec: the replies one per line, as far as the
    /// first that says returnValue true when `stop` (a write is made once). Err when there is no root.
    fn as_root(&self, cands: &[Cand], stop: bool) -> Result<Vec<Value>, Fail> {
        let mut script = String::new();
        for (uri, payload) in cands {
            script += &format!(
                "r=$(luna-send -n 1 {} {} </dev/null 2>&1); printf '%s' \"$r\" | tr -d '\\n'; echo; ",
                luna::quote(uri),
                luna::quote(payload)
            );
            if stop {
                script += "case \"$r\" in *'\"returnValue\":true'*|*'\"returnValue\": true'*) exit 0;; esac; ";
            }
        }
        script += "true";
        let out = (self.root)(&script).map_err(Fail::NeedRoot)?;
        Ok(out.stdout.lines().filter_map(|l| l.find('{').and_then(|i| serde_json::from_str(&l[i..]).ok())).collect())
    }

    /// The first reply `pick` takes something from: each candidate as the app, then all of them as root.
    pub fn read<T>(&self, cands: &[Cand], pick: impl Fn(&Value) -> Option<T>) -> Result<T, Fail> {
        let mut why = String::from("no reply");
        for (uri, payload) in cands {
            match (self.direct)(uri, payload) {
                Ok(v) => match pick(&v) {
                    Some(t) => return Ok(t),
                    None => why = format!("{uri}: nothing in the reply"),
                },
                Err(e) => why = format!("{uri}: {e}"),
            }
        }
        crate::log!("read as the app failed ({why}); as root");
        let replies = self.as_root(cands, false)?;
        replies.iter().filter(|v| luna_ok(v)).find_map(&pick).ok_or(Fail::Failed(why))
    }

    /// The first candidate that takes the request: as the app, then as root.
    pub fn write(&self, cands: &[Cand]) -> Result<(), Fail> {
        let mut why = String::from("no reply");
        for (uri, payload) in cands {
            match (self.direct)(uri, payload) {
                Ok(_) => {
                    crate::log!("{uri}: ok");
                    return Ok(());
                }
                Err(e) => why = format!("{uri}: {e}"),
            }
        }
        crate::log!("write as the app failed ({why}); as root");
        let replies = self.as_root(cands, true)?;
        if replies.iter().any(luna_ok) {
            crate::log!("{}: ok as root", cands.first().map_or("", |c| c.0.as_str()));
            return Ok(());
        }
        let text = replies.last().and_then(|v| v.get("errorText")).and_then(Value::as_str);
        Err(Fail::Failed(text.map_or(why, str::to_string)))
    }

    /// The energy saving level, as the TV keeps it.
    pub fn read_eco(&self) -> Result<String, Fail> {
        let cands = setting_cands("getSystemSettings", |c| json!({ "category": c, "keys": [ECO_KEY] }));
        self.read(&cands, pick_eco)
    }

    /// An energy saving level, with energySavingModified: what the TV's own picture menu reads to
    /// show the level as the user's.
    pub fn write_eco(&self, level: &str) -> Result<(), Fail> {
        let cands = setting_cands(
            "setSystemSettings",
            |c| json!({ "category": c, "settings": { ECO_KEY: level, "energySavingModified": "true" } }),
        );
        self.write(&cands)
    }
}

fn luna_ok(v: &Value) -> bool {
    v.get("returnValue").and_then(Value::as_bool) == Some(true)
}

/// The energy saving level in a getSystemSettings reply.
pub fn pick_eco(v: &Value) -> Option<String> {
    match v.get("settings")?.get(ECO_KEY)? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

/// A shell command that runs one of the package's scripts as root, wherever the app's folder is.
fn root_script(root_dir: &str, jail_dir: &str, script: &str) -> String {
    let dirs = [root_dir, jail_dir].map(luna::quote).join(" ");
    format!(
        r#"run() {{ for d in {dirs}; do [ -f "$d/scripts/{script}" ] && {{ /bin/sh "$d/scripts/{script}" "$@"; return; }}; done; echo "error no {script}"; }}; run"#
    )
}

/// window-type.sh's last line: "ok <type>", "error <why>".
pub fn window_type_answer(stdout: &str) -> Result<String, Fail> {
    let last = stdout.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("");
    match last.strip_prefix("ok ") {
        Some(t) if !t.trim().is_empty() => Ok(t.trim().to_string()),
        _ => Err(Fail::Failed(last.strip_prefix("error ").unwrap_or(last).chars().take(200).collect())),
    }
}

/// autostart.sh's last line: "ok on", "ok off", "error <why>".
pub fn on_off_answer(stdout: &str) -> Result<bool, Fail> {
    let last = stdout.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("");
    match last {
        "ok on" => Ok(true),
        "ok off" => Ok(false),
        _ => Err(Fail::Failed(last.strip_prefix("error ").unwrap_or(last).chars().take(200).collect())),
    }
}

impl Source {
    pub fn sim(root: bool) -> Source {
        Source::Sim(Arc::new(Mutex::new(SimTv {
            root,
            energy: "off".into(),
            autostart: false,
            foreground: String::new(),
        })))
    }

    pub fn is_sim(&self) -> bool {
        matches!(self, Source::Sim(_))
    }

    /// The TV's UTC offset, for the schedule.
    pub fn offset(&self, tx: &Sender<Msg>) {
        if let Source::Tv { .. } = self {
            match tv_direct("luna://com.palm.systemservice/time/getSystemTime", "{}") {
                Ok(v) => {
                    if let Some(off) = v.get("offset").and_then(Value::as_i64) {
                        send(tx, Msg::Offset(off as i32));
                    }
                }
                Err(e) => crate::log!("getSystemTime: {e}"),
            }
        }
    }

    pub fn read_eco(&self, tx: &Sender<Msg>) {
        let result = match self {
            Source::Tv { .. } => TV_BUS.read_eco(),
            Source::Sim(s) => Ok(s.lock().unwrap().energy.clone()),
        };
        send(tx, Msg::EcoRead(result));
    }

    pub fn write_eco(&self, level: &str, tx: &Sender<Msg>) {
        let result = match self {
            Source::Tv { .. } => TV_BUS.write_eco(level),
            Source::Sim(s) => {
                let mut s = s.lock().unwrap();
                if s.root {
                    s.energy = level.to_string();
                    Ok(())
                } else {
                    Err(Fail::NeedRoot("simulator: no root".into()))
                }
            }
        };
        send(tx, Msg::EcoWrote(result));
    }

    /// The same, waiting for the answer (at exit, where there is no loop to answer to).
    pub fn write_eco_now(&self, level: &str) -> Result<(), Fail> {
        match self {
            Source::Tv { .. } => TV_BUS.write_eco(level),
            Source::Sim(_) => Ok(()),
        }
    }

    /// A package script that takes on|off|status, as root; the state it answers.
    fn on_off(&self, script: &str, arg: &str, sim: impl FnOnce(&mut SimTv) -> &mut bool) -> Result<bool, Fail> {
        match self {
            Source::Tv { root_dir, jail_dir } => {
                let cmd = format!("{} {arg}", root_script(root_dir, jail_dir, script));
                match luna::root_exec(&cmd, ROOT) {
                    Ok(out) => {
                        crate::log!("{script} {arg}: {} {}", out.stdout.trim(), out.stderr.trim());
                        on_off_answer(&out.stdout)
                    }
                    Err(e) => Err(Fail::NeedRoot(e)),
                }
            }
            Source::Sim(s) => {
                let mut s = s.lock().unwrap();
                if !s.root {
                    return Err(Fail::NeedRoot("simulator: no root".into()));
                }
                let state = sim(&mut s);
                match arg {
                    "on" => *state = true,
                    "off" => *state = false,
                    _ => {}
                }
                Ok(*state)
            }
        }
    }

    /// autostart.sh on|off|status as root.
    pub fn autostart(&self, arg: &'static str, asked: bool, tx: &Sender<Msg>) {
        let result = self.on_off("autostart.sh", arg, |s| &mut s.autostart);
        send(tx, Msg::Autostart { asked, result });
    }

    /// General -> Applications: the launch points and the inputs, as the app, else as root. The
    /// list is kept in `cache` for the next start.
    pub fn apps(&self, own_id: &str, cache: Option<&str>, tx: &Sender<Msg>) {
        let result = match self {
            Source::Tv { .. } => {
                let lp: Vec<Cand> = LAUNCH_POINTS.iter().map(|u| cand(*u, json!({}))).collect();
                let list = TV_BUS.read(&lp, |v| apps::entries(&v.to_string()).ok());
                list.map(|list| {
                    let inputs = TV_BUS
                        .read(&[cand(INPUTS, json!({}))], |v| v.get("devices").map(|_| apps::inputs(&v.to_string())))
                        .unwrap_or_else(|e| {
                            crate::log!("inputs: {e:?}");
                            Vec::new()
                        });
                    apps::build(&list, inputs, own_id)
                })
            }
            Source::Sim(s) => {
                std::thread::sleep(Duration::from_millis(200));
                let lp = json!([
                    {"id": "netflix", "title": "Netflix"},
                    {"id": "youtube.leanback.v4", "title": "YouTube"},
                    {"id": "com.webos.app.livetv", "title": "Live TV", "removable": false},
                    {"id": crate::ident::DEFAULT_ID, "title": "Shades"},
                ]);
                let ins = apps::inputs(r#"{"devices":[{"appId":"com.webos.app.hdmi1","label":"HDMI 1","port":1}]}"#);
                let _ = s;
                Ok(apps::build(lp.as_array().unwrap(), ins, own_id))
            }
        };
        if let (Ok(list), Some(path)) = (&result, cache) {
            if let Err(e) = std::fs::write(path, apps::to_json(list)) {
                crate::log!("apps cache {path}: {e}");
            }
        }
        if let Ok(list) = &result {
            crate::log!("apps: {}", list.len());
        }
        send(tx, Msg::Apps(result));
    }

    /// Asks for the foreground app every FOREGROUND_POLL while `wanted` is set, as the app, else as
    /// root (whichever answered first is kept), and says when it changes. Ends when neither answers.
    pub fn watch_foreground(&self, wanted: Arc<AtomicBool>, tx: &Sender<Msg>) {
        let mut last: Option<String> = None;
        let mut as_root: Option<bool> = None;
        loop {
            if wanted.load(Ordering::Relaxed) {
                let fg = match self {
                    Source::Sim(s) => Some(s.lock().unwrap().foreground.clone()),
                    Source::Tv { .. } => {
                        let direct = || tv_direct(FOREGROUND, "{}").ok().and_then(|v| apps::foreground(&v.to_string()));
                        let root = || {
                            TV_BUS.as_root(&[cand(FOREGROUND, json!({}))], false).ok().and_then(|r| {
                                r.iter().filter(|v| luna_ok(v)).find_map(|v| apps::foreground(&v.to_string()))
                            })
                        };
                        match as_root {
                            Some(false) => direct(),
                            Some(true) => root(),
                            None => {
                                let (fg, how) = match direct() {
                                    Some(fg) => (Some(fg), false),
                                    None => (root(), true),
                                };
                                if fg.is_none() {
                                    crate::log!("foreground app: no answer as the app or as root; the app mode is off");
                                    return;
                                }
                                crate::log!("foreground app: asked {}", if how { "as root" } else { "as the app" });
                                as_root = Some(how);
                                fg
                            }
                        }
                    }
                };
                if let Some(fg) = fg {
                    if last.as_deref() != Some(fg.as_str()) {
                        crate::log!("foreground app '{fg}'");
                        last = Some(fg.clone());
                        send(tx, Msg::Foreground(fg));
                    }
                }
            } else {
                last = None;
            }
            std::thread::sleep(FOREGROUND_POLL);
        }
    }

    /// window-type.sh <type> as root: appinfo.json's defaultWindowType, for the next start.
    pub fn window_type(&self, value: &str, tx: &Sender<Msg>) {
        let result = match self {
            Source::Tv { root_dir, jail_dir } => {
                let cmd = format!("{} {}", root_script(root_dir, jail_dir, "window-type.sh"), luna::quote(value));
                match luna::root_exec(&cmd, ROOT) {
                    Ok(out) => {
                        crate::log!("window type {value}: {} {}", out.stdout.trim(), out.stderr.trim());
                        window_type_answer(&out.stdout)
                    }
                    Err(e) => Err(Fail::NeedRoot(e)),
                }
            }
            Source::Sim(s) => {
                if s.lock().unwrap().root {
                    Ok(value.to_string())
                } else {
                    Err(Fail::NeedRoot("simulator: no root".into()))
                }
            }
        };
        send(tx, Msg::WindowType(result));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn eco_replies() {
        let v = json!({"returnValue": true, "settings": {"energySaving": "med"}});
        assert_eq!(pick_eco(&v), Some("med".into()));
        assert_eq!(pick_eco(&json!({"settings": {"energySaving": null}})), None);
        assert_eq!(pick_eco(&json!({"settings": {"energySaving": ""}})), None);
        assert_eq!(pick_eco(&json!({"settings": {}})), None);
    }

    #[test]
    fn autostart_answers() {
        assert_eq!(on_off_answer("linked\nok on\n"), Ok(true));
        assert_eq!(on_off_answer("ok off"), Ok(false));
        assert_eq!(on_off_answer("error no init.d"), Err(Fail::Failed("no init.d".into())));
        assert!(on_off_answer("").is_err());
        let cmd = root_script("/root/app", "/jail/app", "autostart.sh");
        assert!(cmd.starts_with("run() {") && cmd.contains("'/root/app' '/jail/app'"), "{cmd}");
    }

    #[test]
    fn window_type_answers() {
        assert_eq!(window_type_answer("defaultWindowType: floating -> popup\nok popup\n"), Ok("popup".into()));
        assert_eq!(window_type_answer("error bad type"), Err(Fail::Failed("bad type".into())));
        assert!(window_type_answer("ok ").is_err());
        assert!(window_type_answer("").is_err());
    }

    #[test]
    fn the_app_first_then_root() {
        let asked = RefCell::new(Vec::new());
        let direct = |uri: &str, _: &str| -> Result<Value, String> {
            asked.borrow_mut().push(uri.to_string());
            Err("Denied method call".into())
        };
        let root = |cmd: &str| -> Result<Exec, String> {
            assert!(cmd.contains("luna-send -n 1 'luna://com.webos.settingsservice/setSystemSettings'"), "{cmd}");
            assert!(
                cmd.contains(r#""energySaving":"max""#) && cmd.contains(r#""energySavingModified":"true""#),
                "{cmd}"
            );
            Ok(Exec { stdout: "{\"returnValue\":true}\n".into(), stderr: String::new() })
        };
        let bus = Bus { direct: &direct, root: &root };
        assert_eq!(bus.write_eco("max"), Ok(()));
        assert_eq!(asked.borrow().len(), SETTINGS.len() * CATEGORIES.len(), "every candidate as the app first");

        let no_root = |_: &str| -> Result<Exec, String> { Err("hbchannel not found".into()) };
        let bus = Bus { direct: &direct, root: &no_root };
        assert!(matches!(bus.read_eco(), Err(Fail::NeedRoot(_))));

        let direct_ok = |_: &str, p: &str| -> Result<Value, String> {
            assert!(p.contains("\"keys\":[\"energySaving\"]"), "{p}");
            Ok(json!({"returnValue": true, "settings": {"energySaving": "min"}}))
        };
        let bus = Bus { direct: &direct_ok, root: &no_root };
        assert_eq!(bus.read_eco(), Ok("min".into()));
    }
}
