// Deleting a Khaynjo account, and coming back (owner decisions 2026-12-24).
//
// /account/delete (the app's "Delete account" opens it; Google Play links
// to it) deletes the signed-in account: the cloud closes it first
// (POST /v1/me/delete), then this page deletes the Firebase user. The
// person picks how long their shops' cloud data is kept, locked: not at all,
// or up to the end of their latest paid year (30 days without one).
//
// Both /account and /account/delete show, after a sign-in, what a deleted
// account left for this person (its kept email is their confirmed email, or
// they type its recovery code): Restore my shop, or Delete it now. Nothing
// comes back by itself. A sign-in whose account was deleted but which was
// not removed (the page closed halfway) is told to finish.
//
// The delete page shows no price and sells nothing (the Play build may link
// to it; Google Play's payments policy).
import { deleteUser } from "firebase/auth";

const $ = (id) => document.getElementById(id);

/** Choices of how long to keep, in days, shown when under the maximum. */
const KEEP_CHOICES = [7, 30, 90, 180, 365];

/** Firebase deletes a user only after a sign-in in the last ~5 minutes. */
const FRESH_MS = 4 * 60 * 1000;

let ctx = null;
let viewFor = null;
let lastView = null;

/** `api`, `T`, `M`, `showError`, `showOk`, `setBusy`, `friendlyError`,
 * `dateText`, `signOutForFresh` come from account-app.js. */
export function initDeletion(context) {
  ctx = context;
  $("form-delete")?.addEventListener("submit", (e) => {
    e.preventDefault();
    void guard(deleteAccount());
  });
  $("btn-finish-delete")?.addEventListener("click", () => void guard(finishDeleting()));
  $("btn-del-signin")?.addEventListener("click", () => void guard(ctx.signOutForFresh()));
  $("form-recovery-code")?.addEventListener("submit", (e) => {
    e.preventDefault();
    void guard(findByCode());
  });
  $("btn-copy-code")?.addEventListener("click", () => {
    const code = $("deleted-code")?.textContent || "";
    navigator.clipboard?.writeText(code).then(
      () => ctx.showOk(ctx.T("del_copied", "Copied.")),
      () => {},
    );
  });
  for (const radio of document.querySelectorAll('input[name="del-keep"]')) {
    radio.addEventListener("change", paintKeepChoice);
  }
  $("del-keep-days")?.addEventListener("change", paintKeepChoice);
  // Language picked: the words written here are written again.
  window.addEventListener("site:i18n", () => {
    if (viewFor !== "done") void paintDeletion(ctx.currentUser());
  });
}

/** The delete page (not /account). */
export function onDeletePage() {
  return document.body?.dataset?.page === "delete";
}

async function guard(promise) {
  try {
    await promise;
  } catch (err) {
    console.warn("account deletion:", err?.code || err?.message || err);
    ctx.showError(err?.cloudText || ctx.friendlyError(err));
  } finally {
    ctx.setBusy(false);
  }
}

async function call(user, method, path, body) {
  const token = await user.getIdToken();
  const res = await fetch(`${ctx.api}${path}`, {
    method,
    headers: { Authorization: `Bearer ${token}`, ...(body ? { "Content-Type": "application/json" } : {}) },
    body: body ? JSON.stringify(body) : undefined,
  });
  const answer = await res.json().catch(() => ({}));
  if (!res.ok) {
    const err = new Error(answer?.error || `HTTP ${res.status}`);
    err.cloudCode = answer?.code || `http_${res.status}`;
    err.cloudText = refusalText(err.cloudCode);
    throw err;
  }
  return answer;
}

function refusalText(code) {
  const T = ctx.T;
  switch (code) {
    case "sign_in_again":
      return T("del_err_sign_in_again", "To confirm it is you, sign in again just before deleting.");
    case "keep_too_long":
      return T("del_err_keep_too_long", "The data can be kept only until your latest paid year ends, or 30 days without one.");
    case "deleted_account_not_found":
      return T("del_err_not_found", "Nothing is kept for this email or recovery code.");
    default:
      return T("del_err_generic", "The cloud could not do this now. Try again in a moment.");
  }
}

/** Paint the deletion cards for `user` (null: signed out). */
export async function paintDeletion(user) {
  // After a deletion the page keeps saying what happened (and the code),
  // also once the sign-in is gone.
  if (viewFor === "done") return;
  for (const id of ["card-delete", "card-deleted", "card-kept", "card-unfinished", "card-code"]) {
    const el = $(id);
    if (el) el.hidden = true;
  }
  if (!user || !ctx) return;
  let view;
  try {
    view = await call(user, "GET", "/v1/me/deletion");
  } catch (err) {
    // The account page still works without these cards.
    console.warn("deletion view:", err?.cloudCode || err?.message || err);
    if (onDeletePage()) ctx.showError(refusalText(err?.cloudCode));
    return;
  }
  if (ctx.currentUser() !== user) return;
  lastView = view;
  paintKept(user, view.kept || []);
  if ($("card-code")) $("card-code").hidden = false;
  if (view.unfinished && $("card-unfinished")) {
    $("card-unfinished").hidden = false;
    return;
  }
  if (onDeletePage()) paintDeleteCard(user, view);
}

