/**
 * Shared catalog shape — keep in sync with docs/CLOUD_PLANS.md
 * (owner decision 2026-12-21: quota only — ₹5,000/yr for 10 GB, then ₹300
 * per extra GB; speed is not sold). Product sites may copy or import.
 */

/** ₹5,000/yr for the base 10 GB. Matches cloud pricing.rs BASE_PAISE. */
export const BASE_PAISE = 500_000;
/** ₹300/yr per GB above the base. Matches cloud pricing.rs QUOTA_PAISE_PER_GB. */
export const EXTRA_GB_PAISE = 30_000;

export const PRICING = {
  basePaise: BASE_PAISE,
  floorPaise: 0,
  quotaPaisePerGb: EXTRA_GB_PAISE,
  /** Speed is not sold; lines still carry the old minimum for the API shape. */
  speedPaisePerMbps: 0,
  /** Absorbed into the base; legacy field kept at 0. */
  supportPaise: 0,
  minQuotaGb: 10,
  stepQuotaGb: 1,
  minSpeedMbps: 2.5,
  stepSpeedMbps: 0.5,
};

/** Yearly price of live cloud for one shop: quota only (speed ignored). */
export function liveCloudPaise(quotaGb, _speedMbps, pricing = PRICING) {
  const n = Math.round(Number(quotaGb));
  const gb = Number.isFinite(n) ? Math.max(pricing.minQuotaGb, n) : pricing.minQuotaGb;
  return pricing.basePaise + (gb - pricing.minQuotaGb) * pricing.quotaPaisePerGb;
}

export function minLivePaise() {
  return liveCloudPaise(PRICING.minQuotaGb);
}

/**
 * What the shop page sells: live cloud only (owner decision 2026-12-21).
 * Offline use is free and is said in a statement above the card, not sold
 * as a plan; the old "Custom" quote card is gone.
 */
export const CLOUD_CATALOG = [
  {
    id: "live_cloud",
    title: "Live cloud",
    blurb: "Choose the storage (GB) for one shop. Add another line for each extra shop.",
    priceInrPaise: minLivePaise(),
    quotaGb: PRICING.minQuotaGb,
    speedMbps: PRICING.minSpeedMbps,
    sellable: true,
    quoteOnly: false,
    configure: true,
    /** One account may buy several; each line maps to a books_id at checkout. */
    multiShop: true,
  },
];

export function formatInrPaise(paise) {
  if (paise == null) return "Quote";
  if (paise === 0) return "₹0";
  return `₹${Math.round(paise / 100).toLocaleString("en-IN")}/yr ex-tax`;
}

/**
 * A books id as it is stored, compared and sent: trimmed, lower case. The
 * cloud reads `AAAA…` and `aaaa…` as one shop, so the pages must too.
 */
export function normalizeBooksId(value) {
  return String(value ?? "").trim().toLowerCase();
}

/** Shop lineage id (books file). Checkout attaches live cloud to this, not to the account. */
export function isBooksId(value) {
  return /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(
    normalizeBooksId(value)
  );
}

/** The normalised id when `value` is a whole books id, else "". */
export function validBooksId(value) {
  const id = normalizeBooksId(value);
  return isBooksId(id) ? id : "";
}

/**
 * Quota as the cloud accepts it: a whole step, never under the minimum, and
 * never over `pricing.maxQuotaGb` where a page sets one. Not a number → the
 * minimum.
 */
export function snapQuotaGb(value, pricing = PRICING) {
  return snapToStep(value, pricing.minQuotaGb, pricing.stepQuotaGb, pricing.maxQuotaGb);
}

/** Speed as the cloud accepts it (half-Mbps steps); same rule as `snapQuotaGb`. */
export function snapSpeedMbps(value, pricing = PRICING) {
  return snapToStep(value, pricing.minSpeedMbps, pricing.stepSpeedMbps, pricing.maxSpeedMbps);
}

function snapToStep(value, min, step, max) {
  const n = typeof value === "string" && !value.trim() ? NaN : Number(value);
  if (!Number.isFinite(n)) return min;
  const stepped = Math.round(n / step) * step;
  // A number so large that the step overflows (`1e308 / 0.5`) is no number
  // either: never Infinity (JSON would send it as null).
  if (!Number.isFinite(stepped)) return min;
  let snapped = Math.max(min, stepped);
  if (Number.isFinite(max)) snapped = Math.min(max, snapped);
  return snapped;
}

const CART_OFFERS = ["live_cloud", "support_only"];

/** Where a product's cart is kept (localStorage). The shop page writes it; the
 * account page takes a paid line out of it. */
export function cartStorageKey(product) {
  return `kumkaj.cloud.cart.${product}.v4`;
}

/** Where the shop page keeps the Books id field for the tab (sessionStorage). */
export function shopBooksStorageKey(product) {
  return `kumkaj.cloud.shop.books.${product}`;
}

/**
 * What a cart line is, whatever its quota or price: the offer and the shop.
 * A support line with no shop ("unscoped") is its own line. Only the
 * hyphenated id is a shop id: any other spelling (`aaaa…` without hyphens,
 * braced, `urn:uuid:`, garbage) names no line at all — "", which no cart line
 * has — and never the unscoped one.
 */
