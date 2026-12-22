import assert from "node:assert/strict";
import {
  CHECKOUT_MARK_LEASE_MS,
  CHECKOUT_MARK_MS,
  CHECKOUT_MARK_RENEW_MS,
  CHECKOUT_PARAMS,
  CLOUD_CATALOG,
  activeCheckoutMarks,
  addPendingConfirm,
  addressWithout,
  autoCheckoutStep,
  booksIdAtOpen,
  shopPageStep,
  checkoutRefusalText,
  confirmFailureText,
  confirmRetrySoon,
  shopRowView,
  booksIdFromSearch,
  booksIdToKeep,
  cartLineForRequest,
  cartLineKey,
  cartStorageKey,
  checkoutAnswerRefuses,
  checkoutAnswerSettles,
  checkoutMarkStorageKey,
  checkoutMarkedBy,
  checkoutOpenElsewhere,
  checkoutParamsForLine,
  checkoutPayload,
  checkoutRequestFromSearch,
  clearCheckoutMark,
  cleanCartLines,
  findCartLine,
  formatInrPaise,
  isBooksId,
  lineOfPayload,
  lineToPay,
  liveCloudPaise,
  markCheckoutLine,
  mergeShopCartLine,
  minLivePaise,
  normalizeBooksId,
  parseCheckoutMarks,
  parsePendingConfirms,
  paidTransactionId,
  pendingConfirmSettled,
  pendingConfirmsFor,
  pendingConfirmsToSend,
  pendingConfirmStorageKey,
  parseStoredCart,
  PRICING,
  removeCartLine,
  releaseCheckoutMark,
  releaseTabCheckoutMarks,
  removePaidCartLine,
  requestedCartLine,
  returnPathAfterSignIn,
  serializeCart,
  serializeCheckoutMarks,
  serializePendingConfirms,
  shopBooksStorageKey,
  snapQuotaGb,
  snapSpeedMbps,
  validBooksId,
  withoutPendingConfirm,
} from "./catalog.js";

// Live cloud only (2026-12-21): offline use is a statement, not a plan,
// and there is no Custom quote card.
assert.deepEqual(
  CLOUD_CATALOG.map((p) => p.id),
  ["live_cloud"]
);
assert.ok(CLOUD_CATALOG.find((p) => p.id === "live_cloud").sellable);
assert.ok(
  CLOUD_CATALOG.find((p) => p.id === "live_cloud").multiShop,
  "live_cloud allows several shops per account"
);
assert.equal(
  CLOUD_CATALOG.find((p) => p.id === "support_only"),
  undefined,
  "support_only must not appear on the shop (removed from self-serve)"
);
// Quota only (2026-12-21): ₹5,000 for 10 GB, ₹300 per extra GB; speed is
// never priced.
assert.equal(minLivePaise(), 500_000);
assert.equal(liveCloudPaise(10, 2.5), 500_000);
assert.equal(liveCloudPaise(11, 3.0), 530_000);
assert.equal(liveCloudPaise(11, 50), 530_000);
assert.equal(liveCloudPaise(5), 500_000, "never under the minimum");
assert.equal(PRICING.stepQuotaGb, 1);
assert.equal(PRICING.stepSpeedMbps, 0.5);
// Shown in whole rupees, as CLOUD_PLANS.md § 2.2 quotes them and the app
// does (cloud_api::format_plan_price_inr): the minimum reads ₹10,000 beside
// "from ₹10,000/yr" on the same page, never ₹10,000.05. The charge itself
// still follows the unit formula above.
assert.equal(formatInrPaise(1_000_005), "₹10,000/yr ex-tax");
assert.equal(formatInrPaise(liveCloudPaise(25, 2.5)), "₹9,500/yr ex-tax");
assert.equal(formatInrPaise(1_666_675), "₹16,667/yr ex-tax");
assert.equal(formatInrPaise(123_456_789_00), "₹12,34,56,789/yr ex-tax");
assert.equal(formatInrPaise(null), "Quote");
assert.ok(
  CLOUD_CATALOG.every((p) => !/\bLAN\b/i.test(p.blurb)),
  "shop copy must not mention LAN"
);

const shopA = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
const shopB = "bbbbbbbb-cccc-4ddd-8eee-ffffffffffff";
assert.equal(isBooksId(shopA), true);
assert.equal(isBooksId("not-a-shop"), false);
assert.equal(isBooksId("support-766be5d7"), false); // an account user name is not a shop id
assert.equal(
  mergeShopCartLine([], { offer: "live_cloud", quotaGb: 10, speedMbps: 2.5 }).reason,
  "books_id_required"
);
assert.equal(
  mergeShopCartLine([], { offer: "support_only", booksId: "nope", priceInrPaise: 300_000 }).reason,
  "books_id_required"
);

let cart = mergeShopCartLine([], {
  offer: "live_cloud",
  booksId: shopA,
  quotaGb: 10,
  speedMbps: 2.5,
  priceInrPaise: 500_000,
});
assert.equal(cart.ok, true);
cart = mergeShopCartLine(cart.lines, {
  offer: "live_cloud",
  booksId: shopB,
  quotaGb: 20,
  speedMbps: 2.5,
  priceInrPaise: 1_200_000,
});
assert.equal(cart.lines.length, 2, "two live_cloud shops stay in the cart");
assert.deepEqual(
  cart.lines.map((l) => l.booksId).sort(),
  [shopA, shopB]
);
cart = mergeShopCartLine(cart.lines, {
  offer: "live_cloud",
  booksId: shopA,
  quotaGb: 12,
  speedMbps: 3,
  priceInrPaise: 990_000,
});
assert.equal(cart.lines.length, 2, "same shop reconfigures instead of stacking");
assert.equal(cart.lines.find((l) => l.booksId === shopA).quotaGb, 12);
assert.equal(cart.lines.find((l) => l.booksId === shopB).quotaGb, 20);

const supportOnA = mergeShopCartLine(cart.lines, {
  offer: "support_only",
  booksId: shopA,
  priceInrPaise: 300_000,
});
assert.equal(supportOnA.ok, false);
assert.equal(supportOnA.reason, "support_included");
const supportOnC = mergeShopCartLine(cart.lines, {
  offer: "support_only",
  booksId: "cccccccc-dddd-4eee-8fff-000000000000",
  priceInrPaise: 300_000,
});
assert.equal(supportOnC.ok, true);
assert.equal(supportOnC.lines.length, 3);

// --- A books id is one shop in any letter case (W-1) ---------------------
const shopC = "cccccccc-dddd-4eee-8fff-000000000000";
const shopAUpper = shopA.toUpperCase();
assert.equal(normalizeBooksId(`  ${shopAUpper}\n`), shopA);
assert.equal(normalizeBooksId(null), "");
assert.equal(normalizeBooksId(undefined), "");
assert.equal(isBooksId(shopAUpper), true);
assert.equal(validBooksId(` ${shopAUpper} `), shopA);
assert.equal(validBooksId("aaaaaaaa"), "");
assert.equal(validBooksId(shopA.replace(/-/g, "")), "", "only the hyphenated form is a books id here");
{
  let c = mergeShopCartLine([], {
    offer: "live_cloud",
    booksId: shopA,
    quotaGb: 10,
    speedMbps: 2.5,
    priceInrPaise: 500_000,
  });
  c = mergeShopCartLine(c.lines, {
    offer: "live_cloud",
    booksId: ` ${shopAUpper} `,
    quotaGb: 20,
    speedMbps: 3,
    priceInrPaise: 800_000,
  });
  assert.equal(c.lines.length, 1, "the same shop in another letter case is the same line");
  assert.equal(c.lines[0].booksId, shopA, "ids are stored normalised");
  assert.equal(c.lines[0].quotaGb, 20);
  const s = mergeShopCartLine(c.lines, {
    offer: "support_only",
    booksId: shopAUpper,
    priceInrPaise: 300_000,
  });
  assert.equal(s.reason, "support_included", "support for a shop with live cloud, typed in capitals");
  // A line an older page stored in capitals is still that shop.
  const old = [{ offer: "support_only", booksId: shopAUpper, priceInrPaise: 300_000 }];
  const live = mergeShopCartLine(old, {
    offer: "live_cloud",
    booksId: shopA,
    quotaGb: 10,
    speedMbps: 2.5,
    priceInrPaise: 500_000,
  });
  assert.deepEqual(live.lines.map((l) => l.offer), ["live_cloud"]);
}

