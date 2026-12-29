#!/usr/bin/env node
/**
 * Real pages against a running local Khaynjo cloud API (Auth Emulator + mock billing).
 *
 * Env (set by real-api-smoke.sh):
 *   API          http://127.0.0.1:<api>
 *   SITE         http://127.0.0.1:<site>
 *   AUTH_EMU     http://127.0.0.1:<auth>
 *   CHROMIUM     path to chromium (default: chromium)
 *   OPS_TOKEN    the API's KHAYNJO_OPS_TOKEN (optional): agents are made and
 *                the agent roles / commission are checked; without it only
 *                the unknown-agent refusal and "Continue without an agent"
 *
 * Exit 0 only when every check passes. Prints PASS/FAIL lines; last line is
 *   REAL-API SITE RUN OK (N checks)   or   REAL-API SITE RUN FAILED
 */
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { randomUUID } from "node:crypto";
import { setTimeout as sleep } from "node:timers/promises";
import fs from "node:fs";
import path from "node:path";
import os from "node:os";

const API = (process.env.API || "").replace(/\/$/, "");
const SITE = (process.env.SITE || "").replace(/\/$/, "");
const AUTH_EMU = (process.env.AUTH_EMU || "").replace(/\/$/, "");
const CHROMIUM = process.env.CHROMIUM || "chromium";
const OPS_TOKEN = process.env.OPS_TOKEN || "";

if (!API || !SITE || !AUTH_EMU) {
  console.error("real-api.mjs: set API, SITE, AUTH_EMU");
  process.exit(2);
}

let passed = 0;
let failed = 0;
function pass(name, detail = "") {
  passed += 1;
  console.log(`PASS  ${name}${detail ? ` — ${detail}` : ""}`);
}
function fail(name, detail = "") {
  failed += 1;
  console.log(`FAIL  ${name}${detail ? ` — ${detail}` : ""}`);
}
function assert(name, cond, detail = "") {
  if (cond) pass(name, detail);
  else fail(name, detail || "assertion failed");
}

async function api(method, pathName, { token, body } = {}) {
  const headers = { Accept: "application/json" };
  if (token) headers.Authorization = `Bearer ${token}`;
  if (body !== undefined) headers["Content-Type"] = "application/json";
  const res = await fetch(`${API}${pathName}`, {
    method,
    headers,
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  let json = null;
  try {
    json = text ? JSON.parse(text) : null;
  } catch {
    json = { raw: text };
  }
  return { status: res.status, json };
}

/** An ops route (agents, commissions) with the API's ops token. */
async function opsCall(method, pathName, body) {
  const res = await fetch(`${API}${pathName}`, {
    method,
    headers: { "Content-Type": "application/json", "X-Ops-Token": OPS_TOKEN },
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  let json = null;
  try {
    json = text ? JSON.parse(text) : null;
  } catch {
    json = { raw: text };
  }
  return { status: res.status, json };
}

/** Ask `fn` in the page every 100 ms until it is true (false after `tries`). */
async function waitIn(page, fn, tries = 50) {
  for (let i = 0; i < tries; i++) {
    if (await page.evaluate(fn).catch(() => false)) return true;
    await sleep(100);
  }
  return false;
}

/** The delete card is painted: shop list and keep-days are filled, and a
 * fresh sign-in shows the form. `#form-delete` is in the page from the
 * start, so waiting on that alone reads the card too early. */
async function waitDeleteForm(page) {
  return waitIn(
    page,
    () =>
      document.getElementById("card-delete")?.hidden === false &&
      document.getElementById("form-delete")?.hidden === false &&
      (document.getElementById("del-shops")?.textContent || "").includes("Delete Me Shop") &&
      document.querySelectorAll("#del-keep-days option").length > 0,
    80,
  );
}

async function click(page, selector) {
  await page.evaluate((sel) => {
    const el = document.querySelector(sel);
    if (!el) throw new Error(`nothing to click: ${sel}`);
    el.click();
  }, selector);
}

/** The optional agent step of /account as the owner sees it. */
async function agentUi(page) {
  return page.evaluate(() => {
    const status = document.getElementById("agent-lookup-status");
    return {
      shown: document.getElementById("card-agent")?.hidden === false,
      status: status && !status.hidden ? status.textContent || "" : "",
      chips: [...document.querySelectorAll("#agent-role-chips .agent-role-chip")].map((c) =>
        (c.textContent || "").trim()
      ),
      rolesShown: document.getElementById("agent-role-wrap")?.hidden === false,
    };
  });
}

async function lookUpAgent(page, agentId) {
  await page.evaluate((id) => {
    const input = document.getElementById("acct-agent-id");
    input.value = id;
    input.dispatchEvent(new Event("input", { bubbles: true }));
    document.getElementById("btn-agent-lookup").click();
  }, agentId);
  for (let i = 0; i < 30; i++) {
    await sleep(100);
    const ui = await agentUi(page);
    if (ui.status || ui.chips.length) return ui;
  }
  return agentUi(page);
}

/** /shop: the shop it would pay for (its "Shop id" line), the painted cart
 * and what the tab keeps. */
async function shopFieldAndCart(page) {
  return page.evaluate(() => {
    let stored = 0;
    try {
      const v = JSON.parse(localStorage.getItem("kumkaj.cloud.cart.khaynjo.v4") || "[]");
      stored = Array.isArray(v) ? v.length : 0;
    } catch {
      stored = -1;
    }
    let kept = "";
    try {
      kept = sessionStorage.getItem("kumkaj.cloud.shop.books.khaynjo") || "";
    } catch {
      kept = "?";
    }
    return {
      books: String(document.querySelector("#shop-catalog .shop-id-line code")?.textContent || ""),
      rows: document.querySelectorAll("#shop-cart-lines .shop-cart-row").length,
      kept,
      stored,
    };
  });
}

/** /shop: put live cloud (10 GB) in the cart for the page's shop. */
async function addLiveCloud(page) {
  await page.evaluate(() => {
    const add = [...document.querySelectorAll("#shop-catalog .btn-primary")].find((b) =>
      /add to cart/i.test(b.textContent || "")
    );
    if (!add) throw new Error("no Add to cart on live cloud");
    add.click();
  });
  await sleep(300);
}

/** Minimal CDP session over Chromium's remote debugging port. */
async function withBrowser(run) {
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "khaynjo-real-api-"));
  const dbg = await freePort(9222);
  const chrome = spawn(
    CHROMIUM,
    [
      `--remote-debugging-port=${dbg}`,
      `--user-data-dir=${profile}`,
      "--headless=new",
      "--no-first-run",
      "--disable-gpu",
      "--disable-dev-shm-usage",
      "--window-size=1280,900",
      "about:blank",
    ],
    { stdio: ["ignore", "pipe", "pipe"] }
  );
  let stderr = "";
  chrome.stderr.on("data", (d) => {
    stderr += d.toString();
  });
  try {
    await waitJson(`http://127.0.0.1:${dbg}/json/version`, 40);
    // Open a page target and talk to its own debugger socket (no Target.attach).
    const created = await fetch(`http://127.0.0.1:${dbg}/json/new?about:blank`, {
      method: "PUT",
    }).then((r) => r.json());
    const page = await Cdp.connect(created.webSocketDebuggerUrl);
    await page.send("Page.enable");
    await page.send("Runtime.enable");
    await page.send("Log.enable").catch(() => {});
    const errors = [];
    page.on("Runtime.exceptionThrown", (p) => {
      errors.push(
        String(p.exceptionDetails?.text || p.exceptionDetails?.exception?.description || "exception")
      );
    });
    page.on("Log.entryAdded", (p) => {
      if (p.entry?.level === "error") errors.push(String(p.entry.text || ""));
    });
    const api = {
      send: (method, params) => page.send(method, params),
      on: (method, fn) => page.on(method, fn),
      evaluate: async (fn, ...args) => {
        const expression = `(${fn.toString()})(${args.map((a) => JSON.stringify(a)).join(",")})`;
        const result = await page.send("Runtime.evaluate", {
          expression,
          awaitPromise: true,
          returnByValue: true,
        });
        if (result.exceptionDetails) {
          throw new Error(
            result.exceptionDetails.text ||
              result.exceptionDetails.exception?.description ||
              "evaluate failed"
          );
        }
        return result.result?.value;
      },
      goto: async (url, waitMs = 20000) => {
        await page.send("Page.navigate", { url });
        const deadline = Date.now() + waitMs;
        while (Date.now() < deadline) {
          const ready = await page
            .send("Runtime.evaluate", { expression: "document.readyState", returnByValue: true })
            .then((r) => r.result?.value)
            .catch(() => "");
          if (ready === "complete" || ready === "interactive") {
            await sleep(300);
            return;
          }
          await sleep(100);
        }
        throw new Error(`navigate timeout: ${url}`);
      },
    };
    try {
      await run({ page: api, errors });
    } finally {
      await page.close().catch(() => {});
    }
  } finally {
    const exited =
      chrome.exitCode !== null || chrome.signalCode !== null
        ? Promise.resolve()
        : new Promise((resolve) => chrome.once("exit", resolve));
    chrome.kill("SIGKILL");
    await exited;
    // Chromium's helper processes can still be writing the profile for a
    // moment; a leftover temp folder must not fail the run.
    try {
      fs.rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
    } catch (err) {
      console.warn(`could not remove ${profile}: ${err.code || err}`);
    }
    if (chrome.exitCode === null && stderr.includes("error")) {
      console.error(stderr.slice(0, 500));
    }
  }
}

class Cdp {
  constructor(ws) {
    this.ws = ws;
    this.next = 1;
    this.pending = new Map();
    this.handlers = new Map();
    this.sessions = new Map();
    ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.method) {
        const key = msg.sessionId ? `${msg.sessionId}:${msg.method}` : msg.method;
        for (const [k, fn] of this.handlers) {
          if (k === msg.method || k === key || k === `*:${msg.method}`) fn(msg.params, msg.sessionId);
        }
        return;
      }
      const p = this.pending.get(msg.id);
      if (!p) return;
      this.pending.delete(msg.id);
      if (msg.error) p.reject(new Error(msg.error.message || JSON.stringify(msg.error)));
      else p.resolve(msg);
    });
  }
  static connect(url) {
    return new Promise((resolve, reject) => {
      const ws = new WebSocket(url);
      ws.addEventListener("open", () => resolve(new Cdp(ws)));
      ws.addEventListener("error", reject);
    });
  }
  send(method, params = {}) {
    const id = this.next++;
    this.ws.send(JSON.stringify({ id, method, params }));
    return new Promise((resolve, reject) => {
      this.pending.set(id, {
        resolve: (m) => resolve(m.result !== undefined ? m.result : m),
        reject,
      });
    });
  }
  on(method, fn) {
    this.handlers.set(method, fn);
  }
  close() {
    try {
      this.ws.close();
    } catch {
      /* ignore */
    }
    return Promise.resolve();
  }
}

