// Onsite help from an agent, on khaynjo.com/account (owner decisions
// 2026-12-24/25; cloud: services/khaynjo-cloud/src/onsite.rs).
//
// Any signed-in customer, with or without a shop or a cloud year, asks an
// agent for onsite help. The agent quotes on their own private page
// (/agent-job), Gotigin checks the quote, and only then does the customer
// see it and pay Gotigin through Paddle. After the visit the customer says
// "My shop is running" or "I'm not satisfied". How the total is split
// between Gotigin and the agent is not shown here.
//
// What the customer and the agent typed (names, address, needs, notes) is
// their own text: always set as text, never translated.

const $ = (id) => document.getElementById(id);

let ctx = null;
let lastJobs = [];
let lastShops = [];

/** `api`, `T`, `showError`, `showOk`, `setBusy`, `dateText`, `currentUser`,
 * `billingConfig(user)`, `openPaddle(transactionId, cfg, handler)` come
 * from account-app.js. */
export function initOnsite(context) {
  ctx = context;
  $("btn-onsite-new")?.addEventListener("click", () => showForm(true));
  $("btn-onsite-cancel-form")?.addEventListener("click", () => showForm(false));
  $("form-onsite")?.addEventListener("submit", (e) => {
    e.preventDefault();
    void guard(sendRequest());
  });
  window.addEventListener("site:i18n", () => {
    paintShopChoice(lastShops);
    paintJobs(lastJobs);
  });
}

/** Fill `{hole}`s in an already translated text. */
function fill(text, values = {}) {
  let out = text;
  for (const [hole, value] of Object.entries(values)) out = out.split(`{${hole}}`).join(String(value));
  return out;
}

function T(key, english) {
  return ctx ? ctx.T(key, english) : english;
}

/** ₹ before tax, Indian grouping. */
export function rupees(paise) {
  const n = Number(paise || 0) / 100;
  try {
    return new Intl.NumberFormat("en-IN", {
      style: "currency",
      currency: "INR",
      maximumFractionDigits: n % 1 === 0 ? 0 : 2,
    }).format(n);
  } catch {
    return `₹${n}`;
  }
}

/** A cloud refusal's code → the words the customer reads. */
function refusalText(code) {
  switch (code) {
    case "agent_not_found":
      return T("acct_agent_not_found", "No active agent with that id.");
    case "agent_not_onsite":
      return T("onsite_err_not_onsite", "This agent does not take onsite jobs. Check the agent id with them.");
    case "too_many_jobs":
      return T("onsite_err_too_many", "You already have 5 open requests. Finish or cancel one first.");
    case "job_state":
      return T("onsite_err_state", "This step is no longer possible. The page now shows where the job is.");
    case "bad_request":
      return T("onsite_err_fields", "Fill in every field.");
    case "amount_not_payable":
      return T("onsite_err_amount", "The payment service cannot take this amount. We have been told and will contact you about the quote.");
    case "provider_unavailable":
    case "billing_disabled":
      return T("onsite_err_pay_off", "Payments for onsite help are not open yet. Try again later.");
    default:
      return T("onsite_err_generic", "That did not work. Try again in a few minutes.");
  }
}

