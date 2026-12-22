// Khaynjo Cloud shop — choose the storage quota, or Custom.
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
  shopPageStep,
  shopRowView,
  snapQuotaGb,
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
/** Speed is not sold (2026-12-21): every line carries the old minimum. */
const liveMbps = PRICING.minSpeedMbps;
/** The shop the app or the Account page sent (`?books=`, kept for the tab). */
let sentBooksId = "";
/** The shop chosen in this page's picker ("" until they choose). */
let pickedBooksId = "";
/** "unknown" until the first sign-in answer, then "in" or "out". */
let authState = "unknown";
/** The signed-in account's shops (`shopRowView` rows): null while they
 * load (or nobody is signed in), false when they could not be read. */
let myShops = null;
/** Bumped on each read of the shops, so an older answer is dropped. */
let shopsRead = 0;
/** Firebase did not answer at all (blocked script, no network). */
const AUTH_WAIT_MS = 8000;

/** The page's one next step (`shopPageStep`) for what it knows now. */
function pageStep() {
  return shopPageStep({
    auth: authState,
    shops: myShops,
    sent: sentBooksId,
    picked: pickedBooksId,
  });
}

/** The shop the page would pay for now, or "". */
const shopToPay = () => pageStep().shopId;

/** Who is signed in, as the account knows them (their own text). */
function signedInLabel() {
  const user = typeof window !== "undefined" ? window.__SITE_AUTH__?.currentUser : null;
  return String(user?.email || user?.displayName || user?.phoneNumber || "").trim();
}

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
  sentBooksId = "";
  pickedBooksId = "";
  keepBooksId("");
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

// The slider and the account page snap with the same function; the slider
// also stops at this site's maximum (PRICING here carries it).
const snapGb = (v) => snapQuotaGb(v, PRICING);

function liveLineLabel(gb, booksId) {
  const base = T("shop_live_line", "Live cloud · {gb} GB").replace("{gb}", String(gb));
  const id = normalizeBooksId(booksId);
  if (!id) return base;
  // The shop's own name when this account's list has it, else its short id.
  const row = Array.isArray(myShops) ? myShops.find((r) => r.id === id) : null;
  return `${base} · ${row ? shopName(row) : id.slice(0, 8)}`;
}

/** A cart line's words (text, never HTML). */
function lineLabel(line) {
  if (line.offer === "live_cloud") {
    return liveLineLabel(line.quotaGb, line.booksId);
  }
  return planTitle(
    CLOUD_CATALOG.find((p) => p.id === line.offer) || { id: line.offer, title: line.offer }
  );
}

/** Signed in: read this account's shops, so the shop is picked, not typed. */
async function loadMyShops() {
  const user = typeof window !== "undefined" ? window.__SITE_AUTH__?.currentUser : null;
  const base = typeof window !== "undefined" ? window.__SITE_API_BASE__ : "";
  const read = ++shopsRead;
  myShops = null;
  paintAll();
  if (!user || !base) {
    myShops = false;
    paintAll();
    return;
  }
  let rows = false;
  try {
    const res = await fetch(`${base}/v1/sync/books`, {
      headers: { Authorization: `Bearer ${await user.getIdToken()}` },
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const body = await res.json();
    rows = (Array.isArray(body?.books) ? body.books : []).map(shopRowView).filter((r) => r.id);
  } catch (err) {
    console.warn("shop: your shops:", err?.message || err);
  }
  if (read !== shopsRead || authState !== "in") return;
  myShops = rows;
  paintAll();
}

/** A shop's name: the owner's own text (never translated), or "Shop 1a2b…". */
function shopName(row) {
  return row.name.key ? M(row.name.key, row.name.english, row.name.values) : row.name.text;
}

/** A shop as the picker shows it: its name and plan. */
function shopChoiceText(row) {
  return `${shopName(row)} · ${M(...row.plan)}`;
}

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text != null) node.textContent = text;
  return node;
}

function actionButton(text, onClick, primary = false) {
  const btn = el("button", primary ? "btn btn-primary" : "btn btn-ghost", text);
  btn.type = "button";
  btn.addEventListener("click", onClick);
  return btn;
}