async function freePort(from) {
  for (let p = from; p < from + 200; p++) {
    const ok = await new Promise((resolve) => {
      const s = createServer();
      s.once("error", () => resolve(false));
      s.listen(p, "127.0.0.1", () => s.close(() => resolve(true)));
    });
    if (ok) return p;
  }
  throw new Error("no free port");
}

async function waitJson(url, tries) {
  for (let i = 0; i < tries; i++) {
    try {
      const r = await fetch(url);
      if (r.ok) return await r.json();
    } catch {
      /* retry */
    }
    await sleep(250);
  }
  throw new Error(`never ready: ${url}`);
}


// --- Deleting an account and coming back (/account/delete) ---------------

/** Marks an Auth Emulator user's email as confirmed (admin call). */
async function emuVerify(uid) {
  const res = await fetch(
    `${AUTH_EMU}/identitytoolkit.googleapis.com/v1/projects/khaynjo-2b2a2/accounts:update`,
    {
      method: "POST",
      headers: { "content-type": "application/json", authorization: "Bearer owner" },
      body: JSON.stringify({ localId: uid, emailVerified: true }),
    }
  );
  return res.ok;
}

/** Signs whoever is signed in out, then registers `em` on the page. With
 * `verify`, the email is confirmed and the page's token refreshed. */
async function freshAccount(page, em, pw, verify) {
  await page.goto(`${SITE}/account/delete`);
  await waitIn(page, () => typeof window.__SITE_REGISTER_EMAIL__ === "function", 80);
  await page.evaluate(async () => {
    try {
      await window.__SITE_AUTH__.signOut();
    } catch {}
  });
  const made = await page.evaluate(
    async (e, p) => {
      try {
        const cred = await window.__SITE_REGISTER_EMAIL__(e, p);
        return { ok: true, uid: cred.user.uid };
      } catch (err) {
        return { ok: false, err: String(err?.message || err) };
      }
    },
    em,
    pw
  );
  if (!made.ok) return made;
  if (verify) {
    made.verified = await emuVerify(made.uid);
  }
  made.token = await page.evaluate(async () => {
    const u = window.__SITE_AUTH__.currentUser;
    await u.reload();
    return u.getIdToken(true);
  });
  await page.goto(`${SITE}/account/delete`);
  await sleep(1200);
  return made;
}

/** SHOTS=<dir>: full-page screenshots of the deletion steps, to look at. */
async function shot(page, name) {
  if (!process.env.SHOTS) return;
  const { contentSize } = await page.send("Page.getLayoutMetrics");
  const shotImg = await page.send("Page.captureScreenshot", {
    format: "png",
    captureBeyondViewport: true,
    clip: { x: 0, y: 0, width: contentSize.width, height: contentSize.height, scale: 1 },
  });
  const { writeFileSync } = await import("node:fs");
  writeFileSync(`${process.env.SHOTS}/${name}.png`, Buffer.from(shotImg.data, "base64"));
}

async function claimState(token, booksId) {
  const r = await api("GET", `/v1/sync/books/${booksId}/claim`, { token });
  return r.json?.state || `${r.status}`;
}

