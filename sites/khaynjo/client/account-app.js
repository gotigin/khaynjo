// Unified register / sign-in / recovery / link for khaynjo.com (Firebase Auth).
// Providers: email, Google, Microsoft, GitHub, phone. Apple postponed.
import { auth } from "./firebase-init.js";
import {
  GoogleAuthProvider,
  GithubAuthProvider,
  OAuthProvider,
  EmailAuthProvider,
  RecaptchaVerifier,
  createUserWithEmailAndPassword,
  signInWithEmailAndPassword,
  sendEmailVerification,
  sendPasswordResetEmail,
  signInWithPopup,
  signInWithPhoneNumber,
  linkWithPopup,
  linkWithCredential,
  linkWithPhoneNumber,
  reauthenticateWithCredential,
  reauthenticateWithPopup,
  updatePassword,
  fetchSignInMethodsForEmail,
  signOut,
  onAuthStateChanged,
  updateProfile,
} from "firebase/auth";
// The checkout's rules (what an address asks for, whether it may start, the
// body sent, the cart, the marks other tabs read, the payments kept until the
// cloud confirms them, where a sign-in goes back to) are pure functions shared
// with the shop page (catalog.test.mjs); this file only calls them.
import {
  CHECKOUT_MARK_MS,
  CHECKOUT_MARK_RENEW_MS,
  CHECKOUT_PARAMS,
  addPendingConfirm,
  addressWithout,
  autoCheckoutStep,
  cartLineKey,
  checkoutAnswerRefuses,
  checkoutAnswerSettles,
  checkoutMarkedBy,
  checkoutOpenElsewhere,
  checkoutPayload,
  checkoutRefusalText,
  checkoutRequestFromSearch,
  clearCheckoutMark,
  confirmFailureText,
  confirmRetrySoon,
  lineOfPayload,
  markCheckoutLine,
  paidTransactionId,
  parseCheckoutMarks,
  parsePendingConfirms,
  parseStoredCart,
  pendingConfirmSettled,
  pendingConfirmsFor,
  pendingConfirmsToSend,
  releaseCheckoutMark,
  releaseTabCheckoutMarks,
  removePaidCartLine,
  returnPathAfterSignIn,
  serializeCart,
  serializeCheckoutMarks,
  serializePendingConfirms,
  shopRowView,
  withoutPendingConfirm,
} from "../../_shared/shop/catalog.js";
import {
  booksFieldKey,
  cartKey,
  checkoutMarksKey,
  pendingConfirmsKey,
  sellableCartLines,
  sellableCheckoutRequest,
} from "./shop-catalog.js";
// Local page → this machine's khaynjo-cloud API; the real domain → production.
import { CLOUD_API_BASE } from "./site-env.js";
// Deleting the account (/account/delete) and getting a deleted one back.
import { initDeletion, onDeletePage, paintDeletion } from "./account-delete.js";
// Onsite help from an agent: asking, the quote, paying Gotigin, complaints.
import { initOnsite, paintOnsite } from "./onsite-jobs.js";
import { readSalesAgentStates, salesAgentBlock } from "./sales-agent.js";

const $ = (id) => document.getElementById(id);

/** Site copy in the picked language (static/js/site-i18n.js). Keys live in
 * src/locale.rs EN (the locale tests compare every call here with EN);
 * English until the pack is here, and `site:i18n` repaints what was written. */
const T = (key, english) => (window.siteT ? window.siteT(key, english) : english);

/** A message as `[key, English, values]`: translated, then each `{hole}`
 * filled. A value may itself be a message (`{key, english, values}`). */
function M(key, english, values = {}) {
  let text = T(key, english);
  for (const [hole, value] of Object.entries(values)) {
    const filled =
      value && typeof value === "object" ? M(value.key, value.english, value.values || {}) : String(value);
    text = text.split(`{${hole}}`).join(filled);
  }
  return text;
}

/** A refusal from the cloud, carrying its stable `code` (api.rs). */
class CloudRefusal extends Error {
  constructor(body, status, what) {
    super((body && body.error) || `${what} HTTP ${status}`);
    this.cloudCode = (body && typeof body.code === "string" && body.code) || `http_${status}`;
  }
}

/** What the person reads for a checkout that did not start. The raw error
 * stays in the console for developers. `fetch` rejects with a TypeError
 * when no answer came (offline, DNS, CORS): that is "can't reach". */
function checkoutFailedText(err) {
  const code = err instanceof CloudRefusal ? err.cloudCode : err instanceof TypeError ? null : "unknown";
  const [key, english] = checkoutRefusalText(code);
  return T(key, english);
}

const els = {
  gate: $("auth-gate"),
  session: $("auth-session"),
  status: $("auth-status"),
  error: $("auth-error"),
  ok: $("auth-ok"),
  email: $("auth-email"),
  password: $("auth-password"),
  displayName: $("auth-display-name"),
  phone: $("auth-phone"),
  smsCode: $("auth-sms-code"),
  phoneStep: $("auth-phone-step"),
  smsStep: $("auth-sms-step"),
  forgotPanel: $("forgot-panel"),
  forgotEmail: $("auth-forgot-email"),
  userEmail: $("session-email"),
  userVerified: $("session-verified"),
  userProviders: $("session-providers"),
  cloudUser: $("session-cloud-user"),
  cardShops: $("card-shops"),
  shopsEmpty: $("shops-empty"),
  shopList: $("shop-list"),
  cardCloudPlans: $("card-cloud-plans"),
  planList: $("plan-list"),
  billingHint: $("billing-hint"),
  billingStatus: $("billing-status"),
  cardAgent: $("card-agent"),
  agentId: $("acct-agent-id"),
  agentLookupStatus: $("agent-lookup-status"),
  agentRoleWrap: $("agent-role-wrap"),
  agentRoleChips: $("agent-role-chips"),
  btnAgentLookup: $("btn-agent-lookup"),
  btnAgentContinue: $("btn-agent-continue"),
  btnAgentSkip: $("btn-agent-skip"),
  passwordHint: $("password-hint"),
  passwordCurrentWrap: $("password-current-wrap"),
  passwordEmailWrap: $("password-email-wrap"),
  currentPassword: $("auth-current-password"),
  setEmail: $("auth-set-email"),
  newPassword: $("auth-new-password"),
  newPassword2: $("auth-new-password2"),
  btnPasswordSave: $("btn-password-save"),
  btnLinkGoogle: $("btn-link-google"),
  btnLinkMicrosoft: $("btn-link-microsoft"),
  btnLinkGithub: $("btn-link-github"),
  linkPhoneWrap: $("link-phone-wrap"),
  linkPhone: $("auth-link-phone"),
  formLinkSms: $("form-link-sms"),
  linkSmsCode: $("auth-link-sms-code"),
  btnResendVerify: $("btn-resend-verify"),
};

let confirmationResult = null;
let linkConfirmationResult = null;
let recaptcha = null;
let linkRecaptcha = null;

const authNavTimers = new Set();
let authStateReady = false;
let authBootTimer = null;

function trackAuthTimer(id) {
  authNavTimers.add(id);
  return id;
}

function clearAuthNavTimers() {
  for (const id of authNavTimers) {
    clearTimeout(id);
    clearInterval(id);
  }
  authNavTimers.clear();
  authBootTimer = null;
}

function clearAuthBootTimer() {
  if (authBootTimer != null) {
    clearTimeout(authBootTimer);
    authNavTimers.delete(authBootTimer);
    authBootTimer = null;
  }
}

function onAuthObserverReady() {
  if (authStateReady) return;
  authStateReady = true;
  clearAuthBootTimer();
}

/** Last-resort catch for async handlers wired without await (clicks, void navigations). */
function voidAsync(promise) {
  Promise.resolve(promise).catch((err) => {
    console.warn("account auth:", err?.message || err);
    showError(friendlyError(err));
    setBusy(false);
  });
}

function installAuthStateObserver({ redirectIfNext = false } = {}) {
  authBootTimer = trackAuthTimer(
    setTimeout(() => {
      if (authStateReady) return;
      authStateReady = true;
      clearAuthBootTimer();
      showError(
        T(
          "acct_auth_timeout",
          "Could not reach sign-in services. Check your connection and refresh."
        )
      );
      setBusy(false);
      renderSession(auth.currentUser);
    }, 12000)
  );

  onAuthStateChanged(
    auth,
    (user) => {
      onAuthObserverReady();
      if (redirectIfNext && user) {
        const params = new URL(window.location.href).searchParams;
        if (params.has("next") && goAfterAuth()) return;
      }
      renderSession(user);
    },
    (err) => {
      onAuthObserverReady();
      showError(friendlyError(err));
      setBusy(false);
      renderSession(null);
    }
  );

  window.addEventListener("pagehide", () => {
    clearAuthNavTimers();
    setBusy(false);
  });
}

const NEXT_KEY = "khaynjo.auth.next";

/** The checkout the address asks for (`/account?checkout=…`, as the shop
 * opens it), or null. */
function pendingCheckout() {
  try {
    // Only an offer this site sells: an old `?checkout=support_only` link
    // never starts a checkout for a product that is not for sale.
    return sellableCheckoutRequest(checkoutRequestFromSearch(window.location.search));
  } catch {
    return null;
  }
}

/** The checkout this page was opened for, read once. A visitor who came to
 * pay stays here after signing in — the payment starts on this page. The
 * address is looked at once per page load, at the first signed-in render
 * (`syncCloudAccount`), however often the session is painted afterwards. */
const openedForCheckout = pendingCheckout();
let autoCheckoutTried = false;
/** The checkout in the open Paddle overlay: its line (offer, shop, and the
 * quota and speed sent) and the account that started it — the one paying. */
