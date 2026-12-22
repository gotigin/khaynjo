//! Menu item / party thumb helpers for Khaynjo, and the search ranking the
//! item and category pickers use.
//!
//! When a name is set and no photo is chosen, UI shows **name initials**:
//! - one word → first two letters (`Dosa` → `DO`)
//! - two+ words → first letter of the first two (`Masala Dosa` → `MD`)
//!
//! Templates (the public photo shelf, starter menus, client packs) were
//! removed on 2026-12-21: a shop's photos are its own.

use std::path::{Path, PathBuf};

/// Initials for a missing photo when `name` is non-empty.
///
/// Empty / whitespace-only names yield `""` (caller shows no avatar text).
pub fn name_initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().filter(|w| !w.is_empty()).collect();
    match words.as_slice() {
        [] => String::new(),
        [one] => {
            let mut chars = one.chars();
            let a = chars.next().map(char_upper).unwrap_or_default();
            let b = chars.next().map(char_upper).unwrap_or_default();
            format!("{a}{b}")
        }
        [first, second, ..] => {
            let a = first.chars().next().map(char_upper).unwrap_or_default();
            let b = second.chars().next().map(char_upper).unwrap_or_default();
            format!("{a}{b}")
        }
    }
}

fn char_upper(c: char) -> String {
    c.to_uppercase().collect()
}

pub fn describe_image(key: Option<&str>, name: &str) -> String {
    if has_photo_key(key) {
        return "Custom photo".into();
    }
    let initials = name_initials(name);
    if initials.is_empty() {
        "No image — type a name for initials, or pick a photo".into()
    } else {
        format!("Image: {initials} (from name)")
    }
}

/// True when `key` points at a real photo (file or pending pick).
pub fn has_photo_key(key: Option<&str>) -> bool {
    match key {
        None | Some("") => false,
        Some(k) if k.starts_with("pending_custom:") => true,
        Some(k) if k.starts_with("custom:") => true,
        Some(_) => false,
    }
}

/// Resolve a custom photo path. A `shelf:` key (a photo of the removed
/// template shelf, referenced rather than copied) resolves into the shelf
/// cache an older install downloaded, until `Store::materialize_shelf_photos`
/// copies it into the shop's own photos.
pub fn resolve_image_path(key: Option<&str>, _name: &str, _dir: &Path) -> PathBuf {
    match key {
        Some(k) if k.starts_with(SHELF_KEY_PREFIX) => legacy_shelf_root()
            .map(|root| root.join(k.trim_start_matches(SHELF_KEY_PREFIX)))
            .unwrap_or_default(),
        Some(k) if k.starts_with("custom:") => PathBuf::from(k.trim_start_matches("custom:")),
        Some(k) if k.starts_with("pending_custom:") => {
            PathBuf::from(k.trim_start_matches("pending_custom:"))
        }
        _ => PathBuf::new(),
    }
}

/// Image keys of the removed template shelf: `shelf:<folder>/<file>`.
/// Only shops set up before 2026-12-21 still hold them.
pub const SHELF_KEY_PREFIX: &str = "shelf:";

/// A shelf path as `shelf:` keys hold it (`folder/file.webp`): plain
/// lower-case names, one folder deep, nothing that could leave the folder.
pub fn is_shelf_rel_path(rel: &str) -> bool {
    let mut parts = rel.split('/');
    let (Some(folder), Some(file), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let plain = |s: &str| {
        !s.is_empty()
            && !s.starts_with('.')
            && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
    };
    plain(folder) && plain(file) && file.ends_with(".webp")
}

/// Where an older install kept the shelf photos it downloaded or extracted,
/// or an older package shipped beside the program.
fn legacy_shelf_root() -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(base) = crate::store::data_dir() {
        roots.push(base.join("catalogue").join("public").join("items"));
        roots.push(base.join("assets").join("items"));
    }
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        roots.push(exe_dir.join("assets").join("items"));
        if let Some(up) = exe_dir.parent() {
            roots.push(up.join("assets").join("items"));
        }
    }
    roots.into_iter().find(|p| p.is_dir())
}