async function deletionCycle() {
  const tag = Date.now();
  const pw = "Test-pass-1234!";
  const ownerEmail = `realapi-del-${tag}@example.test`;
  const strangerEmail = `realapi-other-${tag}@example.test`;
  const shopC = randomUUID();
  await withBrowser(async ({ page, errors }) => {
    const owner = await freshAccount(page, ownerEmail, pw, true);
    assert("deletion: owner account made and confirmed", owner.ok && owner.verified, owner.err || "");
    const shop = await api("POST", "/v1/sync/books", {
      token: owner.token,
      body: { books_id: shopC, display_name: "Delete Me Shop" },
    });
    assert("deletion: owner's shop registered", shop.status === 200 || shop.status === 201, `${shop.status}`);
    await page.goto(`${SITE}/account/delete`);
    const formShown = await waitDeleteForm(page);
    assert("deletion: the delete form shows for a fresh sign-in", formShown);
    const before = await page.evaluate(() => ({
      shops: document.getElementById("del-shops")?.textContent || "",
      price: /₹|INR|price|buy/i.test(document.body.innerText),
      options: [...document.querySelectorAll("#del-keep-days option")].map((o) => o.value),
    }));
    assert("deletion: the page lists the shop", before.shops.includes("Delete Me Shop"), before.shops);
    assert("deletion: the page shows no price or purchase", !before.price);
    assert("deletion: unpaid account may keep up to 30 days", before.options.at(-1) === "30", before.options.join(","));

    // Typing anything but DELETE is refused.
    await page.evaluate(() => {
      document.querySelector('input[name="del-keep"][value="keep"]').click();
      const sel = document.getElementById("del-keep-days");
      sel.value = "30";
      sel.dispatchEvent(new Event("change"));
      document.getElementById("del-confirm").value = "delete";
      document.getElementById("btn-delete").click();
    });
    await waitIn(page, () => /DELETE/.test(document.getElementById("auth-error")?.textContent || ""), 40);
    await shot(page, "1-delete-form");
    const refused = await page.evaluate(() => ({
      err: document.getElementById("auth-error")?.textContent || "",
      done: document.getElementById("card-deleted")?.hidden === false,
    }));
    assert("deletion: lower-case 'delete' does not delete", !refused.done && /DELETE/.test(refused.err), refused.err);

    await page.evaluate(() => {
      document.getElementById("del-confirm").value = "DELETE";
      document.getElementById("btn-delete").click();
    });
    const done = await waitIn(page, () => document.getElementById("card-deleted")?.hidden === false, 100);
    await sleep(1500);
    const after = await page.evaluate(() => ({
      summary: document.getElementById("deleted-summary")?.textContent || "",
      code: document.getElementById("deleted-code")?.textContent || "",
      ok: document.getElementById("auth-ok")?.textContent || "",
      user: !!window.__SITE_AUTH__.currentUser,
    }));
    assert("deletion: the done card shows", done, JSON.stringify(after));
    await shot(page, "2-deleted");
    assert("deletion: recovery code shown once", /^[A-Z0-9-]{16,19}$/.test(after.code.trim()), after.code);
    assert("deletion: the sign-in itself is removed", /sign-in are deleted/i.test(after.ok) && !after.user, after.ok);
    const oldLogin = await page.evaluate(
      async (e, p) => {
        try {
          await window.__SITE_SIGN_IN_EMAIL__(e, p);
          return "signed in";
        } catch (err) {
          return String(err?.code || err);
        }
      },
      ownerEmail,
      pw
    );
    assert("deletion: the old password no longer signs in", oldLogin !== "signed in", oldLogin);
    const oldToken = await api("GET", "/v1/me/deletion", { token: owner.token });
    assert("deletion: the old token reaches nothing of the shop", (await claimState(owner.token, shopC)) !== "yours", `${oldToken.status}`);

    // A stranger with a confirmed email sees nothing and cannot claim it.
    const stranger = await freshAccount(page, strangerEmail, pw, true);
    const strangerView = await page.evaluate(() => document.getElementById("card-kept")?.hidden !== false);
    assert("deletion: a stranger sees no kept account", stranger.ok && strangerView);
    assert("deletion: a stranger's claim on the shop is refused", (await claimState(stranger.token, shopC)) === "taken");
    const strangerRestore = await api("POST", "/v1/me/deleted/find", {
      token: stranger.token,
      body: { recovery_code: "AAAA-BBBB-CCCC-DDDD" },
    });
    assert("deletion: a guessed recovery code finds nothing", strangerRestore.status === 404, `${strangerRestore.status}`);

    // Same email, not yet confirmed: nothing shows either.
    const unconfirmed = await freshAccount(page, ownerEmail, pw, false);
    const unconfirmedView = await page.evaluate(() => document.getElementById("card-kept")?.hidden !== false);
    assert("deletion: same email unconfirmed sees nothing", unconfirmed.ok && unconfirmedView, unconfirmed.err || "");
    assert("deletion: unconfirmed claim refused", (await claimState(unconfirmed.token, shopC)) === "taken");

    // Confirmed now: the kept account shows with Restore / Delete it now.
    await emuVerify(unconfirmed.uid);
    const back = await page.evaluate(async () => {
      const u = window.__SITE_AUTH__.currentUser;
      await u.reload();
      return u.getIdToken(true);
    });
    await page.goto(`${SITE}/account/delete`);
    const keptShown = await waitIn(page, () => document.getElementById("card-kept")?.hidden === false, 100);
    const keptText = await page.evaluate(() => document.getElementById("kept-list")?.textContent || "");
    await shot(page, "3-kept");
    assert("deletion: returning owner sees the kept shop", keptShown && keptText.includes("Delete Me Shop"), keptText);
    assert("deletion: the app may relink only after restoring", (await claimState(back, shopC)) === "kept_for_you");
    await page.evaluate(() => {
      const btn = [...document.querySelectorAll("#kept-list .btn-primary")][0];
      btn.click();
    });
    await sleep(2000);
    const restored = await page.evaluate(() => ({
      ok: document.getElementById("auth-ok")?.textContent || "",
      kept: document.getElementById("card-kept")?.hidden !== false,
    }));
    assert("deletion: Restore my shop says restored", /Restored/.test(restored.ok) && restored.kept, JSON.stringify(restored));
    assert("deletion: the shop is this account's again", (await claimState(back, shopC)) === "yours");
    const list = await api("GET", "/v1/sync/books", { token: back });
    assert("deletion: restored shop listed for the app", JSON.stringify(list.json || "").includes(shopC), `${list.status}`);
    assert("deletion: stranger still refused after restore", (await claimState(stranger.token, shopC)) === "taken");

    // Delete again, keep 7 days; a new account with another email uses the
    // recovery code and chooses Delete it now.
    await page.goto(`${SITE}/account/delete`);
    await waitDeleteForm(page);
    await page.evaluate(() => {
      document.querySelector('input[name="del-keep"][value="keep"]').click();
      const sel = document.getElementById("del-keep-days");
      sel.value = "7";
      sel.dispatchEvent(new Event("change"));
      document.getElementById("del-confirm").value = "DELETE";
      document.getElementById("btn-delete").click();
    });
    await waitIn(page, () => document.getElementById("card-deleted")?.hidden === false, 100);
    await sleep(1500);
    const code2 = (await page.evaluate(() => document.getElementById("deleted-code")?.textContent || "")).trim();
    assert("deletion: second deletion gives a new code", code2.length >= 16 && code2 !== after.code.trim(), code2);
    const other = await freshAccount(page, `realapi-code-${tag}@example.test`, pw, true);
    await page.evaluate((c) => {
      document.getElementById("del-recovery-code").value = c.toLowerCase().replace(/-/g, " ");
      document.querySelector("#form-recovery-code button[type=submit]").click();
    }, code2);
    const found = await waitIn(page, () => document.getElementById("card-kept")?.hidden === false, 100);
    assert("deletion: the recovery code (any case, spaces) finds the kept account", found && other.ok);
    await page.evaluate(() => document.querySelector("#kept-list .btn-ghost").click());
    await sleep(300);
    const armed = await page.evaluate(() => document.querySelector("#kept-list .btn-ghost")?.textContent || "");
    assert("deletion: Delete it now asks a second time", /again/i.test(armed), armed);
    await page.evaluate(() => document.querySelector("#kept-list .btn-ghost").click());
    await sleep(2000);
    await shot(page, "4-purged");
    const purged = await page.evaluate(() => document.getElementById("auth-ok")?.textContent || "");
    assert("deletion: Delete it now deletes for good", /Deleted\./.test(purged), purged);
    assert("deletion: the purged shop id is free again", (await claimState(other.token, shopC)) === "free");
    const reuse = await api("POST", "/v1/me/deleted/find", { token: other.token, body: { recovery_code: code2 } });
    assert("deletion: the code finds nothing once deleted", reuse.status === 404, `${reuse.status}`);

    const scriptErrors = errors.filter(
      (e) => e && !/favicon|ResizeObserver|Failed to load resource|status of 40[0-9]/i.test(e)
    );
    assert("deletion: no page script errors", scriptErrors.length === 0, scriptErrors.slice(0, 3).join(" | "));
  });
}

// --- Onsite agent jobs (/account card + /agent-job page + ops script) ------

const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname), "../../..");

/** Support's tool, scripts/onsite-jobs.sh, against this API. */
function opsScript(...args) {
  return new Promise((resolve) => {
    const child = spawn(path.join(ROOT, "services/khaynjo-cloud/scripts/onsite-jobs.sh"), args, {
      env: { ...process.env, KHAYNJO_CLOUD_API: API, KHAYNJO_OPS_TOKEN: OPS_TOKEN },
      stdio: ["ignore", "pipe", "pipe"],
    });
    let out = "";
    child.stdout.on("data", (d) => (out += d));
    child.stderr.on("data", (d) => (out += d));
    child.on("exit", (code) => {
      let json = null;
      try {
        json = JSON.parse(out.replace(/error: HTTP \d+\s*$/, ""));
      } catch {}
      resolve({ code, out, json });
    });
  });
}

/** The customer's job cards on /account, as they read them. */
async function onsiteCards(page) {
  return page.evaluate(() => ({
    shown: document.getElementById("card-onsite")?.hidden === false,
    error: (() => {
      const e = document.getElementById("auth-error");
      return e && !e.hidden ? e.textContent || "" : "";
    })(),
    cards: [...document.querySelectorAll("#onsite-list .onsite-job")].map((c) => ({
      text: (c.textContent || "").replace(/\s+/g, " ").trim(),
      buttons: [...c.querySelectorAll("button")].map((b) => (b.textContent || "").trim()),
    })),
  }));
}

async function clickCardButton(page, label) {
  return page.evaluate((l) => {
    const b = [...document.querySelectorAll("#onsite-list .onsite-job button")].find((x) =>
      (x.textContent || "").trim().startsWith(l)
    );
    if (!b) return false;
    b.click();
    return true;
  }, label);
}

async function setWidth(page, width) {
  await page.send("Emulation.setDeviceMetricsOverride", {
    width,
    height: width < 600 ? 844 : 900,
    deviceScaleFactor: 1,
    mobile: width < 600,
  });
}

