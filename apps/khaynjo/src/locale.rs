//! Locale: languages, currencies and number styles for the whole world.
//!
//! Every catalogue language ships the whole static UI translated: English
//! is `en` below, every other language is `translations/<code>.tsv` in this
//! crate (see `t`). Tests fail on any untranslated key, broken placeholder
//! or character the shipped fonts cannot draw.
//!
//! **New UI string:** add it to `en()`, then
//! `./scripts/scaffold-ui-translations.sh --app khaynjo --standin-english`
//! then write the real translations into the new rows and run `./scripts/check-ui-translations.sh --app khaynjo`
//! (see `docs/DEV.md` § Languages). Never ship a label only in English.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocaleSettings {
    pub language: String,
    pub currency: String,
}

impl Default for LocaleSettings {
    fn default() -> Self {
        Self {
            language: "en".into(),
            currency: "INR".into(),
        }
    }
}

/// Where the UI language comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageSource {
    /// Always match the OS / device language.
    Platform,
    /// Fixed catalogue language chosen by the user.
    User,
}

impl LanguageSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Platform => "platform",
            Self::User => "user",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "platform" => Self::Platform,
            _ => Self::User,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LanguageInfo {
    pub code: &'static str,
    pub name_en: &'static str,
    pub native_name: &'static str,
    pub region: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct CurrencyInfo {
    pub code: &'static str,
    pub symbol: &'static str,
    pub name_en: &'static str,
    pub decimals: u8,
}

/// Worldwide language catalogue — every entry is fully translated (`t`).
pub const LANGUAGES: &[LanguageInfo] = &[
    // ——— English ———
    LanguageInfo { code: "en", name_en: "English", native_name: "English", region: "World" },
    // ——— India: scheduled + widely used ———
    LanguageInfo { code: "hi", name_en: "Hindi", native_name: "हिन्दी", region: "India" },
    LanguageInfo { code: "bn", name_en: "Bengali", native_name: "বাংলা", region: "India" },
    LanguageInfo { code: "te", name_en: "Telugu", native_name: "తెలుగు", region: "India" },
    LanguageInfo { code: "mr", name_en: "Marathi", native_name: "मराठी", region: "India" },
    LanguageInfo { code: "ta", name_en: "Tamil", native_name: "தமிழ்", region: "India" },
    LanguageInfo { code: "ur", name_en: "Urdu", native_name: "اردو", region: "India" },
    LanguageInfo { code: "gu", name_en: "Gujarati", native_name: "ગુજરાતી", region: "India" },
    LanguageInfo { code: "kn", name_en: "Kannada", native_name: "ಕನ್ನಡ", region: "India" },
    LanguageInfo { code: "ml", name_en: "Malayalam", native_name: "മലയാളം", region: "India" },
    LanguageInfo { code: "or", name_en: "Odia", native_name: "ଓଡ଼ିଆ", region: "India" },
    LanguageInfo { code: "pa", name_en: "Punjabi", native_name: "ਪੰਜਾਬੀ", region: "India" },
    LanguageInfo { code: "as", name_en: "Assamese", native_name: "অসমীয়া", region: "India" },
    LanguageInfo { code: "mai", name_en: "Maithili", native_name: "मैथिली", region: "India" },
    LanguageInfo { code: "sa", name_en: "Sanskrit", native_name: "संस्कृतम्", region: "India" },
    LanguageInfo { code: "ks", name_en: "Kashmiri", native_name: "كٲشُر", region: "India" },
    LanguageInfo { code: "ne", name_en: "Nepali", native_name: "नेपाली", region: "India" },
    LanguageInfo { code: "sd", name_en: "Sindhi", native_name: "سنڌي", region: "India" },
    LanguageInfo { code: "kok", name_en: "Konkani", native_name: "कोंकणी", region: "India" },
    LanguageInfo { code: "doi", name_en: "Dogri", native_name: "डोगरी", region: "India" },
    LanguageInfo { code: "mni", name_en: "Manipuri", native_name: "ꯃꯤꯇꯩꯂꯣꯟ", region: "India" },
    LanguageInfo { code: "sat", name_en: "Santali", native_name: "ᱥᱟᱱᱛᱟᱲᱤ", region: "India" },
    LanguageInfo { code: "brx", name_en: "Bodo", native_name: "बर'", region: "India" },
    // ——— India: additional widely spoken ———
    LanguageInfo { code: "bho", name_en: "Bhojpuri", native_name: "भोजपुरी", region: "India" },
    LanguageInfo { code: "awa", name_en: "Awadhi", native_name: "अवधी", region: "India" },
    LanguageInfo { code: "mag", name_en: "Magahi", native_name: "मगही", region: "India" },
    LanguageInfo { code: "hne", name_en: "Chhattisgarhi", native_name: "छत्तीसगढ़ी", region: "India" },
    LanguageInfo { code: "raj", name_en: "Rajasthani", native_name: "राजस्थानी", region: "India" },
    LanguageInfo { code: "tcy", name_en: "Tulu", native_name: "ತುಳು", region: "India" },
    LanguageInfo { code: "trp", name_en: "Kokborok", native_name: "ককবরক", region: "India" },
    LanguageInfo { code: "lus", name_en: "Mizo", native_name: "Mizo ṭawng", region: "India" },
    LanguageInfo { code: "kha", name_en: "Khasi", native_name: "Khasi", region: "India" },
    LanguageInfo { code: "gom", name_en: "Goan Konkani", native_name: "गोंयची कोंकणी", region: "India" },
    LanguageInfo { code: "bo", name_en: "Tibetan", native_name: "བོད་སྐད་", region: "India" },
    // ——— South Asia neighbours ———
    LanguageInfo { code: "si", name_en: "Sinhala", native_name: "සිංහල", region: "South Asia" },
    LanguageInfo { code: "dv", name_en: "Dhivehi", native_name: "ދިވެހި", region: "South Asia" },
    LanguageInfo { code: "ps", name_en: "Pashto", native_name: "پښتو", region: "South Asia" },
    LanguageInfo { code: "fa", name_en: "Persian", native_name: "فارسی", region: "Middle East" },
    // ——— East / Southeast Asia ———
    LanguageInfo { code: "zh", name_en: "Chinese (Simplified)", native_name: "中文", region: "East Asia" },
    LanguageInfo { code: "zh-Hant", name_en: "Chinese (Traditional)", native_name: "繁體中文", region: "East Asia" },
    LanguageInfo { code: "yue", name_en: "Cantonese", native_name: "粵語", region: "East Asia" },
    LanguageInfo { code: "ja", name_en: "Japanese", native_name: "日本語", region: "East Asia" },
    LanguageInfo { code: "ko", name_en: "Korean", native_name: "한국어", region: "East Asia" },
    LanguageInfo { code: "vi", name_en: "Vietnamese", native_name: "Tiếng Việt", region: "Southeast Asia" },
    LanguageInfo { code: "th", name_en: "Thai", native_name: "ไทย", region: "Southeast Asia" },
    LanguageInfo { code: "id", name_en: "Indonesian", native_name: "Bahasa Indonesia", region: "Southeast Asia" },
    LanguageInfo { code: "ms", name_en: "Malay", native_name: "Bahasa Melayu", region: "Southeast Asia" },
    LanguageInfo { code: "fil", name_en: "Filipino", native_name: "Filipino", region: "Southeast Asia" },
    LanguageInfo { code: "my", name_en: "Burmese", native_name: "မြန်မာ", region: "Southeast Asia" },
    LanguageInfo { code: "km", name_en: "Khmer", native_name: "ខ្មែរ", region: "Southeast Asia" },
    LanguageInfo { code: "lo", name_en: "Lao", native_name: "ລາວ", region: "Southeast Asia" },
    // ——— Middle East / Central Asia ———
    LanguageInfo { code: "ar", name_en: "Arabic", native_name: "العربية", region: "Middle East" },
    LanguageInfo { code: "he", name_en: "Hebrew", native_name: "עברית", region: "Middle East" },
    LanguageInfo { code: "tr", name_en: "Turkish", native_name: "Türkçe", region: "Middle East" },
    LanguageInfo { code: "az", name_en: "Azerbaijani", native_name: "Azərbaycan", region: "Central Asia" },
    LanguageInfo { code: "kk", name_en: "Kazakh", native_name: "Қазақша", region: "Central Asia" },
    LanguageInfo { code: "uz", name_en: "Uzbek", native_name: "Oʻzbekcha", region: "Central Asia" },
    LanguageInfo { code: "ky", name_en: "Kyrgyz", native_name: "Кыргызча", region: "Central Asia" },
    LanguageInfo { code: "tg", name_en: "Tajik", native_name: "Тоҷикӣ", region: "Central Asia" },
    LanguageInfo { code: "tk", name_en: "Turkmen", native_name: "Türkmençe", region: "Central Asia" },
    LanguageInfo { code: "mn", name_en: "Mongolian", native_name: "Монгол", region: "East Asia" },
    // ——— Europe ———
    LanguageInfo { code: "es", name_en: "Spanish", native_name: "Español", region: "Europe" },
    LanguageInfo { code: "fr", name_en: "French", native_name: "Français", region: "Europe" },
    LanguageInfo { code: "pt", name_en: "Portuguese", native_name: "Português", region: "Europe" },
    LanguageInfo { code: "de", name_en: "German", native_name: "Deutsch", region: "Europe" },
    LanguageInfo { code: "it", name_en: "Italian", native_name: "Italiano", region: "Europe" },
    LanguageInfo { code: "ru", name_en: "Russian", native_name: "Русский", region: "Europe" },
    LanguageInfo { code: "uk", name_en: "Ukrainian", native_name: "Українська", region: "Europe" },
    LanguageInfo { code: "pl", name_en: "Polish", native_name: "Polski", region: "Europe" },
    LanguageInfo { code: "nl", name_en: "Dutch", native_name: "Nederlands", region: "Europe" },
    LanguageInfo { code: "ro", name_en: "Romanian", native_name: "Română", region: "Europe" },
    LanguageInfo { code: "hu", name_en: "Hungarian", native_name: "Magyar", region: "Europe" },
    LanguageInfo { code: "cs", name_en: "Czech", native_name: "Čeština", region: "Europe" },
    LanguageInfo { code: "sk", name_en: "Slovak", native_name: "Slovenčina", region: "Europe" },
    LanguageInfo { code: "bg", name_en: "Bulgarian", native_name: "Български", region: "Europe" },
    LanguageInfo { code: "sr", name_en: "Serbian", native_name: "Српски", region: "Europe" },
    LanguageInfo { code: "hr", name_en: "Croatian", native_name: "Hrvatski", region: "Europe" },
    LanguageInfo { code: "bs", name_en: "Bosnian", native_name: "Bosanski", region: "Europe" },
    LanguageInfo { code: "sl", name_en: "Slovenian", native_name: "Slovenščina", region: "Europe" },
    LanguageInfo { code: "el", name_en: "Greek", native_name: "Ελληνικά", region: "Europe" },
    LanguageInfo { code: "sv", name_en: "Swedish", native_name: "Svenska", region: "Europe" },
    LanguageInfo { code: "no", name_en: "Norwegian", native_name: "Norsk", region: "Europe" },
    LanguageInfo { code: "da", name_en: "Danish", native_name: "Dansk", region: "Europe" },
    LanguageInfo { code: "fi", name_en: "Finnish", native_name: "Suomi", region: "Europe" },
    LanguageInfo { code: "is", name_en: "Icelandic", native_name: "Íslenska", region: "Europe" },
    LanguageInfo { code: "ga", name_en: "Irish", native_name: "Gaeilge", region: "Europe" },
    LanguageInfo { code: "cy", name_en: "Welsh", native_name: "Cymraeg", region: "Europe" },
    LanguageInfo { code: "ca", name_en: "Catalan", native_name: "Català", region: "Europe" },
    LanguageInfo { code: "eu", name_en: "Basque", native_name: "Euskara", region: "Europe" },
    LanguageInfo { code: "gl", name_en: "Galician", native_name: "Galego", region: "Europe" },
    LanguageInfo { code: "lt", name_en: "Lithuanian", native_name: "Lietuvių", region: "Europe" },
    LanguageInfo { code: "lv", name_en: "Latvian", native_name: "Latviešu", region: "Europe" },
    LanguageInfo { code: "et", name_en: "Estonian", native_name: "Eesti", region: "Europe" },
    LanguageInfo { code: "mt", name_en: "Maltese", native_name: "Malti", region: "Europe" },
    LanguageInfo { code: "sq", name_en: "Albanian", native_name: "Shqip", region: "Europe" },
    LanguageInfo { code: "mk", name_en: "Macedonian", native_name: "Македонски", region: "Europe" },
    LanguageInfo { code: "be", name_en: "Belarusian", native_name: "Беларуская", region: "Europe" },
    LanguageInfo { code: "ka", name_en: "Georgian", native_name: "ქართული", region: "Europe" },
    LanguageInfo { code: "hy", name_en: "Armenian", native_name: "Հայերեն", region: "Europe" },
    // ——— Africa ———
    LanguageInfo { code: "sw", name_en: "Swahili", native_name: "Kiswahili", region: "Africa" },
    LanguageInfo { code: "am", name_en: "Amharic", native_name: "አማርኛ", region: "Africa" },
    LanguageInfo { code: "ha", name_en: "Hausa", native_name: "Hausa", region: "Africa" },
    LanguageInfo { code: "yo", name_en: "Yoruba", native_name: "Yorùbá", region: "Africa" },
    LanguageInfo { code: "ig", name_en: "Igbo", native_name: "Igbo", region: "Africa" },
    LanguageInfo { code: "zu", name_en: "Zulu", native_name: "isiZulu", region: "Africa" },
    LanguageInfo { code: "xh", name_en: "Xhosa", native_name: "isiXhosa", region: "Africa" },
    LanguageInfo { code: "af", name_en: "Afrikaans", native_name: "Afrikaans", region: "Africa" },
    LanguageInfo { code: "so", name_en: "Somali", native_name: "Soomaali", region: "Africa" },
    LanguageInfo { code: "rw", name_en: "Kinyarwanda", native_name: "Ikinyarwanda", region: "Africa" },
    LanguageInfo { code: "mg", name_en: "Malagasy", native_name: "Malagasy", region: "Africa" },
    // ——— Americas ———
    LanguageInfo { code: "pt-BR", name_en: "Portuguese (Brazil)", native_name: "Português (Brasil)", region: "Americas" },
    LanguageInfo { code: "es-MX", name_en: "Spanish (Mexico)", native_name: "Español (México)", region: "Americas" },
    LanguageInfo { code: "ht", name_en: "Haitian Creole", native_name: "Kreyòl ayisyen", region: "Americas" },
    LanguageInfo { code: "qu", name_en: "Quechua", native_name: "Runa Simi", region: "Americas" },
    LanguageInfo { code: "gn", name_en: "Guarani", native_name: "Avañe'ẽ", region: "Americas" },
];

pub const CURRENCIES: &[CurrencyInfo] = &[
    CurrencyInfo { code: "INR", symbol: "₹", name_en: "Indian Rupee", decimals: 2 },
    CurrencyInfo { code: "USD", symbol: "$", name_en: "US Dollar", decimals: 2 },
    CurrencyInfo { code: "EUR", symbol: "€", name_en: "Euro", decimals: 2 },
    CurrencyInfo { code: "GBP", symbol: "£", name_en: "British Pound", decimals: 2 },
    CurrencyInfo { code: "JPY", symbol: "¥", name_en: "Japanese Yen", decimals: 0 },
    CurrencyInfo { code: "CNY", symbol: "¥", name_en: "Chinese Yuan", decimals: 2 },
    CurrencyInfo { code: "AED", symbol: "د.إ", name_en: "UAE Dirham", decimals: 2 },
    CurrencyInfo { code: "SAR", symbol: "﷼", name_en: "Saudi Riyal", decimals: 2 },
    CurrencyInfo { code: "QAR", symbol: "ر.ق", name_en: "Qatari Riyal", decimals: 2 },
    CurrencyInfo { code: "KWD", symbol: "د.ك", name_en: "Kuwaiti Dinar", decimals: 3 },
    CurrencyInfo { code: "BHD", symbol: ".د.ب", name_en: "Bahraini Dinar", decimals: 3 },
    CurrencyInfo { code: "OMR", symbol: "ر.ع.", name_en: "Omani Rial", decimals: 3 },
    CurrencyInfo { code: "SGD", symbol: "S$", name_en: "Singapore Dollar", decimals: 2 },
    CurrencyInfo { code: "AUD", symbol: "A$", name_en: "Australian Dollar", decimals: 2 },
    CurrencyInfo { code: "CAD", symbol: "C$", name_en: "Canadian Dollar", decimals: 2 },
    CurrencyInfo { code: "NZD", symbol: "NZ$", name_en: "New Zealand Dollar", decimals: 2 },
    CurrencyInfo { code: "CHF", symbol: "CHF", name_en: "Swiss Franc", decimals: 2 },
    CurrencyInfo { code: "HKD", symbol: "HK$", name_en: "Hong Kong Dollar", decimals: 2 },
    CurrencyInfo { code: "TWD", symbol: "NT$", name_en: "New Taiwan Dollar", decimals: 2 },
    CurrencyInfo { code: "KRW", symbol: "₩", name_en: "South Korean Won", decimals: 0 },
    CurrencyInfo { code: "MYR", symbol: "RM", name_en: "Malaysian Ringgit", decimals: 2 },
    CurrencyInfo { code: "THB", symbol: "฿", name_en: "Thai Baht", decimals: 2 },
    CurrencyInfo { code: "IDR", symbol: "Rp", name_en: "Indonesian Rupiah", decimals: 0 },
    CurrencyInfo { code: "PHP", symbol: "₱", name_en: "Philippine Peso", decimals: 2 },
    CurrencyInfo { code: "VND", symbol: "₫", name_en: "Vietnamese Dong", decimals: 0 },
    CurrencyInfo { code: "BRL", symbol: "R$", name_en: "Brazilian Real", decimals: 2 },
    CurrencyInfo { code: "MXN", symbol: "MX$", name_en: "Mexican Peso", decimals: 2 },
    CurrencyInfo { code: "ARS", symbol: "AR$", name_en: "Argentine Peso", decimals: 2 },
    CurrencyInfo { code: "CLP", symbol: "CL$", name_en: "Chilean Peso", decimals: 0 },
    CurrencyInfo { code: "COP", symbol: "CO$", name_en: "Colombian Peso", decimals: 2 },
    CurrencyInfo { code: "PEN", symbol: "S/", name_en: "Peruvian Sol", decimals: 2 },
    CurrencyInfo { code: "ZAR", symbol: "R", name_en: "South African Rand", decimals: 2 },
    CurrencyInfo { code: "NGN", symbol: "₦", name_en: "Nigerian Naira", decimals: 2 },
    CurrencyInfo { code: "KES", symbol: "KSh", name_en: "Kenyan Shilling", decimals: 2 },
    CurrencyInfo { code: "GHS", symbol: "GH₵", name_en: "Ghanaian Cedi", decimals: 2 },
    CurrencyInfo { code: "EGP", symbol: "E£", name_en: "Egyptian Pound", decimals: 2 },
    CurrencyInfo { code: "MAD", symbol: "د.م.", name_en: "Moroccan Dirham", decimals: 2 },
    CurrencyInfo { code: "TRY", symbol: "₺", name_en: "Turkish Lira", decimals: 2 },
    CurrencyInfo { code: "RUB", symbol: "₽", name_en: "Russian Ruble", decimals: 2 },
    CurrencyInfo { code: "UAH", symbol: "₴", name_en: "Ukrainian Hryvnia", decimals: 2 },
    CurrencyInfo { code: "PLN", symbol: "zł", name_en: "Polish Zloty", decimals: 2 },
    CurrencyInfo { code: "CZK", symbol: "Kč", name_en: "Czech Koruna", decimals: 2 },
    CurrencyInfo { code: "SEK", symbol: "kr", name_en: "Swedish Krona", decimals: 2 },
    CurrencyInfo { code: "NOK", symbol: "kr", name_en: "Norwegian Krone", decimals: 2 },
    CurrencyInfo { code: "DKK", symbol: "kr", name_en: "Danish Krone", decimals: 2 },
    CurrencyInfo { code: "HUF", symbol: "Ft", name_en: "Hungarian Forint", decimals: 0 },
    CurrencyInfo { code: "RON", symbol: "lei", name_en: "Romanian Leu", decimals: 2 },
    CurrencyInfo { code: "ILS", symbol: "₪", name_en: "Israeli Shekel", decimals: 2 },
    CurrencyInfo { code: "PKR", symbol: "₨", name_en: "Pakistani Rupee", decimals: 2 },
    CurrencyInfo { code: "BDT", symbol: "৳", name_en: "Bangladeshi Taka", decimals: 2 },
    CurrencyInfo { code: "LKR", symbol: "Rs", name_en: "Sri Lankan Rupee", decimals: 2 },
    CurrencyInfo { code: "NPR", symbol: "रू", name_en: "Nepalese Rupee", decimals: 2 },
    CurrencyInfo { code: "MVR", symbol: "Rf", name_en: "Maldivian Rufiyaa", decimals: 2 },
    CurrencyInfo { code: "BTN", symbol: "Nu.", name_en: "Bhutanese Ngultrum", decimals: 2 },
    CurrencyInfo { code: "AFN", symbol: "؋", name_en: "Afghan Afghani", decimals: 2 },
    CurrencyInfo { code: "MMK", symbol: "K", name_en: "Myanmar Kyat", decimals: 0 },
    CurrencyInfo { code: "KHR", symbol: "៛", name_en: "Cambodian Riel", decimals: 0 },
    CurrencyInfo { code: "LAK", symbol: "₭", name_en: "Lao Kip", decimals: 0 },
];


/// Languages written right-to-left. Makepad shapes and bidi-orders the
/// glyphs itself; the app uses this to right-align static text (labels,
/// help prose, input fields) while a right-to-left language is active.
pub fn is_rtl(lang: &str) -> bool {
    let primary = lang
        .split(['-', '_'])
        .next()
        .unwrap_or(lang)
        .to_ascii_lowercase();
    matches!(
        primary.as_str(),
        "ar" | "ur" | "fa" | "he" | "dv" | "ps" | "sd" | "ks" | "yi" | "ckb" | "ug"
    )
}

const RLM: char = '\u{200F}';

/// Copy for a right-to-left language, marked for Makepad's text layout.
///
/// A RIGHT-TO-LEFT MARK starts every paragraph, so Makepad lays it out right
/// to left on every row (vendor patch `rtl_paragraph_direction`). Same rules as
/// `sites/_shared/i18n/site_i18n.rs` `rtl_marks` — block markers stay first.
pub fn rtl_marks(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 3 * (1 + text.matches('\n').count()));
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let at = block_marker_len(line);
        out.push_str(&line[..at]);
        if !line.trim().is_empty() && !line[at..].starts_with(RLM) {
            out.push(RLM);
        }
        out.push_str(&line[at..]);
    }
    out
}

/// Bytes of `line` taken by Markdown block markers (`# `, `> `, `- `, `+ `,
/// `* `, `1. `, `1) `) with their indentation, nested ones included; 0 when
/// the line starts with none.
fn block_marker_len(line: &str) -> usize {
    let bytes = line.as_bytes();
    let (mut at, mut end) = (0, 0);
    loop {
        while bytes.get(at) == Some(&b' ') {
            at += 1;
        }
        let rest = &line[at..];
        let marker = match rest.bytes().next() {
            Some(b'#') => rest.bytes().take_while(|&b| b == b'#').count(),
            Some(b'>' | b'-' | b'+' | b'*') => 1,
            Some(b'0'..=b'9') => {
                let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
                if rest[digits..].starts_with(['.', ')']) {
                    digits + 1
                } else {
                    0
                }
            }
            _ => 0,
        };
        if marker == 0 || !rest[marker..].starts_with(' ') {
            return end;
        }
        at += marker + 1;
        end = at;
    }
}

fn rtl_locale_text(lang: &str, text: String) -> String {
    if is_rtl(lang) {
        rtl_marks(&text)
    } else {
        text
    }
}

pub fn language_by_code(code: &str) -> Option<&'static LanguageInfo> {
    LANGUAGES.iter().find(|l| l.code == code)
}

pub fn currency_by_code(code: &str) -> Option<&'static CurrencyInfo> {
    CURRENCIES.iter().find(|c| c.code == code)
}

/// Map a BCP-47 / POSIX locale tag (e.g. `hi_IN.UTF-8`, `zh-TW`) onto a
/// catalogue language code. Unknown tags fall back to `en`.
pub fn match_language_tag(tag: &str) -> String {
    let cleaned = tag.trim();
    if cleaned.is_empty()
        || cleaned.eq_ignore_ascii_case("C")
        || cleaned.eq_ignore_ascii_case("POSIX")
    {
        return "en".into();
    }
    // Strip encoding / modifier: `en_IN.UTF-8` → `en_IN`, `sr@latin` → `sr`.
    let no_encoding = cleaned.split(['.', '@']).next().unwrap_or(cleaned);
    let normalized = no_encoding.replace('_', "-");
    if let Some(info) = language_by_code(&normalized) {
        return info.code.into();
    }
    if let Some(info) = LANGUAGES
        .iter()
        .find(|l| l.code.eq_ignore_ascii_case(&normalized))
    {
        return info.code.into();
    }
    let lower = normalized.to_ascii_lowercase();
    if lower.starts_with("zh-hant")
        || lower.starts_with("zh-tw")
        || lower.starts_with("zh-hk")
        || lower.starts_with("zh-mo")
    {
        return "zh-Hant".into();
    }
    if lower.starts_with("zh") {
        return "zh".into();
    }
    let primary = lower.split('-').next().unwrap_or("en");
    // Other names for catalogue languages: Tagalog, Norwegian Bokmål /
    // Nynorsk, and the legacy ISO codes older Android still reports.
    let primary = match primary {
        "tl" => "fil",
        "nb" | "nn" => "no",
        "iw" => "he",
        "in" => "id",
        "ji" => "yi",
        "mo" => "ro",
        "sh" => "sr",
        other => other,
    };
    if let Some(info) = language_by_code(primary) {
        return info.code.into();
    }
    "en".into()
}

/// Best-effort language from the OS (Android / desktop locale, else `LANG`).
pub fn detect_platform_language() -> String {
    let tag = sys_locale::get_locale()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::env::var("LC_ALL").ok())
        .or_else(|| std::env::var("LC_MESSAGES").ok())
        .or_else(|| std::env::var("LANG").ok())
        .unwrap_or_else(|| "en".into());
    match_language_tag(&tag)
}

/// Money in the shop's own number style: `₹1,234.50`, `1.234,50 €`-style
/// separators, Swiss `1'234.50`, or no grouping at all.
pub fn format_money_ex(
    minor_units: i64,
    currency_code: &str,
    decimal_sep: &str,
    thousands_sep: &str,
) -> String {
    let info = currency_by_code(currency_code).unwrap_or(&CURRENCIES[0]);
    let decimal_sep = if decimal_sep.is_empty() { "." } else { decimal_sep };
    let sign = if minor_units < 0 { "-" } else { "" };
    let abs = minor_units.abs();
    let factor = 10i64.pow(info.decimals as u32);
    let major = group_thousands(abs / factor, thousands_sep);
    if info.decimals == 0 {
        return format!("{sign}{}{major}", info.symbol);
    }
    let width = info.decimals as usize;
    let minor = abs % factor;
    format!(
        "{sign}{}{major}{decimal_sep}{minor:0width$}",
        info.symbol,
        minor = minor,
        width = width
    )
}

/// Default number style (`.` decimal, `,` groups) — used wherever no fiscal
/// settings are at hand.
pub fn format_money(minor_units: i64, currency_code: &str) -> String {
    format_money_ex(minor_units, currency_code, ".", ",")
}

/// Three-digit grouping. An empty separator leaves the digits untouched.
fn group_thousands(major: i64, sep: &str) -> String {
    let digits = major.to_string();
    if sep.is_empty() || digits.len() <= 3 {
        return digits;
    }
    let bytes = digits.as_bytes();
    let head = bytes.len() % 3;
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 * sep.len());
    if head > 0 {
        out.push_str(&digits[..head]);
    }
    for (i, chunk) in bytes[head..].chunks(3).enumerate() {
        if i > 0 || head > 0 {
            out.push_str(sep);
        }
        out.push_str(std::str::from_utf8(chunk).unwrap_or_default());
    }
    out
}

/// Major-unit string for editable price fields (no currency symbol).
pub fn format_major_input(minor_units: i64, currency_code: &str) -> String {
    format_major_input_ex(minor_units, currency_code, ".")
}

/// Same, written with the shop's decimal mark. Never grouped: grouping marks
/// in an edit field are noise the seller has to delete.
pub fn format_major_input_ex(
    minor_units: i64,
    currency_code: &str,
    decimal_sep: &str,
) -> String {
    let decimal_sep = if decimal_sep.is_empty() { "." } else { decimal_sep };
    let decimals = currency_by_code(currency_code)
        .map(|c| c.decimals)
        .unwrap_or(2);
    let sign = if minor_units < 0 { "-" } else { "" };
    let abs = minor_units.abs();
    if decimals == 0 {
        return format!("{sign}{abs}");
    }
    let factor = 10i64.pow(decimals as u32);
    let major = abs / factor;
    let minor = abs % factor;
    if minor == 0 {
        format!("{sign}{major}")
    } else {
        let frac = format!("{minor:0width$}", width = decimals as usize);
        let frac = frac.trim_end_matches('0');
        format!("{sign}{major}{decimal_sep}{frac}")
    }
}

/// Parse a seller-typed major amount into minor units.
///
/// Works whatever keyboard and habit the seller has: `50`, `13.5`, `13,5`,
/// `1,234.50`, `1.234,50`, `1 234,50`, `1'234.50`. When both marks appear the
/// *last* one is the decimal; a lone mark is the decimal unless it sits
/// exactly three digits from the end, which is grouping the world over.
pub fn parse_major_input(text: &str, currency_code: &str) -> Result<i64, String> {
    use rust_decimal::Decimal;
    use std::str::FromStr;

    let decimals = currency_by_code(currency_code)
        .map(|c| c.decimals)
        .unwrap_or(2) as u32;
    let text = normalize_major_input(text.trim(), decimals as usize);
    if text.is_empty() {
        return Err("Amount required".into());
    }
    let negative = text.starts_with('-');
    let text = text.trim_start_matches('+').trim_start_matches('-');
    if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err("Invalid amount".into());
    }
    if text.matches('.').count() > 1 {
        return Err("Invalid amount".into());
    }
    let major = Decimal::from_str(text).map_err(|_| "Invalid amount".to_string())?;
    if major.fract() != Decimal::ZERO {
        let scale = major.normalize().scale();
        if scale > decimals {
            return Err("Too many decimal places".into());
        }
    }
    let mut minor = crate::precise::major_to_minor(major.abs(), decimals)?;
    if negative {
        minor = minor
            .checked_neg()
            .ok_or_else(|| "Amount overflow".to_string())?;
    }
    Ok(minor)
}

/// Percent typed by a seller (`10`, `12.5`, `10,5`, `10 %`) as basis points.
/// A percentage carries two decimals, so hundredths of a percent *are* bps.
pub fn parse_percent_bps(text: &str) -> Result<i64, String> {
    let text = text.trim().trim_end_matches('%').trim();
    if text.is_empty() {
        return Ok(0);
    }
    let bps = parse_major_input(text, "USD").map_err(|_| "Invalid percent".to_string())?;
    if !(0..=10_000).contains(&bps) {
        return Err("Percent must be between 0 and 100".into());
    }
    Ok(bps)
}

/// `1_250` → `12.5`, written with the shop's decimal mark. Empty at zero, so
/// the edit field shows its placeholder instead of a meaningless 0.
pub fn format_percent_bps(bps: i64, decimal_sep: &str) -> String {
    if bps <= 0 {
        return String::new();
    }
    format_major_input_ex(bps, "USD", decimal_sep)
}

/// Rewrite a typed amount into plain `-1234.50` form: group marks gone and a
/// single `.` decimal, whichever local convention the seller used.
fn normalize_major_input(text: &str, decimals: usize) -> String {
    // Spaces and apostrophes only ever group, never separate decimals.
    let stripped: String = text
        .chars()
        .filter(|c| !matches!(c, ' ' | '\u{00a0}' | '\u{202f}' | '\''))
        .collect();
    let decimal_at = match (stripped.rfind('.'), stripped.rfind(',')) {
        (Some(dot), Some(comma)) => Some(dot.max(comma)),
        (Some(dot), None) => decimal_or_group(&stripped, '.', dot, decimals),
        (None, Some(comma)) => decimal_or_group(&stripped, ',', comma, decimals),
        (None, None) => None,
    };
    stripped
        .char_indices()
        .filter_map(|(i, c)| match c {
            '.' | ',' if Some(i) == decimal_at => Some('.'),
            '.' | ',' => None,
            other => Some(other),
        })
        .collect()
}

/// A lone mark is the decimal unless it sits exactly three digits from the
/// end — `1,234` and `1.234` are thousands everywhere except in the handful
/// of currencies that really do carry three decimals.
fn decimal_or_group(text: &str, mark: char, at: usize, decimals: usize) -> Option<usize> {
    if text.matches(mark).count() > 1 {
        return None;
    }
    let after = text.len() - at - mark.len_utf8();
    if after == 3 && decimals != 3 {
        return None;
    }
    Some(at)
}

