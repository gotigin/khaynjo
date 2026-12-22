#!/usr/bin/env node
// Click every link and button khaynjo.com draws, in a real browser, and fail
// on a dead one. The home page is a canvas (no DOM links), so its footer
// links are found in a screenshot: the row of light text at the bottom,
// split where the gaps between words are wide.
//
//   node sites/khaynjo/scripts/check-site-links.js [base URL]
//
// Base URL: a served release tree (./sites/khaynjo/scripts/preview-web.sh,
// default http://127.0.0.1:8012) or https://khaynjo.com. Needs Playwright
// with Chromium (`npm i -g playwright && npx playwright install chromium`).
//
// What it checks, at desktop (1366×800), laptop (1024×768) and phone
// (390×844) sizes, signed
// out and signed in (Firebase replaced by a stand-in that says "signed in";
// the real sign-in is not needed to test the page's own links):
//   1. The address stays as opened: no `#auth=` / `ap=` left in it.
//   2. Every footer link of the canvas opens its page (same-site links in
//      this tab, the others in a new tab).
//   3. All three CTA buttons share one line on a wide screen.
//   4. Every <a href> on the HTML pages answers (same-site: HTTP 200).
//   5. A broken canvas (wasm trap, lost WebGL) shows the plain HTML bar
//      with Reload and the site's links, and never reloads by itself.
"use strict";

let chromium;
try {
  ({ chromium } = require("playwright"));
} catch (_) {
  console.error("error: Playwright not found (npm i -g playwright && npx playwright install chromium)");
  process.exit(2);
}

const BASE = (process.argv[2] || "http://127.0.0.1:8012").replace(/\/+$/, "");
const ORIGIN = new URL(BASE).origin;

// Footer row left to right, as ui.rs draws it in English. Same-site paths
// open in this tab; the rest in a new tab (host only: the container running
// this may not reach them).
const FOOTER = [
  ["Privacy", "/privacy"],
  ["Terms", "/terms"],
  ["Cancellation", "/cancellation"],
  ["Photo credits", "/photo-credits"],
  ["Cloud shop", "/shop"],
  ["Account", "/account"],
  ["Google Play", "play.google.com"],
  ["Microsoft Store", "apps.microsoft.com"],
  // A local preview links the local Kumkaj site (main.rs, kumkaj_url).
  ["kumkaj.com", /^(127\.0\.0\.1|localhost)$/.test(new URL(BASE).hostname) ? new URL(BASE).hostname + ":8010" : "kumkaj.com"],
];
const HTML_PAGES = ["/privacy", "/terms", "/cancellation", "/photo-credits", "/account", "/shop"];

// Signed in, as far as the page can tell: firebase-init.js's hash message
// and the auth object auth-nav.js reads, nothing else.
const SIGNED_IN_STUB = `(() => {
  const user = { uid: "check-uid", displayName: "Gita Shah", email: "check@example.com", photoURL: "" };
  const auth = {
    currentUser: user,
    onAuthStateChanged(cb) { setTimeout(() => cb(user), 300); return () => {}; },
    authStateReady() { return Promise.resolve(); },
    signOut() { return Promise.resolve(); },
  };
  window.__SITE_AUTH__ = auth;
  if (!document.querySelector(".topnav, .topbar")) {
    const say = () => {
      const keep = (location.hash || "").replace(/^#/, "").split("&").filter((p) => p && !/^auth=/i.test(p));
      keep.push("auth=GS");
      history.replaceState(history.state, "", location.pathname + location.search + "#" + keep.join("&"));
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    };
    setTimeout(say, 300);
  }
})();`;

const failures = [];
function fail(msg) {
  failures.push(msg);
  console.log("  FAIL " + msg);
}
function ok(msg) {
  console.log("  ok   " + msg);
}

async function newPage(browser, size, signedIn) {
  const ctx = await browser.newContext({ viewport: size });
  await ctx.route(/googletagmanager|google-analytics/, (r) => r.abort());
  // External stores: answer here, the check only needs to see the tab open.
  await ctx.route(/^https?:\/\/(play\.google\.com|apps\.microsoft\.com|kumkaj\.com|gotigin\.com|wa\.me|github\.com|(127\.0\.0\.1|localhost):8010)\//, (r) =>
    r.fulfill({ status: 200, contentType: "text/html", body: "<p>external</p>" })
  );
  if (signedIn) {
    await ctx.route(/\/js\/firebase-init\.js/, (r) =>
      r.fulfill({ contentType: "text/javascript", body: SIGNED_IN_STUB })
    );
  }
  const page = await ctx.newPage();
  page.on("pageerror", (e) => fail(`${size.width}px${signedIn ? " signed in" : ""}: script error ${e.message}`));
  return { ctx, page };
}