async function onsiteCycle() {
  if (!OPS_TOKEN) {
    pass("onsite: skipped (no OPS_TOKEN)");
    return;
  }
  const tag = Date.now();
  const pw = "Test-pass-1234!";
  const helper = `ag_onsite_${tag}`;
  const seller = `ag_sales_${tag}`;
  for (const [id, type] of [
    [helper, "support"],
    [seller, "sales"],
  ]) {
    const made = await opsCall("POST", "/v1/ops/agents", {
      agent_id: id,
      login_email: `${id}@example.test`,
      display_name: type === "support" ? "Asha Onsite" : "Sales Only",
      agent_type: type,
    });
    assert(`onsite: ${type} agent made`, made.status === 200 || made.status === 201, JSON.stringify(made.json));
  }
  await withBrowser(async ({ page, errors }) => {
    const owner = await freshAccount(page, `realapi-onsite-${tag}@example.test`, pw, true);
    assert("onsite: customer account made", owner.ok && owner.verified, owner.err || "");
    await page.goto(`${SITE}/account`);
    const shown = await waitIn(page, () => document.getElementById("card-onsite")?.hidden === false, 80);
    assert("onsite: /account shows the onsite help card", shown);
    await shot(page, "onsite-01-card");

    const fillForm = async (agentId) => {
      await page.evaluate((id) => {
        document.getElementById("btn-onsite-new")?.click();
        const set = (k, v) => {
          const e = document.getElementById(k);
          e.value = v;
          e.dispatchEvent(new Event("input", { bubbles: true }));
        };
        set("onsite-agent-id", id);
        set("onsite-name", "Ravi Kumar");
        set("onsite-phone", "+91 98765 43210");
        set("onsite-place", "Shop 4, Station Road, Pune");
        set("onsite-needs", "Set up the menu, two printers and train three waiters.");
      }, agentId);
      await shot(page, "onsite-02-form");
      await page.evaluate(() => document.getElementById("form-onsite").requestSubmit());
    };

    await fillForm(seller);
    await waitIn(page, () => {
      const e = document.getElementById("auth-error");
      return e && !e.hidden && e.textContent.length > 0;
    });
    let ui = await onsiteCards(page);
    assert("onsite: a sales-only agent is refused in words", /does not take onsite jobs/.test(ui.error) && ui.cards.length === 0, JSON.stringify(ui));

    await fillForm(helper);
    await waitIn(page, () => document.querySelectorAll("#onsite-list .onsite-job").length === 1, 80);
    ui = await onsiteCards(page);
    assert(
      "onsite: request sent, card waits for the quote",
      ui.cards.length === 1 && /Asha Onsite/.test(ui.cards[0].text) && ui.cards[0].buttons.includes("Cancel request"),
      JSON.stringify(ui.cards)
    );
    await shot(page, "onsite-03-requested");

    const mine = await api("GET", "/v1/onsite/jobs", { token: owner.token });
    const job = mine.json?.jobs?.[0];
    assert("onsite: customer list hides Gotigin's share", job && !("gotigin_paise" in job) && !("agent_paise" in job), JSON.stringify(job));
    const ref = job?.job_ref || "";

    // The agent's private link (support makes a new one with the script).
    const linkRes = await opsScript("agent-link", ref);
    const token = /#t=([0-9a-f]{64})/.exec(linkRes.json?.agent_link || "")?.[1] || "";
    assert("onsite: ops script gives a new agent link", linkRes.code === 0 && token.length === 64, linkRes.out.slice(0, 200));
    const agentUrl = `${SITE}/agent-job/#t=${token}`;

    await page.goto(agentUrl);
    await waitIn(page, () => document.getElementById("agent-job")?.hidden === false, 80);
    // The most a quote may be: ₹10,000 before tax, unless Gotigin allows more.
    const maxHint = await page.evaluate(() => document.getElementById("agent-max")?.textContent || "");
    assert("onsite: agent sees the ₹10,000 maximum", /10,000/.test(maxHint), maxHint);
    await page.evaluate(() => {
      const e = document.getElementById("agent-work");
      e.value = "12000";
      e.dispatchEvent(new Event("input", { bubbles: true }));
      document.getElementById("agent-support-days").value = "30";
    });
    const over = await page.evaluate(() => document.getElementById("agent-preview")?.textContent || "");
    assert("onsite: a total above the maximum is named before sending", /above .*10,000/.test(over), over);
    await page.evaluate(() => document.getElementById("form-agent-quote").requestSubmit());
    await waitIn(page, () => document.getElementById("auth-error")?.hidden === false, 40);
    assert("onsite: over the maximum, nothing is sent", /ask Gotigin to allow more/.test(await page.evaluate(() => document.getElementById("auth-error")?.textContent || "")));
    await shot(page, "onsite-04a-agent-over-max");
    const allowed = await opsScript("max", ref, "12000", "two visits, far shop");
    assert("onsite: only Gotigin allows more for this job (script)", allowed.code === 0, allowed.out.slice(0, 200));
    await page.goto("about:blank");
    await page.goto(agentUrl);
    await waitIn(page, () => /12,000/.test(document.getElementById("agent-max")?.textContent || ""), 80);
    const seen = await page.evaluate(() => ({
      customer: document.getElementById("agent-customer")?.textContent || "",
      needs: document.getElementById("agent-needs")?.textContent || "",
      quote: document.getElementById("agent-quote-card")?.hidden === false,
    }));
    assert("onsite: agent page shows the customer's request", /Ravi Kumar/.test(seen.customer) && /two printers/.test(seen.needs) && seen.quote, JSON.stringify(seen));
    await page.evaluate(() => {
      const set = (k, v) => {
        const e = document.getElementById(k);
        e.value = v;
        e.dispatchEvent(new Event("input", { bubbles: true }));
      };
      set("agent-work", "9000");
      set("agent-travel", "2000");
      set("agent-other", "1000");
      set("agent-support-days", "30");
      set("agent-note", "Two visits.");
    });
    const preview = await page.evaluate(() => (document.getElementById("agent-preview")?.textContent || "").replace(/\s+/g, " "));
    assert("onsite: agent sees what they will receive before sending", /12,000/.test(preview) && /9,000/.test(preview) && /3,000/.test(preview), preview);
    await shot(page, "onsite-04-agent-quote");
    await setWidth(page, 390);
    await shot(page, "onsite-04-agent-quote-phone");
    await setWidth(page, 1280);
    await page.evaluate(() => document.getElementById("form-agent-quote").requestSubmit());
    // Until Gotigin approves it the agent may still change the quote.
    await waitIn(page, () => /Quote sent/.test(document.getElementById("auth-ok")?.textContent || ""), 80);
    assert(
      "onsite: quote sent, the agent is told so",
      await page.evaluate(() => document.getElementById("auth-ok")?.hidden === false && /Quote sent/.test(document.getElementById("auth-ok").textContent))
    );
    await shot(page, "onsite-04b-agent-quote-sent");

    // Before approval the customer sees no price.
    await page.goto(`${SITE}/account`);
    await waitIn(page, () => document.querySelectorAll("#onsite-list .onsite-job").length === 1, 80);
    ui = await onsiteCards(page);
    assert("onsite: no price before Gotigin approves", !/12,000/.test(ui.cards[0]?.text || "") && !ui.cards[0]?.buttons.some((b) => b.startsWith("Pay")), JSON.stringify(ui.cards));

    const approved = await opsScript("approve", ref);
    assert("onsite: ops script approves the quote", approved.code === 0 && approved.json?.job?.status === "approved", approved.out.slice(0, 300));

    await page.goto(`${SITE}/account`);
    await waitIn(page, () => document.querySelectorAll("#onsite-list .onsite-job button").length > 1, 80);
    ui = await onsiteCards(page);
    assert(
      "onsite: approved quote shows lines, support days and Pay",
      /9,000/.test(ui.cards[0]?.text) && /2,000/.test(ui.cards[0]?.text) && /30 days/.test(ui.cards[0]?.text) && ui.cards[0]?.buttons.some((b) => /^Pay .*12,000/.test(b)),
      JSON.stringify(ui.cards)
    );
    assert(
      "onsite: customer is told the refund rule, never the agent's days or percentages",
      /part not yet paid to the agent/.test(ui.cards[0]?.text || "") && !/20 days|45 days|50%|25%/.test(ui.cards[0]?.text || ""),
      ui.cards[0]?.text
    );
    await shot(page, "onsite-05-quote");
    await setWidth(page, 390);
    await shot(page, "onsite-05-quote-phone");
    await setWidth(page, 1280);

    assert("onsite: Pay clicked", await clickCardButton(page, "Pay"));
    await waitIn(page, () => ![...document.querySelectorAll("#onsite-list button")].some((b) => b.textContent.trim().startsWith("Pay")), 80);
    ui = await onsiteCards(page);
    assert("onsite: paid (mock), agent told to go ahead", ui.cards[0] && !ui.cards[0].buttons.some((b) => b.startsWith("Pay")), JSON.stringify(ui));
    await shot(page, "onsite-06-paid");

    await page.goto(agentUrl);
    await waitIn(page, () => document.getElementById("agent-pay-card")?.hidden === false, 80);
    const pay = await page.evaluate(() => ({
      total: document.getElementById("agent-pay-total")?.textContent || "",
      parts: [...document.querySelectorAll("#agent-parts li")].map((l) => (l.textContent || "").trim()),
      done: document.getElementById("agent-done-card")?.hidden === false,
    }));
    assert(
      "onsite: agent sees ₹9,000 in two parts with their days (default plan)",
      /9,000/.test(pay.total) && pay.parts.length === 2 && /20 days after the shop is running/.test(pay.parts[0]) && /45 days/.test(pay.parts[1]) && pay.done,
      JSON.stringify(pay)
    );
    await shot(page, "onsite-07-agent-paid");

    // Nothing is due to the agent at payment.
    const listDue = await opsScript("list", "due");
    assert("onsite: nothing due to the agent at payment", !(listDue.json?.jobs || []).some((j) => j.job_ref === ref), listDue.out.slice(0, 300));
    const early = await opsScript("paid", ref, "1", "UTR-EARLY");
    assert("onsite: part 1 cannot be paid before the shop runs", early.code !== 0 && /payout_not_due/.test(early.out), early.out.slice(0, 200));

    await page.evaluate(() => {
      document.getElementById("agent-done-note").value = "Menu and printers done.";
      document.getElementById("btn-agent-done").click();
    });
    await waitIn(page, () => document.getElementById("agent-done-card")?.hidden === true, 80);

    await page.goto(`${SITE}/account`);
    await waitIn(page, () => [...document.querySelectorAll("#onsite-list button")].some((b) => b.textContent.trim() === "My shop is running"), 80);
    assert("onsite: customer confirms the shop is running", await clickCardButton(page, "My shop is running"));
    await waitIn(page, () => ![...document.querySelectorAll("#onsite-list button")].some((b) => b.textContent.trim() === "My shop is running"), 80);
    ui = await onsiteCards(page);
    assert("onsite: support period shown, complaint possible", /Support from/.test(ui.cards[0]?.text || "") && ui.cards[0].buttons.includes("I'm not satisfied"), JSON.stringify(ui.cards));
    await shot(page, "onsite-08-running");

    // The agent now sees the day each part falls due.
    await page.goto(agentUrl);
    await waitIn(page, () => document.querySelectorAll("#agent-parts li").length === 2, 80);
    const dueParts = await page.evaluate(() => [...document.querySelectorAll("#agent-parts li")].map((l) => (l.textContent || "").trim()));
    assert("onsite: agent sees each part's due day", dueParts.every((t) => /due on \w+/.test(t)), JSON.stringify(dueParts));
    await shot(page, "onsite-08b-agent-due-days");

    // Gotigin and the agent agree to pay part 1 now: support moves its day.
    const moved = await opsScript("due", ref, "1", "now", "agreed by phone");
    assert("onsite: ops script moves part 1 to today", moved.code === 0, moved.out.slice(0, 300));
    const paid1 = await opsScript("paid", ref, "1", "UTR-TEST-1");
    assert("onsite: ops script records part 1 paid", paid1.code === 0, paid1.out.slice(0, 300));
    const early2 = await opsScript("paid", ref, "2", "UTR-EARLY-2");
    assert("onsite: part 2 cannot be paid before its day", early2.code !== 0 && /payout_not_due/.test(early2.out), early2.out.slice(0, 200));
    await page.goto(`${SITE}/account`);
    await waitIn(page, () => [...document.querySelectorAll("#onsite-list button")].some((b) => b.textContent.trim() === "I'm not satisfied"), 80);

    await clickCardButton(page, "I'm not satisfied");
    const rule = await page.evaluate(() => document.querySelector(".onsite-complaint")?.textContent || "");
    assert("onsite: complaint form says what can come back (₹4,500)", /4,500/.test(rule), rule);
    await shot(page, "onsite-09-complaint");
    await page.evaluate(() => {
      const f = document.querySelector(".onsite-complaint");
      f.querySelector("textarea").value = "The second printer still does not print.";
      f.requestSubmit();
    });
    await waitIn(page, () => !document.querySelector(".onsite-complaint"), 80);

    const shown2 = await opsScript("show", ref);
    const held = (shown2.json?.job?.payouts || shown2.json?.payouts || []).filter((p) => p.status === "held").length;
    assert("onsite: complaint holds the agent's unpaid part", held === 1, shown2.out.slice(0, 400));
    const refund = await opsScript("refund", ref, "Printer never fixed.");
    assert("onsite: ops script refunds only the unpaid parts", refund.code === 0 && /450000/.test(refund.out), refund.out.slice(0, 400));

    await page.goto(`${SITE}/account`);
    await waitIn(page, () => /refund/i.test(document.querySelector("#onsite-list .onsite-job")?.textContent || ""), 80);
    ui = await onsiteCards(page);
    assert("onsite: customer sees the refund, no more buttons", /4,500/.test(ui.cards[0]?.text || "") && ui.cards[0].buttons.length === 0, JSON.stringify(ui.cards));
    await shot(page, "onsite-10-refunded");

    // Another language, phone width.
    await page.evaluate(() => localStorage.setItem("gotigin.site.lang", "hi"));
    await page.goto(`${SITE}/account`);
    await setWidth(page, 390);
    await waitIn(page, () => document.documentElement.lang === "hi" && /[\u0900-\u097F]/.test(document.getElementById("onsite-heading")?.textContent || ""), 80);
    assert("onsite: card is in Hindi", /[\u0900-\u097F]/.test(await page.evaluate(() => document.getElementById("onsite-heading")?.textContent || "")));
    await shot(page, "onsite-11-hindi-phone");
    await page.goto(agentUrl);
    await waitIn(page, () => /[\u0900-\u097F]/.test(document.getElementById("agent-job-heading")?.textContent || ""), 80);
    await shot(page, "onsite-12-agent-hindi-phone");
    await page.evaluate(() => localStorage.removeItem("gotigin.site.lang"));

    // A link that was replaced or typed wrong.
    await page.goto("about:blank");
    await page.goto(`${SITE}/agent-job/#t=${"0".repeat(64)}`);
    await waitIn(page, () => document.getElementById("auth-error")?.hidden === false, 80);
    assert("onsite: a wrong agent link says so", await page.evaluate(() => document.getElementById("auth-error")?.hidden === false));

    const scriptErrors = errors.filter((e) => e && !/favicon|ResizeObserver|status of 40\d|Failed to load resource/i.test(e));
    assert("onsite: no page script errors", scriptErrors.length === 0, scriptErrors.slice(0, 3).join(" | "));
  });
}

