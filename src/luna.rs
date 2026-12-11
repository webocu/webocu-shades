//! Luna calls from inside the app's jail, through the TV's libhelpers.so.2 (`HLunaServiceCall`), the
//! library SDL-webOS itself registers the app with. One-shot calls only: the reply is waited for on
//! a condition variable. Root work goes through the Homebrew Channel's exec service.
//!
//! libhelpers keeps the context pointer it was given and hands it back to the callback, and it may
//! keep private fields after the public ones, so each call gets a generous heap block that starts
//! with the public context. A call that times out leaks its block on purpose: a late reply must
//! still find valid memory.

use serde_json::Value;
use std::ffi::{c_char, c_int, c_ulong, c_void, CStr, CString};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

type Filter = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> bool;
type CallFn = unsafe extern "C" fn(*const c_char, *const c_char, *mut HContext) -> c_int;
type MessageFn = unsafe extern "C" fn(*mut c_void) -> *const c_char;

/// HContext from the NDK's webos-helpers/libhelpers.h.
#[repr(C)]
struct HContext {
    callback: Option<Filter>,
    userdata: *mut c_void,
    unknown: *mut c_void,
    multiple: c_int,
    public: c_int,
    ret_token: c_ulong,
}

/// The context first, room behind it, then our state.
#[repr(C)]
struct CallBox {
    ctx: HContext,
    room: [u8; 128],
    state: *const CallState,
}

#[derive(Default)]
struct CallState {
    reply: Mutex<Option<String>>,
    done: Condvar,
}

struct Helpers {
    call: CallFn,
    message: MessageFn,
}

fn helpers() -> Result<&'static Helpers, String> {
    static H: OnceLock<Result<Helpers, String>> = OnceLock::new();
    H.get_or_init(|| unsafe {
        let lib = libc::dlopen(c"libhelpers.so.2".as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL);
        if lib.is_null() {
            let e = libc::dlerror();
            return Err(if e.is_null() {
                "dlopen libhelpers.so.2 failed".into()
            } else {
                CStr::from_ptr(e).to_string_lossy().into_owned()
            });
        }
        let call = libc::dlsym(lib, c"HLunaServiceCall".as_ptr());
        let message = libc::dlsym(lib, c"HLunaServiceMessage".as_ptr());
        if call.is_null() || message.is_null() {
            return Err("libhelpers.so.2 has no HLunaServiceCall".into());
        }
        Ok(Helpers {
            call: std::mem::transmute::<*mut c_void, CallFn>(call),
            message: std::mem::transmute::<*mut c_void, MessageFn>(message),
        })
    })
    .as_ref()
    .map_err(|e| e.clone())
}

unsafe extern "C" fn on_reply(_sh: *mut c_void, msg: *mut c_void, ctx: *mut c_void) -> bool {
    let Ok(h) = helpers() else { return true };
    let state = &*(*(ctx as *const CallBox)).state;
    let text = (h.message)(msg);
    let text = if text.is_null() { String::new() } else { CStr::from_ptr(text).to_string_lossy().into_owned() };
    let mut reply = state.reply.lock().unwrap();
    if reply.is_none() {
        *reply = Some(text);
        state.done.notify_all();
    }
    true
}

/// One call on the public bus; the reply's JSON text, or why there is none.
pub fn call(uri: &str, payload: &str, timeout: Duration) -> Result<String, String> {
    let h = helpers()?;
    let (uri_c, payload_c) =
        (CString::new(uri).map_err(|e| e.to_string())?, CString::new(payload).map_err(|e| e.to_string())?);
    let state = Arc::new(CallState::default());
    let boxed = Box::into_raw(Box::new(CallBox {
        ctx: HContext {
            callback: Some(on_reply),
            userdata: std::ptr::null_mut(),
            unknown: std::ptr::null_mut(),
            multiple: 0,
            public: 1,
            ret_token: 0,
        },
        room: [0; 128],
        state: Arc::into_raw(state.clone()),
    }));
    let rc = unsafe { (h.call)(uri_c.as_ptr(), payload_c.as_ptr(), boxed as *mut HContext) };
    if rc != 0 {
        unsafe {
            drop(Arc::from_raw((*boxed).state));
            drop(Box::from_raw(boxed));
        }
        return Err(format!("HLunaServiceCall {uri} returned {rc}"));
    }
    let reply = state.reply.lock().unwrap();
    let (reply, _) = state.done.wait_timeout_while(reply, timeout, |r| r.is_none()).unwrap();
    // The box (and its reference to the state) stays: the bus may still call back into it.
    match reply.clone() {
        Some(text) => Ok(text),
        None => Err(format!("{uri}: no reply in {} ms", timeout.as_millis())),
    }
}

