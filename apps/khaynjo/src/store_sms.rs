//! `notify_outbox` SMS rows for the local gateway worker (`sms_gateway.rs`).
//!
//! The worker takes its work in three separate lots, so that rows already
//! handed to the phone can never hold up new ones, and writes each answer
//! with its own statement. The books are not held while the phone is asked.

use super::Store;
use crate::notify::NotifyOutboxRow;
use crate::sms_gateway::{
    self, DrainSummary, Handoff, OutboxWrite, SmsTransport, PASS_LIMIT, REPORT_WINDOW_SECS,
};
use rusqlite::{params, OptionalExtension};

/// How a handed-over row is told apart in SQL: the worker writes the phone's
/// message id into the payload under this key (`sms_gateway::with_handoff`).
const HANDED: &str = "%\"sms_gateway_id\"%";

/// When a row was handed to the phone (`sms_handed_at` in its payload, see
/// `sms_gateway::with_handoff`); NULL when it never was or the payload is not
/// JSON. No column of its own: the schema stays as it is.
const HANDED_AT: &str =
    "CASE WHEN json_valid(payload_json) THEN json_extract(payload_json, '$.sms_handed_at') END";

impl Store {
    fn sms_rows(&self, sql_where: &str, order_by: &str) -> Result<Vec<NotifyOutboxRow>, String> {
        let sql = format!(
            "SELECT id, created_at, channel, to_addr, template_key, payload_json, status, last_error
             FROM notify_outbox
             WHERE channel IN ('sms', 'whatsapp_or_sms') AND {sql_where}
             ORDER BY {order_by}
             LIMIT ?2"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![HANDED, PASS_LIMIT], |r| {
                Ok(NotifyOutboxRow {
                    id: r.get(0)?,
                    created_at: r.get(1)?,
                    channel: r.get(2)?,
                    to_addr: r.get(3)?,
                    template_key: r.get(4)?,
                    payload_json: r.get(5)?,
                    status: r.get(6)?,
                    last_error: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    /// One pass's work: rows to hand to the phone (oldest first), rows the
    /// phone still holds in its own queue (oldest first), and the rows handed
    /// over last that are sent and may still get a delivery report — a sent
    /// row is followed for two minutes from its handoff, whenever it was
    /// written. The sent lot is limited in SQL to that window so old
    /// `submitted` history is not loaded or parsed every pass. Each lot has
    /// its own limit — twenty sent rows must not hide the twenty-first to
    /// send. `sms_gateway::plan` decides what, if anything, is done with each.
    pub(crate) fn list_sms_work(&self, now: i64) -> Result<Vec<NotifyOutboxRow>, String> {
        let mut rows = self.sms_rows(
            "lower(status) IN ('', 'queued') AND payload_json NOT LIKE ?1",
            "created_at ASC",
        )?;
        rows.extend(self.sms_rows(
            "lower(status) IN ('', 'queued', 'submitting') AND payload_json LIKE ?1",
            "created_at ASC",
        )?);
        rows.extend(self.sms_submitted_in_report_window(now)?);
        Ok(rows)
    }

    /// `submitted` rows still inside [`REPORT_WINDOW_SECS`] of their handoff.
    /// Older sent rows are left in the outbox but never read again here.
    fn sms_submitted_in_report_window(&self, now: i64) -> Result<Vec<NotifyOutboxRow>, String> {
        let earliest = now.saturating_sub(REPORT_WINDOW_SECS);
        let sql = format!(
            "SELECT id, created_at, channel, to_addr, template_key, payload_json, status, last_error
             FROM notify_outbox
             WHERE channel IN ('sms', 'whatsapp_or_sms')
               AND lower(status) = 'submitted'
               AND payload_json LIKE ?1
               AND {HANDED_AT} IS NOT NULL
               AND CAST({HANDED_AT} AS INTEGER) >= ?2
               AND CAST({HANDED_AT} AS INTEGER) <= ?3
             ORDER BY {HANDED_AT} DESC, created_at DESC
             LIMIT ?4"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![HANDED, earliest, now, PASS_LIMIT], |r| {
                Ok(NotifyOutboxRow {
                    id: r.get(0)?,
                    created_at: r.get(1)?,
                    channel: r.get(2)?,
                    to_addr: r.get(3)?,
                    template_key: r.get(4)?,
                    payload_json: r.get(5)?,
                    status: r.get(6)?,
                    last_error: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    /// The row still waits to be handed to the phone: there, queued, and
    /// with no phone message id (what `sms_gateway::plan` hands over). A
    /// pass asks again just before each handoff: a wipe, or another pass,
    /// may have changed the row since the pass read it.
    pub(crate) fn sms_row_still_to_hand(&self, id: &str) -> Result<bool, String> {
        let row = self
            .conn
            .query_row(
                "SELECT status, payload_json FROM notify_outbox WHERE id = ?1",
                params![id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(row.is_some_and(|(status, payload)| {
            matches!(status.trim().to_ascii_lowercase().as_str(), "" | "queued")
                && sms_gateway::gateway_id(&payload).is_none()
        }))
    }

    pub(crate) fn write_sms_row(&self, id: &str, write: &OutboxWrite) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE notify_outbox SET status = ?1, last_error = ?2, payload_json = ?3 WHERE id = ?4",
                params![write.status, write.last_error, write.payload_json, id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// The SMS worker's connection gives way to the counter after half a
    /// second instead of the usual five: its look is retried on the next pass.
    pub(crate) fn sms_worker_patience(&self) {
        let _ = self.conn.busy_timeout(std::time::Duration::from_millis(500));
    }

    /// An unsent SMS with this text is already waiting for this phone (a
    /// second tap on the same bill must not queue a second copy).
    pub fn sms_already_waiting(&self, to_addr: &str, payload_json: &str) -> bool {
        self.conn
            .query_row(
                "SELECT 1 FROM notify_outbox
                 WHERE channel = 'sms' AND to_addr = ?1 AND payload_json = ?2
                   AND lower(status) IN ('', 'queued')
                 LIMIT 1",
                params![to_addr, payload_json],
                |_| Ok(()),
            )
            .is_ok()
    }

    /// Hand pending SMS to `transport` and ask about the ones already
    /// accepted, on this connection. WhatsApp rows are left alone. The worker
    /// itself uses `sms_gateway::drain_open_shop`, which does not keep the
    /// books open while the phone is asked.
    pub fn drain_sms_outbox(&self, transport: &dyn SmsTransport, now: i64) -> Result<DrainSummary, String> {
        sms_gateway::drain_rows(
            self.list_sms_work(now)?,
            transport,
            now,
            |row| {
                Ok(if self.sms_row_still_to_hand(&row.id)? {
                    Handoff::Go
                } else {
                    Handoff::SkipRow
                })
            },
            |id, wrote| self.write_sms_row(id, wrote).map(|()| true),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sms_gateway::{GatewayMessage, SmsSendError, REPORT_WINDOW_SECS};
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    const NOW: i64 = 1_800_000_000;

    /// A phone that behaves like today's gateway: a message it takes is
    /// `submitted` at once and stays so (no delivery report), unless told
    /// otherwise.
    struct Script {
        accepts: Mutex<Vec<String>>,
        polls: Mutex<Vec<String>>,
        fail_accept: bool,
        poll_status: &'static str,
    }

    impl Script {
        fn phone() -> Self {
            Self {
                accepts: Mutex::new(Vec::new()),
                polls: Mutex::new(Vec::new()),
                fail_accept: false,
                poll_status: "submitted",
            }
        }
    }

    impl SmsTransport for Script {
        fn accept(&self, _to: &str, _body: &str, idempotency_key: &str) -> Result<GatewayMessage, SmsSendError> {
            self.accepts.lock().unwrap().push(idempotency_key.to_string());
            if self.fail_accept {
                return Err(SmsSendError::Transient("phone off".into()));
            }
            Ok(GatewayMessage {
                id: format!("gw-{idempotency_key}"),
                status: "submitted".into(),
                error: None,
            })
        }

        fn poll(&self, id: &str) -> Result<GatewayMessage, SmsSendError> {
            self.polls.lock().unwrap().push(id.to_string());
            Ok(GatewayMessage {
                id: id.into(),
                status: self.poll_status.into(),
                error: None,
            })
        }
    }

    fn temp_db() -> PathBuf {
        let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        crate::test_dirs::run_root().join(format!("khaynjo-sms-{n}.sqlite3"))
    }

    /// One outbox row, as the app queues it. `n` orders the rows in time.
    fn queued(n: u32, channel: &str, to: &str, text: &str) -> NotifyOutboxRow {
        NotifyOutboxRow {
            id: format!("row-{n:04}"),
            created_at: format!("2026-12-06T10:{:02}:{:02}+05:30", n / 60, n % 60),
            channel: channel.into(),
            to_addr: to.into(),
            template_key: "e_bill".into(),
            payload_json: serde_json::json!({ "message": text }).to_string(),
            status: "queued".into(),
            last_error: String::new(),
        }
    }

    fn status_of(store: &Store, id: &str) -> String {
        store
            .list_notify_outbox(500)
            .unwrap()
            .into_iter()
            .find(|r| r.id == id)
            .map(|r| r.status)
            .unwrap_or_default()
    }

    #[test]
    fn drain_uses_row_id_then_polls_and_skips_whatsapp() {
        let store = Store::open_path(&temp_db()).unwrap();
        store.queue_notify(&queued(1, "sms", "919800000000", "Bill 4")).unwrap();
        store.queue_notify(&queued(2, "whatsapp", "919800000000", "hello")).unwrap();
        let phone = Script { poll_status: "delivered", ..Script::phone() };
        let first = store.drain_sms_outbox(&phone, NOW).unwrap();
        assert_eq!(first.accepted, 1);
        assert_eq!(first.polled, 0);
        assert_eq!(phone.accepts.lock().unwrap().as_slice(), ["row-0001"]);
        let second = store.drain_sms_outbox(&phone, NOW + 8).unwrap();
        assert_eq!(second.polled, 1);
        assert_eq!(second.delivered, 1);
        assert_eq!(phone.polls.lock().unwrap().as_slice(), ["gw-row-0001"]);
        assert!(phone.accepts.lock().unwrap().len() == 1, "no second accept");
        assert_eq!(status_of(&store, "row-0001"), "delivered");
        assert_eq!(status_of(&store, "row-0002"), "queued", "the WhatsApp row is not ours");
        // Settled: nothing more is asked.
        let third = store.drain_sms_outbox(&phone, NOW + 16).unwrap();
        assert_eq!(third, DrainSummary::default());
    }

    #[test]
    fn transient_accept_leaves_the_row_queued_and_ends_the_pass() {
        let store = Store::open_path(&temp_db()).unwrap();
        for n in 1..=3 {
            store.queue_notify(&queued(n, "sms", "919800000000", "Bill")).unwrap();
        }
        let phone = Script { fail_accept: true, ..Script::phone() };
        let summary = store.drain_sms_outbox(&phone, NOW).unwrap();
        assert_eq!(summary.left_queued, 1);
        assert_eq!(summary.failed, 0);
        assert_eq!(phone.accepts.lock().unwrap().len(), 1, "one call to a phone that is off, not three");
        assert_eq!(status_of(&store, "row-0001"), "queued");
        let row = store.list_notify_outbox(5).unwrap().into_iter().find(|r| r.id == "row-0001").unwrap();
        assert_eq!(row.last_error, "phone off");
        assert_eq!(status_of(&store, "row-0003"), "queued");
    }

    /// The gateway has no delivery reports: every message it sent stays
    /// `submitted`. Sent rows used to fill the worker's 20-row look for ever,
    /// so the 21st SMS of a shop was never handed to the phone. Fifty are
    /// queued here; all fifty must go out, each exactly once, and once the
    /// report window is over nothing is asked any more.
    #[test]
    fn sent_rows_never_hold_up_new_ones() {
        let store = Store::open_path(&temp_db()).unwrap();
        for n in 1..=50 {
            store.queue_notify(&queued(n, "sms", "919800000000", &format!("Bill {n}"))).unwrap();
        }
        let phone = Script::phone();
        let mut now = NOW;
        for _ in 0..6 {
            store.drain_sms_outbox(&phone, now).unwrap();
            now += 8;
        }
        let accepts = phone.accepts.lock().unwrap().clone();
        assert_eq!(accepts.len(), 50, "every queued SMS reached the phone");
        let mut unique = accepts.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), 50, "none was handed over twice");
        assert_eq!(accepts[0], "row-0001", "oldest first");
        for n in [1, 20, 21, 50] {
            assert_eq!(status_of(&store, &format!("row-{n:04}")), "submitted");
        }
        // A new SMS on a busy day goes out in the very next pass.
        store.queue_notify(&queued(51, "sms", "919800000000", "Bill 51")).unwrap();
        store.drain_sms_outbox(&phone, now).unwrap();
        assert_eq!(phone.accepts.lock().unwrap().last().map(String::as_str), Some("row-0051"));
        // After the window the phone is left in peace.
        let late = now + REPORT_WINDOW_SECS + 60;
        let polls_before = phone.polls.lock().unwrap().len();
        let idle = store.drain_sms_outbox(&phone, late).unwrap();
        assert_eq!(idle, DrainSummary::default());
        assert_eq!(phone.polls.lock().unwrap().len(), polls_before, "no asking after the window");
    }

    /// A message the phone still holds (its own queue, a rate limit) is asked
    /// about every pass, however many sent rows there are and however long it
    /// takes; when the phone says it failed, the row says so.
    #[test]
    fn a_message_still_on_the_phone_is_followed_until_it_settles() {
        let store = Store::open_path(&temp_db()).unwrap();
        store.queue_notify(&queued(1, "sms", "919800000000", "Bill 1")).unwrap();
        struct Slow(Mutex<u32>);
        impl SmsTransport for Slow {
            fn accept(&self, _to: &str, _body: &str, key: &str) -> Result<GatewayMessage, SmsSendError> {
                Ok(GatewayMessage { id: format!("gw-{key}"), status: "queued".into(), error: None })
            }
            fn poll(&self, id: &str) -> Result<GatewayMessage, SmsSendError> {
                let mut n = self.0.lock().unwrap();
                *n += 1;
                let (status, error) = if *n < 3 { ("queued", None) } else { ("failed", Some("No SIM".to_string())) };
                Ok(GatewayMessage { id: id.into(), status: status.into(), error })
            }
        }
        let phone = Slow(Mutex::new(0));
        store.drain_sms_outbox(&phone, NOW).unwrap();
        assert_eq!(status_of(&store, "row-0001"), "queued");
        // An hour later it is still followed (no window while it is in flight).
        store.drain_sms_outbox(&phone, NOW + 3600).unwrap();
        store.drain_sms_outbox(&phone, NOW + 3608).unwrap();
        let last = store.drain_sms_outbox(&phone, NOW + 3616).unwrap();
        assert_eq!(last.failed, 1);
        let row = store.list_notify_outbox(5).unwrap().into_iter().find(|r| r.id == "row-0001").unwrap();
        assert_eq!(row.status, "failed");
        assert_eq!(row.last_error, "No SIM");
        assert_eq!(store.drain_sms_outbox(&phone, NOW + 3624).unwrap(), DrainSummary::default());
    }

    /// A sent message is followed for two minutes from its handoff, so the
    /// sent lot is the latest handed over — not the latest written. Here a
    /// message written early is handed over only now, after twenty written
    /// later went out long ago: it must still be asked about.
    #[test]
    fn the_sent_lot_is_the_latest_handed_over() {
        let store = Store::open_path(&temp_db()).unwrap();
        let sent = |n: u32, handed: i64| NotifyOutboxRow {
            status: "submitted".into(),
            payload_json: sms_gateway::with_handoff(
                &serde_json::json!({ "message": format!("Bill {n}") }).to_string(),
                &format!("gw-{n}"),
                handed,
            ),
            ..queued(n, "sms", "919800000000", "")
        };
        store.queue_notify(&sent(1, NOW - 5)).unwrap();
        for n in 100..120 {
            store.queue_notify(&sent(n, NOW - 3600)).unwrap();
        }
        // A payload that is not JSON does not stop the look.
        store
            .queue_notify(&NotifyOutboxRow {
                status: "submitted".into(),
                payload_json: "plain text \"sms_gateway_id\"".into(),
                ..queued(200, "sms", "919800000000", "")
            })
            .unwrap();
        let phone = Script::phone();
        store.drain_sms_outbox(&phone, NOW).unwrap();
        assert_eq!(phone.polls.lock().unwrap().as_slice(), ["gw-1"]);
    }

    /// Old `submitted` rows stay in the outbox but the work list never loads
    /// them once their report window has closed (no JSON parse of history).
    #[test]
    fn sent_lot_query_stops_at_the_report_window() {
        let store = Store::open_path(&temp_db()).unwrap();
        let sent = |n: u32, handed: i64| NotifyOutboxRow {
            status: "submitted".into(),
            payload_json: sms_gateway::with_handoff(
                &serde_json::json!({ "message": format!("Bill {n}") }).to_string(),
                &format!("gw-{n}"),
                handed,
            ),
            ..queued(n, "sms", "919800000000", "")
        };
        for n in 1..=40 {
            store.queue_notify(&sent(n, NOW - REPORT_WINDOW_SECS - 1)).unwrap();
        }
        store.queue_notify(&sent(99, NOW - 3)).unwrap();
        let work = store.list_sms_work(NOW).unwrap();
        assert_eq!(work.len(), 1, "only the in-window submitted row");
        assert_eq!(work[0].id, "row-0099");
        // Boundary: handed exactly REPORT_WINDOW_SECS ago is still in.
        store.queue_notify(&sent(98, NOW - REPORT_WINDOW_SECS)).unwrap();
        let work = store.list_sms_work(NOW).unwrap();
        let ids: Vec<_> = work.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["row-0099", "row-0098"]);
    }

    /// A pass looks at each row again just before handing it over. While the
    /// first went out, another pass handed the second one over and a wipe
    /// removed the third: only the first and the fourth reach the phone.
    #[test]
    fn a_row_changed_or_wiped_during_a_pass_is_not_handed_over() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        for n in 1..=4 {
            store.queue_notify(&queued(n, "sms", "919800000000", &format!("Bill {n}"))).unwrap();
        }
        struct Meddling {
            path: PathBuf,
            phone: Script,
        }
        impl SmsTransport for Meddling {
            fn accept(&self, to: &str, body: &str, key: &str) -> Result<GatewayMessage, SmsSendError> {
                if key == "row-0001" {
                    let other = Store::open_path(&self.path).unwrap();
                    let handed = sms_gateway::with_handoff(r#"{"message":"Bill 2"}"#, "gw-elsewhere", NOW);
                    other
                        .conn
                        .execute(
                            "UPDATE notify_outbox SET status = 'submitted', payload_json = ?1 WHERE id = 'row-0002'",
                            params![handed],
                        )
                        .unwrap();
                    other.conn.execute("DELETE FROM notify_outbox WHERE id = 'row-0003'", []).unwrap();
                }
                self.phone.accept(to, body, key)
            }
            fn poll(&self, id: &str) -> Result<GatewayMessage, SmsSendError> {
                self.phone.poll(id)
            }
        }
        let meddling = Meddling { path: path.clone(), phone: Script::phone() };
        store.drain_sms_outbox(&meddling, NOW).unwrap();
        assert_eq!(meddling.phone.accepts.lock().unwrap().as_slice(), ["row-0001", "row-0004"]);
    }

    #[test]
    fn a_second_tap_finds_the_waiting_sms() {
        let store = Store::open_path(&temp_db()).unwrap();
        let row = queued(1, "sms", "919800000000", "Bill 9");
        assert!(!store.sms_already_waiting(&row.to_addr, &row.payload_json));
        store.queue_notify(&row).unwrap();
        assert!(store.sms_already_waiting(&row.to_addr, &row.payload_json));
        assert!(!store.sms_already_waiting("919811111111", &row.payload_json), "another phone");
        // Once it has gone to the phone, sending the bill again is a new SMS.
        store.drain_sms_outbox(&Script::phone(), NOW).unwrap();
        assert!(!store.sms_already_waiting(&row.to_addr, &row.payload_json));
    }
}
