//! Messages written in English in code and shown in the person's language
//! (`shown_message`, the `msg_*` keys), and the guard that keeps new
//! English-only messages out (L6 in docs/PRODUCTION_READINESS.md).

use super::*;
use crate::snack::{classify, SnackKind};

/// `msg_*` keys of `en()`, read from locale.rs, with their English.
fn message_keys() -> Vec<(&'static str, String)> {
    let src = include_str!("locale.rs");
    let start = src.find("fn en(key: &str) -> String {").expect("en() in locale.rs");
    let end = start + src[start..].find("        _ => key,").expect("en() fallback arm");
    src[start..end]
        .lines()
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix("\"msg_")?;
            let (tail, after) = rest.split_once('"')?;
            after.trim_start().starts_with("=>").then_some(())?;
            let key: &'static str = &line.trim_start()[1..1 + 4 + tail.len()];
            Some((key, en(key)))
        })
        .collect()
}

#[test]
fn a_message_reads_as_its_template_with_values_carried_over() {
    let parts = parts_of("Wrong PIN for {who} — {left} tries left");
    assert_eq!(
        hole_values(&parts, "Wrong PIN for Ahmed · Cashier · #ab12 — 4 tries left"),
        Some(vec!["Ahmed · Cashier · #ab12", "4"])
    );
    assert_eq!(hole_values(&parts, "Wrong PIN for Ahmed — 4 tries"), None);
    // A leading hole takes everything up to the fixed words that end it.
    let parts = parts_of("{error} — and this person has not signed in on this device before");
    assert_eq!(
        hole_values(&parts, "Offline — try later — and this person has not signed in on this device before"),
        Some(vec!["Offline — try later"])
    );
    // Two holes side by side cannot be told apart: never a match.
    assert_eq!(hole_values(&parts_of("{a}{b} left"), "12 left"), None);
    // A brace that is not a plain name stays text.
    assert_eq!(hole_values(&parts_of("Use {x:?} now"), "Use {x:?} now"), Some(vec![]));
    // Filling is one pass: a value that looks like a hole stays as typed.
    assert_eq!(
        fill("{who}: {left}", &[("who", "{left}".into()), ("left", "3".into())]),
        "{left}: 3"
    );
    assert_eq!(fill("{who} — {other}", &[("who", "A".into())]), "A — {other}");
}

#[test]
fn english_is_shown_as_it_was_written() {
    for msg in ["Cart is empty", "Wrong Owner PIN — 2 tries left", "", "anything at all"] {
        let shown = shown_message("en", msg);
        assert_eq!((shown.english.as_str(), shown.text.as_str()), (msg, msg));
    }
}

/// The point of it all: in Hindi the Lock screen's wrong-PIN line reads in
/// Hindi and is still an error (red, and shown while the screen is locked —
/// an Info toast is not).
#[test]
fn a_wrong_pin_reads_in_the_persons_language_and_stays_an_error() {
    let msg = "Wrong Owner PIN — 2 tries left";
    let shown = shown_message("hi", msg);
    assert_eq!(shown.english, msg);
    assert_eq!(shown.text, t("hi", "msg_wrong_owner_pin").replace("{left}", "2"));
    assert_ne!(shown.text, msg, "not left in English");
    assert_eq!(classify(&shown.english), SnackKind::Error);
    // Shown twice (status line, then a repaint) it stays the same.
    assert_eq!(shown_message("hi", &shown.text).text, shown.text);
    assert_eq!(shown_message("hi", &shown.text).english, msg);

    // A staff name in the hole is the person's own and is never translated.
    let shown = shown_message("gu", "Wrong PIN for Unlock — 3 tries left");
    assert!(shown.text.contains("Unlock") && shown.text.contains('3'), "{}", shown.text);
    assert_eq!(classify(&shown.english), SnackKind::Error);
}

/// A message inside a message is translated too ("{error} — and this
/// person…"), and a fallback word put in a hole ("selected staff").
#[test]
fn values_that_are_messages_are_translated_as_well() {
    let inner = "Can't reach the shop's server — check the Wi‑Fi (or unlock once while online so this device remembers your PIN)";
    let msg = format!("{inner} — and this person has not signed in on this device before");
    let shown = shown_message("ta", &msg);
    let expected = t("ta", "msg_not_signed_in_here").replace("{error}", &t("ta", "msg_cant_reach_server"));
    assert_eq!(shown.text, expected);
    assert_eq!(shown.english, msg);

    let shown = shown_message("bn", "Wrong PIN for selected staff — 4 tries left");
    let expected = t("bn", "msg_wrong_pin_for")
        .replace("{who}", &t("bn", "msg_selected_staff"))
        .replace("{left}", "4");
    assert_eq!(shown.text, expected);
}

