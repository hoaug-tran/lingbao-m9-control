// SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
// SPDX-License-Identifier: Apache-2.0

//! English source text is the key. `vi.json` and `zh.json` hold the translations.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fmt::Display,
    sync::{
        LazyLock,
        atomic::{AtomicU8, Ordering},
    },
};

type Catalog = LazyLock<HashMap<String, String>>;
static VIETNAMESE: Catalog = LazyLock::new(|| parse(include_str!("vi.json")));
static CHINESE: Catalog = LazyLock::new(|| parse(include_str!("zh.json")));
static CURRENT: AtomicU8 = AtomicU8::new(Language::English as u8);

fn parse(json: &str) -> HashMap<String, String> {
    serde_json::from_str(json).expect("the tests check every catalog")
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Language {
    #[default]
    English,
    Vietnamese,
    Chinese,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::English, Self::Vietnamese, Self::Chinese];
    /// Each language is always named in itself.
    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Vietnamese => "Tiếng Việt",
            Self::Chinese => "简体中文",
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Vietnamese => "vi",
            Self::Chinese => "zh",
        }
    }
    fn catalog(self) -> Option<&'static HashMap<String, String>> {
        match self {
            Self::English => None,
            Self::Vietnamese => Some(&VIETNAMESE),
            Self::Chinese => Some(&CHINESE),
        }
    }
}

pub fn set_language(language: Language) {
    CURRENT.store(language as u8, Ordering::Relaxed);
}
pub fn language() -> Language {
    let current = CURRENT.load(Ordering::Relaxed);
    Language::ALL.into_iter().find(|l| *l as u8 == current).unwrap_or_default()
}

/// Text in the current language. A missing entry falls back to the English source text.
pub fn tr(text: &'static str) -> &'static str {
    language().catalog().and_then(|c| c.get(text)).map_or(text, String::as_str)
}

/// Replace each `{}` in order.
pub fn fill(template: &str, values: &[&dyn Display]) -> String {
    let mut parts = template.split("{}");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for (i, part) in parts.enumerate() {
        if let Some(value) = values.get(i) {
            out += &value.to_string();
        }
        out += part;
    }
    out
}

/// `tr` with values: `trf!("About {} left", time)`.
#[macro_export]
macro_rules! trf {
    ($text:literal, $($value:expr),+ $(,)?) => {
        $crate::fill($crate::tr($text), &[$(&$value as &dyn ::std::fmt::Display),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, fs, path::Path};

    /// Every string literal, skipping comments, char literals and test modules.
    fn literals(source: &str) -> Vec<String> {
        let source = source.split("#[cfg(test)]\nmod").next().unwrap().split("\n#[test]").next().unwrap();
        let mut out = Vec::new();
        for line in source.lines().filter(|l| !l.trim_start().starts_with("//")) {
            let mut chars = line.chars();
            let mut previous = ' ';
            while let Some(c) = chars.next() {
                if c == '"' && previous != '\'' {
                    let mut text = String::new();
                    while let Some(c) = chars.next() {
                        match c {
                            '"' => break,
                            '\\' => text.extend(chars.next()),
                            _ => text.push(c),
                        }
                    }
                    out.push(text);
                }
                previous = c;
            }
        }
        out
    }
    /// Text written straight into a `tr` or `trf!` call.
    fn requested(source: &str) -> Vec<String> {
        let flat = source.split_whitespace().collect::<Vec<_>>().join(" ").replace("( \"", "(\"");
        ["tr(\"", "trf!(\""]
            .iter()
            .flat_map(|call| {
                flat.split(call)
                    .skip(1)
                    .filter_map(|rest| rest.split('"').next().map(Into::into))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
    fn scan(dir: &Path, read: fn(&str) -> Vec<String>, out: &mut BTreeSet<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                scan(&path, read, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.extend(read(&fs::read_to_string(&path).unwrap().replace("\r\n", "\n")));
            }
        }
    }

    #[test]
    fn catalogs_match_the_source() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let (mut written, mut asked) = (BTreeSet::new(), BTreeSet::new());
        for name in ["lingbao-app", "lingbao-core", "lingbao-device", "lingbao-protocol"] {
            scan(&crates.join(name).join("src"), literals, &mut written);
            scan(&crates.join(name).join("src"), requested, &mut asked);
        }
        for catalog in [&*VIETNAMESE, &*CHINESE] {
            let missing: Vec<_> = asked.iter().filter(|text| !catalog.contains_key(*text)).collect();
            assert!(missing.is_empty(), "missing: {missing:#?}");
            let unused: Vec<_> = catalog.keys().filter(|key| !written.contains(*key)).collect();
            assert!(unused.is_empty(), "unused: {unused:#?}");
            for (key, text) in catalog.iter() {
                assert_eq!(key.matches("{}").count(), text.matches("{}").count(), "{key}");
                assert!(
                    !text.is_empty() && !text.contains(['\u{2014}', '\u{2013}', '\u{2026}', '\u{b7}', '\u{2192}', '\u{2022}', '!']),
                    "{text}"
                );
            }
        }
        let keys = |catalog: &HashMap<String, String>| catalog.keys().cloned().collect::<BTreeSet<_>>();
        assert_eq!(keys(&VIETNAMESE), keys(&CHINESE));
    }

    #[test]
    fn switches_language_and_falls_back() {
        set_language(Language::Chinese);
        assert_eq!((tr("Battery"), tr("no such text")), ("电池", "no such text"));
        set_language(Language::Vietnamese);
        assert_eq!(trf!("{} min", 3), "3 phút");
        set_language(Language::English);
        assert_eq!(tr("Battery"), "Battery");
    }

    #[test]
    fn fills_in_order() {
        assert_eq!(fill("{} of {}", &[&3, &"a"]), "3 of a");
    }
}
