//! The app's log: one line per event, milliseconds since start. On the TV it goes to
//! /tmp/webocu-shades.log inside the app's jail (root reads it at
//! /var/palm/jail/<app id>/tmp/, `make tv-log`); in the simulator to stderr.

use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();
static FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);

pub fn to_file(path: &str) {
    START.get_or_init(Instant::now);
    let file = std::fs::OpenOptions::new().create(true).append(true).open(path);
    if let Ok(f) = file {
        *FILE.lock().unwrap() = Some(f);
    }
}

pub fn line(msg: &str) {
    let ms = START.get_or_init(Instant::now).elapsed().as_millis();
    let text = format!("{ms:>7} {msg}\n");
    let mut file = FILE.lock().unwrap();
    match file.as_mut() {
        Some(f) => {
            let _ = f.write_all(text.as_bytes());
        }
        None => eprint!("{text}"),
    }
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::log::line(&format!($($arg)*)) };
}
