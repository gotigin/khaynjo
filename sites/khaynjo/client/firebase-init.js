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

/** Tell the Makepad home page (canvas, no web-sys) who is signed in: a
 * one-off `auth=XX` segment in the hash (`auth=-` for signed out), with a
 * hashchange fired by hand (replaceState fires none). The canvas reads it,
 * remembers it and takes it out of the address again at once, so the
 * address bar keeps only what the visitor opened (owner, 2026-12-22: a plain
 * visit to khaynjo.com must stay khaynjo.com). Nothing is written on the HTML
 * pages (privacy, terms, account, shop): they draw the chip themselves. */
let authAnnounced = false;
function isMakepadHome() {
  return typeof document !== "undefined" && !document.querySelector(".topnav, .topbar");
}
function syncAuthHash(label) {
  if (typeof location === "undefined" || !isMakepadHome()) return;
  // Signed out with nothing said before: the canvas already shows Login.
  if (!label && !authAnnounced) return;
  authAnnounced = authAnnounced || !!label;
  const parts = String(location.hash || "")
    .replace(/^#/, "")
    .split("&")
    .map((p) => p.trim())
    .filter((p) => p && !/^auth=/i.test(p));
  parts.push("auth=" + (label ? encodeURIComponent(label) : "-"));
  try {
    history.replaceState(history.state, "", location.pathname + location.search + "#" + parts.join("&"));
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

  // Tell the canvas at once who was signed in last time (before Auth finishes).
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
