#[cfg(test)]
mod backup_activity_tests {
    //! The Backup screen's "Recent activity" reads as plain words: no record
    //! ids, no amounts in paise, no `cust=-` (2026-12-22: it showed
    //! "sale.finalize 2027e6dd-0f50-… 25000 cash cust=-").
    use super::*;

    fn ev(action: &str, detail: &str) -> domain::AuditEvent {
        domain::AuditEvent {
            id: new_id(),
            created_at: "2026-12-22T11:07:00+05:30".into(),
            actor_id: new_id(),
            actor_name: "Asha".into(),
            action: action.into(),
            detail: detail.into(),
        }
    }

    fn line(action: &str, detail: &str) -> String {
        let fiscal = FiscalSettings::default();
        let money = |p: i64| Money(p).format_localized("INR", &fiscal);
        audit_line_plain("en", &ev(action, detail), &money, &fiscal)
    }

    #[test]
    fn a_paid_bill_reads_as_amount_and_how_it_was_paid() {
        let id = new_id();
        assert_eq!(line("sale.finalize", &format!("{id} 25000 cash cust=-")), "Asha · Bill paid · ₹250.00 · Cash");
        let l = line("sale.finalize", &format!("{id} charged=25000 lines=25040 round=-40 upi cust={id}"));
        assert!(l.starts_with("Asha · Bill paid · ₹250.00 · "), "{l}");
        assert!(!l.contains(&id) && !l.contains("25000") && !l.contains('='), "{l}");
    }

    #[test]
    fn ids_and_built_in_english_never_show() {
        let id = new_id();
        for (action, detail) in [
            ("kot.advance", format!("{id} -> preparing")),
            ("sale.void", format!("{id}: wrong table")),
            ("sale.amend", format!("{id}: price fix · was 25000 now 20000 · rev {id}")),
            ("owner.setup", "Owner PIN set on this shop".to_string()),
            ("some.new_thing", format!("{id} 999")),
        ] {
            let l = line(action, &detail);
            assert!(!l.contains(&id) && !l.contains(action) && !l.contains("999"), "{action}: {l}");
            assert!(!l.contains("Owner PIN set"), "{action}: {l}");
        }
        assert_eq!(line("sale.void", &format!("{id}: wrong table")), "Asha · Bill cancelled · wrong table");
        assert_eq!(
            line("sale.amend", &format!("{id}: price fix · was 25000 now 20000 · rev {id}")),
            "Asha · Bill changed · price fix · ₹250.00 → ₹200.00"
        );
        assert_eq!(line("menu.add", "Mineral Water"), "Asha · Dish added · Mineral Water");
        assert_eq!(line("kot.send", "T1 · 1 ticket(s)"), "Asha · Sent to kitchen · T1");
    }

    #[test]
    fn every_action_the_books_write_has_a_plain_name() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = Vec::new();
        for entry in std::fs::read_dir(&src).unwrap().flatten() {
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            for (i, l) in text.lines().enumerate() {
                if !(l.contains("audit(") || l.contains("audit_as(") || l.contains("audit_events")) {
                    continue;
                }
                let chunk: String = text.lines().skip(i).take(12).collect::<Vec<_>>().join("\n");
                for part in chunk.split('"').skip(1).step_by(2) {
                    let looks = part.contains('.')
                        && part.chars().all(|c| c.is_ascii_lowercase() || c == '.' || c == '_')
                        && !part.starts_with('.')
                        && !part.ends_with('.');
                    // A customer message campaign has no plainer name than
                    // "Other change" yet.
                    if looks && part != "crm.campaign" && audit_action_key(part) == "act_other" {
                        missing.push(part.to_string());
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "audit actions shown as \"Other change\": {missing:?}");
    }
}
