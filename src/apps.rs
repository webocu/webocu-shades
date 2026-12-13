//! Settings -> General -> Applications: the app list and the black/white list mode for the layer.
//!
//! The list is the app manager's launch points with webocu-dock's rules (its apps.rs: no system app,
//! nothing invisible, not this app), plus Live TV and the TV's inputs (eim getAllInputStatus), which
//! a dimming layer is wanted over most. Live TV first, the inputs by port, then the apps by title.
//!
//! The mode: in a blacklist the layer goes away while an app switched on is in the foreground; in a
//! whitelist it shows only while one is. Every app starts switched off, so a blacklist with nothing
//! on changes nothing.

use serde_json::Value;

pub const LIVE_TV: &str = "com.webos.app.livetv";

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub id: String,
    pub title: String,
}

/// Where the list is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListState {
    Loading,
    Ready,
    Failed,
}

/// The entries of a listApps (`apps`) or listLaunchPoints (`launchPoints`) reply.
pub fn entries(reply: &str) -> Result<Vec<Value>, String> {
    let v: Value = serde_json::from_str(reply.trim()).map_err(|e| format!("bad list: {e}"))?;
    if v.get("returnValue").and_then(Value::as_bool) == Some(false) {
        let why = v.get("errorText").and_then(Value::as_str).unwrap_or("returnValue false");
        return Err(why.to_string());
    }
    for key in ["apps", "launchPoints"] {
        if let Some(list) = v.get(key).and_then(Value::as_array) {
            return Ok(list.clone());
        }
    }
    Err("no apps in the reply".into())
}

fn text(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

/// The list as Settings shows it: Live TV, the inputs (`inputs`, by port), then the user apps of
/// `list` by title. Ids are unique; this app is left out.
pub fn build(list: &[Value], inputs: Vec<App>, own_id: &str) -> Vec<App> {
    let app = |a: &Value| {
        let id = text(a, "id");
        let title = text(a, "title");
        App { title: if title.is_empty() { id.clone() } else { title }, id }
    };
    let mut users: Vec<App> = list
        .iter()
        .filter(|a| {
            let id = text(a, "id");
            !id.is_empty()
                && id != LIVE_TV
                && a.get("systemApp").and_then(Value::as_bool) != Some(true)
                && a.get("removable").and_then(Value::as_bool) != Some(false)
                && a.get("visible").and_then(Value::as_bool) != Some(false)
        })
        .map(app)
        .fold(Vec::new(), |mut v: Vec<App>, a| {
            // One entry per id, the first: the app manager can name an app twice.
            if !v.iter().any(|o| o.id == a.id) {
                v.push(a);
            }
            v
        });
    users.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
    let live = list.iter().find(|a| text(a, "id") == LIVE_TV).map(app);
    let live = live.unwrap_or_else(|| App { id: LIVE_TV.into(), title: "Live TV".into() });
    let mut out: Vec<App> = Vec::new();
    for a in std::iter::once(live).chain(inputs).chain(users) {
        if a.id != own_id && !out.iter().any(|o| o.id == a.id) {
            out.push(a);
        }
    }
    out
}

/// The TV's inputs (eim getAllInputStatus `devices`) by port.
pub fn inputs(reply: &str) -> Vec<App> {
    let Ok(v) = serde_json::from_str::<Value>(reply.trim()) else { return Vec::new() };
    let mut out: Vec<(i64, App)> = v
        .get("devices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let id = text(d, "appId");
            if id.is_empty() {
                return None;
            }
            let label = text(d, "label");
            let app = App { title: if label.is_empty() { id.clone() } else { label }, id };
            Some((d.get("port").and_then(Value::as_i64).unwrap_or(0), app))
        })
        .collect();
    out.sort_by_key(|(port, _)| *port);
    out.into_iter().map(|(_, a)| a).collect()
}

/// The list kept in the app's data folder: `[{"id":…,"title":…},…]`.
pub fn to_json(list: &[App]) -> String {
    Value::Array(list.iter().map(|a| serde_json::json!({"id": a.id, "title": a.title})).collect()).to_string()
}

pub fn from_json(text: &str) -> Option<Vec<App>> {
    let v: Value = serde_json::from_str(text).ok()?;
    let list = v.as_array()?;
    Some(
        list.iter()
            .filter_map(|a| {
                let id = a.get("id")?.as_str()?.to_string();
                let title = a.get("title").and_then(Value::as_str).unwrap_or(&id).to_string();
                (!id.is_empty()).then_some(App { id, title })
            })
            .collect(),
    )
}