let checkoutLine = null;
let checkoutPayer = "";
/** Pending auto-checkout waiting on the optional agent attribution card. */
let agentGate = null;
/** Last successful agent lookup for the gate (roles + display). */
let agentLookup = null;
let agentSelectedRole = "";

/** A path of this site only, as the browser will read it — never an open
 * redirect (`returnPathAfterSignIn`: `/\evil…`, a tab or newline, another
 * origin and the account page itself are refused). Checked before the value
 * is kept and before it is used. */
function safeNext(raw) {
  return returnPathAfterSignIn(raw, window.location.origin);
}

/** This tab, as the checkout marks name it. Kept for the tab
 * (sessionStorage): a reload is the same tab and may ask again; another tab
 * is another tab. */
const TAB_KEY = "kumkaj.cloud.tab";
const TAB_ID = (() => {
  const fresh = () =>
    typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
      ? crypto.randomUUID()
      : `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 12)}`;
  try {
    const kept = sessionStorage.getItem(TAB_KEY);
    if (kept && kept.length <= 100) return kept;
    const id = fresh();
    sessionStorage.setItem(TAB_KEY, id);
    return id;
  } catch {
    return fresh();
  }
})();

function captureReturnTo() {
  if (openedForCheckout) {
    // Opened to pay: there is no page to go back to after sign-in, and one
    // remembered from an earlier visit in this tab must not be used either.
    try {
      sessionStorage.removeItem(NEXT_KEY);
    } catch (_) {}
    return null;
  }
  const u = new URL(window.location.href);
  let next = safeNext(u.searchParams.get("next"));
  if (!next) {
    try {
      next = safeNext(sessionStorage.getItem(NEXT_KEY));
    } catch (_) {}
  }
  if (!next && document.referrer) {
    try {
      const ref = new URL(document.referrer);
      if (ref.origin === window.location.origin) {
        next = safeNext(ref.pathname + ref.search + ref.hash);
      }
    } catch (_) {}
  }
  if (next) {
    try {
      sessionStorage.setItem(NEXT_KEY, next);
    } catch (_) {}
  }
  return next;
}

function consumeReturnTo() {
  let next = null;
  try {
    next = safeNext(sessionStorage.getItem(NEXT_KEY));
    sessionStorage.removeItem(NEXT_KEY);
  } catch (_) {}
  if (!next) {
    next = safeNext(new URL(window.location.href).searchParams.get("next"));
  }
  return next;
}

function markHomeWarm() {
  try {
    sessionStorage.setItem("khaynjo.boot.warm", "1");
  } catch (_) {}
}

/** Prefer history.back() to home so bfcache restores the page — no boot replay. */
function goAfterAuth() {
  // Came to pay: stay, the checkout starts here (autoCheckout).
  if (openedForCheckout) return false;
  const next = consumeReturnTo();
  if (!next) return false;
  markHomeWarm();
  try {
    if (document.referrer) {
      const ref = new URL(document.referrer);
      if (ref.origin === window.location.origin) {
        const refPath = ref.pathname || "/";
        const nextPath = next.split("#")[0].split("?")[0] || "/";
        const refIsHome = refPath === "/" || refPath === "";
        const nextIsHome = nextPath === "/" || nextPath === "";
        if (nextIsHome && refIsHome) {
          history.back();
          return true;
        }
        if (ref.pathname + ref.search === next.split("#")[0]) {
          history.back();
          return true;
        }
      }
    }
  } catch (_) {}
  window.location.assign(next);
  return true;
}

/** ← Khaynjo: back to bfcache home when we came from there. */
function wireSoftHomeLinks() {
  document.querySelectorAll('a[href="/"], a[href="https://khaynjo.com/"]').forEach((a) => {
    a.addEventListener("click", (e) => {
      markHomeWarm();
      try {
        if (!document.referrer) return;
        const ref = new URL(document.referrer);
        if (ref.origin !== window.location.origin) return;
        if (ref.pathname !== "/" && ref.pathname !== "") return;
        e.preventDefault();
        history.back();
      } catch (_) {}
    });
  });
}

function showError(msg) {
  els.error.textContent = msg || "";
  els.error.hidden = !msg;
  if (msg) showOk("");
}

function showOk(msg) {
  els.ok.textContent = msg || "";
  els.ok.hidden = !msg;
}

function setBusy(busy) {
  document.querySelectorAll(".account-main button, .account-main input").forEach((el) => {
    el.disabled = !!busy;
  });
}

/** Firebase could not reach its servers, or the browser is offline: the
 * visitor's connection, not their input. A script the SDK loads itself
 * (reCAPTCHA, Google's API loader) that fails to load comes back as
 * auth/internal-error carrying the script's error event as customData. */
function isNetworkError(err) {
  const code = err?.code || "";
  if (code === "auth/network-request-failed" || code === "auth/timeout") return true;
  if (typeof navigator !== "undefined" && navigator.onLine === false) return true;
  return code === "auth/internal-error" && typeof Event !== "undefined" && err?.customData instanceof Event;
}

function friendlyError(err) {
  const code = err?.code || "";
  const map = {
    "auth/invalid-email": T("acct_err_invalid_email", "Enter a valid email address."),
    "auth/weak-password": T("acct_err_weak_password", "Use a password with at least 6 characters."),
    "auth/wrong-password": T("acct_err_wrong_password", "Wrong password."),
    "auth/invalid-credential": T("acct_err_invalid_credential", "Email or password is wrong."),
    "auth/popup-closed-by-user": T("acct_err_popup_closed", "Sign-in window was closed."),
    "auth/cancelled-popup-request": T("acct_err_popup_cancelled", "Sign-in was cancelled."),
    "auth/unauthorized-domain": T("acct_err_unauthorized_domain", "This domain is not authorized for Firebase Auth."),
    "auth/operation-not-allowed": T("acct_err_method_disabled", "That sign-in method is not enabled yet."),
    "auth/too-many-requests": T("acct_err_too_many", "Too many attempts. Try again later."),
    "auth/invalid-phone-number": T("acct_err_phone_format", "Use a full phone number with country code (e.g. +91…)."),
    "auth/invalid-verification-code": T("acct_err_sms_code", "That SMS code is wrong or expired."),
    "auth/user-not-found": T("acct_err_no_account", "No account with that email. Continue to create one, or use another method."),
    "auth/requires-recent-login": T("acct_err_recent_login", "For security, sign in again, then retry this change."),
    "auth/credential-already-in-use": T("acct_err_credential_in_use", "That sign-in method is already used by another account."),
    "auth/email-already-in-use": T("acct_err_email_in_use", "That email is already used by another account."),
    "auth/provider-already-linked": T("acct_err_already_linked", "That method is already linked to this account."),
    "auth/account-exists-with-different-credential":
      T("acct_err_exists_other_method", "An account already exists with this email using a different sign-in method. Sign in with that method first, then link this one from your account page."),
    // Other codes Firebase uses for the same visitor mistakes.
    "auth/missing-password": T("acct_err_weak_password", "Use a password with at least 6 characters."),
    "auth/missing-phone-number": T("acct_err_phone_format", "Use a full phone number with country code (e.g. +91…)."),
    "auth/missing-verification-code": T("acct_err_sms_code", "That SMS code is wrong or expired."),
    "auth/code-expired": T("acct_err_sms_code", "That SMS code is wrong or expired."),
    "auth/quota-exceeded": T("acct_err_too_many", "Too many attempts. Try again later."),
    // The page's own failures (no Firebase code of their own).
    "app/enter-current-pw": T("acct_enter_current_pw", "Enter your current password."),
    "app/relogin-retry": T("acct_relogin_retry", "Sign out and sign in again, then retry."),
  };
  if (map[code]) return map[code];
  // Anything else: the SDK's own text ("Firebase: Error (auth/…).") is
  // English developer detail. The console keeps it for support; the
  // visitor reads a sentence in their language.
  console.warn("account auth error:", code || "(no code)", err?.message || err);
  return isNetworkError(err)
    ? T("acct_auth_timeout", "Could not reach sign-in services. Check your connection and refresh.")
    : T("acct_err_generic", "Something went wrong.");
}

function providerIds(user) {
  return (user?.providerData || []).map((p) => p.providerId);
}

function hasPassword(user) {
  return providerIds(user).includes("password");
}

function providerLabel(id) {
  const map = {
    password: T("acct_method_password", "Email & password"),
    "google.com": "Google",
    "github.com": "GitHub",
    "microsoft.com": "Microsoft",
    phone: T("acct_phone", "Phone"),
  };
  return map[id] || id;
}

function googleProvider() {
  return new GoogleAuthProvider();
}
function githubProvider() {
  return new GithubAuthProvider();
}
function microsoftProvider() {
  const p = new OAuthProvider("microsoft.com");
  p.setCustomParameters({ prompt: "select_account" });
  return p;
}

function paintLinkButtons(user) {
  const ids = providerIds(user);
  const set = (btn, id) => {
    if (!btn) return;
    const linked = ids.includes(id);
    btn.hidden = linked;
    btn.disabled = linked;
  };
  set(els.btnLinkGoogle, "google.com");
  set(els.btnLinkMicrosoft, "microsoft.com");
  set(els.btnLinkGithub, "github.com");
  if (els.linkPhoneWrap) {
    els.linkPhoneWrap.hidden = ids.includes("phone");
  }
}

/** Hint and button words of the password card. */
function paintPasswordText(user) {
  const withPw = hasPassword(user);
  if (els.passwordHint) {
    els.passwordHint.textContent = withPw
      ? T("acct_pw_hint_change", "Change your password. You’ll confirm with the current one.")
      : T("acct_pw_hint_add", "Add a password so you can also sign in with email (useful if a provider is unavailable).");
  }
  if (els.btnPasswordSave) {
    els.btnPasswordSave.textContent = withPw ? T("acct_pw_change", "Change password") : T("acct_pw_add", "Add password");
  }
}

