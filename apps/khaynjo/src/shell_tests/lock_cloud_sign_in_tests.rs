#[cfg(test)]
mod lock_cloud_sign_in_tests {
    //! The lock screen's cloud sign-in (review 2026-12-06, items 42–44, 52):
    //! what an answer may still do when it arrives, what a held sign-in
    //! needs, and when the typed password goes. State transitions only —
    //! no sign-in is ever made.
    use super::*;

    /// A Server shop on a temp file, locked, with its Owner and a cashier.
    struct LockedShop {
        st: AppState,
        path: PathBuf,
        owner: StaffMember,
        cashier: StaffMember,
    }

    impl Drop for LockedShop {
        fn drop(&mut self) {
            self.st.store = None;
            let _ = std::fs::remove_file(&self.path);
        }
    }

    impl LockedShop {
        fn new() -> Self {
            let path = books_path("shop");
            let store = Store::open_path(&path).unwrap();
            let owner = store.list_staff().unwrap().into_iter().find(|m| m.is_owner()).unwrap();
            let cashier = StaffMember {
                id: new_id(),
                role: StaffRole::Cashier,
                role_title: "Cashier".into(),
                ..owner.clone()
            };
            let mut st = AppState::boot();
            st.store = Some(store);
            st.device_role = DeviceRole::Server;
            LockedShop { st, path, owner, cashier }
        }

        /// Some account signed in at the locked till, for `books`, at
        /// `made`: held for the Owner's PIN.
        fn hold_sign_in(&mut self, books: PathBuf, made: std::time::Instant) {
            self.st.pending_cloud_link = Some(PendingCloudLink {
                books,
                bootstrap: bootstrap("stranger-uid"),
                status_msg: String::new(),
                at: made,
            });
        }
    }

    fn books_path(tag: &str) -> PathBuf {
        kumkaj_khaynjo::test_dirs::run_root().join(format!("khaynjo-lock-sign-in-{tag}-{}.sqlite3", new_id()))
    }

    fn bootstrap(uid: &str) -> cloud_api::CloudBootstrap {
        cloud_api::CloudBootstrap {
            session: cloud_auth::AuthSession {
                local_id: uid.into(),
                email: None,
                display_name: None,
                id_token: String::new(),
                refresh_token: String::new(),
                expires_at: 0,
                origin: String::new(),
            },
            me: cloud_api::MeResponse {
                account_id: String::new(),
                username: String::new(),
                email: None,
                phone: None,
                display_name: None,
                product_code: String::new(),
                email_verified_hint: None,
            },
            plans: Vec::new(),
            billing: None,
            created_auth: false,
            shops: None,
            claim: None,
        }
    }

    /// The password was marked to be emptied since the last look.
    fn password_emptied(st: &mut AppState) -> bool {
        std::mem::take(&mut st.lock_cloud_password_stale)
    }

    /// Item 43. A sign-in made at the locked till is answered seconds later.
    /// Anyone let in meanwhile — by their PIN, a login, the emergency PIN —
    /// a lock, or another shop opened, and the answer is dropped: it was made
    /// while nobody was let in and is judged so, or not at all.
    #[test]
    fn an_unlock_a_lock_or_a_shop_switch_drops_a_sign_in_on_its_way() {
        let mut shop = LockedShop::new();
        let unlocks = [
            (shop.owner.clone(), true),
            (shop.cashier.clone(), true),
            (shop.owner.clone(), false),
            (shop.cashier.clone(), false),
        ];
        for (seq, (who, by_own_pin)) in (1u64..).zip(unlocks) {
            shop.st.set_session(None);
            let ticket = shop.st.start_cloud_sign_in(seq).unwrap();
            let _ = shop.st.unlock(who, by_own_pin);
            assert!(!shop.st.take_cloud_sign_in(&ticket), "decided after an unlock (case {seq})");
        }
        let ticket = shop.st.start_cloud_sign_in(10).unwrap();
        shop.st.set_session(None);
        assert!(!shop.st.take_cloud_sign_in(&ticket), "decided after a lock");
        let ticket = shop.st.start_cloud_sign_in(11).unwrap();
        shop.st.reset_for_other_books();
        assert!(!shop.st.take_cloud_sign_in(&ticket), "decided after a shop switch");
        // Nothing in between: the answer is decided.
        let ticket = shop.st.start_cloud_sign_in(12).unwrap();
        assert!(shop.st.take_cloud_sign_in(&ticket));
    }