export function cartLineKey(line) {
  if (!line || typeof line !== "object") return "";
  const typed = normalizeBooksId(line.booksId);
  const booksId = validBooksId(typed);
  if (typed && !booksId) return "";
  return `${String(line.offer || "")}|${booksId}`;
}

const isAmount = (v) => typeof v === "number" && Number.isFinite(v);

function cleanCartLine(entry) {
  if (!entry || typeof entry !== "object" || Array.isArray(entry)) return null;
  if (!CART_OFFERS.includes(entry.offer)) return null;
  if (!isAmount(entry.priceInrPaise) || entry.priceInrPaise < 0) return null;
  const typed = entry.booksId == null ? "" : entry.booksId;
  if (typeof typed !== "string") return null;
  const booksId = validBooksId(typed);
  if (normalizeBooksId(typed) && !booksId) return null;
  if (entry.offer === "live_cloud") {
    if (!booksId) return null;
    if (!isAmount(entry.quotaGb) || entry.quotaGb <= 0) return null;
    if (!isAmount(entry.speedMbps) || entry.speedMbps <= 0) return null;
    return {
      offer: "live_cloud",
      booksId,
      quotaGb: entry.quotaGb,
      speedMbps: entry.speedMbps,
      // Priced again from the quota: a line an older page saved at an
      // older price shows (and pays) today's.
      priceInrPaise: liveCloudPaise(entry.quotaGb),
    };
  }
  return booksId
    ? { offer: "support_only", booksId, priceInrPaise: entry.priceInrPaise }
    : { offer: "support_only", priceInrPaise: entry.priceInrPaise };
}

/**
 * Cart lines the pages can trust, from anything a store or an older page
 * left: unknown offers, numbers that are not numbers, bad ids and non-objects
 * are dropped; ids come back normalised; of two lines that are the same line
 * (`cartLineKey`) the later one stays.
 */
export function cleanCartLines(value) {
  if (!Array.isArray(value)) return [];
  const out = [];
  for (const entry of value) {
    const line = cleanCartLine(entry);
    if (!line) continue;
    const key = cartLineKey(line);
    const at = out.findIndex((l) => cartLineKey(l) === key);
    if (at >= 0) out.splice(at, 1);
    out.push(line);
  }
  return out;
}

/** The stored cart text → cart lines (`cleanCartLines`); never throws. */
export function parseStoredCart(raw) {
  if (typeof raw !== "string" || !raw) return [];
  try {
    return cleanCartLines(JSON.parse(raw));
  } catch {
    return [];
  }
}

/** Cart lines → the text that is stored. */
export function serializeCart(lines) {
  return JSON.stringify(cleanCartLines(lines));
}

/** The cart line that is `identity`'s line (same offer, same shop), else null. */
export function findCartLine(lines, identity) {
  const key = cartLineKey(identity);
  return cleanCartLines(lines).find((l) => cartLineKey(l) === key) || null;
}

/**
 * The cart without `identity`'s line. By what the line is, never by its row
 * number: another tab may have changed the cart since the row was painted.
 */
export function removeCartLine(lines, identity) {
  const key = cartLineKey(identity);
  return cleanCartLines(lines).filter((l) => cartLineKey(l) !== key);
}

/**
 * The line a Checkout control pays: a line's own control pays that line (null
 * when the line is no longer in the cart); the cart's one control pays the
 * first line.
 */
export function lineToPay(lines, identity) {
  const current = cleanCartLines(lines);
  if (identity == null) return current[0] || null;
  return findCartLine(current, identity);
}

/** Two live lines buy the same when quota and speed are the same once snapped. */
function sameLiveConfig(a, b, pricing) {
  return (
    snapQuotaGb(a.quotaGb, pricing) === snapQuotaGb(b.quotaGb, pricing) &&
    snapSpeedMbps(a.speedMbps, pricing) === snapSpeedMbps(b.speedMbps, pricing)
  );
}

/**
 * The cart line a checkout request (or a paid line) is, when the cart still
 * holds exactly that line: the same offer and shop (`cartLineKey`) and, for
 * live cloud, the same quota and speed once snapped. Else null — the line was
 * paid, removed or changed meanwhile, or the request names no shop a cart can
 * hold. The account page starts a checkout by itself only for such a line.
 */
export function cartLineForRequest(lines, request, pricing = PRICING) {
  if (!request || typeof request !== "object" || !CART_OFFERS.includes(request.offer)) return null;
  const key = cartLineKey(request);
  if (!key) return null;
  const line = cleanCartLines(lines).find((l) => cartLineKey(l) === key);
  if (!line) return null;
  if (line.offer === "live_cloud" && !sameLiveConfig(line, request, pricing)) return null;
  return line;
}

/**
 * The line a checkout request names, as a cart would hold it (offer, shop,
 * and for live cloud the quota and speed snapped as the sliders snap them):
 * what the account page pays when it cannot consult the cart. Null when no
 * cart could hold it — an offer the site does not sell, live cloud without a
 * shop, a shop id that is not one (never sent, F6).
 */