// --- A sales agent forgotten at checkout (/account "Your shops") -----------

/** The sales agent box of each shop line on /account. */
async function salesAgentUi(page) {
  return page.evaluate(() =>
    [...document.querySelectorAll("#shop-list .plan-row")].map((row) => ({
      name: row.querySelector("strong")?.textContent || "",
      box: row.querySelector(".sales-agent-box")?.textContent || "",
      input: !!row.querySelector(".sales-agent-box input"),
      msg: row.querySelector(".sales-agent-msg")?.textContent || "",
    }))
  );
}

async function salesAgentCycle() {
  if (!OPS_TOKEN) {
    pass("sales agent: skipped (no OPS_TOKEN)");
    return;
  }
  const tag = Date.now();
  const pw = "Test-pass-1234!";
  const seller = `ag_late_${tag}`;
  const helper = `ag_help_${tag}`;
  for (const [id, type, name] of [
    [seller, "sales", "Late Seller"],
    [helper, "support", "Only Onsite"],
  ]) {
    const made = await opsCall("POST", "/v1/ops/agents", {
      agent_id: id,
      login_email: `${id}@example.test`,
      display_name: name,
      agent_type: type,
    });
    assert(`sales agent: ${type} agent made`, made.status === 200 || made.status === 201, JSON.stringify(made.json));
  }
  await withBrowser(async ({ page, errors }) => {
    const owner = await freshAccount(page, `realapi-late-${tag}@example.test`, pw, true);
    assert("sales agent: customer account made", owner.ok && owner.verified, owner.err || "");
    const bought = randomUUID();
    const unbought = randomUUID();
    for (const [id, name] of [
      [bought, "Paid Late Shop"],
      [unbought, "Free Shop"],
    ]) {
      const r = await api("POST", "/v1/sync/books", { token: owner.token, body: { books_id: id, display_name: name } });
      assert(`sales agent: ${name} registered`, r.status === 200 || r.status === 201, `${r.status}`);
    }
    // Paid without an agent id (mock payment, as the account page does).
    const co = await api("POST", "/v1/billing/checkout", {
      token: owner.token,
      body: { plan_id: "live_cloud", books_id: bought, provider: "mock" },
    });
    const done = await api("POST", "/v1/billing/sandbox/complete", {
      token: owner.token,
      body: { checkout_id: co.json?.checkout_id },
    });
    assert("sales agent: first year paid without an agent", done.json?.outcome === "activated", JSON.stringify(done.json));

    await page.goto(`${SITE}/account`);
    const ready = await waitIn(page, () => document.querySelector("#shop-list .sales-agent-box input") !== null, 80);
    let ui = await salesAgentUi(page);
    const paidRow = ui.find((r) => r.name === "Paid Late Shop");
    const freeRow = ui.find((r) => r.name === "Free Shop");
    assert("sales agent: the paid shop offers to add the agent, with its last day", ready && paidRow?.input && /until/.test(paidRow.box), JSON.stringify(ui));
    assert("sales agent: the page says onsite help has no time limit", /no time limit/.test(paidRow?.box || "") && /Onsite help from an agent/.test(paidRow?.box || ""), paidRow?.box);
    assert("sales agent: a shop with no cloud year shows nothing", freeRow && freeRow.box === "", JSON.stringify(freeRow));
    await shot(page, "sales-agent-1-can-add");

    const tryAgent = async (id) => {
      await page.evaluate((agentId) => {
        const row = [...document.querySelectorAll("#shop-list .plan-row")].find((r) => r.querySelector("strong")?.textContent === "Paid Late Shop");
        const input = row.querySelector(".sales-agent-box input");
        input.value = agentId;
        row.querySelector(".sales-agent-box button").click();
      }, id);
    };
    await tryAgent(helper);
    await waitIn(page, () => /does not sell/.test(document.querySelector(".sales-agent-msg")?.textContent || ""), 60);
    ui = await salesAgentUi(page);
    assert("sales agent: an onsite-only agent is refused in words", /does not sell cloud years/.test(ui.find((r) => r.name === "Paid Late Shop")?.msg || ""), JSON.stringify(ui));
    await tryAgent("ag_nobody_at_all");
    await waitIn(page, () => /No active agent/.test(document.querySelector(".sales-agent-msg")?.textContent || ""), 60);
    assert("sales agent: an unknown id is refused in words", true);
    await tryAgent(seller.toUpperCase());
    const recorded = await waitIn(
      page,
      () => /Sales agent: Late Seller/.test(document.querySelector("#shop-list .sales-agent-box")?.textContent || ""),
      80
    );
    ui = await salesAgentUi(page);
    const after = ui.find((r) => r.name === "Paid Late Shop");
    assert("sales agent: added, the shop now names its agent", recorded && after && !after.input && after.box.includes(seller), JSON.stringify(after));
    await shot(page, "sales-agent-2-recorded");
    const owed = await opsCall("GET", "/v1/ops/commissions?limit=500");
    const share = (owed.json?.entries || []).find((e) => e.agent_id === seller);
    assert("sales agent: Gotigin's list owes the agent 10% of the year", share && share.owed_paise === 50000 && share.status === "pending", JSON.stringify(share));

    // Marked paid, then the year refunded: the paid share stays and is reported.
    const paidMark = await opsCall("POST", `/v1/ops/commissions/${share?.entry_id}/paid`, {
      paid_on: new Date().toISOString().slice(0, 10),
      method: "bank",
      reference: "NEFT-REALAPI",
    });
    assert("sales agent: share marked paid", paidMark.status === 200 && paidMark.json?.entry?.status === "paid", JSON.stringify(paidMark.json));
    const twice = await opsCall("POST", `/v1/ops/commissions/${share?.entry_id}/paid`, { paid_on: "2026-12-29", method: "upi", reference: "x" });
    assert("sales agent: never marked paid twice", twice.status === 409, `${twice.status}`);
    const removed = await opsCall("POST", "/v1/ops/entitlements/remove", { books_id: bought });
    assert(
      "sales agent: refund leaves the paid share and reports it",
      removed.status === 200 && (removed.json?.agent_share_cancelled || []).length === 0 && removed.json?.agent_share_already_paid?.[0]?.paid_reference === "NEFT-REALAPI",
      JSON.stringify(removed.json)
    );

    // A refunded year with an unpaid share: cancelled; the page then shows nothing.
    const third = randomUUID();
    await api("POST", "/v1/sync/books", { token: owner.token, body: { books_id: third, display_name: "Refund Shop" } });
    const co3 = await api("POST", "/v1/billing/checkout", {
      token: owner.token,
      body: { plan_id: "live_cloud", books_id: third, provider: "mock", agent_id: seller, purchase_role: "sales" },
    });
    await api("POST", "/v1/billing/sandbox/complete", { token: owner.token, body: { checkout_id: co3.json?.checkout_id } });
    const cancelled = await opsCall("POST", "/v1/ops/entitlements/remove", { books_id: third });
    assert("sales agent: a refund cancels the unpaid share", cancelled.json?.agent_share_cancelled?.[0]?.status === "void", JSON.stringify(cancelled.json));

    // Hindi, phone width: the box is translated and fits.
    const fourth = randomUUID();
    await api("POST", "/v1/sync/books", { token: owner.token, body: { books_id: fourth, display_name: "Hindi Shop" } });
    const co4 = await api("POST", "/v1/billing/checkout", { token: owner.token, body: { plan_id: "live_cloud", books_id: fourth, provider: "mock" } });
    await api("POST", "/v1/billing/sandbox/complete", { token: owner.token, body: { checkout_id: co4.json?.checkout_id } });
    await setWidth(page, 390);
    await page.evaluate(() => localStorage.setItem("gotigin.site.lang", "hi"));
    await page.goto(`${SITE}/account`);
    const hindi = await waitIn(page, () => /[\u0900-\u097F]/.test(document.querySelector("#shop-list .sales-agent-box")?.textContent || ""), 80);
    const fits = await page.evaluate(() => {
      const b = document.querySelector("#shop-list .sales-agent-box");
      return b ? b.scrollWidth <= b.clientWidth + 1 && document.documentElement.scrollWidth <= window.innerWidth + 1 : false;
    });
    assert("sales agent: Hindi box on a phone, nothing wider than the screen", hindi && fits);
    await shot(page, "sales-agent-3-hindi-phone");
    await page.evaluate(() => localStorage.removeItem("gotigin.site.lang"));
    await setWidth(page, 1280);

    const scriptErrors = errors.filter((e) => e && !/favicon|ResizeObserver|status of 4\d\d|Failed to load resource/i.test(e));
    assert("sales agent: no page script errors", scriptErrors.length === 0, scriptErrors.slice(0, 3).join(" | "));
  });
}