async function call(method, path, body) {
  const user = ctx.currentUser();
  if (!user) throw Object.assign(new Error("signed out"), { code: "unauthorized" });
  const res = await fetch(`${ctx.api}${path}`, {
    method,
    headers: {
      Authorization: `Bearer ${await user.getIdToken()}`,
      ...(body ? { "Content-Type": "application/json" } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
  });
  const got = await res.json().catch(() => ({}));
  if (!res.ok) throw Object.assign(new Error(got.error || `HTTP ${res.status}`), { code: got.code || `http_${res.status}` });
  return got;
}

async function guard(promise) {
  ctx.showError("");
  try {
    await promise;
  } catch (err) {
    console.warn("onsite:", err?.message || err);
    ctx.showOk("");
    ctx.showError(refusalText(err?.code || err?.cloudCode));
    if (err?.code === "job_state") void refresh();
  } finally {
    ctx.setBusy(false);
  }
}

function showForm(open) {
  const form = $("form-onsite");
  if (!form) return;
  form.hidden = !open;
  if ($("btn-onsite-new")) $("btn-onsite-new").hidden = open;
  if (open) $("onsite-agent-id")?.focus();
}

/** The shop choice: no shop yet, or one of the account's shops. */
function paintShopChoice(shops) {
  const select = $("onsite-shop");
  if (!select) return;
  const picked = select.value;
  select.replaceChildren();
  const none = document.createElement("option");
  none.value = "";
  none.textContent = T("onsite_no_shop_yet", "No shop yet, or not in this list");
  select.append(none);
  for (const shop of shops) {
    const o = document.createElement("option");
    o.value = shop.id;
    // A shop's name is the owner's own text.
    o.textContent = shop.label || shop.id;
    select.append(o);
  }
  select.value = shops.some((s) => s.id === picked) ? picked : shops.length === 1 ? shops[0].id : "";
}

/** After sign-in: the account's shops (`[{id, label}]`) and its jobs. */
export async function paintOnsite(user, shops) {
  const card = $("card-onsite");
  if (!card || !ctx) return;
  if (!user) {
    card.hidden = true;
    lastJobs = [];
    return;
  }
  lastShops = Array.isArray(shops) ? shops : [];
  paintShopChoice(lastShops);
  try {
    await refresh();
    card.hidden = false;
  } catch (err) {
    // The cloud is not reachable or has no onsite jobs yet: the rest of
    // the page works without this card.
    console.warn("onsite list:", err?.message || err);
    card.hidden = true;
  }
}

async function refresh() {
  const got = await call("GET", "/v1/onsite/jobs");
  lastJobs = Array.isArray(got.jobs) ? got.jobs : [];
  paintJobs(lastJobs);
}

async function sendRequest() {
  const val = (id) => ($(id)?.value || "").trim();
  const body = {
    agent_id: val("onsite-agent-id"),
    contact_name: val("onsite-name"),
    contact_phone: val("onsite-phone"),
    place: val("onsite-place"),
    needs: val("onsite-needs"),
    books_id: val("onsite-shop") || null,
  };
  if (!body.agent_id || !body.contact_name || !body.contact_phone || !body.place || !body.needs) {
    ctx.showError(T("onsite_err_fields", "Fill in every field."));
    return;
  }
  ctx.setBusy(true);
  await call("POST", "/v1/onsite/jobs", body);
  for (const id of ["onsite-agent-id", "onsite-needs"]) if ($(id)) $(id).value = "";
  showForm(false);
  ctx.showOk(T("onsite_sent", "Request sent. The agent gets an email and sends you a quote here."));
  await refresh();
}

/** One line of what the job is doing now. */
function statusText(job) {
  const agent = job.agent?.display_name || job.agent?.agent_id || "";
  switch (job.status) {
    case "requested":
      return fill(T("onsite_st_requested", "Waiting for {agent} to send a quote."), { agent });
    case "quoted":
      return fill(T("onsite_st_quoted", "{agent} sent a quote. Gotigin is checking it."), { agent });
    case "approved":
      return T("onsite_st_approved", "Your quote is ready. Pay Gotigin to confirm the job.");
    case "paid":
      return fill(T("onsite_st_paid", "Paid. {agent} will come and do the work."), { agent });
    case "done":
      return fill(
        T("onsite_st_done", "{agent} says the work is done. Is your shop running? If you do not answer by {date}, we take it that it is."),
        { agent, date: ctx.dateText(job.running_auto_at) }
      );
    case "running":
      return fill(T("onsite_st_running", "Your shop is running. Support from {agent} until {date}."), {
        agent,
        date: ctx.dateText(job.support_ends_at),
      });
    case "complaint":
      return T("onsite_st_complaint", "We received your complaint. The agent's payments not yet made are stopped, and we will contact you.");
    case "refunded":
      return fill(T("onsite_st_refunded", "Closed with a refund of {amount} before tax (the tax on it comes back too)."), {
        amount: rupees(job.refund_paise),
      });
    case "closed":
      return T("onsite_st_closed", "Finished.");
    case "cancelled":
      return T("onsite_st_cancelled", "Cancelled.");
    case "declined":
      return fill(T("onsite_st_declined", "{agent} could not take this job. Nothing was paid."), { agent });
    default:
      return job.status || "";
  }
}

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
}

function button(label, cls, onClick) {
  const b = el("button", `btn ${cls}`, label);
  b.type = "button";
  b.addEventListener("click", onClick);
  return b;
}

function paintJobs(jobs) {
  const list = $("onsite-list");
  if (!list) return;
  list.replaceChildren();
  for (const job of jobs) list.append(jobCard(job));
}

function jobCard(job) {
  const card = el("div", "onsite-job");
  const head = el("div", "onsite-job-head");
  head.append(el("strong", null, fill(T("onsite_job_ref", "Job {ref}"), { ref: job.job_ref })));
  head.append(el("span", null, ` · ${job.agent?.display_name || job.agent?.agent_id || ""}`));
  card.append(head);
  card.append(el("p", "auth-hint onsite-status", statusText(job)));
  // What they asked for: their own text.
  card.append(el("p", "onsite-needs", job.needs || ""));
  if (job.last_note && ["requested", "approved", "cancelled", "declined"].includes(job.status)) {
    card.append(el("p", "auth-hint", fill(T("onsite_note", "Note: {note}"), { note: job.last_note })));
  }
  if (job.quote) card.append(quoteBlock(job.quote));
  if (job.status === "refunded" || job.status === "closed") return card;

  const can = job.can || {};
  const actions = el("div", "auth-actions");
  if (can.pay) {
    actions.append(
      button(fill(T("onsite_pay", "Pay {amount} + tax"), { amount: rupees(job.quote?.total_paise) }), "btn-primary", () =>
        void guard(pay(job))
      )
    );
  }
  if (can.running) {
    actions.append(button(T("onsite_running", "My shop is running"), "btn-primary", () => void guard(post(job, "running"))));
  }
  if (can.requote) {
    actions.append(button(T("onsite_requote", "Ask for a new quote"), "btn-ghost", () => void guard(post(job, "requote", {}))));
  }
  if (can.cancel) {
    actions.append(button(T("onsite_cancel", "Cancel request"), "btn-ghost", () => void guard(post(job, "cancel", {}))));
  }
  if (can.complain) {
    actions.append(button(T("onsite_complain", "I'm not satisfied"), "btn-danger", () => showComplaint(card, job)));
  }
  if (actions.childElementCount) card.append(actions);
  if (can.pay) {
    card.append(
      el(
        "p",
        "auth-hint",
        T(
          "onsite_pay_rule4",
          "You pay Gotigin, not the agent. If you are not satisfied, the part not yet paid to the agent is refunded to you. If the agent never comes, we send another agent or refund everything."
        )
      )
    );
    card.append(el("p", "auth-hint", T("pay_gst_hint_onsite", "Buying for a GST-registered business? Before you pay, open the order summary in the payment window (on a phone, tap “Show order summary” at the top), tap “Add GST number” under the GST line, and enter your GSTIN, business name and address.")));
  }
  return card;
}

function quoteBlock(q) {
  const box = el("div", "onsite-quote");
  const line = (label, paise) => {
    const row = el("div", "onsite-quote-row");
    row.append(el("span", null, label), el("span", null, rupees(paise)));
    return row;
  };
  box.append(line(T("onsite_q_work", "Work"), q.work_paise));
  box.append(line(T("onsite_q_travel", "Travel"), q.travel_paise));
  if (q.other_paise) box.append(line(T("onsite_q_other", "Other costs"), q.other_paise));
  const total = line(T("onsite_q_total", "Total before tax"), q.total_paise);
  total.classList.add("onsite-quote-total");
  box.append(total);
  box.append(
    el("p", "auth-hint", fill(T("onsite_q_support", "Includes {days} days of support after your shop is running."), { days: q.support_days ?? 0 }))
  );
  if (q.note) box.append(el("p", "auth-hint", fill(T("onsite_note", "Note: {note}"), { note: q.note })));
  return box;
}

function showComplaint(card, job) {
  if (card.querySelector("form")) return;
  const form = el("form", "onsite-complaint");
  const label = el("label", null, T("onsite_complain_what", "What went wrong?"));
  const text = el("textarea");
  text.rows = 3;
  text.maxLength = 2000;
  text.required = true;
  text.id = `onsite-complaint-${job.job_id}`;
  label.htmlFor = text.id;
  form.append(label, text);
  if (job.refundable_now_paise != null) {
    form.append(
      el(
        "p",
        "auth-hint",
        fill(
          T(
            "onsite_complain_rule2",
            "The agent's payments not yet made stop at once, and we look into it. If we refund, you get back the part not yet paid to the agent: {amount} before tax now. If the agent never came, we send another agent or refund everything."
          ),
          { amount: rupees(job.refundable_now_paise) }
        )
      )
    );
  }
  const actions = el("div", "auth-actions");
  const send = el("button", "btn btn-danger", T("onsite_complain_send", "Send complaint"));
  send.type = "submit";
  actions.append(send, button(T("acct_cancel", "Cancel"), "btn-ghost", () => form.remove()));
  form.append(actions);
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    const words = text.value.trim();
    if (!words) return;
    void guard(post(job, "complaint", { text: words }));
  });
  card.append(form);
  text.focus();
}