export function requestedCartLine(request, pricing = PRICING) {
  if (!request || typeof request !== "object" || !CART_OFFERS.includes(request.offer)) return null;
  const typed = normalizeBooksId(request.booksId);
  const booksId = validBooksId(typed);
  if (typed && !booksId) return null;
  if (request.offer !== "live_cloud") return { offer: request.offer, booksId };
  if (!booksId) return null;
  return {
    offer: "live_cloud",
    booksId,
    quotaGb: snapQuotaGb(request.quotaGb, pricing),
    speedMbps: snapSpeedMbps(request.speedMbps, pricing),
  };
}

/**
 * The line a checkout body pays, as the cart names it: offer, shop, and for
 * live cloud the quota and speed that were sent. Null for a body that names
 * no line (an offer the cart does not hold, a shop id that is not one).
 */
export function lineOfPayload(payload) {
  if (!payload || typeof payload !== "object" || !CART_OFFERS.includes(payload.plan_id)) return null;
  const typed = normalizeBooksId(payload.books_id);
  const booksId = validBooksId(typed);
  if (typed && !booksId) return null;
  const line = { offer: payload.plan_id, booksId };
  if (line.offer === "live_cloud") {
    line.quotaGb = payload.quota_gb;
    line.speedMbps = payload.speed_mbps;
  }
  return line;
}

/**
 * The cart once `paid` is paid: its line leaves only while the cart holds it
 * as it was paid (`cartLineForRequest`). A line another tab reconfigured
 * meanwhile stays, to be paid as it now is.
 */
export function removePaidCartLine(lines, paid, pricing = PRICING) {
  const current = cleanCartLines(lines);
  const hit = cartLineForRequest(current, paid, pricing);
  if (!hit) return current;
  const key = cartLineKey(hit);
  return current.filter((l) => cartLineKey(l) !== key);
}

/** The address parameters that ask the account page for a checkout. */
export const CHECKOUT_PARAMS = ["checkout", "gb", "mbps", "books", "cart"];

/** `cart=page`: the shop keeps its cart in its own page's memory (its site
 * storage refused it or is full), so the account page cannot read it. */
const CART_IN_PAGE = "page";

/**
 * A cart line → the `[name, value]` pairs the account page is opened with.
 * `cartInPage`: the shop's cart is in its page's memory only; the address
 * says so, and the account page pays the line it names, as asked.
 */
export function checkoutParamsForLine(line, { cartInPage = false } = {}) {
  const pairs = [["checkout", String(line.offer)]];
  if (line.offer === "live_cloud") {
    pairs.push(["gb", String(line.quotaGb)], ["mbps", String(line.speedMbps)]);
  }
  const booksId = validBooksId(line.booksId);
  if (booksId) pairs.push(["books", booksId]);
  if (cartInPage) pairs.push(["cart", CART_IN_PAGE]);
  return pairs;
}

/**
 * The checkout an address asks for (`?checkout=…&gb=…&mbps=…&books=…`), or
 * null when it asks for none the site sells. Quota and speed are snapped the
 * way the shop sliders snap them; the id is normalised, not judged here: a
 * spelling that is not a whole id names no cart line (`cartLineKey`), so the
 * account page starts nothing for it, and it is never sent (`checkoutPayload`).
 * `cartInPage: true` when the shop kept its cart in its page (`cart=page`).
 */
export function checkoutRequestFromSearch(search, pricing = PRICING) {
  const params = new URLSearchParams(String(search || ""));
  const offer = (params.get("checkout") || "").trim().toLowerCase();
  if (!CART_OFFERS.includes(offer)) return null;
  const request = { offer, booksId: normalizeBooksId(params.get("books")) };
  if (offer === "live_cloud") {
    request.quotaGb = snapQuotaGb(params.get("gb"), pricing);
    request.speedMbps = snapSpeedMbps(params.get("mbps"), pricing);
  }
  if (params.get("cart") === CART_IN_PAGE) request.cartInPage = true;
  return request;
}

/**
 * The body of `POST /v1/billing/checkout`. `books_id` only when there is one
 * (a cloud that knows nothing of shops ignores it). Null when the request
 * names its shop in a spelling that is not a whole id: the cloud would read
 * `aaaa…` without hyphens as a shop, the cart as no shop — nothing is sent.
 * Optional `agent_id` + `purchase_role` attribute commission (both or neither).
 */
export function checkoutPayload(request, provider, pricing = PRICING) {
  const typed = normalizeBooksId(request.booksId);
  const booksId = validBooksId(typed);
  if (typed && !booksId) return null;
  const payload = { plan_id: request.offer, provider };
  if (request.offer === "live_cloud") {
    payload.quota_gb = snapQuotaGb(request.quotaGb, pricing);
    payload.speed_mbps = snapSpeedMbps(request.speedMbps, pricing);
  }
  if (booksId) payload.books_id = booksId;
  const agentId =
    typeof request.agentId === "string" ? request.agentId.trim() : "";
  const purchaseRole =
    typeof request.purchaseRole === "string" ? request.purchaseRole.trim() : "";
  if (agentId && purchaseRole) {
    payload.agent_id = agentId;
    payload.purchase_role = purchaseRole;
  }
  return payload;
}