/// A message translated where it was made (`t(…)`) keeps its colour: its
/// English is found from the language's own words.
#[test]
fn a_message_that_came_translated_finds_its_english() {
    for lang in ["gu", "hi", "ta", "de", "ja"] {
        let text = t(lang, "cloud_sign_out_owner_only");
        let shown = shown_message(lang, &text);
        assert_eq!(shown.text, text);
        assert_eq!(shown.english, en("cloud_sign_out_owner_only"), "{lang}");
        let text = t(lang, "station_removed").replace("{name}", "Grill");
        assert_eq!(shown_message(lang, &text).english, "Station removed: Grill", "{lang}");
    }
    // Right to left: the paragraph marks the screen needs are no obstacle.
    let text = t("ur", "msg_cart_empty");
    assert!(text.starts_with('\u{200F}'));
    assert_eq!(shown_message("ur", &text).english, "Cart is empty");
    assert_eq!(shown_message("ur", "Cart is empty").text, text);
}

/// A hole that holds an amount or a count only takes a value with a digit
/// in it: "…, paid by cash, bank…" is not "{who} paid {amount}". The shop
/// paying its suppliers ("AP paid …") has words of its own, so no language
/// reads it as a customer named "AP" paying the shop.
#[test]
fn an_amount_hole_takes_only_a_number() {
    let reason = "Each part must be > 0, paid by cash, bank, UPI/rail, or card";
    for lang in ["de", "ha", "ko", "hi", "ur"] {
        let shown = shown_message(lang, reason);
        // It reads as its own message, not as "{who} paid {amount}".
        let own = t(lang, "msg_each_part_must_be_0");
        assert_ne!(own, reason, "{lang}");
        assert_eq!((shown.english.as_str(), shown.text.as_str()), (reason, own.as_str()), "{lang}");
        assert_eq!(
            shown_message(lang, "AP paid ₹500").text,
            t(lang, "msg_ap_paid").replace("{amount}", "₹500"),
            "{lang}"
        );
        assert_eq!(
            shown_message(lang, "Ravi paid ₹500").text,
            t(lang, "msg_who_paid").replace("{who}", "Ravi").replace("{amount}", "₹500"),
            "{lang}"
        );
    }
}

/// An extra till's request that the shop refused reads as the request's
/// name, then the reason, each in the person's language. Read as one line,
/// a name that ends in a value ("Bill request for {table}") would take the
/// reason into that value, and a language that puts the value mid-sentence
/// would bury the reason inside a sentence that says the opposite.
#[test]
fn a_refused_request_reads_its_name_then_the_reason() {
    let reason = "Not allowed to use kitchen: Tandoor";
    for lang in ["de", "fr", "ja", "hi", "ur", "he"] {
        let why = shown_message(lang, reason).text;
        assert_ne!(why, reason, "{lang}: the reason is translated");
        for label in ["Bill request for T4", "Print cancelled for T4", "Print again for T4", "Ravi paid ₹500"] {
            let name = shown_message(lang, label).text;
            assert_ne!(name, label, "{lang}: the request's name is translated");
            for sep in [": ", " — "] {
                let shown = shown_failure(lang, label, sep, reason);
                assert_eq!(shown.text, format!("{name}{sep}{why}"), "{lang}");
                assert_eq!(shown.english, format!("{label}{sep}{reason}"));
                assert_eq!(classify(&shown.english), SnackKind::Error, "a refusal stays red");
            }
        }
    }
}