fn fold(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// How well `text` answers `query` — lower is better, `None` is no match.
/// Case- and spacing-insensitive: 0 exact, 1 starts with it, 2 a word starts
/// with it, 3 contains it, 4 contains every typed word (any order).
pub fn match_rank(text: &str, query: &str) -> Option<u8> {
    let q = fold(query);
    if q.is_empty() {
        return None;
    }
    let t = fold(text);
    if t == q {
        Some(0)
    } else if t.starts_with(&q) {
        Some(1)
    } else if t.split(' ').any(|w| w.starts_with(&q)) {
        Some(2)
    } else if t.contains(&q) {
        Some(3)
    } else if q.split(' ').all(|w| t.contains(w)) {
        Some(4)
    } else {
        None
    }
}

/// How well a menu item answers a typed search, names first (owner
/// 2026-11-14): a name match ranks 0–4 ([`match_rank`]); an item matched
/// only by an alias or its dish group ranks after every name match (10–14).
/// One exception, also the owner's (2026-10-25): a short code typed exactly
/// (an alias equal to the whole query, "101") is a direct pick and leads
/// with the exact names. `None` = no handle matches.
pub fn name_then_alias_rank(p: &crate::domain::Product, query: &str) -> Option<u8> {
    let name = match_rank(&p.name, query);
    if name == Some(0) || p.aliases().iter().any(|a| match_rank(a, query) == Some(0)) {
        return Some(0);
    }
    if let Some(r) = name {
        return Some(r);
    }
    let group = (!p.group_name.is_empty())
        .then(|| match_rank(&p.group_name, query))
        .flatten();
    let alias = p
        .aliases()
        .iter()
        .filter_map(|a| match_rank(a, query))
        .min();
    alias.into_iter().chain(group).min().map(|r| r + 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Owner 2026-11-14: search looks at real names and aliases, and shows
    /// the name matches first, then the alias-only ones.
    #[test]
    fn search_ranks_name_matches_before_alias_matches() {
        use crate::domain::{Money, Product};
        let mut by_name = Product::new_basic("a", "Tandoori Roti", Money(2000));
        let mut by_alias = Product::new_basic("b", "ચીકન તંદુરી", Money(15000));
        by_alias.aliases_json = r#"["Chicken Tandoori"]"#.into();
        let name_rank = name_then_alias_rank(&by_name, "tandoori").unwrap();
        let alias_rank = name_then_alias_rank(&by_alias, "tandoori").unwrap();
        assert!(name_rank < alias_rank, "name {name_rank} must rank before alias {alias_rank}");
        assert!(name_then_alias_rank(&by_alias, "chicken").is_some(), "the alias alone finds it");
        assert!(name_then_alias_rank(&by_alias, "ચીકન").is_some(), "the real name finds it");
        assert_eq!(name_then_alias_rank(&by_name, "paneer"), None);
        by_name.group_name = "Breads".into();
        assert!(name_then_alias_rank(&by_name, "breads").unwrap() >= 10, "group only = after names");
        // A short code typed exactly is a direct pick: it leads even a name
        // that merely contains it ("Dosa 1012 Special").
        let mut coded = Product::new_basic("c", "Masala Dosa", Money(9000));
        coded.aliases_json = r#"["101"]"#.into();
        let contains = Product::new_basic("d", "Dosa 1012 Special", Money(12000));
        assert_eq!(name_then_alias_rank(&coded, "101"), Some(0));
        assert!(name_then_alias_rank(&contains, "101").unwrap() > 0);
    }

    #[test]
    fn match_rank_orders_exact_prefix_word_substring_words() {
        assert_eq!(match_rank("Masala Dosa", "masala  dosa"), Some(0));
        assert_eq!(match_rank("Masala Dosa", "MAS"), Some(1));
        assert_eq!(match_rank("Masala Dosa", "dos"), Some(2));
        assert_eq!(match_rank("Masala Dosa", "sala"), Some(3));
        assert_eq!(match_rank("Chicken Biryani", "biryani chicken"), Some(4));
        assert_eq!(match_rank("Masala Dosa", "idli"), None);
        assert_eq!(match_rank("Masala Dosa", "   "), None);
    }

    #[test]
    fn initials_one_word_uses_two_letters() {
        assert_eq!(name_initials("Express"), "EX");
        assert_eq!(name_initials("a"), "A");
        assert_eq!(name_initials("  tea  "), "TE");
    }

    #[test]
    fn initials_two_words_use_first_letters() {
        assert_eq!(name_initials("Masala Dosa"), "MD");
        assert_eq!(name_initials("masala  dosa"), "MD");
    }

    #[test]
    fn initials_empty_name() {
        assert_eq!(name_initials(""), "");
        assert_eq!(name_initials("   "), "");
    }

    #[test]
    fn only_custom_keys_count_as_photos() {
        assert!(!has_photo_key(None));
        assert!(!has_photo_key(Some("chicken")));
        assert!(has_photo_key(Some("custom:/tmp/x.webp")));
    }
}