/** "Signed in as …" with a way to switch account. */
function whoLine() {
  const line = el("p", "shop-who");
  const who = signedInLabel();
  line.append(`${T("acct_signed_in_as", "Signed in as")} `);
  line.append(el("strong", "", who || "—"));
  line.append(" · ");
  const other = el("button", "shop-link-btn", T("shop_other_account", "Use another account"));
  other.type = "button";
  other.addEventListener("click", () => {
    const auth = window.__SITE_AUTH__;
    if (auth && typeof auth.signOut === "function") auth.signOut().catch(() => {});
  });
  line.append(other);
  return line;
}

/** Where to sign in, coming back here afterwards. */
function signInHref() {
  const u = new URL(ACCOUNT_HREF, window.location.origin);
  u.searchParams.set("next", "/shop");
  return u.pathname + u.search;
}

/**
 * The box above the storage picker: who is signed in, the one message for
 * this state and its one next step. Shop names are set as text only.
 */
function paintNextStep(box, now) {
  box.replaceChildren();
  box.dataset.step = now.step;
  const say = (text, kind = "") => box.append(el("p", `shop-step-msg${kind ? ` ${kind}` : ""}`, text));
  const actions = () => {
    const row = el("div", "shop-card-actions");
    box.append(row);
    return row;
  };
  switch (now.step) {
    case "checking":
      say(T("shop_state_checking", "Checking whether you are signed in…"));
      return;
    case "sign_in": {
      say(
        T(
          "shop_state_sign_in",
          "To buy, sign in with the Khaynjo account your shop's app uses (in the app: Settings → Khaynjo account)."
        )
      );
      const a = el("a", "btn btn-primary", T("shop_sign_in", "Sign in to buy"));
      a.href = signInHref();
      actions().append(a);
      return;
    }
    default:
      break;
  }
  box.append(whoLine());
  switch (now.step) {
    case "loading":
      say(T("shop_state_loading", "Loading your shops…"));
      return;
    case "load_failed":
      say(T("shop_state_load_failed", "Your shops could not be loaded. Check your internet connection and try again."), "shop-step-warn");
      actions().append(actionButton(T("shop_try_again", "Try again"), () => loadMyShops(), true));
      return;
    case "no_shop":
      say(
        T(
          "shop_need_shop_steps",
          "To buy cloud, your shop must first exist in the Khaynjo app. On your shop's device, open the app and press Create new server if you have not set up a shop there yet. Then open Settings → Khaynjo account and sign in with this account. Your shop then shows up here."
        ),
        "shop-step-warn"
      );
      actions().append(actionButton(T("shop_check_again", "Check again"), () => loadMyShops(), true));
      return;
    default:
      break;
  }
  // pick / ready: the shop field.
  if (now.sentNotYours) {
    say(
      T(
        "shop_state_sent_not_yours",
        "The shop sent from the app is not linked to this account. Pick one of your shops below, or use the account the app signs in with."
      ),
      "shop-step-warn"
    );
  } else if (now.step === "pick") {
    say(T("shop_state_pick", "Pick the shop to pay for."));
  }
  const label = el("label", "shop-slider-label");
  label.htmlFor = "shop-books-pick";
  label.append(el("span", "", T("shop_pay_for", "Shop to pay for")));
  box.append(label);
  if (myShops.length === 1 && now.step === "ready") {
    // One shop: chosen for them; show it, nothing to pick.
    const only = el("p", "shop-only-shop", shopChoiceText(myShops[0]));
    only.id = "shop-books-pick";
    box.append(only, shopIdLine(now.shopId));
    return;
  }
  const pick = el("select");
  pick.id = "shop-books-pick";
  pick.name = "books_id";
  if (now.step === "pick") {
    const ph = el("option", "", T("shop_choose_shop", "Choose a shop…"));
    ph.value = "";
    ph.selected = true;
    ph.disabled = true;
    pick.append(ph);
  }
  for (const row of myShops) {
    const opt = el("option", "", shopChoiceText(row));
    opt.value = row.id;
    opt.selected = row.id === now.shopId;
    pick.append(opt);
  }
  pick.addEventListener("change", () => {
    pickedBooksId = normalizeBooksId(pick.value);
    keepBooksId(pickedBooksId);
    paintAll();
  });
  box.append(pick);
  if (now.shopId) box.append(shopIdLine(now.shopId));
}

/** "Shop id: …" — the same id the app shows, so the buyer can check it is
 * the right shop. */
