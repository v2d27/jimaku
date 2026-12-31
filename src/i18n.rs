//! English and Vietnamese texts. The window and this code share one translation file.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

const PO: &str = include_str!("../translations/vi/LC_MESSAGES/jimaku.po");
static VIETNAMESE: AtomicBool = AtomicBool::new(false);
static CATALOG: OnceLock<HashMap<String, String>> = OnceLock::new();

fn quoted(line: &str, key: &str) -> Option<String> {
    let s = line.strip_prefix(key)?.trim().strip_prefix('"')?.strip_suffix('"')?;
    Some(s.replace("\\n", "\n").replace("\\\"", "\""))
}

fn parse(po: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut id = None;
    for line in po.lines() {
        if let Some(s) = quoted(line, "msgid ") {
            id = Some(s);
        } else if let (Some(s), Some(i)) = (quoted(line, "msgstr "), id.take_if(|_| line.starts_with("msgstr "))) {
            map.insert(i, s);
        }
    }
    map
}

/// `auto` follows the language of the computer.
pub fn is_vietnamese(setting: &str) -> bool {
    match setting {
        "vi" => true,
        "en" => false,
        _ => crate::system::is_vietnamese(),
    }
}

/// Slint knows its translations only after a window was created, so this is called again then.
pub fn select(setting: &str) {
    let vi = is_vietnamese(setting);
    VIETNAMESE.store(vi, Ordering::Relaxed);
    let _ = slint::select_bundled_translation(if vi { "vi" } else { "en" });
}

pub fn active() -> bool {
    VIETNAMESE.load(Ordering::Relaxed)
}

pub fn tr(text: &str) -> String {
    if active()
        && let Some(t) = CATALOG.get_or_init(|| parse(PO)).get(text) {
            return t.clone();
        }
    text.to_string()
}

/// Translates and fills the `{}` places in order.
pub fn trf(text: &str, values: &[&str]) -> String {
    fill(&tr(text), values)
}

fn fill(text: &str, values: &[&str]) -> String {
    let mut parts = text.split("{}");
    let mut out = parts.next().unwrap_or("").to_string();
    for (i, p) in parts.enumerate() {
        out += values.get(i).copied().unwrap_or("");
        out += p;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Text literals directly after `start` in source code.
    fn literals(source: &str, start: &str) -> Vec<String> {
        source
            .split(start)
            .skip(1)
            .filter_map(|rest| {
                let mut out = String::new();
                let mut chars = rest.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => return Some(out),
                        '\\' => match chars.next()? {
                            'n' => out.push('\n'),
                            c => out.push(c),
                        },
                        c => out.push(c),
                    }
                }
                None
            })
            .collect()
    }

    #[test]
    fn everything_has_a_vietnamese_text() {
        let map = parse(PO);
        let mut texts = vec![];
        // All files, so that a new one cannot be forgotten.
        fn read(folder: &std::path::Path, kind: &str) -> Vec<String> {
            let files = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).filter(|f| !f.ends_with("i18n.rs"));
            files.flat_map(|f| match f.extension() {
                None => read(&f, kind),
                Some(e) if e == kind => vec![std::fs::read_to_string(f).unwrap()],
                _ => vec![],
            }).collect()
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for ui in &read(&root.join("ui"), "slint") {
            texts.extend(literals(ui, "@tr(\""));
        }
        for code in &read(&root.join("src"), "rs") {
            let code = code.split("#[cfg(test)]").next().unwrap();
            for start in ["tr(\"", "trf(\""] {
                texts.extend(literals(code, start));
            }
        }
        texts.sort();
        texts.dedup();
        assert!(texts.len() > 50, "the search found only {} texts", texts.len());
        let missing: Vec<_> = texts.iter().filter(|t| map.get(*t).is_none_or(|v| v.is_empty())).collect();
        assert!(missing.is_empty(), "not translated: {missing:#?}");
        for (en, vi) in &map {
            assert_eq!(en.matches("{}").count(), vi.matches("{}").count(), "places differ: {en}");
        }
    }

    #[test]
    fn fills_values_in_order() {
        assert_eq!(fill("{} of {} GB", &["1", "2"]), "1 of 2 GB");
        assert!(is_vietnamese("vi") && !is_vietnamese("en"));
    }
}