// --- Unscoped support (no shop) ------------------------------------------
{
  const one = mergeShopCartLine([], { offer: "support_only", priceInrPaise: 300_000 });
  assert.equal(one.ok, true);
  assert.deepEqual(one.lines, [{ offer: "support_only", priceInrPaise: 300_000 }]);
  const again = mergeShopCartLine(one.lines, { offer: "support_only", priceInrPaise: 300_000 });
  assert.equal(again.lines.length, 1, "at most one support line without a shop");
  const refused = mergeShopCartLine(cart.lines, { offer: "support_only", priceInrPaise: 300_000 });
  assert.equal(refused.reason, "support_included");
  const withLive = mergeShopCartLine(one.lines, {
    offer: "live_cloud",
    booksId: shopA,
    quotaGb: 10,
    speedMbps: 2.5,
    priceInrPaise: 500_000,
  });
  assert.deepEqual(withLive.lines.map((l) => l.offer), ["live_cloud"]);
}

// --- Snapping: the sliders and the account page share it (W-8) ------------
// A site's sliders stop at its own maxima (Khaynjo: 500 GB, 50 Mbps).
const SLIDER_PRICING = { ...PRICING, maxQuotaGb: 500, maxSpeedMbps: 50 };
assert.equal(snapSpeedMbps(2.7), 2.5, "a hand-made mbps=2.7 becomes a step the cloud accepts");
assert.equal(snapSpeedMbps("2.7"), 2.5);
assert.equal(snapSpeedMbps(2.8), 3);
assert.equal(snapSpeedMbps(3.25), 3.5);
assert.equal(snapSpeedMbps(1), 2.5);
assert.equal(snapSpeedMbps(-4), 2.5);
assert.equal(snapSpeedMbps("fast"), 2.5);
assert.equal(snapSpeedMbps(""), 2.5);
assert.equal(snapSpeedMbps(null), 2.5);
assert.equal(snapSpeedMbps(Infinity), 2.5);
assert.equal(snapSpeedMbps(120), 120, "no maximum unless the page's pricing sets one");
assert.equal(snapSpeedMbps(120, SLIDER_PRICING), 50);
assert.equal(snapQuotaGb(10.4), 10);
assert.equal(snapQuotaGb("12.6"), 13);
assert.equal(snapQuotaGb(3), 10);
assert.equal(snapQuotaGb("many"), 10);
assert.equal(snapQuotaGb(undefined), 10);
assert.equal(snapQuotaGb(9000), 9000);
assert.equal(snapQuotaGb(9000, SLIDER_PRICING), 500);
for (const mbps of [2.5, 3, 7.5, 50]) {
  assert.equal(snapSpeedMbps(mbps, SLIDER_PRICING), mbps, "a slider value stays as it is");
}
for (const gb of [10, 11, 250, 500]) {
  assert.equal(snapQuotaGb(gb, SLIDER_PRICING), gb, "a slider value stays as it is");
}
// A finite number so large that the step overflows is not a number either:
// never Infinity (JSON would send null and the cloud buy its minimum).
assert.equal(snapSpeedMbps(1e308), 2.5, "mbps=1e308 overflows the half step: the minimum, not Infinity");
assert.equal(snapSpeedMbps("1e308"), 2.5);
assert.equal(snapSpeedMbps(Number.MAX_VALUE, SLIDER_PRICING), 2.5);
assert.equal(snapSpeedMbps(-1e308), 2.5);
assert.ok(Number.isFinite(snapQuotaGb(Number.MAX_VALUE)), "a quota that large stays finite (the cloud refuses it)");
assert.equal(
  JSON.stringify(checkoutPayload(checkoutRequestFromSearch("?checkout=live_cloud&gb=10&mbps=1e308"), "mock")),
  '{"plan_id":"live_cloud","provider":"mock","quota_gb":10,"speed_mbps":2.5}'
);

// --- One cart key, one cart format, for both pages (W-3) ------------------
assert.equal(cartStorageKey("khaynjo"), "kumkaj.cloud.cart.khaynjo.v4");
assert.equal(shopBooksStorageKey("khaynjo"), "kumkaj.cloud.shop.books.khaynjo");
assert.notEqual(cartStorageKey("khaynjo"), shopBooksStorageKey("khaynjo"));

// --- The stored cart is validated when read (W-5) -------------------------
const liveA = { offer: "live_cloud", booksId: shopA, quotaGb: 20, speedMbps: 3, priceInrPaise: 800_000 };
const liveB = { offer: "live_cloud", booksId: shopB, quotaGb: 10, speedMbps: 2.5, priceInrPaise: 500_000 };
const supportC = { offer: "support_only", booksId: shopC, priceInrPaise: 300_000 };
const supportAny = { offer: "support_only", priceInrPaise: 300_000 };
assert.deepEqual(parseStoredCart(null), []);
assert.deepEqual(parseStoredCart(""), []);
assert.deepEqual(parseStoredCart("not json"), []);
assert.deepEqual(parseStoredCart("{}"), []);
assert.deepEqual(parseStoredCart('"text"'), []);
assert.deepEqual(parseStoredCart("[null]"), [], "a stored [null] is an empty cart, not a crash");
assert.deepEqual(
  parseStoredCart(
    JSON.stringify([
      null,
      7,
      "line",
      [liveA],
      { offer: "steady", priceInrPaise: 600_000 },
      { offer: "custom", priceInrPaise: null },
      { ...liveA, quotaGb: "<img src=x onerror=alert(1)>" },
      { ...liveA, speedMbps: "3" },
      { ...liveA, quotaGb: 0 },
      { ...liveA, priceInrPaise: "9000" },
      { ...liveA, priceInrPaise: -1 },
      { ...liveA, booksId: "x" },
      { ...liveA, booksId: 12 },
      { offer: "live_cloud", quotaGb: 10, speedMbps: 2.5, priceInrPaise: 500_000 },
      { offer: "support_only", booksId: "half-an-id", priceInrPaise: 300_000 },
      { offer: "support_only" },
    ])
  ),
  [],
  "unknown offers, numbers that are not numbers, bad ids and non-objects are dropped"
);
assert.deepEqual(
  parseStoredCart(JSON.stringify([liveA, liveB, supportC, supportAny])),
  [liveA, liveB, supportC, supportAny],
  "a cart the page wrote comes back as it was"
);
assert.deepEqual(
  parseStoredCart(JSON.stringify([{ ...liveA, booksId: shopAUpper, extra: "<b>" }])),
  [liveA],
  "ids come back normalised; fields the cart does not have are left behind"
);
assert.deepEqual(
  parseStoredCart(JSON.stringify([{ ...liveA, booksId: shopAUpper, quotaGb: 10 }, liveB, liveA])),
  [liveB, liveA],
  "two stored lines for one shop: the later one stays"
);
assert.deepEqual(
  parseStoredCart(JSON.stringify([{ ...supportAny, booksId: "" }, { ...supportAny, booksId: null }])),
  [supportAny]
);
assert.deepEqual(cleanCartLines("nope"), []);
assert.deepEqual(parseStoredCart(serializeCart([liveA, null, supportAny])), [liveA, supportAny]);