/**
 * Whether the cloud's answer to the checkout call ends the request the
 * address carried: it started the checkout (2xx) or refused it (4xx). A
 * sign-in that ran out, a busy or a failing cloud does not — a reload asks
 * again.
 */
export function checkoutAnswerSettles(httpStatus) {
  const status = Number(httpStatus);
  if (status >= 200 && status < 300) return true;
  if (status === 401 || status === 408 || status === 429) return false;
  return status >= 400 && status < 500;
}

/** The cloud refused the checkout (a 4xx other than 401 / 408 / 429). */
export function checkoutAnswerRefuses(httpStatus) {
  const status = Number(httpStatus);
  return checkoutAnswerSettles(status) && !(status >= 200 && status < 300);
}

/** How long a line being checked out stays marked for the other tabs, at most. */
export const CHECKOUT_MARK_MS = 10 * 60 * 1000;

/** A mark lapses this long after its tab last renewed it. The tab renews it
 * every `CHECKOUT_MARK_RENEW_MS` while its checkout is open (a hidden tab's
 * timers may run once a minute), so a tab that died without giving its line
 * back holds it this long, not ten minutes. */
export const CHECKOUT_MARK_LEASE_MS = 2 * 60 * 1000;
export const CHECKOUT_MARK_RENEW_MS = 30 * 1000;

/** Where the lines being checked out are marked (localStorage: every tab of
 * the site reads it). */
export function checkoutMarkStorageKey(product) {
  return `kumkaj.cloud.checkout.${product}.v1`;
}

const isShortText = (v, max) => typeof v === "string" && v.length > 0 && v.length <= max;

/** A `cartLineKey` as these pages write it: offer `|` normalised id or none. */
function isLineKey(key) {
  if (!isShortText(key, 100)) return false;
  const [offer, booksId, ...rest] = key.split("|");
  if (rest.length || booksId === undefined || !CART_OFFERS.includes(offer)) return false;
  return booksId === "" || validBooksId(booksId) === booksId;
}

/**
 * The marks in force at `now`, from anything a store holds. A mark is a line
 * (`cartLineKey`), the tab that started its checkout, and when it ends — never
 * more than one lease ahead (a mark claiming more was not written by these
 * pages). Of two marks for one line the later stays.
 */
export function activeCheckoutMarks(value, now) {
  if (!Array.isArray(value)) return [];
  const out = [];
  for (const m of value) {
    if (!m || typeof m !== "object" || Array.isArray(m)) continue;
    if (!isLineKey(m.key) || !isShortText(m.tab, 100)) continue;
    if (!isAmount(m.until) || m.until <= now || m.until > now + CHECKOUT_MARK_LEASE_MS) continue;
    const at = out.findIndex((o) => o.key === m.key);
    if (at >= 0) out.splice(at, 1);
    out.push({ key: m.key, tab: m.tab, until: m.until });
  }
  return out;
}

/** The stored marks text → the marks in force at `now`; never throws. */
export function parseCheckoutMarks(raw, now) {
  if (typeof raw !== "string" || !raw) return [];
  try {
    return activeCheckoutMarks(JSON.parse(raw), now);
  } catch {
    return [];
  }
}

/** Marks → the text that is stored. */
export function serializeCheckoutMarks(marks) {
  const list = Array.isArray(marks) ? marks : [];
  return JSON.stringify(
    list
      .filter((m) => m && isLineKey(m.key) && isShortText(m.tab, 100) && isAmount(m.until))
      .map((m) => ({ key: m.key, tab: m.tab, until: m.until }))
  );
}

/** The marks once this tab (`tab`) starts, or still has open, the checkout of
 * `line` (its offer and shop) that it started at `since`: marked one lease
 * from `now`, never past ten minutes from `since` (then no longer marked). */
export function markCheckoutLine(marks, line, tab, now, since = now) {
  const current = activeCheckoutMarks(marks, now);
  const key = cartLineKey(line);
  if (!key || !isShortText(tab, 100)) return current;
  const until = Math.min(now + CHECKOUT_MARK_LEASE_MS, since + CHECKOUT_MARK_MS);
  if (!(until > now)) return current.filter((m) => !(m.key === key && m.tab === tab));
  return [...current.filter((m) => m.key !== key), { key, tab, until }];
}

/** The marks once `line` is paid or the cloud refused its checkout. */
export function clearCheckoutMark(marks, line, now) {
  const key = cartLineKey(line);
  return activeCheckoutMarks(marks, now).filter((m) => m.key !== key);
}

/** Whether `tab`'s own mark for `line` is in force (not lapsed, not taken
 * over by another tab or cleared). */
export function checkoutMarkedBy(marks, line, tab, now) {
  const key = cartLineKey(line);
  if (!key) return false;
  return activeCheckoutMarks(marks, now).some((m) => m.key === key && m.tab === tab);
}

/**
 * The marks once `tab` gives up the checkout of `line`: the overlay closed
 * without a payment, the payment failed, the billing setup, the account or
 * the cloud could not be read or failed. Only its own mark goes — another
 * tab's mark for the line stays — so the line is free for the other tabs at
 * once. A tab that already left the line alone never starts it by itself
 * later, so this brings back no second checkout from one sign-in (F4).
 */