/// The foreground app's id in a getForegroundAppInfo reply ("" when none: the home screen).
pub fn foreground(reply: &str) -> Option<String> {
    let v: Value = serde_json::from_str(reply.trim()).ok()?;
    if v.get("returnValue").and_then(Value::as_bool) == Some(false) {
        return None;
    }
    Some(v.get("appId").and_then(Value::as_str).unwrap_or("").to_string())
}

/// Whether the mode (`black`, `white`) and the switches (`on`) need to know the foreground app.
pub fn filtering(mode: &str, any_on: bool) -> bool {
    mode == "white" || any_on
}

/// Whether the layer may show over `foreground` (its id; None when it is not known, "" for none).
/// None: no change (this app itself has come to the front, its panel being out).
pub fn layer_allowed(mode: &str, foreground: Option<&str>, own_id: &str, on: impl Fn(&str) -> bool) -> Option<bool> {
    let Some(fg) = foreground else { return Some(true) };
    if fg == own_id {
        return None;
    }
    Some(match mode {
        "white" => !fg.is_empty() && on(fg),
        _ => fg.is_empty() || !on(fg),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_list() {
        let lp = r#"{"returnValue":true,"launchPoints":[
            {"id":"zeta.app","title":"Zeta"},
            {"id":"com.webos.app.livetv","title":"Live TV","removable":false},
            {"id":"com.webos.app.settings","title":"Settings","removable":false},
            {"id":"alpha","title":"alpha"},
            {"id":"hidden","title":"H","visible":false},
            {"id":"webocu.shades","title":"Shades"},
            {"id":"alpha","title":"again"},
            {"id":"sys","title":"Sys","systemApp":true},
            {"id":"com.webos.app.hdmi1","title":"HDMI","removable":false}
        ]}"#;
        let list = entries(lp).unwrap();
        let ins = inputs(
            r#"{"devices":[{"appId":"com.webos.app.hdmi2","label":"HDMI 2","port":2},
                           {"appId":"com.webos.app.hdmi1","label":"","port":1}]}"#,
        );
        let out = build(&list, ins, "webocu.shades");
        let ids: Vec<&str> = out.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, [LIVE_TV, "com.webos.app.hdmi1", "com.webos.app.hdmi2", "alpha", "zeta.app"]);
        assert_eq!(out[1].title, "com.webos.app.hdmi1", "no label: the id");
        assert_eq!(out[3].title, "alpha", "the first of a repeated id");
        let back = from_json(&to_json(&out)).unwrap();
        assert_eq!(back, out);
        assert_eq!(build(&[], Vec::new(), "x")[0].title, "Live TV", "Live TV even when not listed");
        assert!(entries(r#"{"returnValue":false,"errorText":"Denied"}"#).is_err());
        assert_eq!(entries(&json!({"apps":[{"id":"a"}]}).to_string()).unwrap().len(), 1);
    }

    #[test]
    fn foreground_replies() {
        assert_eq!(foreground(r#"{"returnValue":true,"appId":"netflix","windowId":""}"#).as_deref(), Some("netflix"));
        assert_eq!(foreground(r#"{"returnValue":true,"appId":""}"#).as_deref(), Some(""));
        assert_eq!(foreground(r#"{"returnValue":false,"errorText":"Denied"}"#), None);
        assert_eq!(foreground("junk"), None);
    }

    #[test]
    fn black_and_white() {
        let on = |id: &str| id == "netflix";
        let own = "webocu.shades";
        assert_eq!(layer_allowed("black", Some("netflix"), own, on), Some(false));
        assert_eq!(layer_allowed("black", Some("youtube"), own, on), Some(true));
        assert_eq!(layer_allowed("black", Some(""), own, on), Some(true), "the home screen");
        assert_eq!(layer_allowed("white", Some("netflix"), own, on), Some(true));
        assert_eq!(layer_allowed("white", Some("youtube"), own, on), Some(false));
        assert_eq!(layer_allowed("white", Some(""), own, on), Some(false));
        assert_eq!(layer_allowed("white", None, own, on), Some(true), "not known: as before");
        assert_eq!(layer_allowed("black", Some(own), own, on), None, "the panel itself: no change");
        assert!(!filtering("black", false), "the default: nothing to watch");
        assert!(filtering("black", true) && filtering("white", false));
    }
}