// --- A line is its offer and its shop (W-3, W-4) --------------------------
assert.equal(cartLineKey(liveA), cartLineKey({ offer: "live_cloud", booksId: shopAUpper }));
assert.notEqual(cartLineKey(liveA), cartLineKey(liveB));
assert.notEqual(cartLineKey(liveA), cartLineKey({ offer: "support_only", booksId: shopA }));
assert.equal(cartLineKey(supportAny), cartLineKey({ offer: "support_only", booksId: "" }));
assert.notEqual(cartLineKey(supportAny), cartLineKey(supportC));
assert.equal(cartLineKey(null), "");
const three = [liveA, liveB, supportC];
// Remove acts on the line, not on a row number: another tab already removed
// A and B, this tab still shows three rows and presses Remove on C, then on A.
assert.deepEqual(removeCartLine([supportC], supportC), [], "the line itself goes");
assert.deepEqual(removeCartLine([supportC], liveA), [supportC], "a line that is gone removes nothing");
assert.deepEqual(removeCartLine(three, liveB), [liveA, supportC]);
assert.deepEqual(removeCartLine(three, { offer: "live_cloud", booksId: shopAUpper }), [liveB, supportC]);
assert.deepEqual(
  removeCartLine(three, { offer: "support_only", booksId: shopA }),
  three,
  "support for shop A is not shop A's live cloud line"
);
assert.deepEqual(removeCartLine([liveA, supportAny], { offer: "support_only", booksId: "" }), [liveA]);
assert.deepEqual(removeCartLine([liveA, supportC], { offer: "support_only" }), [liveA, supportC]);
assert.deepEqual(removeCartLine("[null]", liveA), []);
assert.deepEqual(findCartLine(three, { offer: "live_cloud", booksId: shopB }), liveB);
assert.equal(findCartLine(three, { offer: "live_cloud", booksId: shopC }), null);

// --- Checkout pays one line; once paid it leaves the cart (W-3) -----------
assert.deepEqual(lineToPay(three), liveA, "the cart's one control pays the first line");
assert.deepEqual(lineToPay([liveB]), liveB);
assert.deepEqual(lineToPay(three, supportC), supportC, "a line's own control pays that line");
assert.deepEqual(lineToPay(three, { offer: "live_cloud", booksId: shopB.toUpperCase() }), liveB);
assert.equal(lineToPay([liveA], liveB), null, "a row whose line has left the cart pays nothing");
assert.equal(lineToPay([]), null);
{
  // Pay A (the account page removes it), then the one control pays B — not A again.
  const afterA = removeCartLine(three, { offer: "live_cloud", booksId: shopA });
  assert.deepEqual(lineToPay(afterA), liveB);
  const afterB = removeCartLine(afterA, { offer: "live_cloud", booksId: shopB });
  assert.deepEqual(lineToPay(afterB), supportC);
  assert.deepEqual(removeCartLine(afterB, { offer: "support_only", booksId: shopC }), []);
}

// --- Shop → account: the address and the body sent (W-3, W-8) -------------
assert.deepEqual(CHECKOUT_PARAMS, ["checkout", "gb", "mbps", "books", "cart"]);
assert.deepEqual(checkoutParamsForLine(liveA), [
  ["checkout", "live_cloud"],
  ["gb", "20"],
  ["mbps", "3"],
  ["books", shopA],
]);
assert.deepEqual(checkoutParamsForLine(supportC), [
  ["checkout", "support_only"],
  ["books", shopC],
]);
assert.deepEqual(checkoutParamsForLine(supportAny), [["checkout", "support_only"]]);
for (const line of [liveA, liveB, supportC, supportAny]) {
  const search = `?${new URLSearchParams(checkoutParamsForLine(line))}`;
  const asked = checkoutRequestFromSearch(search);
  assert.equal(
    cartLineKey(asked),
    cartLineKey(line),
    "what the account page is asked to pay is the cart line that was pressed"
  );
  for (const name of new URLSearchParams(search).keys()) {
    assert.ok(CHECKOUT_PARAMS.includes(name), `${name} is taken out of the address again`);
  }
}
assert.equal(checkoutRequestFromSearch(""), null);
assert.equal(checkoutRequestFromSearch("?next=/shop"), null);
assert.equal(checkoutRequestFromSearch("?checkout=custom"), null, "only what the site sells");
assert.equal(checkoutRequestFromSearch("?checkout=steady"), null);
assert.deepEqual(checkoutRequestFromSearch(`?checkout=LIVE_CLOUD&gb=20&mbps=3&books=${shopAUpper}`), {
  offer: "live_cloud",
  booksId: shopA,
  quotaGb: 20,
  speedMbps: 3,
});
assert.deepEqual(checkoutRequestFromSearch("?checkout=live_cloud"), {
  offer: "live_cloud",
  booksId: "",
  quotaGb: 10,
  speedMbps: 2.5,
});
assert.deepEqual(checkoutRequestFromSearch("?checkout=support_only"), {
  offer: "support_only",
  booksId: "",
});
{
  const handMade = checkoutRequestFromSearch(`?checkout=live_cloud&gb=10.6&mbps=2.7&books=${shopA}`);
  assert.equal(handMade.speedMbps, 2.5);
  assert.equal(handMade.quotaGb, 11);
  assert.deepEqual(checkoutPayload(handMade, "paddle"), {
    plan_id: "live_cloud",
    provider: "paddle",
    quota_gb: 11,
    speed_mbps: 2.5,
    books_id: shopA,
  });
}
assert.deepEqual(
  checkoutPayload({ offer: "live_cloud", quotaGb: "x", speedMbps: 2.7, booksId: ` ${shopAUpper} ` }, "mock"),
  { plan_id: "live_cloud", provider: "mock", quota_gb: 10, speed_mbps: 2.5, books_id: shopA }
);
assert.ok(Number.isInteger(checkoutPayload({ offer: "live_cloud", quotaGb: 12.5 }, "paddle").quota_gb));
// A cloud that knows nothing of shops gets no field it did not have before.
assert.deepEqual(checkoutPayload({ offer: "support_only" }, "paddle"), {
  plan_id: "support_only",
  provider: "paddle",
});
assert.deepEqual(checkoutPayload({ offer: "live_cloud", quotaGb: 10, speedMbps: 2.5 }, "paddle"), {
  plan_id: "live_cloud",
  provider: "paddle",
  quota_gb: 10,
  speed_mbps: 2.5,
});
assert.deepEqual(checkoutPayload({ offer: "support_only", booksId: shopC }, "paddle"), {
  plan_id: "support_only",
  provider: "paddle",
  books_id: shopC,
});
// Agent attribution: both fields or neither (partial is ignored here; API refuses).
assert.deepEqual(
  checkoutPayload(
    {
      offer: "live_cloud",
      quotaGb: 10,
      speedMbps: 2.5,
      booksId: shopA,
      agentId: "  ag_demo  ",
      purchaseRole: "sales",
    },
    "paddle"
  ),
  {
    plan_id: "live_cloud",
    provider: "paddle",
    quota_gb: 10,
    speed_mbps: 2.5,
    books_id: shopA,
    agent_id: "ag_demo",
    purchase_role: "sales",
  }
);
assert.deepEqual(
  checkoutPayload(
    { offer: "support_only", booksId: shopC, agentId: "ag_demo" },
    "paddle"
  ),
  { plan_id: "support_only", provider: "paddle", books_id: shopC },
  "agent id alone is not sent"
);

// --- The account page starts only a line the cart still holds (F1) --------
{
  const held = [liveA, liveB, supportC, supportAny];
  // The address the shop builds for a line finds exactly that line.
  for (const line of held) {
    const asked = checkoutRequestFromSearch(`?${new URLSearchParams(checkoutParamsForLine(line))}`);
    assert.deepEqual(cartLineForRequest(held, asked), line, "the line the shop sent is the line found");
  }
  const askedA = checkoutRequestFromSearch(`?checkout=live_cloud&gb=20&mbps=3&books=${shopA}`);
  // Paid (it left the cart), removed in the shop, or never there: nothing.
  assert.equal(cartLineForRequest([liveB, supportC], askedA), null, "Back + reload after paying A starts nothing");
  assert.equal(cartLineForRequest([], askedA), null);
  assert.equal(cartLineForRequest("[null]", askedA), null);
  assert.equal(cartLineForRequest(null, askedA), null);
  // The same shop with another quota or speed is not that line.
  assert.equal(cartLineForRequest([{ ...liveA, quotaGb: 100 }], askedA), null, "another quota");
  assert.equal(cartLineForRequest([{ ...liveA, speedMbps: 3.5 }], askedA), null, "another speed");
  // Compared after snapping, on both sides.
  const handMade = checkoutRequestFromSearch(`?checkout=live_cloud&gb=10.6&mbps=2.7&books=${shopAUpper}`);
  const snappedA = { ...liveA, quotaGb: 11, speedMbps: 2.5, priceInrPaise: 530_000 };
  assert.deepEqual(cartLineForRequest([snappedA], handMade), snappedA, "gb=10.6&mbps=2.7 is the 11 GB · 2.5 Mbps line");
  assert.equal(cartLineForRequest([liveA, supportC], handMade), null, "a hand-made link for a line not in the cart");
  assert.deepEqual(cartLineForRequest([{ ...liveA, quotaGb: 20.2 }], askedA), { ...liveA, quotaGb: 20.2 });
  // Support: the offer and the shop (or none).
  assert.equal(cartLineForRequest([supportAny], { offer: "support_only", booksId: shopC }), null);
  assert.equal(cartLineForRequest([supportC], { offer: "support_only", booksId: "" }), null);
  assert.equal(cartLineForRequest([liveA], { offer: "support_only", booksId: shopA }), null);
  assert.deepEqual(cartLineForRequest([supportC, supportAny], { offer: "support_only" }), supportAny);
  // No request, or none the site sells.
  assert.equal(cartLineForRequest(held, null), null);
  assert.equal(cartLineForRequest(held, { offer: "custom" }), null);
  // A shop id spelled another way names no line (F6).
  assert.equal(
    cartLineForRequest([supportAny, supportC], { offer: "support_only", booksId: shopC.replace(/-/g, "") }),
    null
  );
}