    /// A shop switch leaves the expense with its one blank Cash way. It was
    /// emptied: a new shop showed no Cash / UPI under Expense and the first
    /// Save said "The ways add up to 0.00".
    #[test]
    fn a_shop_switch_keeps_one_cash_way_for_the_expense() {
        let mut shop = LockedShop::new();
        shop.st.pay_parts.push(PayPart { method: PayMethod::Upi, amount: "5".into() });
        shop.st.reset_for_other_books();
        assert_eq!(shop.st.pay_parts.len(), 1);
        assert_eq!(shop.st.pay_parts[0].method, PayMethod::Cash);
        assert!(shop.st.pay_parts[0].amount.is_empty());
        let parts = settle_pay_parts(600, &shop.st.pay_parts, "INR").unwrap();
        assert_eq!(parts, vec![(PayMethod::Cash, 600)]);
    }

    /// Item 52. Continue, Cancel, Continue with another account: only the
    /// latest sign-in's answer counts, and only once; a cancelled one counts
    /// for nothing whenever its answer comes.
    #[test]
    fn only_the_latest_sign_in_counts_and_a_cancelled_one_never() {
        let mut shop = LockedShop::new();
        let first = shop.st.start_cloud_sign_in(1).unwrap();
        shop.st.cancel_cloud_sign_in();
        let second = shop.st.start_cloud_sign_in(2).unwrap();
        assert!(!shop.st.take_cloud_sign_in(&first), "the cancelled sign-in was decided");
        assert!(shop.st.take_cloud_sign_in(&second), "the latest sign-in was lost");
        assert!(!shop.st.take_cloud_sign_in(&second), "an answer counts once");
        let third = shop.st.start_cloud_sign_in(3).unwrap();
        shop.st.cancel_cloud_sign_in();
        assert!(!shop.st.take_cloud_sign_in(&third), "decided after Cancel");
        let older = shop.st.start_cloud_sign_in(4).unwrap();
        let newer = shop.st.start_cloud_sign_in(5).unwrap();
        assert!(!shop.st.take_cloud_sign_in(&older), "an older sign-in was decided");
        assert!(shop.st.take_cloud_sign_in(&newer));
    }

    /// Review N1. The answer has arrived (the wait is already 0) but the UI
    /// has not handled it yet, so Cancel still shows. Cancel then has the
    /// ticket to drop: afterwards the answer is not decided.
    #[test]
    fn a_cancel_just_after_the_answer_arrived_drops_the_ticket() {
        let mut shop = LockedShop::new();
        assert!(!shop.st.cloud_cancel_has_work(false), "work with nothing outstanding");
        assert!(shop.st.cloud_cancel_has_work(true), "no work while a request is waited for");
        let ticket = shop.st.start_cloud_sign_in(1).unwrap();
        // The wait is 0 (answer delivered): `waiting` is false.
        assert!(
            shop.st.cloud_cancel_has_work(false),
            "Cancel returned at once with the ticket outstanding"
        );
        shop.st.cancel_cloud_sign_in();
        assert!(shop.st.cloud_sign_in.is_none(), "the ticket was kept");
        assert!(!shop.st.cloud_cancel_has_work(false), "work after the ticket was dropped");
        assert!(!shop.st.take_cloud_sign_in(&ticket), "the answer was decided after Cancel");
    }

