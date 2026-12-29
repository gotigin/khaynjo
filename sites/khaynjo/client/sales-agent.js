// "Your shops": the sales agent of a shop's first cloud year, when the
// customer forgot the agent's id at checkout (owner, 2026-12-29). Within
// the cloud's window (30 days of paying) the owner adds it here; after that
// Gotigin adds it on request. Only the agent who SOLD the year: onsite help
// from an agent has its own card and can be asked for at any time.
//
// Every failure is caught here: a shop line without this block is still a
// working page.

const T = (key, english) => (window.siteT ? window.siteT(key, english) : english);

/** `{ books_id → state }` from `GET /v1/sales-agent`; `{}` if it could not
 * be read (the shop lines then show nothing about agents). */
export async function readSalesAgentStates(apiBase, idToken) {
  try {
    const res = await fetch(`${apiBase}/v1/sales-agent`, {
      headers: { Authorization: `Bearer ${idToken}` },
    });
    if (!res.ok) return {};
    const body = await res.json();
    const out = {};
    for (const s of Array.isArray(body?.shops) ? body.shops : []) {
      if (s && typeof s.books_id === "string") out[s.books_id.toLowerCase()] = s;
    }
    return out;
  } catch (err) {
    console.warn("sales agent:", err?.message || err);
    return {};
  }
}

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
}

/** The day a date-time falls on, in the visitor's own calendar words. */
function dayOf(iso) {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return String(iso || "").slice(0, 10);
  try {
    return d.toLocaleDateString(document.documentElement.lang || undefined, {
      year: "numeric",
      month: "long",
      day: "numeric",
    });
  } catch {
    return d.toISOString().slice(0, 10);
  }
}

/** What the person reads for a refusal code of `POST /v1/sales-agent`. */
function refusalText(code, mail) {
  switch (code) {
    case "agent_not_found":
      return T("acct_agent_not_found", "No active agent with that id.");
    case "agent_role_not_allowed":
      return T(
        "acct_sales_agent_not_sales",
        "This agent does not sell cloud years. Check the agent id with them."
      );
    case "sales_agent_recorded":
      return T("acct_sales_agent_already", "This shop's sales agent is already recorded.");
    case "sales_agent_too_late":
      return askSupportText(mail);
    default:
      return T("acct_sales_agent_failed", "The agent could not be added. Try again in a few minutes.");
  }
}

function askSupportText(mail) {
  return T(
    "acct_sales_agent_ask_support",
    "Forgot the sales agent's id when you paid? Write to {mail} with your shop id and the agent's id, and Gotigin will add it."
  ).replace("{mail}", mail);
}

/**
 * The block under one shop line, or null when there is nothing to say.
 * `getToken()` gives a fresh id token; `onAdded()` repaints the shops.
 */
export function salesAgentBlock({ booksId, state, apiBase, getToken, mail, onAdded }) {
  if (!state || typeof state.state !== "string") return null;
  const box = el("div", "sales-agent-box");
  switch (state.state) {
    case "recorded": {
      // The agent's name is Gotigin's record of a person: text only.
      const line = el("span", "sales-agent-line");
      line.textContent = T("acct_sales_agent_recorded", "Sales agent: {name} ({id})")
        .replace("{name}", String(state.display_name || "").trim() || String(state.agent_id || ""))
        .replace("{id}", String(state.agent_id || ""));
      box.append(line);
      return box;
    }
    case "ask_support":
      box.append(el("span", "sales-agent-line", askSupportText(mail)));
      box.append(el("span", "sales-agent-note", onsiteNote()));
      return box;
    case "can_add":
      break;
    default:
      return null;
  }
  box.append(
    el(
      "span",
      "sales-agent-line",
      T(
        "acct_sales_agent_can_add",
        "Forgot the sales agent's id when you paid? You can add it here until {date}."
      ).replace("{date}", dayOf(state.until))
    )
  );
  const row = el("div", "agent-id-row");
  const input = el("input");
  input.type = "text";
  input.autocomplete = "off";
  input.spellcheck = false;
  input.maxLength = 64;
  input.id = `sales-agent-${booksId}`;
  const label = el("label", "visually-hidden", T("acct_agent_id", "Agent id"));
  label.htmlFor = input.id;
  input.placeholder = T("acct_agent_id", "Agent id");
  const btn = el("button", "btn btn-ghost", T("acct_sales_agent_add", "Add sales agent"));
  btn.type = "button";
  row.append(label, input, btn);
  const msg = el("p", "auth-hint sales-agent-msg");
  msg.hidden = true;
  const say = (text, bad) => {
    msg.textContent = text;
    msg.hidden = !text;
    msg.classList.toggle("is-bad", !!bad);
  };
  const send = async () => {
    const agentId = input.value.trim();
    if (!agentId) {
      say(T("acct_agent_not_found", "No active agent with that id."), true);
      input.focus();
      return;
    }
    btn.disabled = true;
    input.disabled = true;
    say("", false);
    try {
      const res = await fetch(`${apiBase}/v1/sales-agent`, {
        method: "POST",
        headers: { Authorization: `Bearer ${await getToken()}`, "Content-Type": "application/json" },
        body: JSON.stringify({ books_id: booksId, agent_id: agentId }),
      });
      const body = await res.json().catch(() => ({}));
      if (!res.ok) {
        say(refusalText(typeof body?.code === "string" ? body.code : "", mail), true);
        btn.disabled = false;
        input.disabled = false;
        if (body?.code === "sales_agent_recorded" || body?.code === "sales_agent_too_late") {
          Promise.resolve(onAdded?.()).catch(() => {});
        }
        return;
      }
      say(T("acct_sales_agent_added", "Sales agent added. Thank you."), false);
      Promise.resolve(onAdded?.()).catch(() => {});
    } catch (err) {
      console.warn("sales agent:", err?.message || err);
      say(T("acct_sales_agent_failed", "The agent could not be added. Try again in a few minutes."), true);
      btn.disabled = false;
      input.disabled = false;
    }
  };
  btn.addEventListener("click", () => void send());
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      void send();
    }
  });
  box.append(row, msg, el("span", "sales-agent-note", onsiteNote()));
  return box;
}

function onsiteNote() {
  return T(
    "acct_sales_agent_onsite_note",
    "This is only for the agent who sold you the cloud year. Onsite help from an agent has no time limit: ask for it any time on the card \u201c{card}\u201d."
  ).replace("{card}", T("onsite_heading", "Onsite help from an agent"));
}