// --- A paid line leaves the cart only as it was paid (F7) -----------------
{
  const sent = checkoutPayload(checkoutRequestFromSearch(`?checkout=live_cloud&gb=20&mbps=3&books=${shopA}`), "paddle");
  const paid = lineOfPayload(sent);
  assert.deepEqual(paid, { offer: "live_cloud", booksId: shopA, quotaGb: 20, speedMbps: 3 }, "what was sent is what is paid");
  assert.deepEqual(removePaidCartLine([liveA, liveB], paid), [liveB]);
  // Another tab changed A to 100 GB while 20 GB was being paid: it stays.
  const upgraded = { ...liveA, quotaGb: 100, priceInrPaise: 3_200_000 };
  assert.deepEqual(removePaidCartLine([upgraded, liveB], paid), [upgraded, liveB], "the 100 GB line is still to pay");
  assert.deepEqual(removePaidCartLine([{ ...liveA, speedMbps: 5 }], paid), [{ ...liveA, speedMbps: 5 }]);
  assert.deepEqual(removePaidCartLine([liveB], paid), [liveB], "a line already gone removes nothing");
  assert.deepEqual(removePaidCartLine([liveA], null), [liveA]);
  assert.deepEqual(removePaidCartLine("[null]", paid), []);
  // Support: the offer and the shop.
  const anySupport = lineOfPayload({ plan_id: "support_only", provider: "mock" });
  assert.deepEqual(anySupport, { offer: "support_only", booksId: "" });
  assert.deepEqual(removePaidCartLine([supportC, supportAny], anySupport), [supportC]);
  assert.deepEqual(
    removePaidCartLine([supportC, supportAny], lineOfPayload({ plan_id: "support_only", provider: "mock", books_id: shopC })),
    [supportAny]
  );
  assert.equal(lineOfPayload(null), null);
  assert.equal(lineOfPayload({ plan_id: "custom" }), null);
  assert.equal(lineOfPayload({ plan_id: "support_only", books_id: "garbage" }), null, "never the unscoped line");
}

// --- A line being checked out is marked for the other tabs (F4) ----------
{
  const t0 = 1_700_000_000_000;
  const MIN = 60_000;
  assert.equal(CHECKOUT_MARK_MS, 10 * MIN);
  assert.equal(checkoutMarkStorageKey("khaynjo"), "kumkaj.cloud.checkout.khaynjo.v1");
  assert.notEqual(checkoutMarkStorageKey("khaynjo"), cartStorageKey("khaynjo"));
  // Tab 2 starts A's checkout: A is marked (a lease tab 2 renews, below).
  const marks = markCheckoutLine([], liveA, "tab-2", t0);
  assert.deepEqual(marks, [{ key: cartLineKey(liveA), tab: "tab-2", until: t0 + 2 * MIN }]);
  // Tab 1, signed in by that same sign-in, does not start A by itself ...
  assert.equal(checkoutOpenElsewhere(marks, liveA, "tab-1", t0 + MIN), true, "another tab is paying A");
  assert.equal(
    checkoutOpenElsewhere(marks, { offer: "live_cloud", booksId: shopAUpper, quotaGb: 10 }, "tab-1", t0),
    true,
    "A in any letter case, any configuration"
  );
  // ... but B is not marked, and support for A is another line.
  assert.equal(checkoutOpenElsewhere(marks, liveB, "tab-1", t0), false);
  assert.equal(checkoutOpenElsewhere(marks, { offer: "support_only", booksId: shopA }, "tab-1", t0), false);
  // The tab that marked it is not "another tab": its reload asks again (W-7).
  assert.equal(checkoutOpenElsewhere(marks, liveA, "tab-2", t0 + MIN), false);
  // Not renewed, the mark is gone one lease on.
  assert.equal(checkoutOpenElsewhere(marks, liveA, "tab-1", t0 + 2 * MIN), false);
  assert.deepEqual(activeCheckoutMarks(marks, t0 + 2 * MIN), []);
  // Paid, or refused by the cloud: the mark is cleared.
  assert.deepEqual(clearCheckoutMark(marks, liveA, t0 + MIN), []);
  assert.equal(checkoutOpenElsewhere(clearCheckoutMark(marks, liveA, t0), liveA, "tab-1", t0), false);
  // Marking again renews the mark; two lines are two marks; clearing one keeps the other.
  const both = markCheckoutLine(markCheckoutLine(marks, liveB, "tab-1", t0 + MIN), liveA, "tab-2", t0 + 2 * MIN);
  assert.deepEqual(
    both.map((m) => [m.key, m.tab, m.until]),
    [
      [cartLineKey(liveB), "tab-1", t0 + 3 * MIN],
      [cartLineKey(liveA), "tab-2", t0 + 4 * MIN],
    ]
  );
  assert.deepEqual(clearCheckoutMark(both, liveB, t0 + 2 * MIN).map((m) => m.key), [cartLineKey(liveA)]);
  // The unscoped support line is a line of its own.
  const anyMark = markCheckoutLine([], supportAny, "tab-2", t0);
  assert.equal(checkoutOpenElsewhere(anyMark, { offer: "support_only" }, "tab-1", t0), true);
  assert.equal(checkoutOpenElsewhere(anyMark, supportC, "tab-1", t0), false);
  // No tab, no line, an id that is not one: nothing is marked.
  assert.deepEqual(markCheckoutLine([], liveA, "", t0), []);
  assert.deepEqual(markCheckoutLine([], { offer: "support_only", booksId: "garbage" }, "tab-1", t0), []);
  assert.deepEqual(markCheckoutLine([], null, "tab-1", t0), []);
  assert.equal(checkoutOpenElsewhere(anyMark, { offer: "support_only", booksId: "garbage" }, "tab-1", t0), false);
  // The stored text: a round trip; anything odd in the store marks nothing.
  assert.deepEqual(parseCheckoutMarks(serializeCheckoutMarks(both), t0 + 2 * MIN), both);
  const markA = { key: cartLineKey(liveA), tab: "x", until: t0 + MIN };
  for (const raw of [
    null,
    "",
    "nope",
    "{}",
    "[null]",
    JSON.stringify([7, "x", [markA]]),
    JSON.stringify([{ ...markA, tab: "" }]),
    JSON.stringify([{ ...markA, tab: 3 }]),
    JSON.stringify([{ ...markA, key: "steady|" }]),
    JSON.stringify([{ ...markA, key: `live_cloud|${shopAUpper}` }]),
    JSON.stringify([{ ...markA, key: "live_cloud|nope" }]),
    JSON.stringify([{ ...markA, until: "later" }]),
    JSON.stringify([{ ...markA, until: t0 - 1 }]),
    JSON.stringify([{ ...markA, until: t0 + 11 * MIN }]),
  ]) {
    assert.deepEqual(parseCheckoutMarks(raw, t0), [], `not a mark: ${raw}`);
  }
  assert.deepEqual(parseCheckoutMarks(JSON.stringify([markA, { ...markA, tab: "y" }]), t0), [{ ...markA, tab: "y" }]);
}