function paintKept(user, kept) {
  const card = $("card-kept");
  const list = $("kept-list");
  if (!card || !list) return;
  list.replaceChildren();
  for (const item of kept) list.append(keptItem(user, item, null));
  card.hidden = kept.length === 0;
}

/** One deleted account: when, what is kept until when, its shops, and the
 * two choices. `code`: the recovery code that found it, if any. */
function keptItem(user, item, code) {
  const { T, M, dateText } = ctx;
  const box = document.createElement("div");
  box.className = "kept-item";
  const when = document.createElement("p");
  when.textContent = item.data_kept
    ? M("del_kept_until", "You deleted an account on {deleted}. Its shops' cloud data is kept until {until}.", {
        deleted: dateText(item.deleted_at),
        until: dateText(item.data_kept_until),
      })
    : M("del_kept_paid_only", "You deleted an account on {deleted}. Its cloud data is gone, but paid cloud time is left.", {
        deleted: dateText(item.deleted_at),
      });
  box.append(when);
  const shops = document.createElement("ul");
  shops.className = "kept-shops";
  for (const shop of item.shops || []) {
    const li = document.createElement("li");
    // A shop's name is the owner's own text: only ever set as text.
    const name = shop.display_name || T("del_shop_unnamed", "Shop");
    li.textContent = shop.paid_until
      ? M("del_shop_paid", "{name}: paid until {date}", { name, date: dateText(shop.paid_until) })
      : name;
    const id = document.createElement("code");
    id.textContent = ` ${shop.books_id}`;
    li.append(id);
    shops.append(li);
  }
  box.append(shops);
  const actions = document.createElement("div");
  actions.className = "auth-actions";
  const restore = document.createElement("button");
  restore.type = "button";
  restore.className = "btn btn-primary";
  restore.textContent = T("del_restore", "Restore my shop");
  const purge = document.createElement("button");
  purge.type = "button";
  purge.className = "btn btn-ghost";
  purge.textContent = T("del_purge_now", "Delete it now");
  const body = { deleted_account_id: item.deleted_account_id, ...(code ? { recovery_code: code } : {}) };
  restore.addEventListener("click", () =>
    void guard(
      (async () => {
        ctx.setBusy(true);
        const done = await call(user, "POST", "/v1/me/deleted/restore", body);
        ctx.showOk(
          done.data_restored
            ? T("del_restored", "Restored. Your shop is on this account again. Open the app on the shop's device and sign in with this account to sync it.")
            : T("del_restored_paid", "Restored. The paid cloud time is on this account again. Open the app on the shop's device and sign in with this account: the shop fills the cloud again."),
        );
        await refresh(user);
      })(),
    ),
  );
  // Asked twice: deleting cannot be undone.
  let armed = false;
  purge.addEventListener("click", () => {
    if (!armed) {
      armed = true;
      purge.textContent = T("del_purge_confirm", "Press again to delete it for good");
      return;
    }
    void guard(
      (async () => {
        ctx.setBusy(true);
        await call(user, "POST", "/v1/me/deleted/purge", body);
        ctx.showOk(T("del_purged", "Deleted. Only payment records and any paid time left are kept."));
        await refresh(user);
      })(),
    );
  });
  actions.append(restore, purge);
  box.append(actions);
  return box;
}

async function refresh(user) {
  viewFor = null;
  await paintDeletion(user);
}

async function findByCode() {
  const user = ctx.currentUser();
  const code = $("del-recovery-code")?.value?.trim() || "";
  if (!user || !code) return;
  ctx.showError("");
  ctx.setBusy(true);
  const item = await call(user, "POST", "/v1/me/deleted/find", { recovery_code: code });
  const list = $("kept-list");
  if (list) {
    list.replaceChildren(keptItem(user, item, code));
    $("card-kept").hidden = false;
  }
}

function keepDays() {
  const keep = document.querySelector('input[name="del-keep"]:checked')?.value === "keep";
  if (!keep) return 0;
  return Number($("del-keep-days")?.value || 0);
}

function paintDeleteCard(user, view) {
  const { T, M, dateText } = ctx;
  const card = $("card-delete");
  if (!card) return;
  const shopsBox = $("del-shops");
  if (shopsBox) {
    shopsBox.replaceChildren();
    if ((view.shops || []).length) {
      const intro = document.createElement("p");
      intro.className = "auth-hint";
      intro.textContent = T("del_shops_intro", "Shops on this account:");
      const ul = document.createElement("ul");
      ul.className = "kept-shops";
      for (const shop of view.shops) {
        const li = document.createElement("li");
        const name = shop.display_name || T("del_shop_unnamed", "Shop");
        li.textContent = shop.paid_until
          ? M("del_shop_paid", "{name}: paid until {date}", { name, date: dateText(shop.paid_until) })
          : name;
        ul.append(li);
      }
      shopsBox.append(intro, ul);
    }
  }
  const select = $("del-keep-days");
  if (select) {
    const max = Number(view.max_keep_days || 0);
    select.replaceChildren();
    const days = KEEP_CHOICES.filter((d) => d < max);
    days.push(max);
    for (const d of days) {
      const opt = document.createElement("option");
      opt.value = String(d);
      opt.textContent =
        d === max && view.paid_until
          ? M("del_keep_until_paid", "Until my paid year ends ({date})", { date: dateText(view.max_keep_until) })
          : M("del_keep_days", "{n} days", { n: d });
      select.append(opt);
    }
  }
  $("del-no-email").hidden = !!(view.email && view.email_verified);
  card.hidden = false;
  paintKeepChoice();
  void paintFreshness(user);
}