    /// W9. Cancel's full state path (`abandon_cloud_auth_work` — what
    /// `abandon_cloud_auth` runs before it paints): stop waiting, clear
    /// progress, drop the ticket and password. A late answer for that
    /// request never reaches the screen.
    #[test]
    fn abandon_cloud_auth_work_stops_waiting_and_drops_the_ticket() {
        let mut shop = LockedShop::new();
        password_emptied(&mut shop.st);
        *cloud_auth_progress().lock().unwrap() = "Signing in…".into();
        assert!(
            !shop.st.abandon_cloud_auth_work(),
            "Cancel with nothing outstanding still did work"
        );
        assert_eq!(
            cloud_auth_progress().lock().unwrap().as_str(),
            "Signing in…",
            "progress cleared on a no-op Cancel"
        );

        let seq = begin_cloud_auth_request();
        let ticket = shop.st.start_cloud_sign_in(seq).unwrap();
        assert!(cloud_auth_busy());
        assert!(shop.st.abandon_cloud_auth_work(), "Cancel with a live request had no work");
        assert!(!cloud_auth_busy(), "still waiting after Cancel");
        assert!(
            cloud_auth_progress().lock().unwrap().is_empty(),
            "progress kept after Cancel"
        );
        assert!(shop.st.cloud_sign_in.is_none(), "the ticket was kept");
        assert!(password_emptied(&mut shop.st), "password kept after Cancel");
        assert!(!shop.st.take_cloud_sign_in(&ticket), "answer decided after Cancel");

        // A late worker answer for the cancelled request must not land.
        deliver_cloud_auth_answer(seq, CloudOnce::Forgot(Err("late".into())));
        assert!(
            cloud_once().lock().unwrap().is_none(),
            "a cancelled request's answer reached the screen"
        );

        // Same N1 case through abandon: wait already 0, ticket outstanding.
        let ticket = shop.st.start_cloud_sign_in(99).unwrap();
        cloud_auth_waiting().store(0, std::sync::atomic::Ordering::SeqCst);
        assert!(shop.st.abandon_cloud_auth_work());
        assert!(!shop.st.take_cloud_sign_in(&ticket));
        assert!(!shop.st.abandon_cloud_auth_work(), "second Cancel still had work");
    }

