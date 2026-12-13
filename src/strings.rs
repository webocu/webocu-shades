//! The words on screen in the app's languages (strings::LANGS), from assets/strings.tsv: a header
//! `key en ru …`, then a row per key with a cell per language, edited by hand (tab-separated; `\n` is a
//! line break). An empty cell reads as English, a missing key as the key itself.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// The app's languages, in the table's column order; English (0) is the fallback.
pub const LANGS: &[&str] = &["en", "ru", "de", "es", "fr", "pl", "sr", "uk"];

static LANG: AtomicUsize = AtomicUsize::new(0);

const TSV: &str = include_str!("../assets/strings.tsv");

/// key -> one cell per column of the header (`key en ru …`); an empty cell has no translation.
fn table() -> &'static HashMap<&'static str, Vec<&'static str>> {
    static T: OnceLock<HashMap<&'static str, Vec<&'static str>>> = OnceLock::new();
    T.get_or_init(|| {
        let mut lines = TSV.lines();
        let cols: Vec<&str> = lines.next().unwrap_or("").split('\t').skip(1).collect();
        debug_assert_eq!(cols, LANGS, "assets/strings.tsv: the header and LANGS differ");
        lines
            .filter_map(|l| {
                let mut f = l.split('\t');
                Some((f.next()?, f.collect()))
            })
            .collect()
    })
}

/// Switches the language; a code the app has no column for gives English.
pub fn set_language(code: &str) {
    LANG.store(column(code), Ordering::Relaxed);
}

fn column(code: &str) -> usize {
    LANGS.iter().position(|l| *l == code).unwrap_or(0)
}

/// The app's language for a TV locale (BCP 47, as `localeInfo` gives it: `ru-RU`, `sr-Latn-RS`):
/// its language subtag if the app has it, else English.
pub fn from_locale(tag: &str) -> &'static str {
    let lang = tag.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    LANGS[column(&lang)]
}

/// The text of `key` in the current language.
pub fn t(key: &str) -> String {
    lookup(key, LANG.load(Ordering::Relaxed))
}

/// The cell of the column, else English, else the key itself.
fn lookup(key: &str, col: usize) -> String {
    let Some(row) = table().get(key) else { return key.to_string() };
    let cell = row.get(col).filter(|s| !s.is_empty()).or(row.first()).copied().unwrap_or(key);
    cell.replace("\\n", "\n")
}

/// The text of `key` with `{name}`-style placeholders filled in.
pub fn tf(key: &str, args: &[(&str, &str)]) -> String {
    args.iter().fold(t(key), |s, (k, v)| s.replace(&format!("{{{k}}}"), v))
}

/// Seconds as a setting holds them ("0.3"): "0.3 s", "0,3 с".
pub fn seconds(value: &str) -> String {
    let n = if t("unit.decimal") == "," { value.replace('.', ",") } else { value.to_string() };
    tf("unit.sec", &[("n", &n)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locales() {
        assert_eq!(from_locale("ru-RU"), "ru");
        assert_eq!(from_locale("sr-Latn-RS"), "sr");
        assert_eq!(from_locale("uk-UA"), "uk");
        assert_eq!(from_locale("de-AT"), "de");
        assert_eq!(from_locale("ES-mx"), "es");
        assert_eq!(from_locale("pt-BR"), "en");
        assert_eq!(from_locale(""), "en");
    }

    #[test]
    fn every_row_has_english_and_a_cell_per_language() {
        assert_eq!(TSV.lines().next().unwrap().split('\t').skip(1).collect::<Vec<_>>(), LANGS);
        for (key, row) in table() {
            assert_eq!(row.len(), LANGS.len(), "{key}");
            assert!(!row[0].is_empty(), "{key} has no English");
        }
    }

    // The language is global; these tests leave it alone (others run in parallel and read it).
    #[test]
    fn lookups() {
        let col = |code| column(code);
        assert_eq!(lookup("tile.dim", col("en")), "Dimming");
        assert_eq!(lookup("tile.dim", col("ru")), "Затемнение");
        assert_eq!(lookup("no.such.key", col("ru")), "no.such.key");
        assert_eq!(lookup("app.title", col("uk")), "Shades", "the name in every language");
    }
}
