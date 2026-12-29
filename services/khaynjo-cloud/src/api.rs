//! What every route of the wire contract shares: the one refusal body and
//! its codes.
//!
//! Every non-2xx answer is
//! `{"error": "<fixed English sentence>", "code": "<stable_code>"}`.
//! A client decides by the status and `code`; `error` is for a person. What
//! a database or a payment gateway said goes into neither: it is logged, and
//! the client is told `internal` (500) or `gateway` (502).
//!
//! The codes are listed, with status and meaning, in the README.

use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{FromRequest, FromRequestParts, Path, Query, Request};
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::de::DeserializeOwned;

/// The stable codes. A code is never renamed or reused: apps in the field
/// branch on it.
pub mod code {
    // Any route.
    pub const UNAUTHORIZED: &str = "unauthorized";
    pub const BAD_REQUEST: &str = "bad_request";
    pub const NOT_FOUND: &str = "not_found";
    pub const METHOD_NOT_ALLOWED: &str = "method_not_allowed";
    pub const INTERNAL: &str = "internal";
    pub const GATEWAY: &str = "gateway";

    // The sync entitlement gate (`entitlement::gate_sync`).
    pub const NO_ENTITLEMENT: &str = "no_entitlement";
    pub const ENDED: &str = "ended";
    pub const NO_LIVE_SYNC: &str = "no_live_sync";
    pub const RETRIEVE_ONLY: &str = "retrieve_only";

    // Sync.
    pub const BOOKS_NOT_FOUND: &str = "books_not_found";
    pub const BOOKS_OTHER_ACCOUNT: &str = "books_other_account";
    pub const DEVICE_REVOKED: &str = "device_revoked";
    pub const DEVICE_NOT_REGISTERED: &str = "device_not_registered";
    pub const LEASE_HELD: &str = "lease_held";
    pub const BATCH_TOO_LARGE: &str = "batch_too_large";
    pub const SHOP_BUSY: &str = "shop_busy";
    /// A photo that is not WebP or AVIF, over 500 KB, or badly named.
    pub const PHOTO_INVALID: &str = "photo_invalid";
    /// This service has no photo storage (`PHOTO_BUCKET` / `PHOTO_DIR`).
    pub const PHOTOS_OFF: &str = "photos_off";

    // Billing and account.
    pub const BILLING_DISABLED: &str = "billing_disabled";
    pub const PROVIDER_UNAVAILABLE: &str = "provider_unavailable";
    /// The Paddle webhook came from an address not on Paddle's list.
    pub const NOT_PADDLE_SENDER: &str = "not_paddle_sender";
    pub const UNKNOWN_OFFER: &str = "unknown_offer";
    pub const BOOKS_ID_REQUIRED: &str = "books_id_required";
    pub const BOOKS_NOT_REGISTERED: &str = "books_not_registered";
    pub const INVALID_BOOKS_ID: &str = "invalid_books_id";
    pub const PRICE_OUT_OF_RANGE: &str = "price_out_of_range";
    pub const CHECKOUT_NOT_FOUND: &str = "checkout_not_found";
    pub const CHECKOUT_OTHER_ACCOUNT: &str = "checkout_other_account";
    pub const PAYMENT_NOT_COMPLETED: &str = "payment_not_completed";
    pub const TRANSACTION_OTHER_ACCOUNT: &str = "transaction_other_account";
    pub const INVALID_TRANSACTION_ID: &str = "invalid_transaction_id";
    pub const NO_SUBSCRIPTION: &str = "no_subscription";
    pub const AGENT_NOT_FOUND: &str = "agent_not_found";
    pub const AGENT_ROLE_NOT_ALLOWED: &str = "agent_role_not_allowed";
    /// Ops routes need `KHAYNJO_OPS_TOKEN`; unset means not configured.
    pub const OPS_DISABLED: &str = "ops_disabled";
    /// Ops: the shop a paid year would move to has an entitlement already.
    pub const ENTITLEMENT_EXISTS: &str = "entitlement_exists";