    /// W9. The lock-screen Cancel handler must keep calling the tested
    /// state path — paint-only drift would leave Cancel untested again.
    #[test]
    fn abandon_cloud_auth_calls_the_tested_state_path() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app/impl_06.rs");
        let text = std::fs::read_to_string(&src).unwrap();
        let start = text
            .find("fn abandon_cloud_auth(")
            .expect("abandon_cloud_auth missing");
        let body = &text[start..];
        let end = body.find("\n    fn ").unwrap_or(body.len());
        let fn_body = &body[..end];
        assert!(
            fn_body.contains("abandon_cloud_auth_work"),
            "abandon_cloud_auth no longer calls abandon_cloud_auth_work"
        );
        assert!(
            !fn_body.contains("cancel_cloud_sign_in()"),
            "abandon_cloud_auth bypasses abandon_cloud_auth_work and calls cancel_cloud_sign_in directly"
        );
    }

    /// Item 52, the worker's side. Only the request the screen waits for
    /// hands its answer over: a cancelled or older request's answer never
    /// takes the place of the newer one's (which was lost before), nor ends
    /// the newer one's wait; a catch-up's line has a slot of its own and
    /// never takes the place of a sign-in answer.
    #[test]
    fn a_cancelled_or_older_request_never_reaches_the_screen() {
        let forgot = |text: &str| CloudOnce::Forgot(Err(text.to_string()));
        let taken = || match cloud_once().lock().unwrap().take() {
            Some(CloudOnce::Forgot(Err(text))) => Some(text),
            _ => None,
        };
        let cancelled = begin_cloud_auth_request();
        cloud_auth_waiting().store(0, std::sync::atomic::Ordering::SeqCst);
        let older = begin_cloud_auth_request();
        let latest = begin_cloud_auth_request();
        deliver_cloud_auth_answer(latest, forgot("latest"));
        assert!(!cloud_auth_busy(), "still waiting after the answer");
        deliver_cloud_auth_answer(cancelled, forgot("cancelled"));
        deliver_cloud_auth_answer(older, forgot("older"));
        post_cloud_sync_note(Ok("Cloud sync: sent 1".into()));
        assert_eq!(taken().as_deref(), Some("latest"));
        assert!(cloud_sync_note().lock().unwrap().take().is_some());
        // An older answer that comes while a newer request still waits.
        let older = begin_cloud_auth_request();
        let newer = begin_cloud_auth_request();
        deliver_cloud_auth_answer(older, forgot("older"));
        assert!(cloud_auth_busy(), "an older answer ended the newer one's wait");
        assert_eq!(taken(), None);
        deliver_cloud_auth_answer(newer, forgot("newer"));
        assert_eq!(taken().as_deref(), Some("newer"));
    }

    /// An answer belongs to the books it was asked for.
    #[test]
    fn an_answer_for_other_books_counts_for_nothing() {
        let mut shop = LockedShop::new();
        let ticket = shop.st.start_cloud_sign_in(1).unwrap();
        let other = books_path("other");
        shop.st.store = Some(Store::open_path(&other).unwrap());
        assert!(!shop.st.take_cloud_sign_in(&ticket));
        shop.st.store = None;
        let _ = std::fs::remove_file(&other);
    }

    /// Item 42. The lock screen's cloud password goes whenever a sign-in
    /// ends — answered (decided or dropped) or cancelled — and whenever
    /// anyone is let in or the till locks. The e-mail stays.
    #[test]
    fn the_cloud_password_goes_when_a_sign_in_ends_or_anyone_unlocks_or_locks() {
        let mut shop = LockedShop::new();
        password_emptied(&mut shop.st); // the lock at start
        let answered = shop.st.start_cloud_sign_in(1).unwrap();
        assert!(!password_emptied(&mut shop.st), "emptied while the sign-in was on its way");
        shop.st.take_cloud_sign_in(&answered);
        assert!(password_emptied(&mut shop.st), "kept after an answer");
        let cancelled = shop.st.start_cloud_sign_in(2).unwrap();
        shop.st.cancel_cloud_sign_in();
        assert!(password_emptied(&mut shop.st), "kept after Cancel");
        shop.st.take_cloud_sign_in(&cancelled);
        assert!(password_emptied(&mut shop.st), "kept after a dropped answer");
        let _ = shop.st.unlock(shop.cashier.clone(), true);
        assert!(password_emptied(&mut shop.st), "kept after an unlock");
        let _ = shop.st.unlock(shop.owner.clone(), false);
        assert!(password_emptied(&mut shop.st), "kept after a login / emergency unlock");
        shop.st.set_session(None);
        assert!(password_emptied(&mut shop.st), "kept after a lock");
        assert!(!shop.st.lock_cloud_fields_stale, "the e-mail went too");
    }

    /// Item 44. A sign-in held for the Owner's PIN is linked by the Owner's
    /// own PIN only — on the shop device, for the shop it was made for,
    /// within ten minutes. Every other unlock (a cashier, a login, an
    /// emergency PIN or login, the cloud's own account) and every lock drops
    /// it.
    #[test]
    fn a_held_sign_in_is_linked_by_the_owners_own_pin_only() {
        let mut shop = LockedShop::new();
        let now = std::time::Instant::now();
        let here = shop.path.clone();
        shop.hold_sign_in(here.clone(), now);
        assert!(shop.st.unlock(shop.owner.clone(), true).is_some(), "the Owner's PIN did not link it");
        assert!(shop.st.pending_cloud_link.is_none());
        for (who, by_own_pin) in [(shop.cashier.clone(), true), (shop.owner.clone(), false)] {
            shop.st.set_session(None);
            shop.hold_sign_in(here.clone(), now);
            assert!(shop.st.unlock(who, by_own_pin).is_none(), "linked by another unlock");
            assert!(shop.st.pending_cloud_link.is_none(), "kept after an unlock that does not link it");
        }
        shop.st.set_session(None);
        shop.hold_sign_in(books_path("elsewhere"), now);
        assert!(shop.st.unlock(shop.owner.clone(), true).is_none(), "linked for another shop");
        if let Some(old) = now.checked_sub(std::time::Duration::from_secs(601)) {
            shop.st.set_session(None);
            shop.hold_sign_in(here.clone(), old);
            assert!(shop.st.unlock(shop.owner.clone(), true).is_none(), "linked after ten minutes");
        }
        shop.st.set_session(None);
        shop.st.device_role = DeviceRole::Client;
        shop.hold_sign_in(here.clone(), now);
        assert!(shop.st.unlock(shop.owner.clone(), true).is_none(), "linked on a Client");
        shop.st.device_role = DeviceRole::Server;
        shop.st.set_session(None);
        shop.hold_sign_in(here, now);
        shop.st.set_session(None);
        assert!(shop.st.pending_cloud_link.is_none(), "a lock kept the held sign-in");
    }

    /// 2026-12-22: back from the browser, the locked till says the sign-in
    /// worked and what is left (the Owner's PIN), for as long as that PIN
    /// may still link it — and not for another shop, once anyone is let in,
    /// after ten minutes, or once Cancel dropped it.
    #[test]
    fn a_held_sign_in_is_shown_on_the_lock_screen_while_the_pin_may_link_it() {
        let mut shop = LockedShop::new();
        let now = std::time::Instant::now();
        let here = shop.path.clone();
        assert_eq!(shop.st.held_cloud_sign_in_line(), None);
        shop.hold_sign_in(here.clone(), now);
        if let Some(link) = shop.st.pending_cloud_link.as_mut() {
            link.bootstrap.me.username = "mona".into();
        }
        let line = shop.st.held_cloud_sign_in_line().expect("a held sign-in shows");
        assert!(line.contains("mona"), "{line}");
        assert!(line.contains(&shop.st.t("enter_owner_passcode")), "{line}");
        assert!(shop.st.drop_held_cloud_sign_in());
        assert_eq!(shop.st.held_cloud_sign_in_line(), None, "Cancel left it showing");
        assert!(!shop.st.drop_held_cloud_sign_in());
        shop.hold_sign_in(books_path("elsewhere"), now);
        assert_eq!(shop.st.held_cloud_sign_in_line(), None, "shown for another shop");
        if let Some(old) = now.checked_sub(HELD_CLOUD_SIGN_IN_TTL + std::time::Duration::from_secs(1)) {
            shop.hold_sign_in(here.clone(), old);
            assert_eq!(shop.st.held_cloud_sign_in_line(), None, "shown after the PIN can no longer link it");
        }
        shop.hold_sign_in(here.clone(), now);
        shop.st.device_role = DeviceRole::Client;
        assert_eq!(shop.st.held_cloud_sign_in_line(), None, "shown on a Client");
        shop.st.device_role = DeviceRole::Server;
        let _ = shop.st.unlock(shop.owner.clone(), true);
        assert_eq!(shop.st.held_cloud_sign_in_line(), None, "shown after the Owner's PIN");
    }

    /// Cancel on the lock screen also drops a sign-in held for the PIN.
    #[test]
    fn cancel_drops_a_held_sign_in() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app/impl_06.rs");
        let text = std::fs::read_to_string(&src).unwrap();
        let start = text.find("fn abandon_cloud_auth(").expect("abandon_cloud_auth missing");
        let body = &text[start..];
        let fn_body = &body[..body.find("\n    fn ").unwrap_or(body.len())];
        assert!(fn_body.contains("drop_held_cloud_sign_in"));
    }

    /// The rules above hold for every unlock, lock and shop switch only if
    /// all of them pass through `AppState::set_session` — the one place
    /// `session` changes — and every unlock through `AppState::unlock`,
    /// which links or drops a held sign-in. Every file `include!`d into the
    /// app is read (tests may set a session directly).
    #[test]
    fn the_session_changes_only_through_set_session_and_unlock() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let main = std::fs::read_to_string(src.join("main.rs")).unwrap();
        let mut files = vec!["main.rs".to_string()];
        files.extend(main.lines().filter_map(|line| {
            let file = line.trim().strip_prefix("include!(\"")?.strip_suffix("\");")?;
            (!file.starts_with("shell_tests/")).then(|| file.to_string())
        }));
        assert!(files.len() > 30, "include! list not found in main.rs");
        let mut wrong = Vec::new();
        for file in &files {
            let text = std::fs::read_to_string(src.join(file)).unwrap();
            for (n, line) in text.lines().enumerate() {
                let code = line.trim();
                let sets = code.contains(".session = ")
                    || code.contains(".session.take(")
                    || code.contains(".session.replace(")
                    || code.contains("mut st.session")
                    || code.contains("mut self.session");
                let lets_in = code.contains("set_session(Some(");
                if (sets && code != "self.session = who;") || (lets_in && code != "self.set_session(Some(who));") {
                    wrong.push(format!("{file}:{}: {code}", n + 1));
                }
            }
        }
        assert!(wrong.is_empty(), "session changed outside set_session / unlock: {wrong:#?}");
    }

    /// The sign-in line names the person, never a plan: the account's plan
    /// was its last checkout (possibly for another of its shops), and a plan
    /// that could not be read used to show as "Free forever". What the cloud
    /// sells today follows on the status line only.
    #[test]
    fn the_sign_in_line_names_the_person_and_no_plan() {
        let shop = LockedShop::new();
        let mut signed = bootstrap("owner-uid");
        signed.me.username = "mona".into();
        signed.plans = vec![cloud_api::PlanResponse {
            plan_id: "live_cloud".into(),
            sort_order: 2,
            title: "Live cloud".into(),
            quota_gb: Some(10),
            bandwidth_band: "standard".into(),
            price_inr_paise: Some(1_000_005),
            includes_live_cloud: true,
            includes_support: false,
            configure: false,
            checkout_ready: true,
        }];
        let (welcome, status) = cloud_sign_in_lines(&shop.st, &signed);
        assert_eq!(welcome, "Signed in as mona");
        assert_eq!(status, format!("Signed in as mona | Plans: Live cloud {}", cloud_api::format_plan_price_inr(Some(1_000_005))));
        signed.created_auth = true;
        signed.plans.clear();
        let (welcome, status) = cloud_sign_in_lines(&shop.st, &signed);
        assert_eq!(welcome, format!("{} — Signed in as mona", shop.st.t("cloud_created")));
        assert_eq!(status, welcome);
        assert!(!welcome.contains("Free forever"));
    }

    /// Who signed in, with an email, and the shops the cloud lists for them.
    fn signed_in(uid: &str, email: &str, shops: &[&str]) -> cloud_api::CloudBootstrap {
        let mut b = bootstrap(uid);
        b.session.email = Some(email.into());
        b.me.email = Some(email.into());
        b.me.username = uid.into();
        b.shops = Some(
            shops
                .iter()
                .map(|id| cloud_api::CloudShop { books_id: id.to_string(), ..Default::default() })
                .collect(),
        );
        b
    }

    /// 2026-12-22, the owner's own steps: signed in as the first account
    /// (support@…), locked the till, signed in at the lock screen as a
    /// second account to buy for it — and with the Owner PIN the first
    /// account's shop became the second's. Now the second account gets
    /// nothing of this shop: no hold for the PIN, no link, no opening,
    /// whether the Owner is locked or unlocked here, and it is told whose
    /// shop this is and where its own shop is. The first account still
    /// opens it as before.
    #[test]
    fn a_second_account_at_the_lock_screen_gets_nothing_of_the_first_accounts_shop() {
        let mut shop = LockedShop::new();
        let books_id = shop.st.store.as_ref().unwrap().books_id().unwrap();
        {
            let store = shop.st.store.as_ref().unwrap();
            store.save_cloud_account_meta("acc-1", "support", "first-uid", Some("support@example.test")).unwrap();
            store.note_cloud_owner("first-uid", Some("support@example.test")).unwrap();
        }
        let second = signed_in("second-uid", "mearaj@example.test", &[]);
        for owner_unlocked in [false, true] {
            shop.st.set_session(owner_unlocked.then(|| shop.owner.clone()));
            let (verdict, _) = shop.st.cloud_sign_in_verdict(&second).unwrap();
            assert_eq!(verdict, cloud_auth::LockSignIn::OtherAccountsShop, "owner unlocked: {owner_unlocked}");
        }
        let line = shop.st.other_accounts_shop_line(&second);
        assert!(line.contains("support@example.test"), "whose shop it is: {line}");
        assert!(line.contains("mearaj@example.test"), "who signed in: {line}");
        assert!(line.contains(&shop.st.t("create_new_server")) && line.contains(&shop.st.t("setup_cloud_restore")), "{line}");
        assert!(!line.contains('{'), "a hole was left: {line}");
        let store = shop.st.store.as_ref().unwrap();
        assert_eq!(store.cloud_firebase_uid().unwrap().as_deref(), Some("first-uid"), "the link moved");

        // Signed out of the first account on this device: still the first
        // account's shop in the cloud, still nothing for the second.
        store.clear_cloud_account_meta().unwrap();
        shop.st.set_session(Some(shop.owner.clone()));
        let (verdict, _) = shop.st.cloud_sign_in_verdict(&second).unwrap();
        assert_eq!(verdict, cloud_auth::LockSignIn::OtherAccountsShop);

        // The first account opens or links it as before.
        let first = signed_in("first-uid", "support@example.test", &[&books_id]);
        let (verdict, _) = shop.st.cloud_sign_in_verdict(&first).unwrap();
        assert_eq!(verdict, cloud_auth::LockSignIn::LinkNow);
        shop.st.store.as_ref().unwrap().save_cloud_account_meta("acc-1", "support", "first-uid", None).unwrap();
        shop.st.set_session(None);
        let (verdict, _) = shop.st.cloud_sign_in_verdict(&first).unwrap();
        assert_eq!(verdict, cloud_auth::LockSignIn::OpenAsOwner);
    }

    /// The account a shop was on was deleted (owner decisions 2026-12-24).
    /// Kept for the person signing in (same verified email): nothing is
    /// held or linked, and they are told to restore it on the website
    /// first. Nothing kept: the shop is nobody's, and the Owner's PIN links
    /// it to the new account, as a shop never linked.
    #[test]
    fn a_shop_whose_account_was_deleted() {
        let mut shop = LockedShop::new();
        {
            let store = shop.st.store.as_ref().unwrap();
            store.save_cloud_account_meta("acc-1", "asha", "old-uid", Some("asha@example.test")).unwrap();
            store.note_cloud_owner("old-uid", Some("asha@example.test")).unwrap();
        }
        let mut back = signed_in("new-uid", "asha@example.test", &[]);
        back.claim = Some("kept_for_you".into());
        for owner_unlocked in [false, true] {
            shop.st.set_session(owner_unlocked.then(|| shop.owner.clone()));
            let (verdict, _) = shop.st.cloud_sign_in_verdict(&back).unwrap();
            assert_eq!(verdict, cloud_auth::LockSignIn::RestoreDeletedFirst, "owner unlocked: {owner_unlocked}");
        }
        let line = shop.st.restore_deleted_first_line(&back);
        assert!(line.contains("asha@example.test") && line.contains(&shop.st.t("cloud_delete_or_restore")), "{line}");
        assert!(!line.contains('{'), "a hole was left: {line}");
        assert_eq!(shop.st.store.as_ref().unwrap().cloud_firebase_uid().unwrap().as_deref(), Some("old-uid"), "the link moved");

        back.claim = Some("free".into());
        shop.st.set_session(None);
        let (verdict, _) = shop.st.cloud_sign_in_verdict(&back).unwrap();
        assert_eq!(verdict, cloud_auth::LockSignIn::WaitForOwnerPin);
        shop.st.set_session(Some(shop.owner.clone()));
        let (verdict, _) = shop.st.cloud_sign_in_verdict(&back).unwrap();
        assert_eq!(verdict, cloud_auth::LockSignIn::LinkNow);

        // Someone else's: as before.
        back.claim = Some("taken".into());
        let (verdict, _) = shop.st.cloud_sign_in_verdict(&back).unwrap();
        assert_eq!(verdict, cloud_auth::LockSignIn::OtherAccountsShop);
    }

    /// A shop an older build already linked to the second account: the
    /// second account no longer opens it once the cloud refused it, and the
    /// first account — the one the cloud lists it under — puts the link back
    /// with the Owner's PIN.
    #[test]
    fn a_shop_already_linked_to_the_wrong_account_goes_back_to_its_own() {
        let mut shop = LockedShop::new();
        let books_id = shop.st.store.as_ref().unwrap().books_id().unwrap();
        {
            let store = shop.st.store.as_ref().unwrap();
            store.save_cloud_account_meta("acc-2", "mearaj", "second-uid", Some("mearaj@example.test")).unwrap();
            store.note_cloud_refusal("second-uid").unwrap();
        }
        let second = signed_in("second-uid", "mearaj@example.test", &[]);
        let (verdict, _) = shop.st.cloud_sign_in_verdict(&second).unwrap();
        assert_eq!(verdict, cloud_auth::LockSignIn::OtherAccountsShop);
        let first = signed_in("first-uid", "support@example.test", &[&books_id]);
        let (verdict, _) = shop.st.cloud_sign_in_verdict(&first).unwrap();
        assert_eq!(verdict, cloud_auth::LockSignIn::WaitForOwnerPin);
        shop.st.set_session(Some(shop.owner.clone()));
        let (verdict, _) = shop.st.cloud_sign_in_verdict(&first).unwrap();
        assert_eq!(verdict, cloud_auth::LockSignIn::LinkNow);
    }

    /// The lock screen acts on the verdict: another account's shop is
    /// neither held for the PIN nor linked.
    #[test]
    fn the_lock_screen_holds_and_links_nothing_for_another_accounts_shop() {
        let ui = include_str!("../app/impl_06.rs");
        let restore = ui.find("Ok((cloud_auth::LockSignIn::RestoreDeletedFirst, _)) => {").expect("the restore arm");
        let arm = &ui[restore..restore + ui[restore..].find("Ok((cloud_auth::LockSignIn::WaitForOwnerPin").unwrap()];
        assert!(arm.contains("pending_cloud_link = None") && !arm.contains("apply_cloud_link"), "{arm}");
        let at = ui.find("Ok((cloud_auth::LockSignIn::OtherAccountsShop, _)) => {").expect("the arm");
        let arm = &ui[at..at + 700];
        assert!(arm.contains("st.pending_cloud_link = None"), "{arm}");
        assert!(!arm.contains("apply_cloud_link") && !arm.contains("PendingCloudLink {"), "{arm}");
        assert!(ui.contains("app_state().lock().unwrap().cloud_sign_in_verdict(&bootstrap)"));
    }
}
