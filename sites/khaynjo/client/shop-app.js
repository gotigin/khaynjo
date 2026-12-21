// Khaynjo Cloud shop — configure quota + speed, or Custom.
import {
  CLOUD_CATALOG,
  PRICING,
  liveCloudPaise,
  booksFieldKey,
  cartKey,
  siteProduct,
  formatInrPaise as formatInrPaiseEn,
  sellableCartLines,
} from "./shop-catalog.js";
// Every rule of the cart and of the Books id is a pure function there
// (catalog.test.mjs); this file only paints and stores.
import {
  addressWithout,
  booksIdAtOpen,
  booksIdToKeep,
  checkoutParamsForLine,
  cleanCartLines,
  isBooksId,
  lineToPay,
  mergeShopCartLine,
  normalizeBooksId,
  parseStoredCart,
  removeCartLine,
  serializeCart,
  shopRowView,
  snapQuotaGb,
  snapSpeedMbps,
} from "../../_shared/shop/catalog.js";

const $ = (id) => document.getElementById(id);

const T = (key, english) =>
  typeof window !== "undefined" && typeof window.siteT === "function"
    ? window.siteT(key, english)
    : english;

function priceText(paise) {
  if (paise == null) return T("price_quote", "Quote");
  if (paise === 0) return "₹0";
  return T("price_per_year", "₹{amount}/yr ex-tax").replace(
    "{amount}",
    Math.round(paise / 100).toLocaleString("en-IN")
  );
}

/** `T` with `{holes}` filled; a hole may itself be a message. */
function M(key, english, values = {}) {
  let text = T(key, english);
  for (const [hole, value] of Object.entries(values)) {
    const filled =
      value && typeof value === "object" ? M(value.key, value.english, value.values || {}) : String(value);
    text = text.split(`{${hole}}`).join(filled);
  }
  return text;
}

const planTitle = (item) => T(`plan_${item.id}_title`, item.title);
const planBlurb = (item) => T(`plan_${item.id}_blurb`, item.blurb);

const PRODUCT = siteProduct();
const PRICES_READY =
  typeof window !== "undefined" ? window.__KUMKAJ_PRICES_READY__ !== false : true;
const SUPPORT_MAIL =
  (typeof window !== "undefined" && window.__KUMKAJ_SUPPORT_MAIL__) ||
  "support@gotigin.com";
const ACCOUNT_HREF =
  (typeof window !== "undefined" && window.__KUMKAJ_ACCOUNT_HREF__) || "/account";

const CART_KEY = cartKey();
const BOOKS_KEY = booksFieldKey();

let memoryCart = null;
let storageWarned = false;
let liveGb = PRICING.minQuotaGb;
let liveMbps = PRICING.minSpeedMbps;
let shopBooksId = "";
/** The signed-in account's shops (`shopRowView` rows), or null when nobody
 * is signed in or the list could not be read: then the Books id box shows. */
let myShops = null;

function storageRefused(err) {
  if (storageWarned) return;
  storageWarned = true;
  console.warn(
    "shop: site storage unavailable, the cart is kept for this page only:",
    err?.name || err
  );
}

/** The cart as lines the page can trust (whatever the store holds). */
function loadCart() {
  if (memoryCart) return sellableCartLines(cleanCartLines(memoryCart));
  try {
    return sellableCartLines(parseStoredCart(localStorage.getItem(CART_KEY)));
  } catch (err) {
    storageRefused(err);
    return [];
  }
}

function saveCart(lines) {
  try {
    localStorage.setItem(CART_KEY, serializeCart(lines));
    memoryCart = null;
  } catch (err) {
    storageRefused(err);
    memoryCart = cleanCartLines(lines);
  }
}

/** The Books id kept for this tab (a reload keeps the field), "" when none. */
function keptBooksId() {
  try {
    return sessionStorage.getItem(BOOKS_KEY) || "";
  } catch {
    return "";
  }
}