function shopIdLine(id) {
  const line = el("p", "shop-id-line");
  line.append(`${T("shop_id_label", "Shop id")}: `);
  line.append(el("code", "", id));
  return line;
}

/** The catalogue card and the cart, for the state the page is in now. */
function paintAll() {
  paintCatalog();
  paintCart();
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
          <div class="shop-next" id="shop-next" aria-live="polite"></div>
          <label class="shop-slider-label">
            <span>${T("shop_quota_label", "Quota (GB)")}</span>
            <strong id="shop-gb-val">${liveGb}</strong>
          </label>
          <input type="range" id="shop-gb" min="${PRICING.minQuotaGb}" max="${PRICING.maxQuotaGb}" step="${PRICING.stepQuotaGb}" value="${liveGb}" />
          <p class="shop-price" id="shop-live-price">${priceText(liveCloudPaise(liveGb))}</p>
          <p class="shop-hint">${T(
            "shop_configure_hint",
            "₹5,000/yr for 10 GB, then ₹300 for each extra GB (ex-tax). Tax at checkout."
          )}</p>
        </div>
      `;
      const now = pageStep();
      paintNextStep(card.querySelector("#shop-next"), now);
      // Add to cart only once there is a shop to pay for: before that the
      // card is a price calculator and the box above says what to do.
      if (now.step === "ready") {
        const actions = document.createElement("div");
        actions.className = "shop-card-actions";
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "btn btn-primary";
        btn.id = "shop-add";
        btn.textContent = PRICES_READY
          ? T("shop_add_to_cart", "Add to cart")
          : T("shop_notify_later", "Notify me later");
        btn.disabled = !PRICES_READY;
        btn.addEventListener("click", () =>
          addToCart({
            offer: "live_cloud",
            booksId: now.shopId,
            quotaGb: liveGb,
            speedMbps: liveMbps,
            priceInrPaise: liveCloudPaise(liveGb),
          })
        );
        actions.appendChild(btn);
        card.appendChild(actions);
      }
      root.appendChild(card);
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
          booksId: shopToPay(),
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
  const gbVal = card.querySelector("#shop-gb-val");
  const priceEl = card.querySelector("#shop-live-price");
  const sync = () => {
    liveGb = snapGb(gb.value);
    gb.value = String(liveGb);
    if (gbVal) gbVal.textContent = String(liveGb);
    if (priceEl) priceEl.textContent = priceText(liveCloudPaise(liveGb));
  };
  gb?.addEventListener("input", sync);
}

function addToCart(line) {
  if (!PRICES_READY) return;
  const booksId = normalizeBooksId(line.booksId || shopToPay());
  const merged = isBooksId(booksId) ? mergeShopCartLine(loadCart(), { ...line, booksId }) : null;
  if (!merged?.ok) {
    // The button shows only with a shop to pay for; if that changed under
    // it (signed out in another tab), show the page as it is now.
    paintAll();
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
  // The cart is for a signed-in account with a shop; before that the box
  // in the card says what to do, and an empty cart would only distract.
  const section = root.closest(".shop-cart");
  const step = pageStep().step;
  const buying = authState === "in" && (step === "ready" || step === "pick");
  if (section) section.hidden = !buying;
  const lines = buying ? loadCart() : [];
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
  sentBooksId = readBooksIdAtOpen();
  paintAll();
  window.addEventListener("site:i18n", paintAll);
  // No answer from sign-in at all (its script blocked or offline): say how
  // to sign in rather than "Checking…" for ever.
  setTimeout(() => {
    if (authState !== "unknown") return;
    authState = "out";
    paintAll();
  }, AUTH_WAIT_MS);
  window.addEventListener("khaynjo:auth", (ev) => {
    if (ev?.detail?.signedIn) {
      authState = "in";
      loadMyShops();
      return;
    }
    authState = "out";
    shopsRead++;
    myShops = null;
    if (ev?.detail?.signedOut) {
      // Only after a real Sign out (not the first signed-out answer): wipe
      // the shop id and the cart so a leftover shop is not still shown.
      forgetBooksId();
      memoryCart = null;
      try {
        localStorage.removeItem(CART_KEY);
      } catch {
        /* memory already empty */
      }
      // "… is in your cart." would name a line (and shop) that just left.
      showMsg($("shop-status"), "", "");
    }
    paintAll();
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