fn en(key: &str) -> String {
    match key {
        "unlock" => "Unlock",
        "sell" => "Order",
        "buy" => "Buy",
        "books" => "Day book",
        "books_help" => "Today’s position. Order = orders in. Buy = purchases & expenses. Parties = credit customers & suppliers.",
        "buy_help" => "Expense vouchers and supplier bills (money out). On-account stays on the party ledger.",
        "sell_money_in" => "Take an order",
        "buy_money_out" => "Expense / supplier bill",
        "record_purchase" => "Record purchase",
        "add_expense" => "Expense voucher",
        "bank_book" => "Bank book",
        "credit_help" => "Party id is unique (names may repeat). A Customer runs a khata tab (owes us); a Supplier sells us stock (we owe them); both is fine. Ledgers stay separate; reports show net.",
        "party_kind_ph" => "Roles (Customer, Supplier…)",
        "reports_help" => "Day book, debtors & creditors, bank book, expense vouchers, profit & loss.",
        // Short chip labels — long titles wrap into irregular SegBtn ovals on phone.
        "reports_today" => "Today",
        "reports_month" => "This month",
        "reports_aging" => "Outstanding",
        "reports_balance_sheet" => "Balance",
        "reports" => "Bank book & P&L",
        "refresh" => "Refresh",
        "undo" => "Undo",
        "stock_minus" => "− Stock",
        "stock_plus" => "+ Stock",
        "settle_cash" => "Settle cash",
        "settle_card" => "Settle card",
        "items" => "Menu & items",
        // Short bottom-nav / rail chrome — never the long page title.
        "nav_items" => "Menu",
        "items_help" => "Tap an item to edit it. New item clears the form. Sales already recorded keep the name they were charged with.",
        "add_item" => "Add item",
        "new_item" => "New item",
        "adding_item" => "Adding a new item",
        "editing_item" => "Editing",
        "save" => "Save",
        "remove" => "Remove",
        // Remove archives: these rows are the items taken off the menu, and
        // Restore puts one back exactly as it was.
        "removed_items" => "Removed items",
        "removed_help" => "Restore puts the item back on the menu exactly as it was — price, photo and category. Our shelf of dishes is never removed, so a dish can always be added again.",
        "restore_item" => "Restore",
        "empty_catalog" => "No dishes yet.",
        "total" => "Total",
        "cash" => "Cash",
        "upi" => "UPI",
        "card" => "Card",
        "credit" => "Parties",
        "clear" => "Clear",
        "today_prefix" => "Today",
        "owed" => "outstanding",
        "back" => "Back",
        "sold_out" => "Unavailable",
        "restock" => "Restock",
        "mark_unavailable" => "Mark unavailable",
        "not_tracked" => "Not tracked",
        "in_stock" => "in stock",
        "marked_sold_out" => "Marked unavailable",
        "na" => "N/A",
        "qty" => "Wt/Qty",
        "actual" => "Actual",
        "applied" => "Applied",
        "note_ph" => "Note (optional)",
        "rounded" => "ROUNDED",
        "split" => "Split",
        "send_kot" => "Send KOT",
        "send_kot_to" => "Send → {kitchens}",
        "send_kot_again" => "Add dishes for next KOT",
        "send_kot_held" => "Held dishes — unhold to send",
        "reprint_kot" => "Print selected again",
        "reprint_kot_ok" => "Printed {n} dish(es) again · {slips} slip(s) → {kitchens}",
        "reprint_kot_needed" => "Send a KOT first — then include dishes and print selected again",
        "reprint_kot_none_selected" => "Every sent dish is skipped — tap In print on the ones to reprint",
        "reprint_kot_client" => "Print again ({n}) for {place} sent — kitchen prints at the Server",
        "print_cancelled_kot" => "Print all cancelled",
        "print_cancelled_kot_ok" => "Printed {n} cancelled dish(es) · {slips} slip(s) → {kitchens}",
        "print_cancelled_kot_needed" => "Open a table with cancelled dishes first",
        "print_cancelled_kot_none" => "No cancelled dishes on this order",
        "print_cancelled_kot_client" => "Print cancelled ({n}) for {place} sent — kitchen prints at the Server",
        "kot_banner" => "Kind banner",
        "kot_item_prefix" => "Item prefix",
        "kot_strike" => "Strike dish name",
        "kot_strike_note" => "Strike dish note",
        "kot_strike_on" => "On",
        "kot_strike_off" => "Off",
        "bill_item_layout" => "Item layout",
        "bill_item_layout_columns" => "Columns",
        "bill_item_layout_stacked" => "Stacked",
        "bill_item_header" => "Column headers",
        "bill_item_name" => "Dish name",
        "bill_item_qty" => "Qty",
        "bill_item_price" => "Price",
        "bill_item_amount" => "Amount",
        "bill_item_note" => "Dish note",
        "bill_item_col_sep" => "Column rules",
        "slip_columns" => "Columns",
        "slip_col_header" => "Header",
        "bill_line_logo" => "Logo",
        "bill_line_shop" => "Shop",
        "bill_line_address" => "Address",
        "bill_line_fssai" => "FSSAI",
        "bill_line_title" => "Title",
        "bill_line_customer" => "Customer",
        "bill_line_bill_no" => "Bill no",
        "bill_line_time" => "Time",
        "bill_line_cashier" => "Cashier",
        "bill_meta_empty_help" => "When empty",
        "bill_meta_empty_always" => "Always show",
        "bill_meta_empty_omit" => "Omit when empty",
        "bill_custom_add" => "Add line",
        "bill_custom_remove" => "Remove",
        "bill_custom_line" => "Custom line",
        "bill_custom_value_ph" => "Text printed on every bill",
        "bill_preview_sample" => "Sample",
        "bill_preview_running" => "Open order",
        "bill_preview_sale" => "Settled bill",
        "kot_preview_sample" => "Sample",
        "kot_preview_ticket" => "Kitchen ticket",
        "bill_line_table" => "Table",
        "bill_line_items" => "Items",
        "bill_line_total" => "Total",
        "bill_line_footer" => "Footer",
        "bill_line_upi" => "UPI",
        "bill_logo_picture" => "Picture",
        "bill_logo_help" => "Width and Height in px. Blank follows the picture: one blank keeps its shape, both blank use its own size; both set fit it inside, never stretched. No picture: a shown Logo keeps its Height as blank space; Hide removes it.",
        "bill_logo_choose" => "Choose picture",
        "bill_logo_remove" => "Remove picture",
        "bill_logo_none" => "No picture",
        "bill_logo_unreadable" => "Not a picture this app can read",
        "bill_logo_width" => "Width (px)",
        "bill_logo_height" => "Height (px)",
        "bill_logo_tones" => "Greys",
        "bill_logo_tones_help" => "Solid: each dot black or white, for crisp logos. Shaded: greys become fine dot patterns, for photos and soft shading.",
        "bill_logo_solid" => "Solid",
        "bill_logo_shaded" => "Shaded",
        "slip_col_width" => "Width (mm)",
        "slip_col_start" => "Start space (px)",
        "slip_col_end" => "End space (px)",
        "slip_columns_help" => "Each column’s width includes its start and end space. Text wraps inside its column; what lies past the content width is cut, on paper and in the preview.",
        "bill_total_qty_label" => "Total qty label",
        "bill_total_subtotal_label" => "Sub total label",
        "bill_total_grand_label" => "Grand total label",
        "bill_total_paid_label" => "Paid total label",
        "bill_meta_pair" => "Share line with",
        "bill_pair_alone" => "Alone",
        "bill_item_piece_on" => "On",
        "bill_item_piece_off" => "Off",
        "bill_total_qty" => "Total qty",
        "bill_total_subtotal" => "Sub total",
        "bill_total_grand" => "Grand total",
        "bill_total_number_under" => "Number under",
        "bill_total_caption_under" => "Caption under",
        "bill_total_own_line" => "Own line",
        "bill_total_caption_with" => "With the number",
        "bill_total_caption_none" => "No caption",
        "bill_total_caption_span_off" => "Caption one column",
        "bill_total_caption_span_on" => "Span to the number",
        "bill_total_place_help" => "Own line prints this total by itself. Under a column, its number is printed in that item column, in this line's size and weight; totals share a row until a column is taken, then a new row starts. The caption goes with the number, under another column, or is left out. Caption under a column left of the number can Span to the number — merging those columns so the caption uses that space. Tax, service, rounding and payment lines follow Sub total.",
        "reprint_incl" => "In print",
        "reprint_skip" => "Skip",
        "reprint_skip_meta" => "Skip recovery print",
        "kot_dest_hint" => "Prints on the printers you assigned to {kitchens} in Settings → Printers",
        "kot_sent_hint" => "Last KOT went to {kitchens}. Tap to add dishes for the next ticket — or Print KOT again for the same one.",
        // Send KOT outcomes (shop device) — the counter reads these mid-rush, in
        // the staff's language; the snack kind is set in code, not guessed
        // from English words (`kot_sent_status`).
        "kot_sent_printing" => "KOT sent to {kitchens} — printing",
        "kot_sent_not_printed" => "KOT sent to {kitchens} but NOT printed: {why}. Tell the kitchen, then fix the printer and print it again.",
        "kot_sent_screen" => "KOT sent to {kitchens}",
        // Waiter's tablet: queued for the Server, which prints.
        "kot_queued_shop" => "KOT for {place} → {kitchens} saved; the shop device prints it",
        "kot_job_label" => "KOT for {place} → {kitchens}",
        "kot_job_reached" => "KOT for {place} reached {kitchens}",
        "kot_unassigned" => "Kitchen (no station)",
        "kot_unassigned_held" => "Held {n} dish(es) without a station — unhold on the line to send",
        "kot_station_ph" => "Kitchen",
        "kot_station_dd" => "Kitchen",
        "kot_station_dd_n" => "Kitchen · {stations}",
        "kot_set_station" => "Use this station",
        "kot_station_applied" => "Station set on {n} dish(es): {station}",
        "kot_station_cleared" => "Station cleared from {n} dish(es): {station}",
        "kot_station_needed" => "Pick a kitchen station first",
        "kot_station_not_allowed" => "Not allowed to use kitchen: {station}",
        "kot_station_none" => "No kitchen stations yet — add one under Kitchen or Settings → Areas · stations",
        "hold_send" => "Hold",
        "hold_send_on" => "Held",
        "hold_send_meta" => "Held — not this KOT",
        "station_remove" => "Remove station",
        "station_remove_ph" => "Tap a station to remove it",
        "station_removed" => "Station removed: {name}",
        "settings_hub_help" => "Open one area at a time — less scrolling, clearer choices.",
        "settings_sec_language" => "Language & currency",
        "settings_sec_country" => "Country & tax",
        // Owner language (not "LAN" / "Server/Client" jargon). DeviceSetup
        // still says Server Mode / Client Mode for the one-time choice.
        "settings_sec_tills" => "Other devices",
        "settings_sec_brand" => "Your brand",
        "settings_sec_units" => "Units & conversions",
        "settings_sec_pickers" => "Areas · stations · tax rates",
        "settings_sec_printers" => "Printers",
        "settings_sec_bill" => "Bill & KOT format",
        "settings_sec_selling" => "Schemes & sales",
        "bill_kot_tab_bill" => "Bill",
        "bill_kot_tab_kot" => "KOT",
        "bill_kot_tab_wa" => "WhatsApp",
        "wa_format_note" => "Sent on WhatsApp as a PDF on A4 pages; a long bill goes on to more pages. Until you change it here, it stays the same as the bill.",
        "wa_format_reset_done" => "The WhatsApp bill is the same as the bill again",
        "bill_kot_tab_sms" => "SMS",
        "sms_bill_default" => "Thank you for visiting {shop}. Bill {bill_no}, total {total}, {date}.",
        "sms_format_note" => "Sent as a text message from the shop's SMS phone to the customer's number. Write your own text or keep this one; tap a field to add it.",
        "sms_format_ph" => "Your bill SMS text",
        "sms_count_line" => "Each bill uses {n} SMS: {used} characters, one SMS holds {per}.",
        "sms_no_gateway" => "No SMS phone is paired yet. Pair it in Settings → {section}; then the counter can tick SMS.",
        "sms_format_reset_done" => "The bill SMS uses the ready-made text again",
        "sms_send_bill" => "Send SMS",
        "sms_bill_waits" => "the bill SMS waits: the SMS phone is not answering",
        "settings_sec_alerts" => "Alerts",
        "alerts_help" => "How long status messages stay on screen for you (this login).",
        "snack_secs_ph" => "Seconds (3–60, default 10)",
        "snack_secs_save" => "Save alert time",
        "snack_secs_saved" => "Alert time saved — {n} seconds",
        "settings_sec_whatsapp" => "WhatsApp",
        "settings_sec_sms" => "Local SMS",
        "sms_local_help" => "On the phone: SMS Gateway, Allow a new app, then type that 6-digit code here. Same Wi-Fi. With no phone paired, SMS stays queued and the counter keeps working.",
        "sms_local_code_ph" => "6-digit Allow code",
        "sms_local_pair" => "Pair phone",
        "sms_local_forget" => "Forget phone",
        "sms_local_unpaired" => "No phone paired — SMS stays queued",
        "sms_local_paired" => "Paired · {url}",
        "sms_local_server_only" => "Pair the SMS phone on the shop device",
        "sms_local_pairing" => "Looking for the phone on Wi-Fi…",
        "sms_local_paired_ok" => "Phone paired. Queued SMS will send.",
        "sms_local_forgotten" => "SMS phone forgotten. Queued messages stay queued.",
        "sms_local_bad_code" => "Enter the 6-digit code from SMS Gateway",
        "sms_local_busy" => "Already looking for the phone",
        "sms_local_not_allowed" => "Not allowed to change SMS pairing",
        "sms_local_not_answering" => "The phone has not answered since {time}. SMS stays queued: keep the phone on the shop Wi-Fi with SMS Gateway open. If it now has another address, Forget phone and pair it again.",
        "sms_local_refused" => "The phone no longer accepts this till (SMS Gateway was reinstalled, or this till was removed there). SMS stays queued: Forget phone and pair it again.",
        "whatsapp_disconnect" => "Disconnect",
        "whatsapp_send_bill" => "Send via WhatsApp",
        "whatsapp_consent" => "WhatsApp OK",
        "whatsapp_consent_help" => "Guest agreed to receive WhatsApp messages. A phone number alone is not consent.",
        "whatsapp_server_only" => "Configure WhatsApp on the shop Server device",
        "settings_sec_cloud" => "Khaynjo account",
        "settings_sec_backup" => "Backup & restore",
        "settings_cloud_help" => "Sign in here with email and password. Links this shop for live cloud sync. Owner PIN is asked when the shop is not linked yet.",
        "settings_sec_diag" => "Diagnostics",
        "settings_sec_privacy" => "Privacy",
        "settings_sec_updates" => "App updates",
        "upd_help" => "Khaynjo looks for a new version twice a day. Nothing is installed until you tap. Before it restarts, a copy of the books is saved, and other devices connected to this one reconnect by themselves.",
        "upd_from_play" => "from Google Play",
        "upd_from_apk" => "installed outside Google Play",
        "upd_from_msstore" => "from the Microsoft Store",
        "upd_from_msi" => "from the Windows installer",
        "upd_from_linux" => "for Linux",
        "upd_from_dev" => "a development build",
        "upd_this_version" => "This device has Khaynjo {version}, {source}.",
        "upd_checking" => "Looking for a new version…",
        "upd_up_to_date" => "Khaynjo is up to date.",
        "upd_available" => "{name} is available.",
        "upd_new_khaynjo" => "A new Khaynjo",
        "upd_bar_downloading" => "Getting {name}… {pct}%",
        "upd_bar_ready" => "{name} is ready. Restart Khaynjo when you have a minute.",
        "upd_bar_installing" => "Installing the update. Khaynjo opens again by itself.",
        "upd_last_checked" => "Last looked: {time}",
        "upd_note_dev" => "Development builds are updated by building them again.",
        "upd_note_restart" => "Restart closes Khaynjo for about a minute. A copy of the books is saved first. Other devices connected to this one wait and reconnect.",
        "upd_note_listing" => "The store's page opens, with its Update button.",
        "upd_note_play" => "Google Play downloads it in the background. Orders go on meanwhile.",
        "upd_note_store" => "The Microsoft Store downloads it in the background. Orders go on meanwhile.",
        "upd_note_download" => "It downloads in the background and is checked before anything is installed. Orders go on meanwhile.",
        "upd_btn_update" => "Update",
        "upd_btn_restart" => "Restart now",
        "upd_btn_check" => "Check for updates",
        "upd_btn_open_play" => "Open Google Play",
        "upd_btn_open_store" => "Open Microsoft Store",
        "upd_finish_order_first" => "Finish or park the order on this device first, then restart to update.",
        "upd_backup_failed" => "The update waits: the copy of the books could not be saved ({error}).",
        "upd_err_check" => "Could not look for updates. Check the internet and try again.",
        "upd_err_download" => "The update did not download completely. Try again.",
        "upd_err_install" => "The update could not start. Try again in a while.",
        "upd_err_untrusted" => "The update file could not be trusted, so nothing was installed. Try again later.",
        "upd_err_unavailable" => "Update information isn't available right now. Try again later.",
        "upd_err_store" => "The Microsoft Store could not update Khaynjo from inside the app. Open the Store to update.",
        "settings_grp_shop" => "Your shop",
        "settings_grp_selling" => "Selling",
        "settings_grp_printing" => "Printing",
        "settings_grp_people" => "People",
        "settings_grp_devices" => "Devices & data",
        "settings_grp_cloud" => "Messages & cloud",
        "settings_side_menu" => "Sidebar: which screens show, and their order",
        "settings_side_menu_title" => "Sidebar",
        "diag_privacy_help" => "Logs stay on this device. Secrets (PIN, passwords) are never stored. Sharing a package off the device needs your explicit approval each time — never sold or given to third parties.",
        "diag_level" => "Detail level",
        "diag_level_error" => "Errors",
        "diag_level_warn" => "Warnings",
        "diag_level_info" => "Info",
        "diag_level_debug" => "Debug",
        "diag_support_start" => "Start 30-min support session",
        "diag_support_stop" => "End support session",
        "diag_support_started" => "Support session on — Debug detail for 30 minutes",
        "diag_support_ended" => "Support session ended",
        "diag_export_local" => "Export local copy",
        "diag_export_local_done" => "Local diagnostics ready at {path} — pick where to save a copy",
        "diag_approve_send" => "Approve share off this device",
        "diag_send_help" => "Approval is one package, then expires. Temporary — used only to fix or improve the product. Not shared with third parties. Works on Linux, Windows, macOS, and Android.",
        "diag_send_approved" => "Share approved for one package (expires soon)",
        "diag_export_send" => "Create share package (needs approval)",
        "diag_export_send_done" => "Share package ready at {path} — pick where to save, then send only to Kumkaj support",
        "diag_save_bundle" => "Save diagnostics copy",
        "diag_bundle_saved" => "Diagnostics copy saved to {path}",
        "diag_bundle_failed" => "Could not save the diagnostics copy — try again",
        "diag_clear" => "Clear diagnostic logs",
        "diag_cleared" => "Diagnostic logs cleared",
        "sidebar_settings_help" => "Same icons as the side rail. Use ↑ ↓ to reorder. Flip the switch to show or hide. Settings and Lock always stay on the bar.",
        "sidebar_always_on_short" => "Always on",
        "sidebar_menu_items" => "Menu & Items",
        "sidebar_enable_all" => "Enable All",
        "sidebar_disable_all" => "Disable All",
        "sidebar_order_saved" => "Sidebar order saved",
        "sidebar_visibility_saved" => "Sidebar visibility saved",
        "counter" => "Counter",
        "dine_in" => "Dine-in",
        "takeaway" => "Takeaway",
        "order" => "Order",
        "tables" => "Tables",
        "kitchen" => "Kitchen",
        "sales" => "Sales",
        "day_close" => "Day close",
        "reports_expenses" => "Bank book & P&L",
        "nav_reports" => "Reports",
        "nav_settings" => "Settings",
        "nav_lock" => "Lock",
        "all_items" => "All items",
        "frequent" => "Frequent",
        "added_items" => "Added Item(s)",
        "added_items_empty" => "Nothing on this order yet — add a dish from All items or a category.",
        "frequent_config_help" => "Most sold dishes from completed bills. Set how many days to look at and how many dishes to show.",
        "frequent_days_ph" => "Days (1)",
        "frequent_limit_ph" => "Items (24)",
        "frequent_apply" => "Apply",
        "frequent_saved" => "Frequent: last {d} day(s), top {n} — {c} dish(es)",
        "frequent_empty" => "No completed sales in this period yet — settle a bill (₹0 allowed when Settings says so) and they show here.",
        "zero_sales" => "Zero-value sales",
        "zero_sales_help" => "Allow dishes priced ₹0 and bills settled at ₹0 (complimentary / owner wish). On by default so free covers still appear in Frequent and day books.",
        "zero_sales_on" => "Allow ₹0",
        "zero_sales_off" => "Require price",
        "zero_sales_saved_on" => "Zero-value sales allowed",
        "zero_sales_saved_off" => "Sales must have a price above ₹0",
        "floor_areas_help" => "Areas are rooms or zones on the floor (Dine In, Parcel, AC …). Add an area first, then put tables in it — each area is a separate group on the floor.",
        "area_new_ph" => "New area (e.g. AC, Garden)",
        "add_area" => "Add area",
        "area_added" => "Area “{name}” ready — add tables into it",
        "added" => "Added",
        "owes_word" => "owes",
        "selected_word" => "Selected",
        "chip_clear_credit" => "clear — Credit or take advance",
        "chip_missing_customer" => "Selected customer missing — pick again",
        "chip_no_customer" => "No customer yet — type a name, then tap Credit",
        "credit_summary_fmt" => "{} customers · open credit {} · advances held {}",
        "credit_summary_one" => "1 customer · open credit {} · advances held {}",
        "recent_label" => "Recent:",
        "kot_new_waiting" => "NEW — waiting",
        "kot_preparing" => "PREPARING",
        "kot_ready_serve" => "READY — serve it",
        "kot_done_cap" => "DONE",
        "kot_cancelled" => "CANCELLED",
        "kot_start_btn" => "Start",
        "kot_mark_ready" => "Mark ready",
        "kot_done_btn" => "Done",
        "payment_pending" => "Payment pending",
        "inventory" => "Inventory",
        "branches" => "Branches",
        "credit_customers" => "Parties (khata & suppliers)",
        "customer_name_ph" => "Party name",
        "new_customer_ph" => "New party name",
        "item_price_ph" => "Price",
        "start_template" => "Product",

        "team" => "Team",
        "team_pins" => "Team & PINs",
        "my_pin_settings" => "My PIN",
        "settings_hub_help_my_pin" => "Change the unlock PIN for the person signed in on this device.",
        "team_self_help" => "One sign-in: a new PIN, a new password, or both. Leave a box blank to keep what you have. Ask the Owner if you need different screens or rights.",
        "pick" => "Pick",
        "advance" => "Advance",
        "owner" => "Owner",
        "staff" => "Staff",
        "photo" => "Photo",
        "ok" => "OK",
        "this_shop" => "Server",
        "extra_till" => "Client",
        "off" => "Off",
        "server" => "Server",
        "client" => "Client",
        "language_currency" => "Language & currency",
        "language" => "Language",
        "language_setup_hint" => "Follow this device’s language, or pick one yourself.",
        "lang_follow_platform" => "Device language",
        "lang_pick_user" => "Choose language",
        "lang_platform_now" => "Device language now",
        "selected_language" => "Selected",
        "this_device" => "THIS DEVICE",
        "device_use_q" => "How will this device be used?",
        "choose_server" => "Choose a server",
        "choose_server_hint" => "Open an existing server, or create one for another business.",
        "create_new_server" => "Create new server",
        "shop_open_elsewhere" => "This shop is already open in another Khaynjo window on this computer. Use that window, or close it and try again.",
        "open_server" => "Open",
        "new_server_name_ph" => "New server name (optional)",
        "server_remove_pin_ph" => "Owner PIN to remove a server",
        "only_owner_remove_server" => "Only the Owner can remove a server",
        "owner_pin_remove_server" => "Owner PIN required to remove this server",
        "device_setup_help" => "This device can be the shop (Server) or an extra till (Client). Opening one does not erase the other. A paired Client remembers the shop — no pairing code on every restart. With no Server yet, Restore backup opens books from a file you pick (same checks as Settings restore).",
        // One-shot after Server open (before Owner PIN) — remote catalogue.
        "currency" => "Currency",
        "backup" => "Backup",
        "use" => "Use",
        "dont_use" => "Don't use",
        "add_branch" => "Add branch",
        "add_conversion" => "Add conversion",
        "add_dishes_items" => "Add dishes & items",
        "add_item_plain" => "Add item",
        "add_note" => "Add note",
        "add_opening_balance" => "Add opening balance",
        "add_staff" => "Add staff",
        "add_station" => "Add station",
        "add_table" => "Add table",
        "add_unit" => "Add unit",
        "add_use_name" => "Add / use this name",
        "allow_extra_tills" => "Allow extra tills",
        "amend" => "Amend",
        "apply_country_pack" => "Apply country pack",
        "datetime_appearance" => "Date & time appearance",
        "datetime_appearance_help" => "Books keep year-first RFC3339 inside.\n\nThese only change how dates and clocks look on bills, KOT, reports, and the screen.",
        "datetime_example" => "Example now: {ex}",
        "date_order" => "Date order",
        "date_order_dmy" => "D/M/Y",
        "date_order_mdy" => "M/D/Y",
        "date_order_ymd" => "Y-M-D",
        "time_format" => "Clock",
        "time_format_24h" => "24-hour",
        "time_format_12h" => "12-hour",
        "attach_bill_photo" => "Attach bill photo",
        "attach_pdf" => "Attach PDF",
        "attach_photo" => "Attach photo",
        "attachments_last_expense" => "Attachments (last expense)",
        "bank" => "Bank",
        "bank_in" => "Bank in",
        "bank_out" => "Bank out",
        "bank_reconciliation" => "Bank reconciliation",
        "bank_to_till" => "Bank → till",
        "book_add_dish" => "Book — add dish / item",
        "book_opening_credit" => "Book — opening credit",
        "branch_name_sell_ph" => "Branch name to sell from",
        "bring_my_book" => "Bring my book",
        "business_tax_id_ph" => "Business tax id",
        "caption_bank" => "BANK",
        "caption_bills" => "BILLS",
        "caption_outstanding" => "OUTSTANDING",
        "caption_payments_today" => "PAYMENTS TODAY",
        "caption_today" => "TODAY",
        "card_amount_ph" => "Card amount",
        "cash_amount_ph" => "Cash amount",
        "cash_memo" => "Cash memo",
        "choose_icon" => "Choose icon",
        "choose_logo" => "Choose logo",
        "clear_icon" => "Clear icon",
        "clear_photo" => "Clear photo",
        "fp_from_device" => "From my device",
        "fp_food_photos" => "Food photos",
        "fp_help" => "Photos of 1,459 dishes, inside the app: no internet needed. Tap one to put it on this item; it becomes your shop's own photo.",
        "fp_search" => "Search food photos",
        "fp_all" => "All",
        "fp_none" => "No food photo matches. Try another word or category.",
        "fp_close" => "Close food photos",
        "fp_picked" => "Photo chosen: {name}. Save the item to keep it.",
        "fp_cat_indian_mains" => "Indian mains",
        "fp_cat_indian_breads" => "Indian breads",
        "fp_cat_indian_rice" => "Rice & biryani",
        "fp_cat_south_indian" => "South Indian",
        "fp_cat_street_food_chaat" => "Street food & chaat",
        "fp_cat_snacks" => "Snacks",
        "fp_cat_indo_chinese" => "Indo-Chinese",
        "fp_cat_indian_sweets" => "Indian sweets",
        "fp_cat_breakfast" => "Breakfast",
        "fp_cat_hot_beverages" => "Hot drinks",
        "fp_cat_cold_beverages" => "Cold drinks",
        "fp_cat_bakery_cafe" => "Bakery & café",
        "fp_cat_desserts" => "Desserts",
        "fp_cat_ice_cream" => "Ice cream",
        "fp_cat_fast_food" => "Fast food",
        "fp_cat_pizza_pasta" => "Pizza & pasta",
        "fp_cat_soups_salads" => "Soups & salads",
        "fp_cat_sides_dips" => "Sides & dips",
        "fp_cat_chinese" => "Chinese",
        "fp_cat_thai_asian" => "Thai & Asian",
        "fp_cat_japanese" => "Japanese",
        "fp_cat_continental" => "Continental",
        "fp_cat_mexican" => "Mexican",
        "fp_cat_middle_eastern" => "Middle Eastern",
        "fp_cat_bar" => "Bar & cocktails",
        "copy_day_book_csv" => "Copy day book CSV",
        "copy_day_close" => "Copy day close",
        "copy_items_csv" => "Copy items CSV",
        "copy_outstanding_csv" => "Copy outstanding CSV",
        "copy_parties_csv" => "Copy parties CSV",
        "copy_party_ledger_csv" => "Copy party ledger CSV",
        "copy_receipt" => "Copy receipt",
        "share_whatsapp" => "Share WhatsApp",
        "lan_pages_heading" => "Guest pages on Wi‑Fi",
        "lan_pages_help" => "On this shop’s Wi‑Fi, guest pages work for display board, tokens, expo, kiosk, table QR, and feedback. Guests on mobile data need Cloud later. Card terminal / payment link is optional when the internet is up — it never blocks the counter.",
        "diag_send_heading" => "Share off this device",
        "kot_dest_heading" => "Kitchen station",
        "ops_panel" => "Local ops",
        "crm_heading" => "Guests & messages",
        "crm_help" => "Birthday, loyalty, inactive and top guests — queue SMS or WhatsApp intents. Use {name} and {points} in the message. Owner taps send; nothing blasts by itself.",
        "crm_queue_sms" => "Queue SMS",
        "crm_queue_wa" => "Queue WhatsApp",
        "crm_seg_bday_week" => "Birthday week",
        "crm_seg_bday_month" => "Birthday month",
        "crm_seg_phone" => "With phone",
        "crm_seg_loyalty" => "Loyalty",
        "crm_seg_inactive" => "Inactive",
        "crm_seg_top" => "Top spenders",
        // Short: long form crops inside FieldInput on phone (no wrap on empty_text).
        "birthday_ph" => "Birthday (MM-DD)",
        "crm_message_ph" => "Birthday message ({name}, {points}…)",
        "crm_message_any_ph" => "Message ({name}, {points}…)",
        "till_apply_redeem" => "Apply on bill",
        "till_clear_redeem" => "Clear redeem",
        "till_wallet_topup" => "Top up wallet",
        "till_issue_voucher" => "Issue voucher",
        "till_points_ph" => "Points to redeem",
        "till_wallet_ph" => "Wallet amount to spend",
        "till_voucher_code_ph" => "Voucher code",
        "till_voucher_amt_ph" => "Voucher amount (blank = all)",
        "till_wallet_topup_ph" => "Top-up wallet amount",
        "till_voucher_issue_amt_ph" => "Issue voucher amount",
        "till_voucher_issue_code_ph" => "New voucher code",
        "split_evenly" => "Split evenly",
        "waitlist" => "Waitlist",
        "fire_course" => "Fire course",
        "hold_item" => "Hold",
        "waiter_call" => "Call waiter",
        "waitlist_add" => "Add to waitlist",
        "sibling_pickers_help" => "Tap On/Off like units — hide areas, stations, and tax rates from day-to-day pickers; pack defaults stay.",
        "bulk_price_apply" => "Apply bulk price",
        "copy_report" => "Copy report",
        "counted_cash_ph" => "Counted cash in drawer",
        "country_tax" => "Country & tax",
        "tax_chrome" => "Tax labels on till",
        "tax_chrome_help" => "When off, the order desk hides GST/tax estimate lines and GST-in-price placeholders. Tax rates and Country & tax settings stay — turn labels back on any time.",
        "tax_chrome_on" => "Show",
        "tax_chrome_off" => "Hide",
        "tax_invoice_till" => "Tax invoice on till",
        "tax_invoice_help" => "When off, bills are Cash memo only and the Tax invoice / Cash memo chips are hidden on the order desk.",
        "tax_invoice_on" => "Show",
        "tax_invoice_off" => "Hide",
        "pay_methods" => "Payment methods",
        "pay_methods_help" => "Which chips appear on Take payment. Cash always stays.",
        "create_backup" => "Create backup",
        "credit_limit_heading" => "Credit limit (selected / named party)",
        "delete_party" => "Delete selected party",
        "delivery" => "Delivery",
        "done_open_books" => "Done — open books",
        "drawer_count" => "Drawer count (optional)",
        "expense_heading" => "Expense",
        "export_day" => "Export day",
        "extra_note_bill_ph" => "Extra note on this bill",
        "extra_tills_heading" => "Extra tills",
        "other_devices_help_heading" => "Set up other devices",
        "other_devices_help" => "On this device (Server): Other devices → Allow extra tills. Note the pairing code and Wi‑Fi address. Tap Allow other devices to connect if it appears. On a computer, tap Start with this computer. On each other device: install the app, choose Client Mode, Find the shop's server (or type the address), enter the pairing code, Pair now. Orders wait on the device if Wi‑Fi drops and go when the Server answers again. Kitchen printers are set on the Server (Settings → Printers) — extra tills send KOTs there.",
        "forget_shop" => "Forget this shop",
        "goods_received" => "Goods received",
        "import_day" => "Import day",
        "import_items_csv_plain" => "Import items CSV…",
        "import_parties_csv" => "Import parties CSV…",
        "item_name" => "Item name",
        "login_id_ph" => "Username",
        "mark_cleared" => "Mark cleared",
        "new_party_clear" => "New party (clear form)",
        "new_party_kind_supplier_ph" => "New party kind (Supplier)",
        "next_order" => "Next order (clear desk)",
        "nav_drafts" => "Drafts",
        "park_draft" => "Park draft",
        "drafts_help" => "Open counter carts you parked mid-order — not books until Take payment. On Order (Counter, Takeaway or Delivery), Park draft puts the open cart here, and so does Split bill. Tap a card to resume on Order; Discard drops the draft. Day close does not clear these.",
        "drafts_park_nothing" => "Nothing to park — add items to the cart",
        "drafts_park_counter_only" => "Park draft is for the counter desk only — leave the table order or use Floor",
        "drafts_parked" => "Parked in Drafts — desk is clear",
        "drafts_discard" => "Discard draft",
        "drafts_discarded" => "Draft discarded",
        "drafts_gone" => "That draft is no longer on the list",
        "drafts_closed" => "That draft was already paid or discarded",
        "recent_activity" => "Recent activity",
        "recent_activity_none" => "Nothing yet",
        "act_bill_paid" => "Bill paid",
        "act_bill_cancelled" => "Bill cancelled",
        "act_refund" => "Refund",
        "act_bill_changed" => "Bill changed",
        "act_bill_printed" => "Bill printed",
        "act_kot_sent" => "Sent to kitchen",
        "act_kot_changed" => "Kitchen ticket updated",
        "act_dish_added" => "Dish added",
        "act_dish_removed" => "Dish removed",
        "act_menu_changed" => "Menu changed",
        "act_signed_in" => "Signed in",
        "act_pin_changed" => "PIN or password set",
        "act_staff_changed" => "Staff changed",
        "act_table_changed" => "Table order updated",
        "act_stock_changed" => "Stock changed",
        "act_day_closed" => "Day closed",
        "act_money" => "Money recorded",
        "act_rewards" => "Points, wallet or voucher",
        "act_bookings" => "Booking updated",
        "act_history_cleared" => "Old history cleared",
        "act_setup_loaded" => "Setup file loaded",
        "act_setup_undone" => "Setup import undone",
        "act_settings" => "Settings changed",
        "act_other" => "Other change",
        "shop_id_line" => "Shop id: {id}",
        "msg_counter_order_back" => "Your unfinished counter order is back",
        "drafts_empty" => "No drafts yet.",
        "drafts_card_kind" => "Draft",
        "drafts_card_no_lines" => "No lines",
        "drafts_card_lines" => "lines",
        "drafts_card_one_line" => "1 line",
        "drafts_summary_fmt" => "{n} open drafts",
        "drafts_summary_one" => "1 open draft",
        "drafts_cols_fmt" => "{n} col",
        "note_gstin_ph" => "Note / GSTIN / reminder",
        "notes_attach_party" => "Notes & attachments (selected party)",
        "notes_attach_sale" => "Notes & attachments (selected sale)",
        "on_account_ap" => "On account (AP)",
        "org_optional_ph" => "Organization (optional)",
        "paid_by" => "Paid by",
        "paid_now" => "Paid now",
        "pair_now" => "Pair now",
        "pairing_code_ph" => "Pairing code",
        "party_name_selected_ph" => "Party name (or use selected)",
        "password_ph" => "Password",
        "pay_ap_card" => "Pay AP card",
        "pay_ap_cash" => "Pay AP cash",
        "pay_ap_heading" => "Pay what we owe them (AP)",
        "pay_ap_upi" => "Pay AP UPI",
        "pay_selected_heading" => "Pay selected (settle debt / take advance)",
        "print_open" => "Print / open",
        "reason_amend_ph" => "Reason (amend / void / refund)",
        "reason_note_ph" => "Reason / note (wastage…)",
        "record_day_close" => "Record day close",
        "business_day" => "When does Today reset?",
        "business_day_help" => "Until Day close keeps Day book going past midnight until you record day close. Calendar midnight cuts at 12:00 am local.",
        "biz_day_until_close" => "Until Day close",
        "biz_day_midnight" => "Calendar midnight",
        "business_day_saved" => "Business day saved",
        "report_day_lens" => "View Today as",
        "report_day_lens_help" => "View only — does not change when Day close resets Today. By Day close follows the last day close; By midnight cuts at local 12:00 am.",
        "report_lens_day_close" => "By Day close",
        "report_lens_midnight" => "By midnight",
        "refresh_from_shop" => "Refresh from shop",
        "refund" => "Refund",
        "remove_selected" => "Remove selected",
        "request_bill" => "Request bill",
        "restaurant_name_ph" => "Restaurant name (optional)",
        "restore_backup" => "Restore backup",
        "role_both" => "Both",
        "role_admin" => "Admin",
        "role_cashier" => "Cashier",
        "role_customer" => "Customer",
        "role_manager" => "Manager",
        "history_retention" => "Trading history",
        "history_retention_help" => "Auto-clear old sales and KOTs. Menu, staff, and settings stay. Clear now wipes all trading rows and keeps setup.",
        "history_off" => "Keep",
        "history_day_close" => "On day close",
        "history_after_hours" => "After hours",
        "history_hours_ph" => "How long (default 24 hours)",
        "history_hours_save" => "Save hours",
        "history_clear_now" => "Clear history now",
        "history_clear_confirm" => "This deletes every sale, bill, KOT and expense in this shop. Menu, staff, settings and parties stay (remove demo customers in Parties). Tap Clear history now again within 10 seconds to do it.",
        "history_hours_saved" => "History hours saved",
        "history_unit_hours" => "Hours",
        "history_unit_days" => "Days",
        "history_unit_months" => "Months",
        "history_start_clearing" => "Start clearing",
        "history_start_confirm" => "Tap Start clearing again: from now on, bills older than {n} {unit} are deleted from this device.",
        "history_start_confirm_cloud" => "Tap Start clearing again: from now on, bills older than {n} {unit} are deleted from this device and from the cloud copy.",
        "history_also_cloud" => "Also delete from the cloud",
        "history_keep_balances" => "Keep customer balances",
        "history_cloud_ask" => "Old bills are cleared on this device only. Tick Also delete from the cloud to clear them from the cloud copy too.",
        "history_keep_note" => "Never cleared: open orders, what customers owe and what you owe suppliers, with the bills and entries behind it.",
        "history_no_keep_note" => "Never cleared: open orders. Customer and supplier balances are cleared with the rest.",
        "rollup" => "Roll-up",
        "save_brand" => "Save brand",
        "save_business_id" => "Save business id",
        "save_features" => "Save",
        "save_features_named" => "Save {name}",
        "save_features_ok" => "Saved setup for {name}",
        "save_names" => "Save names",
        "second_way" => "Second way",
        "server_ip_ph" => "Server IP (e.g. 192.168.1.10)",
        "set_credit_limit" => "Apply limit to party",
        "set_login_selected" => "Apply login to selected",
        "set_login_named" => "Apply login to {name}",
        "shop" => "Shop",
        "show" => "Show",
        "spreadsheet_csv" => "Spreadsheet (CSV)",
        "start_fresh" => "Start fresh",
        "stop_extra_tills" => "Stop extra tills",
        "floor_cols_ph" => "Columns",
        "floor_cols_fit" => "Fit screen",
        "floor_cols_min" => "Columns: at least 1 — or leave it empty to fit the screen",
        "floor_zoom_auto" => "Auto",
        "backup_auto" => "Backed up automatically every day · last {when} · the last 14 days are kept in {dir}.",
        "backup_auto_none" => "Backed up automatically every day — the first one runs in a moment.",
        "backup_copy_to" => "Copies also go to {dir}.",
        "backup_store_note" => "This is the Microsoft Store app: uninstalling it deletes this shop and its backups from this computer. To keep a copy elsewhere, use Also copy backups to a folder…",
        "backup_copy_btn" => "Also copy backups to a folder…",
        "open_backups_folder" => "Open backups folder",
        "backup_created_at" => "Backup created: {path}",
        "server_removed_backup_kept" => "Server removed. A full backup of it was kept in {path} — Restore backup brings it back.",
        "remove_server_backup_failed" => "Nothing was removed: a backup of this server could not be kept ({error}).",
        "setup_files_title" => "Shop setup file",
        "setup_files_help" => "Move a shop's setup between devices without signing in to it: menu, prices, photos, tables, staff (never their PINs), settings, and the bill, KOT and WhatsApp formats with each print layout (never the printers themselves). Never bills or payments.",
        "setup_save_btn" => "Save shop setup as a file…",
        "setup_help_btn" => "Send a copy for setup help…",
        "setup_load_btn" => "Load a setup file…",
        "setup_undo_btn" => "Undo the last setup import",
        "setup_changes_btn" => "Save my changes as a file…",
        "setup_open_copy" => "Open a setup copy…",
        "setup_copy_banner" => "This is a setup copy of {shop}. It takes no bills and never goes to the cloud. Make the changes, then save them as a file and send it to the shop.",
        "setup_review_title" => "Check what the file changes",
        "setup_review_from" => "From {who}, made {when}. Marked ✓: {n} of {m} changes.",
        "setup_review_from_one" => "From {who}, made {when}. Marked ✓: {n} of 1 change.",
        "setup_review_before" => "This file was loaded here before.",
        "setup_review_open_orders" => "Some orders are open: tax rates change only after they are closed.",
        "setup_review_tap" => "Lines with ✓ will be applied: tap a line to add or remove its ✓. A line with ? asks which one is meant: tap it to choose.",
        "setup_yes_off" => "Tap here to agree to the changes marked ⚠ (money, taxes, rights)",
        "setup_yes_on" => "✓ You agree to the changes marked ⚠ (money, taxes, rights)",
        "setup_apply" => "Apply the marked changes ({n})",
        "setup_line_add" => "add",
        "setup_line_remove" => "remove",
        "setup_line_new" => "add as new",
        "setup_line_same" => "same as “{name}”",
        "setup_line_conflict" => "changed here too: yours stays unless you mark it ✓",
        "setup_val_changed" => "changed",
        "setup_val_photo" => "new photo",
        "setup_val_empty" => "empty",
        "setup_val_on" => "on",
        "setup_val_off" => "off",
        "setup_applied" => "Setup loaded ({n} changes). To undo it: Settings → Backup → Undo the last setup import.",
        "setup_applied_one" => "Setup loaded (1 change). To undo it: Settings → Backup → Undo the last setup import.",
        "setup_saved" => "Setup file saved.",
        "setup_save_failed" => "Could not save the setup file.",
        "setup_nothing" => "Nothing in this file changes this shop.",
        "setup_undone" => "Setup import undone: {n} put back, {k} kept because they changed since.",
        "setup_first_summary" => "Load the setup of “{shop}” prepared by {who}? It makes {n} changes in this new shop: {what}. Staff get their PINs from you later.",
        "setup_first_summary_one" => "Load the setup of “{shop}” prepared by {who}? It makes 1 change in this new shop: {what}. Staff get their PINs from you later.",
        "setup_load_it" => "Load it",
        "setup_copy_opened" => "Setup copy of {shop} opened. Choose a PIN for it, make the changes, then save them as a file in Settings → Backup.",
        "setup_copy_name" => "{shop} (setup copy)",
        "setup_not_copy_open" => "This is a shop setup file, not a setup copy. To start a shop from it, tap Server (or Create new server when this device already has a shop), then Load a setup file… on the next screen.",
        "setup_kind_unit" => "Unit",
        "setup_kind_conversion" => "Unit conversion",
        "setup_kind_tax_rate" => "Tax rate",
        "setup_kind_station" => "Kitchen station",
        "setup_kind_category" => "Category",
        "setup_kind_area" => "Area",
        "setup_kind_table" => "Table",
        "setup_kind_offer" => "Offer",
        "setup_kind_dish" => "Dish",
        "setup_kind_staff" => "Staff",
        "setup_kind_customer" => "Customer",
        "setup_kind_setting" => "Shop setting",
        "setup_field_name" => "name",
        "setup_field_price" => "price",
        "setup_field_photo" => "photo",
        "setup_field_category" => "category",
        "setup_field_station" => "kitchen station",
        "setup_field_tax" => "tax",
        "setup_field_aliases" => "other names",
        "setup_field_available" => "available",
        "setup_field_role" => "role",
        "setup_field_rights" => "rights",
        "setup_field_phone" => "phone",
        "setup_field_note" => "note",
        "setup_field_active" => "on or off",
        "setup_field_recipe" => "recipe",
        "setup_field_stock" => "stock tracking",
        "setup_field_order" => "order",
        "setup_field_area" => "area",
        "setup_field_rate" => "rate",
        "setup_field_details" => "details",
        "setup_set_bill" => "bill format",
        "setup_set_kot" => "kitchen tickets",
        "setup_set_tax" => "tax",
        "setup_set_pay" => "payments",
        "setup_set_shop" => "shop name and logo",
        "setup_set_screens" => "screens and sidebar",
        "setup_set_other" => "other settings",
        "setup_set_print" => "print layouts",
        "setup_print_only" => "Only print settings",
        "autostart_off" => "Start with this computer",
        "autostart_on" => "Starts with this computer ✓ — tap to stop",
        "autostart_done_on" => "This computer now opens the app when it starts — the shop's server is back after a power cut.",
        "autostart_done_off" => "This computer no longer opens the app when it starts.",
        "autostart_off_in_windows" => "Windows has turned this off. Turn Khaynjo on in Startup apps.",
        "device_forgotten" => "The shop forgot this device — pair it again with the shop's current code. Orders waiting on it are kept.",
        "lan_offline" => "Shop server unreachable",
        "forget_device" => "Forget",
        "last_seen" => "seen",
        "copy_pair_code" => "Copy pairing code",
        "new_pair_code" => "New pairing code",
        "pair_finishing" => "Finishing pair… applying the shop's books",
        "pair_opening" => "Opening the till…",
        "kot_waiting" => "Waiting to send",
        "lan_offline_waiting" => "Shop server unreachable · {n} waiting",
        "lan_connecting" => "Connecting to shop…",
        "lan_live" => "Live",
        "lan_sending" => "{n} sending",
        "lan_sign_in_to_send" => "Sign in again to send {n}",
        "lan_pair_again" => "Pair this device again",
        "lan_update_app" => "Update the app — this device and the shop's server have different versions",
        "allow_firewall" => "Allow other devices to connect",
        "firewall_blocked" => "This computer's firewall is blocking other devices — tap Allow other devices to connect.",
        "firewall_waiting" => "Waiting for the admin prompt…",
        "lan_join_help" => "On the other device: Client Mode → Find the shop's server (or type {addr}) → pairing code {code}.",
        "lan_pair_status" => "Wi‑Fi {addr}",
        "lan_join_help_no_addr" => "Connect this device to Wi‑Fi for an address.",
        "lan_not_listening" => "Not accepting devices (port {port} busy). Restart the app.",
        "lan_tills_off" => "Extra tills are off. Allow them to let another device join.",
        "paired_with" => "Paired · {url}",
        "not_paired" => "Not paired",
        "choose_device_use" => "Choose Server, Client, or restore a backup.",
        "last_update_at" => "Last update: {time}.",
        "pair_intro" => "Find the server, or type its address and pairing code.",
        "pair_resume_hint" => "Already paired — enter your shop PIN, or Forget this shop to pair another.",
        "queue_waiting" => "Waiting to reach the shop ({n}):",
        "queue_tries" => "Tried {n} times · last answer: {e}",
        "queue_tries_one" => "Tried once · last answer: {e}",
        "save_backup_copy" => "Save a backup copy…",
        "backup_copy_saved" => "Backup copy saved — keep it off this device (a USB stick or another device)",
        "backup_copy_overdue" => "No backup copy has left this device for {n} days — Settings → Backup",
        "backup_copy_failed" => "The backup copy could not be saved there — pick another place",
        "clock_off" => "This device's clock is {min} min off the shop's server — set the right time on this device",
        "printers_heading" => "Printers",
        "printers_help" => "Find printers. Under each name, choose how that device is sent jobs (OS document, raw, or ESC/POS). Any printer may print bills or kitchen tickets. Bill printers: Bill & KOT format → Bill. Kitchen: Kitchen → Kitchen stations.",
        "printers_host_only" => "Printers are set on the shop device (Server). This till sends bills and KOTs there — Find / add / assign stay on the Server. Test page and bill print size go to the Server.",
        "printers_pool_empty" => "(none yet — tap Find)",
        "printer_assign_dd" => "Real printer: {place}",
        "printer_assign_pick" => "Select real printer",
        "printer_profile_heading" => "Layout",
        "vp_delivery_heading" => "Delivery",
        "vp_delivery_help" => "How this virtual printer sends jobs — OS document, raw bytes, or ESC/POS. Slip content (type size, wrap, margins) is decided by the bill / KOT format, not here.",
        "vp_delivery_spooler" => "OS document (system spooler)",
        "vp_delivery_escpos" => "ESC/POS thermal commands",
        "virtual_printer_new" => "New virtual printer",
        "virtual_printer_selected" => "Editing “{name}” — tap another in the list to switch",
        "config_layout_portrait" => "Portrait",
        "config_layout_landscape" => "Landscape",
        "config_send_os" => "System spooler",
        "config_send_escpos" => "ESC/POS",
        "virtual_printers_heading" => "Virtual printers",
        "virtual_printers_empty" => "No virtual printers yet — set values below, then Save. After you have some, tap one in the list to edit.",
        "virtual_printer_name_ph" => "Virtual printer name",
        "virtual_printer_create" => "Create virtual printer",
        "virtual_printer_save" => "Save virtual printer",
        "virtual_printer_delete" => "Delete virtual printer",
        "virtual_printer_created" => "Virtual printer “{name}” created",
        "virtual_printer_deleted" => "Deleted virtual printer “{name}”",
        "virtual_printer_updated" => "Virtual printer updated",
        "virtual_printer_updated_named" => "Virtual printer “{name}” updated",
        "virtual_draft_layout" => "Values set for next virtual printer",
        "virtual_need_real" => "Select a real printer first",
        "virtual_need_select" => "Select a virtual printer to delete",
        "real_printer_selected" => "Selected: {name}",
        "station_manage_heading" => "Add or remove a kitchen station",
        "route_editing" => "Editing: {name}",
        "route_cleared" => "Cleared {name}",
        "route_tap_selected" => "selected",
        "printer_target_ph" => "Printer name or host:9100",
        "printer_target_default" => "this computer's usual printer (blank address)",
        "route_bill" => "Bill",
        "route_default_kitchen" => "No station (unassigned dishes)",
        "stations_heading" => "Kitchen stations",
        "stations_help" => "Add kitchen stations for dishes and KOT. On each station, attach its printers (found under Settings → Printers), set priority, and choose First that works or Print on all. Changes save as you go — no Save button.",
        "station_print_heading" => "Printers for this station",
        "station_print_help" => "Pick a station, then attach one or more printers. ↑↓ sets try order. First that works stops after the first success; Print on all sends to every attached printer. Each change saves immediately.",
        "station_print_pick_ph" => "Station to set printers",
        "station_print_pick_first" => "Pick a kitchen station first",
        "station_print_editing" => "Editing printers for “{name}”",
        "station_vps_dd" => "Printers for this station",
        "station_vps_dd_n" => "{n} printer(s) · tap to change",
        "bill_printers_dd" => "Printers for the bill",
        "bill_printers_dd_n" => "{n} printer(s) for the bill · tap to change",
        "paper_heading" => "Virtual paper",
        "paper_size" => "{w} × {h} mm",
        "paper_roll" => "{w} mm roll",
        "paper_not_set" => "paper not known yet",
        "virtual_width_mm" => "Virtual width (mm)",
        "virtual_length_mm" => "Virtual length (mm)",
        "reported_width_mm" => "Reported width (mm)",
        "reported_length_mm" => "Reported length (mm)",
        "print_head_dots" => "Print head width (dots)",
        "print_head_dots_help" => "Dots across the thermal head — 384 on most 58 mm printers, 576 on most 80 mm, 832 on some 104 mm (see its manual). ESC/POS only. A wider slip is cut at the head's edge, not wrapped onto the next line. Blank: sent as drawn.",
        "reported_paper" => "Reported: {paper}",
        "virtual_paper" => "Virtual: {paper}",
        "printer_paper_help" => "Reported is the paper this printer's driver is set to; the app only reads it, and N/A means there is no driver to ask. Virtual is the paper you say is really in the printer, in mm; a blank length is a roll. The printer prints on its own paper; the virtual paper tells the app how much of it is real paper, for the preview, the page length and the place of the slip. Find printers fills a blank virtual paper and never changes one you set.",
        "preview_help" => "This slip as it prints on the printer picked below, at real size on its virtual paper. White is where it prints, grey paper is out of the printer's reach, and faded ink is cut off. The nine squares are the paper: tap where the slip should sit. A long slip goes on more pages. Picking a printer changes the preview only.",
        "station_vp_attached" => "Printer attached",
        "station_vp_detached" => "Printer removed from station",
        "station_print_summary" => "{mode} · {n} printer(s)",
        "station_print_summary_none" => "No printers on this station yet — it will not print",
        "stations_none" => "No stations yet — add one below. Menu items can use a station so their KOT prints there.",
        "print_test_page" => "Print a test page",
        "no_printer_assigned" => "No printer",
        "test_page_pick_first" => "Pick printer(s) for a test page first — then Print a test page",
        "test_printers_dd" => "Printers for a test page",
        "test_printers_dd_n" => "{n} printer(s) for a test page · tap to change",
        "kot_test_printers_dd" => "Printers for Test KOT",
        "kot_test_printers_dd_n" => "{n} printer(s) for Test KOT · tap to change",
        "test_printer_picked" => "Test on: {name}",
        "test_printer_cleared" => "Not testing on: {name}",
        "test_page_sent_n" => "Test page sent to {n} printer(s)",
        "test_kot_pick_first" => "Pick printer(s) for Test KOT first — then Test KOT",
        "test_kot_sent_n" => "Test KOT sent to {n} printer(s)",
        "cancel_pick" => "Mark",
        "cancel_pick_on" => "Marked",
        "cancel_pick_meta" => "Marked for cancel",
        "batch_cancel" => "Cancel marked",
        "batch_cancel_n" => "Cancel marked ({n})",
        "batch_cancel_none" => "Mark one or more sent dishes first — then Cancel marked",
        "batch_cancel_title" => "Cancel marked dishes — one reason, one cancel slip per kitchen",
        "batch_cancel_ok" => "{n} dish(es) cancelled · {slips} cancel slip(s) → {kitchens}",
        "batch_cancel_ok_noprint" => "{n} dish(es) cancelled — KOT auto-print is off, so no cancel slip",
        "printers_saved" => "Saved",
        "test_page_sent_one" => "Test page sent to {name} — check that printer",
        "printers_find_synced" => "Found {n} — {new} new",
        "printer_already_saved" => "Already saved: {name}",
        "find_printers" => "Find printers",
        "printers_looking" => "Looking…",
        "cancelled" => "Cancelled",
        "press_back_again_exit" => "Press back again to exit",
        "cancelling" => "Cancelling…",
        "removing" => "Removing…",
        "removed" => "Removed",
        "updating_order" => "Updating…",
        "order_updated" => "Order updated",
        "printers_tap_find" => "Tap Find to list printers this device can use.",
        "kot_print_on" => "Auto-print kitchen tickets: On",
        "kot_print_off" => "Auto-print kitchen tickets: Off",
        "queue_refused" => "Not accepted by the shop ({n}) — check each one at the counter:",
        "clear_not_accepted" => "Checked — clear this list",
        "device_name_ph" => "This device's name",
        "lan_last_update" => "last update {time}",
        "lan_not_accepted" => "{n} not accepted",
        "connected_now" => "connected now",
        "backup_failed" => "The last automatic backup failed: {e}",
        "backup_overdue" => "No backup for {n} days — keep the app open on this device so it can back up.",
        "disk_low" => "Only {mb} MB free on this device — backups will soon fail. Free up some space.",
        "connection_to_shop" => "Connection to the shop",
        "supplier_name_ph" => "Supplier name (or party)",
        "supplier_ph" => "Supplier",
        "switch_device" => "Switch this device",
        "take_payment" => "Take payment",
        "tax_added_till" => "{tax} exclusive",
        "tax_inside_price" => "{tax} inclusive",
        "tax_invoice" => "Tax invoice",
        "till_to_bank" => "Till → bank",
        "units_heading" => "Units",
        "unlock_after_pairing" => "Enter PIN",
        "unlock_with_login" => "Unlock with login",
        "or_unlock_shop_login" => "Or unlock with shop login",
        "shop_login_help" => "Optional: unlock with this shop's staff username and password instead of PIN (works offline).",
        "cloud_account_title" => "Khaynjo account",
        "cloud_account_help" => "Register or sign in with email and password. Creates your cloud id and free plan; links this shop for sync.",
        "cloud_name_ph" => "Name (optional)",
        "cloud_email_ph" => "Email",
        "cloud_password_ph" => "Password",
        "cloud_continue" => "Continue",
        "cloud_forgot" => "Forgot password?",
        "cloud_signing_in" => "Signing in…",
        "cloud_sending_reset" => "Sending reset link…",
        "cloud_forgot_sent" => "If that email has an account, a reset link is on the way.",
        "cloud_signed_in_as" => "Signed in as {user}",
        "cloud_created" => "Account created. Check your email to verify when you can.",
        "cloud_cancel" => "Cancel",
        "cloud_phone_ph" => "Phone with country code (+91…)",
        "cloud_send_code" => "Text me a code",
        "cloud_code_ph" => "6-digit code",
        "cloud_verify_code" => "Verify code",
        "cloud_sending_code" => "Sending code…",
        "cloud_code_sent" => "Code sent to {phone}. Enter it below.",
        "cloud_continue_with" => "Continue with {provider}",
        "cloud_finish_in_browser" => "Finish signing in with {provider} in your browser…",
        "cloud_browser_wait_left" => "Waiting stops in {time}.",
        "cloud_open_page_again" => "Open the page again",
        "cloud_browser_close_tab" => "You can close this tab and go back to Khaynjo.",
        "cloud_browser_open_app" => "Open Khaynjo",
        "cloud_shop" => "Cloud shop",
        "cloud_shop_on_web" => "Buy or renew Khaynjo Cloud on khaynjo.com",
        "cloud_sign_out" => "Sign out",
        "cloud_signed_out" => "Signed out. This shop no longer syncs from this device; its copy in the cloud is kept.",
        "cloud_sign_out_shop_device" => "Sign the shop out on the shop device",
        "cloud_sign_out_owner_only" => "Only the Owner can sign this shop out of Khaynjo Cloud",
        "cloud_sign_out_nothing" => "This shop is not signed in to Khaynjo Cloud",
        "cloud_delete_or_restore" => "Delete or restore account",
        "cloud_delete_or_restore_help" => "Opens khaynjo.com/account/delete, where you can delete your Khaynjo account and its cloud data, or get back an account you deleted. The shop on this device stays.",
        "cloud_delete_opening" => "Opening the account page in your browser…",
        "cloud_restore_deleted_first" => "This shop was on a Khaynjo account with your email that you deleted, and its cloud data is kept. Nothing here was changed. To use it with {user}, press {button}, sign in there with {user} and choose Restore my shop. Then sign in here again.",
        "unmark" => "Unmark",
        "update_my_password" => "Update my password",
        "update_my_pin" => "Update my sign-in",
        "duress_heading" => "Emergency unlock PIN (Owner only)",
        "duress_help" => "Silent wipe when coerced. Off by default. If this PIN is typed at unlock instead of a real staff PIN, trading books are wiped and the till opens as Owner looking normal — no prompt. Cloud is not deleted; pull is paused so history cannot refill. Never the same as anyone's PIN. Separate from Backup cloud wipe policy.",
        "duress_pin_ph" => "Emergency PIN (4–12 digits)",
        "duress_confirm_ph" => "Type again to confirm",
        "save_duress_pin" => "Save emergency PIN",
        "clear_duress_pin" => "Turn off emergency PIN",
        "duress_on" => "Emergency unlock PIN is on",
        "duress_off" => "Emergency unlock PIN is off",
        "duress_saved" => "Emergency unlock PIN saved",
        "duress_cleared" => "Emergency unlock PIN turned off",
        "duress_cloud_heading" => "Emergency server login (Owner only)",
        "duress_cloud_help" => "Same silent wipe as the emergency PIN, for cloud / server username and password. If this login is used on Connect, trading books wipe with no prompt and login looks successful. Must not match your normal cloud email or staff logins.",
        "duress_cloud_user_ph" => "Emergency username or email",
        "duress_cloud_password_ph" => "Emergency password (6+)",
        "duress_cloud_confirm_ph" => "Type password again",
        "save_duress_cloud" => "Save emergency server login",
        "clear_duress_cloud" => "Turn off emergency server login",
        "duress_cloud_on" => "Emergency server login is on",
        "duress_cloud_off" => "Emergency server login is off",
        "duress_cloud_saved" => "Emergency server login saved",
        "duress_cloud_cleared" => "Emergency server login turned off",
        "cloud_wipe_policy_heading" => "Cloud after Backup wipe",
        "cloud_wipe_policy_help" => "Only for intentional Clear history / Business records — not emergency unlock. Keep cloud and ask before restore; keep cloud and auto-restore; or delete this shop's cloud diary (type DELETE CLOUD when wiping).",
        "cloud_wipe_pause" => "Keep cloud · ask",
        "cloud_wipe_auto" => "Keep cloud · restore",
        "cloud_wipe_delete" => "Delete cloud too",
        "cloud_wipe_confirm_ph" => "Type DELETE CLOUD if deleting cloud",
        "cloud_restore_btn" => "Restore from cloud",
        "cloud_fresh_btn" => "Start fresh shop",
        "cloud_wipe_policy_saved" => "Cloud wipe policy saved",
        // First run / server list: bring a shop back from Khaynjo Cloud
        // (reinstall, new device). `cloud_restore.rs`.
        "setup_cloud_restore" => "Restore from Khaynjo Cloud",
        "setup_cloud_restore_title" => "Restore a shop from Khaynjo Cloud",
        "setup_cloud_restore_help" => "Reinstalled the app or moving to a new device? Sign in with the account the shop was linked to and pick the shop. Its sales, menu, stock and paid plan come back; set up staff, PINs and printers again.",
        "setup_cloud_sign_in" => "Sign in",
        "setup_cloud_pick" => "Pick the shop to bring back to this device:",
        // One row per shop of the account; the shop's own name stays as typed.
        "cloud_shop_unnamed" => "Shop {id}",
        "cloud_shop_paid_until" => "Paid until {date}",
        "cloud_shop_live" => "Cloud on",
        "cloud_shop_ended_ok" => "Plan ended, can still be restored",
        "cloud_shop_cannot" => "Cannot be restored",
        "cloud_shop_on_device" => "Already on this device",
        "upi_amount_ph" => "UPI amount",
        "void" => "Void",
        "write_off_ap" => "Write off AP",
        "write_off_heading" => "Write off (clear without payment)",
        "write_off_nil" => "Write off / nil balance",
        "your_brand" => "Your brand (in-app)",
        "your_categories" => "Your categories",
        "account_kind" => "Account kind (tap one)",
        "actual_total_cap" => "ACTUAL TOTAL",
        "amend_help" => "Select a sale to amend, void, or refund. Amendments keep full history. Rounded Total starts equal to Applied — edit only to round. Void and refund may need an Owner or Manager PIN (typed above; recorded with your name).",
        "applied_total_cap" => "APPLIED TOTAL",
        "bank_balance" => "Bank balance",
        "bank_net_today" => "Bank net today",
        "branch_export_help" => "Export writes branch_snapshot_CODE_DATE.json into the backups folder and copies it to the clipboard. To import another outlet's day, save its file as import_branch_snapshot.json in the same folder, then tap Import.",
        "brand_shown_help" => "Shown on screens inside the app. The installed app name and icon on this device stay as the platform listing.",
        "app_icon" => "App icon",
        "logo_help" => "Optional shop mark on screens in the app.",
        "item_photo_help" => "Optional. Without a photo we show initials from the item name.",
        "stamp_heading" => "Stamp",
        "stamp_image_help" => "Optional stamp image on printed bills and the guest display.",
        "payment_qr_heading" => "Payment QR",
        "payment_qr_image_help" => "Static QR on bills and guest display; otherwise paying uses a dynamic UPI QR from the VPA above.",
        "cash_in_hand" => "Cash in hand (till)",
        "change_my_pin_heading" => "My sign-in",
        "connect_to_server" => "Connect to the Server",
        "counter_locked" => "Counter 01 · Locked",
        "country_pack_help" => "A country pack sets the tax name and maths, the instant-pay rail, and the business id printed on bills. Kumkaj does not file taxes or issue government e-invoices anywhere.",
        "currency_use_help" => "Scroll and tap Use for any supported currency.",
        "day_close_help" => "Recording a day close saves this summary (and drawer variance if counted) to the audit log. It does not stop selling.",
        "expenses_word" => "Expenses",
        "feature_access_help" => "What they can open — optional; the job above already sets a default",
        "fresh_book_khaynjo" => "Fresh = empty menu (add dishes later in Menu). Book = type opening items and who owes you below.",
        "fresh_selected" => "Fresh selected — catalogue stays empty. Tap Done when ready.",
        "owner_ready" => "Owner ready — set up your shop",
        "shop_ready" => "Shop ready — your books are open",
        "gross_word" => "Gross",
        "how_start" => "How do you want to start?",
        "kot_print_help_khaynjo" => "When On, each kitchen prints its own KOT paper as soon as you Send.",
        "later_country_pack" => "Later: Settings → apply your country pack for tax and pay labels.",
        "local_badge" => "LOCAL",
        "mix_type_hint_khaynjo" => "Split across cash / UPI / card / credit if needed. Credit needs a customer above.",
        "money_in_sales" => "Money in (sales)",
        "net_word" => "Net",
        "offline_badge" => "OFFLINE",
        "optional_login_help" => "Optional login (id + password). Owner sets once; only the user can change password later.",
        "permission_preset" => "Job",
        "product_only_khaynjo" => "This app is Khaynjo only — restaurant operating system. Other trade faces ship as separate Kumkaj products.",
        "purchases_cogs" => "Purchases (COGS)",
        "restore_help" => "Restore: pick a backup. The books open as they were then; the books as they are now are saved first, so this can be undone.",
        "wipe_data_heading" => "Delete local data",
        "wipe_data_help" => "Owner only — same choices as Windows uninstall. Business records clears trading history but keeps menu and setup (like the emergency unlock PIN). Shop setup removes the books database. Screen preferences clears window/language. Confirm with the Owner PIN. The emergency unlock PIN on Team is separate (covert wipe at unlock).",
        "wipe_trading" => "Business records",
        "wipe_schema" => "Shop setup",
        "wipe_ui" => "Screen preferences",
        "wipe_owner_pin_ph" => "Owner PIN to delete",
        "wipe_delete_selected" => "Delete selected",
        "wipe_owner_only" => "Only the Owner can delete local data.",
        "restore_owner_only" => "Only the Owner can restore a backup.",
        "wipe_owner_pin_needed" => "Enter the Owner PIN to delete local data.",
        "cloud_copy_heading" => "Cloud copy",
        "cloud_copy_help" => "Owner only, on the shop's Server. These change only the cloud copy; this device keeps everything. Clear history removes sales, ledgers and stock moves before the date and keeps opening balances for stock and dues. Tax law may require keeping records for years (India typically 6–8): create a backup first.",
        "cloud_clear_date_ph" => "Clear cloud history before (YYYY-MM-DD)",
        "cloud_ctl_pin_ph" => "Owner PIN",
        "cloud_ctl_confirm_ph" => "Type the words on the button",
        "cloud_clear_btn" => "Clear history · CLEAR CLOUD",
        "cloud_photos_btn" => "Delete photos · DELETE PHOTOS",
        "cloud_shop_btn" => "Delete cloud shop · DELETE CLOUD SHOP",
        // View on demand (owner plan step 10): another device reads a shop from the cloud.
        "cloud_mode_restore" => "Restore here",
        "cloud_mode_view" => "View only",
        "cloud_view_help" => "View only reads the shop from the cloud one screen at a time. Nothing is changed, and nothing is downloaded to this device.",
        "cloud_view_day_ph" => "Day (YYYY-MM-DD), empty for today",
        "cloud_view_prev" => "Day before",
        "cloud_view_next" => "Next day",
        "cloud_view_items_btn" => "Items and stock",
        "cloud_view_shops_btn" => "Other shops",
        "cloud_view_title" => "{shop} · view only",
        "cloud_view_bills_hint" => "Bills of the day, newest first. Tap one to see it.",
        "view_takings" => "{n} bills · {amount}",
        "view_takings_one" => "1 bill · {amount}",
        "view_tax_in" => "Tax in it: {amount}",
        "view_voided" => "Voided: {n} bills, {amount}",
        "view_voided_one" => "Voided: 1 bill, {amount}",
        "view_refunded" => "Refunded: {n} bills, {amount}",
        "view_refunded_one" => "Refunded: 1 bill, {amount}",
        "view_by_payment" => "By payment",
        "view_sold_most" => "Sold most",
        "view_no_bills" => "No bills on this day.",
        "view_more_bills" => "Only the newest {n} bills are listed.",
        "view_voided_word" => "Voided",
        "view_refunded_word" => "Refunded",
        "view_by" => "Billed by {name}",
        "view_tax_word" => "Tax",
        "view_changes" => "Changes after billing",
        "view_change_amend" => "Changed",
        "view_change_undo" => "Undone",
        "view_no_items" => "No items in the cloud copy yet.",
        "view_no_category" => "No category",
        "wipe_nothing_selected" => "Choose what to delete first.",
        "wipe_done" => "Selected local data deleted.",
        "wipe_schema_done" => "Shop setup wiped — choose Server or Client to continue.",
        "rounded_total" => "Rounded Total",
        "setup_app_khaynjo" => "Set up Khaynjo",
        "shop_logo_optional" => "Shop logo (optional)",
        "stock_type_help" => "Type the item name (part of it is enough), a quantity, then adjust. + Stock starts counting an item that is not counted yet.",
        "team_owner_help" => "Leave the person blank to add someone: name, job, username, PIN, and an optional password, then Add. Pick a staff member to edit name, username, password, screens, rights, and kitchen stations — then Save. Pick the Owner to change display name and login only (Owner keeps every screen). Your own PIN and password are one sign-in at the bottom. The Owner does not change anyone else's PIN.",
        "team_owner_row_help" => "You are editing the Owner: display name, username, and password only. Screens, money rights, and kitchen stations stay full for the Owner and are not shown here. Pick a staff member to change their job setup.",
        "team_owner_identity_hint" => "Owner keeps every screen and right. Save changes the display name and login only.",
        "save_owner_identity" => "Save Owner name and login",
        "save_owner_identity_named" => "Save {name}'s name and login",
        "save_owner_identity_ok" => "Saved Owner name and login for {name}",
        "staff_name_ph" => "Staff name",
        "staff_copy_hire_ph" => "Copy setup from (optional)",
        "staff_copy_hire" => "Use this person's setup",
        "staff_edit_name_ph" => "Display name",
        "staff_rename" => "Save name",
        "staff_copy_edit_ph" => "Copy setup from someone",
        "staff_copy_edit" => "Copy their setup onto selected",
        "staff_copy_edit_onto" => "Copy their setup onto {name}",
        "staff_deactivate_named" => "Remove {name}",
        "staff_renamed" => "Name saved",
        "staff_setup_copied_hire" => "Setup copied from {name} — set a new name and PIN, then Add staff",
        "staff_setup_copied_edit" => "Copied {from}'s setup onto {to}",
        "staff_copy_need_selected" => "Select who to edit first",
        "staff_copy_same" => "That is the same person — pick someone else",
        "staff_rename_need_selected" => "Select who to rename first",
        "team_pick_hint" => "Pick who to edit — for staff, screens, money rights, and kitchen stations appear; for Owner, name and login only.",
        "team_stations_help" => "Kitchen stations they may use",
        "team_stations_changed" => "Kitchen stations changed — Save setup for this person",
        "team_features_changed" => "Screens changed — Save setup for this person",
        "team_rights_changed" => "Rights changed — Save setup for this person",
        "they_owe_us" => "They owe us",
        "unit_at_cap" => "Unit @",
        "units_help" => "Codes for item labels (kg, piece, bag). Every unit must link — directly or through other units — to a standard (kg · cm · ml · pc), e.g. 1 crate = 2 box and 1 box = 20 cm. Conversions: 1 from = factor to. Currencies are never units.",
        "units_picker_help" => "Tap On/Off to show a unit in Buy and Menu pickers. Off units still convert.",
        "unit_picker_on" => "On",
        "unit_picker_off" => "Off",
        "we_owe_them" => "We owe them",
        "who_unlocking" => "Who is unlocking?",
        "locked_word" => "Locked",
        "set_owner_pin" => "SET OWNER PIN",
        "enter_owner_passcode" => "ENTER OWNER PIN",
        "enter_staff_passcode" => "ENTER STAFF PIN",
        "pin_hint_choose" => "Choose 4–12 digits · Enter or Save",
        "pin_hint_old_or_new" => "Your Owner PIN came back from the cloud: enter it, or choose a new one",
        "pin_hint_new" => "New 4–12 digit Owner PIN · Enter or Save",
        "pin_hint_shop_code" => "Shop device · pairing code {}",
        "pin_hint_books" => "This device holds the books",
        "pin_hint_paired" => "Extra till paired — unlock to sell",
        "pin_hint_pair_first" => "Extra till — pair to the shop device first",
        "unlock_to_continue" => "Unlock to continue",
        "no_staff_yet" => "No staff yet — unlock as Owner, then Team",
        "icon_new_selected" => "Icon: new file selected — tap Save brand",
        "icon_custom" => "Icon: custom venue mark",
        "icon_default" => "Icon: Kumkaj mark (default) — choose a custom one",
        "logo_yours" => "Logo: your shop logo — shown on screens and receipts",
        "logo_default" => "Logo: Kumkaj mark (default) — choose your own if you have one",
        "setup_complete" => "Setup complete",
        "onboard_fresh_tmpl" => "Fresh · {} — catalogue starts empty; add items in Items, then Done.",
        "onboard_book_tmpl" => "Book · {} — add items and opening credit, then Done.",
        "tmpl_blurb" => "Tables, ordering, kitchen tickets, billing, and books.",
        "reports_facet_title" => "Reports",
        "reports_facet_help" => "Day books, party aging, bank posts, and period P&L.",
        "against_bill_ph" => "Against bill # (optional)",
        "aliases_ph" => "Aliases (other names)",
        "amount_blank_full_ph" => "Amount (blank = full balance)",
        "amount_owed_ph" => "Amount owed",
        "amount_ph" => "Amount",
        "amount_received_ph" => "Amount received",
        "amount_we_pay_ph" => "Amount we pay",
        "business_name_ph" => "Business name",
        "code_bag_ph" => "Code (bag)",
        "conv_factor_ph" => "Factor (25 = 1 bag → 25 kg)",
        "country_code_ph" => "Country code (IN, GB…)",
        "credit_khata_amount_ph" => "Credit / khata amount",
        "credit_limit_ph" => "Credit limit (0 = none)",
        "from_code_ph" => "From code (bag)",
        "login_id_opt_ph" => "Username (required, unique)",
        "manager_pin_ph" => "Manager PIN (if required)",
        "new_branch_name_ph" => "New branch name",
        "new_password_ph" => "New password (optional)",
        "new_pin_ph" => "New PIN (4–12 digits)",
        "note_bank_ph" => "Note (deposit, withdrawal, …)",
        "note_buy_expense_ph" => "Note (fuel, rent, …)",
        "options_khaynjo_ph" => "Options (Size*: Small=199…)",
        "phone_ph" => "Phone",
        "place_name_ph" => "Name of this place",
        "qty_example_ph" => "Qty (e.g. 1.5 for kg)",
        "quantity_ph" => "Quantity",
        "reason_required_ph" => "Reason (required)",
        "service_pct_ph" => "Service % (0 / 10 / 12)",
        "short_code_ph" => "Short code (MG02)",
        "starting_password_ph" => "Starting password (optional)",
        "starting_pin_ph" => "Starting PIN (4–12 digits)",
        "station_name_ph" => "Station name (e.g. Tandoor)",
        "station_new_ph" => "Kitchen station (optional)",
        "table_name_ph" => "Table name (e.g. Patio 1)",
        "tax_rate_ph" => "Tax rate or % (e.g. 5, 18)",
        "to_code_ph" => "To code (kg)",
        "uncleared_no_ph" => "Uncleared # above",
        "unit_cost_ph" => "Unit cost",
        "unit_name_bag_ph" => "Name (Bag)",
        "unit_plate_ph" => "Unit (blank = each)",
        "pay_credit" => "Credit",
        "book_kind_today" => "Today books",
        "book_kind_month" => "This month books",
        "book_kind_aging" => "Outstanding / debit-credit",
        "book_kind_balance" => "Balance sheet",
        "order_help" => "Tap an item to add it.",
        "floor_help" => "Tap a table to take or change the order. Colours show free → seated → kitchen → ready → eating → bill → paid. Waitlist, reservations, and add-tables are in the sections below.",
        "kitchen_help" => "Kitchen tickets (KOT), newest last. Start → Ready → Done moves a ticket along. Tickets never show prices.",
        "kitchen_empty" => "No open tickets.",
        "add_a_table" => "Add a table",
        "add_station_heading" => "Add a kitchen station",
        "categories_help" => "Tap Use to file the item above under that category. Photo gives the category a picture; without one it shows its initials.",
        "dish_search_ph" => "Item name",
        "tile_free" => "Free",
        "tile_occupied" => "Occupied",
        "tile_food_ready" => "Food ready",
        "tile_bill_printed" => "Bill printed",
        "tile_paid" => "Paid",
        "summary_busy" => "tables busy",
        "summary_to_collect" => "to collect",
        "summary_on_floor" => "on the floor",
        "floor" => "Floor",
        "sizes_as_items_ph" => "Sizes (Half=120, Full=200)",
        "dish_group_ph" => "Dish group (optional)",
        "discount" => "Discount",
        "remove_discount" => "Remove discount",
        "apply_discount" => "Apply discount",
        "save_opening_cash" => "Save opening cash",
        "close_shift_print" => "Close shift and print slip",
        "area_prices_ph" => "Area prices (AC=220…)",
        "discount_ph" => "10% or 50",
        "discount_reason_ph" => "Reason (regular guest, late…)",
        "opening_float_ph" => "Opening cash in the drawer",
        "shift_counted_ph" => "Cash counted at handover",
        "opening_float" => "Opening cash (float)",
        "shift_handover" => "Shift handover",
        "shift_since" => "This shift since",
        "expected_in_drawer" => "Expected in drawer",
        "right_discount" => "Give a discount",
        "floor_in_kitchen" => "In kitchen",
        "floor_eating" => "Served",
        "new_category_row" => "New category — created when you save the item",
        "your_category" => "Your category",
        "category_search_ph" => "Category",
        "line_sent_state" => "Sent to kitchen",
        "cancel_item_short" => "Cancel",
        "nc_short" => "NC",
        "charge_again_short" => "Charge",
        "move_short" => "Move",
        "cancel_item_title" => "Cancel this item — the kitchen gets a cancel slip",
        "nc_item_title" => "Make this item complimentary (NC)",
        "charge_again_title" => "Charge this item again",
        "move_item_title" => "Move this item to another table",
        "already_cooked" => "Already cooked (wastage)",
        "not_cooked_yet" => "Not cooked yet",
        "return_to_customer" => "Return to customer",
        "short_by" => "Short by",
        "tip_not_sale" => "Tip (staff's, not a sale)",
        "right_settle" => "Take payment",
        "right_cancel_sent" => "Cancel a sent item",
        "right_complimentary" => "Complimentary (NC)",
        "right_move_table" => "Move / merge tables",
        "right_reprint" => "Print bill again",
        "right_allowed" => "Allowed",
        "right_with_approval" => "With approval",
        "right_denied" => "Not allowed",
        "editing_staff" => "Editing",
        "finding_server" => "Looking for the shop's server on this Wi‑Fi…",
        "no_server_found" => "None found. On the Server: Settings → Other devices → Allow extra tills (same Wi‑Fi). Or type the IP shown there.",
        "servers_found_pick" => "Tap the shop you want to connect to.",
        "server_host_selected" => "Using {host} — enter the pairing code, then Pair now.",
        "print_bill" => "Print bill",
        "table_actions" => "Table actions",
        "order_actions" => "Order actions",
        "fire_nothing_held" => "Nothing is held — tap Hold on a dish first, then Fire course sends it",
        "hold_already_sent" => "That dish is already with the kitchen — cancel it instead",
        "split_keep_one" => "Leave at least one dish on this bill",
        "split_counter_done" => "Separate bill made — it is in Drafts; tap it there to take its payment",
        "split_evenly_counter_done" => "Split into {n} bills — the others are in Drafts",
        "move_merge_table" => "Move / merge table",
        "move_help" => "Move this table's order to a free table, or merge it into a running one.",
        "move_target_ph" => "Table name (e.g. D5, P2)",
        "approval_pin_ph" => "Manager PIN (only if asked)",
        "move_here" => "Move here",
        "merge_into" => "Merge into it",
        "line_reason_ph" => "Reason (changed mind, out of stock…)",
        "line_qty_ph" => "Qty to cancel (blank = all)",
        "line_target_ph" => "Move to table (e.g. D5)",
        "confirm" => "Confirm",
        "menu_search_ph" => "Search item or short code",
        "customer_paid_ph" => "Customer paid",
        "tip_ph" => "Tip",
        "table_area_ph" => "Area (Dine In, Parcel…)",
        "table_range_ph" => "Many at once: D1-D20",
        "add_these_tables" => "Add these tables",
        "remove_these_tables" => "Remove these tables",
        "table_remove_ph" => "Remove: T1-T24 or one name",
        "find_server" => "Find the shop's server",
        "bill_format" => "Bill format",
        "reset_bill_format" => "Reset to default",
        "bill_format_reset" => "Bill format reset to default",
        "reset_kot_format" => "Reset to default",
        "kot_format_reset" => "KOT format reset to default",
        "kot_format_fields" => "Fields",
        "kot_field_show" => "Show",
        "kot_field_hide" => "Hide",
        "kot_field_on" => "show",
        "kot_field_off" => "hide",
        "kot_field_size" => "Font size",
        "kot_weight_light" => "Light",
        "bill_kot_panel_help" => "Bill and kitchen slip layout, each with its own content width. Bill Cashier is who issued or settled the bill; KOT Waiter is who sent that kitchen ticket — the full order story stays in the books.",
        "std_size_ph" => "e.g. 18, 20, 26…",
        "kot_show_shop" => "Shop name",
        "kot_show_time" => "Time",
        "kot_show_waiter" => "Waiter",
        "kot_show_station" => "Station",
        "kot_show_table" => "Table",
        "kot_show_kot_no" => "KOT No",
        "kot_kind_heading" => "KOT kind",
        "kot_kind_original" => "Original",
        "kot_kind_duplicate" => "Duplicate",
        "kot_kind_modified" => "Modified",
        "kot_kind_cancelled" => "Cancelled",
        "kot_style_title" => "Title",
        "kot_weight_regular" => "Regular",
        "kot_weight_bold" => "Bold",
        "kot_align_start" => "Start",
        "kot_align_center" => "Center",
        "kot_align_end" => "End",
        "content_width_bill" => "Bill content width (mm)",
        "content_width_kot" => "KOT content width (mm)",
        "content_width_ph" => "Content width 40–210 mm",
        "content_width_bill_help" => "How wide the guest bill prints, in mm (40–210). It prints at this real size on any paper; on paper narrower than this, the part past the printable edge is cut (see Paper). Kitchen tickets have their own width on the KOT tab.",
        "content_width_kot_help" => "How wide the kitchen ticket prints, in mm (40–210). It prints at this real size on any paper; on paper narrower than this, the part past the printable edge is cut (see Paper). Guest bills have their own width on the Bill tab.",
        "vp_paper_width" => "Content width (mm)",
        "vp_paper_width_ph" => "Content width 40–210 mm",
        "vp_paper_width_help" => "Content width is set under Bill & KOT format — separately for the bill (default 210 mm) and the kitchen ticket (default 80 mm).",
        "std_size" => "Font size",
        "kot_copies" => "Copies",
        "kot_copies_1" => "1",
        "kot_copies_2" => "2",
        "kot_copies_3" => "3",
        "kot_title_ph" => "Title (blank = kitchen default)",
        "kot_footer_ph" => "Kitchen note (optional)",
        "kot_preview" => "Preview",
        "test_kot_format" => "Test KOT",
        "test_kot_sent" => "Kitchen ticket preview sent",
        "test_bill_format" => "Test bill",
        "test_bill_sent" => "Bill preview sent",
        "test_print_no_printer" => "No printer for that job — choose one on this screen",
        "std_print" => "Bill print size",
        "std_print_help" => "Font size for Standard Portrait and Landscape bill jobs on OS / document printers (enter points — not Small/Normal/Large). Same size on both orientations. Kitchen slip sizes are on the KOT tab.",
        "save_std_print" => "Save bill print size",
        "std_print_saved" => "Bill print size saved",
        "print_brand_kit" => "Print brand kit",
        "print_brand_kit_help" => "Optional stamp and payment QR images on bill faces and the LAN guest display. Dynamic UPI QR from the VPA above still works when no payment QR image is set.",
        "choose_stamp" => "Choose stamp",
        "clear_stamp" => "Clear stamp",
        "stamp_none" => "Stamp: none",
        "choose_payment_qr" => "Choose payment QR",
        "clear_payment_qr" => "Clear payment QR",
        "aggregator_import" => "Aggregator orders (file)",
        "aggregator_import_help" => "Optional Local import: put import_aggregator_orders.json in the backups folder (array or {\"orders\":[…]}), then tap Import. Never blocks the counter; live Zomato/Swiggy is Cloud.",
        "import_aggregator_file" => "Import aggregator file",
        "team_pick_ph" => "Staff to edit (name or username)",
        "select_staff" => "Select this staff",
        "rights_help" => "Money & floor actions for this person — tap to cycle: Allowed → Needs boss PIN → Not allowed. Print bill again is bills only; kitchen stations are the checklist below.",
        "own_item_name" => "Use this as your own item name",
        "on_your_menu" => "On your menu",
        "edit" => "Edit",
        "schemes" => "Schemes / offers",
        "schemes_help" => "BOGO, percent-off, and fixed combos. Combos expand to kitchen lines on Send KOT; components stay held until the combo fires. Example: Buy 2 Thali get 1 Chaas",
        "scheme_bogo_ph" => "Buy 2 Thali get 1 Chaas",
        "add_scheme" => "Add BOGO",
        "schedule_ph" => "Hours (e.g. Mon-Fri 07:00-11:00)",
        "show_upi_qr" => "Show UPI QR",
        "close_upi_qr" => "Close",
        "upi_qr_help" => "Guest scans and pays. Tap Take payment after they pay. Second screen: open Server URL /display on LAN.",
        "kot_recall" => "Recall",
        "recently_done" => "Recently done",
        "recall_kot_ph" => "KOT # to recall",
        "role_help_customer" => "Role: Customer — khata (they owe us). Same party can also supply stock.",
        "role_help_both" => "Roles: Customer + Supplier — one party, khata and payable ledgers, net in Reports.",
        "role_help_supplier" => "Role: Supplier — we owe them for purchases.",
        "choose_table" => "Choose a table",
        "change_table" => "Change table",
        "pick_table_banner" => "Pick a table for this order",
        "items_word" => "items",
        "items_one" => "1 item",
        "items_section" => "Items",
        "back_to_order" => "Back to order",
        "new_items_head" => "Not sent yet",
        "price_ph" => "Price",
        "price_ph_gst_inside" => "Price ({tax} inclusive)",
        "cancel_needs_table" => "Open this order from Floor (a table) to cancel after the kitchen has it — counter KOTs stay on the ticket until you take payment",
        "taxable_value" => "Taxable value",
        "gst_inside_price_note" => "({tax} inclusive)",
        "template_import_progress" => "Importing… {d}/{t}",
        "resv_heading" => "Reservations",
        "resv_name_ph" => "Guest name",
        "resv_phone_ph" => "Phone (optional)",
        "resv_guests_ph" => "Guests",
        "resv_when_ph" => "When — 20:30, tomorrow 13:00",
        "resv_table_ph" => "Table (optional)",
        "resv_add" => "Book",
        "resv_seat" => "Seated",
        "resv_none" => "No bookings coming up.",
        "guests_word" => "guests",
        "delivery_by_ph" => "Delivery by (rider / staff)",
        "kitchen_all_day_head" => "To cook now",
        "kitchen_tab_live" => "Live",
        "kitchen_tab_recall" => "Recall",
        "kitchen_tab_stations" => "Stations",
        "split_bill" => "Split bill",
        "split_go" => "Make separate bill",
        "cancel" => "Cancel",
        "opening_client" => "Opening client…",
        "preparing_desk" => "Preparing desk…",
        "opening_server" => "Opening server…",
        "creating_server" => "Creating server…",
        "setup_restoring" => "Restoring backup…",
        "setup_restored" => "Restored — unlock with the Owner PIN from that backup.",
        "restore_pictures_missing" => "This backup has no photos or attached files in it: {n} are missing. Khaynjo Cloud brings back what it holds; a shop setup file brings back photos only.",
        "restore_pictures_missing_one" => "This backup has no photos or attached files in it: 1 is missing. Khaynjo Cloud brings back what it holds; a shop setup file brings back photos only.",
        "cloud_restore_files_missing" => "{n} attached file(s) did not come back: they were never saved to Khaynjo Cloud.",
        "split_help" => "Tap the dishes one guest pays for · {n} picked",
        "split_send_first" => "Send KOT first — only dishes the kitchen has can go to a separate bill",
        "split_pick_some" => "Tap the dishes for the separate bill first",
        "split_done" => "Separate bill made — it's on the floor next to this table",
        "split_marked" => "separate bill",
        "add_dishes" => "Add dishes",
        "order_so_far" => "On this order: {n} · {total}",
        "no_dish_match" => "No dish matches “{q}”",
        "pick_done" => "Done",
        "printer_mode_first" => "First that works",
        "printer_mode_all" => "Print on all",
        "kot_show_area" => "Area",
        "dishes_n" => "{n} dishes",
        "dishes_one" => "1 dish",
        "recipe_ph" => "Recipe (Rice=0.2, Paneer=0.15)",
        "reorder_ph" => "Buy more at",
        "set_reorder" => "Set reorder level",
        "low_stock_alert" => "Running low — buy soon: {items}",
        "unpriced_note" => "{n} dishes on your menu have no price yet — they bill at 0 until you set one.",
        "unpriced_note_one" => "1 dish on your menu has no price yet — it bills at 0 until you set one.",
        "show_unpriced" => "Show only dishes without a price",
        "show_all_dishes" => "Show all dishes",
        "role_waiter" => "Waiter",
        "role_kitchen" => "Kitchen",
        "role_title_rest_ph" => "Role title (e.g. Captain)",
        "preset_help_rest" => "Waiter: takes orders and runs tables. Cashier: also takes payment. Kitchen: the kitchen screen. Manager: also the menu, cancels and discounts.",
        "kind_raw" => "Raw material",
        "kind_resale" => "Bought & resold",
        "kind_dish" => "Dish we make",
        "buy_unit_ph" => "Unit (kg, litre, pcs)",
        "add_another_way" => "+ Add another way",
        "parts_status" => "Entered {a} of {b} · {c} left",
        "save_expense" => "Save expense",
        "rest_ph" => "Rest",
        "low_badge" => "Low",
        "stock_empty" => "Nothing in stock yet — what you record on Buy shows up here.",
        "recent_changes" => "Recent changes",
        // Money-lane chips on the order desk / Settings (template words).
        "lane_declared_label" => "Tax invoice",
        "lane_owner_label" => "Cash memo",
        "money_lane_bill" => "Bill: {lane}",
        // Text selection menu (selection_menu.rs).
        "sel_copy" => "Copy",
        "sel_select_all" => "Select all",
        "sel_copied" => "Copied",
        // Templates: app level at onboarding, menu-items level on Menu.
        // Short states — what they mean is in the Stamp / Payment QR ℹ tips.
        "stamp_on" => "Stamp: on file",
        "pay_qr_on" => "Payment QR: on file",
        "pay_qr_off" => "Payment QR: none",
        // Settings → Printers is Find + the saved list only (2026-11-13).
        "printers_screen_tip" => "Find lists the printers this device can use and saves them for this shop. Bill printers: Bill & KOT format → Bill. Kitchen: Kitchen → Kitchen stations.",
        "printers_found_none" => "No printers found.",
        // Settings → KOT: copy one kind's line styles from another (2026-11-13).
        // Loading screen before a screen switch that was slow last time.
        "nav_loading" => "Loading…",
        "kot_copy_from" => "Copy from",
        "kot_copy_from_help" => "Copies the size, weight and alignment of every line from that kind into this one. This kind keeps its own banner, item prefix and strike. Save KOT format to keep it.",
        // Messages written in English where they happen (`Err("…")`, a status
        // line), most deep in the books code, which knows no language. A
        // `msg_*` text is the code's exact words, `{name}` where the code puts
        // a value in; `shown_message` translates it on its way to the screen.
        // Change the words here and in the code together:
        // `every_message_key_is_written_in_code` holds them to each other.
        // Lock screen (2026-12-17, L6 wave 1).
        "msg_storage_not_ready" => "Storage not ready",
        "msg_storage_restart" => "Storage not ready — restart the app",
        "msg_trading_history_cleared" => "Trading history cleared",
        "msg_staff_name_needed" => "Type a staff name or username, or pick from the list",
        "msg_username_shared" => "Several people share that username — fix Team logins",
        "msg_several_named" => "Several people named \"{name}\" — pick from the list or use their username",
        "msg_several_matches" => "Several matches for \"{name}\" — pick from the list or type their username",
        "msg_no_staff_matching" => "No staff matching \"{name}\"",
        // Lock screen: pairing an extra till.
        "msg_extra_tills_lan_failed" => "Extra tills on, LAN listen failed: {error}",
        "msg_extra_tills_on" => "Extra tills on · pairing code {code}",
        "msg_extra_tills_off" => "Extra tills off — this device still holds the shop books",
        "msg_pair_type_address" => "Type the shop device's address and its pairing code",
        "msg_the_shop" => "the shop",
        "msg_paired_with" => "Paired with {name} — sign in with your shop PIN",
        "msg_pin_wait" => "Too many wrong PINs — wait {secs}s, then try again",
        "msg_pin_min_digits" => "Enter at least 4 digits, then Unlock",
        "msg_new_owner_pin_welcome" => "New Owner PIN set — welcome back, {name}",
        "msg_checking_pin" => "Checking your PIN with the shop…",
        "msg_offline_orders_wait" => "Offline — orders wait on this device until the Wi‑Fi is back",
        "msg_cant_reach_server" => "Can't reach the shop's server — check the Wi‑Fi (or unlock once while online so this device remembers your PIN)",
        "msg_not_signed_in_here" => "{error} — and this person has not signed in on this device before",
        "msg_pair_before_selling" => "Pair to the shop device before selling",
        "msg_welcome_finish_setup" => "Welcome, {name} — finish shop setup",
        "msg_welcome_note" => "Welcome, {name} · {note}",
        "msg_welcome" => "Welcome, {name}",
        "msg_pins_locked_for" => "Too many wrong PINs — locked for {secs}s",
        "msg_wrong_owner_pin" => "Wrong Owner PIN — {left} tries left",
        "msg_wrong_owner_pin_one" => "Wrong Owner PIN — 1 try left",
        "msg_add_staff_first" => "Add staff in Team first, or unlock as Owner",
        "msg_selected_staff" => "selected staff",
        "msg_wrong_pin_for" => "Wrong PIN for {who} — {left} tries left",
        "msg_wrong_pin_for_one" => "Wrong PIN for {who} — 1 try left",
        "msg_supplier_not_on_bill" => "{name} is a supplier, not a customer, so they are not on this bill. Pick or type a customer, or mark them Both in Parties.",
        "msg_customer_not_supplier" => "{name} is a customer, not a supplier. To buy from them on account, mark them Both in Parties.",
        "msg_owner_new_pin_first" => "Owner must set a new PIN first",
        "msg_wrong_login" => "Wrong login or password",
        "msg_pair_this_device_first" => "Pair this device with the shop first",
        "msg_unlock_with_pin_first" => "Unlock with PIN first",
        "msg_unlock_first" => "Unlock first",
        "msg_extra_till_refused" => "{what} on the shop device — this is an extra till",
        "msg_forgot_server" => "Forgot the Server — pair again to sell",
        "msg_pair_first" => "Pair first",
        "msg_client_not_paired" => "Client is not paired to a Server — connect first",
        // Khaynjo account sign-in (Lock screen and Settings).
        "msg_cloud_something_wrong" => "Something went wrong.",
        "msg_cloud_weak_password" => "Use a password with at least 6 characters.",
        "msg_cloud_email_used" => "That email is already used by another account.",
        "msg_cloud_no_account" => "No account with that email. Continue to create one, or use another method.",
        "msg_cloud_wrong_password" => "Email or password is wrong.",
        "msg_cloud_too_many" => "Too many attempts. Try again later.",
        "msg_cloud_disabled" => "This account is disabled.",
        "msg_cloud_method_off" => "That sign-in method is not enabled yet.",
        "msg_cloud_enter_email" => "Enter an email address.",
        "msg_cloud_enter_password" => "Enter your password.",
        "msg_cloud_link_copied" => "Link copied — paste it into your browser: {link}",
        "msg_cloud_no_browser" => "Cannot open a browser on this device.",
        "msg_cloud_phone_format" => "Enter the phone number with its country code, like +91 98765 43210.",
        "msg_cloud_code_wrong" => "That code is not right. Check the SMS and try again.",
        "msg_cloud_code_expired" => "That code has expired. Send a new one.",
        "msg_cloud_codes_quota" => "Too many codes sent. Try again later.",
        "msg_cloud_email_other_method" => "That email already has a Khaynjo account with another sign-in method. Sign in that way.",
        "msg_cloud_provider_rejected" => "The provider's answer was not accepted. Try again.",
        "msg_cloud_not_finished" => "Sign-in did not finish. Try again.",
        "msg_cloud_phone_unavailable" => "Phone sign-in is not available in this build yet.",
        "msg_cloud_code_not_sent" => "Could not send the code.",
        "msg_cloud_cancelled" => "Sign-in cancelled.",
        "msg_cloud_timed_out" => "Sign-in timed out. Try again.",
        "msg_cloud_answer_mismatch" => "Sign-in answer did not match. Try again.",
        "msg_cloud_provider_refused" => "The provider refused: {why}",
        "msg_cloud_provider_not_set_up" => "{provider} sign-in is not set up in this build.",
        "msg_cloud_provider_unavailable" => "{provider} sign-in is not available in this build.",
        "msg_cloud_provider_not_allowed" => "{provider} sign-in was not allowed: {why}",
        // Order screen, Floor and the ticket.
        "msg_not_allowed_order" => "Not allowed to order",
        "msg_one_taken_off" => "One {item} taken off",
        "msg_taken_off_order" => "{item} taken off the order",
        "msg_item_added" => "{item} added",
        "msg_item_added_no_price" => "{item} added · it has no price yet — set it on Menu",
        "msg_missing_item" => "Missing item",
        "msg_table_add_items" => "{table} — add items and send them to the kitchen, or Print bill / Take payment",
        "msg_table_tap_items" => "{table} — tap items, then send them to the kitchen",
        "msg_table_gone" => "Table gone",
        "msg_payment_pending" => "{table} — payment pending. Collect at the counter; the table releases when the payment is recorded",
        "msg_bill_request_for" => "Bill request for {table}",
        "msg_asking_for_bill" => "{table} — asking the counter for the bill…",
        "msg_reprint_not_allowed" => "Not allowed to print the bill again — ask the owner",
        "msg_print_bills_not_allowed" => "Not allowed to print bills — ask the owner",
        "msg_bill_printed_guests" => "Bill printed — take payment when the guests pay",
        "msg_printing_at_counter" => "Printing the bill at the counter…",
        "msg_bill_not_printed" => "Bill not printed ({error}) · {no_paper}",
        "msg_no_open_bill_yet" => "{table} — no open bill yet",
        "msg_bill_on_screen" => "Bill on screen — print it from the printer icon on the table card when ready",
        "msg_table_occupied" => "{table} occupied — guests seated",
        "msg_sending" => "{name} — sending…",
        "msg_table_free" => "{table} is free",
        "msg_undo_printed_not_allowed" => "Not allowed to undo a printed bill — ask the owner",
        "msg_bill_undone_open" => "{table} — bill undone, table open again",
        "msg_waiting_to_send" => "{item} is waiting to send — it can be changed once the kitchen has it",
        "msg_not_allowed_sell" => "Not allowed to sell",
        "msg_cart_empty" => "Cart is empty",
        "msg_send_kot_then_pay" => "Send the new items to the kitchen first, then Take payment",
        "msg_nothing_to_charge_price" => "Nothing to charge — give these items a price on Menu, or allow ₹0 sales in Settings",
        "msg_closed_nothing_to_charge" => "{table} closed — nothing to charge, table is free",
        "msg_pay_negative" => "Payment amounts cannot be negative",
        "msg_paid_tip_negative" => "Customer paid and tip cannot be negative",
        "msg_paid_short" => "Customer paid {paid} but the cash part and tip need {need}",
        "msg_type_pay_amounts" => "Type amounts in Cash / UPI / Card / Credit, then Take payment",
        "msg_parts_mismatch" => "Parts add to {parts} but bill is {bill} — adjust the amounts",
        "msg_redeem_needs_customer" => "Pick a customer to redeem loyalty, wallet or voucher",
        "msg_redeem_not_on_bill" => "The loyalty, wallet or voucher to redeem does not match this bill. Tap Clear redeem, apply it again, then take payment.",
        "msg_amend_split_needs_way" => "This bill was paid in parts. Tap how the new total was paid (Cash, UPI, Card or Credit), then Amend.",
        "msg_amend_credit_needs_customer" => "This bill has no customer, so it cannot go on credit. Pick another way it was paid.",
        "msg_credit_needs_customer" => "Credit part needs a customer — type a name or Pick one",
        "msg_payment_place" => "Payment {amount} · {place}",
        "msg_saved_sending_counter" => "{amount} · {summary} saved — sending to the counter",
        "msg_billed" => "Billed {bill_no} · {summary}",
        "msg_customer_name_required" => "Customer name required",
        "msg_credit_customer" => "Credit customer: {name}",
        "msg_added" => "Added {name}",
        "msg_pick_party_first" => "Pick a party first",
        "msg_pick_party_or_name" => "Pick a party or type a name",
        "msg_bill_number_from_list" => "Bill # must be a number from the list",
        "msg_no_such_open_bill" => "No such open bill",
        "msg_pick_customer_first" => "Pick a customer first",
        "msg_customer_not_found" => "Customer not found",
        "msg_points_whole" => "Points must be a whole number",
        "msg_points_negative" => "Points cannot be negative",
        "msg_points_available" => "Only {points} points available",
        "msg_wallet_only_has" => "Wallet only has {amount}",
        "msg_voucher_empty" => "Nothing left on this voucher",
        "msg_voucher_above_zero" => "Voucher amount must be above zero",
        "msg_nothing_to_redeem" => "Nothing to redeem",
        "msg_till_redeem_cleared" => "Till redeem cleared",
        "msg_not_allowed_wallets" => "Not allowed to top up wallets",
        "msg_not_allowed_vouchers" => "Not allowed to issue vouchers",
        "msg_who_paid" => "{who} paid {amount}",
        "msg_who_settled_via" => "{who}: settled {amount} via {method}",
        "msg_who_saved_sending" => "{who}: {amount} saved — sending to the counter",
        "msg_advance_held" => "Advance {amount} via {method} · held {held}",
        "msg_paid_debt_cleared" => "Paid {amount} via {method} · debt cleared · advance {advance}",
        "msg_settled_via" => "Settled {amount} via {method}",
        "msg_paid_still_owes" => "Paid {amount} via {method} · still owes {owes}",
        "msg_discount_removed" => "Discount removed",
        "msg_add_items_first" => "Add items first",
        "msg_discount_reason" => "Say why the bill is discounted",
        "msg_discount_applied" => "Discount {amount} applied",
        "msg_open_table_first" => "Open a table first",
        "msg_split_companion" => "Split into {n} companion bill(s)",
        "msg_fired_course" => "Fired course 1",
        "msg_firing_course" => "Firing course 1…",
        "msg_tap_line_first" => "Tap a line on the ticket first",
        "msg_line_not_on_order" => "That line is not on the table order yet — send it to the kitchen first, or seat the table",
        "msg_line_held" => "Line held",
        "msg_holding_line" => "Holding line…",
        "msg_line_held_fire" => "Line held — it stays off the kitchen ticket until Fire course",
        "msg_waiter_call_queued" => "Waiter call queued",
        "msg_calling_waiter" => "Calling waiter…",
        "msg_waiter_call_clear" => "Waiter call queued — it shows on the table's Floor tile until someone clears it",
        "msg_ticket_gone" => "Ticket gone",
        "msg_ticket_moved_on" => "Ticket moved on",
        "msg_only_unsent_held" => "Only unsent lines can be held",
        "msg_missing_sale" => "Missing sale",
        "msg_sale_not_found" => "Sale not found",
        "msg_selected_sale" => "Selected sale {short} — edit lines/total, then Amend",
        "msg_not_allowed_amend" => "Not allowed to amend sales",
        "msg_select_sale_first" => "Select a sale first",
        "msg_amended_on_books" => "Amended on the shop's books · history kept",
        "msg_amending" => "Amending…",
        "msg_amended_sale" => "Amended sale · Rounded Total {total} · history kept",
        "msg_sale_voided_books" => "Sale voided on the shop's books",
        "msg_voiding" => "Voiding…",
        "msg_sale_voided" => "Sale voided",
        "msg_sale_voided_by" => "Sale voided · approved by {who}",
        "msg_sale_refunded_books" => "Sale refunded on the shop's books",
        "msg_refunding" => "Refunding…",
        "msg_sale_refunded" => "Sale refunded",
        "msg_sale_refunded_by" => "Sale refunded · approved by {who}",
        "msg_no_finished_kot" => "No finished KOT #{n} today",
        "msg_no_ticket_to_recall" => "No finished ticket to recall",
        "msg_ticket_recalled" => "Ticket recalled",
        "msg_whatsapp_opened" => "WhatsApp share opened (Net optional on device)",
        "msg_sending_whatsapp" => "Sending bill on WhatsApp…",
        "msg_open_day_close_first" => "Open Day close first",
        "msg_missing_cart_line" => "Missing cart line",
        "msg_type_or_pick_item" => "Type or pick the item first",
        "msg_several_items_called" => "More than one item is called \"{name}\" — pick it from the list.",
        "msg_pick_item_first" => "Pick an item first",
        "msg_item_no_longer_on_order" => "That item is no longer on the order",
        "msg_table_order_changed" => "This table's order has changed — check it, then Take payment",
        "msg_cloud_delete_pending" => "The cloud backup is not deleted yet ({why}). Cloud sync stays off until it is; Khaynjo keeps trying.",
        "msg_cloud_sign_in_ended" => "Your Khaynjo Cloud sign-in has ended, so this shop is not backing up. Sign in again in Settings → Khaynjo account.",
        "msg_cloud_restore_no_shops" => "This Khaynjo account has no shops in the cloud. Sign in with the account the shop was linked to.",
        "msg_cloud_restore_already_here" => "This shop is already on this device. Open it from the list of shops.",
        "msg_cloud_restore_no_plan" => "This shop has no cloud plan, so the cloud keeps none of its data. Create a new shop instead.",
        "msg_cloud_restore_ended" => "This shop's cloud plan has ended, so its data can no longer be downloaded. Renew it in Cloud shop, then try again.",
        "msg_cloud_restore_support_only" => "This shop's plan is support only, so the cloud keeps none of its data.",
        "msg_cloud_restore_failed" => "The download stopped before it finished ({why}). Nothing was kept on this device and the shop's data is safe in the cloud. Try again.",
        "msg_cloud_restore_done" => "The shop is back from Khaynjo Cloud: {n} change(s) downloaded. Enter your Owner PIN, or choose a new one, to open it.",
        "msg_cloud_restore_other_device" => "This shop is still open on another device. Until that device stops, this one only receives its changes.",
        "msg_cloud_restore_downloading" => "Downloading the shop from Khaynjo Cloud…",
        "msg_cloud_restore_has_books" => "This shop already has its own books here, so another shop cannot be restored into it.",
        "cloud_other_accounts_shop" => "This shop belongs to {owner}. You signed in as {user}, so nothing here was changed. To open a shop for {user}: {back}, then {create} or {restore}.",
        "cloud_another_account" => "another Khaynjo account",
        "msg_cloud_link_dropped" => "This shop's cloud copy belongs to another Khaynjo account, so the shop was unlinked from {user}. Nothing in the shop was changed.",
        "msg_cloud_other_accounts_copy" => "This shop's cloud copy belongs to another Khaynjo account, so nothing was backed up.",
        "msg_cloud_changes_held" => "{n} change(s) could not be backed up: Khaynjo Cloud set them aside. They stay on this device; newer changes back up as usual.",
        "msg_cloud_no_plan" => "This shop has no live cloud plan — nothing is backed up to the cloud. The till works as before.",
        "msg_cloud_plan_ended" => "This shop's cloud plan has ended — nothing is backed up to the cloud. The till works as before.",
        "msg_cloud_support_only" => "This shop's plan is support only — cloud backup is not part of it.",
        "msg_cloud_retrieve_only" => "This shop's cloud plan has ended. Its cloud copy can still be fetched; new changes are not backed up.",
        "msg_cloud_caught_up" => "Caught up with cloud.",
        "msg_cloud_sync_in_progress" => "Sync in progress…",
        "msg_cloud_paused_after_wipe" => "Sync paused after wipe — Restore or Start fresh in Backup.",
        "msg_cloud_not_backed_up" => "{n} changes not yet backed up.",
        "msg_cloud_one_not_backed_up" => "1 change not yet backed up.",
        "msg_cloud_waiting_to_apply" => "{n} cloud changes waiting to apply.",
        "msg_cloud_one_waiting_to_apply" => "1 cloud change waiting to apply.",
        "msg_cloud_unsent_and_waiting" => "{unsent} unsent locally, {n} waiting to apply from cloud.",
        "msg_cloud_sync_sent_received" => "Cloud sync: sent {n} · received {total} · {state}",
        "msg_cloud_plan_live_size" => "Live cloud · {gb} GB",
        "msg_cloud_plan_live" => "Live cloud",
        "msg_cloud_plan_paid_until" => "This shop's cloud plan: {plan}, paid until {date}.",
        "msg_cloud_plan_open_ended" => "This shop's cloud plan: {plan}.",
        "msg_cloud_plan_in_grace" => "This shop's cloud plan ended on {date}. It still backs up for a short time; renew it from Cloud shop.",
        "msg_cloud_storage_near" => "This shop's cloud storage is almost full ({used} of {quota} GB). Buy more GB on Cloud shop before it fills up.",
        "msg_cloud_storage_full" => "This shop's cloud storage is full ({used} of {quota} GB). Backups go on; please buy more GB on Cloud shop.",
        "msg_cloud_copies_slowed" => "This year's full downloads of this shop from the cloud are used up: further full downloads are slower until the plan renews. Normal syncing is not affected.",
        "msg_cloud_ctl_server_only" => "Only the shop's Server can change its cloud copy.",
        "msg_cloud_ctl_pin" => "Enter the Owner PIN to change the cloud copy.",
        "msg_cloud_ctl_type" => "Type {word} to confirm.",
        "msg_cloud_ctl_busy" => "Another device is writing this shop's cloud copy, or changes are still on their way. Try again in a minute.",
        "msg_cloud_ctl_working" => "Working on the cloud copy…",
        "msg_cloud_clear_already" => "The cloud copy is already cleared up to that date.",
        "msg_cloud_clear_date" => "Enter the date as YYYY-MM-DD.",
        "msg_cloud_clear_done" => "Cloud history before {day} cleared: {n} entries removed, {mb} MB freed. This device keeps all of it.",
        "msg_cloud_clear_done_one" => "Cloud history before {day} cleared: 1 entry removed, {mb} MB freed. This device keeps all of it.",
        "msg_cloud_photos_done" => "{n} photos deleted from the cloud. They stay on this device.",
        "msg_cloud_photos_done_one" => "1 photo deleted from the cloud. It stays on this device.",
        "msg_cloud_shop_done" => "Cloud shop deleted. This shop is signed out of the cloud and keeps its books here.",
        "msg_view_reading" => "Reading from the cloud…",
        // L6 wave 2 (2026-12-19): Settings, Menu, Parties, Team, printers, SMS / WhatsApp, the wifi, backups.
        "msg_did_not_finish_a_page" => "\"{name}\" did not finish a page",
        "msg_did_not_finish_the_job" => "\"{name}\" did not finish the job",
        "msg_did_not_start_a_page" => "\"{name}\" did not start a page",
        "msg_did_not_take_the_job" => "\"{name}\" did not take the job",
        "msg_did_not_take_the_page" => "\"{name}\" did not take the page",
        "msg_took_none_of_the_job" => "\"{printer}\" took none of the job",
        "msg_amount_cannot_be_negative" => "Amount cannot be negative",
        "msg_android_printmanager_refused_the_image" => "Android PrintManager refused the image job",
        "msg_android_printmanager_refused_the_job" => "Android PrintManager refused the job",
        "msg_android_has_no_system_printer" => "Android has no system printer drivers for kitchen tickets — use a network address (host:9100) in Settings → Printers",
        "msg_android_print_service_is_only" => "Android print service is only on Android",
        "msg_area_order_saved" => "Area order saved",
        "msg_at_most_custom_bill_lines" => "At most {n} custom bill lines",
        "msg_at_most_custom_kot_lines" => "At most {n} custom KOT lines",
        "msg_bluetooth_address_must_be_six" => "Bluetooth address must be six bytes (got {s}) — use bt:AA:BB:CC:DD:EE:FF",
        "msg_bluetooth_printing_is_not_supported" => "Bluetooth printing is not supported on this system",
        "msg_bluetooth_write_failed_for_pair" => "Bluetooth write failed for {mac} — pair the printer, and if Android asks to allow \"Nearby devices\", allow it and print again",
        "msg_book_selected_add_opening_items" => "Book selected — add opening items / credit below, then Done — open books",
        "msg_booking_not_found" => "Booking not found",
        "msg_busy" => "Busy",
        "msg_cancelled" => "Cancelled",
        "msg_cannot_change_owner_setup_this" => "Cannot change Owner setup this way",
        "msg_category_set_to_add_or" => "Category set to {category} — Add or save the item to file it there",
        "msg_checking_whatsapp" => "Checking WhatsApp…",
        "msg_could_not_read_that_backup" => "Could not read that backup",
        "msg_could_not_read_that_photo" => "Could not read that photo",
        "msg_could_not_read_the_category" => "Could not read the category photo: {e}",
        "msg_could_not_read_the_file" => "Could not read the file: {e}",
        "msg_could_not_read_the_icon" => "Could not read the icon: {e}",
        "msg_could_not_read_the_photo" => "Could not read the photo: {e}",
        "msg_could_not_read_the_picture" => "Could not read the picture: {e}",
        "msg_could_not_remove_they_are" => "Could not remove {removed_name} — they are still on the team",
        "msg_could_not_start_the_copy" => "Could not start the copy",
        "msg_count_the_drawer_and_type" => "Count the drawer and type the cash",
        "msg_counted_cash_cannot_be_negative" => "Counted cash cannot be negative",
        "msg_creating_backup" => "Creating backup…",
        "msg_currency" => "Currency: {code}",
        "msg_customer_has_no_phone_number" => "Customer has no phone number",
        "msg_customer_has_not_consented_to" => "Customer has not consented to WhatsApp messages",
        "msg_days_must_be_a_number" => "Days must be a number (1–90)",
        "msg_decode_image" => "Decode image: {e}",
        "msg_deleting_cloud_backup" => "Deleting cloud backup…",
        "msg_device_gone" => "Device gone",
        "msg_diagnostics_level" => "Diagnostics level: {level}",
        "msg_diagnostics_not_ready" => "Diagnostics not ready",
        "msg_encode_webp" => "Encode WebP: {e}",
        "msg_enter_seconds_as_a_number" => "Enter seconds as a number (3–60)",
        "msg_factor_must_be_a_number" => "Factor must be a number > 0",
        "msg_finish_owner_pin_setup_before" => "Finish Owner PIN setup before adding staff",
        "msg_gateway_address_or_token_is" => "Gateway address or token is empty",
        "msg_guest_name_required" => "Guest name required",
        "msg_guests_can_t_be_negative" => "Guests can't be negative",
        "msg_guests_must_be_a_whole" => "Guests must be a whole number",
        "msg_icon_selected_tap_save_brand" => "Icon selected — tap Save brand",
        "msg_items_must_be_a_number" => "Items must be a number (1–100)",
        "msg_local_wipe_done_cloud_delete" => "Local wipe done; cloud delete needs a signed-in session",
        "msg_login_saved_for" => "Login saved for {who}",
        "msg_making_backup_copy" => "Making backup copy…",
        "msg_menu_photos_ready" => "Menu photos ready ({n})",
        "msg_missing_backups_import_branch_snapshot" => "Missing backups/import_branch_snapshot.json",
        "msg_missing_product" => "Missing product",
        "msg_name_required" => "Name required",
        "msg_new_pairing_code_devices_already" => "New pairing code {code} — devices already paired keep working",
        "msg_new_party_form_cleared" => "New party — form cleared",
        "msg_no_autostart_folder_on_this" => "No autostart folder on this system",
        "msg_no_books_open" => "No books open",
        "msg_no_branch_matches" => "No branch matches \"{branch}\"",
        "msg_no_home_folder_on_this" => "No home folder on this system",
        "msg_no_local_server_tests_use" => "No local server (tests use their own books)",
        "msg_no_local_server_yet_choose" => "No local server yet — choose Server Mode",
        "msg_no_menu_item_named" => "No menu item named '{name}'",
        "msg_no_store_path_to_save" => "No store path to save printers",
        "msg_no_such_uncleared_movement" => "No such uncleared movement",
        "msg_not_a_picker_row" => "Not a picker row",
        "msg_not_a_unit_row" => "Not a unit row",
        "msg_not_allowed" => "Not allowed",
        "msg_not_allowed_for_your_role" => "Not allowed for your role",
        "msg_not_allowed_to_change_whatsapp" => "Not allowed to change WhatsApp consent",
        "msg_not_allowed_to_send_whatsapp" => "Not allowed to send WhatsApp bills",
        "msg_not_base64" => "Not base64",
        "msg_nothing_called_in_stock" => "Nothing called \"{item}\" in stock",
        "msg_nothing_to_attach" => "Nothing to attach",
        "msg_os_document_needs_a_system" => "OS document needs a system print queue — this is a direct device. Pick ESC/POS, or use a named queue.",
        "msg_only_owner_can_add_branches" => "Only Owner can add branches",
        "msg_only_owner_can_change_in" => "Only Owner can change in-app brand",
        "msg_only_owner_can_export_a" => "Only Owner can export a branch day",
        "msg_only_owner_can_import_a" => "Only Owner can import a branch day",
        "msg_only_owner_can_see_the" => "Only Owner can see the roll-up",
        "msg_only_owner_can_switch_branch" => "Only Owner can switch branch",
        "msg_opening_csv_picker" => "Opening CSV picker…",
        "msg_opening_cash_cannot_be_negative" => "Opening cash cannot be negative",
        "msg_opening_cloud_shop" => "Opening cloud shop…",
        "msg_opening_credit_for" => "Opening credit for {party}",
        "msg_opening_file_picker" => "Opening file picker…",
        "msg_opening_icon_picker" => "Opening icon picker…",
        "msg_opening_image_picker" => "Opening image picker…",
        "msg_opening_logo_picker" => "Opening logo picker…",
        "msg_opening_photo_picker" => "Opening photo picker…",
        "msg_png" => "PNG: {e}",
        "msg_pair_this_extra_till_to" => "Pair this extra till to the shop device first",
        "msg_payment_qr_cleared" => "Payment QR cleared",
        "msg_no_file_chooser_on_this_computer" => "No file chooser on this computer. Install zenity, or use Food photos.",
        "msg_photo_selected" => "Photo selected: {file}",
        "msg_pick_a_category_first" => "Pick a category first",
        "msg_pick_a_party_first_parties" => "Pick a party first (Parties tab)",
        "msg_pick_a_staff_member_to" => "Pick a staff member to copy — not the Owner",
        "msg_pick_who_to_edit_first" => "Pick who to edit first — then Remove selected",
        "msg_picker_cancelled" => "Picker cancelled",
        "msg_preset" => "Preset: {label}",
        "msg_qr" => "QR: {e}",
        "msg_quantity_must_be_a_whole" => "Quantity must be a whole number",
        "msg_quantity_must_be_more_than" => "Quantity must be more than zero",
        "msg_read_image" => "Read image: {e}",
        "msg_receipt_copied_file_not_saved" => "Receipt copied · file not saved ({e})",
        "msg_reorder_level_must_be_a" => "Reorder level must be a whole number",
        "msg_restored_from_the_books_before" => "Restored from {backup} — the books before it are saved as {saved}",
        "msg_restoring_backup" => "Restoring backup…",
        "msg_restoring_from_cloud" => "Restoring from cloud…",
        "msg_roll_up_ready" => "Roll-up ready",
        "msg_select_an_entry_first" => "Select an entry first",
        "msg_server_database_missing" => "Server database missing",
        "msg_server_not_found" => "Server not found",
        "msg_set_a_upi_id_vpa" => "Set a UPI ID (VPA) in Settings → Bill format",
        "msg_set_amount_must_be_a" => "Set amount must be a number",
        "msg_set_up_owner_first_then" => "Set up Owner first, then add staff in Team",
        "msg_sign_in_required" => "Sign in required",
        "msg_sign_in_to_cloud_to" => "Sign in to cloud to delete the backup",
        "msg_sign_in_to_cloud_to_2" => "Sign in to cloud to restore",
        "msg_stamp_cleared" => "Stamp cleared",
        "msg_starting_with_this_computer_is" => "Starting with this computer is not available here",
        "msg_station_not_found" => "Station not found",
        "msg_storage_error" => "Storage error: {e}",
        "msg_that_booking_is_no_longer" => "That booking is no longer open",
        "msg_this_bill_has_no_customer" => "This bill has no customer — pick a party with phone and consent",
        "msg_this_install_already_has_a" => "This install already has a shop server — use Settings → Backup → Restore backup.",
        "msg_type_a_new_pin_a" => "Type a new PIN, a new password, or both",
        "msg_type_an_area_name_e" => "Type an area name (e.g. AC)",
        "msg_type_like_buy_2_thali" => "Type like: Buy 2 Thali get 1 Chaas",
        "msg_type_the_branch_name_to" => "Type the branch name to switch to",
        "msg_type_the_uncleared_from_the" => "Type the uncleared # from the list",
        "msg_usb_printer_not_found_plug" => "USB printer {vid}:{pid} not found — plug it in (OTG/host) or use host:9100",
        "msg_usb_printer_not_found_plug_2" => "USB printer {vid}:{pid} not found — plug it in or use host:9100",
        "msg_usb_printing_is_not_supported" => "USB printing is not supported on this system",
        "msg_usb_write_failed_for_usb" => "USB write failed for usb:{key} — plug in with OTG and grant USB permission",
        "msg_usb_has_no_cups_queue" => "USB {vid}:{pid} has no CUPS queue — add the printer in System Settings → Printers, or use host:9100",
        "msg_unknown_booking_status" => "Unknown booking status",
        "msg_unknown_picker_row" => "Unknown picker row",
        "msg_unlock_as_owner_to_change" => "Unlock as Owner to change brand",
        "msg_windows_does_not_know_the" => "Windows does not know the printer \"{name}\"",
        "msg_write_webp" => "Write WebP: {e}",
        "msg_you_cannot_change_your_own" => "You cannot change your own screens or rights — ask the Owner",
        "msg_a_slip_could_not_be" => "a slip could not be drawn or sent (internal error) — print it again",
        "msg_bad_bluetooth_address" => "bad Bluetooth address {mac}",
        "msg_bad_usb_id" => "bad USB id",
        "msg_bad_usb_id_use_usb" => "bad USB id {raw} — use usb:VID:PID",
        "msg_cannot_open_bluetooth_socket_is" => "cannot open Bluetooth socket — is BlueZ installed and Bluetooth on?",
        "msg_cannot_open_usb_printer_windows" => "cannot open USB printer {vid}:{pid} (Windows error {code})",
        "msg_cannot_open_for_windows_error" => "cannot open {port} for {what} (Windows error {code}) — is it switched on and in reach?",
        "msg_cannot_open" => "cannot open {port}: {e}",
        "msg_cannot_reach_bluetooth_printer_pair" => "cannot reach Bluetooth printer {mac} ({err}) — pair it in system settings first",
        "msg_content_targets_exist_on_android" => "content:// targets exist on Android only",
        "msg_content_write_failed" => "content:// write failed",
        "msg_full_patch_missing_books" => "full patch missing books",
        "msg_held_job_could_not_be" => "held job {job} could not be deleted (Windows error {code}); read: {read}",
        "msg_last_session_mode_must_be" => "last session mode must be server or client",
        "msg_lp_did_not_start" => "lp did not start ({e})",
        "msg_lpstat_did_not_start" => "lpstat did not start ({e})",
        "msg_missing_sec_websocket_key" => "missing Sec-WebSocket-Key",
        "msg_no_bluetooth_com_port_for" => "no Bluetooth COM port for {mac} — pair the printer and enable a serial port",
        "msg_no_bluetooth_serial_device_for" => "no Bluetooth serial device for {mac} — pair the printer in System Settings",
        "msg_no_printing_system_cups_add" => "no printing system (CUPS) — add the kitchen printer as host:9100 in Settings → Printers",
        "msg_pick_a_real_printer" => "pick a real printer",
        "msg_pick_the_kitchen_printer_by" => "pick the kitchen printer by name, or use a network address (host:9100) in Settings → Printers",
        "msg_print_worker_failed_to_start" => "print worker failed to start ({e})",
        "msg_print_worker_stopped_restart_the" => "print worker stopped — restart the app, then try again",
        "msg_printing_is_not_supported_on" => "printing is not supported on this system",
        "msg_the_driver_of_did_not" => "the driver of \"{name}\" did not give its settings",
        "msg_the_driver_of_did_not_2" => "the driver of \"{name}\" did not open",
        "msg_the_driver_of_does_not" => "the driver of \"{name}\" does not say which paper it is set to",
        "msg_the_driver_of_does_not_2" => "the driver of {queue} does not say which paper it is set to",
        "msg_the_driver_of_lists_no" => "the driver of {queue} lists no paper sizes",
        "msg_the_job_could_not_be" => "the job could not be held (Windows error {code})",
        "msg_the_job_s_size_could" => "the job's size could not be read (Windows error {code})",
        "msg_the_paper_is_chosen_in" => "the paper is chosen in the system print dialog",
        "msg_the_paper_sizes_of_could" => "the paper sizes of {queue} could not be read ({e})",
        "msg_the_slip_could_not_be" => "the slip could not be drawn",
        "msg_the_spooled_job_could_not" => "the spooled job could not be read (Windows error {code}); size {size}",
        "msg_thermal_bytes_need_network_bluetooth" => "thermal bytes need Network, Bluetooth, USB, or a named queue — Android print is for OS document",
        "msg_this_computer_has_no_default" => "this computer has no default printer",
        "msg_this_computer_has_no_printing" => "this computer has no printing system (CUPS) — the slip was opened instead",
        "msg_ws_closed" => "ws closed",
        "msg_ws_handshake_closed" => "ws handshake closed",
        "msg_ws_handshake_too_large" => "ws handshake too large",
        "msg_ws_send_failed" => "ws send failed",
        "msg_ws_silent" => "ws silent",
        "msg_ws_upgrade_refused" => "ws upgrade refused: {why}",
        "msg_is_not_a_printer_address" => "{addr} is not a printer address",
        "msg_for_kitchen_tickets_prefer_a" => "{detail} — for kitchen tickets prefer a network address (host:9100) in Settings → Printers",
        "msg_usb_needs_a_cups_raw" => "{line} — USB {vid}:{pid} needs a CUPS raw queue or use host:9100",
        "msg_set_your_price_then_add" => "{name} — set your price, then Add item",
        "msg_did_not_take_the_whole" => "{what} did not take the whole ticket",
        // L6 wave 2 (2026-12-19), the books code: store, store_ops, catalogue, net, templates, units, money.
        "msg_empty_file" => "Empty file",
        "msg_unknown_guest_list" => "Unknown guest list '{other}'",
        "msg_party_not_found" => "Party not found",
        "msg_csv_must_be_utf_8" => "CSV must be UTF-8 text",
        "msg_unknown_bank_movement" => "Unknown bank movement",
        "msg_branch_not_found" => "Branch not found",
        "msg_only_owner_or_admin_can" => "Only Owner or Admin can clear history",
        "msg_that_item_is_no_longer" => "That item is no longer in Items",
        "msg_currency_scale_overflow" => "Currency scale overflow",
        "msg_amount_overflow" => "Amount overflow",
        "msg_money_overflow" => "Money overflow",
        "msg_bad_modifier_price_for" => "Bad modifier price for '{name}'",
        "msg_modifier_price_cannot_be_negative" => "Modifier price cannot be negative",
        "msg_option_group_needs_a_name" => "Option group needs a name (e.g. Size*: Small=199 or Toppings+3: …)",
        "msg_bad_max_after_in_use" => "Bad max after + in '{raw}' — use Toppings+3:",
        "msg_add_on_max_is_at" => "Add-on max is at most 20",
        "msg_bad_schedule_price_in" => "Bad schedule price in '{part}'",
        "msg_schedule_price_cannot_be_negative" => "Schedule price cannot be negative",
        "msg_schedule_window_needs_a_time" => "Schedule window needs a time range",
        "msg_schedule_needs_hh_mm_hh" => "Schedule needs HH:MM-HH:MM in '{part}'",
        "msg_time_range_needs_hh_mm" => "Time range needs HH:MM-HH:MM, got '{s}'",
        "msg_bad_time_want_hh_mm" => "Bad time '{s}' (want HH:MM)",
        "msg_bad_day" => "Bad day '{a}'",
        "msg_not_a_branch_snapshot" => "Not a branch snapshot: {e}",
        "msg_not_a_plain_http_s" => "not a plain http(s) address",
        "msg_a_development_build_talks_only" => "a development build talks only to this machine or the LAN, not {host}",
        "msg_a_release_build_talks_to" => "a release build talks to production over https only",
        "msg_a_release_build_never_talks" => "a release build never talks to a local or LAN address ({host})",
        "msg_type_a_range_like_d1" => "Type a range like D1-D20",
        "msg_quantity_required" => "Quantity required",
        "msg_quantity_must_be_a_number" => "Quantity must be a number",
        "msg_amount_required" => "Amount required",
        "msg_invalid_amount" => "Invalid amount",
        "msg_too_many_decimal_places" => "Too many decimal places",
        "msg_invalid_percent" => "Invalid percent",
        "msg_percent_must_be_between_0" => "Percent must be between 0 and 100",
        "msg_windows_did_not_allow_it" => "Windows did not allow it (the admin prompt was declined)",
        "msg_the_firewall_rule_was_not" => "The firewall rule was not added — ask whoever runs this PC's admin account",
        "msg_no_admin_prompt_on_this" => "No admin prompt on this computer (pkexec: {e}) — open TCP {DEFAULT_PORT} and UDP {DISCOVERY_PORT} in its firewall",
        "msg_the_firewall_still_blocks_tcp" => "The firewall still blocks TCP {DEFAULT_PORT} — open it in the firewall settings",
        "msg_could_not_free_port_for" => "Could not free port {DEFAULT_PORT} for this shop — restart the app",
        "msg_shop_lan_is_starting_tap" => "Shop LAN is starting — tap Allow extra tills again",
        "msg_port_is_busy_close_the" => "Port {DEFAULT_PORT} is busy — close the other shop app on this computer, then Allow extra tills again ({e})",
        "msg_every_sent_dish_is_skipped" => "Every sent dish is skipped — tap In print on the ones to reprint",
        "msg_missing_kot_id_send_a" => "Missing KOT id — send a KOT first, then print again",
        "msg_kot_has_no_dishes_to" => "KOT {kot_no} has no dishes to print",
        "msg_not_allowed_to_reprint_kitchen" => "Not allowed to reprint kitchen: {name}",
        "msg_no_cancelled_dishes_on_this" => "No cancelled dishes on this order",
        "msg_not_allowed_to_print_kitchen" => "Not allowed to print kitchen: {name}",
        "msg_connection_closed_before_the_request" => "connection closed before the request was complete",
        "msg_customer_not_found_pick_an" => "Customer not found — pick an existing party",
        "msg_customer_required" => "Customer required",
        "msg_bad_pay_method" => "bad pay method",
        "msg_table_not_found_2" => "table not found",
        "msg_needs_a_customer" => "{what} needs a customer",
        "msg_multi_tender_sale_must_use" => "Multi-tender sale must use pay method split",
        "msg_amount_does_not_fit_in" => "Amount {value} does not fit in a 64-bit integer (overflow)",
        "msg_expected_a_whole_number_got" => "Expected a whole number, got {value}",
        "msg_could_not_build_bill_image" => "could not build bill image",
        "msg_these_books_were_written_by" => "These books were written by a newer Khaynjo (schema {from}). Install that version to open them — this build only opens schema {SCHEMA_VERSION} and older. Your files were not changed.",
        "msg_could_not_check_the_books" => "Could not check the books: {e}",
        "msg_these_books_are_damaged_restore" => "These books are damaged ({check}). Restore a backup from Settings → Backup (or copy a good .sqlite3 into the backups folder). The file was not upgraded.",
        "msg_owner_pin_is_already_set" => "Owner PIN is already set",
        "msg_pin_must_be_4_12" => "PIN must be 4–12 digits",
        "msg_owner_account_missing" => "Owner account missing",
        "msg_no_pin_reset_is_pending" => "No PIN reset is pending",
        "msg_choose_a_pin_other_than" => "Choose a PIN other than 0000",
        "msg_pairing_code_missing" => "pairing code missing",
        "msg_server_address_required" => "Server address required",
        "msg_server_id_missing" => "server id missing",
        "msg_opening_credit_is_only_during" => "Opening credit is only during setup",
        "msg_only_the_owner_can_seed" => "Only the Owner can seed opening credit",
        "msg_opening_balance_must_be_0" => "Opening balance must be > 0",
        "msg_table_name_required" => "Table name required",
        "msg_a_table_named_already_exists" => "A table named {name} already exists",
        "msg_this_table_has_an_open" => "This table has an open order — bill it, move it or free it first",
        "msg_product_not_found" => "Product not found",
        "msg_no_printer_for_that_place" => "No printer for that place — assign one on the shop device",
        "msg_kitchen_no_station_does_not" => "Kitchen (no station) does not print",
        "msg_enter_at_least_one_payment" => "Enter at least one payment amount",
        "msg_do_not_nest_mixed_pay" => "Do not nest mixed pay",
        "msg_use_cash_upi_card_and" => "Use Cash, UPI, Card, and/or Credit",
        "msg_each_tender_can_appear_only" => "Each tender can appear only once",
        "msg_pick_a_customer_for_the" => "Pick a customer for the Credit part",
        "msg_payment_parts_must_equal_bill" => "Payment parts ({sum}) must equal bill ({charged})",
        "msg_a_0_bill_needs_one" => "A ₹0 bill needs one payment way at ₹0",
        "msg_each_payment_amount_must_be" => "Each payment amount must be > 0",
        "msg_expense_must_be_0" => "Expense must be > 0",
        "msg_not_allowed_to_log_expenses" => "Not allowed to log expenses",
        "msg_say_how_the_expense_was" => "Say how the expense was paid",
        "msg_payment_parts_must_equal_the" => "Payment parts ({sum}) must equal the expense ({amount_paise})",
        "msg_each_part_must_be_0" => "Each part must be > 0, paid by cash, bank, UPI/rail, or card",
        "msg_amount_must_be_0" => "Amount must be > 0",
        "msg_not_allowed_to_post_bank" => "Not allowed to post bank movements",
        "msg_bank_movement_not_found" => "Bank movement not found",
        "msg_unknown_language" => "Unknown language",
        "msg_unknown_country_code" => "Unknown country code \"{code}\"",
        "msg_tax_rate_name_required" => "Tax rate name required",
        "msg_tax_rate_must_be_between" => "Tax rate must be between 0% and 100%",
        "msg_tax_rate_not_found" => "Tax rate not found",
        "msg_no_tax_rate_named_type" => "No tax rate named \"{typed}\" — type a name or a percent",
        "msg_tax_must_be_between_0" => "Tax % must be between 0 and 100",
        "msg_only_the_owner_can_change" => "Only the Owner can change extra tills",
        "msg_only_the_owner_can_change_2" => "Only the Owner can change zero-value sales",
        "msg_period_must_be_1_90" => "Period must be 1–90 days",
        "msg_show_between_1_and_100" => "Show between 1 and 100 items",
        "msg_use_jpg_jpeg_png_or" => "Use jpg, jpeg, png, or webp (stored as WebP)",
        "msg_business_name_required" => "Business name required",
        "msg_active_branch_missing" => "Active branch missing",
        "msg_branch_name_required" => "Branch name required",
        "msg_branch_name_already_used" => "Branch name already used",
        "msg_category_not_found" => "Category not found",
        "msg_category_name_required" => "Category name required",
        "msg_station_name_required" => "Station name required",
        "msg_a_kitchen_station_named_already" => "A kitchen station named {name} already exists",
        "msg_station_required" => "Station required",
        "msg_stock_change_must_not_be" => "Stock change must not be zero",
        "msg_not_enough_stock_for_on" => "Not enough stock for {item}: {on_hand} on hand",
        "msg_purchase_needs_at_least_one" => "Purchase needs at least one item",
        "msg_on_account_purchase_needs_a" => "On-account purchase needs a supplier party",
        "msg_supplier_party_not_found" => "Supplier party not found",
        "msg_purchase_quantity_must_be_0" => "Purchase quantity must be > 0",
        "msg_unit_cost_cannot_be_negative" => "Unit cost cannot be negative",
        "msg_product_not_found_2" => "Product not found: {product_id}",
        "msg_type_delete_cloud_to_wipe" => "Type DELETE CLOUD to wipe the cloud backup too",
        "msg_snapshot_has_no_branch_id" => "Snapshot has no branch id",
        "msg_that_snapshot_is_from_this" => "That snapshot is from this device's own branch",
        "msg_type_the_variants_e_g" => "Type the variants, e.g. Half=120, Full=200",
        "msg_note_text_required" => "Note text required",
        "msg_use_jpg_jpeg_png_or_2" => "Use jpg, jpeg, png, or webp",
        "msg_use_pdf_or_txt" => "Use pdf or txt",
        "msg_unknown_attachment_entity" => "Unknown attachment entity",
        "msg_no_file_on_this_attachment" => "No file on this attachment",
        "msg_credit_limit_exceeded_outstanding_limit" => "Credit limit exceeded: outstanding {owed} / limit {limit} (paise)",
        "msg_not_enough_stock_for_on_2" => "Not enough stock for {item}: {on_hand} on hand, {qty} on the bill",
        "msg_voucher_balance_changed_clear_redeem" => "Voucher balance changed — clear redeem and try again",
        "msg_split_parts_must_equal_bill" => "Split parts ({sum}) must equal bill ({total_paise})",
        "msg_amend_reason_required" => "Amend reason required",
        "msg_only_completed_sales_can_be" => "Only completed sales can be amended",
        "msg_sale_not_found_or_not" => "Sale not found or not amendable",
        "msg_not_allowed_to_void" => "Not allowed to void",
        "msg_void_reason_required" => "Void reason required",
        "msg_sale_not_found_or_already" => "Sale not found or already voided",
        "msg_not_allowed_to_undo" => "Not allowed to undo",
        "msg_sale_already_voided" => "Sale already voided",
        "msg_too_late_to_undo_void" => "Too late to undo — void the sale from Day book instead",
        "msg_only_the_seller_can_undo" => "Only the seller can undo this sale",
        "msg_not_allowed_to_refund" => "Not allowed to refund",
        "msg_refund_reason_required" => "Refund reason required",
        "msg_sale_not_found_or_not_2" => "Sale not found or not refundable",
        "msg_only_the_owner_can_forget" => "Only the Owner can forget a paired device",
        "msg_only_the_owner_can_change_3" => "Only the Owner can change the pairing code",
        "msg_the_two_pins_do_not" => "The two PINs do not match",
        "msg_emergency_pin_must_be_4" => "Emergency PIN must be 4–12 digits",
        "msg_choose_a_pin_that_is" => "Choose a PIN that is not anyone's unlock PIN (including yours)",
        "msg_choose_a_pin_that_is_2" => "Choose a PIN that is not anyone's login password",
        "msg_emergency_server_login_needs_a" => "Emergency server login needs a username or email",
        "msg_the_two_passwords_do_not" => "The two passwords do not match",
        "msg_emergency_server_password_must_be" => "Emergency server password must be at least 6 characters",
        "msg_choose_a_password_that_is" => "Choose a password that is not anyone's login password",
        "msg_choose_a_password_that_is_2" => "Choose a password that is not anyone's unlock PIN",
        "msg_choose_a_username_that_is" => "Choose a username that is not anyone's staff login",
        "msg_choose_a_username_that_is_2" => "Choose a username that is not your normal cloud email",
        "msg_pick_staff_not_owner_for" => "Pick Staff, not Owner, for this unlock path",
        "msg_owner_admin_or_manager_pin" => "Owner, Admin, or Manager PIN required to approve this",
        "msg_that_pin_is_not_an" => "That PIN is not an Owner, Admin, or Manager PIN",
        "msg_could_not_allocate_a_free" => "Could not allocate a free username",
        "msg_staff_name_required" => "Staff name required",
        "msg_username_required" => "Username required",
        "msg_username_is_already_used_pick" => "Username \"{login_id}\" is already used — pick another",
        "msg_not_allowed_to_manage_team" => "Not allowed to manage team",
        "msg_cannot_create_or_assign_owner" => "Cannot create or assign Owner this way",
        "msg_cannot_give_a_job_above" => "Cannot give a job above your own",
        "msg_cannot_grant_screens_you_do" => "Cannot grant screens you do not have",
        "msg_cannot_grant_rights_you_do" => "Cannot grant rights you do not have",
        "msg_cannot_change_owner_this_way" => "Cannot change Owner this way",
        "msg_only_the_owner_can_change_4" => "Only the Owner can change someone above your job",
        "msg_staff_not_found" => "Staff not found",
        "msg_cannot_change_owner_permissions_this" => "Cannot change Owner permissions this way",
        "msg_staff_not_found_or_is" => "Staff not found or is Owner",
        "msg_cannot_change_owner_login_this" => "Cannot change Owner login this way",
        "msg_password_must_be_at_least" => "Password must be at least 4 characters",
        "msg_only_the_user_can_change" => "Only the user can change their own password",
        "msg_only_you_can_change_your" => "Only you can change your own PIN",
        "msg_only_they_can_change_their" => "Only they can change their own PIN",
        "msg_cannot_deactivate_yourself" => "Cannot deactivate yourself",
        "msg_table_is_already_in_use" => "Table is already in use",
        "msg_table_is_not_running" => "Table is not running",
        "msg_this_table_has_an_open_2" => "This table has an open bill — record the payment first, then it releases",
        "msg_not_allowed_for_kitchen" => "Not allowed for kitchen",
        "msg_ticket_already_finished" => "Ticket already finished",
        "msg_only_a_finished_ticket_can" => "Only a finished ticket can be recalled",
        "msg_that_ticket_is_too_old" => "That ticket is too old to recall",
        "msg_cannot_recall_this_ticket" => "Cannot recall this ticket",
        "msg_scheme_name_required" => "Scheme name required",
        "msg_party_name_required" => "Party name required",
        "msg_has_a_debtor_advance_balance" => "{name} has a debtor/advance balance — settle or write it off before deleting",
        "msg_has_a_creditor_ap_balance" => "{name} has a creditor (AP) balance — pay or write it off before deleting",
        "msg_not_allowed_to_collect_credit" => "Not allowed to collect credit",
        "msg_use_cash_upi_rail_or" => "Use Cash, UPI/rail, or Card",
        "msg_only_owner_manager_can_write" => "Only Owner/Manager can write off credit",
        "msg_nothing_to_write_off_balance" => "Nothing to write off — balance is already clear",
        "msg_write_off_needs_a_reason" => "Write-off needs a reason",
        "msg_nothing_payable_for_this_party" => "Nothing payable for this party",
        "msg_only_owner_manager_can_write_2" => "Only Owner/Manager can write off payables",
        "msg_nothing_to_write_off" => "Nothing to write off",
        "msg_only_the_owner_can_change_5" => "Only the Owner can change which units appear in pickers",
        "msg_unknown_unit" => "Unknown unit '{code}'",
        "msg_unit_code_and_name_required" => "Unit code and name required",
        "msg_is_a_currency_not_a" => "'{code}' is a currency, not a unit of measure — money is never converted like weight or length",
        "msg_need_two_different_unit_codes" => "Need two different unit codes",
        "msg_conversion_factor_must_be_0" => "Conversion factor must be > 0",
        "msg_unit_does_not_exist_add" => "Unit '{code}' does not exist — add the unit first",
        "msg_is_a_standard_unit_its" => "'{from_code}' is a standard unit — its conversions are fixed and automatic. Define the other unit instead (e.g. 1 bag = 25 kg)",
        "msg_cannot_link_to_different_kinds" => "Cannot link {from_code} ({a}) to {to_code} ({b}) — different kinds of measure",
        "msg_that_would_make_a_loop" => "That would make a loop — '{to_code}' already leads back to '{from_code}'",
        "msg_cannot_convert_to_different_kinds" => "Cannot convert {from_code} ({from_family}) to {to_code} ({to_family}) — different kinds of measure",
        "msg_converted_quantity_is_too_large" => "Converted quantity is too large",
        "msg_could_not_write_the_backup" => "Could not write the backup to {path}: {e}",
        "msg_could_not_copy_the_backup" => "Could not copy the backup to {path}: {e}",
        "msg_no_backup_at" => "No backup at {path}",
        "msg_could_not_restore_the_books" => "Could not restore — the books were busy; try again",
        "msg_not_enough_stock_for_on_3" => "Not enough stock for {name}: {on_hand} on hand, amend needs {qty}",
        "msg_is_damaged_pick_another_backup" => "{file} is damaged ({check}) — pick another backup",
        "msg_is_another_app_s_backup" => "{file} is another app's backup, not these books",
        "msg_was_made_by_a_newer" => "{file} was made by a newer Khaynjo (schema {n}); this build opens up to schema {SCHEMA_VERSION}",
        "msg_bad_counter_draft" => "Bad counter draft: {e}",
        "msg_no_open_counter_draft_with" => "No open counter draft with that id",
        "msg_nothing_to_park_add_items" => "Nothing to park — add items to the cart",
        "msg_that_counter_draft_is_no" => "That counter draft is no longer open",
        "msg_waitlist_entry_not_found_or" => "Waitlist entry not found or already seated",
        "msg_waitlist_entry_not_found" => "Waitlist entry not found",
        "msg_only_unsent_lines_can_change" => "Only unsent lines can change kitchen",
        "msg_no_open_order_on_that" => "No open order on that table",
        "msg_no_open_bill" => "No open bill",
        "msg_need_at_least_as_many" => "Need at least as many items as guests to split evenly",
        "msg_assign_seat_numbers_on_at" => "Assign seat numbers on at least two groups of items first",
        "msg_no_items_in_that_category" => "No items in that category",
        "msg_price_cannot_be_negative" => "Price cannot be negative",
        "msg_give_a_percent_or_a" => "Give a percent or a set amount",
        "msg_top_up_must_be_positive" => "Top-up must be positive",
        "msg_spend_must_be_positive" => "Spend must be positive",
        "msg_wallet_has_only" => "Wallet has only {amount}",
        "msg_voucher_code_required" => "Voucher code required",
        "msg_voucher_amount_must_be_positive" => "Voucher amount must be positive",
        "msg_voucher_not_found" => "Voucher not found",
        "msg_wrong_pin" => "Wrong PIN",
        "msg_is_already_clocked_in" => "{name} is already clocked in",
        "msg_is_not_clocked_in" => "{name} is not clocked in",
        "msg_add_at_least_one_line" => "Add at least one line",
        "msg_purchase_order_not_found" => "Purchase order not found",
        "msg_po_already_received_or_cancelled" => "PO already received or cancelled",
        "msg_unknown_product" => "Unknown product {pid}",
        "msg_no_lines_to_transfer" => "No lines to transfer",
        "msg_bad_transfer_file" => "Bad transfer file: {e}",
        "msg_bad_aggregator_file" => "Bad aggregator file: {e}",
        "msg_at_most_dishes_at_a" => "At most {GUEST_ORDER_MAX_ITEMS} dishes at a time",
        "msg_no_owner_on_books" => "No owner on books",
        "msg_that_dish_is_not_on" => "That dish is not on the guest menu — nothing was added",
        "msg_type_a_message_first" => "Type a message first",
        "msg_channel_must_be_sms_or" => "Channel must be sms or whatsapp",
        "msg_is_not_a_quantity" => "\"{value}\" is not a quantity",
        "msg_must_be_more_than_0" => "\"{value}\" must be more than 0",
        "msg_write_as_item_quantity_e" => "Write \"{part}\" as Item=quantity, e.g. Rice=0.2",
        "msg_reorder_level_can_t_be" => "Reorder level can't be negative",
        "msg_missing_kot_id" => "Missing KOT id",
        "msg_unknown_kot" => "Unknown KOT: {id}",
        "msg_use_numbers_like_1_to" => "Use numbers like 1 to 20",
        "msg_add_at_most_200_tables" => "Add at most 200 tables at a time",
        "msg_stock_move_missing_id" => "stock.move missing id",
        "msg_stock_ran_out_while_charging" => "Stock ran out while charging {product_id}",
        "msg_write_thumb" => "Write thumb: {e}",
        "msg_type_the_amount_first" => "Type the amount first",
        "msg_only_one_way_can_be" => "Only one way can be left blank (it takes the rest)",
        "msg_each_way_needs_an_amount" => "Each way needs an amount above zero",
        "msg_the_other_ways_already_cover" => "The other ways already cover the amount — remove the blank one",
        "msg_the_ways_add_up_to" => "The ways add up to {:.2}, not {:.2}",
        // The action named in "{what} on the shop device — this is an extra till" (`assert_server_writer`).
        "msg_setup_photo_damaged" => "A photo in the setup file is damaged. Ask for the file again.",
        "msg_setup_copy_no_tills" => "A setup copy can't have extra tills.",
        "msg_setup_copy_no_cloud" => "A setup copy stays on this device and never goes to the cloud.",
        "msg_setup_open_orders" => "Finish the open orders first: tax rates can't change while orders are open.",
        "msg_xtill_load_setup_file" => "Load a setup file",
        "msg_setup_not_copy" => "Only a setup copy can save its changes as a file.",
        "msg_xtill_save_setup_file" => "Save a setup file",
        "msg_setup_needs_yes" => "Some changes need your separate yes first.",
        "msg_setup_wrong_shop" => "These changes were made for another shop.",
        "msg_setup_is_copy" => "This file is a shop's copy for setup help. Open it as a setup copy on a helper's device.",
        "msg_setup_undone_already" => "This import was already undone.",
        "msg_setup_copy_no_bills" => "This is a setup copy: it can't take bills. Save your changes as a file and send it to the shop.",
        "msg_setup_not_setup" => "This is not a Khaynjo setup file.",
        "msg_setup_unknown_kind" => "This setup file holds something this Khaynjo does not know. Update the app first.",
        "msg_setup_damaged" => "This setup file is damaged or incomplete. Ask for it again.",
        "msg_setup_newer" => "This setup file was made by a newer Khaynjo. Update the app first.",
        "msg_setup_not_fresh" => "This shop already has bills, so it can't load as a new shop.",
        "msg_xtill_undo_setup_import" => "Undo a setup import",
        "msg_setup_nothing_to_apply" => "Nothing to apply",
        "msg_xtill_add_branches" => "Add branches",
        "msg_xtill_add_categories" => "Add categories",
        "msg_xtill_add_customers" => "Add customers",
        "msg_xtill_add_items" => "Add items",
        "msg_xtill_add_kitchen_stations" => "Add kitchen stations",
        "msg_xtill_add_note" => "Add note",
        "msg_xtill_add_staff" => "Add staff",
        "msg_xtill_add_tables" => "Add tables",
        "msg_xtill_add_tax_rates" => "Add tax rates",
        "msg_xtill_add_unit" => "Add unit",
        "msg_xtill_add_unit_conversion" => "Add unit conversion",
        "msg_xtill_adjust_stock" => "Adjust stock",
        "msg_xtill_allergens" => "Allergens",
        "msg_xtill_amend_sales" => "Amend sales",
        "msg_xtill_apply_start_template" => "Apply start template",
        "msg_xtill_area_picker" => "Area picker",
        "msg_xtill_ask_for_the_bill" => "Ask for the bill",
        "msg_xtill_assign_seat" => "Assign seat",
        "msg_xtill_assign_waiter" => "Assign waiter",
        "msg_xtill_attach_file" => "Attach file",
        "msg_xtill_attach_photo" => "Attach photo",
        "msg_xtill_book_tables" => "Book tables",
        "msg_xtill_bulk_price" => "Bulk price",
        "msg_xtill_crm_campaign" => "CRM campaign",
        "msg_xtill_cancel_an_item" => "Cancel an item",
        "msg_xtill_cancel_items" => "Cancel items",
        "msg_xtill_cancel_waitlist" => "Cancel waitlist",
        "msg_xtill_change_kot_auto_print" => "Change KOT auto-print",
        "msg_xtill_change_tax_invoice_on_till" => "Change Tax invoice on till",
        "msg_xtill_change_a_bill" => "Change a bill",
        "msg_xtill_change_bookings" => "Change bookings",
        "msg_xtill_change_business_day" => "Change business day",
        "msg_xtill_change_category_photo" => "Change category photo",
        "msg_xtill_change_date_and_time_appearance" => "Change date and time appearance",
        "msg_xtill_change_extra_tills" => "Change extra tills",
        "msg_xtill_change_history_retention" => "Change history retention",
        "msg_xtill_change_item_tax" => "Change item tax",
        "msg_xtill_change_items" => "Change items",
        "msg_xtill_change_payment_methods" => "Change payment methods",
        "msg_xtill_change_recipes" => "Change recipes",
        "msg_xtill_change_reorder_levels" => "Change reorder levels",
        "msg_xtill_change_schemes" => "Change schemes",
        "msg_xtill_change_staff_logins" => "Change staff logins",
        "msg_xtill_change_staff_permissions" => "Change staff permissions",
        "msg_xtill_change_tables" => "Change tables",
        "msg_xtill_change_tax_labels_on_till" => "Change tax labels on till",
        "msg_xtill_change_tax_pricing" => "Change tax pricing",
        "msg_xtill_change_tax_settings" => "Change tax settings",
        "msg_xtill_change_the_kot_content_width" => "Change the KOT content width",
        "msg_xtill_change_the_kot_format" => "Change the KOT format",
        "msg_xtill_change_the_bill_content_width" => "Change the bill content width",
        "msg_xtill_change_the_bill_format" => "Change the bill format",
        "msg_xtill_change_the_bill_print_size" => "Change the bill print size",
        "msg_xtill_change_the_country_pack" => "Change the country pack",
        "msg_xtill_change_the_service_charge" => "Change the service charge",
        "msg_xtill_change_the_table_s_order" => "Change the table's order",
        "msg_xtill_change_today_strip" => "Change today strip",
        "msg_xtill_change_unit_pickers" => "Change unit pickers",
        "msg_xtill_change_your_pin" => "Change your PIN",
        "msg_xtill_change_your_password" => "Change your password",
        "msg_xtill_clear_a_table" => "Clear a table",
        "msg_xtill_clear_emergency_server_login" => "Clear emergency server login",
        "msg_xtill_clear_emergency_unlock_pin" => "Clear emergency unlock PIN",
        "msg_xtill_clear_history" => "Clear history",
        "msg_xtill_clear_old_history" => "Clear old history",
        "msg_xtill_clock_in" => "Clock in",
        "msg_xtill_clock_out" => "Clock out",
        "msg_xtill_close_stock_count" => "Close stock count",
        "msg_xtill_close_the_shift" => "Close the shift",
        "msg_xtill_copy_staff_setup" => "Copy staff setup",
        "msg_xtill_delete_attachment" => "Delete attachment",
        "msg_xtill_delete_party" => "Delete party",
        "msg_xtill_delete_tables" => "Delete tables",
        "msg_xtill_discard_counter_draft" => "Discard counter draft",
        "msg_xtill_finalize_counter_draft" => "Finalize counter draft",
        "msg_xtill_floor_layout" => "Floor layout",
        "msg_xtill_free_the_table" => "Free the table",
        "msg_xtill_frequent_items_settings" => "Frequent items settings",
        "msg_xtill_hold_course" => "Hold course",
        "msg_xtill_import_a_branch_day" => "Import a branch day",
        "msg_xtill_import_aggregator_orders" => "Import aggregator orders",
        "msg_xtill_import_from_csv" => "Import from CSV",
        "msg_xtill_import_transfer" => "Import transfer",
        "msg_xtill_issue_voucher" => "Issue voucher",
        "msg_xtill_log_expenses" => "Log expenses",
        "msg_xtill_loyalty" => "Loyalty",
        "msg_xtill_mark_items_sold_out" => "Mark items sold out",
        "msg_xtill_move_a_kitchen_ticket" => "Move a kitchen ticket",
        "msg_xtill_move_a_table" => "Move a table",
        "msg_xtill_move_items" => "Move items",
        "msg_xtill_move_pending_lines" => "Move pending lines",
        "msg_xtill_park_counter_draft" => "Park counter draft",
        "msg_xtill_post_bank_cashbook_movement" => "Post bank / cashbook movement",
        "msg_xtill_print_a_test_page" => "Print a test page",
        "msg_xtill_print_the_bill" => "Print the bill",
        "msg_xtill_purchase_batch" => "Purchase batch",
        "msg_xtill_purchase_order" => "Purchase order",
        "msg_xtill_qr_table_order" => "QR table order",
        "msg_xtill_recall_a_kitchen_ticket" => "Recall a kitchen ticket",
        "msg_xtill_receive_po" => "Receive PO",
        "msg_xtill_reconcile_bank_movements" => "Reconcile bank movements",
        "msg_xtill_record_credit_settle_advance" => "Record credit settle / advance",
        "msg_xtill_record_purchases" => "Record purchases",
        "msg_xtill_record_the_day_close" => "Record the day close",
        "msg_xtill_redeem_loyalty" => "Redeem loyalty",
        "msg_xtill_redeem_voucher" => "Redeem voucher",
        "msg_xtill_release_a_table" => "Release a table",
        "msg_xtill_remove_items" => "Remove items",
        "msg_xtill_remove_kitchen_stations" => "Remove kitchen stations",
        "msg_xtill_remove_staff" => "Remove staff",
        "msg_xtill_remove_tables" => "Remove tables",
        "msg_xtill_rename_branches" => "Rename branches",
        "msg_xtill_rename_staff" => "Rename staff",
        "msg_xtill_rename_tables" => "Rename tables",
        "msg_xtill_restore_items" => "Restore items",
        "msg_xtill_save_counter_draft" => "Save counter draft",
        "msg_xtill_seat_combo" => "Seat combo",
        "msg_xtill_seat_items_on_a_table" => "Seat items on a table",
        "msg_xtill_seat_the_table" => "Seat the table",
        "msg_xtill_seat_waitlist" => "Seat waitlist",
        "msg_xtill_seed_example_items" => "Seed example items",
        "msg_xtill_send_a_kot" => "Send a KOT",
        "msg_xtill_set_a_first_pin" => "Set a first PIN",
        "msg_xtill_set_course" => "Set course",
        "msg_xtill_set_credit_limit" => "Set credit limit",
        "msg_xtill_set_emergency_server_login" => "Set emergency server login",
        "msg_xtill_set_emergency_unlock_pin" => "Set emergency unlock PIN",
        "msg_xtill_set_kitchen_station" => "Set kitchen station",
        "msg_xtill_set_the_business_id" => "Set the business id",
        "msg_xtill_set_the_opening_cash" => "Set the opening cash",
        "msg_xtill_settle_payable" => "Settle payable",
        "msg_xtill_split_the_bill" => "Split the bill",
        "msg_xtill_station_picker" => "Station picker",
        "msg_xtill_stock_count" => "Stock count",
        "msg_xtill_stock_transfer" => "Stock transfer",
        "msg_xtill_switch_branch" => "Switch branch",
        "msg_xtill_tax_picker" => "Tax picker",
        "msg_xtill_track_stock" => "Track stock",
        "msg_xtill_undo_bill_print" => "Undo bill print",
        "msg_xtill_update_party" => "Update party",
        "msg_xtill_update_party_roles" => "Update party roles",
        "msg_xtill_void_a_sale" => "Void a sale",
        "msg_xtill_waiter_call" => "Waiter call",
        "msg_xtill_waitlist" => "Waitlist",
        "msg_xtill_wallet_spend" => "Wallet spend",
        "msg_xtill_wallet_top_up" => "Wallet top-up",
        "msg_xtill_whatsapp_bill_send" => "WhatsApp bill send",
        "msg_xtill_whatsapp_consent" => "WhatsApp consent",
        "msg_xtill_write_off_credit" => "Write off credit",
        "msg_xtill_write_off_payable" => "Write off payable",
        "msg_xtill_zero_value_sales_setting" => "Zero-value sales setting",
        "msg_no_table_named" => "No table named \"{name}\"",
        "msg_cancelled_no_slip" => "{item} cancelled — on the Kitchen screen; KOT auto-print is off, so no cancel slip",
        "msg_cancelled_slip" => "{item} cancelled — the kitchen gets a cancel slip",
        "msg_charged_again" => "{item} charged again",
        "msg_complimentary" => "{item} is complimentary (NC)",
        "msg_moved_to" => "{item} moved to {table}",
        "msg_print_cancelled_for" => "Print cancelled for {place}",
        "msg_print_again_for" => "Print again for {place}",
        "msg_send_kot_then_print" => "Send the new items to the kitchen first, then Print bill",
        "msg_kot_on_its_way" => "The kitchen ticket is still on its way to the shop device — Print bill once it is there",
        "msg_bill_printed_customer" => "Bill printed — take payment when the customer pays",
        "msg_merged_into" => "Merged into {table}",
        "msg_moved_to_table" => "Moved to {table}",
        "msg_no_modifier_there" => "No modifier there",
        "msg_modifier_removed" => "{label} removed",
        "msg_only_in_stock" => "Only {left} of {item} in stock",
        "msg_charging" => "Charging — one moment",
        "msg_nothing_to_undo" => "Nothing to undo",
        "msg_sale_undone_books" => "Sale undone on the shop's books",
        "msg_undoing" => "Undoing…",
        "msg_undone" => "Undone {id}",
        "msg_sale_undone_cart" => "Sale undone — cart restored",
        "msg_rounded_negative" => "Rounded Total cannot be negative",
        "msg_zero_sales_off" => "Zero-value sales are turned off in Settings",
        "msg_rounded_equals_applied" => "Rounded Total equals Applied Total",
        "msg_totals_line" => "Actual {actual} · Applied {applied} · Rounded {rounded} · round {round}",
        "msg_unit_price_set" => "Unit price set · line {total}",
        "msg_line_applied" => "Line Applied {applied} · Actual {actual} · @ unchanged {unit}",
        "msg_discount_range" => "Discount must be between 0 and 100 %",
        "msg_discount_format" => "Type a discount like 10% or 50",
        "msg_discount_positive" => "Discount must be more than 0",
        "msg_not_on_menu_now" => "{item} is not on the menu right now",
        "msg_sold_out" => "{item} is marked sold out",
        "msg_negative_price" => "{item} has a negative price — fix it in Menu & items",
        "msg_out_of_stock" => "{item} is out of stock",
        "msg_already_sent_cancel" => "Already sent to the kitchen — cancel it from the ticket",
        "msg_unit_price_negative" => "Unit price cannot be negative",
        "msg_modifier_name_required" => "Modifier name required",
        "msg_pick_at_most" => "{group}: pick at most {n}",
        "msg_pick_n" => "{dish}: pick {group}",
        "msg_line_applied_negative" => "Line Applied Total cannot be negative",
        "msg_quantity_positive" => "Quantity must be > 0",
        "msg_total_negative" => "Total cannot be negative",
        "msg_sale_total_negative" => "Sale total cannot be negative",
        // Rights a till asks a manager for.
        "msg_needs_approval" => "{action} needs a manager's approval — enter an Owner or Manager PIN",
        "msg_not_allowed_for" => "{action} is not allowed for {who} — ask the owner or a manager",
        "msg_right_settle" => "Taking payment",
        "msg_right_cancel_sent" => "Cancelling an item the kitchen has",
        "msg_right_complimentary" => "Giving an item free (NC)",
        "msg_right_move_table" => "Moving or merging tables",
        "msg_right_reprint" => "Printing the bill again",
        "msg_right_discount" => "Giving a discount",
        // Tables and kitchen tickets.
        "msg_table_not_found" => "Table not found",
        "msg_kitchen_not_allowed" => "Not allowed to use kitchen: {name}",
        "msg_nothing_new_to_send" => "Nothing new to send — tap items first",
        "msg_no_combo_scheme" => "No fixed combo scheme for that item",
        "msg_combo_item_not_found" => "Combo item not found",
        "msg_cancel_reason" => "Say why it is cancelled (e.g. guest changed mind, out of stock)",
        "msg_already_cancelled" => "Already cancelled",
        "msg_cancel_qty_range" => "Cancel between 1 and the quantity sent",
        "msg_mark_sent_first" => "Mark one or more sent dishes first",
        "msg_item_already_cancelled" => "{item} is already cancelled",
        "msg_marked_same_order" => "Marked dishes must be on the same open order",
        "msg_invalid_line_total" => "Invalid line total",
        "msg_cancelled_not_on_bill" => "A cancelled item is not on the bill",
        "msg_nc_reason" => "Say why it is complimentary (e.g. owner's guest, late food)",
        "msg_pick_items_move" => "Pick the items to move",
        "msg_pick_different_table" => "Pick a different table",
        "msg_move_one_table" => "Move items from one table at a time",
        "msg_pick_items_split" => "Pick the items for the separate bill",
        "msg_table_no_open_bill" => "That table has no open bill",
        "msg_leave_one_item" => "Leave at least one item on this bill",
        "msg_table_no_running" => "That table has no running order",
        "msg_table_running_merge" => "That table is running — use Merge into it to join two tables",
        "msg_merge_into_running" => "That table is free — use Move here, or Merge into it on a running table",
        "msg_table_open_bill_settle" => "This table has an open bill — settle it first",
        "msg_nothing_on_table_bill" => "Nothing on this table's bill",
        "msg_unsent_table" => "{unsent} dish(es) on this table are not with the kitchen yet — send them (or Fire course, or remove them), then Print bill",
        "msg_nothing_on_bill" => "Nothing on this bill",
        "msg_unsent_order" => "{unsent} dish(es) on this order are not with the kitchen yet — send them (or remove them), then Print bill",
        "msg_no_running_order_number" => "No running order to number",
        "msg_amounts_negative" => "Amounts cannot be negative",
        // Day book.
        "msg_not_allowed_opening_cash" => "Not allowed to set opening cash",
        "msg_opening_cash_saved" => "Opening cash {amount} saved",
        "msg_shift_closed_matches" => "Shift closed — drawer matches",
        "msg_shift_closed_short" => "Shift closed — short {amount}",
        "msg_shift_closed_over" => "Shift closed — over {amount}",
        "msg_not_allowed_close_day" => "Not allowed to close the day",
        "msg_day_close_recorded" => "Day close recorded at {time}",
        "msg_owner_business_day" => "Only the Owner can change the business day",
        "msg_item_not_found" => "Item not found",
        "msg_open_report_first" => "Open a report first",
        "msg_csv_copied" => "CSV copied — paste into your spreadsheet",
        // Settings / Menu / Parties rights (L6 wave).
        "msg_not_allowed_add_parties" => "Not allowed to add parties",
        "msg_not_allowed_edit_parties" => "Not allowed to edit parties",
        "msg_not_allowed_delete_parties" => "Not allowed to delete parties",
        "msg_not_allowed_credit_limits" => "Not allowed to set credit limits",
        "msg_not_allowed_settle_payables" => "Not allowed to settle payables",
        "msg_not_allowed_crm" => "Not allowed to run CRM campaigns",
        "msg_not_allowed_manage_items" => "Not allowed to manage items",
        "msg_not_allowed_import_parties" => "Not allowed to import parties",
        "msg_not_allowed_import_menu" => "Not allowed to import menu CSV",
        "msg_not_allowed_import_aggregator" => "Not allowed to import aggregator orders",
        "msg_not_allowed_change_stock" => "Not allowed to change stock",
        "msg_not_allowed_record_purchases" => "Not allowed to record purchases",
        "msg_not_allowed_bill_format" => "Not allowed to change bill format",
        "msg_not_allowed_kot_format" => "Not allowed to change KOT format",
        "msg_not_allowed_datetime_appearance" => "Not allowed to change date and time appearance",
        "msg_not_allowed_manage_schemes" => "Not allowed to manage schemes",
        "msg_not_allowed_manage_tables" => "Not allowed to manage tables",
        "msg_not_allowed_manage_stations" => "Not allowed to manage kitchen stations",
        "msg_not_allowed_manage_waitlist" => "Not allowed to manage the waitlist",
        "msg_not_allowed_reconcile_bank" => "Not allowed to reconcile bank movements",
        "msg_not_allowed_manage_units" => "Not allowed to manage units",
        "msg_not_allowed_kot_autoprint" => "Not allowed to change KOT auto-print",
        "msg_not_allowed_sidebar" => "Not allowed to change the sidebar",
        "msg_not_allowed_bill_print_size" => "Not allowed to change bill print size",
        "msg_not_allowed_content_width" => "Not allowed to change the content width",
        "msg_not_allowed_test_page" => "Not allowed to print a test page",
        "msg_not_allowed_history_clearing" => "Not allowed to change history clearing",
        "msg_not_allowed_save_backup" => "Not allowed to save a backup copy",
        "msg_not_allowed_create_backup" => "Not allowed to create a backup",
        "msg_owner_currency" => "Only the Owner can change currency",
        "msg_owner_cloud_wipe" => "Only the Owner can set cloud wipe policy",
        "msg_owner_country_pack" => "Only the Owner can change the country pack",
        "msg_owner_tax_pricing" => "Only the Owner can change tax pricing",
        "msg_owner_tax_labels" => "Only the Owner can change tax labels on the till",
        "msg_owner_tax_invoice" => "Only the Owner can change Tax invoice on the till",
        "msg_owner_payment_methods" => "Only the Owner can change payment methods",
        "msg_owner_business_id" => "Only the Owner can set the business id",
        "msg_owner_upi" => "Only the Owner can change UPI details",
        "msg_owner_payment_qr" => "Only the Owner can change the payment QR",
        "msg_owner_emergency_unlock_set" => "Only the Owner can set the emergency unlock PIN",
        "msg_owner_emergency_unlock_clear" => "Only the Owner can clear the emergency unlock PIN",
        "msg_owner_emergency_server_set" => "Only the Owner can set the emergency server login",
        "msg_owner_emergency_server_clear" => "Only the Owner can clear the emergency server login",
        // Khaynjo Cloud out of reach: sign-in, token refresh, the sync line
        // (`cloud_api::CLOUD_UNREACHABLE`).
        "msg_cloud_unreachable" => "Can't reach Khaynjo Cloud — check the internet connection",
        // The shop paid a supplier what it owed (Parties → Pay AP). Its own
        // key: "{who} paid {amount}" would make the supplier the payer.
        "msg_ap_paid" => "AP paid {amount}",
        // Floor: an open waiter call on its table's tile, and the button
        // that answers it (the tile's ✓, or Table actions).
        "waiter_call_clear" => "Clear waiter call",
        "tile_waiter_called" => "Waiter called · {n} min",
        // How long a table has been seated, or a kitchen ticket has waited.
        "minutes_short" => "{n} min",
        "msg_waiter_call_cleared" => "Waiter call cleared",
        "msg_clearing_waiter_call" => "Clearing waiter call…",
        // What an extra till asked the shop device for (a table action), as
        // it names a request the shop turned down: "Merge tables: <why>".
        // The button's own words where it has one.
        "msg_req_cancel_item" => "Cancel item",
        "msg_req_cancel_marked" => "Cancel marked",
        "msg_req_complimentary" => "Complimentary item",
        "msg_req_charge_again" => "Charge again",
        "msg_req_move_item" => "Move item",
        "msg_req_split_bill" => "Split bill",
        "msg_req_move_table" => "Move table",
        "msg_req_merge_tables" => "Merge tables",
        "msg_req_print_bill" => "Print bill",
        "msg_req_free_table" => "Free table",
        "msg_req_seat_guests" => "Seat guests",
        "msg_req_undo_bill" => "Undo bill",
        "msg_req_change_qty" => "Change quantity",
        "msg_req_order_to_table" => "Order to table",
        "msg_req_change_table" => "Change table",
        "msg_req_fire_course" => "Fire course",
        "msg_req_hold_item" => "Hold item",
        "msg_req_unhold_item" => "Unhold item",
        "msg_req_call_waiter" => "Call waiter",
        "msg_req_clear_waiter_call" => "Clear waiter call",
        "msg_req_change_price" => "Change price",
        "msg_req_choose_kitchen" => "Choose kitchen",
        // Close day: the names of its rows, read in the person's language on
        // the Close day card (`report_label`). {credit} is the shop's word
        // for credit ("Udhaar"), {tax} its tax's ("GST"); "Items total" is what
        // today's bill lines add up to, before rounding (an amount).
        "dc_title" => "{venue} — day close ({day})",
        "dc_items_total" => "Items total",
        "dc_credit_sales" => "{credit} sales today",
        "dc_credit_owed" => "{credit} still owed",
        "dc_tax_inclusive" => "{tax} inclusive in sales",
        "dc_tax_exclusive" => "{tax} exclusive collected",
        "dc_till" => "Cash in hand (till, all recorded)",
        "dc_rounding" => "Rounding",
        "dc_tips" => "Tips (staff's, not sales)",
        "dc_last_close" => "Last recorded close",
        "dc_no_close" => "No day close recorded yet.",
        "dc_cancelled_after_kot" => "Cancelled after KOT",
        "dc_complimentary" => "Complimentary (NC)",
        "dc_by_staff" => "By staff",
        "dc_by_order_type" => "By order type",
        "dc_by_hour" => "By hour",
        "dc_deliveries_by" => "Deliveries by",
        "dc_top_items" => "Top items",
        "dc_by_dish_group" => "By dish group",
        "dc_discounts" => "Discounts",
        "dc_schemes" => "Schemes",
        "dc_options_sold" => "Options sold (sizes & toppings)",
        // An extra till: the shop device is out of reach; what a write did
        // when it reached the shop; what did not print there.
        "msg_shop_server_offline" => "Can't reach the shop's server — check the Wi‑Fi and that the shop device is on",
        "msg_reached_the_shop" => "{label} — reached the shop",
        "msg_paper_note" => "paper: {problem}",
        "msg_bill_on_table_no_paper" => "the table is on Bill now; printing it again counts as a reprint",
        "msg_bill_order_no_paper" => "the order is on Bill now; printing it again counts as a reprint",
        "msg_no_bill_printer" => "Bill not printed — no bill printer. Settings → Bill & KOT format → Bill → Printers for the bill",
        // How many bills a row under a Close day section counts.
        "dc_bills" => "{n} bills",
        "dc_one_bill" => "1 bill",
        // The Reports screen (period books, aging, balance sheet): the books write it in
        // English; `report_label` reads its rows in the person's language. {party}
        // holds the party's name and kind as the shop wrote them.
        "rp_today_by_close" => "Today (by Day close)",
        "rp_today_by_midnight" => "Today (by midnight)",
        "rp_outstanding_pack" => "Outstanding / debit–credit",
        "rp_debit_credit" => "Debit / credit (party books)",
        "rp_party_aging" => "Party outstanding (aging)",
        "rp_whom_we_owe" => "Whom we owe (AP)",
        "rp_party_net" => "Party net position",
        "rp_balance_sheet_title" => "{venue} — balance sheet (operating)",
        "rp_assets" => "Assets",
        "rp_liabilities" => "Liabilities",
        "rp_recent_bank" => "Recent bank / cashbook",
        "rp_period_books" => "Period books {from} → {to}",
        "rp_dr_row" => "Dr {party} · {amount}",
        "rp_cr_row" => "Cr {party} · {amount}",
        "rp_aging_current" => "{party} · {amount} · {n}d · current",
        "rp_aging_due" => "{party} · {amount} · {n}d · due",
        "rp_aging_overdue" => "{party} · {amount} · {n}d · overdue",
        "rp_aging_advance" => "{party} · {amount} · advance",
        "rp_aging_current_kind" => "{party} · {kind} · {amount} · {n}d · current",
        "rp_aging_due_kind" => "{party} · {kind} · {amount} · {n}d · due",
        "rp_aging_overdue_kind" => "{party} · {kind} · {amount} · {n}d · overdue",
        "rp_net_they_owe" => "{party} · AR {ar} · AP {ap} · net {net} (they owe us)",
        "rp_net_we_owe" => "{party} · AR {ar} · AP {ap} · net {net} (we owe them)",
        "rp_net_squared" => "{party} · AR {ar} · AP {ap} · net {net} (squared)",
        "rp_as_of" => "As of {date}",
        "rp_no_balances" => "No balances.",
        "rp_no_open_balances" => "No open balances.",
        "rp_no_open_payables" => "No open payables.",
        "rp_no_ar_ap" => "No AR/AP balances.",
        "rp_no_bank_posts" => "No bank posts yet.",
        "rp_move_till_to_bank" => "{day} Till → bank {amount}",
        "rp_move_bank_to_till" => "{day} Bank → till {amount}",
        "rp_move_bank_in" => "{day} Bank in {amount}",
        "rp_move_bank_out" => "{day} Bank out {amount}",
        "rp_bills" => "Bills",
        "rp_items_sold" => "Items sold",
        "rp_revenue" => "Revenue",
        "rp_cogs" => "COGS",
        "rp_gross" => "Gross (rev − COGS)",
        "rp_net_after_expenses" => "Net (gross − expenses)",
        "rp_bank_balance_now" => "Bank balance now",
        "rp_they_owe_us" => "They owe us (debit / AR)",
        "rp_we_owe_them" => "We owe them (credit / AP)",
        "rp_total_debit" => "Total debit (AR)",
        "rp_total_credit" => "Total credit (AP)",
        "rp_age_0_7" => "0–7d",
        "rp_age_8_30" => "8–30d",
        "rp_age_31" => "31+d",
        "rp_advances_held" => "Advances held",
        "rp_total_we_owe" => "Total we owe",
        "rp_cash_in_hand" => "Cash in hand (till)",
        "rp_debtors" => "Debtors (they owe us)",
        "rp_total_assets" => "Total assets",
        "rp_creditors" => "Creditors (we owe them)",
        "rp_total_liabilities" => "Total liabilities",
        "rp_net_position" => "Net position (assets − liabilities)",
        // Wadhu Connect (2026-12-20): Settings → WhatsApp through Khaynjo Cloud.
        "wa_connect_help" => "Connect the shop's own WhatsApp Business number. Bills then go to customers as a PDF from that number. Comes with a live cloud year; Meta bills WhatsApp messages to the shop directly.",
        "wa_connect" => "Connect WhatsApp",
        "wa_check_again" => "Check again",
        "wa_state_connected" => "Connected: {name} · {number}",
        "wa_state_not_connected" => "No WhatsApp number connected yet. Tap Connect WhatsApp to pick or add the shop's number in your browser.",
        "wa_state_waiting" => "Bills on WhatsApp start once Meta approves the bill message, usually within a few hours. The app checks this for you.",
        "wa_state_on" => "Bills on WhatsApp are on.",
        "wa_state_late" => "Meta has not approved the bill message yet. Khaynjo support has been told and will sort it out.",
        "msg_wa_sign_in" => "Sign in to your Khaynjo account in Settings first",
        "msg_wa_needs_live" => "WhatsApp comes with a live cloud year. This shop has none now.",
        "msg_wa_not_connected" => "Connect WhatsApp in Settings first",
        "msg_wa_template_pending" => "Meta has not approved the bill message yet. Try again later.",
        "msg_wa_refused" => "WhatsApp did not take this bill. Check the customer's number.",
        "msg_wa_unavailable" => "WhatsApp is not available from Khaynjo Cloud right now",
        "msg_wa_bill_already" => "This bill was already sent on WhatsApp",
        "msg_wa_bill_sent" => "Bill sent on WhatsApp",
        "msg_wa_bill_unknown" => "WhatsApp did not answer. Check the customer's chat before sending the bill again.",
        "msg_wa_link_opened" => "WhatsApp sign-up opened in your browser. Finish there, then tap Check again.",
        "msg_wa_disconnected" => "WhatsApp disconnected",
        "msg_wa_busy" => "WhatsApp is busy. Try again in a moment.",
        "bw_name" => "Name",
        "bw_bill_no" => "Bill No.",
        "bw_date" => "Date",
        "bw_cashier" => "Cashier",
        "bw_table" => "Table",
        "bw_item" => "Item",
        "bw_qty" => "Qty.",
        "bw_price" => "Price",
        "bw_amount" => "Amount",
        "bw_total_qty" => "Total Qty",
        "bw_sub_total" => "Sub Total",
        "bw_grand_total" => "Grand Total",
        "bw_total" => "Total",
        "bw_thanks" => "Thanks",
        "bw_tax_invoice" => "TAX INVOICE",
        "bw_cash_memo" => "CASH MEMO",
        "bw_fssai" => "FSSAI Lic. No: {no}",
        "bw_invoice_no" => "Invoice no: {no}",
        "bw_phone" => "Phone: {phone}",
        "bw_type" => "Bill type: {kind}",
        "bw_order" => "Order: {kind}",
        "bw_counter" => "Counter",
        "bw_dine_in" => "Dine-in",
        "bw_takeaway" => "Takeaway",
        "bw_delivery" => "Delivery",
        "bw_lane_tax_invoice" => "Tax invoice",
        "bw_lane_cash_memo" => "Cash memo",
        "bw_applied" => "Applied",
        "bw_round" => "Round",
        "bw_taxable_value" => "Taxable value",
        "bw_subtotal" => "Subtotal",
        "bw_service" => "Service",
        "bw_tax_inclusive" => "({tax} inclusive)",
        "bw_discount" => "Discount −{amount} ({reason})",
        "bw_paid_change" => "Paid {paid} · Change {change}",
        "bw_tip" => "Tip {amount} (thank you)",
        "bw_upi" => "UPI: {vpa}",
        "bw_scheme" => "Scheme: {name}",
        "bw_end" => "— End of invoice —",
        "bw_pay_cash" => "Cash",
        "bw_pay_card" => "Card",
        "bw_pay_bank" => "Bank",
        "bw_pay_credit" => "Credit",
        "bw_pay_split" => "Split Cash+{digital}",
        "bw_nc" => "NC",
        "bw_tax_in_total" => "{tax} inclusive in this total",
        "bw_tax_plus_charges" => "{tax} exclusive + charges",
        "till_customer_ph" => "Customer name",
        "till_customers_none_yet" => "No saved customers yet — type a name above.",
        "till_customers_tap_pick" => "Tap Pick to use a saved customer.",
        _ => key,
    }
    .into()
}

