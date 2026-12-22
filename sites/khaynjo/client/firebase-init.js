// Firebase web app for khaynjo.com — Analytics + Auth.
// Bundled into static/js/firebase-init.js and reused by account.js.
//
// Modes (never mixed — client/site-env.js, rule in sites/_shared/client/dev-mode.js):
//   Production (khaynjo.com) → real Auth, Analytics, api.khaynjo.com.
//   Local / private LAN page → Auth Emulator and local API on the same host, no Analytics.
import { AUTH_EMULATOR, CLOUD_API_BASE, LOCAL_DEV } from "./site-env.js";
import { initializeApp } from "firebase/app";
import { getAnalytics } from "firebase/analytics";
import {
  connectAuthEmulator,
  getAuth,
  onAuthStateChanged,
  GoogleAuthProvider,
  signInWithPopup,
  signInWithEmailAndPassword,
  createUserWithEmailAndPassword,
} from "firebase/auth";

const firebaseConfig = {
  apiKey: "AIzaSyDJXNj8zvcSWN5Me7q0OmDjMi1sCYpaIrE",
  // Custom domain so OAuth returns via https://khaynjo.com/__/auth/handler
  authDomain: "khaynjo.com",
  projectId: "khaynjo-2b2a2",
  storageBucket: "khaynjo-2b2a2.firebasestorage.app",
  messagingSenderId: "420795333879",
  appId: "1:420795333879:web:a3372828be321376cbe7f2",
  measurementId: "G-T5R5KHSY35",
};

const app = initializeApp(firebaseConfig);
const auth = getAuth(app);

if (AUTH_EMULATOR) {
  connectAuthEmulator(auth, AUTH_EMULATOR, { disableWarnings: true });
}

let analytics = null;
if (!LOCAL_DEV) {
  try {
    analytics = getAnalytics(app);
  } catch {
    // Analytics may fail in some local/offline contexts; Auth still works.
  }
}

function chipLabel(user) {
  if (!user) return "";
  const name = String(user.displayName || "").trim();
  if (name) {
    const parts = name.split(/\s+/).filter(Boolean);
    if (parts.length >= 2) {
      return (parts[0].charAt(0) + parts[1].charAt(0)).toUpperCase();
    }
    return name.slice(0, 2).toUpperCase();
  }
  const email = String(user.email || "").trim();
  if (email) return email.slice(0, 2).toUpperCase();
  const phone = String(user.phoneNumber || "").replace(/\D/g, "");
  if (phone.length >= 2) return phone.slice(-2);
  return "Account";
}

/** Keep `#auth=XX` in the hash so Makepad wasm can show the Login chip (no web-sys).
 * The address is rewritten in place: a sign-in adds no history entry. (After
 * the page's load, `location.hash =` adds one — on `/account?checkout=…` the
 * entry below would still ask for that checkout, and Back + reload would pay
 * it again; and a sign-in's "back to where you came from" would only undo
 * the hash.) replaceState fires no hashchange, so it is fired by hand for
 * Makepad, as lang-nav.js does. */
