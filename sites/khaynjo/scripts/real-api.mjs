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
      // A shop's first purchase: the roles follow the agent's type.
      for (const [agentType, want] of [
        ["sales", ["Sales"]],
        ["support", ["Support"]],
        ["sales_and_support", ["Sales", "Support", "Sales & Support"]],
      ]) {
        const ui = await lookUpAgent(page, agents[agentType]);
        assert(`first purchase: a ${agentType} agent offers ${want.join(" / ")}`, JSON.stringify(ui.chips) === JSON.stringify(want), JSON.stringify(ui));
      }
      // Several roles: none is picked for the owner.
      await click(page, "#btn-agent-continue");
      await sleep(500);
      const unpicked = await agentUi(page);
      assert("going on without picking a role is refused", unpicked.shown && /choose how/i.test(unpicked.status), JSON.stringify(unpicked));
      await page.evaluate(() => {
        const chip = [...document.querySelectorAll("#agent-role-chips .agent-role-chip")].find(
          (c) => (c.textContent || "").trim() === "Sales & Support"
        );
        if (!chip) throw new Error("no Sales & Support chip");
        chip.click();
      });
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
      // Gotigin owes the agent 20 % of the price for sales & support.
      const owed = await opsCall("GET", "/v1/ops/commissions?limit=500");
      const entry = (owed.json?.entries || []).find((e) => e.books_id === booksId);
      assert(
        "commission: the sales & support agent is owed 20 % of ₹5,000",
        entry &&
          entry.agent_id === agents.sales_and_support &&
          entry.purchase_role === "sales_and_support" &&
          entry.rate_bps === 2000 &&
          entry.selling_price_paise === 500000 &&
          entry.owed_paise === 100000,
        JSON.stringify(entry || owed.json)
      );

      // The same shop again (a renewal): a sales agent has no role left, a
      // sales & support agent only Support — and the API refuses the rest.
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
      assert("renewal: a sales & support agent offers Support only", JSON.stringify(both.chips) === JSON.stringify(["Support"]), JSON.stringify(both));
      const forced = await api("POST", "/v1/billing/checkout", {
        token: tokenA,
        body: {
          plan_id: "live_cloud",
          books_id: booksId,
          quota_gb: 10,
          speed_mbps: 2.5,
          provider: "mock",
          agent_id: agents.sales_and_support,
          purchase_role: "sales",
        },
      });
      assert(
        "renewal: the API refuses a role the agent no longer has",
        forced.status === 400 && forced.json?.code === "agent_role_not_allowed",
        `${forced.status} ${JSON.stringify(forced.json)}`
      );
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