function paintKeepChoice() {
  const { M, T, dateText } = ctx;
  const keep = document.querySelector('input[name="del-keep"]:checked')?.value === "keep";
  const wrap = $("del-keep-wrap");
  if (wrap) wrap.hidden = !keep;
  const note = $("del-keep-note");
  if (note && keep) {
    const until = new Date(Date.now() + keepDays() * 86400000).toISOString();
    note.textContent = M(
      "del_keep_note",
      "Kept locked until {date}, then deleted for good. To get it back, create an account with the same email and confirm it, or use the recovery code.",
      { date: dateText(until) },
    );
  }
  const btn = $("btn-delete");
  if (btn) {
    btn.textContent = keep
      ? T("del_button_keep", "Delete my account, keep the data")
      : T("del_button", "Delete my account");
  }
}

/** The sign-in must be fresh: older ones ask to sign in again first. */
async function paintFreshness(user) {
  const fresh = await isFresh(user);
  if ($("del-fresh")) $("del-fresh").hidden = fresh;
  if ($("form-delete")) $("form-delete").hidden = !fresh;
}

async function isFresh(user) {
  try {
    const info = await user.getIdTokenResult();
    const at = Date.parse(info.authTime);
    return Number.isFinite(at) && Date.now() - at < FRESH_MS;
  } catch {
    return false;
  }
}

async function deleteAccount() {
  const { T, M, dateText } = ctx;
  const user = ctx.currentUser();
  if (!user) return;
  ctx.showError("");
  ctx.showOk("");
  if (($("del-confirm")?.value || "").trim() !== "DELETE") {
    ctx.showError(T("del_err_type_delete", "Type DELETE (in capital letters) to confirm."));
    return;
  }
  if (!(await isFresh(user))) {
    await paintFreshness(user);
    ctx.showError(T("del_err_sign_in_again", "To confirm it is you, sign in again just before deleting."));
    return;
  }
  ctx.setBusy(true);
  const done = await call(user, "POST", "/v1/me/delete", { confirm: "DELETE", keep_days: keepDays() });
  viewFor = "done";
  const parts = [
    done.data_kept_until
      ? M("del_done_kept", "Your shops' cloud data is kept, locked, until {date}. Then it is deleted for good.", {
          date: dateText(done.data_kept_until),
        })
      : T("del_done_now", "Your shops' cloud data is deleted."),
  ];
  if (done.paid_until) {
    parts.push(
      M("del_done_paid", "Paid cloud time runs until {date}. Until then you can take it back for the same shop.", {
        date: dateText(done.paid_until),
      }),
    );
  }
  parts.push(T("del_done_device", "The shop on your own devices is not touched."));
  $("deleted-summary").textContent = parts.join(" ");
  const codeWrap = $("deleted-code-wrap");
  if (codeWrap) {
    codeWrap.hidden = !done.recovery_code;
    $("deleted-code").textContent = done.recovery_code || "";
  }
  $("card-delete").hidden = true;
  $("card-kept").hidden = true;
  $("card-code").hidden = true;
  $("card-deleted").hidden = false;
  await removeSignIn(user);
}

/** The cloud has closed the account; now the sign-in itself goes. */
async function removeSignIn(user) {
  try {
    await deleteUser(user);
    ctx.showOk(ctx.T("del_signin_removed", "Your account and its sign-in are deleted."));
  } catch (err) {
    console.warn("delete sign-in:", err?.code || err);
    ctx.showError(
      ctx.T(
        "del_signin_left",
        "Your account is closed, but its sign-in could not be removed. Sign in again on this page and press Finish deleting.",
      ),
    );
  }
}

/** A sign-in left from an earlier deletion: close its (empty) account and
 * remove it. */
async function finishDeleting() {
  const user = ctx.currentUser();
  if (!user) return;
  ctx.showError("");
  if (!(await isFresh(user))) {
    ctx.showError(ctx.T("del_err_sign_in_again", "To confirm it is you, sign in again just before deleting."));
    await ctx.signOutForFresh();
    return;
  }
  ctx.setBusy(true);
  await call(user, "POST", "/v1/me/delete", { confirm: "DELETE", keep_days: 0 });
  viewFor = "done";
  $("card-unfinished").hidden = true;
  $("card-kept").hidden = true;
  $("card-code").hidden = true;
  await removeSignIn(user);
}

export function lastDeletionView() {
  return lastView;
}