/// Locale string with optional template overlays (concrete feel without forks).
pub fn t_overlay(lang: &str, key: &str, overlays: &[(&str, &str)]) -> String {
    if let Some((_, value)) = overlays.iter().find(|(k, _)| *k == key) {
        return rtl_locale_text(lang, (*value).into());
    }
    t(lang, key)
}

/// Catalogue languages that read another language's table: regional
/// variants share their parent's words, Cantonese reads Traditional
/// Chinese and Goan Konkani reads Konkani (both Devanagari).
pub fn table_language(lang: &str) -> &str {
    match lang {
        "pt-BR" => "pt",
        "es-MX" => "es",
        "yue" => "zh-Hant",
        "gom" => "kok",
        other => other,
    }
}

/// UI string for `key` in `lang`. English (`en` above) is the source; every
/// other catalogue language has its own table, `translations/<code>.tsv`
/// in this crate — one `key<TAB>text` line per `en` key, `{placeholders}`
/// kept exactly. `every_catalogue_language_translates_every_key` fails on
/// any gap, so a new `en` key lands with all of its translations.
pub fn t(lang: &str, key: &str) -> String {
    let text = if let Some(hit) = translated(lang, key) {
        hit.to_string()
    } else {
        en(key)
    };
    rtl_locale_text(lang, text)
}