async function openHome(page) {
  await page.goto(BASE + "/", { waitUntil: "load" });
  await page.waitForFunction(() => !document.getElementById("boot"), null, { timeout: 90000 });
  await page.waitForTimeout(800);
}

async function scrollToBottom(page, size) {
  await page.mouse.move(size.width / 2, size.height / 2);
  for (let i = 0; i < 30; i++) {
    await page.mouse.wheel(0, 2500);
    await page.waitForTimeout(30);
  }
  // The canvas scrolls smoothly: wait until two shots a beat apart agree.
  let last = null;
  for (let i = 0; i < 20; i++) {
    await page.waitForTimeout(500);
    const shot = (await page.screenshot()).toString("base64");
    if (shot === last) break;
    last = shot;
  }
}

// Light text runs on the maroon footer, bottom of the window: [{x, y}] centres.
async function footerLinkSpots(page, size) {
  const png = (await page.screenshot()).toString("base64");
  return page.evaluate(
    async ({ png, w, h }) => {
      const img = new Image();
      img.src = "data:image/png;base64," + png;
      await img.decode();
      const c = document.createElement("canvas");
      c.width = w;
      c.height = h;
      const g = c.getContext("2d");
      g.drawImage(img, 0, 0, w, h);
      const d = g.getImageData(0, 0, w, h).data;
      // The right edge holds the scroll indicator, not text.
      const light = (x, y) => {
        if (x > w - 14) return false;
        const i = (y * w + x) * 4;
        return d[i] > 200 && d[i + 1] > 180 && d[i + 2] > 160;
      };
      // Text rows from the bottom up; the link rows are the lowest ones.
      const rows = [];
      let inRow = false;
      for (let y = h - 1; y >= 0; y--) {
        let n = 0;
        for (let x = 0; x < w; x++) if (light(x, y)) n++;
        if (n > 2 && !inRow) { rows.push({ bottom: y, top: y }); inRow = true; }
        else if (n > 2) rows[rows.length - 1].top = y;
        else inRow = false;
      }
      // A descender can stand apart from its word by a blank pixel row or
      // two: rows that close belong together.
      for (let i = rows.length - 1; i > 0; i--) {
        if (rows[i - 1].top - rows[i].bottom <= 6) {
          rows[i - 1].top = rows[i].top;
          rows.splice(i, 1);
        }
      }
      const spots = [];
      // Words closer than `gap` px belong to one link.
      const gap = 14;
      for (const row of rows) {
        const y = Math.round((row.top + row.bottom) / 2);
        const cols = [];
        for (let x = 0; x < w; x++) {
          let hit = false;
          for (let yy = row.top; yy <= row.bottom && !hit; yy++) hit = light(x, yy);
          cols.push(hit);
        }
        const runs = [];
        for (let x = 0; x < w; x++) {
          if (!cols[x]) continue;
          const last = runs[runs.length - 1];
          if (last && x - last.end <= gap) last.end = x;
          else runs.push({ start: x, end: x });
        }
        spots.push({ y, runs: runs.map((r) => Math.round((r.start + r.end) / 2)) });
      }
      return spots;
    },
    { png, w: size.width, h: size.height }
  );
}

