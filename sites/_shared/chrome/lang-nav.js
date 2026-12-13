/**
 * Site language button — full 115-language catalogue (same list as the Kumkaj sites).
 *
 * Picking a language really changes the page:
 * - stores it (localStorage "gotigin.site.lang") and sets html lang + dir;
 * - writes `#l=<code>` into the URL hash (other segments such as `auth=`
 *   stay) and fires hashchange: the Makepad wasm reads `l=` and fetches
 *   `/i18n/<code>.tsv` (no web-sys on the wasm side);
 * - dispatches "gotigin:lang" ({ lang, meta }): site-i18n.js repaints the
 *   HTML pages (account, shop) from the same packs.
 * A link that already carries `#l=hi` wins over the stored choice; a first
 * visit with neither follows the browser's languages (`hi-IN` → hi).
 * Canonical file: sites/_shared/chrome/lang-nav.js, copied into every site's
 * static/js/ by scripts/sync-site-i18n.sh — do not edit the copies.
 */
(function () {
  "use strict";

  var KEY = "gotigin.site.lang";
  // This script's own URL, read while it runs (`currentScript` is null
  // later): the picker's stylesheet is served beside it.
  var SELF = (document.currentScript && document.currentScript.src) || "";
  var LANGS = [{"code": "en", "en": "English", "label": "English", "region": "World"}, {"code": "hi", "en": "Hindi", "label": "हिन्दी", "region": "India"}, {"code": "bn", "en": "Bengali", "label": "বাংলা", "region": "India"}, {"code": "te", "en": "Telugu", "label": "తెలుగు", "region": "India"}, {"code": "mr", "en": "Marathi", "label": "मराठी", "region": "India"}, {"code": "ta", "en": "Tamil", "label": "தமிழ்", "region": "India"}, {"code": "ur", "en": "Urdu", "label": "اردو", "region": "India"}, {"code": "gu", "en": "Gujarati", "label": "ગુજરાતી", "region": "India"}, {"code": "kn", "en": "Kannada", "label": "ಕನ್ನಡ", "region": "India"}, {"code": "ml", "en": "Malayalam", "label": "മലയാളം", "region": "India"}, {"code": "or", "en": "Odia", "label": "ଓଡ଼ିଆ", "region": "India"}, {"code": "pa", "en": "Punjabi", "label": "ਪੰਜਾਬੀ", "region": "India"}, {"code": "as", "en": "Assamese", "label": "অসমীয়া", "region": "India"}, {"code": "mai", "en": "Maithili", "label": "मैथिली", "region": "India"}, {"code": "sa", "en": "Sanskrit", "label": "संस्कृतम्", "region": "India"}, {"code": "ks", "en": "Kashmiri", "label": "كٲشُر", "region": "India"}, {"code": "ne", "en": "Nepali", "label": "नेपाली", "region": "India"}, {"code": "sd", "en": "Sindhi", "label": "سنڌي", "region": "India"}, {"code": "kok", "en": "Konkani", "label": "कोंकणी", "region": "India"}, {"code": "doi", "en": "Dogri", "label": "डोगरी", "region": "India"}, {"code": "mni", "en": "Manipuri", "label": "ꯃꯤꯇꯩꯂꯣꯟ", "region": "India"}, {"code": "sat", "en": "Santali", "label": "ᱥᱟᱱᱛᱟᱲᱤ", "region": "India"}, {"code": "brx", "en": "Bodo", "label": "बर'", "region": "India"}, {"code": "bho", "en": "Bhojpuri", "label": "भोजपुरी", "region": "India"}, {"code": "awa", "en": "Awadhi", "label": "अवधी", "region": "India"}, {"code": "mag", "en": "Magahi", "label": "मगही", "region": "India"}, {"code": "hne", "en": "Chhattisgarhi", "label": "छत्तीसगढ़ी", "region": "India"}, {"code": "raj", "en": "Rajasthani", "label": "राजस्थानी", "region": "India"}, {"code": "tcy", "en": "Tulu", "label": "ತುಳು", "region": "India"}, {"code": "trp", "en": "Kokborok", "label": "ককবরক", "region": "India"}, {"code": "lus", "en": "Mizo", "label": "Mizo ṭawng", "region": "India"}, {"code": "kha", "en": "Khasi", "label": "Khasi", "region": "India"}, {"code": "gom", "en": "Goan Konkani", "label": "गोंयची कोंकणी", "region": "India"}, {"code": "bo", "en": "Tibetan", "label": "བོད་སྐད་", "region": "India"}, {"code": "si", "en": "Sinhala", "label": "සිංහල", "region": "South Asia"}, {"code": "dv", "en": "Dhivehi", "label": "ދިވެހި", "region": "South Asia"}, {"code": "ps", "en": "Pashto", "label": "پښتو", "region": "South Asia"}, {"code": "fa", "en": "Persian", "label": "فارسی", "region": "Middle East"}, {"code": "zh", "en": "Chinese (Simplified)", "label": "中文", "region": "East Asia"}, {"code": "zh-Hant", "en": "Chinese (Traditional)", "label": "繁體中文", "region": "East Asia"}, {"code": "yue", "en": "Cantonese", "label": "粵語", "region": "East Asia"}, {"code": "ja", "en": "Japanese", "label": "日本語", "region": "East Asia"}, {"code": "ko", "en": "Korean", "label": "한국어", "region": "East Asia"}, {"code": "vi", "en": "Vietnamese", "label": "Tiếng Việt", "region": "Southeast Asia"}, {"code": "th", "en": "Thai", "label": "ไทย", "region": "Southeast Asia"}, {"code": "id", "en": "Indonesian", "label": "Bahasa Indonesia", "region": "Southeast Asia"}, {"code": "ms", "en": "Malay", "label": "Bahasa Melayu", "region": "Southeast Asia"}, {"code": "fil", "en": "Filipino", "label": "Filipino", "region": "Southeast Asia"}, {"code": "my", "en": "Burmese", "label": "မြန်မာ", "region": "Southeast Asia"}, {"code": "km", "en": "Khmer", "label": "ខ្មែរ", "region": "Southeast Asia"}, {"code": "lo", "en": "Lao", "label": "ລາວ", "region": "Southeast Asia"}, {"code": "ar", "en": "Arabic", "label": "العربية", "region": "Middle East"}, {"code": "he", "en": "Hebrew", "label": "עברית", "region": "Middle East"}, {"code": "tr", "en": "Turkish", "label": "Türkçe", "region": "Middle East"}, {"code": "az", "en": "Azerbaijani", "label": "Azərbaycan", "region": "Central Asia"}, {"code": "kk", "en": "Kazakh", "label": "Қазақша", "region": "Central Asia"}, {"code": "uz", "en": "Uzbek", "label": "Oʻzbekcha", "region": "Central Asia"}, {"code": "ky", "en": "Kyrgyz", "label": "Кыргызча", "region": "Central Asia"}, {"code": "tg", "en": "Tajik", "label": "Тоҷикӣ", "region": "Central Asia"}, {"code": "tk", "en": "Turkmen", "label": "Türkmençe", "region": "Central Asia"}, {"code": "mn", "en": "Mongolian", "label": "Монгол", "region": "East Asia"}, {"code": "es", "en": "Spanish", "label": "Español", "region": "Europe"}, {"code": "fr", "en": "French", "label": "Français", "region": "Europe"}, {"code": "pt", "en": "Portuguese", "label": "Português", "region": "Europe"}, {"code": "de", "en": "German", "label": "Deutsch", "region": "Europe"}, {"code": "it", "en": "Italian", "label": "Italiano", "region": "Europe"}, {"code": "ru", "en": "Russian", "label": "Русский", "region": "Europe"}, {"code": "uk", "en": "Ukrainian", "label": "Українська", "region": "Europe"}, {"code": "pl", "en": "Polish", "label": "Polski", "region": "Europe"}, {"code": "nl", "en": "Dutch", "label": "Nederlands", "region": "Europe"}, {"code": "ro", "en": "Romanian", "label": "Română", "region": "Europe"}, {"code": "hu", "en": "Hungarian", "label": "Magyar", "region": "Europe"}, {"code": "cs", "en": "Czech", "label": "Čeština", "region": "Europe"}, {"code": "sk", "en": "Slovak", "label": "Slovenčina", "region": "Europe"}, {"code": "bg", "en": "Bulgarian", "label": "Български", "region": "Europe"}, {"code": "sr", "en": "Serbian", "label": "Српски", "region": "Europe"}, {"code": "hr", "en": "Croatian", "label": "Hrvatski", "region": "Europe"}, {"code": "bs", "en": "Bosnian", "label": "Bosanski", "region": "Europe"}, {"code": "sl", "en": "Slovenian", "label": "Slovenščina", "region": "Europe"}, {"code": "el", "en": "Greek", "label": "Ελληνικά", "region": "Europe"}, {"code": "sv", "en": "Swedish", "label": "Svenska", "region": "Europe"}, {"code": "no", "en": "Norwegian", "label": "Norsk", "region": "Europe"}, {"code": "da", "en": "Danish", "label": "Dansk", "region": "Europe"}, {"code": "fi", "en": "Finnish", "label": "Suomi", "region": "Europe"}, {"code": "is", "en": "Icelandic", "label": "Íslenska", "region": "Europe"}, {"code": "ga", "en": "Irish", "label": "Gaeilge", "region": "Europe"}, {"code": "cy", "en": "Welsh", "label": "Cymraeg", "region": "Europe"}, {"code": "ca", "en": "Catalan", "label": "Català", "region": "Europe"}, {"code": "eu", "en": "Basque", "label": "Euskara", "region": "Europe"}, {"code": "gl", "en": "Galician", "label": "Galego", "region": "Europe"}, {"code": "lt", "en": "Lithuanian", "label": "Lietuvių", "region": "Europe"}, {"code": "lv", "en": "Latvian", "label": "Latviešu", "region": "Europe"}, {"code": "et", "en": "Estonian", "label": "Eesti", "region": "Europe"}, {"code": "mt", "en": "Maltese", "label": "Malti", "region": "Europe"}, {"code": "sq", "en": "Albanian", "label": "Shqip", "region": "Europe"}, {"code": "mk", "en": "Macedonian", "label": "Македонски", "region": "Europe"}, {"code": "be", "en": "Belarusian", "label": "Беларуская", "region": "Europe"}, {"code": "ka", "en": "Georgian", "label": "ქართული", "region": "Europe"}, {"code": "hy", "en": "Armenian", "label": "Հայերեն", "region": "Europe"}, {"code": "sw", "en": "Swahili", "label": "Kiswahili", "region": "Africa"}, {"code": "am", "en": "Amharic", "label": "አማርኛ", "region": "Africa"}, {"code": "ha", "en": "Hausa", "label": "Hausa", "region": "Africa"}, {"code": "yo", "en": "Yoruba", "label": "Yorùbá", "region": "Africa"}, {"code": "ig", "en": "Igbo", "label": "Igbo", "region": "Africa"}, {"code": "zu", "en": "Zulu", "label": "isiZulu", "region": "Africa"}, {"code": "xh", "en": "Xhosa", "label": "isiXhosa", "region": "Africa"}, {"code": "af", "en": "Afrikaans", "label": "Afrikaans", "region": "Africa"}, {"code": "so", "en": "Somali", "label": "Soomaali", "region": "Africa"}, {"code": "rw", "en": "Kinyarwanda", "label": "Ikinyarwanda", "region": "Africa"}, {"code": "mg", "en": "Malagasy", "label": "Malagasy", "region": "Africa"}, {"code": "pt-BR", "en": "Portuguese (Brazil)", "label": "Português (Brasil)", "region": "Americas"}, {"code": "es-MX", "en": "Spanish (Mexico)", "label": "Español (México)", "region": "Americas"}, {"code": "ht", "en": "Haitian Creole", "label": "Kreyòl ayisyen", "region": "Americas"}, {"code": "qu", "en": "Quechua", "label": "Runa Simi", "region": "Americas"}, {"code": "gn", "en": "Guarani", "label": "Avañe'ẽ", "region": "Americas"}];
  var RTL = ["ar", "ur", "fa", "he", "dv", "ps", "sd", "ks", "yi", "ckb", "ug"];

  function isRtl(code) {
    var primary = String(code || "en").split(/[-_]/)[0].toLowerCase();
    return RTL.indexOf(primary) !== -1;
  }

  function known(code) {
    return LANGS.some(function (l) { return l.code === code; });
  }

  /** Hash segments except the ones named (`l`, `lang`, …). */
  function hashParts(drop) {
    return String(location.hash || "")
      .replace(/^#/, "")
      .split("&")
      .map(function (p) { return p.trim(); })
      .filter(function (p) {
        if (!p) return false;
        var name = p.split("=")[0].toLowerCase();
        return drop.indexOf(name) === -1;
      });
  }

  function hashLang() {
    var parts = String(location.hash || "").replace(/^#/, "").split("&");
    for (var i = 0; i < parts.length; i++) {
      var m = /^l=(.+)$/i.exec(parts[i].trim());
      if (!m) continue;
      var raw = m[1];
      try {
        raw = decodeURIComponent(raw);
      } catch (_) {} // a broken escape (`#l=%E0`) matches no language
      var hit = LANGS.find(function (l) { return l.code.toLowerCase() === raw.toLowerCase(); });
      if (hit) return hit.code;
    }
    return null;
  }

  /** Put `l=<code>` in the hash (English: no `l=`) and tell the wasm. */
  function syncLangHash(code) {
    var parts = hashParts(["l"]);
    if (code !== "en") parts.push("l=" + code);
    var body = parts.join("&");
    var next = body ? "#" + body : "";
    if ((location.hash || "") === next) return;
    try {
      // No history entry per language change; Makepad listens to hashchange.
      history.replaceState(null, "", location.pathname + location.search + next);
      try {
        window.dispatchEvent(new HashChangeEvent("hashchange"));
      } catch (__) {
        try {
          window.dispatchEvent(new Event("hashchange"));
        } catch (___) {}
      }
    } catch (_) {}
  }

  /** Catalogue language for a BCP 47 tag (`hi-IN` → hi, `pt-BR` → pt-BR,
   *  `zh-TW` → zh-Hant), or null. */
  function catalogueCode(tag) {
    var lower = String(tag || "").replace(/_/g, "-").toLowerCase();
    if (!lower) return null;
    var exact = LANGS.find(function (l) { return l.code.toLowerCase() === lower; });
    if (exact) return exact.code;
    var parts = lower.split("-");
    if (parts[0] === "zh" && known("zh-Hant") &&
        (parts.indexOf("hant") !== -1 || /^(tw|hk|mo)$/.test(parts[parts.length - 1]))) {
      return "zh-Hant";
    }
    var primary = LANGS.find(function (l) { return l.code.toLowerCase() === parts[0]; });
    return primary ? primary.code : null;
  }

  /**
   * First catalogue language among the browser's own (navigator.languages).
   * Without it a phone set to Hindi got the English page with no visible way
   * out (the Makepad top bar has no room for the language chip at phone
   * widths, and the HTML pages had no picker).
   */
  function browserLang() {
    try {
      var list = navigator.languages && navigator.languages.length
        ? navigator.languages
        : [navigator.language];
      for (var i = 0; i < list.length; i++) {
        var hit = catalogueCode(list[i]);
        if (hit) return hit;
      }
    } catch (_) {}
    return null;
  }

  // The language this page last applied: English has no `l=` in the hash,
  // and where localStorage is blocked the browser's language must not take
  // an explicit English choice back.
  var chosen = null;

  function current() {
    var fromHash = hashLang();
    if (fromHash) return fromHash;
    if (chosen) return chosen;
    try {
      var v = localStorage.getItem(KEY);
      if (v && LANGS.some(function (l) { return l.code === v; })) return v;
    } catch (_) {}
    var fromBrowser = browserLang();
    if (fromBrowser) return fromBrowser;
    var html = (document.documentElement.lang || "en").replace("_", "-");
    if (LANGS.some(function (l) { return l.code === html; })) return html;
    var primary = html.split("-")[0];
    var hit = LANGS.find(function (l) { return l.code === primary; });
    return hit ? hit.code : "en";
  }

  function metaFor(code) {
    return LANGS.find(function (l) { return l.code === code; }) || LANGS[0];
  }

  function apply(code) {
    var meta = metaFor(code);
    chosen = meta.code;
    document.documentElement.lang = meta.code;
    document.documentElement.dir = isRtl(meta.code) ? "rtl" : "ltr";
    try {
      localStorage.setItem(KEY, meta.code);
    } catch (_) {}
    syncLangHash(meta.code);
    try {
      window.dispatchEvent(
        new CustomEvent("gotigin:lang", { detail: { lang: meta.code, meta: meta } })
      );
    } catch (_) {}
  }

  function isAccountPath() {
    var p = (location.pathname || "").replace(/\/+$/, "") || "/";
    return p === "/account" || /\/account$/.test(p);
  }

  function navSlot(elNode) {
    if (!elNode) return null;
    return elNode.closest && (elNode.closest(".topnav") || elNode.closest(".topbar"));
  }

  function mountRoot() {
    var existing = document.getElementById("site-lang-chrome");
    if (existing && navSlot(existing)) return existing;
    if (existing) existing.textContent = "";
    var dead = document.getElementById("site-auth-chrome-overlay");
    if (dead && dead.parentNode) dead.parentNode.removeChild(dead);
    return null;
  }

  var pickerOpen = false;
  var focusGuard = null;

  /** Makepad web keyboard sink: full canvas + hidden .cx_webgl_textinput. */
  function makepadKeySinks() {
    return Array.prototype.slice.call(
      document.querySelectorAll("canvas, textarea.cx_webgl_textinput")
    );
  }

  function releaseMakepadKeyboard() {
    makepadKeySinks().forEach(function (el) {
      try {
        el.blur();
      } catch (_) {}
      if (el.dataset.siteLangTab == null) {
        el.dataset.siteLangTab =
          el.hasAttribute("tabindex") ? el.getAttribute("tabindex") : "__none__";
      }
      el.setAttribute("tabindex", "-1");
      if (el.tagName === "TEXTAREA") {
        if (el.dataset.siteLangRo == null) {
          el.dataset.siteLangRo = el.readOnly ? "1" : "0";
        }
        el.readOnly = true;
        el.blur();
      }
    });
    try {
      var ae = document.activeElement;
      if (
        ae &&
        (ae.tagName === "CANVAS" ||
          (ae.tagName === "TEXTAREA" &&
            ae.classList &&
            ae.classList.contains("cx_webgl_textinput")))
      ) {
        ae.blur();
      }
    } catch (_) {}
  }

  function restoreMakepadKeyboard() {
    makepadKeySinks().forEach(function (el) {
      var prev = el.dataset.siteLangTab;
      if (prev != null) {
        if (prev === "__none__") el.removeAttribute("tabindex");
        else el.setAttribute("tabindex", prev);
        delete el.dataset.siteLangTab;
      }
      if (el.tagName === "TEXTAREA" && el.dataset.siteLangRo != null) {
        el.readOnly = el.dataset.siteLangRo === "1";
        delete el.dataset.siteLangRo;
      }
    });
  }

  function activeSearch() {
    var pop = document.querySelector(".site-lang-pop:not([hidden])");
    return pop ? pop.querySelector(".site-lang-search") : null;
  }

  function focusSearchHard(search) {
    if (!search) return;
    releaseMakepadKeyboard();
    try {
      search.focus({ preventScroll: true });
    } catch (_) {
      try {
        search.focus();
      } catch (__) {}
    }
  }

  function activeElementIsMakepadSinkOrEmpty() {
    var ae = document.activeElement;
    if (!ae || ae === document.body || ae === document.documentElement) return true;
    if (ae.tagName === "CANVAS") return true;
    if (
      ae.tagName === "TEXTAREA" &&
      ae.classList &&
      ae.classList.contains("cx_webgl_textinput")
    ) {
      return true;
    }
    return false;
  }

  function armFocusGuard(search) {
    if (focusGuard) {
      clearInterval(focusGuard);
      focusGuard = null;
    }
    if (!search) return;
    // Keep reclaiming focus for the whole time the picker is open — Makepad
    // recreates / refocuses .cx_webgl_textinput after the first couple seconds.
    focusGuard = setInterval(function () {
      if (!pickerOpen) {
        clearInterval(focusGuard);
        focusGuard = null;
        return;
      }
      var live = activeSearch() || search;
      if (!live || live.isConnected === false) return;
      if (document.activeElement !== live && activeElementIsMakepadSinkOrEmpty()) {
        focusSearchHard(live);
      }
    }, 250);
  }

  function closeAllPops() {
    pickerOpen = false;
    if (focusGuard) {
      clearInterval(focusGuard);
      focusGuard = null;
    }
    restoreMakepadKeyboard();
    document.querySelectorAll(".site-lang-pop").forEach(function (m) {
      m.hidden = true;
    });
    document.querySelectorAll(".site-lang-btn").forEach(function (b) {
      b.setAttribute("aria-expanded", "false");
    });
    var floatHost = document.getElementById("site-lang-float");
    if (floatHost) floatHost.hidden = true;
  }

  function keepInside(ev) {
    ev.stopPropagation();
  }

  /**
   * The picker shows every language by its own name, and the account / shop
   * pages are written in the chosen language, with the browser's fonts. Three
   * scripts are missing from many phones and older desktops — Ol Chiki
   * (Santali), Meetei Mayek (Manipuri) and Thaana (Dhivehi) — so a small
   * face for each (15-27 KB, /fonts/, from sites/_shared/chrome/fonts) is
   * offered last in the font stack: `local()` first, so a device that has the
   * Noto face never downloads it, and `unicode-range`, so a page without the
   * script never asks for it. Everything else the system draws.
   */
  function ensureScriptFonts() {
    if (document.getElementById("gotigin-script-fonts")) return;
    var face = function (file, local, range) {
      return '@font-face{font-family:"Gotigin Scripts";font-display:swap;' +
        'src:local("' + local + '"),url("/fonts/' + file + '") format("truetype");' +
        "unicode-range:" + range + ";}";
    };
    var style = document.createElement("style");
    style.id = "gotigin-script-fonts";
    style.textContent =
      face("NotoSansOlChiki-Regular.ttf", "Noto Sans Ol Chiki", "U+1C50-1C7F") +
      face("NotoSansMeeteiMayek-Regular.ttf", "Noto Sans Meetei Mayek", "U+AAE0-AAFF,U+ABC0-ABFF") +
      face("NotoSansThaana-Regular.ttf", "Noto Sans Thaana", "U+0780-07BF") +
      ".site-lang-chrome,.site-lang-pop,.shop-main,.account-main{" +
      'font-family:system-ui,sans-serif,"Gotigin Scripts";}';
    (document.head || document.documentElement).appendChild(style);
  }

  /**
   * The picker's look is css/auth-nav.css. The Makepad home and the product
   * shops link it; a page that does not (/account, kumkaj.com's /shop) showed
   * `#lang` as a bare list at the foot of the page. So the script links the
   * file served beside it (same `?v=`) and runs `then` once it has loaded —
   * or failed, or after 3 s: an unstyled picker still works.
   */
  function ensureChromeCss(then) {
    var links = document.querySelectorAll('link[rel~="stylesheet"]');
    for (var i = 0; i < links.length; i++) {
      if (/\/auth-nav\.css([?#]|$)/.test(links[i].getAttribute("href") || "")) {
        then();
        return;
      }
    }
    var at = /\/js\/lang-nav\.js(\?[^#]*)?(#.*)?$/;
    var link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = at.test(SELF) ? SELF.replace(at, "/css/auth-nav.css$1") : "/css/auth-nav.css";
    var done = false;
    var go = function () {
      if (done) return;
      done = true;
      then();
    };
    link.onload = go;
    link.onerror = go;
    setTimeout(go, 3000);
    (document.head || document.documentElement).appendChild(link);
  }

  var styled = false;
  var whenStyledQueue = [];
  function whenStyled(fn) {
    if (styled) fn();
    else whenStyledQueue.push(fn);
  }

  // ---- The picker's own words --------------------------------------------
  // English below; every site's src/locale.rs EN carries the same keys and
  // translations/<code>.tsv their words, staged as /i18n/<code>.tsv — the
  // file the page itself reads. The Makepad home has no site-i18n.js, so the
  // picker fetches the pack when it opens (the wasm's own fetch of that file
  // is in the HTTP cache by then); on the HTML pages it asks site-i18n.js.
  var WORDS_EN = {
    lang_search_placeholder: "Search {n} languages…",
    lang_search_label: "Search languages",
    lang_no_match: "No match"
  };
  var words = {}; // table language → { key: text } (the keys above)

  /** Languages that read another one's pack (as site-i18n.js / the wasm). */
  function tableOf(code) {
    switch (code) {
      case "pt-BR": return "pt";
      case "es-MX": return "es";
      case "yue": return "zh-Hant";
      case "gom": return "kok";
      default: return code;
    }
  }

  function pickWords(pack) {
    var out = {};
    Object.keys(WORDS_EN).forEach(function (k) {
      var v = pack && pack[k];
      // A scaffold row ("@@EN@@ …") is not a translation.
      if (typeof v === "string" && v && v.indexOf("@@EN@@") !== 0) out[k] = v;
    });
    return out;
  }

  function parseWords(text) {
    var pack = {};
    if (!text || /^\s*</.test(text)) return pack; // an HTML fallback page is not a pack
    text.split("\n").forEach(function (line) {
      var tab = line.indexOf("\t");
      if (tab < 1) return;
      var key = line.slice(0, tab).trim();
      if (WORDS_EN.hasOwnProperty(key)) pack[key] = line.slice(tab + 1).replace(/\r$/, "");
    });
    return pickWords(pack);
  }

  /** Load `code`'s words, then `done()` (also on failure: English stays). */
  function loadWords(code, done) {
    var table = tableOf(code);
    if (code === "en" || words[table]) {
      done();
      return;
    }
    var keep = function (pack) {
      words[table] = pack;
      done();
    };
    try {
      var i18n = window.__SITE_I18N__;
      if (i18n && typeof i18n.load === "function") {
        i18n.load(code).then(function (pack) { keep(pickWords(pack)); }, done);
        return;
      }
      fetch("/i18n/" + encodeURIComponent(table) + ".tsv", { cache: "default" })
        .then(function (r) { return r.ok ? r.text() : ""; })
        .then(function (text) { keep(parseWords(text)); })
        .catch(done);
    } catch (_) {
      done();
    }
  }

  /** The picker's `key` text in `code` (English until its pack is here). */
  function word(key, code) {
    var pack = code === "en" ? null : words[tableOf(code)];
    var own = pack && pack[key];
    var text = (own || WORDS_EN[key]).replace("{n}", String(LANGS.length));
    // English on a right-to-left page: isolate it, or its trailing "…" is
    // drawn at the left end ("…Search 115 languages").
    if (!own && isRtl(code)) text = "\u2066" + text + "\u2069";
    return text;
  }

  function paint(root) {
    ensureScriptFonts();
    root.textContent = "";
    root.className = "site-lang-chrome";
    var code = current();
    var meta = metaFor(code);

    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "site-lang-btn";
    btn.setAttribute("aria-haspopup", "listbox");
    btn.setAttribute("aria-expanded", "false");
    btn.textContent = meta.code.toUpperCase();
    // Native name and English name; the count is in the search placeholder.
    btn.title = meta.label === meta.en ? meta.label : meta.label + " — " + meta.en;

    var pop = document.createElement("div");
    pop.className = "site-lang-pop";
    pop.hidden = true;

    var search = document.createElement("input");
    search.type = "search";
    search.className = "site-lang-search";
    search.autocomplete = "off";
    search.autocapitalize = "off";
    search.spellcheck = false;
    pop.appendChild(search);

    var menu = document.createElement("ul");
    menu.className = "site-lang-menu";
    menu.setAttribute("role", "listbox");
    pop.appendChild(menu);

    function fill(filter) {
      menu.textContent = "";
      var q = (filter || "").trim().toLowerCase();
      var n = 0;
      LANGS.forEach(function (l) {
        if (q) {
          var hay = (l.code + " " + l.en + " " + l.label + " " + l.region).toLowerCase();
          if (hay.indexOf(q) === -1) return;
        }
        n += 1;
        var li = document.createElement("li");
        li.setAttribute("role", "option");
        li.dataset.code = l.code;
        var native = document.createElement("span");
        native.className = "site-lang-native";
        native.textContent = l.label;
        // Each name in its own direction: "Chinese (Traditional)" on a
        // right-to-left page otherwise reads "(Chinese (Traditional".
        native.dir = "auto";
        var en = document.createElement("span");
        en.className = "site-lang-en";
        en.textContent = l.en;
        en.dir = "auto";
        li.appendChild(native);
        li.appendChild(en);
        if (l.code === code) li.setAttribute("aria-selected", "true");
        li.addEventListener("mousedown", keepInside);
        li.addEventListener("click", function (ev) {
          keepInside(ev);
          apply(l.code);
          closeAllPops();
          // Re-paint only the in-nav chrome (not the float host).
          if (root.id !== "site-lang-float") paint(root);
          else {
            var slot = mountRoot();
            if (slot) paint(slot);
          }
        });
        menu.appendChild(li);
      });
      if (!n) {
        var empty = document.createElement("li");
        empty.className = "site-lang-empty";
        empty.textContent = word("lang_no_match", code);
        menu.appendChild(empty);
      }
    }

    fill("");
    search.addEventListener("input", function () {
      fill(search.value);
    });
    ["click", "mousedown", "mouseup", "pointerdown", "pointerup", "touchstart"].forEach(
      function (type) {
        search.addEventListener(type, keepInside);
        pop.addEventListener(type, keepInside);
      }
    );
    search.addEventListener("keydown", keepInside);
    search.addEventListener("keyup", keepInside);
    search.addEventListener("keypress", keepInside);

    btn.addEventListener("click", function (ev) {
      keepInside(ev);
      var open = pop.hidden;
      if (open) {
        pickerOpen = true;
        pop.hidden = false;
        btn.setAttribute("aria-expanded", "true");
        search.value = "";
        fill("");
        focusSearchHard(search);
        armFocusGuard(search);
      } else {
        closeAllPops();
      }
    });

    /** Placeholder, label and empty state in the shown language. */
    function setWords() {
      search.placeholder = word("lang_search_placeholder", code);
      search.setAttribute("aria-label", word("lang_search_label", code));
      var empty = menu.querySelector(".site-lang-empty");
      if (empty) empty.textContent = word("lang_no_match", code);
    }
    setWords();
    loadWords(code, setWords);

    root.appendChild(btn);
    root.appendChild(pop);
  }

  if (!window.__SITE_LANG_DOC_BOUND__) {
    window.__SITE_LANG_DOC_BOUND__ = true;
    document.addEventListener(
      "click",
      function (ev) {
        var t = ev.target;
        if (
          t &&
          t.closest &&
          t.closest(".site-lang-pop, .site-lang-btn, .site-lang-chrome, #site-lang-float")
        ) {
          return;
        }
        closeAllPops();
      },
      true
    );
    // While the picker is open, keep keys on the search field. Makepad's hidden
    // .cx_webgl_textinput steals focus and would eat keystrokes otherwise.
    document.addEventListener(
      "keydown",
      function (ev) {
        if (!pickerOpen) return;
        var search = activeSearch();
        if (!search) return;
        var hadSearchFocus = document.activeElement === search;
        if (!hadSearchFocus) focusSearchHard(search);
        if (ev.key === "Escape") {
          closeAllPops();
          ev.preventDefault();
          ev.stopPropagation();
          ev.stopImmediatePropagation();
          return;
        }
        // Native input path — stop Makepad from also seeing the key.
        if (hadSearchFocus) {
          ev.stopPropagation();
          return;
        }
        // Focus was elsewhere (usually .cx_webgl_textinput): insert ourselves.
        if (ev.key && ev.key.length === 1 && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
          search.value += ev.key;
          try {
            search.dispatchEvent(new Event("input", { bubbles: true }));
          } catch (_) {}
          ev.preventDefault();
          ev.stopPropagation();
          ev.stopImmediatePropagation();
        } else if (ev.key === "Backspace") {
          search.value = search.value.slice(0, -1);
          try {
            search.dispatchEvent(new Event("input", { bubbles: true }));
          } catch (_) {}
          ev.preventDefault();
          ev.stopPropagation();
          ev.stopImmediatePropagation();
        }
      },
      true
    );
  }

  /** Full 115-lang menu for Makepad EN nav chip (hash #lang) or HTML topnav slot. */
  function openPicker() {
    whenStyled(openPickerNow);
  }

  function openPickerNow() {
    // A page with its own language button (shop, account) opens that one,
    // anchored to it; the float is for the Makepad home's chip.
    var slot = mountRoot();
    var own = slot && slot.querySelector(".site-lang-btn");
    if (own) {
      if (own.getAttribute("aria-expanded") !== "true") own.click();
      return;
    }
    var host = document.getElementById("site-lang-float");
    if (!host) {
      host = document.createElement("div");
      host.id = "site-lang-float";
      host.className = "site-lang-chrome site-lang-chrome--float";
      document.body.appendChild(host);
    }
    host.hidden = false;
    paint(host);
    var pop = host.querySelector(".site-lang-pop");
    var btn = host.querySelector(".site-lang-btn");
    // Hide the duplicate EN button — Makepad already shows EN in the topbar.
    if (btn) {
      btn.style.display = "none";
      btn.setAttribute("aria-expanded", "true");
    }
    if (pop) {
      pop.hidden = false;
      pickerOpen = true;
      var search = pop.querySelector(".site-lang-search");
      if (search) {
        search.value = "";
        try {
          search.dispatchEvent(new Event("input", { bubbles: true }));
        } catch (_) {}
        focusSearchHard(search);
        armFocusGuard(search);
      }
    }
  }

  function onHash() {
    // `#lang` opens the picker (Makepad EN chip); `l=` and `auth=` stay.
    var parts = String(location.hash || "")
      .replace(/^#/, "")
      .split("&")
      .map(function (p) {
        return p.trim();
      })
      .filter(Boolean);
    if (parts.indexOf("lang") !== -1) {
      openPicker();
      var rest = hashParts(["lang"]).join("&");
      try {
        history.replaceState(
          null,
          "",
          location.pathname + location.search + (rest ? "#" + rest : "")
        );
      } catch (_) {}
    }
    // A hand-edited or shared `#l=` link: follow it.
    var fromHash = hashLang();
    if (fromHash && fromHash !== (document.documentElement.lang || "en")) {
      apply(fromHash);
    }
  }

  function start() {
    window.__SITE_LANG__ = { current: current, apply: apply, isRtl: isRtl, langs: LANGS };
    // Before the first translated paint, also on pages with no picker.
    ensureScriptFonts();
    apply(current());
    window.__SITE_OPEN_LANG__ = openPicker;
    ensureChromeCss(function () {
      styled = true;
      whenStyledQueue.splice(0).forEach(function (fn) {
        try {
          fn();
        } catch (_) {}
      });
    });
    whenStyled(function () {
      var root = mountRoot();
      if (root) paint(root);
    });
    onHash();
    window.addEventListener("hashchange", onHash);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", start);
  } else {
    start();
  }
})();