/// A word printed on the bill (`bw_*` keys) in `lang`, with `{name}`
/// holes filled from `vars`. No direction marks: the bill puts its own on
/// each line (print_share's `rtl`).
pub fn bill_word(lang: &str, key: &str, vars: &[(&str, &str)]) -> String {
    let mut text = translated(lang, key).map(str::to_string).unwrap_or_else(|| en(key));
    for (name, value) in vars {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

fn translated(lang: &str, key: &str) -> Option<&'static str> {
    if lang == "en" {
        return None;
    }
    loaded_table(table_language(lang))?.1.get(key).copied()
}

// build.rs (`bake_translations`) deflates each translations/<code>.tsv into
// OUT_DIR and lists them here as `PACKS`; a table is inflated the first
// time its language is shown, then kept for the life of the process.
mod packs {
    include!(concat!(env!("OUT_DIR"), "/translations.rs"));
}

type Table = std::collections::HashMap<&'static str, &'static str>;

static TABLES: [std::sync::OnceLock<(&'static str, Table)>; packs::PACKS.len()] =
    [const { std::sync::OnceLock::new() }; packs::PACKS.len()];

fn loaded_table(code: &str) -> Option<&'static (&'static str, Table)> {
    let i = packs::PACKS.iter().position(|(c, _)| *c == code)?;
    Some(TABLES[i].get_or_init(|| {
        let text = inflate(packs::PACKS[i].1);
        let table = text
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .filter_map(|line| line.split_once('\t'))
            .collect();
        (text, table)
    }))
}

fn inflate(bytes: &[u8]) -> &'static str {
    use std::io::Read;
    let mut text = String::new();
    // build.rs wrote these bytes; a failure would only mean a corrupt
    // build, and English is a safe answer then (never panic in t()).
    if flate2::read::DeflateDecoder::new(bytes)
        .read_to_string(&mut text)
        .is_err()
    {
        text.clear();
    }
    Box::leak(text.into_boxed_str())
}

/// What a status line or toast shows, and the English it was written in.
/// A toast's colour and the few checks on what a status says ("Wrong…")
/// read `english`; `text` is what the person reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub english: String,
    pub text: String,
}

