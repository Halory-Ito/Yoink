use fontdb::Database;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    sync::OnceLock,
};

#[derive(Debug, Clone, Serialize)]
pub struct SystemFont {
    pub family: String,
    pub localized: BTreeMap<String, String>,
}

static CACHE: OnceLock<Vec<SystemFont>> = OnceLock::new();

fn language_tag(lang: fontdb::Language) -> Option<&'static str> {
    let debug = format!("{lang:?}");
    if debug.starts_with("Chinese_PeoplesRepublicOfChina") || debug.starts_with("Chinese_Singapore")
    {
        return Some("zh-CN");
    }
    if debug.starts_with("Chinese_") {
        return Some("zh-TW");
    }
    if debug.starts_with("Japanese") {
        return Some("ja");
    }
    if debug.starts_with("Korean") {
        return Some("ko");
    }
    if debug.starts_with("English") {
        return Some("en");
    }
    None
}

fn scan_system_fonts() -> Vec<SystemFont> {
    let mut db = Database::new();
    db.load_system_fonts();

    let mut by_family: HashMap<String, SystemFont> = HashMap::new();
    for face in db.faces() {
        let names: Vec<(&str, Option<&'static str>)> = face
            .families
            .iter()
            .map(|(name, lang)| (name.trim(), language_tag(*lang)))
            .filter(|(name, _)| !name.is_empty() && !name.starts_with('@'))
            .collect();
        if names.is_empty() {
            continue;
        }
        let primary = names
            .iter()
            .find(|(_, tag)| *tag == Some("en"))
            .or_else(|| names.first())
            .map(|(name, _)| (*name).to_owned())
            .unwrap();

        let key = primary.to_ascii_lowercase();
        let entry = by_family.entry(key).or_insert_with(|| SystemFont {
            family: primary.clone(),
            localized: BTreeMap::new(),
        });
        for (name, tag) in names {
            if let Some(tag) = tag {
                entry
                    .localized
                    .entry(tag.to_owned())
                    .or_insert_with(|| name.to_owned());
            }
        }
    }

    let mut fonts: Vec<SystemFont> = by_family.into_values().collect();
    fonts.sort_by(|a, b| {
        a.family
            .to_ascii_lowercase()
            .cmp(&b.family.to_ascii_lowercase())
    });
    fonts
}

pub fn list() -> &'static [SystemFont] {
    CACHE.get_or_init(scan_system_fonts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_installed_system_fonts_without_vertical_variants() {
        let fonts = list();
        assert!(!fonts.is_empty(), "expected at least one installed font");
        assert!(fonts.iter().all(|f| !f.family.starts_with('@')));
    }
}