/** Keep a whole id, forget an emptied field, leave a half-typed one alone. */
function keepBooksId(typed) {
  const keep = booksIdToKeep(typed);
  if (keep == null) return;
  try {
    if (keep) sessionStorage.setItem(BOOKS_KEY, keep);
    else sessionStorage.removeItem(BOOKS_KEY);
  } catch {
    /* the field still holds it for this page */
  }
}

/** Sign-out (or a refresh while signed out after sign-out): empty the Books
 * id field and drop tab memory — do not keep a shop id on the page. */
function forgetBooksId() {
  shopBooksId = "";
  keepBooksId("");
  const input = $("shop-books-id");
  if (input) input.value = "";
}

/**
 * The app opens the shop as `/shop?books=<id>`: the id goes into the Books id
 * field and is kept for the tab; the parameter leaves the address, so a
 * reload or a copied link does not carry it.
 */
function readBooksIdAtOpen() {
  const search = window.location.search;
  const id = booksIdAtOpen(search, keptBooksId());
  if (new URLSearchParams(search).has("books")) {
    try {
      window.history.replaceState(
        window.history.state,
        "",
        addressWithout(window.location.href, ["books"])
      );
    } catch {
      /* the address stays as it was */
    }
  }
  if (id) keepBooksId(id);
  return id;
}

function showMsg(el, text, kind) {
  if (!el) return;
  el.textContent = text || "";
  el.hidden = !text;
  el.classList.toggle("shop-error", kind === "error");
  el.classList.toggle("shop-ok", kind === "ok");
}

// The sliders and the account page snap with the same two functions; the
// sliders also stop at this site's maxima (PRICING here carries them).
const snapMbps = (v) => snapSpeedMbps(v, PRICING);
const snapGb = (v) => snapQuotaGb(v, PRICING);

function liveLineLabel(gb, mbps, booksId) {
  const base = T("shop_live_line", "Live cloud · {gb} GB · {mbps} Mbps")
    .replace("{gb}", String(gb))
    .replace("{mbps}", String(mbps));
  const id = normalizeBooksId(booksId);
  return id ? `${base} · ${id.slice(0, 8)}` : base;
}

/** A cart line's words (text, never HTML). */
function lineLabel(line) {
  if (line.offer === "live_cloud") {
    return liveLineLabel(line.quotaGb, line.speedMbps, line.booksId);
  }
  return planTitle(
    CLOUD_CATALOG.find((p) => p.id === line.offer) || { id: line.offer, title: line.offer }
  );
}

