//! Font cutting for the sites and apps, in Rust (nothing else to install).
//!
//!     font-tools subset FONT --text-file=FILE --unicodes=U+0020-007E ... --output-file=OUT
//!     font-tools instance VARIABLE.ttf wght=720 [wdth=100] -o OUT.ttf
//!
//! `subset` keeps the characters asked for and the layout rules that shape them
//! (conjuncts, joined forms); `--font-number=N` picks a face of a .ttc/.otc.
//! `instance` pins axes of a variable font to one value (`wght=720`) or limits
//! one to a range (`wght=400:700`), so the file drops the masters nothing draws.
//! Options: `--no-hinting`, `--notdef-outline`,
//! `--layout-features='*'`, `--obfuscate-names`, ... (`font-tools subset --help`),
//! run by the fontoxide crate.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let run = match args.first().map(String::as_str) {
        Some("subset") => fontoxide::subset::main(&rest).map_err(|e| e.to_string()),
        Some("instance") => fontoxide::varlib::instancer::cli::main(&rest).map_err(|e| e.to_string()),
        _ => {
            eprintln!("usage: font-tools subset|instance ARGS   (font-tools subset --help)");
            return ExitCode::from(2);
        }
    };
    match run {
        Ok(0) => ExitCode::SUCCESS,
        Ok(code) => ExitCode::from(code.clamp(1, 255) as u8),
        Err(e) => {
            eprintln!("font-tools: {e}");
            ExitCode::FAILURE
        }
    }
}
