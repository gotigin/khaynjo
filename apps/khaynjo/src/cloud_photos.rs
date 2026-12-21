//! Photo sync with Khaynjo Cloud (owner plan 2026-12-21, step 8).
//!
//! Runs at the end of a sync round on the shop's Server (never on a Client
//! till). Sending: each photo file goes up once, and again when it changed;
//! a photo deleted here is deleted in the cloud. Fetching: after a restore
//! or a till's first pull, the cloud's photos missing here come down. Only
//! WebP and AVIF of at most 500 KB go: the app stores its photos as WebP
//! sized to fit, so a larger or other file is an odd one and stays local.
//!
//! Nothing here stops a round: a failure is logged and tried next round.
//! A round moves a few photos at most, so a shop's first upload of a whole
//! menu goes over a few minutes, not in one long round.

use crate::cloud_api;
use crate::store::{is_webp_or_avif, LocalPhoto, Store, MAX_CLOUD_PHOTO_BYTES};

/// Photos sent (or deleted) in one round.
const SENDS_PER_ROUND: usize = 20;
/// Photos fetched in one round.
const FETCHES_PER_ROUND: usize = 40;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhotoReport {
    pub sent: usize,
    pub deleted: usize,
    pub fetched: usize,
    /// Files that stay on this device only (not WebP/AVIF, or over 500 KB).
    pub skipped: usize,
}

fn warn(what: &str, e: impl std::fmt::Display) {
    crate::diag::warn(crate::diag::Cat::Sync, "cloud_photos", format!("{what}: {e}"));
}

/// The cloud has no photo storage, or this shop may not send: stop quietly.
fn stop_here(e: &cloud_api::CloudError) -> bool {
    e.code == "photos_off" || crate::cloud_sync::not_entitled(e).is_some() || e.http == 0
}

/// Fetch the cloud's photos missing here, if a restore or first pull asked
/// for them. Allowed whenever pulling is.
pub fn fetch_missing(store: &Store, id_token: &str, books_id: &str, report: &mut PhotoReport) -> Result<(), String> {
    if !store.photos_fetch_wanted()? || store.is_client_device()? {
        return Ok(());
    }
    let listed = match cloud_api::sync_list_photos(id_token, books_id) {
        Ok(l) => l,
        Err(e) => {
            if e.code == "photos_off" {
                store.set_photos_fetch_wanted(false)?;
            } else {
                warn("list", &e);
            }
            return Ok(());
        }
    };
    let mut left = 0usize;
    for photo in listed {
        if !crate::store::cloud_photo_name_ok(&photo.name) || !matches!(photo.kind.as_str(), "item" | "brand") {
            continue;
        }
        let dir = store.photo_dir(&photo.kind)?;
        let path = dir.join(&photo.name);
        if path.is_file() {
            continue;
        }
        if report.fetched >= FETCHES_PER_ROUND {
            left += 1;
            continue;
        }
        let bytes = match cloud_api::sync_get_photo(id_token, books_id, &photo.kind, &photo.name) {
            Ok(b) => b,
            Err(e) if e.http == 404 => continue,
            Err(e) => {
                warn("fetch", &e);
                if stop_here(&e) {
                    return Ok(());
                }
                left += 1;
                continue;
            }
        };
        if bytes.len() as u64 > MAX_CLOUD_PHOTO_BYTES || !is_webp_or_avif(&bytes) {
            continue;
        }
        let tmp = path.with_extension("part");
        std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        // Came from the cloud as it is there: nothing to send back.
        if let Some(local) = store
            .local_photo_files()?
            .into_iter()
            .find(|p| p.kind == photo.kind && p.name == photo.name)
        {
            store.mark_photo_sent(books_id, &local, &photo.sha256)?;
        }
        report.fetched += 1;
    }
    if left == 0 {
        store.set_photos_fetch_wanted(false)?;
    }
    Ok(())
}

/// Send new and changed photos and delete removed ones. Only for the device
/// that holds the writer lease.
pub fn send_changes(
    store: &Store,
    id_token: &str,
    books_id: &str,
    device_id: &str,
    report: &mut PhotoReport,
) -> Result<(), String> {
    if store.is_client_device()? {
        return Ok(());
    }
    let local = store.local_photo_files()?;
    let mut sent = store.sent_photos(books_id)?;
    let mut budget = SENDS_PER_ROUND;

    for p in &local {
        let key = (p.kind.to_string(), p.name.clone());
        let was = sent.remove(&key);
        if was == Some((p.size, p.mtime)) {
            continue;
        }
        if p.size > MAX_CLOUD_PHOTO_BYTES {
            report.skipped += 1;
            continue;
        }
        if budget == 0 {
            continue;
        }
        let bytes = match std::fs::read(&p.path) {
            Ok(b) => b,
            Err(_) => continue,
        };
        if !is_webp_or_avif(&bytes) || bytes.len() as u64 > MAX_CLOUD_PHOTO_BYTES {
            report.skipped += 1;
            continue;
        }
        budget -= 1;
        match cloud_api::sync_put_photo(id_token, books_id, device_id, p.kind, &p.name, &bytes) {
            Ok(answer) => {
                let sha = answer.get("sha256").and_then(|v| v.as_str()).unwrap_or("");
                store.mark_photo_sent(books_id, p, sha)?;
                report.sent += 1;
            }
            Err(e) => {
                warn("send", &e);
                if stop_here(&e) {
                    return Ok(());
                }
                if e.code == "photo_invalid" {
                    report.skipped += 1;
                }
            }
        }
    }

    // What is left in `sent` went up once and is gone here now.
    for ((kind, name), _) in sent {
        if budget == 0 {
            break;
        }
        budget -= 1;
        match cloud_api::sync_delete_photo(id_token, books_id, device_id, &kind, &name) {
            Ok(_) => {
                store.forget_photo_sent(books_id, &kind, &name)?;
                report.deleted += 1;
            }
            Err(e) => {
                warn("delete", &e);
                if stop_here(&e) {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

/// Photos waiting to go up (new or changed), for a status line.
pub fn waiting(store: &Store, books_id: &str) -> Result<usize, String> {
    let sent = store.sent_photos(books_id)?;
    Ok(store
        .local_photo_files()?
        .iter()
        .filter(|p: &&LocalPhoto| {
            p.size <= MAX_CLOUD_PHOTO_BYTES && sent.get(&(p.kind.to_string(), p.name.clone())) != Some(&(p.size, p.mtime))
        })
        .count())
}
