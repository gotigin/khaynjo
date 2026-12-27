# Deploy Khaynjo Cloud on AWS

Ops login: Gotigin AWS account (`mearaj@gotigin.com`, browser profile **MEARAJ (Gotigin)**).

The AWS CLI's default profile is used for everything (there is no separate
named profile). Sign in with `aws login`; region `ap-south-1` (Mumbai).

## Two services (required)

| Role | AWS | Notes |
| --- | --- | --- |
| **Database** | RDS PostgreSQL 16 (`db.t4g.micro`) | **Not** publicly accessible; SG allows 5432 only from this product’s API SG |
| **API** | **ECS Fargate** (App Runner blocked on this account as of 2026-11-21) | Env: `DATABASE_URL` from Secrets Manager, `FIREBASE_PROJECT_ID=khaynjo-2b2a2`. **No** `DEV_AUTH_BYPASS`. |

Clients (apps / site) call **only** the API. Never expose RDS publicly.

Region: `ap-south-1`. Separate ECS cluster / service / task def / RDS / secrets from Moklanjo.

## Gate before any paid AWS (RDS / App Runner)

```bash
./scripts/local-smoke.sh   # Docker Postgres only — must PASS
```

Do **not** create RDS or App Runner until that smoke is green. Never set
`DEV_AUTH_BYPASS` on AWS.

## First bring-up (checklist)

1. Pass `./scripts/local-smoke.sh`.
2. VPC with private subnets for RDS; API in same VPC (or VPC connector for App Runner).
3. Create RDS instance `khaynjo-cloud` (db name `khaynjo_cloud`). Store password in Secrets Manager.
4. Build/push container from this directory’s `Dockerfile`, from a `main` checkout
   (live deploys come from `main`; see `docs/BRANCHES.md`).
5. Deploy API with secrets injected (**no** `DEV_AUTH_BYPASS`); confirm `GET /healthz`.
6. Migrations run automatically on API boot (`sqlx::migrate!`).
7. Point a hostname later (e.g. `api.khaynjo.com`) at the API — optional for first smoke.

Runtime behaviour the task definition relies on (2026-12-19):

- **Browser origins.** A release build answers browser calls only from `CORS_ALLOWED_ORIGINS` (comma-separated), or `https://khaynjo.com,https://www.khaynjo.com` when unset. The app is native and is not affected. Add an origin here before a new site address calls the API. A value that is not an `https://…` origin stops the API at start.
- **Health check.** `GET /healthz` runs `SELECT 1` against Postgres and answers **503** with `"ok": false` when the database does not answer within 2 s. Point the target group / container health check at it.
- **Stopping.** The API stops on SIGTERM (ECS deploy, scale-in): it takes no new connections and finishes requests in flight. Keep the container `stopTimeout` at the default 30 s or more.

Activate credits cover RDS + App Runner/EC2 while learning cost → price.

**Do not** put Moklanjo data in this RDS or this API.

## Cost while iterating (local/LAN first)

Day-to-day billing proof uses the local stack. Do not scale the live API to zero for that.
