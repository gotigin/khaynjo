#[cfg(test)]
mod background_repaint_tests {
    //! The item form's photo (Menu → Photo) is painted outside draw, from
    //! `paint_menu_draft_thumb`. Its small copy is made on a worker, so the
    //! first paint after a pick shows name initials; when the copy lands only
    //! a repaint shows it. A redraw alone kept the initials until some other
    //! tap ran sync_chrome (owner, 2026-12-22: "adding photo doesn't update
    //! the UI"). These checks keep that repaint in place on every platform.

    /// The block that answers "a photo copy is ready" (thumbs or the Server's
    /// LAN copy), from its `if` to the next `if matches!(event, …)`.
    fn thumb_ready_block() -> &'static str {
        let src = include_str!("../app/main_impl.rs");
        let start = src
            .find("if matches!(event, Event::Signal) && (thumbs::take_ready() || lan_images::take_ready())")
            .expect("thumb-ready handler");
        let rest = &src[start + 1..];
        let end = rest.find("if matches!(event, Event::Signal)").expect("next Signal block");
        &rest[..end]
    }

    #[test]
    fn a_landed_photo_copy_repaints_the_item_form_photo() {
        assert!(
            thumb_ready_block().contains("self.paint_menu_draft_thumb(cx)"),
            "a picked photo must show as soon as its copy is made, not after the next tap"
        );
    }

    /// One painter for the form's photo: sync_chrome uses the same function,
    /// so the two can never disagree about what the preview shows.
    #[test]
    fn sync_chrome_paints_the_form_photo_through_the_one_painter() {
        let body = include_str!("../app/impl_02.rs");
        assert!(body.contains("self.paint_menu_draft_thumb(cx);"));
        assert!(
            !body.contains("ids!(draft_preview)"),
            "paint the form's photo through paint_menu_draft_thumb only"
        );
    }

    /// Same fault, books jobs: their progress row and Cancel were painted
    /// only while busy, so Backup kept "Creating backup…" after "Backup
    /// created". Every job result taken on a wake brings the row down.
    #[test]
    fn an_ended_books_job_takes_its_progress_row_down() {
        let src = include_str!("../app/main_impl.rs");
        for slot in [
            "backup_once",
            "restore_once",
            "csv_import_once",
            "backup_copy_once",
            "aggregator_import_once",
            "diag_export_once",
            "shelf_mat_once",
        ] {
            let at = src
                .find(&format!("if let Some(result) = {slot}().lock().unwrap().take() {{"))
                .unwrap_or_else(|| panic!("{slot} handler"));
            let head = &src[at..at + 160];
            assert!(head.contains("job_ended = true;"), "{slot} must mark the job ended");
        }
        assert!(src.contains("if job_ended {\n                self.paint_submit_busy_chrome(cx);"));
        // A job is not busy any more by the time its result can be taken.
        let rt = include_str!("../runtime.rs");
        let at = rt.find("*backup_once().lock().unwrap() = Some(result);").unwrap();
        assert!(rt[..at].rfind("backup_busy().store(false").is_some_and(|b| at - b < 200));
    }
}