async function checkFooter(browser, size, signedIn) {
  const label = `${size.width}px ${signedIn ? "signed in" : "signed out"}`;
  // The link rows: bottom-up rows; take runs until all links are found.
  const { ctx, page } = await newPage(browser, size, signedIn);
  await openHome(page);
  await page.waitForTimeout(1000);
  const address = page.url();
  if (/[#&](auth|ap)=/i.test(address)) fail(`${label}: address keeps a sign-in segment: ${address}`);
  else ok(`${label}: address stays ${address}`);
  await scrollToBottom(page, size);
  const rows = await footerLinkSpots(page, size);
  if (process.env.CHECK_DEBUG) {
    await page.screenshot({ path: `/tmp/footer-${size.width}.png` });
    console.log(JSON.stringify(rows.slice(0, 6)));
  }
  // Bottom rows, read bottom-up; the link row(s) hold FOOTER.length runs.
  const spots = [];
  for (const row of rows) {
    const here = row.runs.map((x) => ({ x, y: row.y }));
    spots.unshift(...here);
    if (spots.length >= FOOTER.length) break;
  }
  if (spots.length < FOOTER.length) {
    fail(`${label}: found ${spots.length} footer links, want ${FOOTER.length}`);
    await ctx.close();
    return;
  }
  const take = spots.slice(spots.length - FOOTER.length);
  for (let i = 0; i < FOOTER.length; i++) {
    const [name, want] = FOOTER[i];
    if (i > 0 && !new URL(page.url()).pathname.match(/^\/$/)) {
      // Back from a same-site page (the back/forward cache keeps the
      // canvas as it was), else a fresh load.
      await page.goBack().catch(() => {});
      await page.waitForTimeout(1500);
      if (new URL(page.url()).pathname !== "/" || (await page.$("#boot"))) await openHome(page);
      await scrollToBottom(page, size);
    }
    const tab = ctx.waitForEvent("page", { timeout: 4000 }).catch(() => null);
    await page.mouse.click(take[i].x, take[i].y);
    await page.waitForTimeout(2000);
    const other = await tab;
    const here = new URL(page.url());
    let went = "";
    if (want.startsWith("/")) {
      went = here.origin === ORIGIN && here.pathname.replace(/\/$/, "") === want ? want : page.url();
    } else if (other) {
      await other.waitForLoadState("domcontentloaded").catch(() => {});
      went = new URL(other.url()).host.endsWith(want) ? want : other.url();
      await other.close();
    } else {
      went = page.url();
    }
    if (went === want) ok(`${label}: ${name} → ${want}`);
    else fail(`${label}: ${name} went to ${went || "nowhere"}, want ${want}`);
  }
  await ctx.close();
}

async function checkCtaRow(browser) {
  const size = { width: 1280, height: 900 };
  const { ctx, page } = await newPage(browser, size, false);
  await openHome(page);
  await scrollToBottom(page, size);
  const rows = await footerLinkSpots(page, size);
  await ctx.close();
  // The closing CTA sits above the footer; its buttons are light text on red.
  // One row with 3 runs left of the middle = one line (the eyebrow and title
  // rows have 1 run each with this gap).
  const three = rows.some((r) => r.runs.length === 3 && r.runs[2] < size.width * 0.8);
  if (three) ok("1280px: the three CTA buttons share one line");
  else fail("1280px: the CTA buttons wrap although they fit on one line");
}

async function checkHtmlLinks() {
  for (const path of HTML_PAGES) {
    const res = await fetch(BASE + path);
    if (res.status !== 200) {
      fail(`${path}: HTTP ${res.status}`);
      continue;
    }
    const html = await res.text();
    const hrefs = [...html.matchAll(/<a\b[^>]*\shref=["']([^"'#][^"']*)["']/gi)].map((m) => m[1]);
    for (const href of new Set(hrefs)) {
      const url = new URL(href, BASE + path);
      if (url.origin !== ORIGIN || /^(mailto|tel):/.test(href)) continue;
      const r = await fetch(url.href, { redirect: "follow" });
      if (r.status === 200) ok(`${path}: ${url.pathname}`);
      else fail(`${path}: link ${url.pathname} answers HTTP ${r.status}`);
    }
  }
}

async function checkStoppedBar(browser) {
  const size = { width: 1366, height: 800 };
  for (const how of ["wasm trap", "lost WebGL"]) {
    const { ctx, page } = await newPage(browser, size, false);
    page.removeAllListeners("pageerror");
    let loads = 0;
    page.on("load", () => loads++);
    await openHome(page);
    if (how === "wasm trap") {
      await page.evaluate(() => {
        setTimeout(() => {
          throw new WebAssembly.RuntimeError("unreachable");
        });
      });
    } else {
      await page.evaluate(() => {
        const gl = document.querySelector("canvas").getContext("webgl2") ||
          document.querySelector("canvas").getContext("webgl");
        gl.getExtension("WEBGL_lose_context").loseContext();
      });
    }
    await page.waitForTimeout(1500);
    const bar = await page.$("#page-stopped");
    const links = bar ? await bar.$$eval("a", (as) => as.map((a) => a.getAttribute("href"))) : [];
    if (!bar) fail(`${how}: no recovery bar`);
    else if (!links.includes("/privacy") || !links.includes("/terms")) fail(`${how}: bar lacks links`);
    else ok(`${how}: recovery bar with ${links.join(" ")}`);
    if (loads > 1) fail(`${how}: the page reloaded by itself`);
    await ctx.close();
  }
}

(async () => {
  const browser = await chromium.launch({
    args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
  });
  try {
    console.log(`check-site-links: ${BASE}`);
    const only = Number(process.env.CHECK_WIDTH || 0); // one size, while debugging
    for (const size of [{ width: 1366, height: 800 }, { width: 1024, height: 768 }, { width: 390, height: 844 }]) {
      if ((only && size.width !== only) || process.env.CHECK_SKIP_FOOTER) continue;
      for (const signedIn of [false, true]) await checkFooter(browser, size, signedIn);
      if (only) process.exit(failures.length ? 1 : 0);
    }
    await checkCtaRow(browser);
    await checkHtmlLinks();
    await checkStoppedBar(browser);
  } finally {
    await browser.close();
  }
  if (failures.length) {
    console.log(`\n${failures.length} failure(s)`);
    process.exit(1);
  }
  console.log("\nall links answer");
})();
