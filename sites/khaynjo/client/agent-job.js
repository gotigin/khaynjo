// The agent's private page for one onsite job: khaynjo.com/agent-job#t=<token>
// (cloud: services/khaynjo-cloud/src/onsite.rs). No sign-in: agents are not
// customers of the website (CLOUD_PLANS §2.5). The token is in the address's
// fragment, which the browser never sends to any server; this page sends it
// to the cloud in a request body only.
//
// The agent sees the customer's request and contact, writes the quote
// (work, travel, other, support days, all before tax), sees what they
// receive after Gotigin's share and in which parts, and marks the work done.
// What the customer and the agent typed is shown as text, never translated.
import { CLOUD_API_BASE } from "./site-env.js";

const $ = (id) => document.getElementById(id);
const T = (key, english) => (window.siteT ? window.siteT(key, english) : english);

let token = "";
let job = null;

function fill(text, values = {}) {
  let out = text;
  for (const [hole, value] of Object.entries(values)) out = out.split(`{${hole}}`).join(String(value));
  return out;
}

function rupees(paise) {
  const n = Number(paise || 0) / 100;
  try {
    return new Intl.NumberFormat("en-IN", { style: "currency", currency: "INR", maximumFractionDigits: n % 1 === 0 ? 0 : 2 }).format(n);
  } catch {
    return `₹${n}`;
  }
}

// A day in the page's language; "" when there is none or it does not parse.
function day(iso) {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  try {
    return d.toLocaleDateString(document.documentElement.lang || undefined, { day: "numeric", month: "short", year: "numeric" });
  } catch {
    return d.toISOString().slice(0, 10);
  }
}

function show(id, text) {
  const e = $(id);
  if (!e) return;
  e.textContent = text || "";
  e.hidden = !text;
}

function refusalText(code) {
  switch (code) {
    case "agent_link_invalid":
      return T("agent_err_link", "This link does not open a job. It may have been replaced by a newer one: use the link in Gotigin's latest email.");
    case "quote_invalid":
      return T("agent_err_quote2", "Check the amounts: none may be below 0, the total must be above 0, and support at most 45 days.");
    case "quote_over_max":
      return overMaxText();
    case "job_state":
      return T("onsite_err_state", "This step is no longer possible. The page now shows where the job is.");
    default:
      return T("onsite_err_generic", "That did not work. Try again in a few minutes.");
  }
}