export function releaseCheckoutMark(marks, line, tab, now) {
  const current = activeCheckoutMarks(marks, now);
  const key = cartLineKey(line);
  if (!key || !isShortText(tab, 100)) return current;
  return current.filter((m) => !(m.key === key && m.tab === tab));
}

/** The marks once page `tab` goes (`pagehide`: closed, reloaded or left):
 * every mark it set goes, the other tabs' stay. */
export function releaseTabCheckoutMarks(marks, tab, now) {
  const current = activeCheckoutMarks(marks, now);
  if (!isShortText(tab, 100)) return current;
  return current.filter((m) => m.tab !== tab);
}

/**
 * Whether another tab is checking `line` out (a mark in force that `tab` did
 * not set). The account page then does not start it by itself. The tab that
 * set the mark is not "another tab": its reload asks again.
 */
export function checkoutOpenElsewhere(marks, line, tab, now) {
  const key = cartLineKey(line);
  if (!key) return false;
  return activeCheckoutMarks(marks, now).some((m) => m.key === key && m.tab !== tab);
}

/**
 * What the account page does with the checkout its address asks for, at the
 * first signed-in render of a page load (tried once, never later by itself):
 *  - "none": nothing is asked;
 *  - "drop": the cart no longer holds exactly that line (paid, removed or
 *    changed meanwhile, or a shop the cart cannot hold) — start nothing and
 *    take the request out of the address;
 *  - "elsewhere": another tab is checking that line out — start nothing;
 *  - "failed": the account could not be read (`accountRead` false: `/v1/me`
 *    failed) — say "Checkout failed" and start nothing; the request stays, a
 *    reload asks again;
 *  - "start": start it; `line` is the cart's line.
 * `accountRead` undefined = not read yet (the first look, before `/v1/me`):
 * judged on the cart and the other tabs only.
 * When the cart cannot be consulted — `cartUnread` (the store refused the
 * read) or the shop kept its cart in its page (`request.cartInPage`) — the
 * address is all there is: its line is paid as asked (`requestedCartLine`).
 */
export function autoCheckoutStep({ request, accountRead, lines, cartUnread = false, marks, tab, now, pricing = PRICING } = {}) {
  if (!request) return { action: "none" };
  const line =
    cartUnread || request.cartInPage
      ? requestedCartLine(request, pricing)
      : cartLineForRequest(lines, request, pricing);
  if (!line) return { action: "drop" };
  if (checkoutOpenElsewhere(marks, line, tab, now)) return { action: "elsewhere" };
  if (accountRead === false) return { action: "failed" };
  return { action: "start", line };
}

/** Where a payment the gateway took, but the cloud has not yet confirmed, is
 * kept (localStorage) until `POST /v1/billing/confirm` answers 2xx. */
export function pendingConfirmStorageKey(product) {
  return `kumkaj.cloud.confirm.${product}.v1`;
}

/** A paid line as `lineOfPayload` gives it, from anything a store holds. */
function cleanPaidLine(line) {
  if (!line || typeof line !== "object" || Array.isArray(line)) return null;
  if (!CART_OFFERS.includes(line.offer)) return null;
  const typed = line.booksId == null ? "" : line.booksId;
  if (typeof typed !== "string") return null;
  const booksId = validBooksId(typed);
  if (normalizeBooksId(typed) && !booksId) return null;
  if (line.offer === "live_cloud") {
    if (!booksId || !isAmount(line.quotaGb) || !isAmount(line.speedMbps)) return null;
    return { offer: "live_cloud", booksId, quotaGb: line.quotaGb, speedMbps: line.speedMbps };
  }
  return { offer: "support_only", booksId };
}

/** A kept confirm: the gateway's transaction (any printable id it gives, so
 * none is skipped for its spelling), the account that paid (its uid) and
 * the paid line (null when not known — the payment is kept anyway). */
function cleanPendingConfirm(entry) {
  if (!entry || typeof entry !== "object" || Array.isArray(entry)) return null;
  const { transactionId, uid } = entry;
  if (typeof transactionId !== "string" || !/^[\x21-\x7e]{1,200}$/.test(transactionId)) return null;
  if (!isShortText(uid, 128) || /[\u0000-\u001f\u007f]/.test(uid)) return null;
  return { transactionId, uid, line: cleanPaidLine(entry.line) };
}

/** Kept confirms the page can trust; one per transaction (the later stays). */
export function cleanPendingConfirms(value) {
  if (!Array.isArray(value)) return [];
  const out = [];
  for (const entry of value) {
    const p = cleanPendingConfirm(entry);
    if (!p) continue;
    const at = out.findIndex((o) => o.transactionId === p.transactionId);
    if (at >= 0) out.splice(at, 1);
    out.push(p);
  }
  return out;
}

/** The stored text → kept confirms; never throws. */
export function parsePendingConfirms(raw) {
  if (typeof raw !== "string" || !raw) return [];
  try {
    return cleanPendingConfirms(JSON.parse(raw));
  } catch {
    return [];
  }
}

/** Kept confirms → the text that is stored. */
export function serializePendingConfirms(list) {
  return JSON.stringify(cleanPendingConfirms(list));
}