async function main() {
  const health = await api("GET", "/healthz");
  assert("API healthz", health.status === 200 && health.json?.ok === true, JSON.stringify(health.json));

  const booksId = randomUUID();
  const booksUpper = booksId.toUpperCase();
  const email = `realapi-${Date.now()}@example.test`;
  const password = "Test-pass-1234!";
  const otherEmail = `realapi-b-${Date.now()}@example.test`;

  await withBrowser(async ({ page, errors }) => {
    // --- Account A: register via Auth Emulator helpers on the page ---
    await page.goto(`${SITE}/account`);
    // Wait for the deferred firebase/account bundles to publish helpers.
    let helpersReady = false;
    for (let i = 0; i < 50; i++) {
      helpersReady = await page.evaluate(
        () => typeof window.__SITE_REGISTER_EMAIL__ === "function"
      );
      if (helpersReady) break;
      await sleep(100);
    }
    assert(
      "account page published auth helpers",
      helpersReady,
      helpersReady ? "ok" : "timed out waiting for __SITE_REGISTER_EMAIL__"
    );
    const registered = await page.evaluate(
      async (em, pw) => {
        try {
          const cred = await window.__SITE_REGISTER_EMAIL__(em, pw);
          const token = await cred.user.getIdToken();
          return { ok: true, uid: cred.user.uid, token };
        } catch (e) {
          return { ok: false, err: String(e?.message || e) };
        }
      },
      email,
      password
    );
    assert("register account A on Auth Emulator", registered.ok, registered.err || registered.uid);
    const tokenA = registered.token;

    // Register the shop the way the app does (POST /v1/sync/books).
    const ensured = await api("POST", "/v1/sync/books", {
      token: tokenA,
      body: { books_id: booksId, display_name: "Real-API Smoke Shop" },
    });
    assert(
      "register shop as the app does",
      ensured.status === 200 || ensured.status === 201,
      `${ensured.status} ${JSON.stringify(ensured.json)}`
    );

    // Shop page with books id in capitals — field filled, param stripped.
    await page.goto(`${SITE}/shop?books=${booksUpper}`);
    await sleep(600);
    const shopState = await page.evaluate(() => {
      return {
        booksValue: String(document.querySelector("#shop-catalog .shop-id-line code")?.textContent || ""),
        href: location.href,
        hasCheckout: !!document.getElementById("shop-checkout"),
        catalogKids: document.getElementById("shop-catalog")?.children?.length || 0,
      };
    });
    assert(
      "shop pays for the shop sent in ?books= (capitals ok)",
      shopState.booksValue.toLowerCase() === booksId.toLowerCase(),
      `field=${shopState.booksValue}`
    );
    assert("shop strips books= from the address", !shopState.href.includes("books="), shopState.href);
    assert("shop paints catalog and cart chrome", shopState.catalogKids >= 1 && shopState.hasCheckout);
    // The id is kept for the tab, not read again from an address: a reload
    // keeps it.
    await page.goto(`${SITE}/shop`);
    await sleep(500);
    const reloaded = await shopFieldAndCart(page);
    assert("a reload keeps the tab's Books id", reloaded.books.toLowerCase() === booksId, JSON.stringify(reloaded));
    await page.goto(`${SITE}/shop?books=${booksId}`);
    await sleep(500);

    // Add live cloud (default 10 GB) and Checkout that line.
    await page.evaluate(() => {
      const btns = [...document.querySelectorAll("#shop-catalog .btn-primary")];
      const add = btns.find((b) => /add to cart/i.test(b.textContent || ""));
      if (!add) throw new Error("no Add to cart on live cloud");
      add.click();
    });
    await sleep(300);
    const cartBefore = await page.evaluate(() => ({
      emptyHidden: document.getElementById("shop-cart-empty")?.hidden === true,
      rows: document.querySelectorAll("#shop-cart-lines .shop-cart-row").length,
      status: document.getElementById("shop-status")?.textContent || "",
    }));
    assert("live cloud line is in the cart", cartBefore.rows === 1 && cartBefore.emptyHidden, JSON.stringify(cartBefore));

    await page.evaluate(() => {
      const pay = document.querySelector("#shop-cart-lines .btn-primary");
      if (!pay) throw new Error("no per-line Checkout");
      pay.click();
    });
    // The account page asks for an optional agent before payment
    // (docs/CLOUD_PLANS.md § agents): nothing starts until the owner goes on,
    // with an agent or without one.
    const gateShown = await waitIn(page, () => document.getElementById("card-agent")?.hidden === false, 80);
    assert("checkout stops at the optional agent step", gateShown);
    const gateOnTop = await page.evaluate(() => {
      const card = document.getElementById("card-agent");
      return !!card && card.parentElement?.firstElementChild === card;
    });
    assert("the agent step is the first card on the page", gateOnTop);
    const nobody = await lookUpAgent(page, `ag_nobody_${Date.now()}`);
    assert(
      "an unknown agent id is refused, no role offered",
      /no active agent/i.test(nobody.status) && nobody.chips.length === 0 && !nobody.rolesShown,
      JSON.stringify(nobody)
    );
    const tag = Date.now().toString(36);
    const agents = { sales: `ag_s_${tag}`, support: `ag_sup_${tag}`, sales_and_support: `ag_ss_${tag}` };
    if (OPS_TOKEN) {
      for (const [agentType, agentId] of Object.entries(agents)) {
        const made = await opsCall("POST", "/v1/ops/agents", {
          agent_id: agentId,
          agent_type: agentType,
          login_email: `${agentId}@example.test`,
          display_name: `Smoke ${agentType}`,
        });
        assert(`ops makes a ${agentType} agent`, made.status === 200 || made.status === 201, `${made.status} ${JSON.stringify(made.json)}`);
      }
      // A shop's first purchase: only Sales is offered, to agents whose type
      // includes sales. Onsite support is quoted per job (CLOUD_PLANS.md
      // §2.4), so a support agent has no purchase role at all.
      for (const [agentType, want] of [
        ["sales", ["Sales"]],
        ["support", []],
        ["sales_and_support", ["Sales"]],
      ]) {
        const ui = await lookUpAgent(page, agents[agentType]);
        assert(
          `first purchase: a ${agentType} agent offers ${want.join(" / ") || "no role"}`,
          JSON.stringify(ui.chips) === JSON.stringify(want) &&
            (want.length > 0 || /no purchase role/i.test(ui.status)),
          JSON.stringify(ui)
        );
      }
      // The one role is picked for the owner.
      const picked = await page.evaluate(() =>
        [...document.querySelectorAll("#agent-role-chips .agent-role-chip")].map((c) => c.getAttribute("aria-pressed"))
      );
      assert("the only role (Sales) is already picked", JSON.stringify(picked) === JSON.stringify(["true"]), JSON.stringify(picked));

      // A page opened before the change still sends Support: the cloud
      // refuses it and the page says so in plain words, nothing is paid.
      await page.evaluate(() => {
        const real = window.fetch;
        window.__oldPageFetch = real;
        window.fetch = (url, init) => {
          if (String(url).includes("/v1/billing/checkout") && init && typeof init.body === "string") {
            const body = JSON.parse(init.body);
            if (body.purchase_role) body.purchase_role = "support";
            init = { ...init, body: JSON.stringify(body) };
          }
          return real(url, init);
        };
      });
      await click(page, "#btn-agent-continue");
      const oldPage = await waitIn(
        page,
        () => /no purchase role available/i.test(document.getElementById("auth-error")?.textContent || ""),
        80
      );
      const oldPageText = await page.evaluate(() => document.getElementById("auth-error")?.textContent || "");
      assert("an old page sending Support is told the agent has no purchase role", oldPage, oldPageText);
      await page.evaluate(() => {
        window.fetch = window.__oldPageFetch;
      });
      const stillUnpaid = await api("GET", `/v1/sync/books/${booksId}/status`, { token: tokenA });
      assert(
        "the refused Support checkout paid nothing",
        stillUnpaid.json?.entitlement?.plan_id !== "live_cloud",
        JSON.stringify(stillUnpaid.json?.entitlement || {})
      );

      // Start again from the shop page and pay with the Sales role.
      await page.goto(`${SITE}/shop?books=${booksId}`);
      await sleep(600);
      const hasLine = await page.evaluate(() => document.querySelectorAll("#shop-cart-lines .shop-cart-row").length);
      if (!hasLine) await addLiveCloud(page);
      await page.evaluate(() => document.querySelector("#shop-cart-lines .btn-primary")?.click());
      const gateAgain = await waitIn(page, () => document.getElementById("card-agent")?.hidden === false, 80);
      assert("the agent step comes back after the refusal", gateAgain);
      const ss = await lookUpAgent(page, agents.sales_and_support);
      assert("the sales & support agent offers Sales", JSON.stringify(ss.chips) === JSON.stringify(["Sales"]), JSON.stringify(ss));
      await click(page, "#btn-agent-continue");
    } else {
      console.log("SKIP agent roles and commission (OPS_TOKEN not set)");
      await click(page, "#btn-agent-skip");
    }
    // Account page auto-checkout (mock) after sign-in session is still there.
    await sleep(2000);
    const afterPay = await page.evaluate(async () => {
      const status =
        document.getElementById("auth-error")?.textContent ||
        document.getElementById("auth-ok")?.textContent ||
        document.getElementById("auth-status")?.textContent ||
        document.getElementById("billing-status")?.textContent ||
        "";
      const href = location.href;
      let cart = [];
      try {
        cart = JSON.parse(localStorage.getItem("kumkaj.cloud.cart.khaynjo.v4") || "[]");
        if (!Array.isArray(cart)) cart = [];
      } catch {
        cart = [];
      }
      return { status, href, cartLen: cart.length, path: location.pathname };
    });
    assert("checkout navigated to account", afterPay.path.includes("/account"), afterPay.href);
    assert(
      "mock checkout left the paid line out of the cart",
      afterPay.cartLen === 0,
      JSON.stringify(afterPay)
    );

    const status = await api("GET", `/v1/sync/books/${booksId}/status`, { token: tokenA });
    const ent = status.json?.entitlement || {};
    assert(
      "shop is live_cloud / live after mock pay",
      status.status === 200 && ent.plan_id === "live_cloud" && ent.state === "live",
      JSON.stringify(ent)
    );
    assert("entitlement is 10 GB", ent.quota_gb === 10, JSON.stringify(ent));
    assert("messaging_allowed is true", status.json?.messaging_allowed === true, JSON.stringify(status.json));

    // The account page lists this shop with its own plan, and a Buy or
    // renew button that opens the shop page for that shop.
    await page.goto(`${SITE}/account`);
    const shopsShown = await waitIn(
      page,
      () => document.getElementById("card-shops")?.hidden === false && document.querySelectorAll("#shop-list .plan-row").length > 0,
      80
    );
    const shopsUi = await page.evaluate(() => ({
      rows: [...document.querySelectorAll("#shop-list .plan-row")].map((r) => ({
        text: r.textContent,
        href: r.querySelector("a")?.getAttribute("href") || "",
      })),
      planRow: !!document.getElementById("session-cloud-plan"),
    }));
    assert("the account page lists the account's shops", shopsShown, JSON.stringify(shopsUi));
    const ours = shopsUi.rows.find((r) => r.href.toLowerCase() === `/shop?books=${booksId}`);
    assert(
      "the paid shop shows its own plan and until date",
      ours && /Live cloud · 10 GB · until \d{4}-\d{2}-\d{2}/.test(ours.text) && /Buy or renew cloud/.test(ours.text),
      JSON.stringify(shopsUi)
    );
    assert("no account-wide plan line is shown", !shopsUi.planRow);

    if (OPS_TOKEN) {
      // Gotigin owes the agent 10 % of the price for the sale, and only
      // that one row was written (the refused Support checkout wrote none).
      const owed = await opsCall("GET", "/v1/ops/commissions?limit=500");
      const mine = (owed.json?.entries || []).filter((e) => e.books_id === booksId);
      const entry = mine[0];
      assert(
        "commission: the agent is owed 10 % of ₹5,000 for Sales, one row",
        mine.length === 1 &&
          entry.agent_id === agents.sales_and_support &&
          entry.purchase_role === "sales" &&
          entry.rate_bps === 1000 &&
          entry.selling_price_paise === 500000 &&
          entry.owed_paise === 50000,
        JSON.stringify(mine.length ? mine : owed.json)
      );

      // The same shop again (a renewal): no agent has a role left, and the
      // API refuses Sales and Support alike.
      await page.goto(`${SITE}/shop?books=${booksId}`);
      await sleep(600);
      await addLiveCloud(page);
      await page.evaluate(() => document.querySelector("#shop-cart-lines .btn-primary")?.click());
      const again = await waitIn(page, () => document.getElementById("card-agent")?.hidden === false, 80);
      assert("a renewal stops at the agent step too", again);
      const sales = await lookUpAgent(page, agents.sales);
      assert(
        "renewal: a sales agent has no role for this shop",
        sales.chips.length === 0 && /no purchase role/i.test(sales.status),
        JSON.stringify(sales)
      );
      const both = await lookUpAgent(page, agents.sales_and_support);
      assert(
        "renewal: a sales & support agent has no role for this shop",
        both.chips.length === 0 && /no purchase role/i.test(both.status),
        JSON.stringify(both)
      );
      for (const role of ["sales", "support"]) {
        const forced = await api("POST", "/v1/billing/checkout", {
          token: tokenA,
          body: {
            plan_id: "live_cloud",
            books_id: booksId,
            quota_gb: 10,
            speed_mbps: 2.5,
            provider: "mock",
            agent_id: agents.sales_and_support,
            purchase_role: role,
          },
        });
        assert(
          `renewal: the API refuses the ${role} role`,
          forced.status === 400 && forced.json?.code === "agent_role_not_allowed",
          `${forced.status} ${JSON.stringify(forced.json)}`
        );
      }
      await click(page, "#btn-agent-skip");
      await sleep(2000);
      const renewed = await page.evaluate(() => {
        try {
          const v = JSON.parse(localStorage.getItem("kumkaj.cloud.cart.khaynjo.v4") || "[]");
          return Array.isArray(v) ? v.length : -1;
        } catch {
          return -1;
        }
      });
      assert("a renewal without an agent is paid and leaves the cart", renewed === 0, String(renewed));
    }

    // A shop id that is not this account's (never created in the app, or
    // another account's): nobody can buy a year for it. The shop page says so
    // and pays for one of the account's own shops instead; the API refuses a
    // checkout for it all the same.
    const ghost = randomUUID();
    await page.goto(`${SITE}/shop?books=${ghost}`);
    await sleep(800);
    const ghostUi = await page.evaluate(() => ({
      text: document.getElementById("shop-catalog")?.textContent || "",
      paysFor: document.querySelector("#shop-catalog .shop-id-line code")?.textContent || "",
    }));
    assert(
      "unknown shop: the shop page says it is not linked to this account",
      /not linked to this account/.test(ghostUi.text),
      JSON.stringify(ghostUi)
    );
    assert(
      "unknown shop: the page does not pay for it",
      ghostUi.paysFor.toLowerCase() !== ghost,
      JSON.stringify(ghostUi)
    );
    const ghostBuy = await api("POST", "/v1/billing/checkout", {
      token: tokenA,
      body: { plan_id: "live_cloud", books_id: ghost, quota_gb: 10, provider: "mock" },
    });
    assert(
      "unknown shop: the API refuses its checkout",
      ghostBuy.status >= 400,
      `${ghostBuy.status} ${JSON.stringify(ghostBuy.json)}`
    );

    // Sign out from the shop page's own menu: the shop and the cart go, and
    // a reload does not bring them back.
    await page.goto(`${SITE}/shop`);
    await sleep(800);
    // The tab still holds the id it was sent, so the owner picks their shop.
    await page.evaluate((id) => {
      const pick = document.getElementById("shop-books-pick");
      if (!pick || pick.tagName !== "SELECT") throw new Error("no shop picker");
      pick.value = id;
      pick.dispatchEvent(new Event("change", { bubbles: true }));
    }, booksId);
    await sleep(300);
    await addLiveCloud(page);
    const beforeOut = await shopFieldAndCart(page);
    assert(
      "before sign-out the shop shows the account's shop and the cart",
      beforeOut.books.toLowerCase() === booksId && beforeOut.rows >= 1,
      JSON.stringify(beforeOut)
    );
    const avatar = await waitIn(page, () => !!document.querySelector(".site-auth-avatar"), 80);
    assert("the shop page shows the signed-in menu", avatar);
    await click(page, ".site-auth-avatar");
    await sleep(200);
    await click(page, ".site-auth-logout");
    await sleep(1000);
    const afterOut = await shopFieldAndCart(page);
    assert(
      "shop sign-out empties the Books id and the cart",
      afterOut.books === "" && afterOut.rows === 0 && afterOut.kept === "" && afterOut.stored === 0,
      JSON.stringify(afterOut)
    );
    await page.goto(`${SITE}/shop`);
    await sleep(800);
    const afterOutReload = await shopFieldAndCart(page);
    assert(
      "after a reload they stay empty",
      afterOutReload.books === "" && afterOutReload.rows === 0,
      JSON.stringify(afterOutReload)
    );

    // Another account cannot entitle the first shop.
    await page.goto(`${SITE}/account`);
    await waitIn(page, () => typeof window.__SITE_REGISTER_EMAIL__ === "function", 50);
    const registeredB = await page.evaluate(
      async (em, pw) => {
        try {
          const cred = await window.__SITE_REGISTER_EMAIL__(em, pw);
          return { ok: true, token: await cred.user.getIdToken() };
        } catch (e) {
          return { ok: false, err: String(e?.message || e) };
        }
      },
      otherEmail,
      password
    );
    assert("register account B", registeredB.ok, registeredB.err);
    const hijack = await api("POST", "/v1/billing/checkout", {
      token: registeredB.token,
      body: {
        plan_id: "live_cloud",
        books_id: booksId,
        quota_gb: 10,
        speed_mbps: 2.5,
        provider: "mock",
      },
    });
    assert(
      "another account cannot checkout the shop",
      hijack.status >= 400,
      `${hijack.status} ${JSON.stringify(hijack.json)}`
    );
    const statusAgain = await api("GET", `/v1/sync/books/${booksId}/status`, { token: tokenA });
    assert(
      "shop term unchanged after foreign checkout attempt",
      statusAgain.json?.entitlement?.plan_id === "live_cloud" &&
        statusAgain.json?.entitlement?.state === "live",
      JSON.stringify(statusAgain.json?.entitlement)
    );

    // Sign out on the account page: the shop page shows no Books id and no
    // cart afterwards, also after a reload.
    // Account B's own shop, made the way the app does.
    const booksB = randomUUID();
    const ensuredB = await api("POST", "/v1/sync/books", {
      token: registeredB.token,
      body: { books_id: booksB, display_name: "Real-API Smoke Shop B" },
    });
    assert("register account B's shop", ensuredB.status === 200 || ensuredB.status === 201, String(ensuredB.status));
    await page.goto(`${SITE}/shop?books=${booksB}`);
    await sleep(800);
    await addLiveCloud(page);
    const beforeAcctOut = await shopFieldAndCart(page);
    assert(
      "account B has its shop and a cart line on the shop page",
      beforeAcctOut.books.toLowerCase() === booksB && beforeAcctOut.rows === 1,
      JSON.stringify(beforeAcctOut)
    );
    await page.goto(`${SITE}/account`);
    const outButton = await waitIn(
      page,
      () => {
        const b = document.getElementById("btn-signout");
        return !!b && b.offsetParent !== null;
      },
      80
    );
    assert("the account page shows Sign out", outButton);
    await click(page, "#btn-signout");
    await sleep(1000);
    await page.goto(`${SITE}/shop`);
    await sleep(800);
    const afterAcctOut = await shopFieldAndCart(page);
    assert(
      "account sign-out empties the shop's Books id and cart",
      afterAcctOut.books === "" && afterAcctOut.rows === 0 && afterAcctOut.kept === "" && afterAcctOut.stored === 0,
      JSON.stringify(afterAcctOut)
    );
    await page.goto(`${SITE}/shop`);
    await sleep(800);
    const afterAcctReload = await shopFieldAndCart(page);
    assert(
      "and they stay empty after a reload",
      afterAcctReload.books === "" && afterAcctReload.rows === 0,
      JSON.stringify(afterAcctReload)
    );

    // Expected 400s from refused checkouts show up as Chromium "Failed to load
    // resource" log lines — those are not script faults.
    const scriptErrors = errors.filter(
      (e) =>
        e &&
        !/favicon|ResizeObserver|status of 400|Failed to load resource/i.test(e)
    );
    assert("no page script errors", scriptErrors.length === 0, scriptErrors.slice(0, 3).join(" | "));
  });

  await deletionCycle();
  await onsiteCycle();
  await salesAgentCycle();

  if (failed) {
    console.log(`REAL-API SITE RUN FAILED (${passed} passed, ${failed} failed)`);
    process.exit(1);
  }
  console.log(`REAL-API SITE RUN OK (${passed} checks)`);
}

main().catch((err) => {
  console.error(err);
  console.log("REAL-API SITE RUN FAILED");
  process.exit(1);
});
