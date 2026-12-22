# Branches: pre-production and main

Owner's rule, set 2026-12-22. Read this before you start any work in this repo.

## The two branches

| Branch | What it holds | Who merges into it |
|---|---|---|
| `pre-production` | All new work: features, fixes, docs, tests. The app being made ready. | The owner merges each pull request. |
| `main` | What is live, or about to go live: khaynjo.com, Khaynjo Cloud, the published apps. | The owner only, when they call the app production ready, or for an urgent fix (below). |

## Where new work goes

1. Start a branch from `pre-production`:
   `git fetch origin pre-production && git switch -c <your-branch> origin/pre-production`
2. Open the pull request **into `pre-production`**, not `main`.
3. CI runs on that pull request and on every push to `pre-production`, the same as for `main`.
4. The owner merges it. Merging is not a review, so test it yourself first (suites,
   and the everyday screens in the running app).

Building and installing on your own PC for testing works from `pre-production`
(`apps/khaynjo/scripts/install-linux.sh`, `cargo khaynjo-dev`, `./khaynjo-dev`).

## Live things come from main only

Anything customers get is built from a `main` checkout:

- the website deploy (`sites/khaynjo/scripts/deploy-firebase.sh` refuses a real upload from any
  other branch; `--dry-run` works anywhere),
- the Khaynjo Cloud image pushed to AWS (`services/khaynjo-cloud/scripts/deploy-aws.md`),
- app releases on Play, Microsoft Store and AUR.

Every live deploy still needs the owner's yes by name, as before.

## When is it "production ready"?

The owner decides. Nobody else merges `pre-production` into `main`. Before asking
the owner, this list should be true (it comes from
[`PRODUCTION_READINESS.md`](PRODUCTION_READINESS.md) § 5 and what is still open):

- [ ] CI is green on `pre-production`, and the fast product cert passes on it
      (`./scripts/product-cert.sh --tier=fast`); the store cert passes on the release tree (A5).
- [ ] The cloud's unit and Postgres suites pass (C7).
- [ ] No open pull request into `pre-production` that is meant for this release.
- [ ] The owner has built and installed `pre-production` on their own devices and used
      the everyday screens with real data: order, payment, menu, bills, backups.
- [ ] Key features seen working on a real device: user sign-in (email, Google, Microsoft,
      GitHub) on every platform the app ships on, Local SMS with a real SIM, WhatsApp bill
      through Wadhu Connect, cloud billing and restore.
- [ ] Clean-machine install of the packages (A3), and an existing shop's books open under
      the new build (A6).
- [ ] Live billing steps done or knowingly left for later (C1, C2 in
      [`LIVE_BILLING.md`](LIVE_BILLING.md)).
- [ ] Every new UI text is in all 110 language packs.

## Merging pre-production into main

When the owner says it is production ready:

1. Open a pull request from `pre-production` into `main`.
2. Wait for CI to pass, then the owner merges it with **Create a merge commit**
   (not squash, so both branches keep the same history).
3. Deploy and release from `main`, each step approved by the owner.

## An urgent fix to something already live

For a bug customers hit now, which cannot wait for the next release:

1. Branch from `main`: `git switch -c <fix-branch> origin/main`.
2. Keep the fix small. Open the pull request **into `main`**. The owner merges and deploys.
3. Then bring it back (next section), so `pre-production` has the fix too.

## Bringing main back into pre-production

After any change lands on `main` (an urgent fix, or the release merge itself):

1. Open a pull request from `main` into `pre-production`.
2. If git reports conflicts, resolve them on a branch from `pre-production`
   (`git merge origin/main`), push it, and open that branch's pull request instead.
3. The owner merges with **Create a merge commit**.

## Suggested GitHub settings (owner only)

Settings → Branches → Add branch ruleset (or "Add rule"):

- Branch `main`: tick "Require a pull request before merging" and "Require status
  checks to pass" (pick the CI checks `cloud` and `app`). Leave required approvals
  at 0, because GitHub does not let you approve your own pull request.
- Optionally the same for `pre-production`.
