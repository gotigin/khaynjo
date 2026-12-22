//! Food photos carried inside the app: Menu → Photo → Food photos.
//!
//! 1,459 dish photos (the old shelf's set, owner 2026-12-22), each at most
//! 400 px on its longest side as WebP (about 20 MB for all), built into the
//! program by `build.rs` from `assets/food-photos/<category>/<dish>.webp`.
//! No server, no download, no account: the same on every platform, offline.
//! Credits and licences: `assets/food-photos/SOURCES.md`.
//!
//! Nothing here makes a menu: a new shop still starts empty. A photo the
//! owner picks is written to a file and goes through the same path as one
//! picked from their device, so it becomes the shop's own photo and syncs,
//! backs up and restores like any other.
//!
//! Dish names are English. Search also finds them from a name typed in an
//! Indian script (Hindi, Marathi, Gujarati, Bengali, Punjabi, Odia, Tamil,
//! Telugu, Kannada, Malayalam …): the typed name is spelled out in Latin
//! letters and both are compared by how they sound ([`sound_key`]), so
//! "पनीर टिक्का" finds "Paneer Tikka". Category names are translated
//! (`fp_cat_*` keys), and a search matches them in the shop's language.

use std::path::{Path, PathBuf};

/// One bundled photo.
pub struct FoodPhoto {
    /// Folder name, e.g. `indian-mains`.
    pub category: &'static str,
    /// File name without `.webp`, e.g. `paneer-tikka`.
    pub slug: &'static str,
    /// The WebP file.
    pub bytes: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/food_photos.rs"));

/// Every photo, sorted by category then file name.
pub fn all() -> &'static [FoodPhoto] {
    FOOD_PHOTOS
}

/// Categories in the order the chips show them: folder and message key.
pub const CATEGORIES: &[(&str, &str)] = &[
    ("indian-mains", "fp_cat_indian_mains"),
    ("indian-breads", "fp_cat_indian_breads"),
    ("indian-rice", "fp_cat_indian_rice"),
    ("south-indian", "fp_cat_south_indian"),
    ("street-food-chaat", "fp_cat_street_food_chaat"),
    ("snacks", "fp_cat_snacks"),
    ("indo-chinese", "fp_cat_indo_chinese"),
    ("indian-sweets", "fp_cat_indian_sweets"),
    ("breakfast", "fp_cat_breakfast"),
    ("hot-beverages", "fp_cat_hot_beverages"),
    ("cold-beverages", "fp_cat_cold_beverages"),
    ("bakery-cafe", "fp_cat_bakery_cafe"),
    ("desserts", "fp_cat_desserts"),
    ("ice-cream", "fp_cat_ice_cream"),
    ("fast-food", "fp_cat_fast_food"),
    ("pizza-pasta", "fp_cat_pizza_pasta"),
    ("soups-salads", "fp_cat_soups_salads"),
    ("sides-dips", "fp_cat_sides_dips"),
    ("chinese", "fp_cat_chinese"),
    ("thai-asian", "fp_cat_thai_asian"),
    ("japanese", "fp_cat_japanese"),
    ("continental", "fp_cat_continental"),
    ("mexican", "fp_cat_mexican"),
    ("middle-eastern", "fp_cat_middle_eastern"),
    ("bar", "fp_cat_bar"),
];

/// The message key of a category folder.
pub fn category_key(folder: &str) -> Option<&'static str> {
    CATEGORIES.iter().find(|(f, _)| *f == folder).map(|(_, k)| *k)
}

/// A dish's English name from its file name: `paneer-tikka` → `Paneer
/// Tikka`, `general-tso-s-chicken` → `General Tso's Chicken`,
/// `fish-and-chips` → `Fish and Chips`.
pub fn dish_name(slug: &str) -> String {
    const SMALL: &[&str] = &["and", "with", "of", "in", "on", "a", "la", "le", "de", "du", "al", "au", "e", "con"];
    let mut out = String::new();
    for (i, word) in slug.split('-').filter(|w| !w.is_empty()).enumerate() {
        if word == "s" && i > 0 {
            out.push_str("'s");
            continue;
        }
        if i > 0 {
            out.push(' ');
        }
        if i > 0 && SMALL.contains(&word) {
            out.push_str(word);
        } else {
            let mut chars = word.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
        }
    }
    out
}