async function call(path, body) {
  const res = await fetch(`${CLOUD_API_BASE}${path}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ token, ...body }),
  });
  const got = await res.json().catch(() => ({}));
  if (!res.ok) throw Object.assign(new Error(got.error || `HTTP ${res.status}`), { code: got.code || "" });
  return got.job;
}

async function guard(promise, okText) {
  show("auth-error", "");
  show("auth-ok", "");
  try {
    job = await promise;
    paint();
    if (okText) show("auth-ok", okText);
  } catch (err) {
    console.warn("agent job:", err?.message || err);
    show("auth-error", refusalText(err?.code));
    if (err?.code === "job_state") void guard(call("/v1/onsite/agent/view", {}));
  }
}

function statusText(j) {
  switch (j.status) {
    case "requested":
      return T("agent_st_requested", "Talk to the customer, agree the price, and send your quote.");
    case "quoted":
      return T("agent_st_quoted", "Quote sent. Gotigin is checking it; you can still change it until then.");
    case "approved":
      return T("agent_st_approved", "Gotigin approved your quote. Wait for the customer to pay before you start.");
    case "paid":
      return T("agent_st_paid", "The customer has paid Gotigin. Go ahead with the work.");
    case "done":
      return T("agent_st_done", "Work marked done. Waiting for the customer to confirm the shop is running.");
    case "running":
      return T("agent_st_running", "The shop is running. Support continues until the support days end.");
    case "complaint":
      return T("agent_st_complaint", "The customer has complained. Your payments not yet made are on hold while Gotigin looks into it.");
    case "refunded":
      return T("agent_st_refunded", "Closed with a refund to the customer.");
    case "closed":
      return T("agent_st_closed", "Finished: every part is paid.");
    case "cancelled":
      return T("agent_st_cancelled", "The customer cancelled this request.");
    case "declined":
      return T("agent_st_declined", "You declined this job.");
    default:
      return j.status || "";
  }
}

/** Rupees typed → paise. Empty = 0. */
function paiseOf(id) {
  const v = Number(($(id)?.value || "0").replace(",", "."));
  return Number.isFinite(v) ? Math.round(v * 100) : NaN;
}

/** Gotigin keeps share% of the whole total; the rest is the agent's in parts. */
// The most this job's quote may total (₹10,000 unless Gotigin allowed more).
function maxPaise() {
  const m = Number(job?.rules?.max_total_paise);
  return Number.isFinite(m) && m > 0 ? m : 0;
}

function overMaxText() {
  return fill(
    T("agent_err_over_max", "The total is above {max}. Agree a lower price with the customer, or ask Gotigin to allow more for this job."),
    { max: rupees(maxPaise()) }
  );
}

function preview() {
  const out = $("agent-preview");
  if (!out || !job) return;
  const total = paiseOf("agent-work") + paiseOf("agent-travel") + paiseOf("agent-other");
  if (!Number.isFinite(total) || total <= 0) {
    out.textContent = "";
    return;
  }
  if (maxPaise() && total > maxPaise()) {
    out.textContent = overMaxText();
    return;
  }
  // The job's own share (or this agent's), as the cloud says; never assumed.
  const share = Number(job.gotigin_share_percent ?? job.rules?.share_percent ?? 25);
  const gotigin = Math.round((total * share) / 100);
  const agent = total - gotigin;
  out.textContent = fill(
    T("agent_preview", "Total {total} before tax. Gotigin keeps {share}% ({gotigin}). You receive {agent}, in parts."),
    { total: rupees(total), share, gotigin: rupees(gotigin), agent: rupees(agent) }
  );
}

function partText(p) {
  // The plan agreed with this agent: each part waits for the payment or
  // for "the shop is running", and some days after that.
  const days = Number(p.days) || 0;
  let when;
  if (p.after === "paid") {
    when = days
      ? fill(T("agent_part_paid_days", "{days} days after the customer has paid"), { days })
      : T("agent_part_1", "when the customer has paid");
  } else if (days) {
    when = fill(T("agent_part_after", "{days} days after the shop is running, with no open complaint"), { days });
  } else {
    when = T("agent_part_2", "when the shop is running");
  }
  const status = {
    due: T("agent_ps_due", "due now"),
    waiting: T("agent_ps_waiting", "not yet due"),
    held: T("agent_ps_held", "on hold (complaint)"),
    paid: T("agent_ps_paid", "paid"),
    refunded: T("agent_ps_refunded", "refunded to the customer"),
    reclaim: T("agent_ps_reclaim", "to pay back to Gotigin"),
    recovered: T("agent_ps_recovered", "paid back"),
  }[p.status];
  const base = fill(T("agent_part_line", "{percent}% · {amount} · {when}"), { percent: p.percent, amount: rupees(p.amount_paise), when });
  const on = p.status === "waiting" ? day(p.due_at) : "";
  const tail = on ? fill(T("agent_ps_due_on", "due on {date}"), { date: on }) : status;
  return tail ? `${base} · ${tail}` : base;
}

function paint() {
  if (!job) return;
  $("agent-loading").hidden = true;
  $("agent-job").hidden = false;
  $("agent-job-heading").textContent = fill(T("onsite_job_ref", "Job {ref}"), { ref: job.job_ref });
  $("agent-status").textContent = statusText(job);
  // The customer's own text.
  $("agent-customer").textContent = job.contact_name || "—";
  $("agent-phone").textContent = job.contact_phone || "—";
  $("agent-place").textContent = job.place || "—";
  $("agent-needs").textContent = job.needs || "";
  show("agent-last-note", job.last_note ? fill(T("onsite_note", "Note: {note}"), { note: job.last_note }) : "");

  const can = job.can || {};
  $("agent-quote-card").hidden = !can.quote;
  if (can.quote && job.quote && !$("form-agent-quote").dataset.filled) {
    $("agent-work").value = String((job.quote.work_paise || 0) / 100);
    $("agent-travel").value = String((job.quote.travel_paise || 0) / 100);
    $("agent-other").value = String((job.quote.other_paise || 0) / 100);
    $("agent-support-days").value = String(job.quote.support_days ?? "");
    $("agent-note").value = job.quote.note || "";
    $("form-agent-quote").dataset.filled = "1";
  }
  const max = job.rules?.max_support_days ?? 45;
  $("agent-support-days").max = String(max);
  const most = maxPaise();
  $("agent-max").textContent = most ? fill(T("agent_quote_max", "The total may be at most {max} before tax, travel included."), { max: rupees(most) }) : "";
  $("agent-max").hidden = !most;
  preview();

  const parts = Array.isArray(job.parts) ? job.parts : [];
  $("agent-pay-card").hidden = job.agent_paise == null;
  if (job.agent_paise != null) {
    $("agent-pay-total").textContent = fill(
      T("agent_pay_total", "Total {total} before tax. Gotigin keeps {share}%. You receive {agent}."),
      { total: rupees(job.quote?.total_paise), share: job.gotigin_share_percent, agent: rupees(job.agent_paise) }
    );
    const list = $("agent-parts");
    list.replaceChildren();
    parts.forEach((p) => {
      const li = document.createElement("li");
      li.textContent = partText(p);
      list.append(li);
    });
  }
  $("agent-done-card").hidden = !can.done;
}

function wire() {
  const m = /(?:^|[#&])t=([0-9a-f]{64})/.exec(location.hash || "");
  token = m ? m[1] : "";
  if (!token) {
    $("agent-loading").hidden = true;
    show("auth-error", refusalText("agent_link_invalid"));
    return;
  }
  for (const id of ["agent-work", "agent-travel", "agent-other"]) $(id)?.addEventListener("input", preview);
  $("form-agent-quote")?.addEventListener("submit", (e) => {
    e.preventDefault();
    const body = {
      work_paise: paiseOf("agent-work"),
      travel_paise: paiseOf("agent-travel"),
      other_paise: paiseOf("agent-other"),
      support_days: Number($("agent-support-days")?.value || "-1"),
      note: ($("agent-note")?.value || "").trim(),
    };
    const total = body.work_paise + body.travel_paise + body.other_paise;
    if (maxPaise() && total > maxPaise()) {
      show("auth-ok", "");
      show("auth-error", overMaxText());
      return;
    }
    void guard(call("/v1/onsite/agent/quote", body), T("agent_quote_sent", "Quote sent to Gotigin."));
  });
  $("btn-agent-decline")?.addEventListener("click", () => {
    void guard(call("/v1/onsite/agent/decline", { note: ($("agent-note")?.value || "").trim() }));
  });
  $("btn-agent-done")?.addEventListener("click", () => {
    void guard(call("/v1/onsite/agent/done", { note: ($("agent-done-note")?.value || "").trim() }), T("agent_done_sent", "Thank you. The customer has been asked to confirm."));
  });
  window.addEventListener("site:i18n", paint);
  void guard(call("/v1/onsite/agent/view", {})).then(() => {
    if (!job) $("agent-loading").hidden = true;
  });
}

wire();