/** The kept confirms once the gateway said `entry` was paid. */
export function addPendingConfirm(list, entry) {
  const current = cleanPendingConfirms(list);
  const p = cleanPendingConfirm(entry);
  if (!p) return current;
  return [...current.filter((o) => o.transactionId !== p.transactionId), p];
}

/** The kept confirms that account `uid` sends — only the account that paid;
 * with nobody signed in, nothing. */
export function pendingConfirmsFor(list, uid) {
  if (!isShortText(uid, 128)) return [];
  return cleanPendingConfirms(list).filter((p) => p.uid === uid);
}

/**
 * The kept confirms account `uid` sends now: its own (`pendingConfirmsFor`)
 * that this page load has not sent yet (`sent`: transaction ids). Once per
 * load per payment, not per account: a payer who was signed out when Paddle
 * said "completed" and signs back in on the same page sends it then.
 */
export function pendingConfirmsToSend(list, uid, sent) {
  const done = sent instanceof Set ? sent : new Set(Array.isArray(sent) ? sent : []);
  return pendingConfirmsFor(list, uid).filter((p) => !done.has(p.transactionId));
}

/** The kept confirms once the cloud confirmed `transactionId` (2xx). */
export function withoutPendingConfirm(list, transactionId) {
  return cleanPendingConfirms(list).filter((p) => p.transactionId !== transactionId);
}

/** The cloud's refusals of a confirm that no later confirm can change
 * (services/khaynjo-cloud README § Error codes; Paddle is not asked). */
const CONFIRM_REFUSED_FOR_GOOD = {
  404: "checkout_not_found",
  403: "transaction_other_account",
  400: "invalid_transaction_id",
};

/**
 * Whether a kept confirm is done with after the cloud's answer: confirmed
 * (2xx), or refused for good — no checkout of that cloud carries the
 * transaction, it is another account's, it is no Paddle transaction id.
 * Anything else stays kept and is sent again at the next load: a payment not
 * completed yet, a sign-in that ran out, a busy, failing or silent cloud.
 */
export function pendingConfirmSettled(httpStatus, code) {
  const status = Number(httpStatus);
  if (status >= 200 && status < 300) return true;
  return Object.hasOwn(CONFIRM_REFUSED_FOR_GOOD, status) && CONFIRM_REFUSED_FOR_GOOD[status] === code;
}

/**
 * The transaction Paddle's "completed" event paid: the event's
 * `transaction_id`, else the transaction this page opened the overlay with.
 * The event's own `id` is Paddle's checkout id (`che_…`), which the cloud
 * refuses — taken only when nothing else is known, so a payment is never
 * left unkept.
 */
export function paidTransactionId(eventData, openedTransactionId) {
  const text = (v) => (typeof v === "string" ? v.trim() : "");
  const data = eventData && typeof eventData === "object" ? eventData : {};
  return text(data.transaction_id) || text(openedTransactionId) || text(data.id);
}

/** The shop the address names (`/shop?books=<id>`, as the app opens it), else "". */
export function booksIdFromSearch(search) {
  return validBooksId(new URLSearchParams(String(search || "")).get("books"));
}

/**
 * The Books id field when the shop page opens: the id in the address, else
 * the one kept for this tab, else empty. Anything that is not a whole id is
 * ignored.
 */
export function booksIdAtOpen(search, kept) {
  return booksIdFromSearch(search) || validBooksId(kept);
}

/**
 * The one next step the shop page shows (2026-12-22: one message, one next
 * step per state; never a path that ends in a refusal).
 *
 *   auth   — "unknown" before the first sign-in answer, "out", or "in"
 *   shops  — the account's shops (`shopRowView` rows); null while they load,
 *            false when they could not be read
 *   sent   — the shop the app or the Account page sent (`?books=`), or ""
 *   picked — the shop chosen in this page's picker, or ""
 *
 * Returns { step, shopId, sentNotYours }:
 *   checking    — waiting for the sign-in answer
 *   sign_in     — nobody is signed in: sign in first (prices stay visible)
 *   loading     — signed in, the shops are being read
 *   load_failed — signed in, the shops could not be read: try again
 *   no_shop     — signed in, no shop is linked to this account
 *   pick        — several shops (or the sent one is not this account's):
 *                 choose one
 *   ready       — `shopId` is the shop to pay for
 * `sentNotYours` is true when a shop was sent that this account does not
 * own; then nothing is chosen for the visitor.
 */
export function shopPageStep({ auth, shops, sent, picked } = {}) {
  const none = { shopId: "", sentNotYours: false };
  if (auth === "unknown") return { step: "checking", ...none };
  if (auth !== "in") return { step: "sign_in", ...none };
  if (shops == null) return { step: "loading", ...none };
  if (!Array.isArray(shops)) return { step: "load_failed", ...none };
  const ids = shops.map((r) => normalizeBooksId(r?.id)).filter(isBooksId);
  if (!ids.length) return { step: "no_shop", ...none };
  const chosen = validBooksId(picked);
  if (chosen && ids.includes(chosen)) return { step: "ready", shopId: chosen, sentNotYours: false };
  const sentId = validBooksId(sent);
  if (sentId && ids.includes(sentId)) return { step: "ready", shopId: sentId, sentNotYours: false };
  if (sentId) return { step: "pick", shopId: "", sentNotYours: true };
  if (ids.length === 1) return { step: "ready", shopId: ids[0], sentNotYours: false };
  return { step: "pick", ...none };
}