    // WhatsApp through Wadhu Connect.
    /// This API has no Connect key (`WADHU_CONNECT_KEY`).
    pub const WHATSAPP_UNAVAILABLE: &str = "whatsapp_unavailable";
    /// The shop has no live cloud year now (CLOUD_PLANS §6).
    pub const MESSAGING_NOT_ALLOWED: &str = "messaging_not_allowed";
    /// The shop has not connected a WhatsApp number.
    pub const WHATSAPP_NOT_CONNECTED: &str = "whatsapp_not_connected";
    /// Meta has not approved the bill template and the customer's 24-hour window is closed.
    pub const WHATSAPP_TEMPLATE_PENDING: &str = "whatsapp_template_pending";
    /// Meta refused the message (a number not on WhatsApp, mostly).
    pub const WHATSAPP_REFUSED: &str = "whatsapp_refused";

    // Deleting an account (`account_delete`).
    /// Deleting needs a sign-in entered in the last 10 minutes.
    pub const SIGN_IN_AGAIN: &str = "sign_in_again";
    /// More days to keep than the account may (its latest paid year, or 30).
    pub const KEEP_TOO_LONG: &str = "keep_too_long";
    /// Nothing deleted is kept for this verified email or recovery code.
    pub const DELETED_ACCOUNT_NOT_FOUND: &str = "deleted_account_not_found";

    // Onsite agent jobs (`onsite`).
    /// No onsite job with that id for this account (or that reference, for ops).
    pub const JOB_NOT_FOUND: &str = "job_not_found";
    /// The job is not at a step where that can be done.
    pub const JOB_STATE: &str = "job_state";
    /// The agent id names an agent who does not take onsite jobs.
    pub const AGENT_NOT_ONSITE: &str = "agent_not_onsite";
    /// The quote's amounts are missing or negative, or the total is 0.
    pub const QUOTE_INVALID: &str = "quote_invalid";
    /// The agent's private link is unknown or was replaced.
    pub const AGENT_LINK_INVALID: &str = "agent_link_invalid";
    /// Ops: that part of the agent's pay is not due (or already paid).
    pub const PAYOUT_NOT_DUE: &str = "payout_not_due";
    /// The account has as many open onsite jobs as it may.
    pub const TOO_MANY_JOBS: &str = "too_many_jobs";
    /// The payment service refused to charge this job's amount; support
    /// has been told.
    pub const AMOUNT_NOT_PAYABLE: &str = "amount_not_payable";
    /// The quote's total is above the job's maximum (₹10,000 unless
    /// Gotigin allowed more).
    pub const QUOTE_OVER_MAX: &str = "quote_over_max";
    /// No sales agent share with that entry id.
    pub const AGENT_SHARE_NOT_FOUND: &str = "agent_share_not_found";
    /// The agent share is already recorded as paid.
    pub const AGENT_SHARE_ALREADY_PAID: &str = "agent_share_already_paid";
    /// The agent share was cancelled by a refund: nothing is owed.
    pub const AGENT_SHARE_CANCELLED: &str = "agent_share_cancelled";
    /// The shop has no paid first cloud year in force to add a sales agent to.
    pub const SALES_AGENT_NOT_OPEN: &str = "sales_agent_not_open";
    /// The shop's year already has its sales agent.
    pub const SALES_AGENT_RECORDED: &str = "sales_agent_recorded";
    /// Too late to add the sales agent on the account page: Gotigin can.
    pub const SALES_AGENT_TOO_LATE: &str = "sales_agent_too_late";