function paintPasswordCard(user) {
  const withPw = hasPassword(user);
  paintPasswordText(user);
  if (els.passwordCurrentWrap) els.passwordCurrentWrap.hidden = !withPw;
  if (els.passwordEmailWrap) els.passwordEmailWrap.hidden = withPw;
  if (els.setEmail && user?.email) els.setEmail.value = user.email;
  if (els.currentPassword) els.currentPassword.value = "";
  if (els.newPassword) els.newPassword.value = "";
  if (els.newPassword2) els.newPassword2.value = "";
}

function paintCloudPlaceholders() {
  if (els.cloudUser) els.cloudUser.textContent = "—";
  if (els.cardShops) els.cardShops.hidden = true;
  if (els.cardCloudPlans) els.cardCloudPlans.hidden = true;
  if (els.planList) els.planList.innerHTML = "";
  if (els.billingStatus) els.billingStatus.textContent = "";
}


/** Take the checkout request out of the address: the cloud has started the
 * checkout or refused it, so a reload must not ask again. */
function clearCheckoutAddress() {
  try {
    window.history.replaceState(
      window.history.state,
      "",
      addressWithout(window.location.href, CHECKOUT_PARAMS)
    );
  } catch { /* ignore */ }
}

/** The shop's cart as this page reads it (`parseStoredCart`); null when the
 * store refused the read. */
function readCart() {
  try {
    return sellableCartLines(parseStoredCart(localStorage.getItem(cartKey())));
  } catch {
    return null;
  }
}

/** The shop's cart lives in this browser: once a line is paid it leaves the
 * cart, so the shop's next Checkout pays the next line, not this one again —
 * and only as it was paid (`removePaidCartLine`): a line another tab changed
 * meanwhile stays, to be paid as it now is. */
function forgetPaidCartLine(line) {
  if (!line) return;
  try {
    const key = cartKey();
    const lines = parseStoredCart(localStorage.getItem(key));
    const left = removePaidCartLine(lines, line);
    if (left.length !== lines.length) localStorage.setItem(key, serializeCart(left));
  } catch (err) {
    console.warn("cart:", err?.name || err);
  }
}

/** The lines some tab is checking out (`parseCheckoutMarks`). */
function readCheckoutMarks() {
  try {
    return parseCheckoutMarks(localStorage.getItem(checkoutMarksKey()), Date.now());
  } catch {
    return [];
  }
}

function writeCheckoutMarks(marks) {
  try {
    localStorage.setItem(checkoutMarksKey(), serializeCheckoutMarks(marks));
  } catch (err) {
    console.warn("checkout mark:", err?.name || err);
  }
}

/** The lines this page is checking out (`cartLineKey` → the line and when
 * its checkout started): their marks are renewed while held. */
const heldMarks = new Map();
let markRenewTimer = null;

function stopRenewingMarks() {
  if (markRenewTimer != null) clearInterval(markRenewTimer);
  markRenewTimer = null;
}

/** Mark again the lines this page holds that `stillHeld(marks, line, now)`
 * and that have not run their ten minutes; the others are no longer held. */
function renewHeldMarks(stillHeld) {
  const now = Date.now();
  let marks = readCheckoutMarks();
  for (const [key, held] of heldMarks) {
    if (!stillHeld(marks, held.line, now) || now >= held.since + CHECKOUT_MARK_MS) {
      heldMarks.delete(key);
      continue;
    }
    marks = markCheckoutLine(marks, held.line, TAB_ID, now, held.since);
  }
  writeCheckoutMarks(marks);
  if (!heldMarks.size) stopRenewingMarks();
  else if (markRenewTimer == null) markRenewTimer = setInterval(renewCheckoutMarks, CHECKOUT_MARK_RENEW_MS);
}

/** A mark that lapsed, or was taken over or cleared by another tab, is no
 * longer held. */
function renewCheckoutMarks() {
  renewHeldMarks((marks, line, now) => checkoutMarkedBy(marks, line, TAB_ID, now));
}

/** This tab checks `line` out: the other tabs do not start it by themselves
 * while this page holds it, for ten minutes at most (`markCheckoutLine`). */
function markCheckoutOpen(line) {
  const key = cartLineKey(line);
  if (!key) return;
  heldMarks.set(key, { line, since: heldMarks.get(key)?.since ?? Date.now() });
  renewHeldMarks((marks, held, now) => cartLineKey(held) === key || checkoutMarkedBy(marks, held, TAB_ID, now));
}

/** This tab gave up the checkout of `line` (`releaseCheckoutMark`): the
 * other tabs may start it at once. */
function giveUpCheckoutMark(line) {
  const key = cartLineKey(line);
  if (!key) return;
  heldMarks.delete(key);
  if (!heldMarks.size) stopRenewingMarks();
  writeCheckoutMarks(releaseCheckoutMark(readCheckoutMarks(), line, TAB_ID, Date.now()));
}

/** `line` was paid, or the cloud refused its checkout. */
function forgetCheckoutMark(line) {
  const key = cartLineKey(line);
  if (!key) return;
  heldMarks.delete(key);
  if (!heldMarks.size) stopRenewingMarks();
  writeCheckoutMarks(clearCheckoutMark(readCheckoutMarks(), line, Date.now()));
}

// The page goes (closed, reloaded, left): its lines are free for the other
// tabs. Kept in the back/forward cache, it marks them again when it comes
// back with its checkout still open — unless another tab took one meanwhile.
window.addEventListener("pagehide", (e) => {
  stopRenewingMarks();
  if (!e.persisted) heldMarks.clear();
  writeCheckoutMarks(releaseTabCheckoutMarks(readCheckoutMarks(), TAB_ID, Date.now()));
});
window.addEventListener("pageshow", (e) => {
  if (!e.persisted || !heldMarks.size) return;
  renewHeldMarks((marks, line, now) => !checkoutOpenElsewhere(marks, line, TAB_ID, now));
});

/** Payments the gateway took that the cloud has not confirmed yet. */
function readPendingConfirms() {
  try {
    return parsePendingConfirms(localStorage.getItem(pendingConfirmsKey()));
  } catch {
    return [];
  }
}

function writePendingConfirms(list) {
  try {
    localStorage.setItem(pendingConfirmsKey(), serializePendingConfirms(list));
  } catch (err) {
    console.warn("pending confirm:", err?.name || err);
  }
}

const SUPPORT_MAIL = window.__KUMKAJ_SUPPORT_MAIL__ || "support@gotigin.com";

/** A plan's name in the picked language (the shop's catalogue titles). */
function planTitleText(planId) {
  const id = String(planId || "");
  const english = { live_cloud: "Live cloud", free: "Free", custom: "Custom" }[id] || id || "plan";
  return id ? T(`plan_${id}_title`, english) : english;
}

/** An answer's end date as the picked language writes dates. */
function dateText(iso) {
  const raw = String(iso || "");
  const when = new Date(raw);
  if (!raw || Number.isNaN(when.getTime())) return raw.slice(0, 10);
  try {
    return when.toLocaleDateString(document.documentElement.lang || undefined, {
      year: "numeric",
      month: "long",
      day: "numeric",
    });
  } catch {
    return raw.slice(0, 10);
  }
}

/** The page's words for a confirm / complete answer ("{plan} · until {date}"). */
function planUntilText(done, fallbackPlan) {
  return M("acct_plan_until", "{plan} · until {date}", {
    plan: planTitleText(done?.plan_id || fallbackPlan),
    date: dateText(done?.ends_at),
  });
}

/** Show what a confirm came to. A payment the cloud could not apply
 * (`superseded`: the shop's plan changed meanwhile, or the amount paid was
 * not the checkout's) changed nothing yet: say so, never "until {date}". */
function showConfirmed(done, transactionId) {
  if (done?.outcome === "superseded") {
    showOk("");
    showError(
      M(
        "acct_pay_superseded",
        "We received your payment, but it could not be applied to this shop automatically. We will write to you within 2 working days to apply or refund it. Reference: {ref}",
        { ref: transactionId || "" }
      )
    );
    return;
  }
  showError("");
  showOk(planUntilText(done));
}

/** A confirm that did not go through: what the person reads (the payment is
 * kept and sent again; the cloud also hears of it from the gateway). */
function confirmFailedText(err, transactionId) {
  const [key, english] = confirmFailureText(err?.status || 0, err?.code || "");
  return M(key, english, { mail: SUPPORT_MAIL, ref: transactionId || "" });
}

const CONFIRM_RETRY_MS = [3000, 6000, 12000, 24000];
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** Send a kept confirm as `user` (the account that paid); once the cloud has
 * answered 2xx, or refused it for good (`pendingConfirmSettled`), it is no
 * longer kept. Throws when it failed: otherwise it stays kept. A confirm
 * that may go through in a moment (no answer, the gateway still finishing,
 * a busy cloud) is sent again a few times first, while the page says the
 * payment was received. */
async function sendPendingConfirm(user, pending) {
  const forget = () =>
    writePendingConfirms(withoutPendingConfirm(readPendingConfirms(), pending.transactionId));
  for (let attempt = 0; ; attempt++) {
    try {
      const done = await confirmPaddlePayment(user, pending.transactionId);
      forget();
      return done;
    } catch (err) {
      if (pendingConfirmSettled(err?.status, err?.code)) {
        forget();
        throw err;
      }
      if (attempt >= CONFIRM_RETRY_MS.length || !confirmRetrySoon(err?.status, err?.code)) throw err;
      console.warn("confirm payment, trying again:", err?.message || err);
      showError("");
      showOk(T("acct_pay_received", "Payment received — refreshing your plan…"));
      await pause(CONFIRM_RETRY_MS[attempt]);
    }
  }
}