/// The photo as a file under `dir` (written the first time it is asked
/// for), so the thumb maker and the item form can read it like any picked
/// photo.
pub fn file_for(index: usize, dir: &Path) -> Result<PathBuf, String> {
    let photo = all().get(index).ok_or("Could not read that photo")?;
    let path = dir.join(format!("{}__{}.webp", photo.category, photo.slug));
    let current = std::fs::metadata(&path).is_ok_and(|m| m.len() == photo.bytes.len() as u64);
    if !current {
        std::fs::create_dir_all(dir).map_err(|e| format!("Could not read the photo: {e}"))?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, photo.bytes).map_err(|e| format!("Could not read the photo: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("Could not read the photo: {e}"))?;
    }
    Ok(path)
}

/// Photos for a search, best first. `category` (an index into
/// [`CATEGORIES`]) narrows to one category; `category_label` names a
/// category folder in the shop's language so a typed category name finds
/// its photos. A blank query lists every photo (of the category).
pub fn search(query: &str, category: Option<usize>, category_label: &dyn Fn(&str) -> String) -> Vec<usize> {
    let folder = category.and_then(|i| CATEGORIES.get(i)).map(|(f, _)| *f);
    let in_folder = |p: &FoodPhoto| folder.is_none_or(|f| p.category == f);
    let q = query.trim();
    if q.is_empty() {
        // In the chips' order (Indian dishes first), then by name.
        let mut list: Vec<usize> = (0..all().len()).filter(|&i| in_folder(&all()[i])).collect();
        list.sort_by_key(|&i| (CATEGORIES.iter().position(|(f, _)| *f == all()[i].category), i));
        return list;
    }
    let q_sound = sound_key(&romanize(q));
    let mut hits: Vec<(u8, String, usize)> = all()
        .iter()
        .enumerate()
        .filter(|(_, p)| in_folder(p))
        .filter_map(|(i, p)| {
            let name = dish_name(p.slug);
            let by_name = crate::menu_images::match_rank(&name, q);
            let by_sound = if q_sound.chars().count() >= 2 {
                // Only a whole name or a word's start: a sound key is short,
                // and inside a word it would match nearly anything.
                crate::menu_images::match_rank(&sound_key(&name), &q_sound)
                    .filter(|r| *r <= 2)
                    .map(|r| r + 5)
            } else {
                None
            };
            let by_category = crate::menu_images::match_rank(&category_label(p.category), q)
                .or_else(|| crate::menu_images::match_rank(&p.category.replace('-', " "), q))
                .map(|r| r + 10);
            let rank = by_name.or(by_sound).or(by_category)?;
            Some((rank, name, i))
        })
        .collect();
    hits.sort();
    hits.into_iter().map(|(_, _, i)| i).collect()
}

/// Latin letters for text in an Indian (Brahmic) script; other text is
/// kept as it is. The scripts share one layout (Unicode gave each the same
/// offsets), so one table reads them all: a consonant carries `a` unless a
/// vowel sign or virama follows, and a word's last inherent `a` is dropped
/// the way it is spoken ("पनीर" → "panir").
pub fn romanize(text: &str) -> String {
    let mut out = String::new();
    // Whether the last letter out is a consonant's inherent `a`.
    let mut inherent = false;
    let end_word = |out: &mut String, inherent: &mut bool| {
        if *inherent {
            out.pop();
        }
        *inherent = false;
    };
    for c in text.chars() {
        let Some(off) = brahmic_offset(c) else {
            if !c.is_alphanumeric() {
                end_word(&mut out, &mut inherent);
            } else {
                inherent = false;
            }
            out.push(c);
            continue;
        };
        match off {
            // Consonants.
            0x15..=0x39 | 0x58..=0x5F | 0x7A..=0x7F if consonant(off).is_some() => {
                out.push_str(consonant(off).unwrap_or(""));
                out.push('a');
                inherent = true;
            }
            // Vowel signs replace the inherent `a`.
            0x3E..=0x4C | 0x62 | 0x63 => {
                if inherent {
                    out.pop();
                }
                out.push_str(vowel(off));
                inherent = false;
            }
            // Virama: no vowel.
            0x4D => {
                if inherent {
                    out.pop();
                }
                inherent = false;
            }
            // Independent vowels.
            0x05..=0x14 | 0x60 | 0x61 => {
                out.push_str(vowel(off));
                inherent = false;
            }
            // Candrabindu, anusvara, tippi: a nasal.
            0x01 | 0x02 | 0x70 => {
                out.push('n');
                inherent = false;
            }
            0x03 => {
                out.push('h');
                inherent = false;
            }
            0x66..=0x6F => {
                end_word(&mut out, &mut inherent);
                out.push(char::from(b'0' + (off - 0x66) as u8));
            }
            // Nukta, addak, stress marks: nothing to say.
            _ => {}
        }
    }
    end_word(&mut out, &mut inherent);
    out
}

/// Offset of `c` inside its Brahmic block (Devanagari … Malayalam).
fn brahmic_offset(c: char) -> Option<u32> {
    let u = c as u32;
    (0x0900..=0x0D7F).contains(&u).then_some(u & 0x7F)
}

fn consonant(off: u32) -> Option<&'static str> {
    Some(match off {
        0x15 => "k",
        0x16 => "kh",
        0x17 => "g",
        0x18 => "gh",
        0x19 => "n",
        0x1A => "ch",
        0x1B => "chh",
        0x1C => "j",
        0x1D => "jh",
        0x1E => "n",
        0x1F => "t",
        0x20 => "th",
        0x21 => "d",
        0x22 => "dh",
        0x23 => "n",
        0x24 => "t",
        0x25 => "th",
        0x26 => "d",
        0x27 => "dh",
        0x28 | 0x29 => "n",
        0x2A => "p",
        0x2B => "ph",
        0x2C => "b",
        0x2D => "bh",
        0x2E => "m",
        0x2F => "y",
        0x30 | 0x31 => "r",
        0x32..=0x34 => "l",
        0x35 => "v",
        0x36 | 0x37 => "sh",
        0x38 => "s",
        0x39 => "h",
        0x58 => "k",
        0x59 => "kh",
        0x5A => "g",
        0x5B => "z",
        0x5C => "r",
        0x5D => "rh",
        0x5E => "f",
        0x5F => "y",
        // Malayalam chillu letters.
        0x7A | 0x7B => "n",
        0x7C => "r",
        0x7D | 0x7E => "l",
        0x7F => "k",
        _ => return None,
    })
}

