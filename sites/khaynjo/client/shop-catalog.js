/**
 * Khaynjo Cloud shop catalog — docs/CLOUD_PLANS.md (2026-12-21).
 * Configure: storage quota only — ₹5,000/yr for 10 GB, ₹300 per extra GB;
 * speed is not sold.
 * Tax exclusive INR. Standalone support_only is not sold on self-serve.
 */
import {
  BASE_PAISE,
  EXTRA_GB_PAISE,
  liveCloudPaise as sharedLivePaise,
  cartStorageKey,
  checkoutMarkStorageKey,
  pendingConfirmStorageKey,
  shopBooksStorageKey,
} from "../../_shared/shop/catalog.js";

/** The product this site sells (a page may name another before its scripts). */
export function siteProduct() {
  return (typeof window !== "undefined" && window.__KUMKAJ_PRODUCT__) || "khaynjo";
}

/** The cart's place in localStorage — the one name the shop page and the
 * account page both use (format: `parseStoredCart` / `serializeCart`). */
export function cartKey() {
  return cartStorageKey(siteProduct());
}

/** The Books id field's place in sessionStorage (this tab only). */
export function booksFieldKey() {
  return shopBooksStorageKey(siteProduct());
}

/** Where the lines being checked out are marked for the other tabs
 * (localStorage; `markCheckoutLine` / `checkoutOpenElsewhere`). */
export function checkoutMarksKey() {
  return checkoutMarkStorageKey(siteProduct());
}

/** Where payments the gateway took are kept until the cloud confirms them
 * (localStorage; `addPendingConfirm` / `pendingConfirmsFor`). */
export function pendingConfirmsKey() {
  return pendingConfirmStorageKey(siteProduct());
}

export const PRICING = {
  basePaise: BASE_PAISE,
  floorPaise: 0,
  quotaPaisePerGb: EXTRA_GB_PAISE,
  speedPaisePerMbps: 0,
  supportPaise: 0,
  minQuotaGb: 10,
  stepQuotaGb: 1,
  /** Not sold; carried on lines for the API shape only. */
  minSpeedMbps: 2.5,
  stepSpeedMbps: 0.5,
  maxQuotaGb: 500,
};

export function liveCloudPaise(quotaGb) {
  return sharedLivePaise(quotaGb, undefined, PRICING);
}

export function minLivePaise() {
  return liveCloudPaise(PRICING.minQuotaGb);
}

export const CLOUD_CATALOG = [
  {
    id: "free",
    title: "Free forever",
    blurb: "Full local product on your devices. No cloud fee.",
    priceInrPaise: 0,
    quotaGb: null,
    sellable: false,
    quoteOnly: false,
    configure: false,
  },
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
    /** One account may buy several; each line is a books_id. */
    multiShop: true,
  },
  {
    id: "custom",
    title: "Custom",
    blurb: "Agreed storage and terms. Quote may be below the self-serve minimum or above.",
    priceInrPaise: null,
    quotaGb: null,
    sellable: false,
    quoteOnly: true,
    configure: false,
  },
];

export function formatInrPaise(paise) {
  if (paise == null) return "Quote";
  if (paise === 0) return "₹0";
  return `₹${Math.round(paise / 100).toLocaleString("en-IN")}/yr ex-tax`;
}

/** Offers this site sells on self-serve: the catalogue's sellable ids. */
export const SELLABLE_OFFERS = CLOUD_CATALOG.filter((p) => p.sellable).map((p) => p.id);

/** Cart lines this site still sells. A cart an older page left (e.g. a
 * standalone support line from before 2026-12-15) never reaches the cart UI
 * or a checkout. */
export function sellableCartLines(lines) {
  return (Array.isArray(lines) ? lines : []).filter((l) => l && SELLABLE_OFFERS.includes(l.offer));
}

/** A `?checkout=` request only when it names an offer this site sells. */
export function sellableCheckoutRequest(request) {
  return request && SELLABLE_OFFERS.includes(request.offer) ? request : null;
}