// --- A cart the shop keeps in its page's memory can still be paid (N2) ----
{
  const t0 = 1_700_000_000_000;
  // The shop's store refused its cart: the address says so (cart=page).
  assert.deepEqual(checkoutParamsForLine(liveA, { cartInPage: true }), [
    ["checkout", "live_cloud"],
    ["gb", String(liveA.quotaGb)],
    ["mbps", String(liveA.speedMbps)],
    ["books", shopA],
    ["cart", "page"],
  ]);
  assert.deepEqual(checkoutParamsForLine(supportAny, { cartInPage: true }), [["checkout", "support_only"], ["cart", "page"]]);
  assert.equal(checkoutRequestFromSearch(`?${new URLSearchParams(checkoutParamsForLine(liveA))}`).cartInPage, undefined);
  const inPage = checkoutRequestFromSearch(`?${new URLSearchParams(checkoutParamsForLine(liveA, { cartInPage: true }))}`);
  assert.equal(inPage.cartInPage, true);
  for (const odd of ["Page", "1", "", "local"]) {
    assert.equal(checkoutRequestFromSearch(`?checkout=support_only&cart=${odd}`).cartInPage, undefined, `cart=${odd}`);
  }
  // The line the address names, as a cart would hold it.
  assert.deepEqual(requestedCartLine(inPage), { offer: "live_cloud", booksId: shopA, quotaGb: liveA.quotaGb, speedMbps: liveA.speedMbps });
  assert.deepEqual(
    requestedCartLine(checkoutRequestFromSearch(`?checkout=live_cloud&gb=10.6&mbps=2.7&books=${shopAUpper}`)),
    { offer: "live_cloud", booksId: shopA, quotaGb: 11, speedMbps: 2.5 },
    "snapped as the sliders snap, the id normalised"
  );
  assert.deepEqual(requestedCartLine(checkoutRequestFromSearch("?checkout=support_only")), { offer: "support_only", booksId: "" });
  assert.equal(requestedCartLine(checkoutRequestFromSearch("?checkout=live_cloud&gb=10&mbps=2.5")), null, "live cloud needs a shop");
  assert.equal(requestedCartLine(checkoutRequestFromSearch(`?checkout=support_only&books=${shopC.replace(/-/g, "")}`)), null, "never a shop id that is not one (F6)");
  assert.equal(requestedCartLine({ offer: "steady" }), null);
  assert.equal(requestedCartLine(null), null);
  // The account page pays the address's line when it cannot consult the cart.
  const step = (over = {}) =>
    autoCheckoutStep({ request: inPage, accountRead: true, lines: [], marks: [], tab: "tab-1", now: t0, ...over });
  const asLine = requestedCartLine(inPage);
  assert.deepEqual(step(), { action: "start", line: asLine }, "cart=page: the stored cart does not hold it");
  assert.deepEqual(step({ lines: [liveB] }), { action: "start", line: asLine }, "an older stored cart (the store was full)");
  const asked = { ...inPage, cartInPage: undefined };
  assert.deepEqual(step({ request: asked }), { action: "drop" }, "a stored cart decides as before (F1)");
  assert.deepEqual(step({ request: asked, cartUnread: true }), { action: "start", line: asLine }, "the store refused the read");
  assert.deepEqual(
    step({ request: { offer: "support_only", booksId: shopC.replace(/-/g, ""), cartInPage: true } }),
    { action: "drop" },
    "F6 still: a shop id that is not one is never paid"
  );
  assert.deepEqual(step({ marks: markCheckoutLine([], liveA, "tab-2", t0) }), { action: "elsewhere" }, "F4 still");
  assert.deepEqual(step({ accountRead: false }), { action: "failed" }, "F8 still");
}

// --- A tab that gives up a checkout gives its line back (N1) --------------
{
  const t0 = 1_700_000_000_000;
  const MIN = 60_000;
  const keyA = cartLineKey(liveA);
  // A mark is a lease its tab renews while its checkout is open.
  assert.equal(CHECKOUT_MARK_LEASE_MS, 2 * MIN);
  assert.ok(CHECKOUT_MARK_RENEW_MS * 3 <= CHECKOUT_MARK_LEASE_MS, "renewed several times per lease");
  const marked = markCheckoutLine([], liveA, "tab-1", t0);
  assert.deepEqual(marked, [{ key: keyA, tab: "tab-1", until: t0 + 2 * MIN }]);
  // Tab 1 died without a word (no pagehide): two minutes on, tab 2 may start A.
  assert.equal(checkoutOpenElsewhere(marked, liveA, "tab-2", t0 + 2 * MIN - 1), true);
  assert.equal(checkoutOpenElsewhere(marked, liveA, "tab-2", t0 + 2 * MIN), false, "a dead tab's mark lapses");
  // Tab 1 renews it while its overlay is open — never past ten minutes from the start.
  let held = marked;
  for (let at = t0 + MIN / 2; at < t0 + 10 * MIN; at += MIN / 2) held = markCheckoutLine(held, liveA, "tab-1", at, t0);
  assert.deepEqual(held, [{ key: keyA, tab: "tab-1", until: t0 + 10 * MIN }]);
  assert.equal(checkoutOpenElsewhere(held, liveA, "tab-2", t0 + 10 * MIN - 1), true);
  assert.equal(checkoutOpenElsewhere(held, liveA, "tab-2", t0 + 10 * MIN), false, "ten minutes at most");
  assert.deepEqual(markCheckoutLine(held, liveA, "tab-1", t0 + 10 * MIN, t0), [], "a renewal past ten minutes marks nothing");
  // Whose mark it is.
  assert.equal(checkoutMarkedBy(marked, liveA, "tab-1", t0), true);
  assert.equal(checkoutMarkedBy(marked, { ...liveA, quotaGb: 100 }, "tab-1", t0), true, "any configuration of A");
  assert.equal(checkoutMarkedBy(marked, liveA, "tab-2", t0), false);
  assert.equal(checkoutMarkedBy(marked, liveB, "tab-1", t0), false);
  assert.equal(checkoutMarkedBy(marked, liveA, "tab-1", t0 + 2 * MIN), false, "lapsed");
  assert.equal(checkoutMarkedBy(marked, null, "tab-1", t0), false);
  // Tab 1 gives up A (overlay closed, payment failed, the cloud failed): A is free at once ...
  const three = markCheckoutLine(markCheckoutLine(marked, liveB, "tab-1", t0), supportC, "tab-3", t0);
  const gaveUp = releaseCheckoutMark(three, liveA, "tab-1", t0 + 1);
  assert.equal(checkoutOpenElsewhere(gaveUp, liveA, "tab-2", t0 + 1), false);
  // ... its other line and another tab's line stay.
  assert.deepEqual(gaveUp.map((m) => [m.key, m.tab]), [[cartLineKey(liveB), "tab-1"], [cartLineKey(supportC), "tab-3"]]);
  // Only its own mark: a tab that took the line over keeps it.
  const takenOver = markCheckoutLine(marked, liveA, "tab-2", t0 + 1);
  assert.deepEqual(releaseCheckoutMark(takenOver, liveA, "tab-1", t0 + 2), takenOver);
  assert.deepEqual(releaseCheckoutMark(three, null, "tab-1", t0), three);
  assert.deepEqual(releaseCheckoutMark(three, liveA, "", t0), three);
  // The page goes (pagehide): every mark it set goes, the other tabs' stay.
  assert.deepEqual(releaseTabCheckoutMarks(three, "tab-1", t0 + 1).map((m) => m.tab), ["tab-3"]);
  assert.deepEqual(releaseTabCheckoutMarks(three, "", t0), three);
  assert.deepEqual(releaseTabCheckoutMarks("[null]", "tab-1", t0), []);
  // A mark claiming more than one lease ahead was not written by these pages.
  assert.deepEqual(parseCheckoutMarks(JSON.stringify([{ key: keyA, tab: "x", until: t0 + 2 * MIN + 1 }]), t0), []);
  assert.deepEqual(parseCheckoutMarks(JSON.stringify([{ key: keyA, tab: "x", until: t0 + 2 * MIN }]), t0).length, 1);
}
// The cloud refused the checkout — the mark is cleared: 4xx other than 401 / 408 / 429.
for (const status of [400, 403, 404, 409, 422]) {
  assert.equal(checkoutAnswerRefuses(status), true, `HTTP ${status}: refused`);
}
for (const status of [200, 201, 0, 401, 408, 429, 500, 502, 503, NaN, undefined]) {
  assert.equal(checkoutAnswerRefuses(status), false, `HTTP ${status}: not a refusal`);
}

