//! Offline snapshot of better-lyrics/themes. Only supported style values
//! are bundled. CSS, scripts, remote fonts and shaders are never loaded.
use crate::{import_theme::Style, theme::Theme};
use std::sync::LazyLock;

#[derive(serde::Deserialize)]
pub struct Entry {
    pub id: &'static str,
    pub title: &'static str,
    pub by: &'static str,
    pub version: &'static str,
    pub repo: &'static str,
    pub style: Option<Style>,
}

impl Entry {
    pub fn native(&self) -> Option<Theme> {
        Theme::from_store_id(self.id)
    }
    pub fn matches(&self, query: &str) -> bool {
        [self.title, self.by, self.id]
            .iter()
            .any(|s| s.to_lowercase().contains(query))
    }
}

pub static ENTRIES: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/better-lyrics.json"))
        .expect("bundled Better Lyrics catalog")
});

pub fn find(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_has_unique_entries_and_valid_native_choices() {
        let mut seen = std::collections::HashSet::new();
        assert_eq!(ENTRIES.len(), 32);
        for item in ENTRIES.iter() {
            assert!(seen.insert(item.id));
            assert!(!item.title.is_empty() && !item.by.is_empty());
            assert!(item.repo.contains('/'));
            if let Some(theme) = item.native() {
                assert!(Theme::OFFERED.contains(&theme));
                assert!(item.style.is_none());
            }
            assert_ne!(item.style, Some(Style::default()));
        }
        assert_eq!(ENTRIES.iter().filter(|e| e.native().is_some()).count(), 4);
        assert!(find("dynamic-background").unwrap().matches("cheng"));
    }
}