/// A message on its way to the screen in `lang`.
///
/// Status lines and errors are written in English where they happen
/// (`Err("…")`, `format!("…")`), most of them deep in the books code, which
/// knows no language. A `msg_*` key holds a message's exact words, with
/// `{name}` where the code puts a value in, and its translations live in
/// the packs like any other key. Shown in another language, a message that
/// reads as a `msg_*` text becomes that key's translation with the values
/// carried over (a value that is itself such a message is translated too).
/// A message that arrives translated already (`t(…)`) is kept as it is,
/// and its English is found in the language's own table, so its toast is
/// still coloured by what it says — a Gujarati "wrong PIN" stays red.
/// Anything else is shown as it came.
pub fn shown_message(lang: &str, msg: &str) -> Shown {
    // Every repaint asks again for the status it shows: keep the last few.
    type Recent = Vec<((String, String), Shown)>;
    static RECENT: std::sync::Mutex<Recent> = std::sync::Mutex::new(Vec::new());
    let ask = (lang.to_string(), msg.to_string());
    if let Some((_, shown)) = RECENT.lock().ok().and_then(|r| r.iter().find(|(k, _)| *k == ask).cloned()) {
        return shown;
    }
    let shown = read_message(lang, msg);
    if let Ok(mut recent) = RECENT.lock() {
        if recent.len() >= 16 {
            recent.remove(0);
        }
        recent.push((ask, shown.clone()));
    }
    shown
}

