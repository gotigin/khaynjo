// Production Windows: GUI subsystem (no console). Dev keeps a console for logs.
// `kumkaj_hide_console` is set by build.rs when KUMKAJ_ENV=production.
#![cfg_attr(
    all(target_os = "windows", kumkaj_hide_console),
    windows_subsystem = "windows"
)]

pub use makepad_widgets;

// Android compiles this file into the library (`crate`). Desktop binary
// links the same package's library as `kumkaj_khaynjo`.
#[cfg(target_os = "android")]
use crate::{
    app_update, books_op, endpoints, business_day, cloud_api, cloud_auth, cloud_auth_inapp, cloud_controls, cloud_photos, cloud_restore, cloud_sync, cloud_view, diag, domain,
    entity_template, fiscal, food_photos, locale, local_servers, lan_images, menu_images, net,
    notify, os_paper, phone, precise, privacy_policy, print_share, receipt_raster, schemes, snack,
    setup_file, sms_gateway, startup, shop_lock, store, store_package, suggest, thumbs, upi_qr, wa_connect,
};
#[cfg(not(target_os = "android"))]
use kumkaj_khaynjo::{
    app_update, books_op, endpoints, business_day, cloud_api, cloud_auth, cloud_auth_inapp, cloud_controls, cloud_photos, cloud_restore, cloud_sync, cloud_view, diag, domain,
    entity_template, fiscal, food_photos, locale, local_servers, lan_images, menu_images, net,
    notify, os_paper, phone, precise, privacy_policy, print_share, receipt_raster, schemes, snack,
    setup_file, sms_gateway, startup, shop_lock, store, store_package, suggest, thumbs, uninstall_wipe, upi_qr, wa_connect,
};
use snack::SnackKind;

use domain::{
    new_id, AttachmentEntity, Cart, CartLine, CounterDeskSnapshot, CounterEdit, Customer, DiningTable, KotStatus,
    Money, MoneyLane, MoneyMoveKind, OrderType, PayMethod, Product, Sale, SaleRevision,
    StaffFeatures, StaffMember, StaffRole, VenueMode,
};
use fiscal::{FiscalSettings, TaxPricing};
use locale::{LanguageSource, LocaleSettings, CURRENCIES, LANGUAGES};
use local_servers::LocalServerInfo;
use books_op::BooksOp;
use store::{manual_backup_file_name, Store};
use makepad_widgets::makepad_platform::event::finger::TouchState;
use makepad_widgets::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The shell's `Mutex`: std's, except a lock is never reported poisoned.
///
/// A panic on any thread while it held a lock used to poison it, and every
/// later `.lock().unwrap()` on the UI thread then panicked as well — one
/// background failure froze the till for good, and on Android each of those
/// panics was a crash (Play review "keeps crashing", 2026-11-10). The values
/// behind these locks stay usable after a panic (whole fields rewritten, no
/// half-built invariants), so the guard is handed back instead. Every file
/// `include!`d below shares this type; library modules keep std's.
struct Mutex<T: ?Sized>(std::sync::Mutex<T>);

impl<T> Mutex<T> {
    const fn new(value: T) -> Self {
        Self(std::sync::Mutex::new(value))
    }
}

impl<T: ?Sized> Mutex<T> {
    fn lock(&self) -> std::sync::LockResult<std::sync::MutexGuard<'_, T>> {
        Ok(self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
    }

    fn try_lock(&self) -> std::sync::TryLockResult<std::sync::MutexGuard<'_, T>> {
        match self.0.try_lock() {
            Err(std::sync::TryLockError::Poisoned(poisoned)) => Ok(poisoned.into_inner()),
            other => other,
        }
    }
}

use std::time::{Duration, Instant};

// Desktop: intercept `--uninstall-wipe …` before Makepad opens a window
// (MSI / "Delete books data" call this while the exe is still installed).
#[cfg(not(target_os = "android"))]
fn main() {
    if uninstall_wipe::try_run() {
        return;
    }
    desktop_entry::app_main();
}

#[cfg(not(target_os = "android"))]
mod desktop_entry {
    use super::App;
    use makepad_widgets::*;
    app_main!(App);
}

#[cfg(target_os = "android")]
app_main!(App);

// Logical modules (runtime, app_state, widgets, …) — one scope via include!.
include!("runtime.rs");
include!("app_state.rs");
include!("types.rs");
include!("info_help.rs");
include!("amount_visibility.rs");
include!("app_state_impl.rs");
include!("ui_script.rs");
include!("helpers.rs");
include!("focus_chain.rs");
include!("widgets/product_menu_floor.rs");
include!("widgets/report_sidebar.rs");
include!("widgets/pick_lists.rs");
include!("popup.rs");
include!("selection_menu.rs");
include!("helpers_books.rs");
include!("widgets/catalog_cart.rs");
include!("widgets/counter_drafts_list.rs");
include!("widgets/sales_people.rs");
include!("widgets/misc_lists.rs");
include!("app/defs.rs");
include!("app/impl_01.rs");
include!("app/impl_02.rs");
include!("app/impl_03.rs");
include!("app/impl_04.rs");
include!("app/impl_05.rs");
include!("app/impl_06.rs");
include!("app/impl_07.rs");
include!("app/impl_08.rs");
include!("app/cloud_restore_ui.rs");
include!("app/cloud_view_ui.rs");
include!("app/setup_file_ui.rs");
include!("helpers_image.rs");
include!("app/chevrons.rs");
include!("app/counter_drafts.rs");
include!("app/send_kot.rs");
include!("app/updates_ui.rs");
include!("app/match_event.rs");
include!("smoke_script.rs");
include!("app/main_impl.rs");
include!("shell_tests/nav_order_tests.rs");
include!("shell_tests/order_desk_tests.rs");
include!("shell_tests/kitchen_dropdown_tests.rs");
include!("shell_tests/ux_rules_tests.rs");
include!("shell_tests/menu_window_tests.rs");
include!("shell_tests/floor_tests.rs");
include!("shell_tests/info_help_layout_tests.rs");
include!("shell_tests/sheet_press_tests.rs");
include!("shell_tests/background_repaint_tests.rs");
include!("shell_tests/popup_tests.rs");
include!("shell_tests/counter_wip_tests.rs");
include!("shell_tests/backup_activity_tests.rs");
include!("shell_tests/lock_cloud_sign_in_tests.rs");
include!("shell_tests/cloud_client_tests.rs");
include!("shell_tests/extra_till_tests.rs");
include!("shell_tests/extra_till_session_tests.rs");
include!("shell_tests/cart_row_fields_tests.rs");
include!("shell_tests/picked_dish_tests.rs");
include!("shell_tests/ticket_reload_tests.rs");