// --- A payment Paddle took is kept until the cloud confirms it (F2, F5) ---
{
  assert.equal(pendingConfirmStorageKey("khaynjo"), "kumkaj.cloud.confirm.khaynjo.v1");
  assert.notEqual(pendingConfirmStorageKey("khaynjo"), checkoutMarkStorageKey("khaynjo"));
  const paidA = lineOfPayload({ plan_id: "live_cloud", provider: "paddle", quota_gb: 20, speed_mbps: 3, books_id: shopA });
  const p1 = { transactionId: "txn_01aaa", uid: "uid-buyer", line: paidA };
  let kept = addPendingConfirm([], p1);
  assert.deepEqual(kept, [p1]);
  assert.deepEqual(parsePendingConfirms(serializePendingConfirms(kept)), [p1], "kept as text, read back");
  // Only the account that paid sends it; another account, or nobody, sends nothing.
  assert.deepEqual(pendingConfirmsFor(kept, "uid-buyer"), [p1]);
  assert.deepEqual(pendingConfirmsFor(kept, "uid-other"), [], "another account signed in: nothing is confirmed");
  for (const nobody of ["", undefined, null]) assert.deepEqual(pendingConfirmsFor(kept, nobody), []);
  // A second payment is kept beside the first; one transaction is kept once.
  const p2 = { transactionId: "txn_02bbb", uid: "uid-buyer", line: { offer: "support_only", booksId: "" } };
  kept = addPendingConfirm(addPendingConfirm(kept, p2), { ...p1 });
  assert.deepEqual(kept.map((p) => p.transactionId), ["txn_02bbb", "txn_01aaa"]);
  assert.deepEqual(pendingConfirmsFor([...kept, { ...p2, transactionId: "txn_05", uid: "uid-other" }], "uid-buyer"), kept);
  // The cloud confirmed it (2xx): no longer kept; the other stays.
  assert.deepEqual(withoutPendingConfirm(kept, "txn_01aaa"), [p2]);
  assert.deepEqual(withoutPendingConfirm(kept, "txn_nope"), kept);
  assert.deepEqual(withoutPendingConfirm("[null]", "txn_01aaa"), []);
  // The money was taken: a payment whose line is not known is still kept.
  assert.deepEqual(addPendingConfirm([], { transactionId: "txn_03", uid: "u", line: null }), [
    { transactionId: "txn_03", uid: "u", line: null },
  ]);
  // No transaction id, or no account: nothing could be sent, nothing is kept.
  assert.deepEqual(addPendingConfirm([], { transactionId: "", uid: "u", line: paidA }), []);
  assert.deepEqual(addPendingConfirm([], { transactionId: "txn_04", uid: "", line: paidA }), []);
  assert.deepEqual(addPendingConfirm([p1], null), [p1]);
  // Whatever the store holds is checked when read.
  for (const raw of [
    null,
    "",
    "nope",
    "{}",
    "[null]",
    JSON.stringify([7, "txn", [p1]]),
    JSON.stringify([{ ...p1, transactionId: "txn bad" }]),
    JSON.stringify([{ ...p1, transactionId: 12 }]),
    JSON.stringify([{ ...p1, transactionId: "x".repeat(201) }]),
    JSON.stringify([{ ...p1, uid: 5 }]),
    JSON.stringify([{ ...p1, uid: "u\n1" }]),
  ]) {
    assert.deepEqual(parsePendingConfirms(raw), [], `not a pending confirm: ${raw}`);
  }
  assert.deepEqual(
    parsePendingConfirms(JSON.stringify([{ ...p1, line: { offer: "live_cloud", booksId: "nope" } }])),
    [{ ...p1, line: null }],
    "a line that is not one is dropped, the payment kept"
  );
  assert.deepEqual(parsePendingConfirms(JSON.stringify([{ ...p1, extra: "<b>" }])), [p1]);
  // N4: sent once per page load per payment, not per account — a payer who
  // signs back in on the same page sends the payment kept meanwhile.
  assert.deepEqual(pendingConfirmsToSend(kept, "uid-buyer", new Set()), kept);
  assert.deepEqual(pendingConfirmsToSend(kept, "uid-buyer", new Set(["txn_01aaa"])), [p2], "sent on this load already");
  assert.deepEqual(pendingConfirmsToSend(kept, "uid-buyer", ["txn_02bbb", "txn_01aaa"]), []);
  assert.deepEqual(pendingConfirmsToSend(kept, "uid-other", new Set()), [], "only the account that paid");
  assert.deepEqual(pendingConfirmsToSend(kept, "uid-buyer", undefined), kept);
  // N6: a kept confirm is done with once the cloud confirmed it, or refused it
  // for good (README § Error codes); anything else is sent again next load.
  for (const [status, code] of [[200, ""], [201, "x"], [404, "checkout_not_found"], [403, "transaction_other_account"], [400, "invalid_transaction_id"]]) {
    assert.equal(pendingConfirmSettled(status, code), true, `${status} ${code}: done with`);
  }
  for (const [status, code] of [
    [400, "payment_not_completed"],
    [400, ""],
    [404, "not_found"],
    [401, "checkout_not_found"],
    [500, "checkout_not_found"],
    [502, "gateway"],
    [0, undefined],
    [NaN, "invalid_transaction_id"],
  ]) {
    assert.equal(pendingConfirmSettled(status, code), false, `${status} ${code}: kept, sent again`);
  }
  // The transaction Paddle's "completed" paid: its transaction_id, else the
  // overlay's transaction, and its checkout id (che_…) only when nothing else is known.
  assert.equal(paidTransactionId({ transaction_id: "txn_01a", id: "che_01" }, "txn_02"), "txn_01a");
  assert.equal(paidTransactionId({ id: "che_01" }, "txn_02"), "txn_02");
  assert.equal(paidTransactionId({ transaction_id: "  ", id: "che_01" }, " txn_02 "), "txn_02");
  assert.equal(paidTransactionId({ id: "che_01" }, ""), "che_01");
  assert.equal(paidTransactionId(null, undefined), "");
  assert.equal(paidTransactionId({ transaction_id: 7 }, null), "");
  // Whatever printable id the gateway gives is kept (and confirmed): never skipped for its spelling.
  for (const txn of ["txn_01hv8wptq8987qeep44fyrkf8d", "che_01H.ABC:9", "x".repeat(200)]) {
    assert.deepEqual(addPendingConfirm([], { transactionId: txn, uid: "u", line: null }).map((p) => p.transactionId), [txn]);
  }
}

