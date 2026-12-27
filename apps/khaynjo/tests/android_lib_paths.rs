//! On Android the app is one library: main.rs and every file it `include!`s
//! (runtime.rs, app/*.rs, …) are compiled inside `kumkaj_khaynjo` itself, so
//! a `use kumkaj_khaynjo::…` there does not resolve and the Play build stops
//! (pre-production, 2026-12-23: app/cloud_restore_ui.rs). The desktop build
//! compiles the same files as a binary, where that path works, so only this
//! check catches it before an Android build. Library modules reach the app
//! files through the `use` lists at the top of main.rs. Test-only files
//! (shell_tests/) never build for Android and may use the crate path.

use std::fs;
use std::path::Path;

fn scan(dir: &Path, bad: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("read src") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "shell_tests") {
                continue;
            }
            scan(&path, bad);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).expect("read file");
            let is_main = path.file_name().is_some_and(|n| n == "main.rs");
            for (i, line) in text.lines().enumerate() {
                let code = line.trim_start();
                if code.starts_with("//") {
                    continue;
                }
                // main.rs names the crate only under cfg(not(android)).
                if !is_main && code.contains("kumkaj_khaynjo::") {
                    bad.push(format!("{}:{}: {}", path.display(), i + 1, line.trim()));
                }
            }
        }
    }
}

#[test]
fn app_files_never_name_the_crate_they_are_built_into() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut bad = Vec::new();
    scan(&src, &mut bad);
    assert!(
        bad.is_empty(),
        "these lines do not build for Android (use the module from main.rs's use list):\n{}",
        bad.join("\n")
    );
}