/// What an extra till asked the shop device for (`label`, "Bill request for
/// T4") and why it was not done (`error`), joined by `sep` (": ", or " — "
/// when the shop could not be reached). Each part is read on its own: read
/// as one line, the last hole of the label would take the reason too, and a
/// language that puts that hole mid-sentence would bury the reason inside it.
pub fn shown_failure(lang: &str, label: &str, sep: &str, error: &str) -> Shown {
    let label = shown_message(lang, label);
    let error = shown_message(lang, error);
    Shown {
        english: format!("{}{sep}{}", label.english, error.english),
        text: format!("{}{sep}{}", label.text, error.text),
    }
}

fn read_message(lang: &str, msg: &str) -> Shown {
    // Right-to-left paragraph marks are for the screen, not for reading.
    let bare: String = msg.chars().filter(|c| *c != RLM).collect();
    let code = table_language(lang);
    let index = match code {
        "en" => None,
        _ if bare.trim().is_empty() => None,
        _ => message_index(code),
    };
    let Some(index) = index else {
        return Shown {
            english: bare,
            text: msg.to_string(),
        };
    };
    if let Some(text) = translate_list(lang, index, &bare) {
        return Shown { english: bare, text };
    }
    if let Some(text) = translate_message(lang, index, &bare, 2) {
        return Shown { english: bare, text };
    }
    let english = english_of(index, &bare).unwrap_or(bare);
    Shown {
        english,
        text: msg.to_string(),
    }
}

