//! Bake `env/development.env` or `env/production.env` (under this crate) into the binary,
//! then `env/<env>.local.env` if present (git-ignored: values kept off the public repo),
//! and in release builds Google's client JSON `local/khaynjo-desktop-client-secret.json`
//! at the repo root (git-ignored too).
//!
//! Selection:
//! - `KUMKAJ_ENV=development|production` if set (scripts export this)
//! - else Cargo `PROFILE=release` → production, otherwise development
//!
//! Development also sets `cfg(kumkaj_dev)` and bakes the local stack's host
//! (`KUMKAJ_DEV_HOST` from the build environment: localhost, loopback, 10/8,
//! 172.16/12 or 192.168/16 only; default 127.0.0.1) and ports
//! (`KUMKAJ_DEV_*_PORT` in `env/development.env`) for `src/endpoints.rs`.
//! Production bakes none of them and ignores `KUMKAJ_DEV_HOST`.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn defaults(profile: &str) -> HashMap<&'static str, &'static str> {
    match profile {
        "production" => HashMap::from([
            ("KUMKAJ_ENV", "production"),
            ("KUMKAJ_APP_ID", "com.khaynjo"),
            ("KUMKAJ_APP_LABEL", "Khaynjo"),
            ("KUMKAJ_SHOW_SIZE_BADGE", "0"),
        ]),
        _ => HashMap::from([
            ("KUMKAJ_ENV", "development"),
            ("KUMKAJ_APP_ID", "com.khaynjo.debug"),
            ("KUMKAJ_APP_LABEL", "Khaynjo Dev"),
            ("KUMKAJ_SHOW_SIZE_BADGE", "1"),
        ]),
    }
}

fn main() {
    // Tell rustc about custom cfgs set below (avoids unexpected_cfgs warnings).
    println!("cargo:rustc-check-cfg=cfg(kumkaj_hide_console)");
    println!("cargo:rustc-check-cfg=cfg(kumkaj_dev)");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());

    let kumkaj_env = match env::var("KUMKAJ_ENV") {
        Ok(name) if !name.trim().is_empty() => name.trim().to_string(),
        _ => match env::var("PROFILE").as_deref() {
            Ok("release") => "production".into(),
            _ => "development".into(),
        },
    };
    // Anything else would bake one side's ids with the other side's endpoints.
    if kumkaj_env != "development" && kumkaj_env != "production" {
        panic!("KUMKAJ_ENV={kumkaj_env}: use development or production");
    }

    let env_path = manifest_dir.join("env").join(format!("{kumkaj_env}.env"));
    // Values kept off the public repo (git-ignored), read after the tracked
    // file and winning over it: e.g. the OAuth client secrets of social sign-in.
    let local_path = manifest_dir.join("env").join(format!("{kumkaj_env}.local.env"));
    println!("cargo:rerun-if-changed={}", env_path.display());
    println!("cargo:rerun-if-changed={}", local_path.display());
    println!("cargo:rerun-if-env-changed=KUMKAJ_ENV");
    println!("cargo:rerun-if-env-changed=PROFILE");

    let mut vars: HashMap<String, String> = defaults(&kumkaj_env)
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();

    match fs::read_to_string(&env_path) {
        Ok(text) => read_env_lines(&text, &mut vars),
        Err(_) => println!(
            "cargo:warning=Khaynjo env file missing at {} — using built-in {kumkaj_env} defaults",
            env_path.display()
        ),
    }
    if let Ok(text) = fs::read_to_string(&local_path) {
        read_env_lines(&text, &mut vars);
    }
    // Google's Desktop client as Google Cloud downloads it, in the repo's
    // git-ignored `local/`. Release builds only: a development build has no
    // Google sign-in. A git worktree has its own empty `local/`, so the main
    // checkout's is tried too: a store build made in a worktree lost
    // "Continue with Google" without a word (2026-12-26).
    let google_jsons = google_client_paths(&manifest_dir);
    for path in &google_jsons {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    if kumkaj_env == "production" {
        match google_jsons.iter().find_map(|p| fs::read_to_string(p).ok()) {
            Some(text) => read_google_client(&text, &mut vars),
            None if !vars.contains_key("KHAYNJO_OAUTH_GOOGLE_CLIENT_ID") => println!(
                "cargo:warning=No local/{GOOGLE_CLIENT_JSON} (looked in {}) — this release build has no \"Continue with Google\"",
                google_jsons.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ")
            ),
            None => {}
        }
    }

    // Ensure ENV key matches the selected profile even if the file omits it.
    vars.insert("KUMKAJ_ENV".into(), kumkaj_env.clone());

    bake_dev_endpoints(&kumkaj_env, &mut vars);

    // Production Windows PE: no console when the user double-clicks the exe.
    // Dev packages keep the console. Driven by KUMKAJ_ENV, not Cargo profile
    // (Windows Dev packages also use --release — Cargo debug PE is huge).
    if kumkaj_env == "production" {
        println!("cargo:rustc-cfg=kumkaj_hide_console");
    }

    // Windows .exe: manifest, version info, icon (WACK; scripts/windows/win_resources.rs).
    let label = vars.get("KUMKAJ_APP_LABEL").cloned().unwrap_or_default();
    embed_windows_resources(&manifest_dir, &label);
    println!("cargo:rerun-if-changed=../../scripts/windows/win_resources.rs");

    for (key, value) in vars {
        println!("cargo:rustc-env={key}={value}");
    }

    bake_translations(&manifest_dir);
    bake_food_photos(&manifest_dir);
}