function syncAuthHash(label) {
  if (typeof location === "undefined") return;
  const raw = String(location.hash || "").replace(/^#/, "");
  const parts = raw
    .split("&")
    .map((p) => p.trim())
    .filter((p) => p && !/^auth=/i.test(p));
  if (label) {
    parts.push("auth=" + encodeURIComponent(label));
  }
  const nextBody = parts.join("&");
  const next = nextBody ? "#" + nextBody : "";
  if ((location.hash || "") === next) return;
  try {
    if (nextBody) {
      history.replaceState(history.state, "", location.pathname + location.search + next);
    } else {
      history.replaceState(null, "", location.pathname + location.search);
    }
    try {
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    } catch (__) {
      try {
        window.dispatchEvent(new Event("hashchange"));
      } catch (___) {}
    }
  } catch (_) {}
}

/** Drop the shop Books id (and cart) when the session ends — never leave a
 * shop's id on the page after Sign out / refresh while signed out. */
function clearShopBindingOnSignOut() {
  const product =
    (typeof window !== "undefined" && window.__KUMKAJ_PRODUCT__) || "khaynjo";
  try {
    sessionStorage.removeItem(`kumkaj.cloud.shop.books.${product}`);
  } catch (_) {}
  try {
    localStorage.removeItem(`kumkaj.cloud.cart.${product}.v4`);
  } catch (_) {}
}

/** True only after we have seen a signed-in user this page load — so a
 * first-paint signed-out Auth callback does not wipe `/shop?books=` from the app. */
let shopBindingHadUser = false;

/** The account last signed in on this browser (kept through Sign out), so a
 * different account never inherits its cart or shop id. */
const LAST_UID_KEY = "khaynjo.auth.lastUid";

function publishAuthChip(user) {
  const label = user ? chipLabel(user) : "";
  let signedOutJustNow = false;
  try {
    if (user) {
      shopBindingHadUser = true;
      // Another account than the last one signed in on this browser: the
      // last account's cart and shop id are not this one's (2026-12-22), even
      // when no signed-out moment was seen in between.
      const lastUid = localStorage.getItem(LAST_UID_KEY);
      if (lastUid && lastUid !== user.uid) clearShopBindingOnSignOut();
      localStorage.setItem(LAST_UID_KEY, user.uid);
      localStorage.setItem(
        "khaynjo.auth.chip",
        JSON.stringify({
          label,
          uid: user.uid,
        })
      );
    } else {
      localStorage.removeItem("khaynjo.auth.chip");
      signedOutJustNow = shopBindingHadUser;
      if (signedOutJustNow) clearShopBindingOnSignOut();
      shopBindingHadUser = false;
    }
  } catch (_) {}
  syncAuthHash(label);
  try {
    window.dispatchEvent(
      new CustomEvent("khaynjo:auth", {
        detail: { signedIn: !!user, signedOut: signedOutJustNow },
      })
    );
  } catch (_) {}
}

// Re-attach auth= after other hash bridges (#lang / #authmenu) clear themselves.
if (typeof window !== "undefined") {
  window.addEventListener("hashchange", () => {
    try {
      const hash = location.hash || "";
      // Let lang / auth-menu handlers run first; do not fight them mid-open.
      if (/(?:^|[&#])lang(?:&|$)/.test(hash) || /(?:^|[&#])authmenu(?:&|$)/.test(hash)) {
        return;
      }
      const raw = localStorage.getItem("khaynjo.auth.chip");
      if (!raw) return;
      const parsed = JSON.parse(raw);
      const label = parsed && parsed.label ? String(parsed.label) : "";
      if (!label) return;
      if (!/auth=/i.test(hash)) {
        syncAuthHash(label);
      }
    } catch (_) {}
  });
}

if (typeof window !== "undefined") {
  window.__SITE_AUTH__ = auth;
  window.__SITE_APP__ = app;
  window.__SITE_PRODUCT_NAME__ = window.__SITE_PRODUCT_NAME__ || "Khaynjo";
  window.__SITE_ACCOUNT_HREF__ = window.__SITE_ACCOUNT_HREF__ || "/account";
  window.__SITE_API_BASE__ = CLOUD_API_BASE;
  window.__SITE_SIGN_IN_GOOGLE__ = () =>
    signInWithPopup(auth, new GoogleAuthProvider());
  window.__SITE_SIGN_IN_EMAIL__ = (email, password) =>
    signInWithEmailAndPassword(auth, email, password);
  window.__SITE_REGISTER_EMAIL__ = (email, password) =>
    createUserWithEmailAndPassword(auth, email, password);

  // Paint chip hash immediately from a prior session (before Auth finishes).
  try {
    const raw = localStorage.getItem("khaynjo.auth.chip");
    if (raw) {
      const parsed = JSON.parse(raw);
      if (parsed && parsed.label) syncAuthHash(String(parsed.label));
    }
  } catch (_) {}

  onAuthStateChanged(
    auth,
    (user) => {
      publishAuthChip(user);
    },
    () => {
      publishAuthChip(null);
    }
  );

  // bfcache restore (history.back after login): refresh chip without remounting.
  window.addEventListener("pageshow", (ev) => {
    if (ev.persisted) {
      publishAuthChip(auth.currentUser || null);
    }
  });
}

export { app, auth, analytics };