// --- The first signed-in render and the address's checkout (F1, F4, F8) ---
{
  const t0 = 1_700_000_000_000;
  const askedA = checkoutRequestFromSearch(`?checkout=live_cloud&gb=20&mbps=3&books=${shopA}`);
  const step = (over = {}) =>
    autoCheckoutStep({ request: askedA, accountRead: true, lines: [liveA, liveB], marks: [], tab: "tab-1", now: t0, ...over });
  assert.deepEqual(step(), { action: "start", line: liveA });
  assert.deepEqual(step({ request: null }), { action: "none" }, "no checkout asked");
  // F1: the cart no longer holds exactly that line — start nothing, take the request out.
  assert.deepEqual(step({ lines: [liveB] }), { action: "drop" }, "paid or removed meanwhile");
  assert.deepEqual(step({ lines: [{ ...liveA, quotaGb: 100 }] }), { action: "drop" }, "changed meanwhile");
  assert.deepEqual(step({ lines: "[null]" }), { action: "drop" });
  assert.deepEqual(
    step({ request: { offer: "support_only", booksId: shopC.replace(/-/g, "") }, lines: [supportAny, supportC] }),
    { action: "drop" },
    "a shop id spelled without hyphens starts nothing (F6)"
  );
  // F4: another tab is paying that line — start nothing.
  const otherTab = markCheckoutLine([], liveA, "tab-2", t0 - 60_000);
  assert.deepEqual(step({ marks: otherTab }), { action: "elsewhere" });
  assert.deepEqual(step({ marks: otherTab, request: checkoutRequestFromSearch(`?checkout=live_cloud&gb=10&mbps=2.5&books=${shopB}`) }), {
    action: "start",
    line: liveB,
  });
  assert.deepEqual(
    step({ marks: markCheckoutLine([], liveA, "tab-1", t0 - 60_000) }),
    { action: "start", line: liveA },
    "this tab's own mark: its reload asks again"
  );
  assert.deepEqual(step({ marks: otherTab, now: t0 + 9 * 60_000 }), { action: "start", line: liveA }, "ten minutes on");
  // F8: the account could not be read — "Checkout failed", start nothing.
  assert.deepEqual(step({ accountRead: false }), { action: "failed" });
  // Not read yet (the first look, before /v1/me): judged on the cart and the other tabs.
  assert.deepEqual(step({ accountRead: undefined }), { action: "start", line: liveA }, "not read yet is not failed");
  assert.deepEqual(step({ accountRead: undefined, lines: [] }), { action: "drop" });
  assert.deepEqual(step({ accountRead: undefined, marks: otherTab }), { action: "elsewhere" });
  assert.deepEqual(step({ accountRead: false, lines: [] }), { action: "drop" }, "a stale request is still only dropped");
  assert.deepEqual(step({ accountRead: false, marks: otherTab }), { action: "elsewhere" });
  assert.deepEqual(autoCheckoutStep(), { action: "none" });
}

// --- After sign-in, back to a page of this site only (F3) -----------------
{
  const site = "https://khaynjo.com";
  // A path of this site comes back as the browser will read it.
  assert.equal(returnPathAfterSignIn("/shop", site), "/shop");
  assert.equal(returnPathAfterSignIn("/shop?lang=hi#cart", site), "/shop?lang=hi#cart");
  assert.equal(returnPathAfterSignIn("  /privacy  ", site), "/privacy");
  assert.equal(returnPathAfterSignIn("/", site), "/");
  assert.equal(returnPathAfterSignIn("/a/../shop", site), "/shop");
  assert.equal(returnPathAfterSignIn("/%2F%2Fevil.example", site), "/%2F%2Fevil.example", "an escaped slash stays a path here");
  assert.equal(returnPathAfterSignIn("/accounts", site), "/accounts");
  assert.equal(returnPathAfterSignIn("/shop", "http://127.0.0.1:8080"), "/shop", "the local preview is its own site");
  // Another site, however it is spelled: refused.
  for (const raw of [
    "/\\evil.example/pay", // the URL parser reads "\" as "/"
    "/\\/evil.example",
    "/\t/evil.example", // and drops tab and newline anywhere
    "/\n/evil.example",
    "/\r/evil.example",
    "/.//evil.example", // resolves to "//evil.example" — another site once used as a path
    "/..//evil.example",
    "/x/..//evil.example",
    "//evil.example",
    "https://evil.example/",
    "javascript:alert(1)",
    "evil.example",
    "shop",
    "",
    "   ",
    "/shop\u0000",
    "/shop\u007f",
    "/shop\u0085",
  ]) {
    assert.equal(returnPathAfterSignIn(raw, site), null, `refused: ${JSON.stringify(raw)}`);
  }
  for (const value of [null, undefined, 7, {}, ["/shop"]]) {
    assert.equal(returnPathAfterSignIn(value, site), null);
  }
  // The account page itself is not a page to go back to.
  for (const raw of ["/account", "/account?x=1", "/account#auth=AB", "/account/", "/./account", "/x/../account?checkout=live_cloud"]) {
    assert.equal(returnPathAfterSignIn(raw, site), null, `${raw}: this page itself`);
  }
  // Without an origin to compare with, nothing is taken.
  for (const origin of ["", null, "not a url", "data:text/html,x"]) {
    assert.equal(returnPathAfterSignIn("/shop", origin), null, `origin ${origin}`);
  }
}

// --- Only the hyphenated id is a shop id, on both pages and when sent (F6) -
{
  // The cloud also reads these spellings as a shop; the pages must not take
  // them for "no shop" (the unscoped support line) nor send them.
  const spellings = [
    shopA.replace(/-/g, ""),
    `{${shopA}}`,
    `urn:uuid:${shopA}`,
    shopC.replace(/-/g, "").toUpperCase(),
  ];
  for (const other of spellings) {
    assert.equal(validBooksId(other), "", `${other} is not a shop id`);
    assert.equal(booksIdFromSearch(`?books=${encodeURIComponent(other)}`), "", `/shop?books=${other} is ignored`);
    assert.equal(cartLineKey({ offer: "support_only", booksId: other }), "", `${other} names no cart line`);
    assert.notEqual(
      cartLineKey({ offer: "support_only", booksId: other }),
      cartLineKey(supportAny),
      "a spelling that is not a shop id is not the unscoped support line"
    );
    assert.deepEqual(
      removeCartLine([supportAny, supportC], { offer: "support_only", booksId: other }),
      [supportAny, supportC],
      "paying such an id removes no line"
    );
    assert.equal(findCartLine([supportAny, supportC, liveA], { offer: "support_only", booksId: other }), null);
    assert.equal(findCartLine([liveA], { offer: "live_cloud", booksId: other }), null);
    assert.equal(checkoutPayload({ offer: "support_only", booksId: other }, "paddle"), null, `${other} is never sent`);
    assert.equal(
      checkoutPayload({ offer: "live_cloud", booksId: other, quotaGb: 20, speedMbps: 3 }, "mock"),
      null
    );
  }
  // Garbage is the same: no line, nothing sent.
  assert.equal(cartLineKey({ offer: "support_only", booksId: "garbage" }), "");
  assert.equal(checkoutPayload({ offer: "support_only", booksId: "garbage" }, "paddle"), null);
  // The address still asked for a checkout: the page was opened to pay (it
  // stays after sign-in and takes the request out of the address).
  assert.deepEqual(checkoutRequestFromSearch(`?checkout=support_only&books=${spellings[0]}`), {
    offer: "support_only",
    booksId: spellings[0],
  });
}

// --- The request leaves the address once the cloud has answered (W-7) -----
for (const status of [200, 201, 400, 403, 404, 409, 422]) {
  assert.equal(checkoutAnswerSettles(status), true, `HTTP ${status}: started or refused`);
}
for (const status of [0, 401, 408, 429, 500, 502, 503, NaN, undefined]) {
  assert.equal(checkoutAnswerSettles(status), false, `HTTP ${status}: a reload asks again`);
}
assert.equal(
  addressWithout(`https://khaynjo.com/account?checkout=live_cloud&gb=20&mbps=3&books=${shopA}`, CHECKOUT_PARAMS),
  "/account"
);
assert.equal(
  addressWithout("https://khaynjo.com/account?lang=hi&checkout=support_only#auth=AB", CHECKOUT_PARAMS),
  "/account?lang=hi#auth=AB"
);
assert.equal(addressWithout("/account", CHECKOUT_PARAMS), "/account");

