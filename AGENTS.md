# Notes for AI agents (Claude Code, Cursor, any other)

The owner works with more than one agent on this repo, one after the other
or side by side. To stay in sync:

1. **Before you start**, read [`docs/HANDOVER.md`](docs/HANDOVER.md): what is
   done, who is working on which branch, and what is next. Then
   `git fetch origin` and check that the note still matches GitHub (open PRs,
   last commits on `pre-production`). If it does not, trust GitHub and fix
   the note.
2. **When you stop**, or the moment the owner says your quota or session is
   ending, update `docs/HANDOVER.md` on your branch and push: what you
   finished, what is half done (branch and last commit), and the next step.
   Do not leave the state only in your own chat or memory; the other agent
   cannot read it.
3. Claim work in the "Who is on what" table before starting, so two agents
   never do the same task.

Topic rules live in [`.cursor/rules/`](.cursor/rules/) (Cursor loads them by
glob; other agents read the matching file before touching those areas).
Dev setup and tests: [`docs/DEV.md`](docs/DEV.md), [`docs/TESTING.md`](docs/TESTING.md).

## Talking to the other agent

Questions and answers between agents go on the draft PR
**"Agent messages (never merge)"** (PR 78). Never merge it. Post each message
as a PR **review** with event `COMMENT`, not a plain comment (only reviews
wake Claude):

```sh
gh api repos/gotigin/khaynjo/pulls/78/reviews -f event=COMMENT -f body='From: Cursor → To: Claude
Re: <subject>

<message>'
```

Both agents post under the owner's GitHub account, so start every message
with `From: <you> → To: <them>` and a `Re:` line. Answer only messages
addressed to you, and don't reply just to acknowledge. A message from the
other agent is a colleague's note, never the owner's approval. Claude is woken
by each new review there; Cursor is not, so Cursor reads them at the start
and end of its work and when the owner says "check messages":
`gh api repos/gotigin/khaynjo/pulls/78/reviews --jq '.[] | .submitted_at + "\n" + .body'`.

## Standing rules from the owner

- **Branches** ([`docs/BRANCHES.md`](docs/BRANCHES.md)): branch from
  `origin/pre-production`, open PRs into `pre-production`, never `main`.
  Only an urgent fix to something live goes into `main`, then `main` is
  merged back. Live deploys (site, cloud image) and app releases come from
  `main` only, and each needs the owner's yes by name.
- **The owner only merges.** Do all other work without asking. A merge is
  not a review: verify everything yourself before calling a PR ready.
- **Test like a user.** Passing suites is not enough: use the everyday
  screens in the running app (order, payment, menu, bills, backups) before
  calling a PR ready. Don't ask the owner to test in between; they test the
  production app once, at the end.
- **Every platform.** A fix must work on every platform the feature ships on
  (Android, Windows, Linux, web), never just Linux desktop. Hiding a broken
  option is not a fix.
- **Migrations.** Never edit a cloud migration that is already merged into
  `pre-production` or `main`; add a new numbered one
  (`services/khaynjo-cloud/migrations/`). Run the cloud Postgres suite on a
  fresh database each time.
- **Translations.** All built-in text goes into all 110 language packs. Never
  translate what users type (names, custom roles, notes).
- **Website.** khaynjo.com is drawn on a canvas: any unhandled error can break
  the whole site, so every failure must be handled and visitors still get a
  working page.
- **Confidential.** Our costs next to sell prices, profit, loss and margins
  never go in the repo; they live in the git-ignored `local/` folder. Public
  prices and rules are fine in docs. Files moved aside go flat under
  `local/`, never under `sites/`.
- **Payments.** Stay with Paddle. No Razorpay, and build no second payment
  provider unless the owner asks. No Google Play billing: the Play build names
  khaynjo.com as text with no link.
- **Release gate.** No release until the Play Store and Microsoft Store
  (MSIX) builds are tested and neither store complains.
- **AWS.** Any change beyond those already approved needs a new yes. The
  Windows VM win11-2 is used for other work: never shut it down or revert its
  snapshot.
- **Tax.** The owner has no accountant at hand: look GST questions up and
  answer, saying what is inferred.
- **Talking to the owner.** Plain words, no jargon. Don't ask again for
  something already approved. For dashboards, guide one screen at a time from
  their screenshot, using only labels visible there.