    /// Every code there is (the README lists the same set; a test compares).
    #[cfg(test)]
    pub const ALL: &[&str] = &[
        UNAUTHORIZED,
        BAD_REQUEST,
        NOT_FOUND,
        METHOD_NOT_ALLOWED,
        INTERNAL,
        GATEWAY,
        NO_ENTITLEMENT,
        ENDED,
        NO_LIVE_SYNC,
        RETRIEVE_ONLY,
        BOOKS_NOT_FOUND,
        BOOKS_OTHER_ACCOUNT,
        DEVICE_REVOKED,
        DEVICE_NOT_REGISTERED,
        LEASE_HELD,
        BATCH_TOO_LARGE,
        SHOP_BUSY,
        PHOTO_INVALID,
        PHOTOS_OFF,
        BILLING_DISABLED,
        PROVIDER_UNAVAILABLE,
        NOT_PADDLE_SENDER,
        UNKNOWN_OFFER,
        BOOKS_ID_REQUIRED,
        BOOKS_NOT_REGISTERED,
        INVALID_BOOKS_ID,
        PRICE_OUT_OF_RANGE,
        CHECKOUT_NOT_FOUND,
        CHECKOUT_OTHER_ACCOUNT,
        PAYMENT_NOT_COMPLETED,
        TRANSACTION_OTHER_ACCOUNT,
        INVALID_TRANSACTION_ID,
        NO_SUBSCRIPTION,
        AGENT_NOT_FOUND,
        AGENT_ROLE_NOT_ALLOWED,
        OPS_DISABLED,
        ENTITLEMENT_EXISTS,
        WHATSAPP_UNAVAILABLE,
        MESSAGING_NOT_ALLOWED,
        WHATSAPP_NOT_CONNECTED,
        WHATSAPP_TEMPLATE_PENDING,
        WHATSAPP_REFUSED,
        SIGN_IN_AGAIN,
        KEEP_TOO_LONG,
        DELETED_ACCOUNT_NOT_FOUND,
        JOB_NOT_FOUND,
        JOB_STATE,
        AGENT_NOT_ONSITE,
        QUOTE_INVALID,
        AGENT_LINK_INVALID,
        PAYOUT_NOT_DUE,
        TOO_MANY_JOBS,
        AMOUNT_NOT_PAYABLE,
        QUOTE_OVER_MAX,
        AGENT_SHARE_NOT_FOUND,
        AGENT_SHARE_ALREADY_PAID,
        AGENT_SHARE_CANCELLED,
        SALES_AGENT_NOT_OPEN,
        SALES_AGENT_RECORDED,
        SALES_AGENT_TOO_LATE,
    ];
}

pub const MSG_INTERNAL: &str = "the service could not complete this request";
pub const MSG_GATEWAY: &str = "the payment service could not complete this request; try again";

/// The refusal body. The only place it is built.
pub fn refusal_body(code: &str, message: &str) -> serde_json::Value {
    serde_json::json!({ "error": message, "code": code })
}

/// A refusal: `status` with the contract's body.
pub fn refuse(status: StatusCode, code: &'static str, message: &str) -> Response {
    (status, Json(refusal_body(code, message))).into_response()
}

/// Something failed on this side (the database, mostly). What it said is
/// for the log; the client gets a fixed sentence.
pub fn internal(doing: &'static str, err: impl std::fmt::Display) -> Response {
    tracing::error!(error = %err, doing, "internal error");
    refuse(StatusCode::INTERNAL_SERVER_ERROR, code::INTERNAL, MSG_INTERNAL)
}

/// The token was missing or not accepted. Why is for the log.
pub fn unauthorized(why: impl std::fmt::Display) -> Response {
    tracing::debug!(%why, "request not signed in");
    refuse(
        StatusCode::UNAUTHORIZED,
        code::UNAUTHORIZED,
        "sign in first: send Authorization: Bearer <Firebase ID token>",
    )
}

/// A JSON body, refused with the contract's body when it cannot be read
/// (axum's own refusal is plain text). The statuses are axum's: 400 broken
/// JSON, 415 not sent as JSON, 422 not the fields this route takes.
pub struct ApiJson<T>(pub T);

impl<S, T> FromRequest<S> for ApiJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = Response;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(rejection) => Err(unreadable_body(&rejection)),
        }
    }
}

fn unreadable_body(rejection: &JsonRejection) -> Response {
    tracing::debug!(why = %rejection.body_text(), "request body refused");
    refuse(
        rejection.status(),
        code::BAD_REQUEST,
        "the request body is not the JSON this route takes",
    )
}

/// The same for a query string.
pub struct ApiQuery<T>(pub T);

impl<S, T> FromRequestParts<S> for ApiQuery<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Query::<T>::from_request_parts(parts, state).await {
            Ok(Query(value)) => Ok(Self(value)),
            Err(rejection) => Err(unreadable_query(&rejection)),
        }
    }
}