/// Food photos (Menu → Photo → Food photos): every
/// `assets/food-photos/<category>/<dish>.webp` is carried inside the
/// program, the same on every platform, with no file beside it to lose.
/// `food_photos.rs` in OUT_DIR lists them, sorted, for `src/food_photos.rs`.
fn bake_food_photos(manifest_dir: &Path) {
    let dir = manifest_dir.join("assets").join("food-photos");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut photos: Vec<(String, String, PathBuf)> = Vec::new();
    if let Ok(folders) = fs::read_dir(&dir) {
        for folder in folders.flatten() {
            let path = folder.path();
            if !path.is_dir() {
                continue;
            }
            println!("cargo:rerun-if-changed={}", path.display());
            let category = folder.file_name().to_string_lossy().to_string();
            for file in fs::read_dir(&path).into_iter().flatten().flatten() {
                let file = file.path();
                if file.extension().and_then(|e| e.to_str()) != Some("webp") {
                    continue;
                }
                let slug = file.file_stem().unwrap().to_string_lossy().to_string();
                photos.push((category.clone(), slug, file));
            }
        }
    }
    photos.sort();
    let mut src = String::from("pub static FOOD_PHOTOS: &[FoodPhoto] = &[\n");
    for (category, slug, path) in &photos {
        let path = path.to_string_lossy().replace('\\', "/");
        src.push_str(&format!(
            "    FoodPhoto {{ category: {category:?}, slug: {slug:?}, bytes: include_bytes!({path:?}) }},\n"
        ));
    }
    src.push_str("];\n");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out_dir.join("food_photos.rs"), src).expect("write food_photos.rs");
}

/// Google Cloud's JSON for the app's "Desktop app" OAuth client.
const GOOGLE_CLIENT_JSON: &str = "khaynjo-desktop-client-secret.json";

/// Client id and secret from Google's downloaded client JSON
/// (`{"installed": {"client_id", "client_secret", …}}`). A value already
/// set in an env file wins.
fn read_google_client(text: &str, vars: &mut HashMap<String, String>) {
    let json: serde_json::Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => panic!("local/{GOOGLE_CLIENT_JSON} is not valid JSON: {e}"),
    };
    let Some(client) = json.get("installed") else {
        panic!("local/{GOOGLE_CLIENT_JSON} is not a Desktop app client (no \"installed\"); download the Desktop client's JSON");
    };
    for (field, key) in [
        ("client_id", "KHAYNJO_OAUTH_GOOGLE_CLIENT_ID"),
        ("client_secret", "KHAYNJO_OAUTH_GOOGLE_CLIENT_SECRET"),
    ] {
        if let Some(v) = client.get(field).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty()) {
            vars.entry(key.to_string()).or_insert_with(|| v.to_string());
        }
    }
}

/// `KEY=value` lines (blank lines and `#` comments skipped, quotes trimmed).
fn read_env_lines(text: &str, vars: &mut HashMap<String, String>) {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim().trim_matches('"').trim_matches('\'');
        if !key.is_empty() {
            vars.insert(key.to_string(), value.to_string());
        }
    }
}

