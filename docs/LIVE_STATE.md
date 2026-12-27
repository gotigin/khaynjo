# What is live, and what must never be forgotten

Keep this file current after every live change: cloud deploy, site deploy,
store release, or a live setting turned on. Newest first. Never write a key's
value here, only where it lives. No costs or margins (AGENTS.md, Confidential).

## Never forget

- **`PIN_SEAL_KEY` is permanent.** It lives in AWS SSM Parameter Store at
  `/khaynjo-cloud/live/PIN_SEAL_KEY` (ap-south-1). It seals every staff PIN
  the cloud keeps. Never replace, rotate or delete it: a new key leaves every
  PIN sealed so far unreadable, and every restored shop would have to set
  PINs again. `live-billing-flip.sh pins` keeps an existing key on purpose.
  Every later task definition must keep the `PIN_SEAL_KEY` secret (the flip
  script's `ecs` runs and a copy of the live revision both keep it).
- **Going back to an older cloud version.** Each cloud version runs the
  database changes (migrations) it knows at start. A version older than the
  database **refuses to start** when the database has migrations it does not
  know (`sqlx` reports a missing version). The 1.0.11 migrations
  0021 to 0026 only add tables and columns, so rev 17 works on that schema
  once it is allowed to start. To go back from 1.0.11 to rev 17:
  1. Set the bookkeeping rows of the newer migrations aside (from a task or
     host that can reach the RDS instance; shop data is not touched):
     `CREATE TABLE _sqlx_migrations_aside AS SELECT * FROM _sqlx_migrations WHERE version BETWEEN 21 AND 26;`
     then `DELETE FROM _sqlx_migrations WHERE version BETWEEN 21 AND 26;`
  2. `aws ecs update-service --cluster khaynjo-cloud --service khaynjo-cloud --task-definition khaynjo-cloud:17`
  3. To move forward again, put the rows back **before** deploying the newer
     version: `INSERT INTO _sqlx_migrations SELECT * FROM _sqlx_migrations_aside;`
     then `DROP TABLE _sqlx_migrations_aside;`. Do not let the newer version
     run 0021–0026 a second time: they are not written to run twice
     (`ADD COLUMN` without `IF NOT EXISTS`) and its start would fail.
  4. If anything goes wrong on the way, restore the snapshot below instead of
     editing a merged migration.

  A later cloud release should let an older version start on a newer
  database (`sqlx` `Migrator::set_ignore_missing(true)`), so this step goes
  away for the versions after it.

  Going back from rev 19 to rev 18 needs none of this (same code, rev 19
  only adds `PIN_SEAL_KEY`); rev 18 just keeps no new PINs.
- **Database snapshot before 1.0.11:** manual RDS snapshot
  `khaynjo-cloud-before-1-0-11-20261227` (taken 2026-12-27, kept until
  deleted). Automated backups are kept 7 days.

## Log

### 2026-12-27 — release 1.0.11 (Claude, owner approved each step)

- `pre-production` merged into `main` (PR 98, `main` at f3aaac0). App,
  cloud and site code identical to 2a275d6, the commit the store packages
  were built from.
- `check-cloud-safety.sh`: no FAIL. Backups 7 days, deletion protection on,
  storage encrypted, not public, one alarm (`khaynjo-cloud-api-down`) with an
  SNS action. Warning kept as is: the database is single-AZ.
- Cloud: image `khaynjo-cloud:f3aaac0`, task definition **rev 18**.
  Migrations 0021–0026 applied at start; `/healthz` ok, billing live.
  Previous live: rev 17 (image `2d6043d`).
- Staff PIN backup on: `PIN_SEAL_KEY` created once in SSM, task definition
  **rev 19** (rev 18 + that secret). Log at start: "staff PIN backup on".
- Onsite job payments: _pending_ — `live-billing-flip.sh onsite` needs the
  owner's live Paddle API key typed in their terminal. It creates the Paddle
  product "Kumkaj · Khaynjo onsite help" (tax category
  implementation-services, or `ONSITE_TAX_CATEGORY=standard` if Paddle
  refuses) and sets `PADDLE_ONSITE_PRODUCT_ID` (a plain value, not a
  secret) on the service, which makes a new revision.
- Website: _pending_ — the deploy from `main` stopped at its own check
  (cancellation page without `local-links.js`), before any upload. Fix in
  PR 99; then `pre-production` into `main` again and deploy.
- Owner, Paddle dashboard (live API key permissions): `customer.read` +
  `customer.write` (email prefill at checkout), `adjustment.read` +
  `adjustment.write` (onsite refunds from support's tool). _Asked, not yet
  confirmed._
- Store uploads (Play testing track first, then Microsoft Store): _not
  started._
