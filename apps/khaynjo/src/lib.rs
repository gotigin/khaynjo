//! Kumkaj business core: money, fiscal packs, the local store, and LAN sync.
//!
//! The Makepad shell lives in the binary. This library is what tests and the
//! shell both call, so the public API is the product — not a pile of helpers
//! that only exist to be compiled.

#[cfg(target_os = "android")]
pub use makepad_widgets;

pub mod books_op;
pub mod business_day;
pub mod diag;
pub mod endpoints;
pub mod domain;
pub mod entity_template;
pub mod fiscal;
pub mod locale;
pub mod local_servers;
pub mod lan_images;
pub mod media;
pub mod cloud_api;
pub mod cloud_auth;
pub mod cloud_auth_inapp;
pub mod cloud_sync;
pub mod cloud_photos;
pub mod cloud_controls;
pub mod cloud_view;
pub mod cloud_restore;
pub mod food_photos;
pub mod menu_images;
pub mod lan_ws;
pub mod locks;
pub mod write_turns;
pub mod net;
pub mod notify;
pub mod sms_gateway;
pub mod setup_file;
pub mod wa_connect;
pub mod phone;
pub mod privacy_policy;
pub mod precise;
pub mod os_paper;
pub mod print_share;
// The Windows print API, called directly (no helper process). Its plain
// arithmetic is tested on every system.
#[cfg(any(target_os = "windows", test))]
pub mod print_win;
// An OS-document job as one PDF for CUPS, and a bill sent on WhatsApp.
pub mod slip_pdf;
#[cfg(target_os = "android")]
pub mod print_android;
pub mod print_bt;
pub mod print_usb;
pub mod receipt_raster;
pub mod schemes;
pub mod snack;
pub mod startup;
pub mod store_package;
pub mod shop_lock;
pub mod store;
pub mod suggest;
#[doc(hidden)]
pub mod test_dirs;
pub mod thumbs;
pub mod uninstall_wipe;
pub mod upi_qr;
pub mod app_update;

// Android packaging compiles this library as the cdylib. The desktop
// binary's `app_main!` is not in that library, so Activity.onCreate
// finds no native method and the process dies at launch.
#[cfg(target_os = "android")]
#[path = "main.rs"]
mod shell;