fn unreadable_query(rejection: &QueryRejection) -> Response {
    tracing::debug!(why = %rejection.body_text(), "request query refused");
    refuse(
        rejection.status(),
        code::BAD_REQUEST,
        "the query is not what this route takes",
    )
}

/// The same for the path's own parts (`{books_id}`): one that is not text
/// (a broken percent-escape) is refused before the route sees it.
pub struct ApiPath<T>(pub T);

impl<S, T> FromRequestParts<S> for ApiPath<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Send,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Path::<T>::from_request_parts(parts, state).await {
            Ok(Path(value)) => Ok(Self(value)),
            Err(rejection) => Err(unreadable_path(&rejection)),
        }
    }
}

fn unreadable_path(rejection: &PathRejection) -> Response {
    tracing::debug!(why = %rejection.body_text(), "request path refused");
    refuse(
        rejection.status(),
        code::BAD_REQUEST,
        "the path is not one this route takes",
    )
}

/// A path no route answers.
pub async fn no_such_route() -> Response {
    refuse(StatusCode::NOT_FOUND, code::NOT_FOUND, "no such route")
}

/// A path that exists, asked with a method it does not take.
pub async fn method_not_allowed() -> Response {
    refuse(
        StatusCode::METHOD_NOT_ALLOWED,
        code::METHOD_NOT_ALLOWED,
        "this route does not take this method",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn body_of(response: Response) -> serde_json::Value {
        let bytes = axum::body::to_bytes(response.into_body(), 4096).await.unwrap();
        serde_json::from_slice(&bytes).expect("the refusal body is JSON")
    }

    /// The one helper: what it sends parses, and carries both fields.
    #[tokio::test]
    async fn a_refusal_is_json_with_error_and_code() {
        let response = refuse(StatusCode::CONFLICT, code::LEASE_HELD, "another device holds the lease");
        assert_eq!(response.status(), StatusCode::CONFLICT);
        assert_eq!(
            response.headers().get("content-type").and_then(|v| v.to_str().ok()),
            Some("application/json")
        );
        let body = body_of(response).await;
        assert_eq!(body["code"], "lease_held");
        assert_eq!(body["error"], "another device holds the lease");
        assert_eq!(body.as_object().unwrap().len(), 2, "error and code, nothing else");

        // A sentence with quotes and non-ASCII still parses.
        let odd = body_of(refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "a \"quoted\" ₹ name\n")).await;
        assert_eq!(odd["error"], "a \"quoted\" ₹ name\n");
    }

    /// What the database said is not what the client is told.
    #[tokio::test]
    async fn an_internal_error_keeps_its_detail_out_of_the_body() {
        let response = internal("test", "duplicate key value violates unique constraint \"books_pkey\"");
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = body_of(response).await;
        assert_eq!(body["code"], "internal");
        assert_eq!(body["error"], MSG_INTERNAL);
        let response = unauthorized("token invalid: ExpiredSignature");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let body = body_of(response).await;
        assert_eq!(body["code"], "unauthorized");
        assert!(!body["error"].as_str().unwrap().contains("Expired"));
    }

    #[test]
    fn codes_are_snake_case_and_distinct() {
        for (i, c) in code::ALL.iter().enumerate() {
            assert!(
                !c.is_empty()
                    && !c.starts_with('_')
                    && !c.ends_with('_')
                    && c.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
                "{c:?} is not snake_case"
            );
            assert!(!code::ALL[..i].contains(c), "{c:?} is listed twice");
        }
    }

    /// The README's table of codes and this module list the same set.
    #[test]
    fn the_readme_lists_every_code() {
        let readme = include_str!("../README.md");
        let table = readme
            .split("### Error codes")
            .nth(1)
            .expect("README has an \"Error codes\" section")
            .split("\n## ")
            .next()
            .unwrap();
        let listed: Vec<&str> = table
            .lines()
            .filter_map(|line| line.strip_prefix("| `"))
            .filter_map(|rest| rest.split('`').next())
            .collect();
        for c in code::ALL {
            assert!(listed.contains(c), "the README does not list the code `{c}`");
        }
        for c in &listed {
            assert!(code::ALL.contains(c), "the README lists `{c}`, which is not a code");
        }
    }
}