/** Kept confirms (transaction ids) this page load has sent: once per load. */
const confirmsSent = new Set();

/** When an account is rendered, send the payments it made that the cloud has
 * not confirmed and this page load has not sent yet (a confirm that failed
 * or was cut off, or one made while another account was signed in: the money
 * was taken and the line has left the cart). True when one was confirmed. */
async function sendKeptConfirms(user) {
  const uid = user?.uid;
  if (!uid) return false;
  let confirmed = false;
  for (const pending of pendingConfirmsToSend(readPendingConfirms(), uid, confirmsSent)) {
    if (confirmsSent.has(pending.transactionId)) continue;
    confirmsSent.add(pending.transactionId);
    try {
      showConfirmed(await sendPendingConfirm(user, pending), pending.transactionId);
      confirmed = true;
    } catch (err) {
      console.warn("confirm payment:", err?.message || err);
      showOk("");
      showError(confirmFailedText(err, pending.transactionId));
    }
  }
  return confirmed;
}

/**
 * The checkout the address asks for, judged now against the cart and the
 * other tabs (`autoCheckoutStep`). A request the cart no longer holds leaves
 * the address and starts nothing; a line this tab will start is marked at
 * once, so a tab that hears of the same sign-in later leaves it alone.
 * `accountRead`: undefined before `/v1/me`, then true or false.
 */
function judgeAutoCheckout(accountRead) {
  const lines = readCart();
  const step = autoCheckoutStep({
    request: openedForCheckout,
    accountRead,
    lines: lines || [],
    cartUnread: lines == null,
    marks: readCheckoutMarks(),
    tab: TAB_ID,
    now: Date.now(),
  });
  if (step.action === "drop") clearCheckoutAddress();
  if (step.action === "start") markCheckoutOpen(step.line);
  return step;
}

const AGENT_ROLE_LABEL = {
  sales: () => T("acct_agent_role_sales", "Sales"),
  support: () => T("acct_agent_role_support", "Support"),
  sales_and_support: () => T("acct_agent_role_sales_and_support", "Sales & Support"),
};

/** Where the agent card sits on the page when no checkout waits on it. */
let agentCardHome = null;

/** A checkout waits on the agent card: it is the next step, so it goes to
 * the top of the signed-in page (below the account card would leave it
 * halfway down, after the shop and offer cards). */
function showAgentGateAtTop() {
  const card = els.cardAgent;
  const page = card?.parentElement;
  if (!card || !page) return;
  if (!agentCardHome) agentCardHome = { page, next: card.nextElementSibling };
  page.insertBefore(card, page.firstElementChild);
  card.hidden = false;
  card.scrollIntoView({ block: "start", behavior: "smooth" });
}

function hideAgentGate() {
  if (els.cardAgent) els.cardAgent.hidden = true;
  if (els.cardAgent && agentCardHome) {
    agentCardHome.page.insertBefore(els.cardAgent, agentCardHome.next);
  }
  agentGate = null;
  agentLookup = null;
  agentSelectedRole = "";
  if (els.agentId) els.agentId.value = "";
  if (els.agentLookupStatus) {
    els.agentLookupStatus.hidden = true;
    els.agentLookupStatus.textContent = "";
  }
  if (els.agentRoleWrap) els.agentRoleWrap.hidden = true;
  if (els.agentRoleChips) els.agentRoleChips.innerHTML = "";
}

function paintAgentRoles(roles) {
  if (!els.agentRoleChips || !els.agentRoleWrap) return;
  els.agentRoleChips.innerHTML = "";
  agentSelectedRole = "";
  if (!roles.length) {
    els.agentRoleWrap.hidden = true;
    return;
  }
  els.agentRoleWrap.hidden = false;
  for (const role of roles) {
    const chip = document.createElement("button");
    chip.type = "button";
    chip.className = "agent-role-chip";
    chip.setAttribute("aria-pressed", "false");
    chip.dataset.role = role;
    chip.textContent = (AGENT_ROLE_LABEL[role] || (() => role))();
    chip.addEventListener("click", () => {
      agentSelectedRole = role;
      for (const c of els.agentRoleChips.querySelectorAll(".agent-role-chip")) {
        c.setAttribute("aria-pressed", c.dataset.role === role ? "true" : "false");
      }
    });
    els.agentRoleChips.appendChild(chip);
  }
  if (roles.length === 1) {
    agentSelectedRole = roles[0];
    els.agentRoleChips
      .querySelector(".agent-role-chip")
      ?.setAttribute("aria-pressed", "true");
  }
}

function setAgentLookupStatus(text, isError) {
  if (!els.agentLookupStatus) return;
  if (!text) {
    els.agentLookupStatus.hidden = true;
    els.agentLookupStatus.textContent = "";
    return;
  }
  els.agentLookupStatus.hidden = false;
  els.agentLookupStatus.textContent = text;
  els.agentLookupStatus.classList.toggle("auth-error", !!isError);
}

async function lookupAgentForGate(user) {
  if (!agentGate || !els.agentId) return;
  const id = els.agentId.value.trim();
  agentLookup = null;
  agentSelectedRole = "";
  paintAgentRoles([]);
  if (!id) {
    setAgentLookupStatus("");
    return;
  }
  setBusy(true);
  try {
    const token = await user.getIdToken();
    const q = new URLSearchParams();
    if (agentGate.line.booksId) q.set("books_id", agentGate.line.booksId);
    const res = await fetch(
      `${CLOUD_API_BASE}/v1/agents/${encodeURIComponent(id)}${q.toString() ? `?${q}` : ""}`,
      { headers: { Authorization: `Bearer ${token}` } }
    );
    const body = await res.json().catch(() => ({}));
    if (!res.ok) {
      // The customer reads it in their language; the cloud's English
      // sentence is for developers (console).
      console.warn("agent lookup:", res.status, body.code || "", body.error || "");
      setAgentLookupStatus(
        res.status === 404 || body.code === "agent_not_found"
          ? T("acct_agent_not_found", "No active agent with that id.")
          : T("acct_err_generic", "Something went wrong."),
        true
      );
      return;
    }
    const roles = Array.isArray(body.allowed_roles) ? body.allowed_roles : [];
    agentLookup = {
      agentId: body.agent_id || id,
      displayName: body.display_name || "",
      roles,
    };
    if (!roles.length) {
      setAgentLookupStatus(
        T(
          "acct_agent_no_roles",
          "This agent has no purchase role available for this shop."
        ),
        true
      );
      paintAgentRoles([]);
      return;
    }
    const name = agentLookup.displayName || agentLookup.agentId;
    setAgentLookupStatus(T("acct_agent_found", "{name}").replace("{name}", name), false);
    paintAgentRoles(roles);
  } catch (err) {
    console.warn("agent lookup:", err?.message || err);
    setAgentLookupStatus(T("acct_agent_not_found", "No active agent with that id."), true);
  } finally {
    setBusy(false);
  }
}

async function finishAgentGate(user, withAgent) {
  if (!agentGate) return;
  const { line, provider, markedLine } = agentGate;
  let agentId;
  let purchaseRole;
  if (withAgent) {
    const typed = (els.agentId?.value || "").trim();
    if (!typed) {
      setAgentLookupStatus(T("acct_agent_not_found", "No active agent with that id."), true);
      return;
    }
    if (!agentLookup || agentLookup.agentId.toLowerCase() !== typed.toLowerCase()) {
      await lookupAgentForGate(user);
      if (!agentLookup || !agentLookup.roles.length) return;
    }
    if (!agentSelectedRole || !agentLookup.roles.includes(agentSelectedRole)) {
      setAgentLookupStatus(
        T("acct_agent_pick_role", "Choose how the agent helped."),
        true
      );
      return;
    }
    agentId = agentLookup.agentId;
    purchaseRole = agentSelectedRole;
  }
  hideAgentGate();
  try {
    await startCheckout(user, line.offer, provider, {
      quotaGb: line.quotaGb,
      speedMbps: line.speedMbps,
      booksId: line.booksId,
      agentId,
      purchaseRole,
      onAnswered: clearCheckoutAddress,
    });
  } catch (err) {
    console.warn("auto checkout:", err?.message || err);
    giveUpCheckoutMark(markedLine || line);
    showError(checkoutFailedText(err));
    setBusy(false);
  }
}

/** Start the checkout the address asks for: judged once more right before
 * (the cart or another tab may have changed while the account was read).
 * Until the cloud has answered the checkout call the request stays in the
 * address, so a reload asks again. Optional agent id + role are collected
 * on the account page before payment starts. */