async function post(job, step, body) {
  ctx.setBusy(true);
  await call("POST", `/v1/onsite/jobs/${encodeURIComponent(job.job_id)}/${step}`, body || {});
  if (step === "complaint") ctx.showOk(T("onsite_complain_done", "Complaint sent. We will contact you."));
  await refresh();
}

async function pay(job) {
  ctx.setBusy(true);
  const user = ctx.currentUser();
  const cfg = await ctx.billingConfig(user);
  const started = await call("POST", `/v1/onsite/jobs/${encodeURIComponent(job.job_id)}/checkout`, {});
  if (started.provider === "mock") {
    // Local development only: no money moves.
    await call("POST", `/v1/onsite/jobs/${encodeURIComponent(job.job_id)}/sandbox/complete`);
    ctx.showOk(T("onsite_paid", "Payment received. The agent has been told to go ahead."));
    await refresh();
    return;
  }
  await ctx.openPaddle(started.transaction_id, cfg, (ev) => onPaddleEvent(job, started.transaction_id, ev));
}

/** Paddle's window for an onsite job: completed → confirm with the cloud. */
function onPaddleEvent(job, transactionId, ev) {
  const name = ev?.name || ev?.type || "";
  if (name === "checkout.completed") {
    ctx.showOk(T("onsite_paying", "Payment received. Confirming…"));
    void guard(
      (async () => {
        // The webhook may confirm it first; this is the same answer.
        await call("POST", `/v1/onsite/jobs/${encodeURIComponent(job.job_id)}/confirm`, { transaction_id: transactionId });
        ctx.showOk(T("onsite_paid", "Payment received. The agent has been told to go ahead."));
        await refresh();
      })()
    );
  } else if (name === "checkout.payment.failed" || name === "checkout.error" || name === "checkout.payment.rejected") {
    ctx.showError(T("onsite_pay_failed", "The payment did not go through, so no money was taken. You can try again with another card or method."));
    ctx.setBusy(false);
  } else if (name === "checkout.closed") {
    ctx.setBusy(false);
  }
}