/** Signed in: read this account's shops, so the shop is picked, not typed. */
async function loadMyShops() {
  const user = typeof window !== "undefined" ? window.__SITE_AUTH__?.currentUser : null;
  const base = typeof window !== "undefined" ? window.__SITE_API_BASE__ : "";
  if (!user || !base) {
    myShops = null;
    paintCatalog();
    return;
  }
  try {
    const res = await fetch(`${base}/v1/sync/books`, {
      headers: { Authorization: `Bearer ${await user.getIdToken()}` },
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const body = await res.json();
    myShops = (Array.isArray(body?.books) ? body.books : []).map(shopRowView).filter((r) => r.id);
  } catch (err) {
    console.warn("shop: your shops:", err?.message || err);
    myShops = null;
  }
  if (myShops?.length && !myShops.some((r) => r.id === normalizeBooksId(shopBooksId))) {
    shopBooksId = myShops[0].id;
    keepBooksId(shopBooksId);
  }
  paintCatalog();
}

/** A shop as the picker shows it: its name (the owner's own text) and plan. */
function shopChoiceText(row) {
  const name = row.name.key ? M(row.name.key, row.name.english, row.name.values) : row.name.text;
  return `${name} · ${M(...row.plan)}`;
}

/** The shop field: a list of the account's shops when signed in, else the
 * Books id box (filled by the app's Cloud shop button). */
function shopFieldHtml() {
  const label = (text, forId) =>
    `<label class="shop-slider-label" for="${forId}"><span>${text}</span></label>`;
  if (myShops?.length) {
    return `${label(T("acct_shops_heading", "Your shops"), "shop-books-pick")}<select id="shop-books-pick" name="books_id"></select>`;
  }
  if (myShops && !myShops.length) {
    return `<p class="shop-hint" id="shop-books-none"></p>`;
  }
  const value = shopBooksId.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  return `${label(T("shop_books_id", "Books id"), "shop-books-id")}<input type="text" id="shop-books-id" name="books_id" autocomplete="off" spellcheck="false" value="${value}" />`;
}

/** Fill the picker as text (shop names are the owner's own words). */
function fillShopPick(card) {
  const pick = card.querySelector("#shop-books-pick");
  if (pick && myShops) {
    for (const row of myShops) {
      const opt = document.createElement("option");
      opt.value = row.id;
      opt.textContent = shopChoiceText(row);
      opt.selected = row.id === normalizeBooksId(shopBooksId);
      pick.appendChild(opt);
    }
  }
  const none = card.querySelector("#shop-books-none");
  if (none) {
    none.textContent = T(
      "acct_shops_none",
      "No shop is linked to this account yet. In the Khaynjo app, open Settings → Khaynjo account and sign in there."
    );
  }
}

function paintCatalog() {
  const root = $("shop-catalog");
  if (!root) return;
  root.innerHTML = "";
  for (const item of CLOUD_CATALOG) {
    const card = document.createElement("article");
    card.className = "shop-card";
    card.dataset.planId = item.id;

    if (item.configure) {
      card.innerHTML = `
        <h2>${planTitle(item)}</h2>
        <p class="shop-blurb">${planBlurb(item)}</p>
        <div class="shop-configure" id="shop-configure">
          ${shopFieldHtml()}
          <label class="shop-slider-label">
            <span>${T("shop_quota_label", "Quota (GB)")}</span>
            <strong id="shop-gb-val">${liveGb}</strong>
          </label>
          <input type="range" id="shop-gb" min="${PRICING.minQuotaGb}" max="${PRICING.maxQuotaGb}" step="${PRICING.stepQuotaGb}" value="${liveGb}" />
          <label class="shop-slider-label">
            <span>${T("shop_speed_label", "Speed (Mbps)")}</span>
            <strong id="shop-mbps-val">${liveMbps}</strong>
          </label>
          <input type="range" id="shop-mbps" min="${PRICING.minSpeedMbps}" max="${PRICING.maxSpeedMbps}" step="${PRICING.stepSpeedMbps}" value="${liveMbps}" />
          <p class="shop-price" id="shop-live-price">${priceText(liveCloudPaise(liveGb, liveMbps))}</p>
          <p class="shop-hint">${T(
            "shop_configure_hint",
            "₹666.67/GB + ₹1,333.34/Mbps (ex-tax); min ₹10,000/yr at 10 GB · 2.5 Mbps. Tax at checkout."
          )}</p>
        </div>
      `;
      const actions = document.createElement("div");
      actions.className = "shop-card-actions";
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "btn btn-primary";
      btn.textContent = PRICES_READY
        ? T("shop_add_to_cart", "Add to cart")
        : T("shop_notify_later", "Notify me later");
      btn.disabled = !PRICES_READY;
      btn.addEventListener("click", () =>
        addToCart({
          offer: "live_cloud",
          booksId: shopBooksId,
          quotaGb: liveGb,
          speedMbps: liveMbps,
          priceInrPaise: liveCloudPaise(liveGb, liveMbps),
        })
      );
      actions.appendChild(btn);
      card.appendChild(actions);
      root.appendChild(card);
      fillShopPick(card);
      wireConfigure(card);
      continue;
    }

    const priceLabel =
      !PRICES_READY && item.sellable
        ? T("shop_pricing_soon", "Pricing coming soon")
        : priceText(item.priceInrPaise);
    const actions = document.createElement("div");
    actions.className = "shop-card-actions";
    if (item.quoteOnly) {
      const a = document.createElement("a");
      a.className = "btn btn-ghost";
      a.href = `mailto:${SUPPORT_MAIL}?subject=${encodeURIComponent(
        `${PRODUCT} Custom cloud quote`
      )}`;
      a.textContent = T("shop_request_quote", "Request quote");
      actions.appendChild(a);
    } else if (item.sellable) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "btn btn-primary";
      btn.textContent = PRICES_READY
        ? T("shop_add_to_cart", "Add to cart")
        : T("shop_notify_later", "Notify me later");
      btn.disabled = !PRICES_READY;
      btn.addEventListener("click", () =>
        addToCart({
          offer: item.id,
          booksId: shopBooksId,
          priceInrPaise: item.priceInrPaise,
        })
      );
      actions.appendChild(btn);
    } else {
      const span = document.createElement("span");
      span.className = "shop-pill";
      span.textContent = T("shop_included", "Included");
      actions.appendChild(span);
    }
    card.innerHTML = `<h2>${planTitle(item)}</h2><p class="shop-blurb">${planBlurb(item)}</p><p class="shop-price">${priceLabel}</p>`;
    card.appendChild(actions);
    root.appendChild(card);
  }
}

function wireConfigure(card) {
  const gb = card.querySelector("#shop-gb");
  const mbps = card.querySelector("#shop-mbps");
  const books = card.querySelector("#shop-books-id") || card.querySelector("#shop-books-pick");
  const gbVal = card.querySelector("#shop-gb-val");
  const mbpsVal = card.querySelector("#shop-mbps-val");
  const priceEl = card.querySelector("#shop-live-price");
  const sync = () => {
    liveGb = snapGb(gb.value);
    liveMbps = snapMbps(mbps.value);
    shopBooksId = String(books?.value || "").trim();
    keepBooksId(shopBooksId);
    gb.value = String(liveGb);
    mbps.value = String(liveMbps);
    if (gbVal) gbVal.textContent = String(liveGb);
    if (mbpsVal) mbpsVal.textContent = String(liveMbps);
    if (priceEl) priceEl.textContent = priceText(liveCloudPaise(liveGb, liveMbps));
  };
  gb?.addEventListener("input", sync);
  mbps?.addEventListener("input", sync);
  books?.addEventListener("input", sync);
  books?.addEventListener("change", sync);
}

function addToCart(line) {
  if (!PRICES_READY) return;
  const booksId = normalizeBooksId(line.booksId || shopBooksId);
  if (booksId && !isBooksId(booksId)) {
    // Typed, but not a shop id (an account name, a short id, a phone…).
    showMsg(
      $("shop-status"),
      `${M("shop_err_not_shop_id", "“{typed}” is not a shop id.", {
        typed: String(line.booksId || shopBooksId).trim().slice(0, 40),
      })} ${T(
        "acct_err_shop_missing",
        "This page does not know which shop to pay for. Pick the shop under Your shops on the Account page, or press Cloud shop in the app (Settings → Khaynjo account)."
      )}`,
      "error"
    );
    document.getElementById("shop-books-id")?.focus();
    return;
  }
  const merged = mergeShopCartLine(loadCart(), { ...line, booksId });
  if (!merged.ok) {
    const booksInput = document.getElementById("shop-books-id");
    if (merged.reason === "books_id_required") {
      // Say which shop is missing and where to get it, not just the field's name.
      showMsg(
        $("shop-status"),
        T(
          "acct_err_shop_missing",
          "This page does not know which shop to pay for. Pick the shop under Your shops on the Account page, or press Cloud shop in the app (Settings → Khaynjo account)."
        ),
        "error"
      );
      booksInput?.focus();
    }
    return;
  }
  saveCart(merged.lines);
  paintCart();
  showMsg(
    $("shop-status"),
    T("shop_in_cart", "{plan} is in your cart.").replace("{plan}", lineLabel({ ...line, booksId })),
    "ok"
  );
}

/** Take this line out — the line itself, wherever it now sits in the cart. */
function removeFromCart(line) {
  saveCart(removeCartLine(loadCart(), line));
  paintCart();
}

function paintCart() {
  const root = $("shop-cart-lines");
  const checkout = $("shop-checkout");
  const empty = $("shop-cart-empty");
  if (!root) return;
  const lines = loadCart();
  root.replaceChildren();
  if (!lines.length) {
    if (empty) empty.hidden = false;
    if (checkout) checkout.disabled = true;
    return;
  }
  if (empty) empty.hidden = true;
  if (checkout) checkout.disabled = !PRICES_READY;
  for (const line of lines) {
    const row = document.createElement("div");
    row.className = "shop-cart-row";
    const name = document.createElement("strong");
    name.textContent = lineLabel(line);
    const price = document.createElement("span");
    price.textContent = priceText(line.priceInrPaise);
    // Each line is paid on its own: the same word as the cart's one control.
    const pay = document.createElement("button");
    pay.type = "button";
    pay.className = "btn btn-primary";
    pay.textContent = T("shop_checkout", "Checkout");
    pay.disabled = !PRICES_READY;
    pay.addEventListener("click", () => goCheckout(line));
    const rm = document.createElement("button");
    rm.type = "button";
    rm.className = "btn btn-ghost";
    rm.textContent = T("shop_remove", "Remove");
    rm.addEventListener("click", () => removeFromCart(line));
    row.append(name, price, pay, rm);
    root.appendChild(row);
  }
}

/**
 * Pay one line on the account page. A line's own control passes that line;
 * the cart's one control passes none and pays the first line. The account
 * page starts only a line the cart still holds as it was sent, and takes it
 * out of the cart once it is paid (Paddle: at once, the cloud's confirm may
 * follow on a later visit). A cart kept in this page only (`cart=page`)
 * cannot be read there: the account page pays the line the address names.
 */
function goCheckout(wanted) {
  const lines = loadCart();
  if (!lines.length) {
    paintCart();
    showMsg($("shop-status"), T("shop_cart_is_empty", "Cart is empty."), "error");
    return;
  }
  if (!PRICES_READY) {
    showMsg(
      $("shop-status"),
      T(
        "shop_prices_unpublished",
        "Self-serve prices are not published for this product yet. Request a Custom quote or check back later."
      ),
      "error"
    );
    return;
  }
  const line = lineToPay(lines, wanted);
  if (!line) {
    // The row was painted before the line left the cart (paid, or removed in
    // another tab): show the cart as it is now.
    paintCart();
    return;
  }
  const u = new URL(ACCOUNT_HREF, window.location.origin);
  for (const [name, value] of checkoutParamsForLine(line, { cartInPage: memoryCart != null })) {
    u.searchParams.set(name, value);
  }
  window.location.href = u.pathname + u.search + u.hash;
}

function boot() {
  shopBooksId = readBooksIdAtOpen();
  paintCatalog();
  paintCart();
  window.addEventListener("site:i18n", () => {
    paintCatalog();
    paintCart();
  });
  // Only after a real Sign out (not the first signed-out Auth paint): wipe
  // the painted Books id / cart so a leftover UUID is not still shown.
  window.addEventListener("khaynjo:auth", (ev) => {
    if (ev?.detail?.signedIn) {
      loadMyShops();
      return;
    }
    if (myShops) {
      myShops = null;
      paintCatalog();
    }
    if (!ev?.detail?.signedOut) return;
    forgetBooksId();
    memoryCart = null;
    try {
      localStorage.removeItem(CART_KEY);
    } catch {
      /* field + memory already empty */
    }
    // "… is in your cart." would name a line (and shop) that just left.
    showMsg($("shop-status"), "", "");
    paintCatalog();
    paintCart();
  });
  // The cart changes outside this page too: the account page takes a paid
  // line out, another tab adds or removes. Show it as it is when the page
  // comes back (also from the back/forward cache) or the store changes.
  window.addEventListener("pageshow", (ev) => {
    if (ev.persisted) paintCart();
  });
  window.addEventListener("storage", (ev) => {
    if (ev.key === null || ev.key === CART_KEY) paintCart();
  });
  $("shop-checkout")?.addEventListener("click", () => goCheckout());
  $("shop-clear")?.addEventListener("click", () => {
    saveCart([]);
    paintCart();
    showMsg($("shop-status"), T("shop_cart_cleared", "Cart cleared."), "ok");
  });
}

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", boot);
} else {
  boot();
}

// Keep English helper available for tests / debugging.
void formatInrPaiseEn;