// --- /shop?books=<id>, as the app opens it (W-2) --------------------------
assert.equal(booksIdFromSearch(`?books=${shopA}`), shopA);
assert.equal(booksIdFromSearch(`?books=${shopAUpper}`), shopA);
assert.equal(booksIdFromSearch(`?lang=hi&books=%20${shopA}%20`), shopA);
assert.equal(booksIdFromSearch("?books=aaaaaaaa"), "", "not a whole id: ignored");
assert.equal(booksIdFromSearch('?books="><script>'), "");
assert.equal(booksIdFromSearch("?books="), "");
assert.equal(booksIdFromSearch(""), "");
assert.equal(booksIdAtOpen(`?books=${shopB}`, shopA), shopB, "the address wins over the id kept for the tab");
assert.equal(booksIdAtOpen("", shopAUpper), shopA, "a reload keeps the id");
assert.equal(booksIdAtOpen("?books=nope", shopA), shopA, "a bad id in the address is ignored");
assert.equal(booksIdAtOpen("", "<b>"), "", "what the tab kept is checked too");
assert.equal(booksIdAtOpen("", null), "");
assert.equal(booksIdToKeep(` ${shopAUpper} `), shopA, "a typed id is kept, normalised");
assert.equal(booksIdToKeep(""), "", "an emptied field is forgotten");
assert.equal(booksIdToKeep("   "), "");
assert.equal(booksIdToKeep("aaaaaaaa-bbbb"), null, "a half-typed id changes nothing");
assert.equal(addressWithout(`https://khaynjo.com/shop?books=${shopA}`, ["books"]), "/shop");
assert.equal(
  addressWithout(`https://khaynjo.com/shop?lang=hi&books=${shopA}#auth=AB`, ["books"]),
  "/shop?lang=hi#auth=AB"
);

// --- The cloud's reason for a refused checkout, not just "Checkout failed".
assert.equal(checkoutRefusalText("books_not_registered")[0], "acct_err_shop_not_linked");
assert.equal(checkoutRefusalText("books_other_account")[0], "acct_err_shop_other_account");
assert.equal(checkoutRefusalText("invalid_books_id")[0], "acct_err_shop_missing");
assert.equal(checkoutRefusalText("books_id_required")[0], "acct_err_shop_missing");
assert.equal(checkoutRefusalText("unknown_offer")[0], "acct_err_offer_gone");
assert.equal(checkoutRefusalText("price_out_of_range")[0], "acct_err_out_of_range");
assert.equal(checkoutRefusalText("gateway")[0], "acct_err_payment_service");
assert.equal(checkoutRefusalText("unauthorized")[0], "acct_err_signed_out");
assert.equal(checkoutRefusalText("provider_unavailable")[0], "acct_billing_off");
assert.equal(checkoutRefusalText("agent_not_found")[0], "acct_agent_not_found");
assert.equal(checkoutRefusalText(null)[0], "acct_err_cloud_unreachable", "no answer at all");
assert.equal(checkoutRefusalText("something_new")[0], "acct_err_payment_service", "an unknown code: try again later");
assert.equal(checkoutRefusalText("http_503")[0], "acct_err_payment_service", "a failing cloud: try again later");
assert.equal(checkoutRefusalText("internal")[0], "acct_err_payment_service");
assert.equal(checkoutRefusalText("pay_window")[0], "acct_err_pay_window", "Paddle.js did not load");

// --- A payment the gateway took that the cloud has not confirmed.
for (const [status, code] of [[0, ""], [undefined, undefined], [502, "http_502"], [503, ""], [400, "payment_not_completed"], [502, "gateway"], [500, "internal"]]) {
  assert.equal(confirmRetrySoon(status, code), true, `${status} ${code}: try again soon`);
}
for (const [status, code] of [[401, "unauthorized"], [404, "checkout_not_found"], [403, "transaction_other_account"], [400, "invalid_transaction_id"]]) {
  assert.equal(confirmRetrySoon(status, code), false, `${status} ${code}: no use trying again now`);
}
assert.equal(confirmFailureText(401, "unauthorized")[0], "acct_pay_sign_in_again");
assert.equal(confirmFailureText(404, "checkout_not_found")[0], "acct_pay_unmatched");
assert.equal(confirmFailureText(403, "transaction_other_account")[0], "acct_pay_unmatched");
assert.equal(confirmFailureText(0, "")[0], "acct_pay_confirm_later");
assert.equal(confirmFailureText(400, "payment_not_completed")[0], "acct_pay_confirm_later");
assert.ok(confirmFailureText(404, "checkout_not_found")[1].includes("{ref}"), "the person can quote the payment");

// --- One row per shop on the account page: the shop's own plan.
{
  const free = shopRowView({ books_id: shopAUpper, display_name: null, entitlement: null });
  assert.equal(free.id, shopA);
  assert.deepEqual(free.name, { key: "acct_shop_unnamed", english: "Shop {id}", values: { id: shopA.slice(0, 8) } });
  assert.equal(free.plan[0], "plan_free_title", "nothing bought: free");
  const named = shopRowView({ books_id: shopA, display_name: "  Spice Hub ", entitlement: null });
  assert.deepEqual(named.name, { key: null, text: "Spice Hub" });
  const live = { plan_id: "live_cloud", includes_live_cloud: true, quota_gb: 20, speed_mbps: 5, ends_at: "2027-03-01T00:00:00Z" };
  const paid = shopRowView({ books_id: shopA, entitlement: { ...live, state: "live" } });
  assert.equal(paid.plan[0], "acct_plan_until");
  assert.equal(paid.plan[2].date, "2027-03-01");
  assert.equal(paid.plan[2].plan.key, "shop_live_line");
  assert.deepEqual(paid.plan[2].plan.values, { gb: "20" }, "speed is not sold: the line names the quota only");
  assert.equal(shopRowView({ books_id: shopA, entitlement: { ...live, state: "grace" } }).plan[0], "acct_shop_grace");
  assert.equal(shopRowView({ books_id: shopA, entitlement: { ...live, state: "retrieve_only" } }).plan[0], "acct_shop_retrieve_only");
  assert.equal(shopRowView({ books_id: shopA, entitlement: { ...live, state: "ended" } }).plan[0], "acct_shop_ended");
  const open = shopRowView({ books_id: shopA, entitlement: { ...live, state: "live", ends_at: null } });
  assert.equal(open.plan[0], "shop_live_line", "an open-ended term shows the plan alone");
  const supportOnly = shopRowView({ books_id: shopA, entitlement: { ...live, includes_live_cloud: false, state: "live" } });
  assert.equal(supportOnly.plan[0], "plan_free_title", "no live cloud on it: its cloud is free");
}

console.log("catalog.test.mjs OK");

// The shop page's one next step per state (2026-12-22).
{
  const A = "aaaaaaaa-1111-4111-8111-aaaaaaaaaaaa";
  const B = "bbbbbbbb-2222-4222-8222-bbbbbbbbbbbb";
  const C = "cccccccc-3333-4333-8333-cccccccccccc";
  const rows = (...ids) => ids.map((id) => ({ id }));
  const step = (args) => shopPageStep(args);
  assert.equal(step({ auth: "unknown", sent: A }).step, "checking");
  assert.equal(step({ auth: "out", sent: A }).step, "sign_in", "signed out: sign in, even when a shop was sent");
  assert.equal(step({ auth: "in", shops: null }).step, "loading");
  assert.equal(step({ auth: "in", shops: false }).step, "load_failed");
  assert.equal(step({ auth: "in", shops: [] }).step, "no_shop");
  assert.equal(step({ auth: "in", shops: [], sent: A }).step, "no_shop", "a sent shop does not help an account with none");
  assert.deepEqual(step({ auth: "in", shops: rows(A) }), { step: "ready", shopId: A, sentNotYours: false }, "one shop is chosen for them");
  assert.deepEqual(step({ auth: "in", shops: rows(A, B) }), { step: "pick", shopId: "", sentNotYours: false }, "several: they choose");
  assert.equal(step({ auth: "in", shops: rows(A, B), sent: B }).shopId, B, "the sent shop is chosen");
  assert.equal(step({ auth: "in", shops: rows(A, B), sent: B.toUpperCase() }).shopId, B);
  assert.equal(step({ auth: "in", shops: rows(A, B), sent: B, picked: A }).shopId, A, "their own pick wins");
  assert.deepEqual(step({ auth: "in", shops: rows(A), sent: C }), { step: "pick", shopId: "", sentNotYours: true }, "a sent shop of another account: never swap in their only shop silently");
  assert.deepEqual(step({ auth: "in", shops: rows(A), sent: C, picked: A }), { step: "ready", shopId: A, sentNotYours: false });
  assert.equal(step({ auth: "in", shops: rows(A, B), picked: C }).step, "pick", "a pick that is not theirs is ignored");
  assert.equal(step({ auth: "in", shops: rows(A, B), sent: "nope" }).sentNotYours, false, "a malformed sent id is ignored");
  assert.equal(step({}).step, "sign_in");
}
