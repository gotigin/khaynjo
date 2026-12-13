/**
 * Makepad home: signed-in chip → #authmenu → Account / Sign out menu, in the
 * page's language (the packs' `account` and `acct_sign_out`).
 * Does not replace the Login/EN nav chips (those stay in wasm).
 */
(function () {
  "use strict";

  var ACCOUNT =
    (typeof window !== "undefined" && window.__SITE_ACCOUNT_HREF__) || "/account";
  var MENU_ID = "site-auth-session-menu";

  // ---- The menu's words --------------------------------------------------
  // The packs' `account` and `acct_sign_out` (src/locale.rs EN, every
  // translations/<code>.tsv), staged as /i18n/<code>.tsv — the file the wasm
  // itself reads, so it is usually in the HTTP cache. The Makepad home has no
  // site-i18n.js to ask. English until the pack is here, and if it cannot be read.
  var WORDS_EN = { account: "Account", acct_sign_out: "Sign out" };
  var words = {}; // table language → { key: text } (the keys above)

  /** Languages that read another one's pack (as the wasm and lang-nav.js). */
  function tableOf(code) {
    switch (code) {
      case "pt-BR": return "pt";
      case "es-MX": return "es";
      case "yue": return "zh-Hant";
      case "gom": return "kok";
      default: return code;
    }
  }

  /** The language the page shows: lang-nav.js's choice, else `#l=`, else English. */
  function pageLang() {
    try {
      var nav = window.__SITE_LANG__;
      if (nav && typeof nav.current === "function") return nav.current() || "en";
    } catch (_) {}
    var hit = /(?:^|&)l=([A-Za-z-]+)/.exec((location.hash || "").replace(/^#/, ""));
    return hit ? hit[1] : "en";
  }

  function pageIsRtl(code) {
    try {
      var nav = window.__SITE_LANG__;
      if (nav && typeof nav.isRtl === "function") return !!nav.isRtl(code);
    } catch (_) {}
    return document.documentElement.dir === "rtl";
  }

  function parseWords(text) {
    var out = {};
    if (!text || /^\s*</.test(text)) return out; // an HTML fallback page is not a pack
    text.split("\n").forEach(function (line) {
      var tab = line.indexOf("\t");
      if (tab < 1) return;
      var key = line.slice(0, tab).trim();
      var value = line.slice(tab + 1).replace(/\r$/, "");
      // A scaffold row ("@@EN@@ …") is not a translation.
      if (WORDS_EN.hasOwnProperty(key) && value && value.indexOf("@@EN@@") !== 0) {
        out[key] = value;
      }
    });
    return out;
  }

  /** Load `code`'s words, then `done()` (also on failure: English stays). */
  function loadWords(code, done) {
    var table = tableOf(code);
    if (code === "en" || words[table]) {
      done();
      return;
    }
    try {
      fetch("/i18n/" + encodeURIComponent(table) + ".tsv", { cache: "default" })
        .then(function (r) { return r.ok ? r.text() : ""; })
        .then(function (text) {
          words[table] = parseWords(text);
          done();
        })
        .catch(done);
    } catch (_) {
      done();
    }
  }

  function word(key, code) {
    var pack = code === "en" ? null : words[tableOf(code)];
    return (pack && pack[key]) || WORDS_EN[key];
  }

  /** The open menu's words and direction in the page's language. */
  function paintMenu() {
    var host = document.getElementById(MENU_ID);
    if (!host) return;
    var code = pageLang();
    host.lang = code;
    host.dir = pageIsRtl(code) ? "rtl" : "ltr";
    var account = host.querySelector("[data-key=account]");
    var logout = host.querySelector("[data-key=acct_sign_out]");
    if (account) account.textContent = word("account", code);
    if (logout) logout.textContent = word("acct_sign_out", code);
  }

  /** Drop `authmenu` from the hash but keep the page's `l=` (language) and
   *  `auth=` (signed-in chip) segments: without `l=` the wasm read the next
   *  hash as English and the page switched language under the open menu. */
  function restoreAuthHashOnly() {
    var keep = (location.hash || "")
      .replace(/^#/, "")
      .split("&")
      .map(function (p) {
        return p.trim();
      })
      .filter(function (p) {
        return /^(auth|l)=/i.test(p);
      });
    var next = location.pathname + location.search + (keep.length ? "#" + keep.join("&") : "");
    try {
      history.replaceState(null, "", next);
    } catch (_) {}
  }

  function closeMenu() {
    var host = document.getElementById(MENU_ID);
    if (host && host.parentNode) host.parentNode.removeChild(host);
    document.removeEventListener("click", onDocClick, true);
    document.removeEventListener("keydown", onKey, true);
  }

  function onDocClick(e) {
    var host = document.getElementById(MENU_ID);
    if (!host) return;
    if (host.contains(e.target)) return;
    closeMenu();
  }

  function onKey(e) {
    if (e.key === "Escape") closeMenu();
  }

  function signOut() {
    var auth = window.__SITE_AUTH__;
    closeMenu();
    if (auth && typeof auth.signOut === "function") {
      auth.signOut().catch(function () {});
    }
  }

  function openMenu() {
    closeMenu();
    var host = document.createElement("div");
    host.id = MENU_ID;
    host.setAttribute("role", "menu");
    host.style.cssText =
      "position:fixed;top:56px;right:16px;z-index:2147483001;" +
      "min-width:10.5rem;padding:0.35rem;border-radius:0.55rem;" +
      "background:#111018;color:#f7f6fb;box-shadow:0 12px 40px rgba(0,0,0,.35);" +
      "font:600 0.9rem/1.3 system-ui,sans-serif,\"Gotigin Scripts\";";

    var account = document.createElement("a");
    account.href = ACCOUNT;
    account.role = "menuitem";
    account.setAttribute("data-key", "account");
    account.style.cssText =
      "display:block;padding:0.65rem 0.85rem;border-radius:0.4rem;color:inherit;text-decoration:none;";
    account.addEventListener("mouseenter", function () {
      account.style.background = "rgba(255,255,255,.1)";
    });
    account.addEventListener("mouseleave", function () {
      account.style.background = "transparent";
    });

    var logout = document.createElement("button");
    logout.type = "button";
    logout.role = "menuitem";
    logout.setAttribute("data-key", "acct_sign_out");
    logout.style.cssText =
      "display:block;width:100%;text-align:start;padding:0.65rem 0.85rem;" +
      "border:0;border-radius:0.4rem;background:transparent;color:inherit;" +
      "font:inherit;cursor:pointer;";
    logout.addEventListener("mouseenter", function () {
      logout.style.background = "rgba(255,255,255,.1)";
    });
    logout.addEventListener("mouseleave", function () {
      logout.style.background = "transparent";
    });
    logout.addEventListener("click", function (e) {
      e.preventDefault();
      signOut();
    });

    host.appendChild(account);
    host.appendChild(logout);
    document.body.appendChild(host);
    paintMenu();
    // English words until the pack is here (it is usually cached).
    loadWords(pageLang(), paintMenu);
    setTimeout(function () {
      document.addEventListener("click", onDocClick, true);
      document.addEventListener("keydown", onKey, true);
    }, 0);
  }

  function onHash() {
    var parts = (location.hash || "")
      .replace(/^#/, "")
      .split("&")
      .map(function (p) {
        return p.trim();
      })
      .filter(Boolean);
    if (parts.indexOf("authmenu") === -1) return;
    openMenu();
    restoreAuthHashOnly();
  }

  function start() {
    window.__SITE_OPEN_AUTH_MENU__ = openMenu;
    // Fetch the words before the menu is first opened, and again when the
    // visitor picks another language (lang-nav.js).
    loadWords(pageLang(), function () {});
    window.addEventListener("gotigin:lang", function () {
      loadWords(pageLang(), paintMenu);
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
