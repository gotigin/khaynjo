/**
 * Khaynjo Cloud shop catalog — docs/CLOUD_PLANS.md (2026-12-03).
 * Configure: floor + quota + speed + obligatory support. Tax exclusive INR.
 */
import {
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
  floorPaise: 150_000,
  quotaPaisePerGb: 30_000,
  speedPaisePerMbps: 60_000,
  supportPaise: 300_000,
  minQuotaGb: 10,
  stepQuotaGb: 1,
  minSpeedMbps: 2.5,
  stepSpeedMbps: 0.5,
  maxQuotaGb: 500,
  maxSpeedMbps: 50,
};

export function liveCloudPaise(quotaGb, speedMbps) {
  const gb = Math.max(PRICING.minQuotaGb, Math.round(quotaGb));
  const half = Math.round(speedMbps / PRICING.stepSpeedMbps);
  const mbps = Math.max(PRICING.minSpeedMbps, half * PRICING.stepSpeedMbps);
  return (
    PRICING.floorPaise +
    gb * PRICING.quotaPaisePerGb +
    Math.round(mbps * PRICING.speedPaisePerMbps) +
    PRICING.supportPaise
  );
}

export function minLivePaise() {
  return liveCloudPaise(PRICING.minQuotaGb, PRICING.minSpeedMbps);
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
    blurb: "Configure quota and sync speed for one shop. Dedicated support included. Add another line for each extra shop.",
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
    id: "support_only",
    title: "Dedicated support only",
    blurb: "Online support without live sync — not an add-on to live cloud. Unused days credit if you add cloud later.",
    priceInrPaise: PRICING.supportPaise,
    quotaGb: null,
    sellable: true,
    quoteOnly: false,
    configure: false,
  },
  {
    id: "custom",
    title: "Custom",
    blurb: "Agreed quota, speed, and support. Quote may be below the self-serve minimum or above.",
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
  return `₹${(paise / 100).toLocaleString("en-IN")}/yr ex-tax`;
}
