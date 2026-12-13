// Rewrite absolute production hrefs to this machine's preview ports on local pages only.
// Copied to each site's static/js/local-links.js (plain IIFE — no build). Uses the same
// fail-closed idea as dev-mode.js: anything that is not a known production host is local.
(function () {
  const PORTS = {
    "kumkaj.com": 8010,
    "moklanjo.com": 8011,
    "khaynjo.com": 8012,
    "kirano.shop": 8013,
    "tabiyat.shop": 8014,
    "wadhu.com": 8020,
    "gotigin.com": 8030,
    "ghalbol.com": 8080,
  };

  function normalizeHost(host) {
    return String(host || "")
      .trim()
      .toLowerCase()
      .replace(/^\[|\]$/g, "")
      .replace(/\.$/, "");
  }

  function isProductionHost(host) {
    const h = normalizeHost(host);
    if (!h) return false;
    for (const d of Object.keys(PORTS)) {
      if (h === d || h === "www." + d) return true;
    }
    return /\.(web\.app|firebaseapp\.com)$/.test(h);
  }

  function isLocalPage() {
    return !isProductionHost(typeof location !== "undefined" ? location.hostname : "");
  }

  if (!isLocalPage()) return;

  const pageHost = normalizeHost(location.hostname) || "127.0.0.1";
  const hostPart = pageHost.includes(":") ? "[" + pageHost + "]" : pageHost;

  function rewrite(href) {
    let u;
    try {
      u = new URL(href, location.href);
    } catch {
      return null;
    }
    if (u.protocol !== "http:" && u.protocol !== "https:") return null;
    const h = normalizeHost(u.hostname);
    let domain = null;
    for (const d of Object.keys(PORTS)) {
      if (h === d || h === "www." + d) {
        domain = d;
        break;
      }
    }
    if (!domain) return null;
    const port = PORTS[domain];
    return `http://${hostPart}:${port}${u.pathname}${u.search}${u.hash}`;
  }

  function apply(root) {
    const nodes = (root || document).querySelectorAll("a[href]");
    for (const a of nodes) {
      const next = rewrite(a.getAttribute("href"));
      if (next) a.setAttribute("href", next);
    }
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", function () {
      apply(document);
    });
  } else {
    apply(document);
  }
})();