/// A text cut at its `{name}` holes.
#[derive(Debug)]
enum Part {
    Text(String),
    Hole(String),
}

/// A key's text ready to be matched against a whole message.
#[derive(Debug)]
struct Pattern {
    key: &'static str,
    parts: Vec<Part>,
    /// Characters outside the holes: the more, the surer a match.
    fixed: usize,
}

struct MessageIndex {
    /// `msg_*` keys by their English words (what the code writes).
    english: Vec<Pattern>,
    /// Every key by this language's words, to find the English of a
    /// message that arrives translated.
    native: Vec<Pattern>,
}

static MESSAGE_INDEXES: [std::sync::OnceLock<MessageIndex>; packs::PACKS.len()] =
    [const { std::sync::OnceLock::new() }; packs::PACKS.len()];

fn message_index(code: &str) -> Option<&'static MessageIndex> {
    let i = packs::PACKS.iter().position(|(c, _)| *c == code)?;
    let (_, table) = loaded_table(code)?;
    Some(MESSAGE_INDEXES[i].get_or_init(|| {
        let mut keys: Vec<&'static str> = table.keys().copied().collect();
        keys.sort_unstable();
        let english = keys
            .iter()
            .filter(|key| key.starts_with("msg_"))
            .map(|key| pattern(key, &en(key)))
            .collect();
        let native = keys
            .iter()
            .map(|key| {
                let text: String = table[key].chars().filter(|c| *c != RLM).collect();
                pattern(key, &text)
            })
            .collect();
        MessageIndex { english, native }
    }))
}

fn pattern(key: &'static str, text: &str) -> Pattern {
    let parts = parts_of(text);
    let fixed = parts
        .iter()
        .map(|p| match p {
            Part::Text(s) => s.chars().count(),
            Part::Hole(_) => 0,
        })
        .sum();
    Pattern { key, parts, fixed }
}

/// `"Wrong PIN for {who} — {left} tries left"` → text, hole, text, hole, text.
/// A brace that does not close a plain name stays text.
fn parts_of(text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut words = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close)
                if after[..close]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_') =>
            {
                words.push_str(&rest[..open]);
                if !words.is_empty() {
                    parts.push(Part::Text(std::mem::take(&mut words)));
                }
                parts.push(Part::Hole(after[..close].to_string()));
                rest = &after[close + 1..];
            }
            _ => {
                words.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    words.push_str(rest);
    if !words.is_empty() {
        parts.push(Part::Text(words));
    }
    parts
}

/// The values in `msg`'s holes when `msg` reads as `parts` from end to end.
/// A hole takes the shortest run up to the next fixed words; the last fixed
/// words must end the message. Two holes side by side cannot be told apart,
/// so such a text matches nothing.
fn hole_values<'m>(parts: &[Part], msg: &'m str) -> Option<Vec<&'m str>> {
    let mut at = 0;
    let mut values = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        match part {
            Part::Text(words) => {
                if !msg[at..].starts_with(words.as_str()) {
                    return None;
                }
                at += words.len();
            }
            Part::Hole(_) => {
                let end = match parts.get(i + 1) {
                    None => msg.len(),
                    Some(Part::Text(next)) if i + 2 == parts.len() => {
                        if !msg.ends_with(next.as_str()) || msg.len() - next.len() < at {
                            return None;
                        }
                        msg.len() - next.len()
                    }
                    Some(Part::Text(next)) => at + msg[at..].find(next.as_str())?,
                    Some(Part::Hole(_)) => return None,
                };
                values.push(&msg[at..end]);
                at = end;
            }
        }
    }
    (at == msg.len()).then_some(values)
}

/// The pattern that reads `msg` with the most fixed words. A pattern with
/// holes needs a few fixed letters of its own, or "{name}" would read as
/// every message there is.
fn best_match<'p, 'm>(
    patterns: &'p [Pattern],
    msg: &'m str,
) -> Option<(&'p Pattern, Vec<&'m str>)> {
    let mut best: Option<(&Pattern, Vec<&str>)> = None;
    for p in patterns {
        let has_holes = p.parts.iter().any(|part| matches!(part, Part::Hole(_)));
        if p.fixed == 0 || (has_holes && p.fixed < 4) {
            continue;
        }
        if best.as_ref().is_some_and(|(b, _)| b.fixed >= p.fixed) {
            continue;
        }
        if let Some(values) = hole_values(&p.parts, msg)
            && hole_names(&p.parts)
                .zip(&values)
                .all(|(name, value)| !holds_a_number(name) || value.chars().any(char::is_numeric))
        {
            best = Some((p, values));
        }
    }
    best
}

/// Holes that always hold an amount or a count. A value with no digit in it
/// means the words around it only looked alike: "Each part must be > 0, paid
/// by cash, bank…" is not "{who} paid {amount}".
fn holds_a_number(hole: &str) -> bool {
    matches!(
        hole,
        "amount"
            | "n"
            | "left"
            | "secs"
            | "points"
            | "parts"
            | "bill"
            | "paid"
            | "need"
            | "owes"
            | "advance"
            | "held"
            | "total"
            | "applied"
            | "actual"
            | "rounded"
            | "round"
            | "unsent"
    )
}

fn hole_names(parts: &[Part]) -> impl Iterator<Item = &str> {
    parts.iter().filter_map(|p| match p {
        Part::Hole(name) => Some(name.as_str()),
        Part::Text(_) => None,
    })
}

/// `text` with each `{name}` that `values` names put in, in one pass (a
/// value that holds braces is never read as a hole itself).
fn fill(text: &str, values: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    for part in parts_of(text) {
        match part {
            Part::Text(words) => out.push_str(&words),
            Part::Hole(name) => match values.iter().find(|(n, _)| *n == name) {
                Some((_, value)) => out.push_str(value),
                None => {
                    out.push('{');
                    out.push_str(&name);
                    out.push('}');
                }
            },
        }
    }
    out
}

/// `msg` in `lang` when it reads as a `msg_*` text; `depth` more levels of
/// values are translated the same way ("{error} — and this person…").
fn translate_message(lang: &str, index: &MessageIndex, msg: &str, depth: u8) -> Option<String> {
    let (pattern, values) = best_match(&index.english, msg)?;
    let values: Vec<(&str, String)> = hole_names(&pattern.parts)
        .zip(values)
        .map(|(name, value)| {
            let value = match depth {
                0 => None,
                _ => translate_message(lang, index, value, depth - 1),
            }
            .unwrap_or_else(|| value.to_string());
            (name, value)
        })
        .collect();
    Some(fill(&t(lang, pattern.key), &values))
}

/// What a list of like messages is joined with ("Burger: pick Size · Pizza:
/// pick Crust", one per cart line that still needs an option).
const LIST_SEP: &str = " · ";

/// `msg` in `lang` when it is a list of like messages: two or more parts,
/// joined by " · ", that each read as the same `msg_*` key. Each part is
/// read on its own. Read as one message, the first part's last hole would
/// take the rest of the list, and a language that ends with its verb would
/// stack the verbs at the end ("Burger: Size · Pizza: Crust चुनें चुनें").
/// A message whose own words hold " · " ("Billed {bill_no} · {summary}", or a
/// staff label "Ahmed · Cashier" in a value) is not a list: its parts do not
/// all read as one key.
///
/// Whole sentences joined the same way ("Bill not printed — no bill printer
/// … · the table is on Bill now; …") read one at a time too: each part is a
/// `msg_*` text with no holes, word for word.
fn translate_list(lang: &str, index: &MessageIndex, msg: &str) -> Option<String> {
    if !msg.contains(LIST_SEP) {
        return None;
    }
    let mut keys = Vec::new();
    let mut sentences = true;
    let mut out = Vec::new();
    for part in msg.split(LIST_SEP) {
        let (pattern, _) = best_match(&index.english, part)?;
        sentences &= !pattern.parts.iter().any(|p| matches!(p, Part::Hole(_)));
        keys.push(pattern.key);
        out.push(translate_message(lang, index, part, 2)?);
    }
    let like = keys.iter().all(|k| *k == keys[0]);
    (like || sentences).then(|| out.join(LIST_SEP))
}

/// Keys whose English names a row of the Close day card or the Reports
/// screen ("Sales", "{credit} still owed", "Top items", "Revenue", "Dr
/// {party} · {amount}") — the only words [`report_label`] reads a row
/// against, so no other line of a report is taken for one of them.
const REPORT_LABEL_KEYS: &[&str] = &[
    "dc_title",
    "sales",
    "dc_items_total",
    "cash",
    "card",
    "dc_credit_sales",
    "dc_credit_owed",
    "lane_declared_label",
    "lane_owner_label",
    "dc_tax_inclusive",
    "dc_tax_exclusive",
    "bank_net_today",
    "bank_balance",
    "dc_till",
    "dc_rounding",
    "dc_tips",
    "dc_last_close",
    "dc_no_close",
    "dc_cancelled_after_kot",
    "dc_complimentary",
    "dc_by_staff",
    "dc_by_order_type",
    "dc_by_hour",
    "dc_deliveries_by",
    "dc_top_items",
    "dc_by_dish_group",
    "dc_discounts",
    "dc_schemes",
    "dc_options_sold",
    // The Reports screen.
    "reports_today",
    "reports_month",
    "expenses_word",
    "net_word",
    "bank_in",
    "bank_out",
    "bank",
    "pay_credit",
    "tax_invoice",
    "cash_memo",
    "upi",
    "rp_today_by_close",
    "rp_today_by_midnight",
    "rp_outstanding_pack",
    "rp_debit_credit",
    "rp_party_aging",
    "rp_whom_we_owe",
    "rp_party_net",
    "rp_balance_sheet_title",
    "rp_assets",
    "rp_liabilities",
    "rp_recent_bank",
    "rp_period_books",
    "rp_dr_row",
    "rp_cr_row",
    "rp_aging_current",
    "rp_aging_due",
    "rp_aging_overdue",
    "rp_aging_advance",
    "rp_aging_current_kind",
    "rp_aging_due_kind",
    "rp_aging_overdue_kind",
    "rp_net_they_owe",
    "rp_net_we_owe",
    "rp_net_squared",
    "rp_as_of",
    "rp_no_balances",
    "rp_no_open_balances",
    "rp_no_open_payables",
    "rp_no_ar_ap",
    "rp_no_bank_posts",
    "rp_move_till_to_bank",
    "rp_move_bank_to_till",
    "rp_move_bank_in",
    "rp_move_bank_out",
    "rp_bills",
    "rp_items_sold",
    "rp_revenue",
    "rp_cogs",
    "rp_gross",
    "rp_net_after_expenses",
    "rp_bank_balance_now",
    "rp_they_owe_us",
    "rp_we_owe_them",
    "rp_total_debit",
    "rp_total_credit",
    "rp_age_0_7",
    "rp_age_8_30",
    "rp_age_31",
    "rp_advances_held",
    "rp_total_we_owe",
    "rp_cash_in_hand",
    "rp_debtors",
    "rp_total_assets",
    "rp_creditors",
    "rp_total_liabilities",
    "rp_net_position",
];