/// Every `msg_*` key can be read back from the code's words: named holes
/// (a translator sees what goes in), never two side by side, and enough
/// fixed words around them that `best_match` takes them.
#[test]
fn every_message_key_can_be_matched() {
    let keys = message_keys();
    assert!(keys.len() > 200, "only {} msg_ keys", keys.len());
    let mut problems = Vec::new();
    for (key, english) in &keys {
        let p = pattern(key, english);
        let names: Vec<&str> = hole_names(&p.parts).collect();
        if names.iter().any(|n| n.is_empty() || n.chars().all(|c| c.is_ascii_digit())) {
            problems.push(format!("{key}: name every hole ({english})"));
        }
        if p.parts.windows(2).any(|w| matches!(w, [Part::Hole(_), Part::Hole(_)])) {
            problems.push(format!("{key}: two holes side by side ({english})"));
        }
        if !names.is_empty() && p.fixed < 4 {
            problems.push(format!("{key}: too few fixed words to match ({english})"));
        }
        if english.contains('\t') || english.contains('\n') {
            problems.push(format!("{key}: a tab or line break"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// ---------------------------------------------------------------------------
// The code's own words: every msg_ key is still written somewhere, and the
// English-only messages left only go down.

/// Each non-test source file of the app, as (path under src/, text) with any
/// trailing `#[cfg(test)] mod …tests` cut off.
fn app_sources() -> Vec<(String, String)> {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "shell_tests") {
                    walk(&path, out);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk(&src, &mut files);
    files.sort();
    files
        .into_iter()
        .filter_map(|path| {
            let rel = path.strip_prefix(&src).ok()?.to_string_lossy().replace('\\', "/");
            if rel.ends_with("_tests.rs") || rel == "test_dirs.rs" {
                return None;
            }
            let mut text = std::fs::read_to_string(&path).ok()?;
            if let Some(cut) = text.find("#[cfg(test)]\nmod tests").or_else(|| text.find("#[cfg(test)]\nmod ")) {
                text.truncate(cut);
            }
            if rel == "locale.rs" {
                // en() holds every key's words: they are not the code writing them.
                let start = text.find("fn en(key: &str) -> String {")?;
                let end = start + text[start..].find("        _ => key,")?;
                let blank: String = text[start..end].chars().filter(|c| *c == '\n').collect();
                text.replace_range(start..end, &blank);
            }
            Some((rel, text))
        })
        .collect()
}

/// A string literal in Rust source: its line, its text (escapes read, a
/// line continuation joined) and the code just before it, blanks removed.
struct Literal {
    line: usize,
    text: String,
    before: String,
}

fn string_literals(src: &str) -> Vec<Literal> {
    let s: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut code = String::new();
    let (mut i, mut line) = (0, 1);
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    while i < s.len() {
        let c = s[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c == '/' && s.get(i + 1) == Some(&'/') {
            while i < s.len() && s[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && s.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < s.len() && !(s[i] == '*' && s[i + 1] == '/') {
                line += usize::from(s[i] == '\n');
                i += 1;
            }
            i += 2;
            continue;
        }
        let after_ident = i > 0 && ident(s[i - 1]);
        if c == 'r' && !after_ident && matches!(s.get(i + 1), Some('"') | Some('#')) {
            let mut j = i + 1;
            let mut hashes = 0;
            while s.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if s.get(j) == Some(&'"') {
                j += 1;
                let start = j;
                let close = |k: usize| s.get(k) == Some(&'"') && (1..=hashes).all(|h| s.get(k + h) == Some(&'#'));
                while j < s.len() && !close(j) {
                    j += 1;
                }
                let text: String = s[start..j.min(s.len())].iter().collect();
                line += text.matches('\n').count();
                code.push_str("\"\"");
                i = j + 1 + hashes;
                continue;
            }
        }
        if c == '\'' {
            // A char literal ('x', '\n', '\u{200F}') or a lifetime ('a).
            if s.get(i + 1) == Some(&'\\') {
                let mut j = i + 2;
                while j < s.len() && s[j] != '\'' && j < i + 12 {
                    j += 1;
                }
                i = j + 1;
                continue;
            }
            if s.get(i + 2) == Some(&'\'') {
                i += 3;
                continue;
            }
            code.push(c);
            i += 1;
            continue;
        }
        if c == '"' {
            let start_line = line;
            let mut text = String::new();
            let mut j = i + 1;
            while j < s.len() && s[j] != '"' {
                if s[j] == '\\' {
                    match s.get(j + 1) {
                        Some('\n') => {
                            line += 1;
                            j += 2;
                            while j < s.len() && s[j].is_whitespace() {
                                line += usize::from(s[j] == '\n');
                                j += 1;
                            }
                            continue;
                        }
                        Some('n') => text.push('\n'),
                        Some('t') => text.push('\t'),
                        Some('u') => {
                            let close = (j..s.len()).find(|&k| s[k] == '}').unwrap_or(j);
                            let hex: String = s[j + 3..close].iter().collect();
                            text.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                            j = close + 1;
                            continue;
                        }
                        Some(other) => text.push(*other),
                        None => {}
                    }
                    j += 2;
                    continue;
                }
                line += usize::from(s[j] == '\n');
                text.push(s[j]);
                j += 1;
            }
            let before: String = code.chars().filter(|c| !c.is_whitespace()).collect();
            let keep = before.chars().count().saturating_sub(60);
            out.push(Literal {
                line: start_line,
                text,
                before: before.chars().skip(keep).collect(),
            });
            code.push_str("\"\"");
            i = j + 1;
            continue;
        }
        code.push(c);
        if code.len() > 400 {
            code.drain(..200);
        }
        i += 1;
    }
    out
}

/// `{who}`, `{}`, `{:?}`, `{left:>2}` all read as one hole.
fn holes_blanked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) if !after[..close].contains('{') && !after[..close].contains(' ') => {
                out.push_str("{}");
                rest = &after[close + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// A `msg_*` text that no code writes any more never shows translated: the
/// code's words changed and the key went stale, or it was never used.
#[test]
fn every_message_key_is_written_in_code() {
    let written: std::collections::HashSet<String> = app_sources()
        .iter()
        .flat_map(|(_, text)| string_literals(text))
        .map(|lit| holes_blanked(&lit.text))
        .collect();
    assert!(written.len() > 3000, "the scan read only {} literals", written.len());
    let stale: Vec<String> = message_keys()
        .into_iter()
        .filter(|(_, english)| !written.contains(&holes_blanked(english)))
        .map(|(key, english)| format!("{key}: {english}"))
        .collect();
    assert!(
        stale.is_empty(),
        "{} msg_ keys whose words no code writes (change the key with the code):\n{}",
        stale.len(),
        stale.join("\n")
    );
}

/// The places a message starts: an error, a status line, a toast.
fn is_message_start(before: &str) -> bool {
    let before = before.strip_suffix("format!(").unwrap_or(before);
    const STARTS: &[&str] = &[
        "Err(",
        "ok_or(",
        "ok_or_else(||",
        ".status=",
        "set_status(cx,",
        "set_status_line_only(cx,",
        "show_error(cx,",
        "show_warn(cx,",
        "show_ok(cx,",
        "show_work_status(cx,",
    ];
    if STARTS.iter().any(|s| before.ends_with(s)) {
        return true;
    }
    // map_err(|e| format!("…"))
    before.ends_with('|')
        && before
            .rfind("map_err(|")
            .is_some_and(|at| before[at + 9..before.len() - 1].chars().all(|c| c.is_alphanumeric() || c == '_'))
}

fn reads_as_english(text: &str) -> bool {
    let letters = text
        .as_bytes()
        .windows(2)
        .any(|w| w[0].is_ascii_alphabetic() && w[1].is_ascii_alphabetic());
    letters && (text.contains(' ') || text.starts_with(|c: char| c.is_ascii_uppercase()))
}

/// Messages still written in English only, per file. A file may only go
/// down: a new message gets a `msg_*` key (its English exactly as the code
/// writes it, translated in every pack) — or a new message key is not
/// needed at all when an existing one says it. When a file goes down, lower
/// its number here.
const ENGLISH_ONLY_MESSAGES: &[(&str, usize)] = &[
    ("app/impl_08.rs", 1),
    ("cloud_auth.rs", 2),
    ("cloud_auth_inapp.rs", 3),
    ("diag.rs", 5),
    ("domain.rs", 3),
    ("net.rs", 25),
    ("receipt_raster.rs", 1),
    ("smoke_script.rs", 13),
    ("store.rs", 17),
    ("store_counter_drafts.rs", 2),
    ("store_ops.rs", 1),
    ("store_recipes.rs", 3),
    ("store_stock_sync.rs", 2),
    ("store_sync_money.rs", 2),
];

#[test]
fn english_only_messages_only_go_down() {
    let keyed: std::collections::HashSet<String> =
        message_keys().iter().map(|(_, english)| holes_blanked(english)).collect();
    let mut over = Vec::new();
    let mut under = Vec::new();
    let mut table = Vec::new();
    for (file, text) in app_sources() {
        let left: Vec<Literal> = string_literals(&text)
            .into_iter()
            .filter(|lit| is_message_start(&lit.before) && reads_as_english(&lit.text))
            .filter(|lit| !keyed.contains(&holes_blanked(&lit.text)))
            .collect();
        let allowed = ENGLISH_ONLY_MESSAGES
            .iter()
            .find(|(f, _)| *f == file)
            .map_or(0, |(_, n)| *n);
        if !left.is_empty() {
            table.push(format!("    (\"{file}\", {}),", left.len()));
        }
        if left.len() > allowed {
            let lines: Vec<String> = left.iter().map(|l| format!("  {file}:{}: {}", l.line, l.text)).collect();
            over.push(format!("{file}: {} English-only messages, {allowed} allowed:\n{}", left.len(), lines.join("\n")));
        } else if left.len() < allowed {
            under.push(format!("{file}: {} now, lower its number from {allowed}", left.len()));
        }
    }
    for (file, _) in ENGLISH_ONLY_MESSAGES {
        if !table.iter().any(|row| row.contains(&format!("\"{file}\""))) && !under.iter().any(|u| u.starts_with(file)) {
            under.push(format!("{file}: none left — remove its row"));
        }
    }
    assert!(
        over.is_empty() && under.is_empty(),
        "English-only messages (L6): a new message needs a msg_ key with its translations.\n{}\n{}\nWhole table:\n{}",
        over.join("\n"),
        under.join("\n"),
        table.join("\n")
    );
}

/// Two or more cart lines still need an option: the books code joins one
/// "{dish}: pick {group}" per line with " · ". Each part reads on its own.
/// Read as one message, a language that ends with its verb stacked the verbs
/// at the end ("Burger: Size · Pizza: Crust चुनें चुनें").
#[test]
fn a_list_of_like_messages_reads_one_part_at_a_time() {
    let list = "Burger: pick Size · Pizza: pick Crust · Pasta: pick Sauce";
    for lang in ["hi", "ur", "ja", "ko", "ta", "ru", "de"] {
        let parts: Vec<String> = list.split(" · ").map(|p| shown_message(lang, p).text).collect();
        for (part, english) in parts.iter().zip(list.split(" · ")) {
            assert!(!part.contains("pick"), "{lang}: {english} → {part}");
        }
        let shown = shown_message(lang, list);
        assert_eq!(shown.text, parts.join(" · "), "{lang}");
        assert_eq!(shown.english, list);
    }
    // A message whose own words hold " · " is still read whole, and so is a
    // value that holds " · " (a staff label).
    let billed = shown_message("hi", "Billed B-12 · 2 items");
    let expected = fill(&t("hi", "msg_billed"), &[("bill_no", "B-12".to_string()), ("summary", "2 items".to_string())]);
    assert_eq!(billed.text, expected);
    let pin = shown_message("hi", "Wrong PIN for Ahmed · Cashier · #ab12 — 4 tries left");
    assert_ne!(pin.text, pin.english, "shown in Hindi");
    assert!(pin.text.contains("Ahmed · Cashier · #ab12"), "{}", pin.text);
    // Parts that are not all one message are left to the whole-line reading.
    let mixed = "Burger: pick Size · Cart is empty";
    assert_eq!(shown_message("hi", mixed).english, mixed);
}

/// Every name on the Close day card is one the packs translate. The books
/// write the report in English on the shop device, for every till; a new
/// row needs its key in `REPORT_LABEL_KEYS`, or it shows in English only.
#[test]
fn every_close_day_row_name_reads_in_the_persons_language() {
    use crate::domain::{new_id, Cart, Money, PayMethod, Product};
    let path = crate::test_dirs::run_root().join(format!("khaynjo-day-close-{}.sqlite3", new_id()));
    let store = crate::store::Store::open_path(&path).unwrap();
    let owner = store.list_staff().unwrap().into_iter().next().unwrap();
    store
        .upsert_product(&Product::new_basic(new_id(), "Thali", Money::from_rupees(200)))
        .unwrap();
    let thali = store.list_products(false).unwrap().into_iter().find(|p| p.name == "Thali").unwrap();
    let mut cart = Cart::default();
    cart.add_or_bump(&thali);
    store
        .finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner)
        .unwrap();
    let text = store.day_close_summary().unwrap();
    // The shop's own word for its pay rail ("UPI", "Raast") is its own.
    let digital = store.fiscal_settings().unwrap().digital_pay_label().to_string();
    let patterns: Vec<Pattern> = REPORT_LABEL_KEYS.iter().map(|key| pattern(key, &en(key))).collect();
    // Under a section, each row's words are the shop's own names (here the
    // owner and "Thali"), its bill count, or an order type.
    let counts: Vec<Pattern> = ["dc_bills", "dc_one_bill"].iter().map(|key| pattern(key, &en(key))).collect();
    let order_types = ["Counter", "Dine-in", "Takeaway", "Delivery"];
    let (mut section, mut typed) = ("", 0);
    for line in text.lines() {
        let Some(row) = line.strip_prefix("  ") else {
            section = line.trim();
            continue;
        };
        for (i, part) in row.split(" · ").enumerate() {
            let words = part.chars().any(char::is_alphabetic);
            // Who sold is as the books recorded it, "Name (Role)" — the role
            // in that label is still English (L6: `Staff::lock_label`).
            let own = part == "Thali" || part == owner.lock_label();
            let order_type = i == 0 && section == "By order type" && order_types.contains(&part);
            typed += usize::from(order_type);
            assert!(
                !words || own || order_type || best_match(&counts, part).is_some(),
                "\"{part}\" under {section} reads in English only:\n{text}"
            );
        }
    }
    assert_eq!(typed, 1, "one order type sold:\n{text}");
    let mut names = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with("  ")) {
        let name = line.split_once(": ").map_or(line, |(name, _)| name).trim();
        if name == digital {
            continue;
        }
        assert!(
            best_match(&patterns, name).is_some(),
            "Close day row \"{name}\" reads in English only:\n{text}"
        );
        names.push(name.to_string());
    }
    assert!(names.len() >= 15 && names.iter().any(|n| n == "By staff"), "{names:?}");
    // The lines the screen puts under it.
    for name in ["Last recorded close", "No day close recorded yet."] {
        assert!(best_match(&patterns, name).is_some(), "{name}");
    }
    let _ = std::fs::remove_file(path);
}

/// Every line of the Reports screen (Today, This month, Outstanding,
/// Balance sheet) reads in the person's language: a heading, a line or a
/// figure's name. The books write the reports in English; a new line needs
/// its key in `REPORT_LABEL_KEYS`, or it shows in English only.
#[test]
fn every_reports_line_reads_in_the_persons_language() {
    use crate::domain::{new_id, Cart, MoneyMoveKind, Money, PayMethod, Product};
    let path = crate::test_dirs::run_root().join(format!("khaynjo-reports-{}.sqlite3", new_id()));
    let store = crate::store::Store::open_path(&path).unwrap();
    let owner = store.list_staff().unwrap().into_iter().next().unwrap();
    store
        .upsert_product(&Product::new_basic(new_id(), "Thali", Money::from_rupees(200)))
        .unwrap();
    let thali = store.list_products(false).unwrap().remove(0);
    let party = store.add_customer_kind("Sharma Family", "", "Customer").unwrap();
    let supplier = store.add_customer_kind("Ravi Dairy", "", "Supplier").unwrap();
    let mut cart = Cart::default();
    cart.add_or_bump(&thali);
    let draft = cart.to_sale_draft().unwrap();
    store.finalize_sale(&draft, PayMethod::Credit, None, Some(&party.id), &owner).unwrap();
    store.finalize_sale(&draft, PayMethod::Cash, None, None, &owner).unwrap();
    store
        .record_purchase_ex("Ravi Dairy", &supplier.id, true, &[(thali.id.clone(), 1000, 5000)], "", &owner)
        .unwrap();
    store.add_expense(3000, "Gas", "", &owner).unwrap();
    store.post_money_movement(MoneyMoveKind::TillToBank, 10_000, "evening", &owner).unwrap();
    // The shop's own word for its pay rail ("UPI", "Raast") is its own.
    let digital = store.fiscal_settings().unwrap().digital_pay_label().to_string();
    let patterns: Vec<Pattern> = REPORT_LABEL_KEYS.iter().map(|key| pattern(key, &en(key))).collect();
    let reads = |text: &str| text == digital || best_match(&patterns, text).is_some();
    // A figure's name: the words before ": 2" or before its amount.
    let name_of = |part: &str| -> String {
        if let Some((name, _)) = part.split_once(": ") {
            return name.trim().to_string();
        }
        let words: Vec<&str> = part.split(' ').collect();
        let cut = words
            .iter()
            .position(|w| {
                w.starts_with('₹') || w.trim_matches(['(', ')']).chars().all(|c| c.is_ascii_digit() || c == '.')
            })
            .unwrap_or(words.len());
        words[..cut].join(" ")
    };
    let mut read = 0;
    for text in [
        store.books_report_today_for_mode(crate::business_day::BusinessDayMode::UntilDayClose).unwrap(),
        store.books_report_today_for_mode(crate::business_day::BusinessDayMode::CalendarMidnight).unwrap(),
        store.books_report_text("month").unwrap(),
        store.outstanding_pack_text().unwrap(),
        store.balance_sheet_text().unwrap(),
    ] {
        for line in text.lines() {
            let line = line.trim().trim_matches('=').trim().trim_end_matches(':');
            if line.is_empty() || line.chars().all(|c| c == '—') {
                continue;
            }
            // "Ravi Dairy · Supplier — ₹50.00" is the shop's own words and a figure.
            if line.starts_with("Ravi Dairy") && line.contains(" — ") {
                continue;
            }
            let whole = reads(line);
            let parts = || line.split(" · ").map(name_of).filter(|n| n.chars().any(char::is_alphabetic));
            assert!(
                whole || parts().all(|n| reads(&n)),
                "\"{line}\" reads in English only ({:?}):\n{text}",
                parts().filter(|n| !reads(n)).collect::<Vec<_>>()
            );
            read += 1;
        }
    }
    assert!(read > 80, "{read}");
    // In Hindi, a line keeps the shop's words and its figures.
    let dr = report_label("hi", "Dr Sharma Family · Customer · ₹200.00");
    assert!(dr.contains("Sharma Family · Customer") && dr.contains("₹200.00") && !dr.starts_with("Dr "), "{dr}");
    assert_eq!(report_label("hi", "Revenue"), t("hi", "rp_revenue"));
    let _ = std::fs::remove_file(path);
}

/// A person's label reads its built-in role in the person's language and
/// keeps a job title the shop typed, in whatever language it was typed.
/// The books keep the English label as who did what; a picker still finds
/// the person by either.
#[test]
fn a_staff_label_reads_its_built_in_role_in_the_persons_language() {
    use crate::domain::{StaffFeatures, StaffMember, StaffRole};
    let member = |name: &str, role: StaffRole| StaffMember {
        id: name.into(),
        name: name.into(),
        role_title: String::new(),
        role,
        pin_hash: String::new(),
        active: true,
        login_id: String::new(),
        password_hash: String::new(),
        features: StaffFeatures::for_role(role),
    };
    let mut cashier = member("Asha", StaffRole::Cashier);
    cashier.login_id = "asha".into();
    assert_eq!(cashier.lock_label(), "Asha (Cashier) · asha");
    let hindi = cashier.lock_label_in("hi");
    assert_eq!(hindi, format!("Asha ({}) · asha", t("hi", "role_cashier")));
    assert_ne!(hindi, cashier.lock_label());
    assert!(cashier.answers_to_label(&hindi, "hi", false));
    assert!(cashier.answers_to_label("asha (cashier) · asha", "hi", true));
    // A typed job title is the shop's own word, in any language.
    for typed in ["Head Chef", "मुख्य रसोइया"] {
        cashier.role_title = typed.into();
        assert_eq!(cashier.lock_label_in("hi"), format!("Asha ({typed}) · asha"));
        assert_eq!(cashier.lock_label_in("ta"), format!("Asha ({typed}) · asha"));
    }
    let owner = member("Jahir", StaffRole::Owner);
    assert_eq!(owner.lock_label_in("hi"), format!("Jahir ({})", t("hi", "owner")));
    // Who sold on the Close day card, as the books wrote it.
    let row = "Asha (Cashier) · 1 bill · ₹200.00";
    let shown = report_sub_row("hi", "By staff", row);
    assert!(shown.starts_with(&format!("Asha ({})", t("hi", "role_cashier"))), "{shown}");
    assert_eq!(report_sub_row("hi", "By staff", "Asha (Head Chef) · 1 bill · ₹200.00").split(" · ").next(), Some("Asha (Head Chef)"));
}

/// "{what} on the shop device — this is an extra till" names what was
/// refused in the person's language too: every action the books refuse on
/// an extra till (`assert_server_writer`) has its own key.
#[test]
fn an_extra_till_refusal_names_the_action_in_the_persons_language() {
    let english: std::collections::HashSet<String> = message_keys().into_iter().map(|(_, e)| e).collect();
    let mut actions = Vec::new();
    for (file, text) in app_sources() {
        for (i, _) in text.match_indices("assert_server_writer(\"") {
            let rest = &text[i + "assert_server_writer(\"".len()..];
            let what = &rest[..rest.find('"').unwrap()];
            assert!(english.contains(what), "{file}: \"{what}\" has no msg_ key, so it shows in English only");
            actions.push(what.to_string());
        }
    }
    assert!(actions.len() > 100, "{}", actions.len());
    let refused = "Add items on the shop device — this is an extra till";
    let shown = shown_message("hi", refused);
    assert_eq!(shown.english, refused);
    let add_items = t("hi", "msg_xtill_add_items");
    assert_ne!(add_items, "Add items");
    assert_eq!(shown.text, t("hi", "msg_extra_till_refused").replace("{what}", &add_items));
}

/// A row's name in the person's language keeps the shop's own words (its
/// word for credit, its tax, its name, the day); anything that is not a
/// Close day row's name stays as written — a dish called "Cash" is a dish.
#[test]
fn a_close_day_row_name_keeps_the_shops_own_words() {
    assert_eq!(report_label("en", "Udhaar still owed"), "Udhaar still owed");
    let owed = report_label("hi", "Udhaar still owed");
    assert_eq!(owed, fill(&t("hi", "dc_credit_owed"), &[("credit", "Udhaar".into())]));
    assert!(owed.contains("Udhaar") && !owed.contains("still owed"), "{owed}");
    assert_eq!(report_label("hi", "Sales"), t("hi", "sales"));
    assert_eq!(report_label("hi", "GST inclusive in sales"), fill(&t("hi", "dc_tax_inclusive"), &[("tax", "GST".into())]));
    let title = report_label("hi", "Rajdhani — day close (18 Dec 2026)");
    assert!(title.contains("Rajdhani") && title.contains("18 Dec 2026"), "{title}");
    assert!(!title.contains("day close"), "{title}");
    for other in ["Cash paid out", "Thali", "Sales by hour", "By staff today"] {
        assert_eq!(report_label("hi", other), other);
    }
}

/// The rows under a Close day section read their bill count and, under
/// "By order type", the order type in the person's language; the names the
/// shop gave (a staff login called "Counter", a dish) stay as written.
#[test]
fn a_close_day_section_row_reads_its_count_and_order_type() {
    let row = "Dine-in · 3 bills · ₹1,200.00";
    assert_eq!(report_sub_row("en", "By order type", row), row);
    let bills = fill(&t("hi", "dc_bills"), &[("n", "3".into())]);
    assert_eq!(
        report_sub_row("hi", "By order type", row),
        format!("{} · {bills} · ₹1,200.00", t("hi", "dine_in"))
    );
    assert_eq!(
        report_sub_row("hi", "By staff", "Counter · 1 bill · ₹200.00"),
        format!("Counter · {} · ₹200.00", t("hi", "dc_one_bill"))
    );
    for row in ["Thali · ×5 · ₹1,000.00", "13:00 · ₹50.00", "Size · Large · ×2 · ₹40.00"] {
        assert_eq!(report_sub_row("hi", "Top items", row), row);
    }
    assert!(!bills.contains("bills") && !t("hi", "dc_one_bill").contains("bill"), "{bills}");
}

/// An extra till's notes about the shop device: out of reach, what did not
/// print there — in the person's language, each sentence on its own.
#[test]
fn an_extra_tills_notes_about_the_shop_read_in_the_persons_language() {
    let offline = crate::net::LanError::Offline("timed out".into()).to_string();
    let shown = shown_failure("hi", "Merge tables", " — ", &offline);
    assert_eq!(shown.english, format!("Merge tables — {offline}"));
    assert_eq!(shown.text, format!("{} — {}", t("hi", "msg_req_merge_tables"), t("hi", "msg_shop_server_offline")));
    assert!(!shown.text.contains("Can't reach"), "{}", shown.text);
    let on_bill = "the table is on Bill now; printing it again counts as a reprint";
    let both = format!("{} · {on_bill}", crate::net::NO_BILL_PRINTER);
    assert_eq!(
        shown_message("hi", &both).text,
        format!("{} · {}", t("hi", "msg_no_bill_printer"), t("hi", "msg_bill_on_table_no_paper"))
    );
    let refused = shown_message("hi", &format!("Bill not printed (cannot reach it) · {on_bill}"));
    assert!(refused.text.contains(&t("hi", "msg_bill_on_table_no_paper")), "{}", refused.text);
    assert!(!refused.text.contains("Bill now"), "{}", refused.text);
}

/// One of something reads as one ("1 try left", "1 change not yet backed up"),
/// in every language, and still reads back to its English.
#[test]
fn one_of_something_has_its_own_words() {
    for (msg, key) in [
        ("Wrong Owner PIN — 1 try left", "msg_wrong_owner_pin_one"),
        ("1 change not yet backed up.", "msg_cloud_one_not_backed_up"),
        ("1 cloud change waiting to apply.", "msg_cloud_one_waiting_to_apply"),
        ("1 photo deleted from the cloud. It stays on this device.", "msg_cloud_photos_done_one"),
    ] {
        let shown = shown_message("de", msg);
        assert_eq!(shown.text, t("de", key), "{msg}");
        assert_eq!(shown_message("de", &shown.text).english, msg);
    }
    let shown = shown_message("ru", "Wrong PIN for Asha — 1 try left");
    assert_eq!(shown.text, t("ru", "msg_wrong_pin_for_one").replace("{who}", "Asha"));
    assert_eq!(classify(&shown.english), SnackKind::Error);
    assert_eq!(t("en", "drafts_card_one_line"), "1 line");
    assert_eq!(t("de", "dishes_one"), "1 Gericht");
}

/// A supplier is never a bill's customer, and a customer never a supplier
/// on account: both refusals read in the person's language, name untouched.
#[test]
fn party_role_refusals_are_translated() {
    let msg = crate::domain::supplier_not_on_bill("Mehta Traders");
    let shown = shown_message("hi", &msg);
    assert_eq!(shown.text, t("hi", "msg_supplier_not_on_bill").replace("{name}", "Mehta Traders"));
    assert!(shown.text.contains("Mehta Traders"));
    let msg = crate::domain::customer_not_supplier("Asha");
    let shown = shown_message("de", &msg);
    assert_eq!(shown.text, t("de", "msg_customer_not_supplier").replace("{name}", "Asha"));
    assert_eq!(t("en", "msg_supplier_not_on_bill").replace("{name}", "X"), crate::domain::supplier_not_on_bill("X"));
    assert_eq!(t("en", "msg_customer_not_supplier").replace("{name}", "X"), crate::domain::customer_not_supplier("X"));
}