/**
 * What the shop page keeps for the tab while the Books id field is typed in:
 * a whole id (normalised), "" once the field is empty, null — keep what is
 * kept — while the id is half typed.
 */
export function booksIdToKeep(typed) {
  const id = normalizeBooksId(typed);
  if (!id) return "";
  return isBooksId(id) ? id : null;
}

/** `href` as path + query + hash, without the named query parameters. */
export function addressWithout(href, names) {
  const u = new URL(String(href || "/"), "http://localhost");
  for (const name of names) u.searchParams.delete(name);
  return u.pathname + u.search + u.hash;
}

/**
 * Where a visitor is sent back to after signing in — a page of this site
 * only. `raw` (the `next` parameter, the tab's kept value, the referrer's
 * path) is read the way the browser will read it, `new URL(raw, origin)`,
 * and taken only when it stays on `origin`. Refused: anything that does not
 * start with one "/", a backslash or a control character anywhere (the URL
 * parser reads "\" as "/" and drops tab and newline: `/\evil.example`), a path
 * that resolves to "//…" (`/.//evil.example`: another site once used as a
 * path), and the account page itself. Returns path + query + hash as
 * resolved, or null. Checked before the value is kept and before it is used.
 */
export function returnPathAfterSignIn(raw, origin) {
  if (typeof raw !== "string") return null;
  const text = raw.trim();
  if (!text.startsWith("/") || text.startsWith("//")) return null;
  if (/[\\\u0000-\u001f\u007f-\u009f]/.test(text)) return null;
  let site;
  let url;
  try {
    site = new URL(String(origin || "")).origin;
    url = new URL(text, site);
  } catch {
    return null;
  }
  if (!site || site === "null" || url.origin !== site) return null;
  const path = url.pathname + url.search + url.hash;
  if (!path.startsWith("/") || path.startsWith("//")) return null;
  if (url.pathname === "/account" || url.pathname.startsWith("/account/")) return null;
  return path;
}

/**
 * Cart policy: live cloud is one line per shop (`booksId`), not one SKU per account.
 * The same books id replaces (reconfigure). A different books id is another shop.
 * Support-only for a shop that already has live cloud in the cart is refused.
 * Unscoped support (no books id) is at most one line, and only when the cart
 * has no live cloud. Ids are compared and stored normalised (`normalizeBooksId`).
 *
 * @returns {{ ok: boolean, reason?: string, lines: object[] }}
 */
export function mergeShopCartLine(lines, line) {
  const current = Array.isArray(lines) ? lines.filter((l) => l && typeof l === "object") : [];
  if (!line || (line.offer !== "live_cloud" && line.offer !== "support_only")) {
    return { ok: false, reason: "unknown_offer", lines: current };
  }
  const booksId = normalizeBooksId(line.booksId);
  const hasBooks = isBooksId(booksId);
  if (booksId && !hasBooks) {
    return { ok: false, reason: "books_id_required", lines: current };
  }
  const sameShop = (l) => normalizeBooksId(l.booksId) === booksId;

  if (line.offer === "live_cloud") {
    if (!hasBooks) return { ok: false, reason: "books_id_required", lines: current };
    const kept = current.filter((l) => {
      if (l.offer === "live_cloud" && sameShop(l)) return false;
      if (l.offer === "support_only" && sameShop(l)) return false;
      if (l.offer === "support_only" && !isBooksId(l.booksId)) return false;
      return true;
    });
    kept.push({
      offer: "live_cloud",
      booksId,
      quotaGb: line.quotaGb,
      speedMbps: line.speedMbps,
      priceInrPaise: line.priceInrPaise,
    });
    return { ok: true, lines: kept };
  }

  if (hasBooks) {
    if (current.some((l) => l.offer === "live_cloud" && sameShop(l))) {
      return { ok: false, reason: "support_included", lines: current };
    }
    const kept = current.filter((l) => !(l.offer === "support_only" && sameShop(l)));
    kept.push({
      offer: "support_only",
      booksId,
      priceInrPaise: line.priceInrPaise,
    });
    return { ok: true, lines: kept };
  }

  if (current.some((l) => l.offer === "live_cloud")) {
    return { ok: false, reason: "support_included", lines: current };
  }
  const kept = current.filter((l) => !(l.offer === "support_only" && !isBooksId(l.booksId)));
  kept.push({ offer: "support_only", priceInrPaise: line.priceInrPaise });
  return { ok: true, lines: kept };
}

/**
 * What a person reads when the cloud refuses a checkout, or cannot be
 * reached: `[key, English]` for the page's `T()`. `code` is the cloud's
 * stable refusal code (`{"code": …}` in its answer; api.rs `code::*`),
 * `null` when the request never got an answer. A code this page does not
 * know keeps the old general "Checkout failed".
 */