/// A Close day row's name (or heading) in `lang`. The books write the
/// report in English, on the shop device, for every till; each screen reads
/// the names in its own language. A name that is not a Close day row's
/// stays as written. The shop's own words in a name ({credit}, {tax}, the
/// shop's name) are kept.
pub fn report_label(lang: &str, label: &str) -> String {
    static PATTERNS: std::sync::OnceLock<Vec<Pattern>> = std::sync::OnceLock::new();
    let patterns = PATTERNS.get_or_init(|| {
        REPORT_LABEL_KEYS.iter().map(|key| pattern(key, &en(key))).collect()
    });
    let Some((found, values)) = best_match(patterns, label) else {
        return label.to_string();
    };
    let values: Vec<(&str, String)> = hole_names(&found.parts)
        .zip(values)
        .map(|(name, value)| (name, value.to_string()))
        .collect();
    fill(&t(lang, found.key), &values)
}

/// A row under a Close day section heading ("Dine-in · 3 bills · ₹1,200")
/// in `lang`: its bill count, and under "By order type" the order type's
/// name. What the shop named itself (staff, dishes, groups, discounts,
/// schemes) stays as written — a staff login called "Counter" is a person,
/// not an order type. `section` is the heading's English.
pub fn report_sub_row(lang: &str, section: &str, row: &str) -> String {
    const ORDER_TYPES: [&str; 4] = ["counter", "dine_in", "takeaway", "delivery"];
    static COUNTS: std::sync::OnceLock<Vec<Pattern>> = std::sync::OnceLock::new();
    let counts = COUNTS.get_or_init(|| ["dc_bills", "dc_one_bill"].iter().map(|key| pattern(key, &en(key))).collect());
    let by_type = section == en("dc_by_order_type");
    let by_staff = section == en("dc_by_staff");
    row.split(" · ")
        .enumerate()
        .map(|(i, part)| {
            if i == 0
                && by_type
                && let Some(key) = ORDER_TYPES.iter().find(|key| en(key) == part)
            {
                return t(lang, key);
            }
            // Who sold, "Name (Cashier)" as the books recorded it: a built-in
            // role reads in the person's language; a job title the shop
            // typed stays as typed.
            if i == 0 && by_staff {
                for role in crate::domain::StaffRole::ALL {
                    if let Some(name) = part.strip_suffix(&format!(" ({})", role.default_title())) {
                        return format!("{name} ({})", t(lang, role.title_key()));
                    }
                }
            }
            match best_match(counts, part) {
                Some((found, values)) => {
                    let values: Vec<(&str, String)> = hole_names(&found.parts)
                        .zip(values)
                        .map(|(name, value)| (name, value.to_string()))
                        .collect();
                    fill(&t(lang, found.key), &values)
                }
                None => part.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The English of a message that arrives in the language of `index`.
fn english_of(index: &MessageIndex, msg: &str) -> Option<String> {
    let (pattern, values) = best_match(&index.native, msg)?;
    let values: Vec<(&str, String)> = hole_names(&pattern.parts)
        .zip(values)
        .map(|(name, value)| (name, value.to_string()))
        .collect();
    Some(fill(&en(pattern.key), &values))
}


#[cfg(test)]
#[path = "locale_messages_tests.rs"]
mod messages_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_language_tag_maps_common_os_locales() {
        assert_eq!(match_language_tag("hi_IN.UTF-8"), "hi");
        assert_eq!(match_language_tag("en-US"), "en");
        assert_eq!(match_language_tag("ta_IN"), "ta");
        assert_eq!(match_language_tag("zh-TW"), "zh-Hant");
        assert_eq!(match_language_tag("zh_CN.UTF-8"), "zh");
        assert_eq!(match_language_tag("pt_BR"), "pt-BR");
        assert_eq!(match_language_tag("pt-PT"), "pt");
        assert_eq!(match_language_tag("tl-PH"), "fil");
        assert_eq!(match_language_tag("nb_NO.UTF-8"), "no");
        assert_eq!(match_language_tag("nn-NO"), "no");
        assert_eq!(match_language_tag("iw_IL"), "he");
        assert_eq!(match_language_tag("in-ID"), "id");
        assert_eq!(match_language_tag("mni-Mtei-IN"), "mni");
        assert_eq!(match_language_tag("sat_IN"), "sat");
        assert_eq!(match_language_tag("yue-HK"), "yue");
        assert_eq!(match_language_tag("C"), "en");
        assert_eq!(match_language_tag(""), "en");
        assert_eq!(match_language_tag("xx-YY"), "en");
    }


    #[test]
    fn rtl_languages_detected() {
        for code in ["ar", "ur", "fa", "he", "dv", "ps", "sd", "ks", "ar-EG", "ur_PK"] {
            assert!(is_rtl(code), "{code} should be RTL");
        }
        for code in ["en", "hi", "ta", "zh", "zh-Hant", "pt-BR", "es-MX", "sw", ""] {
            assert!(!is_rtl(code), "{code} should be LTR");
        }
    }

    #[test]
    fn rtl_marks_prefixes_paragraphs_idempotently() {
        const R: char = RLM;
        for s in [
            "Kumkaj OS ایک",
            "انٹرنیٹ بند ہو گیا۔\nکاؤنٹر نہیں رکا۔",
            "+ نقد فروخت",
        ] {
            let marked = rtl_marks(s);
            assert_eq!(marked.replace(R, ""), s);
            assert_eq!(rtl_marks(&marked), marked);
        }
        assert_eq!(rtl_marks("שלום עולם."), format!("{R}שלום עולם."));
        assert_eq!(rtl_marks("1. پہلا"), format!("1. {R}پہلا"));
        assert!(t("ur", "locked_word").starts_with(RLM));
        assert!(!t("en", "locked_word").contains(RLM));
    }

    /// `en`'s keys, read from this file: the list every table must match.
    fn english_keys() -> Vec<&'static str> {
        let src = include_str!("locale.rs");
        let start = src.find("fn en(key: &str) -> String {").expect("en() in locale.rs");
        let end = start + src[start..].find("        _ => key,").expect("en() fallback arm");
        src[start..end]
            .lines()
            .filter_map(|line| {
                let rest = line.trim_start().strip_prefix('"')?;
                let (key, after) = rest.split_once('"')?;
                after.trim_start().starts_with("=>").then_some(key)
            })
            .collect()
    }

    /// `{n}`, `{name}`, `{}` … in `text`, sorted (order may change in a
    /// translation, the set may not).
    fn placeholders(text: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            let Some(len) = rest[open..].find('}') else { break };
            let inner = &rest[open + 1..open + len];
            if inner.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                out.push(&rest[open..=open + len]);
            }
            rest = &rest[open + len + 1..];
        }
        out.sort_unstable();
        out
    }

    /// Distinct table codes the catalogue needs (aliases folded).
    fn needed_tables() -> std::collections::BTreeSet<&'static str> {
        LANGUAGES
            .iter()
            .filter(|l| l.code != "en")
            .map(|l| table_language(l.code))
            .collect()
    }

    /// A key added with its English text in every pack (a "stand-in") passes
    /// the test below — the key is there — and ships as English in 110
    /// languages: the whole WhatsApp settings panel did (found 2026-11-17).
    /// A text with real words that more than three quarters of the packs
    /// hold as the very same string is not translated: 110 languages do not
    /// agree on a sentence. That string need not be today's English — when
    /// the English is rewritten the packs keep the old one, and a compare
    /// against `en()` alone let those through ("Park" under "Park draft",
    /// and "Cancellingâ¦", a mis-encoded "Cancelling…", in every pack;
    /// found 2026-11-21). Names are the exception.
    #[test]
    fn no_text_is_left_in_english_in_most_packs() {
        const NAMES: &[&str] = &["Khaynjo", "Kirano", "Tabiyat", "Moklanjo", "WhatsApp"];
        let tables: Vec<_> = needed_tables().into_iter().filter_map(loaded_table).collect();
        assert!(tables.len() > 100, "only {} packs loaded", tables.len());
        let mut left = Vec::new();
        for key in english_keys() {
            // The string most packs hold for this key.
            let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
            for (_, table) in &tables {
                if let Some(value) = table.get(key).copied() {
                    *counts.entry(value).or_default() += 1;
                }
            }
            let Some((value, same)) = counts.into_iter().max_by_key(|(_, n)| *n) else {
                continue;
            };
            if NAMES.contains(&value) {
                continue;
            }
            // Real words: three lower-case letters in a row, outside {placeholders}.
            let mut bare = value.to_string();
            for p in placeholders(value) {
                bare = bare.replace(p, " ");
            }
            let has_words = bare
                .as_bytes()
                .windows(3)
                .any(|w| w.iter().all(u8::is_ascii_lowercase));
            if !has_words {
                continue;
            }
            if same * 4 > tables.len() * 3 {
                let what = if value == en(key) { "the English" } else { "an older or broken text" };
                left.push(format!("{key}: “{value}” ({what}) in {same} of {} packs", tables.len()));
            }
        }
        assert!(left.is_empty(), "translate these in every pack: {left:#?}");
    }

    #[test]
    fn every_catalogue_language_translates_every_key() {
        let keys = english_keys();
        assert!(keys.len() > 500, "en() scan found only {} keys", keys.len());
        let key_set: std::collections::HashSet<&str> = keys.iter().copied().collect();
        // Every gap at once, so one run says everything still to translate.
        let mut gaps = Vec::new();
        for (code, _) in packs::PACKS {
            if !needed_tables().contains(code) {
                gaps.push(format!("translations/{code}.tsv is not a catalogue language"));
            }
        }
        for code in needed_tables() {
            let Some((text, table)) = loaded_table(code) else {
                gaps.push(format!("{code}: no translations/{code}.tsv"));
                continue;
            };
            let mut seen = std::collections::HashSet::new();
            for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
                match line.split_once('\t') {
                    None => gaps.push(format!("{code}: line without a tab: {line}")),
                    Some((key, _)) if !seen.insert(key) => gaps.push(format!("{code}: {key} twice")),
                    Some((key, _)) if !key_set.contains(key) => {
                        gaps.push(format!("{code}: {key} is not an en() key (stale)"))
                    }
                    _ => {}
                }
            }
            for key in &keys {
                let english = en(key);
                match table.get(key) {
                    None => gaps.push(format!("{code} left {key} untranslated")),
                    Some(value) if value.trim().is_empty() && !english.trim().is_empty() => {
                        gaps.push(format!("{code} {key} is empty"))
                    }
                    Some(value) if value == key => gaps.push(format!("{code} {key} shows the raw key")),
                    Some(value) if placeholders(value) != placeholders(&english) => gaps.push(format!(
                        "{code} {key} placeholders {:?} ≠ English {:?}",
                        placeholders(value),
                        placeholders(&english)
                    )),
                    _ => {}
                }
            }
        }
        assert!(gaps.is_empty(), "{} gaps:\n{}", gaps.len(), gaps.join("\n"));
        // Aliases read their parent's table.
        assert_eq!(t("pt-BR", "cash"), t("pt", "cash"));
        assert_eq!(t("yue", "cash"), t("zh-Hant", "cash"));
        assert_eq!(t("gom", "cash"), t("kok", "cash"));
        assert_ne!(t("hi", "cash"), t("en", "cash"));
    }

    /// UTF-8 read back as Latin-1 or Windows-1252 and saved again: the bytes
    /// of "—" (E2 80 94) turn into U+00E2 and two C1 controls, or into
    /// U+00E2 U+20AC U+201D; "·" into U+00C2 U+00B7; "é" into U+00C3 U+00A9.
    /// The C1 controls draw as empty boxes. Nobody types a C1 control, nor
    /// U+00C2 or U+00C3 right before a Latin-1 sign, nor U+00E2 right before
    /// the euro sign. The picker tiles drew “name” and "On the menu · ₹"
    /// this way from the first commit until 2026-12-17
    /// (`widgets/pick_lists.rs`). Same rule as
    /// `sites/_shared/i18n/site_i18n.rs` `checks::mojibake_flaw`.
    fn mojibake_flaw(text: &str) -> Option<&'static str> {
        let mut prev: Option<char> = None;
        for c in text.chars() {
            if ('\u{80}'..='\u{9F}').contains(&c) {
                return Some("a C1 control character (UTF-8 read back as Latin-1)");
            }
            let read_back = match prev {
                Some('\u{C2}') | Some('\u{C3}') => ('\u{A0}'..='\u{BF}').contains(&c),
                Some('\u{E2}') => c == '\u{20AC}',
                _ => false,
            };
            if read_back {
                return Some("UTF-8 read back as Latin-1 or Windows-1252 (mojibake)");
            }
            prev = Some(c);
        }
        None
    }

    /// Why `text` is not stored the way a person types it, if it is not.
    /// Same rules as `sites/_shared/i18n/site_i18n.rs` `checks::stored_text_flaw`.
    ///
    /// Makepad shapes and bidi-orders text itself (`rtl_marks` only adds
    /// marks), so a pack holds right-to-left text in reading order with plain
    /// letters. Text copied from a rendered screen comes out in display order
    /// and draws backwards — the dv Cloud sign-in panel did (found
    /// 2026-12-17):
    /// - Arabic presentation forms are shaped glyphs (the rial sign, the
    ///   ornate parentheses and the word ligatures U+FDF2..U+FDFD are fine);
    /// - a Hebrew final letter (ך ם ן ף ץ) never comes right before another
    ///   letter: in reading order it ends its word;
    /// - a Thaana vowel sign follows its letter, so one that follows no
    ///   Thaana letter starts a reversed word.
    ///
    /// An escape spelled out as text (`u200d` in place of the joiner) shows
    /// as those letters, and text read back in the wrong encoding shows as
    /// junk (`mojibake_flaw`).
    fn stored_text_flaw(text: &str) -> Option<&'static str> {
        let lower = text.to_ascii_lowercase();
        if lower.contains("\\u")
            || ["u200b", "u200c", "u200d", "u200e", "u200f", "u2060", "u2011", "ufeff"]
                .iter()
                .any(|e| lower.contains(e))
        {
            return Some("an escape spelled out as text");
        }
        if let Some(why) = mojibake_flaw(text) {
            return Some(why);
        }
        let hebrew_letter = |c: char| ('\u{05D0}'..='\u{05EA}').contains(&c);
        let thaana_letter = |c: char| ('\u{0780}'..='\u{07A5}').contains(&c) || c == '\u{07B1}';
        let mut prev: Option<char> = None;
        for c in text.chars() {
            match c {
                '\u{FB50}'..='\u{FD3D}' | '\u{FD40}'..='\u{FDF1}' | '\u{FE70}'..='\u{FEFC}' => {
                    return Some("Arabic presentation forms (shaped, display order)");
                }
                '\u{07A6}'..='\u{07B0}' if !prev.is_some_and(thaana_letter) => {
                    return Some("a Thaana vowel sign with no letter before it (reversed)");
                }
                c if hebrew_letter(c)
                    && prev.is_some_and(|p| matches!(p, 'ך' | 'ם' | 'ן' | 'ף' | 'ץ')) =>
                {
                    return Some("a Hebrew final letter inside a word (reversed)");
                }
                _ => {}
            }
            prev = Some(c);
        }
        None
    }

    #[test]
    fn text_in_display_order_or_with_spelled_out_escapes_is_caught() {
        for typed in [
            "حساب Khaynjo",
            "سعر الصرف ﷼ 10",
            "חשבון Khaynjo",
            "טיפ (של הצוות, לא מכירה)",
            "ޚައިންޖޯ އެކައުންޓް",
            "ނަން (އިޚްތިޔާރީ)",
            "Signed in as {user} · {plan}",
            "“Masala Chai” · Café ₹20 — Crème brûlée…",
            "SÃO PAULO · ÂME · Ângulo · Âu Cơ",
        ] {
            assert_eq!(stored_text_flaw(typed), None, "{typed}");
        }
        // Written with escapes so the source scan below does not trip on them.
        for broken in [
            "ﺔﻴﺣ ﺔﺑﺎﺤﺳ",
            "יח ןנע",
            "ެވެޓްނުއަކެއ ޯޖްނިއަޚ",
            "(ީރާޔިތްޚިއ) ްނަނ",
            "සක්u200dරිය",
            "ప్లాన్U200Cని",
            "\u{E2}\u{80}\u{9C}Masala Chai\u{E2}\u{80}\u{9D}",
            "On the menu \u{C2}\u{B7} \u{20B9}20",
            "Done \u{C2}\u{B7} \u{E2}\u{20AC}\u{A6}",
            "Caf\u{C3}\u{A9}",
        ] {
            assert!(stored_text_flaw(broken).is_some(), "{broken}");
        }
    }

    /// The crate's own sources and docs are stored as typed too: strings in
    /// code (a `format!` title, a status line) are not in any pack, so the
    /// pack test never saw `widgets/pick_lists.rs` drawing “name” as
    /// mojibake. Every `.rs` and `.md` file under `src/`, `tests/` and
    /// `docs/` is checked line by line.
    #[test]
    fn every_source_file_is_stored_as_typed() {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs" || e == "md") {
                    out.push(path);
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        for sub in ["src", "tests", "docs"] {
            walk(&root.join(sub), &mut files);
        }
        assert!(files.len() > 50, "source scan found only {} files", files.len());
        let mut problems = Vec::new();
        for file in &files {
            let text = std::fs::read_to_string(file).unwrap();
            for (n, line) in text.lines().enumerate() {
                if let Some(why) = mojibake_flaw(line) {
                    let shown = file.strip_prefix(root).unwrap_or(file).display();
                    problems.push(format!("{shown}:{}: {why}", n + 1));
                }
            }
        }
        assert!(problems.is_empty(), "{} lines not stored as typed:\n{}", problems.len(), problems.join("\n"));
    }

    #[test]
    fn every_translation_is_stored_as_typed() {
        let mut problems = Vec::new();
        for code in needed_tables() {
            let Some((text, table)) = loaded_table(code) else { continue };
            for key in text
                .lines()
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .filter_map(|l| l.split_once('\t').map(|(k, _)| k))
            {
                if let Some(why) = stored_text_flaw(table[key]) {
                    problems.push(format!("{code}/{key}: {why}: {}", table[key]));
                }
            }
        }
        assert!(problems.is_empty(), "{} rows not stored as typed:\n{}", problems.len(), problems.join("\n"));
    }

    /// The writing system of a letter, for `every_pack_is_written_in_its_own_script`
    /// (call it on alphabetic characters only: digits, dandas and Arabic
    /// punctuation are shared between scripts).
    fn letter_script(c: char) -> Option<&'static str> {
        Some(match c as u32 {
            0x41..=0x5A | 0x61..=0x7A | 0xC0..=0x24F | 0x1E00..=0x1EFF => "Latin",
            0x370..=0x3FF | 0x1F00..=0x1FFF => "Greek",
            0x400..=0x52F => "Cyrillic",
            0x530..=0x58F => "Armenian",
            0x590..=0x5FF => "Hebrew",
            0x600..=0x6FF | 0x750..=0x77F | 0x8A0..=0x8FF => "Arabic",
            0x780..=0x7BF => "Thaana",
            0x900..=0x97F => "Devanagari",
            0x980..=0x9FF => "Bengali",
            0xA00..=0xA7F => "Gurmukhi",
            0xA80..=0xAFF => "Gujarati",
            0xB00..=0xB7F => "Odia",
            0xB80..=0xBFF => "Tamil",
            0xC00..=0xC7F => "Telugu",
            0xC80..=0xCFF => "Kannada",
            0xD00..=0xD7F => "Malayalam",
            0xD80..=0xDFF => "Sinhala",
            0xE00..=0xE7F => "Thai",
            0xE80..=0xEFF => "Lao",
            0xF00..=0xFFF => "Tibetan",
            0x1000..=0x109F => "Myanmar",
            0x10A0..=0x10FF => "Georgian",
            0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF => "Hangul",
            0x1200..=0x139F => "Ethiopic",
            0x1780..=0x17FF => "Khmer",
            0x1C50..=0x1C7F => "Ol Chiki",
            0xAAE0..=0xAAFF | 0xABC0..=0xABFF => "Meetei Mayek",
            0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF => "CJK",
            _ => return None,
        })
    }

    /// A pack is read in its own script: no row may hold a letter of another
    /// one (Latin is always fine — brand names, UPI, GST). A pack's script is
    /// the one most of its letters use. Found 2026-12-17: Khasi and Mizo
    /// (Latin) showed the Lock-screen cloud sign-in in Hindi Devanagari, the
    /// Kokborok bill preview was Devanagari, Lao spelt "unlock" with a Thai
    /// syllable and a Khmer bill tip held a Lao one. Single look-alike letters
    /// too: a Bengali ল in Marathi "अनলॉक" (its vowel sign cannot join it), a
    /// Cyrillic К opening Armenian "Կանչել", Gujarati letters in Assamese and
    /// Punjabi words and a Gurmukhi ਣ in Dogri. Follow-up 2026-12-18: eight
    /// L6 wave-2 rights rows still mixed another script and were rewritten.
    #[test]
    fn every_pack_is_written_in_its_own_script() {
        let letters = |text: &str| {
            let mut out = Vec::new();
            let mut in_placeholder = false;
            for c in text.chars() {
                match c {
                    '{' => in_placeholder = true,
                    '}' => in_placeholder = false,
                    c if !in_placeholder && c.is_alphabetic() => out.extend(letter_script(c)),
                    _ => {}
                }
            }
            out
        };
        let mut problems = Vec::new();
        for code in needed_tables() {
            let Some((text, table)) = loaded_table(code) else { continue };
            let mut counts = std::collections::BTreeMap::<&str, usize>::new();
            for value in table.values() {
                for s in letters(value) {
                    *counts.entry(s).or_default() += 1;
                }
            }
            let latin = counts.get("Latin").copied().unwrap_or(0);
            let own = counts
                .iter()
                .filter(|(s, _)| **s != "Latin")
                .max_by_key(|(_, n)| **n)
                .filter(|(_, n)| **n * 2 > latin)
                .map_or("Latin", |(s, _)| *s);
            for key in text
                .lines()
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .filter_map(|l| l.split_once('\t').map(|(k, _)| k))
            {
                let foreign: Vec<&str> = letters(table[key]).into_iter().filter(|s| *s != own && *s != "Latin").collect();
                if let Some(first) = foreign.first() {
                    problems.push(format!("{code} ({own})/{key}: {} letter(s) in {first}", foreign.len()));
                }
            }
        }
        assert!(problems.is_empty(), "{} rows in another script:\n{}", problems.len(), problems.join("\n"));
    }

    /// Every character of every translation has a glyph in the WorldFonts
    /// chain (ui_script.rs) — a missing script would draw as empty boxes.
    #[test]
    fn every_translation_draws_with_the_shipped_fonts() {
        let script = include_str!("ui_script.rs");
        let start = script.find("let WorldFonts = FontFamily{").expect("WorldFonts in ui_script.rs");
        let end = start + script[start..].find("\n    }").expect("end of WorldFonts");
        let files: Vec<&str> = script[start..end]
            .lines()
            .filter_map(|line| line.split_once("crate_resource(\"self:")?.1.split_once('"').map(|(f, _)| f))
            .collect();
        assert!(files.len() > 20, "WorldFonts scan found only {files:?}");
        let data: Vec<Vec<u8>> = files
            .iter()
            .map(|f| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).unwrap())
            .collect();
        let faces: Vec<_> = data
            .iter()
            .map(|d| rustybuzz::ttf_parser::Face::parse(d, 0).unwrap())
            .collect();
        let mut missing = std::collections::BTreeMap::<&str, std::collections::BTreeSet<char>>::new();
        for code in needed_tables() {
            let Some((_, table)) = loaded_table(code) else { continue };
            for value in table.values() {
                for c in value.chars() {
                    // Joiners / variation selectors steer shaping; they need no glyph.
                    if c.is_whitespace()
                        || c.is_control()
                        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{fe00}'..='\u{fe0f}')
                    {
                        continue;
                    }
                    if !faces.iter().any(|f| f.glyph_index(c).is_some()) {
                        missing.entry(code).or_default().insert(c);
                    }
                }
            }
        }
        assert!(missing.is_empty(), "characters no shipped font draws: {missing:?}");
    }

    /// The picker draws every language by its own name, and money draws its
    /// symbol, in whatever language the app is set to — so those strings need
    /// a glyph in the WorldFonts chain too, not only the packs' words (a
    /// language whose own name is boxes cannot be chosen by the person who
    /// speaks it).
    #[test]
    fn every_language_name_and_currency_symbol_draws_with_the_shipped_fonts() {
        let script = include_str!("ui_script.rs");
        let start = script.find("let WorldFonts = FontFamily{").expect("WorldFonts in ui_script.rs");
        let end = start + script[start..].find("\n    }").expect("end of WorldFonts");
        let data: Vec<Vec<u8>> = script[start..end]
            .lines()
            .filter_map(|line| line.split_once("crate_resource(\"self:")?.1.split_once('"').map(|(f, _)| f))
            .map(|f| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).unwrap())
            .collect();
        let faces: Vec<_> = data
            .iter()
            .map(|d| rustybuzz::ttf_parser::Face::parse(d, 0).unwrap())
            .collect();
        let mut missing = Vec::new();
        let mut check = |what: String, text: &str| {
            for c in text.chars() {
                if c.is_whitespace()
                    || c.is_control()
                    || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{fe00}'..='\u{fe0f}')
                {
                    continue;
                }
                if !faces.iter().any(|f| f.glyph_index(c).is_some()) {
                    missing.push(format!("{what}: {c:?} U+{:04X}", c as u32));
                }
            }
        };
        for l in LANGUAGES {
            check(format!("language {} native name", l.code), l.native_name);
            check(format!("language {} English name", l.code), l.name_en);
            check(format!("language {} region", l.code), l.region);
        }
        for c in CURRENCIES {
            check(format!("currency {} symbol", c.code), c.symbol);
            check(format!("currency {} name", c.code), c.name_en);
        }
        assert!(missing.is_empty(), "{} glyphs no shipped font draws:\n{}", missing.len(), missing.join("\n"));
    }

    /// A bill or KOT prints in the language the app is set to, so every
    /// letter of every pack — and every language's own name and money symbol
    /// on a slip — must have a glyph in the receipt raster's font chain
    /// (`receipt_raster::FONTS`), or it prints as an empty box. Only the
    /// screen's icon characters are exempt: a slip never carries those.
    #[test]
    fn every_language_prints_with_the_receipt_fonts() {
        let faces = crate::receipt_raster::faces();
        assert!(faces.len() > 20, "the receipt chain has only {} faces", faces.len());
        let mut missing = std::collections::BTreeMap::<String, std::collections::BTreeSet<char>>::new();
        let mut check = |who: String, text: &str| {
            for c in text.chars() {
                if c.is_whitespace()
                    || c.is_control()
                    || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{fe00}'..='\u{fe0f}')
                    // The setup review's "needs your separate yes" mark: shown on
                    // screen only (the screen fonts draw it), never printed.
                    || c == '⚠'
                {
                    continue;
                }
                if !faces.iter().any(|f| f.glyph_index(c).is_some()) {
                    missing.entry(who.clone()).or_default().insert(c);
                }
            }
        };
        for code in needed_tables() {
            let Some((_, table)) = loaded_table(code) else { continue };
            for value in table.values() {
                check(code.to_string(), value);
            }
        }
        for l in LANGUAGES {
            check(format!("{} name", l.code), l.native_name);
        }
        for c in CURRENCIES {
            check(format!("currency {}", c.code), c.symbol);
        }
        assert!(missing.is_empty(), "characters the receipt fonts cannot print: {missing:?}");
    }

    /// What an owner types — a menu in Chinese, Japanese or Korean — draws on
    /// screen too, not only the packs' own words (Khaynjo's family has no
    /// 19 MB LXGW; the AppCJK faces stand in: docs/FONTS.md).
    #[test]
    fn a_dish_name_typed_in_chinese_japanese_or_korean_draws_on_screen() {
        let script = include_str!("ui_script.rs");
        let start = script.find("let WorldFonts = FontFamily{").expect("WorldFonts in ui_script.rs");
        let end = start + script[start..].find("\n    }").expect("end of WorldFonts");
        let data: Vec<Vec<u8>> = script[start..end]
            .lines()
            .filter_map(|line| line.split_once("crate_resource(\"self:")?.1.split_once('"').map(|(f, _)| f))
            .map(|f| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).unwrap())
            .collect();
        let faces: Vec<_> = data.iter().map(|d| rustybuzz::ttf_parser::Face::parse(d, 0).unwrap()).collect();
        for dish in [
            "宫保鸡丁", "麻婆豆腐", "北京烤鸭", "宮保雞丁", "炒飯", "蝦餃", "かつ丼", "天ぷら盛り合わせ",
            "ラーメン", "寿司", "김치찌개", "비빔밥", "불고기", "갈비탕", "拉麺", "刺身",
        ] {
            for c in dish.chars() {
                assert!(faces.iter().any(|f| f.glyph_index(c).is_some()), "{dish}: {c:?} has no glyph on screen");
            }
        }
    }

    /// An entity-template overlay would show its English in every language;
    /// an app's vertical words belong in its own `en` (translated above).
    #[test]
    fn template_overrides_stay_empty() {
        for tmpl in crate::entity_template::TEMPLATES {
            assert!(
                tmpl.label_overrides.is_empty(),
                "{}: move label_overrides into locale::en so every language translates them",
                tmpl.id
            );
        }
    }

    /// Buttons must never show snake_case keys to end users.
    #[test]
    fn english_chrome_never_returns_raw_keys() {
        const KEYS: &[&str] = &[
            // Nav labels — a missing English entry shows the raw key ("floor").
            "floor", "kitchen",
            "record_purchase",
            "add_expense",
            "refresh",
            "undo",
            "stock_minus",
            "stock_plus",
            "settle_cash",
            "settle_card",
            "buy_money_out",
            "sell_money_in",
            "language_currency",
            "nav_reports",
            "nav_settings",
            "nav_lock",
            "credit",
            "sales",
        ];
        for key in KEYS {
            let value = t("en", key);
            assert_ne!(value, *key, "English left {key} untranslated (button would show the key)");
            assert!(!value.contains('_'), "English {key} still looks like a code id: {value}");
        }
    }

    #[test]
    fn format_money_ex_european_comma() {
        // Germany writes the same euro as 1.234,50.
        assert_eq!(format_money_ex(123_450, "EUR", ",", "."), "€1.234,50");
        // Switzerland groups with an apostrophe and keeps the dot decimal.
        assert_eq!(format_money_ex(123_450, "CHF", ".", "'"), "CHF1'234.50");
        // France groups with a space; India keeps the plain default.
        assert_eq!(format_money_ex(123_450, "EUR", ",", " "), "€1 234,50");
        assert_eq!(format_money(123_450, "INR"), "₹1,234.50");
        // Zero-decimal and three-decimal currencies group the same way.
        assert_eq!(format_money_ex(1_234_567, "JPY", ".", ","), "¥1,234,567");
        assert_eq!(format_money_ex(1_234_567, "KWD", ",", "."), "د.ك1.234,567");
        // No grouping mark leaves the digits alone; negatives keep the sign.
        assert_eq!(format_money_ex(123_450, "USD", ".", ""), "$1234.50");
        assert_eq!(format_money_ex(-123_450, "USD", ".", ","), "-$1,234.50");
    }

    #[test]
    fn parse_major_accepts_comma_decimal() {
        // Both habits reach the same paise.
        assert_eq!(parse_major_input("13,5", "EUR").unwrap(), 1_350);
        assert_eq!(parse_major_input("13.5", "EUR").unwrap(), 1_350);
        assert_eq!(parse_major_input("1.234,50", "EUR").unwrap(), 123_450);
        assert_eq!(parse_major_input("1,234.50", "USD").unwrap(), 123_450);
        assert_eq!(parse_major_input("1 234,50", "EUR").unwrap(), 123_450);
        assert_eq!(parse_major_input("1'234.50", "CHF").unwrap(), 123_450);
        // A lone mark three digits from the end is grouping, not a decimal.
        assert_eq!(parse_major_input("1.234", "EUR").unwrap(), 123_400);
        assert_eq!(parse_major_input("1,234", "USD").unwrap(), 123_400);
        // …except where the currency really carries three decimals.
        assert_eq!(parse_major_input("1,234", "KWD").unwrap(), 1_234);
        // Plain input and errors are untouched.
        assert_eq!(parse_major_input("50", "INR").unwrap(), 5_000);
        assert_eq!(parse_major_input("-13,5", "EUR").unwrap(), -1_350);
        assert!(parse_major_input("  ", "INR").is_err());
        assert!(parse_major_input("12.3456", "INR").is_err());
        assert!(parse_major_input("abc", "INR").is_err());
    }

    #[test]
    fn percent_parses_and_prints_as_basis_points() {
        assert_eq!(parse_percent_bps("10").unwrap(), 1_000);
        assert_eq!(parse_percent_bps("12.5").unwrap(), 1_250);
        assert_eq!(parse_percent_bps("12,5 %").unwrap(), 1_250);
        assert_eq!(parse_percent_bps("   ").unwrap(), 0);
        assert!(parse_percent_bps("120").is_err());
        assert!(parse_percent_bps("-5").is_err());
        assert!(parse_percent_bps("ten").is_err());
        assert_eq!(format_percent_bps(1_250, "."), "12.5");
        assert_eq!(format_percent_bps(1_250, ","), "12,5");
        assert_eq!(format_percent_bps(0, "."), "");
    }

    #[test]
    fn major_input_round_trips_through_the_local_decimal_mark() {
        let text = format_major_input_ex(1_350, "EUR", ",");
        assert_eq!(text, "13,5");
        assert_eq!(parse_major_input(&text, "EUR").unwrap(), 1_350);
        assert_eq!(format_major_input(1_350, "EUR"), "13.5");
        assert_eq!(format_major_input_ex(5_000, "EUR", ","), "50");
    }
}