fn vowel(off: u32) -> &'static str {
    match off {
        0x05 => "a",
        0x06 | 0x3E => "aa",
        0x07 | 0x3F => "i",
        0x08 | 0x40 => "ee",
        0x09 | 0x41 => "u",
        0x0A | 0x42 => "oo",
        0x0B | 0x43 | 0x60 | 0x44 => "ri",
        0x0C | 0x61 | 0x62 | 0x63 => "li",
        0x0D..=0x0F | 0x45..=0x47 => "e",
        0x10 | 0x48 => "ai",
        0x11..=0x13 | 0x49..=0x4B => "o",
        0x14 | 0x4C => "au",
        _ => "",
    }
}

/// How a Latin-letter name sounds, roughly: the same key for the usual
/// ways a dish name is spelled ("paneer"/"panir", "biryani"/"birayani",
/// "tandoori"/"tanduri", "chicken"/"chikan").
pub fn sound_key(text: &str) -> String {
    let lower: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    lower
        .split_whitespace()
        .map(sound_word)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn sound_word(word: &str) -> String {
    let mut w = word.to_string();
    for (from, to) in [
        ("ck", "k"),
        ("q", "k"),
        ("x", "ks"),
        ("ph", "f"),
        ("w", "v"),
        ("z", "j"),
        ("ee", "i"),
        ("ii", "i"),
        ("oo", "u"),
        ("uu", "u"),
        ("aa", "a"),
        ("ou", "u"),
    ] {
        w = w.replace(from, to);
    }
    // An `h` after a consonant only breathes it (kh, bh, sh, th, chh).
    let mut out: Vec<char> = Vec::new();
    for c in w.chars() {
        let after_consonant = out.last().is_some_and(|p| p.is_ascii_alphabetic() && !"aeiouh".contains(*p));
        if c == 'h' && after_consonant {
            continue;
        }
        // Doubled letters read as one (tikka, rasgulla).
        if out.last() == Some(&c) {
            continue;
        }
        out.push(c);
    }
    // `a` and `e` inside a word are the vowels spellings disagree on most:
    // drop them, unless that leaves too little to tell words apart.
    let squeezed: Vec<char> = out
        .iter()
        .enumerate()
        .filter(|(i, c)| *i == 0 || !matches!(c, 'a' | 'e'))
        .map(|(_, c)| *c)
        .collect();
    let mut kept: Vec<char> = if squeezed.len() >= 3 { squeezed } else { out };
    kept.dedup();
    kept.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_photo_is_a_known_category_and_a_webp() {
        assert!(all().len() > 1400, "only {} food photos", all().len());
        let total: usize = all().iter().map(|p| p.bytes.len()).sum();
        assert!(total < 21_000_000, "food photos take {total} bytes; the owner's budget is about 20 MB");
        for p in all() {
            assert!(category_key(p.category).is_some(), "{} has no category key", p.category);
            assert!(p.bytes.len() > 12 && &p.bytes[0..4] == b"RIFF" && &p.bytes[8..12] == b"WEBP", "{}", p.slug);
            assert!(crate::menu_images::is_shelf_rel_path(&format!("{}/{}.webp", p.category, p.slug)));
        }
        for (folder, _) in CATEGORIES {
            assert!(all().iter().any(|p| p.category == *folder), "{folder} is empty");
        }
    }

    #[test]
    fn a_photo_decodes_and_fits_the_budgeted_size() {
        let p = &all()[0];
        let img = image::load_from_memory(p.bytes).expect("decode");
        assert!(img.width().max(img.height()) <= 400);
    }

    #[test]
    fn names_read_as_dish_names() {
        assert_eq!(dish_name("paneer-tikka"), "Paneer Tikka");
        assert_eq!(dish_name("general-tso-s-chicken"), "General Tso's Chicken");
        assert_eq!(dish_name("fish-and-chips"), "Fish and Chips");
    }

    fn names(hits: &[usize]) -> Vec<String> {
        hits.iter().map(|&i| dish_name(all()[i].slug)).collect()
    }

    #[test]
    fn search_finds_by_name_and_blank_lists_the_category() {
        let none = |_: &str| String::new();
        let hits = names(&search("paneer tikka", None, &none));
        assert!(hits.first().is_some_and(|n| n.starts_with("Paneer Tikka")), "{hits:?}");
        let breads = CATEGORIES.iter().position(|(f, _)| *f == "indian-breads").unwrap();
        let everything = search("", None, &none);
        assert_eq!(everything.len(), all().len());
        assert_eq!(all()[everything[0]].category, CATEGORIES[0].0, "a blank search starts with the first chip");
        let all_breads = search("", Some(breads), &none);
        assert!(!all_breads.is_empty());
        assert!(all_breads.iter().all(|&i| all()[i].category == "indian-breads"));
        assert!(search("zzzzqqq", None, &none).is_empty());
    }

    #[test]
    fn a_name_in_an_indian_script_finds_the_english_photo() {
        let none = |_: &str| String::new();
        for (typed, want) in [
            ("पनीर टिक्का", "Paneer Tikka"),
            ("चिकन बिरयानी", "Chicken Biryani"),
            ("मसाला डोसा", "Masala Dosa"),
            ("ગુલાબ જામુન", "Gulab Jamun"),
            ("समोसा", "Samosa"),
            ("পনির টিক্কা", "Paneer Tikka"),
            ("ਦਾਲ ਮਖਨੀ", "Dal Makhani"),
        ] {
            let hits = names(&search(typed, None, &none));
            assert!(
                hits.iter().take(8).any(|n| n.contains(want)),
                "{typed} ({}) should find {want}: {hits:?}",
                romanize(typed)
            );
        }
    }

    #[test]
    fn a_category_name_in_the_shops_language_finds_its_photos() {
        let hindi = |folder: &str| if folder == "indian-sweets" { "भारतीय मिठाइयाँ".to_string() } else { String::new() };
        let hits = search("मिठाइयाँ", None, &hindi);
        assert!(!hits.is_empty());
        assert!(hits.iter().all(|&i| all()[i].category == "indian-sweets"));
    }

    #[test]
    fn romanize_reads_hindi_as_spoken() {
        assert_eq!(romanize("पनीर"), "paneer");
        assert_eq!(sound_key(&romanize("पनीर")), sound_key("Paneer"));
        assert_eq!(sound_key(&romanize("तंदूरी")), sound_key("Tandoori"));
        assert_eq!(romanize("Paneer"), "Paneer");
    }

    #[test]
    fn a_photo_file_is_written_once_and_kept() {
        let dir = crate::test_dirs::run_root().join("food-photo-file");
        let path = file_for(0, &dir).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), all()[0].bytes);
        assert_eq!(file_for(0, &dir).unwrap(), path);
    }
}