export function checkoutRefusalText(code) {
  switch (code) {
    case null:
    case undefined:
      return ["acct_err_cloud_unreachable", "Can't reach the cloud service. Check the internet connection and try again."];
    case "unauthorized":
      return ["acct_err_signed_out", "Your sign-in has ended. Sign in again, then try again."];
    case "billing_disabled":
    case "provider_unavailable":
      return ["acct_billing_off", "Billing is not enabled on the cloud API yet."];
    case "books_not_registered":
      return ["shop_need_shop_steps", "To buy cloud, your shop must first exist in the Khaynjo app. On your shop's device, open the app and press Create new server if you have not set up a shop there yet. Then open Settings → Khaynjo account and sign in with this account. Your shop then shows up here."];
    case "books_other_account":
      return ["acct_err_shop_other_account", "This shop is linked to another account. Sign in with that account to pay for it."];
    case "books_id_required":
    case "invalid_books_id":
      return ["shop_need_shop_steps", "To buy cloud, your shop must first exist in the Khaynjo app. On your shop's device, open the app and press Create new server if you have not set up a shop there yet. Then open Settings → Khaynjo account and sign in with this account. Your shop then shows up here."];
    case "unknown_offer":
      return ["acct_err_offer_gone", "This offer has changed. Reload the page and choose again."];
    case "price_out_of_range":
      return ["acct_err_out_of_range", "That storage size cannot be bought. Choose again on the Shop page."];
    case "pay_window":
      return ["acct_err_pay_window", "The payment window could not open. Check the internet connection, allow khaynjo.com in any ad or content blocker, then try again. Nothing was charged."];
    case "agent_not_found":
      return ["acct_agent_not_found", "No active agent with that id."];
    case "agent_role_not_allowed":
      return ["acct_agent_no_roles", "This agent has no purchase role available for this shop."];
    default:
      // gateway, internal, a busy or failing cloud (http_5xx), a code this
      // page does not know yet: nothing was charged, and a later try may work.
      return ["acct_err_payment_service", "The payment could not be started. Try again in a few minutes."];
  }
}

/**
 * Whether a confirm of a payment the gateway took is worth sending again in
 * a moment, in this page load: no answer, a payment the gateway has not
 * finished, a busy or failing cloud or payment service. (Every confirm that
 * is not settled is also kept and sent at the next load.)
 */
export function confirmRetrySoon(httpStatus, code) {
  const status = Number(httpStatus);
  if (!status) return true; // no answer reached the page
  if (status >= 500) return true;
  return code === "payment_not_completed" || code === "gateway" || code === "internal";
}

/**
 * What the person reads when a payment the gateway took could not be
 * confirmed now, as `[key, English]` (holes: {mail}, {ref}). The money is
 * kept safe in every case: the cloud also hears of it from the gateway.
 */
export function confirmFailureText(httpStatus, code) {
  if (code === "unauthorized" || Number(httpStatus) === 401) {
    return ["acct_pay_sign_in_again", "Your payment went through. Sign in again with the account that paid, and the plan switches on."];
  }
  if (pendingConfirmSettled(httpStatus, code)) {
    return ["acct_pay_unmatched", "Your payment went through, but it could not be matched to this account. Write to {mail} with reference {ref} and we will sort it out."];
  }
  return ["acct_pay_confirm_later", "Your payment went through and is safe. The plan switches on within a few minutes: refresh this page then. You will not be charged again."];
}

/**
 * One row of the account's "Your shops" list, from a `/v1/sync/books` row:
 * the shop's name (or its short id), its plan line as `[key, English,
 * values]`, and the id the Shop page opens with. Never the account's plan:
 * each shop pays for itself.
 */
export function shopRowView(row) {
  const id = normalizeBooksId(row?.books_id) || "";
  const name =
    typeof row?.display_name === "string" && row.display_name.trim()
      ? { key: null, text: row.display_name.trim() }
      : { key: "acct_shop_unnamed", english: "Shop {id}", values: { id: id.slice(0, 8) } };
  const ent = row?.entitlement;
  if (!ent || !ent.includes_live_cloud) {
    return { id, name, plan: ["plan_free_title", "Free forever", {}] };
  }
  const plan =
    ent.quota_gb != null
      ? { key: "shop_live_line", english: "Live cloud · {gb} GB", values: { gb: String(ent.quota_gb) } }
      : { key: "plan_live_cloud_title", english: "Live cloud", values: {} };
  const date = typeof ent.ends_at === "string" ? ent.ends_at.slice(0, 10) : null;
  const values = { plan, date: date || "—" };
  switch (ent.state) {
    case "grace":
      return { id, name, plan: ["acct_shop_grace", "{plan} · ended {date} · still syncing for a short time — renew to keep it", values] };
    case "retrieve_only":
      return { id, name, plan: ["acct_shop_retrieve_only", "{plan} · ended {date} · not syncing; the backup can still be restored for a short time", values] };
    case "ended":
      return { id, name, plan: ["acct_shop_ended", "{plan} · ended {date}", values] };
    default:
      return date
        ? { id, name, plan: ["acct_plan_until", "{plan} · until {date}", values] }
        : { id, name, plan: [plan.key, plan.english, plan.values] };
  }
}
