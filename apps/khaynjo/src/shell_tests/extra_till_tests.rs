#[cfg(test)]
mod extra_till_tests {
    //! An extra till asks the shop device for table actions over the Wi‑Fi.
    //! When the shop turns one down, the till says what was asked and why —
    //! never the words it would have said had the shop done it ("Merged into
    //! T5: That table is free …" read as if the merge had happened).
    use super::*;

    const WHY: &str = "That table is free — use Move here, or Merge into it on a running table";

    /// A shop that answers every write "no", with its reason.
    struct RefusingShop;

    impl phone::Transport for RefusingShop {
        fn send(&self, _: &net::Link, _: &str, _: &str, _: &str) -> Result<serde_json::Value, net::LanError> {
            Err(net::LanError::Refused { message: WHY.into(), code: String::new() })
        }
        fn sync(&self, _: &net::Link, _: &str) -> Result<Option<net::SyncSnapshot>, net::LanError> {
            Ok(None)
        }
        fn wait(&self, _: &net::Link, rev: &str, _: u64) -> Result<String, net::LanError> {
            Ok(rev.to_string())
        }
        fn find(&self) -> Vec<net::FoundServer> {
            Vec::new()
        }
    }

    #[test]
    fn a_refused_table_action_is_named_by_what_was_asked() {
        let dir = kumkaj_khaynjo::test_dirs::run_root().join(format!("khaynjo-extra-till-{}", new_id()));
        let path = dir.join("client").join(local_servers::DB_FILENAME);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let store = Store::open_path(&path).unwrap();
        store.set_device_role("client").unwrap();
        store.set_client_device_pairing("http://192.0.2.10:7878", "device-1").unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let mut st = AppState::boot();
        st.store = Some(store);
        st.device_role = DeviceRole::Client;
        st.set_session(Some(owner));

        let asked = st
            .table_action(
                net::RunningAction::Merge { from_table_id: "t3".into(), into_table_id: "t5".into() },
                "",
                "Merged into T5",
                phone::Follow::Refresh,
            )
            .unwrap();
        assert!(matches!(asked, Acted::Sent), "an extra till asks the shop");
        phone::pass(st.store.as_ref().unwrap(), &RefusingShop);
        let answers: Vec<phone::Done> = phone::take_done()
            .into_iter()
            .filter(|d| d.reply.as_ref().is_err_and(|e| e.to_string() == WHY))
            .collect();
        assert_eq!(answers.len(), 1, "the shop's no comes back once");
        assert_eq!(answers[0].label, "Merge tables");
        assert_eq!(answers[0].done, "Merged into T5", "kept for when the shop does it");
        let said = locale::shown_failure("en", &answers[0].label, ": ", WHY);
        assert_eq!(said.text, format!("Merge tables: {WHY}"));
        st.store = None;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every table action has a name the packs translate: a message key
    /// says it in English exactly as the code names it.
    #[test]
    fn every_table_request_name_is_a_message_key() {
        use net::RunningAction as A;
        let id = || "x".to_string();
        let asked = [
            A::Cancel { line_id: id(), qty_milli: None, reason: id(), prepared: false },
            A::CancelBatch { line_ids: vec![], reason: id(), prepared: false },
            A::Complimentary { line_id: id(), on: true, reason: id() },
            A::Complimentary { line_id: id(), on: false, reason: id() },
            A::MoveLines { line_ids: vec![], to_table_id: id() },
            A::Split { line_ids: vec![] },
            A::MoveTable { from_table_id: id(), to_table_id: id() },
            A::Merge { from_table_id: id(), into_table_id: id() },
            A::PrintBill { table_id: id() },
            A::PrintCounterBill { lines: vec![], place: id(), reprint: false },
            A::TableReady { table_id: id() },
            A::SeatTable { table_id: id() },
            A::UndoBill { table_id: id() },
            A::BumpPending { table_id: id(), product_id: id(), delta_milli: 1000, area: id(), station_id: None },
            A::SeatPending { table_id: id(), lines: vec![] },
            A::ReseatPending { from_table_id: id(), to_table_id: id() },
            A::FireCourse { table_id: id(), course_no: 1 },
            A::HoldLine { line_id: id(), held: true },
            A::HoldLine { line_id: id(), held: false },
            A::WaiterCall { table_id: id(), kind: id() },
            A::ClearWaiterCall { table_id: id() },
            A::SetLinePricing { line_id: id(), unit_price_paise: 1, line_total_paise: -1 },
            A::SetLineStation { line_id: id(), station_id: id() },
        ];
        let english = include_str!("../locale.rs");
        for action in &asked {
            let name = action.request_name();
            let keyed = english
                .lines()
                .map(str::trim_start)
                .any(|l| l.starts_with("\"msg_req_") && l.ends_with(&format!("=> \"{name}\",")));
            assert!(keyed, "{action:?}: \"{name}\" has no msg_req_ key");
        }
    }
}