async function autoCheckout(user, markedLine) {
  const step = judgeAutoCheckout(true);
  if (step.action !== "start") {
    // Not started after all: the line marked at the first look is given back.
    giveUpCheckoutMark(markedLine);
    return;
  }
  const { line } = step;
  // Only a shop of this account can be paid for (the cloud refuses the rest
  // too): no shop yet, or another account's, says what to do instead of
  // opening a checkout that ends in a refusal.
  const lineShop = String(line.booksId || "").trim().toLowerCase();
  if (Array.isArray(accountShops) && !accountShops.some((r) => r.id === lineShop)) {
    giveUpCheckoutMark(line);
    clearCheckoutAddress();
    showError(
      accountShops.length
        ? T(
            "shop_state_sent_not_yours",
            "The shop sent from the app is not linked to this account. Pick one of your shops below, or use the account the app signs in with."
          )
        : T(
            "shop_need_shop_steps",
            "To buy cloud, your shop must first exist in the Khaynjo app. On your shop's device, open the app and press Create new server if you have not set up a shop there yet. Then open Settings → Khaynjo account and sign in with this account. Your shop then shows up here."
          )
    );
    return;
  }
  try {
    const cfgRes = await fetch(`${CLOUD_API_BASE}/v1/billing/config`, {
      headers: { Authorization: `Bearer ${await user.getIdToken()}` },
    });
    if (!cfgRes.ok) throw new CloudRefusal(await cfgRes.json().catch(() => ({})), cfgRes.status, "Billing config");
    const cfg = await cfgRes.json();
    if (!cfg.enabled) {
      giveUpCheckoutMark(line);
      showError(T("acct_billing_off", "Billing is not enabled on the cloud API yet."));
      return;
    }
    const providers = cfg.providers || [];
    const provider =
      (cfg.default_provider && providers.includes(cfg.default_provider) && cfg.default_provider) ||
      providers.find((p) => p !== "mock") ||
      null;
    if (!provider) {
      // Only the local mock is configured: to a customer, billing is off.
      giveUpCheckoutMark(line);
      showError(T("acct_billing_off", "Billing is not enabled on the cloud API yet."));
      return;
    }
    if (!els.cardAgent) {
      await startCheckout(user, line.offer, provider, {
        quotaGb: line.quotaGb,
        speedMbps: line.speedMbps,
        booksId: line.booksId,
        onAnswered: clearCheckoutAddress,
      });
      return;
    }
    hideAgentGate();
    agentGate = { user, line, provider, markedLine: line };
    showAgentGateAtTop();
  } catch (err) {
    // The raw error is for developers (console); the customer reads it in
    // their language.
    console.warn("auto checkout:", err?.message || err);
    giveUpCheckoutMark(line);
    showError(checkoutFailedText(err));
    setBusy(false);
  }
}

function formatInrPaise(paise) {
  if (paise == null) return T("price_quote", "Quote");
  if (paise === 0) return "₹0";
  return T("price_per_year", "₹{amount}/yr ex-tax").replace("{amount}", Math.round(paise / 100).toLocaleString("en-IN"));
}

/** Load a script once. One that failed or did not load within `waitMs` is
 * taken out again, so the next try loads it afresh. */
function loadScriptOnce(src, waitMs = 20000) {
  return new Promise((resolve, reject) => {
    const existing = document.querySelector(`script[src="${src}"]`);
    if (existing && existing.dataset.loaded === "1") {
      resolve();
      return;
    }
    existing?.remove();
    const s = document.createElement("script");
    const timer = setTimeout(() => {
      s.remove();
      reject(new Error(`Timed out loading ${src}`));
    }, waitMs);
    s.src = src;
    s.async = true;
    s.onload = () => {
      clearTimeout(timer);
      s.dataset.loaded = "1";
      resolve();
    };
    s.onerror = () => {
      clearTimeout(timer);
      s.remove();
      reject(new Error(`Failed to load ${src}`));
    };
    document.head.appendChild(s);
  });
}