/// `returnValue` of a reply, with `errorText` when it is false.
pub fn ok(reply: &str) -> Result<Value, String> {
    let v: Value = serde_json::from_str(reply).map_err(|e| format!("bad reply: {e}"))?;
    if v.get("returnValue").and_then(Value::as_bool) == Some(false) {
        let why = v.get("errorText").and_then(Value::as_str).unwrap_or("returnValue false");
        return Err(why.to_string());
    }
    Ok(v)
}

/// What a root command printed.
#[derive(Debug, Default)]
pub struct Exec {
    pub stdout: String,
    pub stderr: String,
}

pub const ROOT_EXEC: &str = "luna://org.webosbrew.hbchannel.service/exec";

/// Runs a shell command as root through the Homebrew Channel (rooted TVs only).
pub fn root_exec(command: &str, timeout: Duration) -> Result<Exec, String> {
    let payload = serde_json::json!({ "command": command }).to_string();
    let reply = call(ROOT_EXEC, &payload, timeout)?;
    let v = ok(&reply)?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    Ok(Exec { stdout: text("stdoutString"), stderr: text("stderrString") })
}

/// The TV's menu language, BCP 47 (`localeInfo.locales.UI`, else `.TV`: `ru-RU`, `sr-Latn-RS`): asked
/// as the app, then as root through luna-send, within `budget` in all. Err says why there is none.
pub fn tv_locale(budget: Duration) -> Result<String, String> {
    const URI: &str = "luna://com.webos.settingsservice/getSystemSettings";
    const PAYLOAD: &str = r#"{"keys":["localeInfo"]}"#;
    let start = Instant::now();
    let why = match call(URI, PAYLOAD, budget / 2).and_then(|r| ok(&r).map(|_| r)) {
        Ok(reply) => match locale_of(&reply) {
            Some(tag) => return Ok(tag),
            None => format!("no locale in {reply}"),
        },
        Err(e) => e,
    };
    let left = budget.checked_sub(start.elapsed()).ok_or_else(|| format!("{why}; no time left for root"))?;
    // luna-send writes nothing into a pipe on this firmware; a variable takes its reply.
    let cmd = format!("r=$(luna-send -n 1 {URI} {} </dev/null 2>&1); echo \"$r\"", quote(PAYLOAD));
    let out = root_exec(&cmd, left).map_err(|e| format!("{why}; as root: {e}"))?;
    let json = out.stdout.find('{').map_or("", |i| &out.stdout[i..]);
    locale_of(json).ok_or_else(|| format!("{why}; as root: {}", out.stdout.trim()))
}

/// `locales.UI`, else `locales.TV`, of a getSystemSettings reply for `localeInfo`.
fn locale_of(reply: &str) -> Option<String> {
    let v: Value = serde_json::from_str(reply.trim()).ok()?;
    let locales = v.get("settings")?.get("localeInfo")?.get("locales")?;
    ["UI", "TV"]
        .iter()
        .find_map(|k| locales.get(*k)?.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
}

/// A shell word in single quotes.
pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_reply() {
        let r = r#"{"returnValue":true,"settings":{"localeInfo":{"locales":{"UI":"ru-RU","TV":"en-GB"}}}}"#;
        assert_eq!(locale_of(r).as_deref(), Some("ru-RU"));
        let r = r#"{"returnValue":true,"settings":{"localeInfo":{"locales":{"UI":"","TV":"en-GB"}}}}"#;
        assert_eq!(locale_of(r).as_deref(), Some("en-GB"));
        assert_eq!(locale_of(r#"{"returnValue":true,"settings":{}}"#), None);
        assert_eq!(locale_of("garbage"), None);
    }

    #[test]
    fn reply_status() {
        assert!(ok(r#"{"returnValue":true,"apps":[]}"#).is_ok());
        assert_eq!(ok(r#"{"returnValue":false,"errorText":"Denied"}"#).unwrap_err(), "Denied");
        assert!(ok("not json").is_err());
    }

    #[test]
    fn quoting() {
        assert_eq!(quote("a b"), "'a b'");
        assert_eq!(quote("it's"), r"'it'\''s'");
    }
}