/// Owner rule (2026-12-10): a development build talks only to the local stack
/// (`scripts/dev-stack.sh`), a release build only to production. Development:
/// `cfg(kumkaj_dev)` plus the stack's host and ports for `src/endpoints.rs`.
/// Production: none of them — a production env file that names one fails the
/// build, and `KUMKAJ_DEV_HOST` in the build environment is ignored.
fn bake_dev_endpoints(kumkaj_env: &str, vars: &mut HashMap<String, String>) {
    const PORTS: [&str; 3] = ["KUMKAJ_DEV_AUTH_PORT", "KUMKAJ_DEV_API_PORT", "KUMKAJ_DEV_SITE_PORT"];
    if kumkaj_env != "development" {
        let mut stray: Vec<&String> = vars.keys().filter(|k| k.starts_with("KUMKAJ_DEV_")).collect();
        stray.sort();
        if !stray.is_empty() {
            panic!("env/{kumkaj_env}.env sets {stray:?}: a production build never holds a development host or port");
        }
        return;
    }
    println!("cargo:rustc-cfg=kumkaj_dev");
    println!("cargo:rerun-if-env-changed=KUMKAJ_DEV_HOST");
    let wanted = env::var("KUMKAJ_DEV_HOST").unwrap_or_default();
    let wanted = match wanted.trim() {
        "" => "127.0.0.1",
        host => host,
    };
    let Some(host) = local_dev_host(wanted) else {
        panic!(
            "KUMKAJ_DEV_HOST={wanted}: a development build talks only to this machine or the LAN \
             (localhost, 127.x, ::1, 10.x, 172.16-31.x, 192.168.x)"
        );
    };
    vars.insert("KUMKAJ_DEV_HOST".into(), host);
    for key in PORTS {
        let port = vars.get(key).and_then(|v| v.parse::<u16>().ok()).filter(|p| *p != 0);
        if port.is_none() {
            panic!("env/development.env: {key} must be the local stack's port (as in scripts/dev-stack.sh)");
        }
    }
}

/// `host` as a URL host when it is this machine or the LAN — localhost,
/// loopback, 10/8, 172.16/12, 192.168/16 (IPv6 loopback in brackets) — else
/// `None`.
fn local_dev_host(host: &str) -> Option<String> {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if bare.eq_ignore_ascii_case("localhost") {
        return Some("localhost".into());
    }
    match bare.parse::<std::net::IpAddr>().ok()? {
        std::net::IpAddr::V4(ip) if ip.is_loopback() || ip.is_private() => Some(ip.to_string()),
        std::net::IpAddr::V6(ip) if ip.is_loopback() => Some(format!("[{ip}]")),
        _ => None,
    }
}

/// UI translations: `translations/<code>.tsv` (one `key<TAB>text` line per
/// English key in `locale.rs` `en`) → one deflated blob per language in
/// OUT_DIR plus `translations.rs`, the `PACKS` table `locale.rs` includes.
/// A language's table is inflated the first time it is shown, so the
/// binary carries ~110 languages without ~8 MB of raw text.
fn bake_translations(manifest_dir: &Path) {
    use std::io::Write;
    let dir = manifest_dir.join("translations");
    println!("cargo:rerun-if-changed={}", dir.display());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut codes: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("tsv") {
                continue;
            }
            let code = path.file_stem().unwrap().to_string_lossy().to_string();
            let text = fs::read(&path).expect("read translation table");
            let mut enc =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
            enc.write_all(&text).unwrap();
            fs::write(out_dir.join(format!("tr_{code}.deflate")), enc.finish().unwrap())
                .expect("write deflated translation table");
            codes.push(code);
        }
    }
    codes.sort();
    let mut src = String::from("pub const PACKS: &[(&str, &[u8])] = &[\n");
    for code in &codes {
        src.push_str(&format!(
            "    ({code:?}, include_bytes!(concat!(env!(\"OUT_DIR\"), \"/tr_{code}.deflate\"))),\n"
        ));
    }
    src.push_str("];\n");
    fs::write(out_dir.join("translations.rs"), src).expect("write translations.rs");
}

include!("../../scripts/windows/win_resources.rs");

/// Where Google's client JSON may be: this checkout's `local/`, then, when
/// this checkout is a git worktree (`.git` is a file naming
/// `<main>/.git/worktrees/<name>`), the main checkout's `local/`.
fn google_client_paths(manifest_dir: &Path) -> Vec<std::path::PathBuf> {
    let root = manifest_dir.join("../..");
    let mut paths = vec![root.join("local").join(GOOGLE_CLIENT_JSON)];
    let main_root = fs::read_to_string(root.join(".git")).ok().and_then(|text| {
        let gitdir = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim().to_string();
        let gitdir = Path::new(&gitdir);
        let gitdir = if gitdir.is_absolute() { gitdir.to_path_buf() } else { root.join(gitdir) };
        // <main>/.git/worktrees/<name> → <main>
        let dot_git = gitdir.parent()?.parent()?;
        (dot_git.file_name()? == ".git").then(|| dot_git.parent().map(Path::to_path_buf))?
    });
    if let Some(main) = main_root {
        paths.push(main.join("local").join(GOOGLE_CLIENT_JSON));
    }
    paths
}