/** Confirm paid Paddle txn with our API (no inbound webhook required on LAN). */
async function confirmPaddlePayment(user, transactionId) {
  const idToken = await user.getIdToken();
  const res = await fetch(`${CLOUD_API_BASE}/v1/billing/confirm`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${idToken}`,
      "Content-Type": "application/json",
    },
    body: JSON.stringify({ transaction_id: transactionId }),
  });
  const body = await res.json().catch(() => ({}));
  if (!res.ok) {
    const err = new Error(body.error || `Confirm HTTP ${res.status}`);
    err.status = res.status;
    err.code = typeof body.code === "string" ? body.code : "";
    throw err;
  }
  return body;
}

/**
 * Paddle said "completed": the money is taken. The line leaves the cart at
 * once and the payment is kept until the cloud confirms it — a confirm that
 * fails or is cut off is sent again at the next load of this page by the
 * same account. The account signed in now confirms it (never the one
 * captured when the overlay opened), and only when it is the account that
 * paid; with another account or none, it waits for the one that paid.
 */
function onPaddleCompleted(ev) {
  window.__kumkajCheckoutPaid = true;
  showError("");
  showOk(T("acct_pay_received", "Payment received — refreshing your plan…"));
  const paid = {
    transactionId: paidTransactionId(ev?.data, window.__kumkajCheckoutTxn),
    uid: checkoutPayer,
    line: checkoutLine,
  };
  forgetPaidCartLine(paid.line);
  forgetCheckoutMark(paid.line);
  writePendingConfirms(addPendingConfirm(readPendingConfirms(), paid));
  const user = auth.currentUser;
  void (async () => {
    try {
      if (!pendingConfirmsFor([paid], user?.uid).length) {
        // Paid as an account that is no longer the one signed in here.
        showOk("");
        showError(confirmFailedText({ status: 401, code: "unauthorized" }, paid.transactionId));
        return;
      }
      confirmsSent.add(paid.transactionId);
      const done = await sendPendingConfirm(user, paid);
      await syncCloudAccount(user);
      // After the account repaint, which may clear the page's messages.
      showConfirmed(done, paid.transactionId);
    } catch (err) {
      console.warn("confirm payment:", err?.message || err);
      showOk("");
      showError(confirmFailedText(err, paid.transactionId));
      void syncCloudAccount(user);
    } finally {
      setBusy(false);
    }
  })();
}

/** Paddle.js checkout settings: overlay, multi-page (never express), with
 * the "add a tax number" option shown so a business can enter its GSTIN. */
const CHECKOUT_SETTINGS = {
  displayMode: "overlay",
  theme: "light",
  variant: "multi-page",
  showAddTaxId: true,
};

/** Paddle.js overlay — keeps the account page; no full navigation. Paddle is
 * set up once per page: its callback reads who is signed in at the event. */
async function openPaddleOverlay(transactionId, billingCfg, handler = null) {
  // An onsite job's payment hands Paddle's events to its own handler; a
  // cloud year's leaves it unset (the events below).
  window.__kumkajPaddleHandler = handler;
  const token = billingCfg?.paddle_client_token;
  if (!token) throw new CloudRefusal({ error: "Paddle client token missing from billing config", code: "provider_unavailable" }, 0, "Billing config");
  // Blocked or unreachable Paddle.js (an ad blocker, a network filter):
  // "the payment window could not open", not a general failure.
  const payWindow = (why) => new CloudRefusal({ error: why, code: "pay_window" }, 0, "Paddle.js");
  try {
    await loadScriptOnce("https://cdn.paddle.com/paddle/v2/paddle.js");
  } catch (err) {
    throw payWindow(err?.message || "Paddle.js did not load");
  }
  const Paddle = window.Paddle;
  if (!Paddle) throw payWindow("Paddle.js failed to initialize");
  window.__kumkajCheckoutPaid = false;
  window.__kumkajCheckoutFailed = false;
  window.__kumkajCheckoutTxn = transactionId;
  if (!window.__kumkajPaddleReady) {
    if ((billingCfg.paddle_env || billingCfg.mode) === "sandbox") {
      Paddle.Environment.set("sandbox");
    }
    // Paddle Retain knows a returning buyer by Paddle's own customer id
    // (ctm_…, from their last paid checkout); never our id or the email.
    const customer = billingCfg.paddle_customer_id;
    Paddle.Initialize({
      token,
      // A checkout opened by transactionId takes its settings from here.
      // showAddTaxId keeps "add a tax number" (an Indian buyer's GSTIN) on
      // the payment window; it is never the express variant, which hides it.
      checkout: { settings: { ...CHECKOUT_SETTINGS } },
      ...(typeof customer === "string" && /^ctm_[A-Za-z0-9]+$/.test(customer)
        ? { pwCustomer: { id: customer } }
        : {}),
      eventCallback(ev) {
        if (typeof window.__kumkajPaddleHandler === "function") {
          window.__kumkajPaddleHandler(ev);
          return;
        }
        const name = ev?.name || ev?.type || "";
        if (name === "checkout.completed") onPaddleCompleted(ev);
        if (
          name === "checkout.error" ||
          name === "checkout.payment.failed" ||
          name === "checkout.payment.rejected"
        ) {
          window.__kumkajCheckoutFailed = true;
          giveUpCheckoutMark(checkoutLine);
          // Paddle's own detail is English gateway text: console only.
          console.warn("paddle checkout:", name, ev?.error?.detail || ev?.data?.error?.detail || ev?.data?.message || "");
          showOk("");
          showError(
            T(
              "acct_pay_declined_retry",
              "The payment did not go through, so no money was taken and your plan is unchanged. You can try again in the payment window with another card or method."
            )
          );
          setBusy(false);
        }
        if (name === "checkout.closed") {
          setBusy(false);
          if (!window.__kumkajCheckoutPaid) giveUpCheckoutMark(checkoutLine);
          if (!window.__kumkajCheckoutPaid && !window.__kumkajCheckoutFailed) {
            showOk("");
            showError(T("acct_checkout_closed", "Checkout closed — no payment completed. Your plan is unchanged."));
          }
        }
      },
    });
    window.__kumkajPaddleReady = true;
  }
  Paddle.Checkout.open({
    transactionId,
    settings: { ...CHECKOUT_SETTINGS },
  });
}

async function startCheckout(user, planId, provider, opts = {}) {
  if (!user) return;
  setBusy(true);
  showError("");
  let paying = null;
  try {
    const idToken = await user.getIdToken();
    const payload = checkoutPayload(
      {
        offer: planId,
        quotaGb: opts.quotaGb,
        speedMbps: opts.speedMbps,
        booksId: opts.booksId,
        agentId: opts.agentId,
        purchaseRole: opts.purchaseRole,
      },
      provider
    );
    // A shop id in a spelling that is not one is never sent (the cloud would
    // read it as a shop, the cart as none).
    if (!payload) throw new CloudRefusal({ error: "Checkout names a shop id that is not one", code: "invalid_books_id" }, 0, "Checkout");
    // What is being paid, as the shop's cart names it: offer, shop, and for
    // live cloud the quota and speed sent (a paid line leaves the cart only
    // as it was paid).
    paying = lineOfPayload(payload);
    // The other tabs leave this line alone while it is being paid.
    markCheckoutOpen(paying);
    const [cfgRes, res] = await Promise.all([
      fetch(`${CLOUD_API_BASE}/v1/billing/config`, {
        headers: { Authorization: `Bearer ${idToken}` },
      }),
      fetch(`${CLOUD_API_BASE}/v1/billing/checkout`, {
        method: "POST",
        headers: {
          Authorization: `Bearer ${idToken}`,
          "Content-Type": "application/json",
        },
        body: JSON.stringify(payload),
      }).then((answer) => {
        // Started or refused: the address stops asking for this checkout.
        if (checkoutAnswerSettles(answer.status)) opts.onAnswered?.();
        // Refused: no tab is paying this line any more.
        if (checkoutAnswerRefuses(answer.status)) forgetCheckoutMark(paying);
        return answer;
      }),
    ]);
    const billingCfg = await cfgRes.json().catch(() => ({}));
    const body = await res.json().catch(() => ({}));
    if (!res.ok) throw new CloudRefusal(body, res.status, "Checkout");
    // Live cloud after standalone support: API already reduced price_inr_paise
    // to the remaining amount (full list minus unused support already paid).
    if (
      planId === "live_cloud" &&
      Number(body.support_credit_paise || 0) > 0 &&
      body.price_inr_paise != null
    ) {
      showOk(
        T(
          "acct_remaining_after_support",
          "Remaining to pay for live cloud: {amount}."
        ).replace("{amount}", formatInrPaise(Number(body.price_inr_paise)))
      );
    }
    if (body.provider === "house") {
      // A house account (the company's own, e.g. support): the cloud
      // activated the year at once, for 0. Nothing to pay.
      forgetPaidCartLine(paying);
      forgetCheckoutMark(paying);
      showOk(planUntilText(body, planId));
      await syncCloudAccount(user);
      return;
    }
    if (provider === "mock" && body.checkout_id) {
      // Unpaid mock activate is local-only; API must advertise mock in providers.
      const done = await fetch(`${CLOUD_API_BASE}/v1/billing/sandbox/complete`, {
        method: "POST",
        headers: {
          Authorization: `Bearer ${idToken}`,
          "Content-Type": "application/json",
        },
        body: JSON.stringify({ checkout_id: body.checkout_id }),
      });
      const doneBody = await done.json().catch(() => ({}));
      if (!done.ok) {
        if (checkoutAnswerRefuses(done.status)) forgetCheckoutMark(paying);
        throw new CloudRefusal(doneBody, done.status, "Complete");
      }
      forgetPaidCartLine(paying);
      forgetCheckoutMark(paying);
      showOk(planUntilText(doneBody, planId));
      await syncCloudAccount(user);
      return;
    }
    if (provider === "paddle") {
      const txn =
        body.transaction_id ||
        (typeof body.url === "string"
          ? new URL(body.url, window.location.origin).searchParams.get("_ptxn")
          : null);
      if (!txn) throw new CloudRefusal({ error: "Checkout missing Paddle transaction id", code: "internal" }, 0, "Checkout");
      // Who pays what: read when Paddle says "completed".
      checkoutLine = paying;
      checkoutPayer = user.uid;
      await openPaddleOverlay(txn, billingCfg);
      return;
    }
    throw new Error("Checkout did not return a usable payment session");
  } catch (err) {
    console.warn("checkout:", err?.message || err);
    giveUpCheckoutMark(paying);
    showError(checkoutFailedText(err));
  } finally {
    setBusy(false);
  }
}

/** Served from this machine or LAN (preview / dev-up), not khaynjo.com.
 * (Not the API's billing mode: the cloud API defaults to sandbox, so a
 * mode check would show setup hints to customers on the live site.) */
function isLocalPreview() {
  return isPrivateOrLoopbackHost(window.location.hostname);
}

/** One hint line in the plans card (text, never HTML). */
function planListHint(text) {
  const p = document.createElement("p");
  p.className = "auth-hint";
  p.textContent = text;
  els.planList.replaceChildren(p);
}

/** Gateway id from the cloud API → the name a customer knows. */
function providerName(id) {
  return { paddle: "Paddle", stripe: "Stripe", razorpay: "Razorpay" }[id] || id;
}

/** "Your shops": every shop linked to this account, each with its own
 * plan, and a way to buy or renew cloud for that shop. Each shop pays for
 * itself, so the account has no plan of its own to show. */
/** This account's shops as the last read found them (`shopRowView` rows),
 * null until read. A checkout is only started for one of them. */
let accountShops = null;

async function paintShops(idToken) {
  if (!els.cardShops || !els.shopList) return;
  const res = await fetch(`${CLOUD_API_BASE}/v1/sync/books`, {
    headers: { Authorization: `Bearer ${idToken}` },
  });
  if (!res.ok) throw new CloudRefusal(await res.json().catch(() => ({})), res.status, "Shops");
  const body = await res.json();
  const rows = Array.isArray(body?.books) ? body.books.map(shopRowView).filter((r) => r.id) : [];
  accountShops = rows;
  // Beside the shops, never in their way: {} when it can't be read.
  const agents = rows.length ? await readSalesAgentStates(CLOUD_API_BASE, idToken) : {};
  els.shopList.replaceChildren();
  for (const row of rows) {
    const line = document.createElement("div");
    line.className = "plan-row";
    const meta = document.createElement("div");
    const name = document.createElement("strong");
    // A shop's name is the owner's own text: only ever set as text.
    name.textContent = row.name.key ? M(row.name.key, row.name.english, row.name.values) : row.name.text;
    const plan = document.createElement("span");
    plan.textContent = M(...row.plan);
    // The same id the app shows, so the owner can check it is this shop.
    const id = document.createElement("span");
    id.className = "shop-id-line";
    id.append(`${T("shop_id_label", "Shop id")}: `);
    const code = document.createElement("code");
    code.textContent = row.id;
    id.append(code);
    meta.append(name, plan, id);
    const buy = document.createElement("a");
    buy.className = "btn btn-primary";
    buy.href = `/shop?books=${encodeURIComponent(row.id)}`;
    buy.textContent = T("acct_shop_buy", "Buy or renew cloud");
    line.append(meta);
    try {
      const agent = salesAgentBlock({
        booksId: row.id,
        state: agents[String(row.id).toLowerCase()],
        apiBase: CLOUD_API_BASE,
        getToken: () => auth.currentUser.getIdToken(),
        mail: SUPPORT_MAIL,
        onAdded: async () => {
          if (auth.currentUser) await paintShops(await auth.currentUser.getIdToken());
        },
      });
      if (agent) line.append(agent);
    } catch (err) {
      console.warn("sales agent:", err?.message || err);
    }
    line.append(buy);
    els.shopList.appendChild(line);
  }
  if (els.shopsEmpty) els.shopsEmpty.hidden = rows.length > 0;
  els.cardShops.hidden = false;
}

async function paintBillingPlans(user, idToken) {
  if (!els.cardCloudPlans || !els.planList) return;
  try {
    const [cfgRes, plansRes] = await Promise.all([
      fetch(`${CLOUD_API_BASE}/v1/billing/config`, {
        headers: { Authorization: `Bearer ${idToken}` },
      }),
      fetch(`${CLOUD_API_BASE}/v1/plans`, {
        headers: { Authorization: `Bearer ${idToken}` },
      }),
    ]);
    if (!cfgRes.ok || !plansRes.ok) {
      els.cardCloudPlans.hidden = true;
      return;
    }
    const cfg = await cfgRes.json();
    const plans = await plansRes.json();
    if (!cfg.enabled) {
      els.cardCloudPlans.hidden = true;
      return;
    }
    els.cardCloudPlans.hidden = false;
    // Never put sandbox card numbers / provider mode on the account face —
    // that belongs in BILLING_SANDBOX.md, not the customer UI.
    if (els.billingStatus) {
      els.billingStatus.textContent = "";
      els.billingStatus.hidden = true;
    }
    // Self-serve is live_cloud only (support_only removed 2026-12-15).
    const sellable = (plans || []).filter(
      (p) => p.checkout_ready && p.plan_id === "live_cloud"
    );
    els.planList.innerHTML = "";
    if (!sellable.length) {
      planListHint(
        T(
          "shop_prices_unpublished",
          "Self-serve prices are not published for this product yet. Request a Custom quote or check back later."
        )
      );
      return;
    }
    const providers = cfg.providers || [];
    const provider =
      (cfg.default_provider && providers.includes(cfg.default_provider) && cfg.default_provider) ||
      providers.find((p) => p !== "mock") ||
      null;
    if (!provider) {
      planListHint(T("acct_billing_off", "Billing is not enabled on the cloud API yet."));
      return;
    }
    for (const plan of sellable) {
      const row = document.createElement("div");
      row.className = "plan-row";
      const meta = document.createElement("div");
      let title = plan.title;
      let detail = formatInrPaise(plan.price_inr_paise);
      if (plan.plan_id === "live_cloud") {
        title = T("plan_live_cloud_title", "Live cloud");
        detail = T(
          "acct_live_min",
          "from {price} · configure on Shop"
        ).replace("{price}", formatInrPaise(plan.price_inr_paise));
      }
      meta.innerHTML = `<strong>${title}</strong><span>${detail}</span>`;
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "btn btn-primary";
      btn.textContent = T("acct_open_shop", "Open shop to configure");
      btn.addEventListener("click", () => {
        window.location.href = "/shop";
      });
      row.appendChild(meta);
      row.appendChild(btn);
      els.planList.appendChild(row);
    }
  } catch (err) {
    console.warn("billing plans:", err?.message || err);
    els.cardCloudPlans.hidden = true;
  }
}

/** The account read in flight: { uid, done }. A sign-in paints the session
 * twice (the sign-in's own answer and the auth observer), and each paint
 * asked the cloud for everything again, side by side. */
let cloudSync = null;

/** Paint the account: joins a read of the same account already in flight. */
function paintCloudAccount(user) {
  if (!user || !els.cloudUser) return Promise.resolve();
  if (cloudSync && cloudSync.uid === user.uid) return cloudSync.done;
  return syncCloudAccount(user);
}

/** Read the account afresh (after a payment): starts once any read in
 * flight is over, so its answer is newer than that one's. */
function syncCloudAccount(user) {
  if (!user || !els.cloudUser) return Promise.resolve();
  const before = cloudSync ? cloudSync.done.catch(() => {}) : Promise.resolve();
  const done = before
    .then(() => readCloudAccount(user))
    .finally(() => {
      if (cloudSync?.done === done) cloudSync = null;
    });
  cloudSync = { uid: user.uid, done };
  return done;
}

async function readCloudAccount(user) {
  // The checkout the address asks for is looked at once per page load, at
  // the first signed-in render: judged now against the cart and the other
  // tabs (the line is marked at once), started once the account is read —
  // never later by itself.
  let auto = null;
  if (openedForCheckout && !autoCheckoutTried) {
    autoCheckoutTried = true;
    auto = judgeAutoCheckout(undefined);
  }
  // Beside the account read, not before it: a slow or hanging confirm holds
  // nothing up. Once one is confirmed, the plan is read again for that
  // account if it is still the one signed in.
  void sendKeptConfirms(user).then((confirmed) => {
    if (confirmed && auth.currentUser?.uid === user.uid) void syncCloudAccount(user);
  });
  try {
    const idToken = await user.getIdToken();
    const meRes = await fetch(`${CLOUD_API_BASE}/v1/me`, {
      headers: { Authorization: `Bearer ${idToken}` },
    });
    if (!meRes.ok) {
      const body = await meRes.json().catch(() => ({}));
      throw new CloudRefusal(body, meRes.status, "Cloud");
    }
    const me = await meRes.json();
    els.cloudUser.textContent = me.username || me.account_id || "—";
    // /v1/me first: it makes a new person's account. The rest only read it,
    // so they go together, not one after another.
    await Promise.all([paintShops(idToken), paintBillingPlans(user, idToken)]);
    void paintOnsite(
      user,
      (accountShops || []).map((r) => ({
        id: r.id,
        label: r.name.key ? M(r.name.key, r.name.english, r.name.values) : r.name.text,
      }))
    );
    if (auto?.action === "start") await autoCheckout(user, auto.line);
  } catch (err) {
    if (els.cloudUser) els.cloudUser.textContent = T("acct_unavailable", "Unavailable");
    if (els.cardShops) els.cardShops.hidden = true;
    if (els.cardCloudPlans) els.cardCloudPlans.hidden = true;
    // Soft-fail: Auth still works if the API host is down or CORS-blocked.
    console.warn("cloud sync:", err?.message || err);
    // Came to pay and the account could not be read: say so. Nothing starts
    // later by itself; the request stays, a reload asks again.
    if (auto?.action === "start") {
      if (judgeAutoCheckout(false).action === "failed") {
        showError(checkoutFailedText(err));
      }
      giveUpCheckoutMark(auto.line);
    }
  }
}

/** Words of the signed-in / signed-out view; `site:i18n` repaints them. */
function paintSessionText(user) {
  if (!user) {
    els.status.textContent = T("acct_continue_hint", "Continue with email, a provider, or phone.");
    return;
  }
  els.userEmail.textContent =
    user.email || user.phoneNumber || user.displayName || T("acct_signed_in_fallback", "(signed in)");
  els.userVerified.textContent = user.email
    ? user.emailVerified
      ? T("acct_email_verified", "Email verified")
      : T("acct_email_unverified", "Email not verified yet — check your inbox")
    : user.phoneNumber
      ? T("acct_signed_in_phone", "Signed in with phone")
      : T("acct_signed_in", "Signed in");
  if (els.userProviders) {
    const labels = providerIds(user).map(providerLabel);
    els.userProviders.textContent = labels.length ? labels.join(" · ") : T("acct_none_listed", "None listed yet");
  }
  paintPasswordText(user);
  els.status.textContent = T("acct_signed_in_status", "You’re signed in.");
}

function renderSession(user) {
  if (user) {
    els.gate.hidden = true;
    els.session.hidden = false;
    if (els.btnResendVerify) {
      els.btnResendVerify.hidden = !(user.email && !user.emailVerified);
    }
    paintLinkButtons(user);
    paintPasswordCard(user);
    paintSessionText(user);
    void paintCloudAccount(user);
    void paintDeletion(user);
  } else {
    if (agentGate?.line) giveUpCheckoutMark(agentGate.line);
    hideAgentGate();
    els.gate.hidden = false;
    els.session.hidden = true;
    paintSessionText(null);
    paintCloudPlaceholders();
    void paintDeletion(null);
    void paintOnsite(null);
  }
}

async function afterAuth(user, { sendVerify } = {}) {
  if (sendVerify && user?.email && !user.emailVerified) {
    try {
      await sendEmailVerification(user);
    } catch {
      // Non-fatal; user can request again later.
    }
  }
  showError("");
  // Came from another site page → send them back. Direct /account visits stay here.
  if (goAfterAuth()) return;
  renderSession(user);
}

async function handleEmail(e) {
  e.preventDefault();
  showError("");
  showOk("");
  setBusy(true);
  try {
    const email = els.email.value.trim();
    const password = els.password.value;
    const name = els.displayName.value.trim();
    try {
      const cred = await createUserWithEmailAndPassword(auth, email, password);
      if (name) await updateProfile(cred.user, { displayName: name });
      await afterAuth(cred.user, { sendVerify: true });
      showOk(T("acct_created", "Account created. Check your email to verify when you can."));
    } catch (err) {
      if (err?.code !== "auth/email-already-in-use") throw err;
      const cred = await signInWithEmailAndPassword(auth, email, password);
      await afterAuth(cred.user);
    }
  } catch (err) {
    showError(friendlyError(err));
  } finally {
    setBusy(false);
  }
}

async function handleForgot(e) {
  e.preventDefault();
  showError("");
  showOk("");
  setBusy(true);
  try {
    const email = (els.forgotEmail?.value || els.email?.value || "").trim();
    if (!email) throw { code: "auth/invalid-email" };
    await sendPasswordResetEmail(auth, email);
    showOk(T("acct_reset_sent", "If an account exists for that email, a reset link is on its way. Check your inbox."));
    if (els.forgotPanel) els.forgotPanel.hidden = true;
  } catch (err) {
    // Avoid account enumeration: still show soft success for user-not-found.
    if (err?.code === "auth/user-not-found") {
      showOk(T("acct_reset_sent", "If an account exists for that email, a reset link is on its way. Check your inbox."));
      if (els.forgotPanel) els.forgotPanel.hidden = true;
    } else {
      showError(friendlyError(err));
    }
  } finally {
    setBusy(false);
  }
}

async function popupSignIn(provider) {
  showError("");
  showOk("");
  setBusy(true);
  try {
    const cred = await signInWithPopup(auth, provider);
    await afterAuth(cred.user);
  } catch (err) {
    if (err?.code === "auth/account-exists-with-different-credential" && err.customData?.email) {
      try {
        const methods = await fetchSignInMethodsForEmail(auth, err.customData.email);
        const pretty = methods.map(providerLabel).join(", ") || T("acct_another_method", "another method");
        showError(
          T("acct_exists_via", "An account for {email} already exists via {method}. Sign in that way first, then link this provider from your account page.")
            .replace("{email}", err.customData.email)
            .replace("{method}", pretty)
        );
      } catch {
        showError(friendlyError(err));
      }
    } else {
      showError(friendlyError(err));
    }
  } finally {
    setBusy(false);
  }
}

function ensureRecaptcha() {
  if (recaptcha) return recaptcha;
  recaptcha = new RecaptchaVerifier(auth, "recaptcha-container", { size: "invisible" });
  return recaptcha;
}

function ensureLinkRecaptcha() {
  if (linkRecaptcha) return linkRecaptcha;
  linkRecaptcha = new RecaptchaVerifier(auth, "recaptcha-link-container", {
    size: "invisible",
  });
  return linkRecaptcha;
}

async function sendSms(e) {
  e.preventDefault();
  showError("");
  showOk("");
  setBusy(true);
  try {
    const phone = els.phone.value.trim();
    const appVerifier = ensureRecaptcha();
    confirmationResult = await signInWithPhoneNumber(auth, phone, appVerifier);
    els.phoneStep.hidden = true;
    els.smsStep.hidden = false;
    els.smsCode.focus();
  } catch (err) {
    showError(friendlyError(err));
    try {
      recaptcha?.clear();
    } catch {
      /* ignore */
    }
    recaptcha = null;
  } finally {
    setBusy(false);
  }
}

async function confirmSms(e) {
  e.preventDefault();
  showError("");
  showOk("");
  if (!confirmationResult) {
    showError(T("acct_sms_expired", "SMS session expired — request a new code."));
    if (els.phoneStep) els.phoneStep.hidden = false;
    if (els.smsStep) els.smsStep.hidden = true;
    return;
  }
  setBusy(true);
  try {
    const code = els.smsCode.value.trim();
    const cred = await confirmationResult.confirm(code);
    await afterAuth(cred.user);
  } catch (err) {
    showError(friendlyError(err));
  } finally {
    setBusy(false);
  }
}

async function doSignOut() {
  showError("");
  showOk("");
  setBusy(true);
  try {
    await signOut(auth);
    confirmationResult = null;
    linkConfirmationResult = null;
    els.phoneStep.hidden = false;
    els.smsStep.hidden = true;
    if (els.formLinkSms) els.formLinkSms.hidden = true;
    if (els.password) els.password.value = "";
    if (els.smsCode) els.smsCode.value = "";
    // firebase-init also clears on auth null; do it here so Account Sign out
    // never leaves a Books id / cart for the next visit to /shop.
    try {
      sessionStorage.removeItem(booksFieldKey());
    } catch {
      /* ignore */
    }
    try {
      localStorage.removeItem(cartKey());
    } catch {
      /* ignore */
    }
  } catch (err) {
    showError(friendlyError(err));
  } finally {
    setBusy(false);
  }
}

async function reauthForSensitive(user) {
  const ids = providerIds(user);
  if (ids.includes("password")) {
    const current = els.currentPassword?.value || "";
    if (!current) throw { code: "app/enter-current-pw" };
    const cred = EmailAuthProvider.credential(user.email, current);
    await reauthenticateWithCredential(user, cred);
    return;
  }
  // Prefer an OAuth provider already on the account.
  if (ids.includes("google.com")) {
    await reauthenticateWithPopup(user, googleProvider());
    return;
  }
  if (ids.includes("microsoft.com")) {
    await reauthenticateWithPopup(user, microsoftProvider());
    return;
  }
  if (ids.includes("github.com")) {
    await reauthenticateWithPopup(user, githubProvider());
    return;
  }
  throw { code: "app/relogin-retry" };
}

async function handlePasswordSave(e) {
  e.preventDefault();
  showError("");
  showOk("");
  const user = auth.currentUser;
  if (!user) return;
  const next = els.newPassword?.value || "";
  const next2 = els.newPassword2?.value || "";
  if (next.length < 6) {
    showError(T("acct_err_weak_password", "Use a password with at least 6 characters."));
    return;
  }
  if (next !== next2) {
    showError(T("acct_pw_mismatch", "New password and confirmation do not match."));
    return;
  }
  setBusy(true);
  try {
    if (hasPassword(user)) {
      await reauthForSensitive(user);
      await updatePassword(user, next);
      showOk(T("acct_pw_updated", "Password updated."));
    } else {
      const email = (els.setEmail?.value || user.email || "").trim();
      if (!email) {
        showError(T("acct_enter_email_pw", "Enter an email to use with password sign-in."));
        return;
      }
      const cred = EmailAuthProvider.credential(email, next);
      await linkWithCredential(user, cred);
      if (!user.emailVerified) {
        try {
          await sendEmailVerification(user);
        } catch {
          /* ignore */
        }
      }
      showOk(T("acct_pw_added", "Password added. You can also sign in with email now."));
    }
    paintPasswordCard(auth.currentUser);
    paintLinkButtons(auth.currentUser);
    renderSession(auth.currentUser);
  } catch (err) {
    showError(friendlyError(err));
  } finally {
    setBusy(false);
  }
}

async function linkProvider(provider) {
  showError("");
  showOk("");
  const user = auth.currentUser;
  if (!user) return;
  setBusy(true);
  try {
    await linkWithPopup(user, provider);
    showOk(T("acct_method_linked", "Sign-in method linked."));
    renderSession(auth.currentUser);
  } catch (err) {
    showError(friendlyError(err));
  } finally {
    setBusy(false);
  }
}

async function sendLinkSms(e) {
  e.preventDefault();
  showError("");
  showOk("");
  const user = auth.currentUser;
  if (!user) return;
  setBusy(true);
  try {
    const phone = els.linkPhone.value.trim();
    const verifier = ensureLinkRecaptcha();
    linkConfirmationResult = await linkWithPhoneNumber(user, phone, verifier);
    $("form-link-phone").hidden = true;
    els.formLinkSms.hidden = false;
    els.linkSmsCode.focus();
  } catch (err) {
    showError(friendlyError(err));
    try {
      linkRecaptcha?.clear();
    } catch {
      /* ignore */
    }
    linkRecaptcha = null;
  } finally {
    setBusy(false);
  }
}

async function confirmLinkSms(e) {
  e.preventDefault();
  showError("");
  showOk("");
  if (!linkConfirmationResult) {
    showError(T("acct_sms_expired", "SMS session expired — request a new code."));
    if ($("form-link-phone")) $("form-link-phone").hidden = false;
    if (els.formLinkSms) els.formLinkSms.hidden = true;
    return;
  }
  setBusy(true);
  try {
    const code = els.linkSmsCode.value.trim();
    await linkConfirmationResult.confirm(code);
    showOk(T("acct_phone_linked", "Phone linked to this account."));
    $("form-link-phone").hidden = false;
    els.formLinkSms.hidden = true;
    els.linkPhone.value = "";
    els.linkSmsCode.value = "";
    renderSession(auth.currentUser);
  } catch (err) {
    showError(friendlyError(err));
  } finally {
    setBusy(false);
  }
}

function wire() {
  $("form-email")?.addEventListener("submit", (e) => void handleEmail(e));
  $("form-forgot")?.addEventListener("submit", (e) => void handleForgot(e));
  $("btn-forgot-toggle")?.addEventListener("click", () => {
    const open = els.forgotPanel?.hidden;
    if (els.forgotPanel) els.forgotPanel.hidden = !open;
    if (open && els.forgotEmail) {
      els.forgotEmail.value = els.email?.value?.trim() || "";
      els.forgotEmail.focus();
    }
    showError("");
    showOk("");
  });
  $("btn-forgot-cancel")?.addEventListener("click", () => {
    if (els.forgotPanel) els.forgotPanel.hidden = true;
  });

  $("btn-google")?.addEventListener("click", () => voidAsync(popupSignIn(googleProvider())));
  $("btn-github")?.addEventListener("click", () => voidAsync(popupSignIn(githubProvider())));
  $("btn-microsoft")?.addEventListener("click", () => voidAsync(popupSignIn(microsoftProvider())));

  $("form-phone")?.addEventListener("submit", (e) => void sendSms(e));
  $("form-sms")?.addEventListener("submit", (e) => void confirmSms(e));
  $("btn-signout")?.addEventListener("click", () => voidAsync(doSignOut()));
  $("form-password")?.addEventListener("submit", (e) => void handlePasswordSave(e));
  els.btnAgentLookup?.addEventListener("click", () => {
    const u = auth.currentUser;
    if (u) voidAsync(lookupAgentForGate(u));
  });
  els.agentId?.addEventListener("keydown", (e) => {
    if (e.key !== "Enter") return;
    e.preventDefault();
    const u = auth.currentUser;
    if (u) voidAsync(lookupAgentForGate(u));
  });
  els.agentId?.addEventListener("input", () => {
    agentLookup = null;
    agentSelectedRole = "";
    paintAgentRoles([]);
    setAgentLookupStatus("");
  });
  els.btnAgentContinue?.addEventListener("click", () => {
    const u = auth.currentUser;
    if (u) voidAsync(finishAgentGate(u, true));
  });
  els.btnAgentSkip?.addEventListener("click", () => {
    const u = auth.currentUser;
    if (u) voidAsync(finishAgentGate(u, false));
  });
  wireSoftHomeLinks();

  els.btnLinkGoogle?.addEventListener("click", () => voidAsync(linkProvider(googleProvider())));
  els.btnLinkMicrosoft?.addEventListener("click", () => voidAsync(linkProvider(microsoftProvider())));
  els.btnLinkGithub?.addEventListener("click", () => voidAsync(linkProvider(githubProvider())));
  $("form-link-phone")?.addEventListener("submit", (e) => void sendLinkSms(e));
  $("form-link-sms")?.addEventListener("submit", (e) => void confirmLinkSms(e));

  els.btnResendVerify?.addEventListener("click", () => {
    voidAsync((async () => {
      const u = auth.currentUser;
      if (!u?.email) return;
      showError("");
      showOk("");
      setBusy(true);
      try {
        await sendEmailVerification(u);
        showOk(T("acct_verify_sent", "Verification email sent — check your inbox."));
        els.userVerified.textContent = T("acct_verify_sent", "Verification email sent — check your inbox.");
      } catch (err) {
        showError(friendlyError(err));
      } finally {
        setBusy(false);
      }
    })());
  });

  if (onDeletePage()) {
    // Deleting: never sent on to another page after signing in again.
    try {
      sessionStorage.removeItem(NEXT_KEY);
    } catch (_) {}
  } else {
    captureReturnTo();
  }
  initDeletion({
    api: CLOUD_API_BASE,
    T,
    M,
    showError,
    showOk,
    setBusy,
    friendlyError,
    dateText,
    currentUser: () => auth.currentUser,
    signOutForFresh: async () => {
      await doSignOut();
      showOk(T("del_sign_in_now", "Now sign in again to continue deleting."));
    },
  });

  initOnsite({
    api: CLOUD_API_BASE,
    T,
    showError,
    showOk,
    setBusy,
    dateText,
    currentUser: () => auth.currentUser,
    billingConfig: async (user) => {
      const res = await fetch(`${CLOUD_API_BASE}/v1/billing/config`, {
        headers: { Authorization: `Bearer ${await user.getIdToken()}` },
      });
      if (!res.ok) throw new CloudRefusal(await res.json().catch(() => ({})), res.status, "Billing config");
      return res.json();
    },
    openPaddle: (transactionId, cfg, handler) => openPaddleOverlay(transactionId, cfg, handler),
  });

  // Language picked or its pack arrived (site-i18n.js): repaint the words this
  // script wrote. No network: the cloud / checkout calls are not repeated.
  window.addEventListener("site:i18n", () => paintSessionText(auth.currentUser));

  installAuthStateObserver({ redirectIfNext: true });
}

wire();
