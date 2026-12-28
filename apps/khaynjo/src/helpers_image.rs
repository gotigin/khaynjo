fn image_extension(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG") {
        "png"
    } else if bytes.starts_with(b"GIF8") {
        "gif"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        "jpg"
    }
}

/// The extension for a picked file that arrives as bytes only (an Android
/// `content://` pick has no name of its own here): a PDF or a text file is
/// named as one, so it can be attached; anything else as an image.
fn picked_file_extension(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"%PDF-") {
        "pdf"
    } else if bytes.starts_with(b"\x89PNG")
        || bytes.starts_with(b"GIF8")
        || bytes.starts_with(b"\xFF\xD8")
        || (bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
    {
        image_extension(bytes)
    } else if !bytes.is_empty() && std::str::from_utf8(bytes).is_ok() && !bytes.contains(&0) {
        "txt"
    } else {
        image_extension(bytes)
    }
}

/// A picked file's own name made safe to write here: no folders, and the
/// extension its bytes call for (a "bill" PDF becomes "bill.pdf").
fn picked_name_with_ext(name: &str, ext: &str) -> String {
    let base: String = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let base = base.trim().trim_matches('.').to_string();
    if base.is_empty() {
        return format!("file.{ext}");
    }
    let has_ext = std::path::Path::new(&base)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(ext) || (ext == "jpg" && e.eq_ignore_ascii_case("jpeg")));
    if has_ext { base } else { format!("{base}.{ext}") }
}

#[cfg(test)]
mod picked_file_tests {
    use super::{picked_file_extension, picked_name_with_ext};

    #[test]
    fn a_picked_pdf_or_text_is_named_as_one() {
        assert_eq!(picked_file_extension(b"%PDF-1.4\n..."), "pdf");
        assert_eq!(picked_file_extension(b"Gas cylinder 1150\n"), "txt");
        assert_eq!(picked_file_extension(b"\x89PNG\r\n\x1a\n"), "png");
        assert_eq!(picked_file_extension(b"\xFF\xD8\xFF\xE0"), "jpg");
        assert_eq!(picked_file_extension(&[0u8, 1, 2, 0xFE]), "jpg");
    }

    #[test]
    fn a_picked_name_keeps_its_own_words() {
        assert_eq!(picked_name_with_ext("gas-bill.pdf", "pdf"), "gas-bill.pdf");
        assert_eq!(picked_name_with_ext("Gas Bill.PDF", "pdf"), "Gas Bill.PDF");
        assert_eq!(picked_name_with_ext("bill", "pdf"), "bill.pdf");
        assert_eq!(picked_name_with_ext("IMG_2031.jpeg", "jpg"), "IMG_2031.jpeg");
        assert_eq!(picked_name_with_ext("../../evil:name?.txt", "txt"), "evilname.txt");
        assert_eq!(picked_name_with_ext("  ", "pdf"), "file.pdf");
    }
}
