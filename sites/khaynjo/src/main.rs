//! khaynjo.com — Khaynjo's site as a fullpage Makepad 2 app (wasm in the
//! browser; the same crate runs native for previews and as an offline
//! presenter in a restaurant). Story: apps/khaynjo/docs/KHAYNJO_WEBSITE.md.
//! Copied from sites/kumkaj, then diverged (copy-then-diverge; no shared
//! site engine).
//!
//! One scrolling page (redesign 2026-11-12; was a 10-slide deck): sticky
//! top bar with section links and the Play CTA; sections hero · menus ·
//! how · features · offline · pricing · faq · closing · footer.
//!
//! Native preview helpers (ignored in the browser):
//! - `SITE_PREVIEW=390x844:menus` opens a 390×844 window scrolled to a
//!   section (id, old chapter id, or nothing for the top).
//! - `SITE_SHELF_QUERY=Antigua` fills the world-shelf search (with preview).
//! - `SITE_LINKS=local` sends the kumkaj.com link to the local wasm server.
//!
//! In the browser, `#menus` (or an old chapter link such as `#kot`) opens
//! that section; a page served from 127.0.0.1 / localhost links back to the
//! local kumkaj.com (:8010).

pub use makepad_widgets;

use makepad_widgets::*;
use std::collections::{HashMap, HashSet};

mod floor;
use floor::Visit;

mod world_shelf;
use world_shelf::{WorldDish, WORLD};

mod locale;

#[path = "../../_shared/i18n/site_i18n.rs"]
mod site_i18n;
use site_i18n::{FitSizes, ScriptGroup, SiteLang};

mod auth_face;
use auth_face::AuthFace;

app_main!(App);

include!("ui.rs");

// ---- Owner switches (docs/WEBSITES.md §7 launch gates, §8 owner inputs) --

/// `kot-autoprint` and the multi-device half of `offline-lan` wait for the
/// owner's real-hardware LAN pilot (docs/PRODUCTION_STATE_FOR_OFFLINE_USAGE.md
/// §3; KHAYNJO_WEBSITE.md §5 "Gate").
const LAN_PILOT_PASSED: bool = false;

/// Play + Microsoft Store listings are live. Linux / AUR still later.
const DOWNLOADS_LIVE: bool = true;
const DOWNLOAD_URL: &str = "https://play.google.com/store/apps/details?id=com.khaynjo";
const MICROSOFT_STORE_URL: &str =
    "https://apps.microsoft.com/detail/9n89hx706mqt";

/// TODO(owner): Khaynjo's WhatsApp Business number — digits only, with the
/// country code (no "+", no spaces). Agents must not invent one. Until it
/// is set, the button says the demo line is coming and shows the message.
const WHATSAPP_NUMBER: Option<&str> = None;
const WHATSAPP_MESSAGE: &str = "Khaynjo demo — restaurant type, tables, city";

/// Same-host legal pages (deploy-firebase.sh stages them next to the wasm).
const PRIVACY_PATH: &str = "/privacy";
const TERMS_PATH: &str = "/terms";
const CANCELLATION_PATH: &str = "/cancellation";
const PHOTO_CREDITS_PATH: &str = "/photo-credits";
const SHOP_PATH: &str = "/shop";
const ACCOUNT_PATH: &str = "/account";
const PUBLIC_HOST: &str = "https://khaynjo.com";

// ---- Sections ----------------------------------------------------------

/// Page sections in order: (hash id, widget path).
const SECTIONS: [(&str, &[LiveId]); 8] = [
    ("top", ids!(hero)),
    ("menus", ids!(menus)),
    ("how", ids!(how)),
    ("features", ids!(features)),
    ("offline", ids!(offline)),
    ("pricing", ids!(pricing)),
    ("faq", ids!(faq)),
    ("start", ids!(closing)),
];

/// Links from the old 10-chapter deck keep landing somewhere sensible.
const OLD_CHAPTERS: [(&str, &str); 10] = [
    ("rush", "top"),
    ("order", "how"),
    ("kot", "how"),
    ("kitchen", "how"),
    ("changes", "features"),
    ("settle", "how"),
    ("dayclose", "how"),
    ("menu", "menus"),
    ("offline", "offline"),
    ("start", "start"),
];

/// Top-bar links → section ids.
const NAV_LINKS: [(&[LiveId], &str); 6] = [
    (ids!(go_menus), "menus"),
    (ids!(go_how), "how"),
    (ids!(go_features), "features"),
    (ids!(go_offline), "offline"),
    (ids!(go_pricing), "pricing"),
    (ids!(go_faq), "faq"),
];

/// Hidden until first-paint warmup ends — keeps Mali-T830 WebGL from compiling
/// the whole long page + shelf Images + WorldFont in one wave (blank cream).
const DEFERRED_FIRST_PAINT: [&[LiveId]; 8] = [
    ids!(floor_card),
    ids!(menus),
    ids!(how),
    ids!(features),
    ids!(offline),
    ids!(pricing),
    ids!(faq),
    ids!(closing),
];

/// Each band's content column; side padding / max width set per tier.
const WRAPS: [&[LiveId]; 9] = [
    ids!(hero_wrap),
    ids!(menus_wrap),
    ids!(how_wrap),
    ids!(features_wrap),
    ids!(offline_wrap),
    ids!(pricing_wrap),
    ids!(faq_wrap),
    ids!(closing_wrap),
    ids!(footer_wrap),
];

/// Floor toy tables: path and example running bill (₹).
const TABLES: [(&[LiveId], u32); 6] = [
    (ids!(floor.t1), 640),
    (ids!(floor.t2), 1240),
    (ids!(floor.t3), 380),
    (ids!(floor.t4), 880),
    (ids!(floor.t5), 1560),
    (ids!(floor.t6), 520),
];
/// The floor opens mid-lunch, one table in each colour but Paid.
const OPENING_FLOOR: [Visit; 6] = [
    Visit::Free,
    Visit::Occupied,
    Visit::InKitchen,
    Visit::FoodReady,
    Visit::Served,
    Visit::BillPrinted,
];
const TILE_LAYERS: [LiveId; 7] = [
    live_id!(bg_free),
    live_id!(bg_seated),
    live_id!(bg_kitchen),
    live_id!(bg_ready),
    live_id!(bg_served),
    live_id!(bg_bill),
    live_id!(bg_paid),
];

/// App layout floor: design for ≥320 CSS px (360 is the common Android phone width). Narrower viewports scroll
/// horizontally (web shell CSS); native still lays out at this width.
const MIN_WIDTH: f64 = 320.0;

/// Rows that sit side by side only when the content column is at least
/// this wide (px), and stack otherwise.
/// Do **not** list shelf PagerBtns here — under ~520 px that turns each
/// chip into its own row (phone 2026-11-20). `shelf_bar` is one ScrollX
/// strip of Fit chips (play/pause icons + speed number).
/// The two CTA rows are not here: they go side by side when both buttons
/// fit their own column in the language shown (`CTA_BLOCKS`, `fit_cta`).
const ROWS: [(&[LiveId], f64); 19] = [
    (ids!(hero_row), 900.0),
    (ids!(visit_key), 760.0),
    (ids!(key_r0), 0.0),
    (ids!(step_order), 820.0),
    (ids!(step_kot), 820.0),
    (ids!(kitchen_head), 820.0),
    (ids!(kds), 640.0),
    (ids!(step_settle), 820.0),
    (ids!(step_close), 820.0),
    (ids!(feat_r0), 640.0),
    (ids!(feat_r1), 640.0),
    (ids!(feat_r2), 640.0),
    (ids!(feat_r3), 640.0),
    (ids!(offline_row), 860.0),
    (ids!(price_row), 720.0),
    (ids!(faq_r0), 720.0),
    (ids!(faq_r1), 720.0),
    (ids!(faq_r2), 720.0),
    // Footer brand+links stack in ui.rs (flow Down). Links stay one row until phone.
    (ids!(footer_links), 720.0),
];
/// Hero / closing CTA blocks: each has `store_row` (Play + Microsoft) then WhatsApp.
/// All three buttons share one line whenever they fit (owner, 2026-12-22: no
/// early wrap with room to spare); else the store pair keeps one line with
/// WhatsApp under it; only a column too narrow for the pair stacks all three.
const CTA_BLOCKS: [&[LiveId]; 2] = [ids!(hero_cta), ids!(close_cta)];
/// Room a CTA button takes beyond its text: PrimaryBtn's 22 + 22 px padding
/// and 2 + 2 px label margin (SecondaryBtn is 4 px less — this errs on stacking).
const CTA_CHROME: f64 = 48.0;
/// Spacing between the two store buttons.
const CTA_GAP: f64 = 12.0;
/// Room a floor-tile status word keeps spare on its line (fit_copy): the flow
/// wraps a word a few px before the width `text_width` measures for it.
const TILE_WORD_SLACK: f64 = 6.0;
/// Fixed-width props: (path, desk width, the min width of their row).
/// When the row stacks, the prop goes full width.
const PROPS: [(&[LiveId], f64, f64); 6] = [
    (ids!(floor_card), 520.0, 900.0),
    (ids!(order_card), 380.0, 820.0),
    (ids!(ticket), 340.0, 820.0),
    (ids!(bill), 380.0, 820.0),
    (ids!(drawer), 380.0, 820.0),
    (ids!(status_card), 400.0, 860.0),
];
/// Top-bar section links (six labels + brand + Get it free) need this width
/// or the CTA is cropped on the right (desk evidence 2026-11-22 at ~1100–1200).
const NAV_LINKS_FROM: f64 = 1280.0;
/// Draws `fit_copy` keeps measuring after the language, the window or the
/// floor words change (script faces load a few frames after the switch).
const FIT_FRAMES: u16 = 120;

const MAX_CONTENT: f64 = 1160.0;
const MAX_CONTENT_WIDE: f64 = 1280.0;

/// Fixed card width + gap for the world parade (must match ShelfSlot / spacing).
const SHELF_CARD_W: f64 = 200.0;
const SHELF_GAP: f64 = 12.0;
const SHELF_PITCH: f64 = SHELF_CARD_W + SHELF_GAP;
/// Left inset so a paused/reset strip shows a full first card with a clear
/// right-edge peek of the next — not a flush crop that reads as a layout bug
/// on a phone (evidence 2026-11-22). 16 px keeps the peek off the content edge.
const SHELF_EDGE_INSET: f64 = 16.0;
/// Parade speed: level 0 = still, then +SHELF_SPEED_STEP px/s per click.
/// Cap is high so a long press of + can race the strip; default stays gentle.
const SHELF_SPEED_STEP: f64 = 40.0;
const SHELF_SPEED_MAX_LEVEL: u8 = 24;
const SHELF_SPEED_DEFAULT_LEVEL: u8 = 2;
/// Parade slots (abs-positioned shells) and the card path under each.
const SHELF_SLOTS: [&[LiveId]; 10] = [
    ids!(menus.s0),
    ids!(menus.s1),
    ids!(menus.s2),
    ids!(menus.s3),
    ids!(menus.s4),
    ids!(menus.s5),
    ids!(menus.s6),
    ids!(menus.s7),
    ids!(menus.s8),
    ids!(menus.s9),
];
const SHELF_CARDS: [&[LiveId]; 10] = [
    ids!(menus.s0.card),
    ids!(menus.s1.card),
    ids!(menus.s2.card),
    ids!(menus.s3.card),
    ids!(menus.s4.card),
    ids!(menus.s5.card),
    ids!(menus.s6.card),
    ids!(menus.s7.card),
    ids!(menus.s8.card),
    ids!(menus.s9.card),
];
const SHELF_SLOT_COUNT: usize = 10;
const SHELF_TRACK: f64 = SHELF_PITCH * SHELF_SLOT_COUNT as f64;

/// Countries on the shelf that have a photo.
#[cfg(test)]
fn world_photo_count() -> usize {
    WORLD.iter().filter(|d| d.photo.is_some()).count()
}

/// Countries matching a search (country / native / dish); empty query = all.
fn shelf_filter_hits(query: &str) -> Vec<&'static WorldDish> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return WORLD.iter().collect();
    }
    WORLD
        .iter()
        .filter(|d| {
            d.country.to_lowercase().contains(&q)
                || d.country_native.to_lowercase().contains(&q)
                || d.dish.to_lowercase().contains(&q)
                || d.dish_native.to_lowercase().contains(&q)
        })
        .collect()
}

/// (never repeat the English dish twice).
fn shelf_native_line(d: &WorldDish) -> Option<String> {
    let mut parts = Vec::new();
    if d.country_native != d.country {
        parts.push(d.country_native);
    }
    if d.dish_native != d.dish && d.dish_native != d.country_native {
        parts.push(d.dish_native);
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}


fn shelf_wrap_index(i: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let n = len as isize;
    (((i % n) + n) % n) as usize
}

/// Page-path prefix for Makepad package URLs (same rule as `crate_resource`).
fn package_web_base(pathname: &str) -> String {
    let path = pathname.trim_end_matches('/');
    let last = path.rsplit('/').next().unwrap_or_default();
    let base = if last.contains('.') {
        path.rsplit_once('/').map_or("", |(b, _)| b)
    } else {
        path
    };
    base.trim_matches('/').to_string()
}

/// Web path of a world photo inside the Makepad package
/// (`<base>/khaynjo_site/resources/dishes/world/<file>`), where `<base>` is
/// the page path without a trailing file name — same rule Makepad uses for
/// `crate_resource` so a sub-path deploy keeps working.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn world_photo_web_path(pathname: &str, file: &str) -> String {
    let base = package_web_base(pathname);
    if base.is_empty() {
        format!("/khaynjo_site/resources/dishes/world/{file}")
    } else {
        format!("/{base}/khaynjo_site/resources/dishes/world/{file}")
    }
}

/// Feature-card icons (`resources/icons/<file>`) — fetched after first paint.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn feature_icon_web_path(pathname: &str, file: &str) -> String {
    let base = package_web_base(pathname);
    if base.is_empty() {
        format!("/khaynjo_site/resources/icons/{file}")
    } else {
        format!("/{base}/khaynjo_site/resources/icons/{file}")
    }
}

/// Feature cards → sidebar icon file (bound over HTTP after shelf warmup).
const FEATURE_ICONS: [(&[LiveId], &str); 8] = [
    (
        ids!(features.features_wrap.feat_grid.feat_r0.feat_floor.icon),
        "floor.webp",
    ),
    (
        ids!(features.features_wrap.feat_grid.feat_r0.feat_kitchen.icon),
        "kitchen.webp",
    ),
    (
        ids!(features.features_wrap.feat_grid.feat_r1.feat_sales.icon),
        "sales.webp",
    ),
    (
        ids!(features.features_wrap.feat_grid.feat_r1.feat_team.icon),
        "team.webp",
    ),
    (
        ids!(features.features_wrap.feat_grid.feat_r2.feat_menu.icon),
        "menu.webp",
    ),
    (
        ids!(features.features_wrap.feat_grid.feat_r2.feat_rates.icon),
        "rates.webp",
    ),
    (
        ids!(features.features_wrap.feat_grid.feat_r3.feat_credit.icon),
        "credit.webp",
    ),
    (
        ids!(features.features_wrap.feat_grid.feat_r3.feat_reports.icon),
        "reports.webp",
    ),
];

/// Hash segments (`#menus`, `#auth=LO`, `#menus&auth=LO`). `auth=` is the
/// signed-in chip bridge from firebase-init (Makepad cannot use web-sys).
fn hash_segments(hash: &str) -> impl Iterator<Item = &str> {
    hash.trim_start_matches('#')
        .split('&')
        .map(str::trim)
        .filter(|p| !p.is_empty())
}

/// Section id for a URL hash: a section id, an old chapter id, or an old
/// chapter number (`#3`). Unknown → None (stay at the top).
fn section_from_hash(hash: &str) -> Option<&'static str> {
    for part in hash_segments(hash) {
        // `#l=hi` (language), `#auth=LO` (signed-in chip): not sections.
        if site_i18n::is_bridge_segment(part) {
            continue;
        }
        let key = part.to_ascii_lowercase();
        if let Some((id, _)) = SECTIONS.iter().find(|(id, _)| *id == key) {
            return Some(id);
        }
        if let Some((_, to)) = OLD_CHAPTERS.iter().find(|(old, _)| *old == key) {
            return Some(to);
        }
        if let Ok(n) = key.parse::<usize>() {
            if let Some((_, to)) = OLD_CHAPTERS.get(n.checked_sub(1)?) {
                return Some(to);
            }
        }
    }
    None
}

/// What an `auth=` segment says (firebase-init.js): `None` — no segment,
/// nothing new; `Some(None)` — signed out (`auth=-` or an empty value);
/// `Some(Some(label))` — signed in, with these initials. The segment is a
/// one-off message, not a state: the page takes it out of the address as soon
/// as it is read (`forget_bridge_segments`) and remembers who is signed in
/// itself, so khaynjo.com stays khaynjo.com in the address bar (owner,
/// 2026-12-22).
fn auth_signal_from_hash(hash: &str) -> Option<Option<String>> {
    let raw = hash_segments(hash)
        .filter_map(|part| {
            let (key, value) = part.split_once('=')?;
            key.eq_ignore_ascii_case("auth").then_some(value)
        })
        .last()?;
    let label = percent_decode(raw).trim().to_string();
    if label.is_empty() || label == "-" {
        Some(None)
    } else {
        Some(Some(label))
    }
}

/// `hash` without its one-off segments (`auth=`, `ap=`), when it has any.
fn hash_without_bridge_segments(hash: &str) -> Option<String> {
    let one_off = |part: &str| {
        part.split_once('=').is_some_and(|(key, _)| {
            key.eq_ignore_ascii_case("auth") || key.eq_ignore_ascii_case("ap")
        })
    };
    if !hash_segments(hash).any(one_off) {
        return None;
    }
    let kept: Vec<&str> = hash_segments(hash).filter(|part| !one_off(part)).collect();
    Some(if kept.is_empty() {
        String::new()
    } else {
        format!("#{}", kept.join("&"))
    })
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h = |c: u8| -> Option<u8> {
                match c {
                    b'0'..=b'9' => Some(c - b'0'),
                    b'a'..=b'f' => Some(c - b'a' + 10),
                    b'A'..=b'F' => Some(c - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(a), Some(b)) = (h(bytes[i + 1]), h(bytes[i + 2])) {
                out.push((a << 4) | b);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tier {
    Phone,
    Narrow,
    Tablet,
    Desk,
    /// Large monitors and TVs (≥ 1600 × 900): type steps up.
    Wide,
}

impl Tier {
    fn from_size(w: f64, h: f64) -> Self {
        if w < 480.0 {
            Self::Phone
        } else if w < 720.0 {
            Self::Narrow
        } else if w < 1024.0 {
            Self::Tablet
        } else if w >= 1600.0 && h >= 900.0 {
            Self::Wide
        } else {
            Self::Desk
        }
    }

    /// Content never grows wider than this; wider windows get wider margins.
    fn max_content(self) -> f64 {
        if self == Self::Wide { MAX_CONTENT_WIDE } else { MAX_CONTENT }
    }

    fn type_scale(self, desk_size: f32) -> f32 {
        let (display, heading, body) = match self {
            Self::Phone => (0.62, 0.8, 0.95),
            Self::Narrow => (0.72, 0.86, 0.97),
            Self::Tablet => (0.86, 0.94, 1.0),
            Self::Desk => (1.0, 1.0, 1.0),
            Self::Wide => (1.12, 1.06, 1.04),
        };
        if desk_size >= 40.0 {
            display
        } else if desk_size >= 19.0 {
            heading
        } else if desk_size >= 15.0 {
            body
        } else {
            1.0
        }
    }

    /// (minimum side padding, vertical band padding).
    fn spacing(self) -> (f64, f64) {
        match self {
            Self::Phone => (18.0, 44.0),
            Self::Narrow => (26.0, 52.0),
            Self::Tablet => (40.0, 64.0),
            Self::Desk => (56.0, 76.0),
            Self::Wide => (72.0, 88.0),
        }
    }
}

/// Script derive wants plain field type names (not inline generics / arrays).
type PhotoBytes = std::collections::HashMap<String, std::rc::Rc<Vec<u8>>>;
type PendingSection = Option<&'static str>;

/// How long a deep link (`#menus`, `#l=ps&4`) or a language switch keeps
/// its section under the top bar while the page still changes beneath it: the
/// bands deferred past first paint, the script faces and the language pack
/// arrive after the first draws and reflow every section above it. The old
/// hold let go once the target had kept still for three frames (frames in
/// which nothing new had been drawn yet), and the link opened sections short.
/// The visitor's own scroll, touch, click or key ends the hold sooner.
const HOLD_SECTION_S: f64 = 10.0;
type PhotoPending = Vec<(LiveId, String)>;
type ShelfHits = Vec<&'static WorldDish>;
type ShelfSlotTags = [Option<&'static str>; 10];
type ShelfSlotXs = [f64; 10];
type ShelfSlotItems = [usize; 10];
/// Deferred photo binds: (slot, file) — one decode per frame keeps motion smooth.
type ShelfPhotoQueue = Vec<(usize, &'static str)>;

#[derive(Script, ScriptHook)]
pub struct App {
    #[live]
    ui: WidgetRef,
    #[rust]
    laid_out: Option<(Tier, i64, i64)>,
    /// Desk-tier font size of every Label / Markdown under `page`, by widget
    /// (not by position: `mirror_page` reverses rows for right-to-left).
    #[rust]
    desk_font: HashMap<WidgetUid, f32>,
    #[rust]
    tables: Option<[Visit; 6]>,
    /// Tile height `layout_floor` set for the width (before `fit_copy` grows
    /// the tiles for a wrapped status word).
    #[rust]
    floor_tile_h: f64,
    /// Floor tiles are under 150 px wide: minutes and bill on two lines.
    #[rust]
    floor_narrow: bool,
    /// Section held under the top bar (hash / preview / language switch,
    /// `hold_section`) and until when (`Cx::time_now`).
    #[rust]
    pending_section: PendingSection,
    #[rust]
    pending_until: f64,
    /// Shelf search to type once the held section is in place: native
    /// previews only (`SITE_SHELF_QUERY`); always None on the web.
    #[rust]
    pending_shelf_query: Option<String>,
    /// Who is signed in (`#auth=`, firebase-init.js) and their profile photo
    /// (`#ap=`, auth-nav.js): the top bar's account control shows one face of
    /// it — Login, the initials or the photo (`auth_face`).
    #[rust]
    auth: AuthFace,
    /// The fetch of the profile photo's PNG that is under way.
    #[rust]
    auth_photo_request: Option<LiveId>,
    /// Frames left to re-read the auth chip while firebase-init settles.
    #[rust]
    auth_chip_poll: u8,
    /// Top-bar parts shown by `fit_top_bar` (links, wordmark, CTA, Login).
    #[rust]
    bar_fit: Option<[bool; 4]>,
    /// Font sizes `fit_copy` works from and set (see `site_i18n::FitSizes`).
    #[rust]
    fit_sizes: FitSizes,
    /// Draws left in which `fit_copy` measures again (language, window size or
    /// tile words changed; script faces arrive a few frames late).
    #[rust]
    fit_frames: u16,
    /// Playing the continuous flow (search always forces pause).
    #[rust]
    shelf_playing: bool,
    /// Last play/pause choice to restore when search is cleared.
    #[rust]
    shelf_want_playing: bool,
    /// True = world flows left (default); false = flows right.
    #[rust]
    shelf_flow_left: bool,
    /// Speed level 0..=SHELF_SPEED_MAX_LEVEL (0 = no motion).
    #[rust]
    shelf_speed_level: u8,
    /// Active search text (empty = full world).
    #[rust]
    shelf_query: String,
    /// Cached hits for the current query — rebuilt only when search changes.
    #[rust]
    shelf_hits: ShelfHits,
    /// Per-slot X (abs) and hit index — each card wraps alone.
    #[rust]
    shelf_slot_x: ShelfSlotXs,
    #[rust]
    shelf_slot_item: ShelfSlotItems,
    /// Next hit index to assign when a card wraps off the left / right.
    #[rust]
    shelf_next_item: usize,
    #[rust]
    shelf_prev_item: usize,
    /// Country currently painted in each parade slot (skip photo reload if same).
    #[rust]
    shelf_slot_country: ShelfSlotTags,
    /// Photo file already decoded into that slot (avoid re-decode on backspace).
    #[rust]
    shelf_slot_photo: ShelfSlotTags,
    #[rust]
    shelf_photo_queue: ShelfPhotoQueue,
    /// Search text changed — wait for typing to settle before painting cards.
    #[rust]
    shelf_search_dirty: bool,
    /// NextFrame time when a dirty search may paint (0 = arm on next tick).
    #[rust]
    shelf_search_quiet_until: f64,
    #[rust]
    shelf_anim_frame: NextFrame,
    #[rust]
    shelf_last_t: f64,
    /// Frames left before revealing deferred bands + first `paint_shelf`
    /// (Mali-T830 first-wave budget: hero copy only, then the rest).
    #[rust]
    shelf_warmup_frames: u8,
    /// Top-bar nav section currently in view (scroll spy).
    #[rust]
    nav_active: PendingSection,
    /// World photo bytes by file (fetched once, decoded on demand) and the
    /// HTTP requests still in flight (wasm).
    #[rust]
    photo_bytes: PhotoBytes,
    #[rust]
    photo_pending: PhotoPending,
    /// Language the page shows (`#l=` from lang-nav.js), its packs and which
    /// widget shows which `locale::EN` key.
    #[rust]
    lang: SiteLang,
    /// CTA note currently shown under the buttons (repainted on a language change).
    #[rust]
    cta_note_key: Option<String>,
    /// The hero pill shows its wrapping twin (`hero_pill_wrap`): the pill's
    /// words do not fit the column on one line even at the smallest fit size.
    #[rust]
    pill_wraps: bool,
    /// Per view under `page`: its own `align.x` and whether its children
    /// are drawn in reverse order now (`mirror_page`); per `untranslated`
    /// Markdown its own `paragraph_align_x`.
    #[rust]
    mirrored: HashMap<WidgetUid, (f64, bool)>,
    /// Page copy the language walker leaves alone (`note_untranslated`).
    #[rust]
    untranslated: HashSet<WidgetUid>,
}

/// Font files that draw a script's copy (crate-relative) — the `Ui*`
/// families in `ui.rs`. `locale::tests::every_translation_draws_with_the_site_fonts`
/// checks every pack against them. Latin languages keep each widget's own
/// family (Baloo / Plex, with Plex as the fallback everywhere).
pub fn script_font_files(group: ScriptGroup) -> Vec<&'static str> {
    const PLEX: &str = "resources/fonts/IBMPlexSans-Text.ttf";
    let script = match group {
        ScriptGroup::Latin | ScriptGroup::Cyrillic | ScriptGroup::Greek => None,
        ScriptGroup::Devanagari => Some("resources/fonts/NotoSansDevanagari-Regular.ttf"),
        ScriptGroup::Bengali => Some("resources/fonts/NotoSansBengali-Regular.ttf"),
        ScriptGroup::Gurmukhi => Some("resources/fonts/NotoSansGurmukhi-Regular.ttf"),
        ScriptGroup::Gujarati => Some("resources/fonts/NotoSansGujarati-Regular.ttf"),
        ScriptGroup::Oriya => Some("resources/fonts/NotoSansOriya-Regular.ttf"),
        ScriptGroup::Tamil => Some("resources/fonts/NotoSansTamil-Regular.ttf"),
        ScriptGroup::Telugu => Some("resources/fonts/NotoSansTelugu-Regular.ttf"),
        ScriptGroup::Kannada => Some("resources/fonts/NotoSansKannada-Regular.ttf"),
        ScriptGroup::Malayalam => Some("resources/fonts/NotoSansMalayalam-Regular.ttf"),
        ScriptGroup::Sinhala => Some("resources/fonts/NotoSansSinhala-Regular.ttf"),
        ScriptGroup::Arabic => Some("resources/fonts/NotoSansArabic-Regular.ttf"),
        ScriptGroup::Hebrew => Some("resources/fonts/NotoSansHebrew-Regular.ttf"),
        ScriptGroup::Thaana => Some("resources/fonts/NotoSansThaana-Regular.ttf"),
        ScriptGroup::Tibetan => Some("resources/fonts/NotoSerifTibetan-Regular.ttf"),
        ScriptGroup::OlChiki => Some("resources/fonts/NotoSansOlChiki-Regular.ttf"),
        ScriptGroup::MeeteiMayek => Some("resources/fonts/NotoSansMeeteiMayek-Regular.ttf"),
        ScriptGroup::Thai => Some("resources/fonts/NotoSansThai-Regular.ttf"),
        ScriptGroup::Lao => Some("resources/fonts/NotoSansLao-Regular.ttf"),
        ScriptGroup::Khmer => Some("resources/fonts/NotoSansKhmer-Regular.ttf"),
        ScriptGroup::Myanmar => Some("resources/fonts/NotoSansMyanmar-Regular.ttf"),
        ScriptGroup::Ethiopic => Some("resources/fonts/NotoSansEthiopic-Regular.ttf"),
        ScriptGroup::Armenian => Some("resources/fonts/NotoSansArmenian-Regular.ttf"),
        ScriptGroup::Georgian => Some("resources/fonts/NotoSansGeorgian-Regular.ttf"),
        ScriptGroup::CjkSc => Some("resources/fonts/SiteCJK-SC.otf"),
        ScriptGroup::CjkTc => Some("resources/fonts/SiteCJK-TC.otf"),
        ScriptGroup::CjkJp => Some("resources/fonts/SiteCJK-JP.otf"),
        ScriptGroup::CjkKr => Some("resources/fonts/SiteCJK-KR.otf"),
        ScriptGroup::LatinExt => Some("resources/fonts/NotoSans-Regular.ttf"),
    };
    let mut files = vec![PLEX];
    files.extend(script);
    files
}

/// Labels the page paints from code (their words come from `App::tr`); they
/// take the script font / RTL alignment of the shown language too.
const CODE_TEXT: &[&[LiveId]] = &[
    ids!(cta_note_text),
    ids!(close_note_text),
    ids!(menus.menu_note_text),
    ids!(go_login),
];

// ---- Language (sites/_shared/i18n/site_i18n.rs) -------------------------

impl App {
    /// Site copy for `key` in the language the page shows.
    fn tr(&self, key: &str) -> String {
        self.lang.text(key, locale::en(key))
    }

    /// Language named by the URL hash (`#l=hi`, written by lang-nav.js), or
    /// `SITE_LANG=hi` for a native preview.
    fn hash_lang(cx: &Cx) -> Option<&'static str> {
        if let OsType::Web(page) = cx.os_type() {
            return site_i18n::lang_from_hash(&page.hash);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::env::var("SITE_LANG")
                .ok()
                .and_then(|c| site_i18n::language_by_code(&c))
                .map(|l| l.code)
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }

    /// Startup / hashchange: follow the picker's choice.
    fn sync_lang(&mut self, cx: &mut Cx) {
        let want = Self::hash_lang(cx).unwrap_or("en");
        if self.lang.last_hash_lang.as_deref() == Some(want) {
            return;
        }
        self.lang.last_hash_lang = Some(want.to_string());
        if let Some(table) = self.lang.want(want) {
            self.fetch_pack(cx, table);
        } else {
            self.apply_lang(cx);
        }
        self.paint_lang_chip(cx);
    }

    /// `/i18n/<code>.tsv` next to the wasm (staged from `translations/`);
    /// native reads the crate's file.
    fn fetch_pack(&mut self, cx: &mut Cx, table: String) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("translations")
                .join(format!("{table}.tsv"));
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    self.lang.insert_pack(&table, &page_pack_text(text));
                    self.apply_lang(cx);
                }
                Err(err) => log!("khaynjo-site: {}: {err}", path.display()),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let id = LiveId::unique();
            cx.http_request(
                id,
                HttpRequest::new(site_i18n::pack_web_path(&table), HttpMethod::GET),
            );
            self.lang.set_pending(id, table);
        }
    }

    fn handle_lang_responses(&mut self, cx: &mut Cx, responses: &NetworkResponsesEvent) {
        for response in responses {
            let (request_id, body) = match response {
                NetworkResponse::HttpResponse { request_id, response } => (
                    *request_id,
                    (200..300)
                        .contains(&response.status_code)
                        .then(|| response.body.clone())
                        .flatten(),
                ),
                NetworkResponse::HttpError { request_id, .. } => (*request_id, None),
                _ => continue,
            };
            let body = body.map(|b| match String::from_utf8(b) {
                Ok(text) => page_pack_text(text).into_bytes(),
                Err(err) => err.into_bytes(),
            });
            if self.lang.take_response(request_id, body.as_deref()) {
                self.apply_lang(cx);
            }
        }
    }

    /// Show the wanted language everywhere once its pack is here.
    fn apply_lang(&mut self, cx: &mut Cx) {
        let lang = self.lang.wanted.clone();
        if lang.is_empty() || !self.lang.has_pack(&lang) {
            return;
        }
        // The new words reflow the page: hold the deep link still on its way,
        // else the section the visitor is on (positions are the old draw's).
        let held = self.pending_section.or_else(|| self.section_in_view(cx));
        self.hold_section(held);
        let font = site_i18n::script_family(cx, &self.ui, site_i18n::script_group(&lang));
        let rtl = site_i18n::is_rtl(&lang);
        let skip = std::collections::HashSet::new();
        let ui = self.ui.clone();
        self.lang
            .apply(cx, &ui, &lang, &locale::key_for, &locale::en, font.as_ref(), &skip);
        // Text painted from code: new words, and the script font / alignment.
        for path in CODE_TEXT {
            let w = self.ui.widget(cx, path);
            self.lang.style_widget(&w, font.as_ref(), rtl);
        }
        for (path, _) in TABLES {
            let tile = self.ui.widget(cx, path);
            for part in [ids!(word), ids!(meta)] {
                let w = tile.widget(cx, part);
                self.lang.style_widget(&w, font.as_ref(), rtl);
            }
            // The wider inner padding at the reading start, like the table
            // name and words (`mirror_page` aligns them right for RTL).
            if let Some(mut body) = tile.view(cx, ids!(body)).borrow_mut() {
                let (start, end) = if rtl { (8.0, 12.0) } else { (12.0, 8.0) };
                body.layout.padding.left = start;
                body.layout.padding.right = end;
            }
        }
        self.mirror_page(cx);
        self.paint_floor(cx);
        self.paint_shelf_note(cx);
        if let Some(key) = self.cta_note_key.clone() {
            self.show_cta_note(cx, &key);
        }
        // "Login" is a word of the language; the walk above put the button's
        // own text back, so the account control's face is painted again.
        self.paint_auth_face(cx);
        self.paint_lang_chip(cx);
        self.fit_top_bar(cx);
        self.fit_frames = FIT_FRAMES;
        self.ui.redraw(cx);
    }

    /// Top-bar language chip shows the language in use (`HI`, `UR`, `EN`).
    fn paint_lang_chip(&mut self, cx: &mut Cx) {
        let code = if self.lang.wanted.is_empty() {
            "en".to_string()
        } else {
            self.lang.wanted.clone()
        };
        self.ui
            .button(cx, ids!(go_lang))
            .set_text(cx, &code.to_uppercase());
    }

    /// Note under the world shelf: no match / searching / the parade.
    fn paint_shelf_note(&mut self, cx: &mut Cx) {
        let key = if self.shelf_hits.is_empty() && !self.shelf_query.trim().is_empty() {
            "shelf_no_match"
        } else if !self.shelf_query.trim().is_empty() {
            "shelf_search_note"
        } else {
            "one_famous_dish_per_country"
        };
        let text = self.tr(key);
        self.ui
            .widget(cx, ids!(menus.menu_note_text))
            .set_text(cx, &text);
    }

    /// Floor tile second line: minutes, minutes + running bill, or paid.
    fn floor_meta(&self, visit: Visit, amount: u32) -> String {
        if self.lang.is_english() {
            return floor::meta(visit, amount);
        }
        let rupees = floor::rupees(amount);
        match (visit, visit.minutes()) {
            (Visit::Free, _) => String::new(),
            (Visit::Paid, _) => self.tr("floor_meta_paid").replace("{amount}", &rupees),
            (Visit::Occupied, Some(min)) => {
                self.tr("floor_meta_min").replace("{min}", &min.to_string())
            }
            (_, Some(min)) => self
                .tr("floor_meta_min_bill")
                .replace("{min}", &min.to_string())
                .replace("{amount}", &rupees),
            (_, None) => String::new(),
        }
    }
}

impl App {
    /// Scroll offset that puts `section` under the top bar, from the last
    /// draw (None before the page has a layout or while the section is hidden).
    fn section_y(&self, cx: &mut Cx, section: &str) -> Option<f64> {
        let (_, path) = SECTIONS.iter().find(|(id, _)| *id == section)?;
        if self.ui.view(cx, ids!(page)).area().rect(cx).size.y <= 0.0 {
            return None;
        }
        let target = self.ui.widget(cx, path).area();
        if !target.is_valid(cx) {
            return None; // hidden, or not drawn yet
        }
        let target = target.rect(cx);
        // Offset from the first band: both rects come from the same draw, so
        // the answer does not depend on where the page is scrolled now.
        let top = self.ui.widget(cx, ids!(hero)).area().rect(cx);
        Some((target.pos.y - top.pos.y).max(0.0))
    }

    /// Scroll the page so `section` sits under the top bar.
    fn scroll_to(&mut self, cx: &mut Cx, section: &'static str) {
        let Some(y) = self.section_y(cx, section) else {
            self.hold_section(Some(section));
            return;
        };
        self.ui.view(cx, ids!(page)).set_scroll_pos(cx, dvec2(0.0, y));
        self.paint_nav_active(cx);
        self.ui.redraw(cx);
    }

    /// Keep `section` under the top bar for `HOLD_SECTION_S` (`follow_section`).
    fn hold_section(&mut self, section: PendingSection) {
        self.pending_section = section;
        self.pending_until = Cx::time_now() + HOLD_SECTION_S;
    }

    /// The section at the top of the page now: the last one scrolled to or
    /// past (the last one when the page is at its end).
    fn section_in_view(&self, cx: &mut Cx) -> Option<&'static str> {
        let page = self.ui.view(cx, ids!(page));
        let scroll = page.get_scroll_pos().y;
        let end = (page.get_scroll_view_total().y - page.get_scroll_view_visible().y).max(0.0);
        SECTIONS
            .iter()
            .map(|(id, _)| *id)
            .filter(|id| self.section_y(cx, id).is_some_and(|y| y.min(end) <= scroll + 0.5))
            .last()
    }

    /// After each draw, put the held section back under the top bar if the
    /// page moved it; true once it is in place (or nothing is held).
    /// Scrolls on the next frame: a redraw asked for while drawing is dropped.
    fn follow_section(&mut self, cx: &mut Cx, event: &Event) -> bool {
        let Some(section) = self.pending_section else {
            return true;
        };
        if Cx::time_now() > self.pending_until {
            self.pending_section = None;
            return true;
        }
        let Some(y) = self.section_y(cx, section) else {
            let _ = cx.new_next_frame(); // no layout yet
            return false;
        };
        let page = self.ui.view(cx, ids!(page));
        let end = (page.get_scroll_view_total().y - page.get_scroll_view_visible().y).max(0.0);
        if (y.min(end) - page.get_scroll_pos().y).abs() < 0.5 {
            return true;
        }
        if matches!(event, Event::NextFrame(_)) {
            self.scroll_to(cx, section);
        }
        let _ = cx.new_next_frame();
        false
    }

    /// Paint each floor tile from its visit: one colour layer, the app's word,
    /// minutes and running bill.
    fn paint_floor(&mut self, cx: &mut Cx) {
        // New tile words: measure them on the next draws.
        self.fit_frames = self.fit_frames.max(FIT_FRAMES / 4);
        let tables = self.tables.unwrap_or(OPENING_FLOOR);
        for (i, ((path, amount), visit)) in TABLES.iter().zip(tables).enumerate() {
            let tile = self.ui.widget(cx, path);
            tile.widget(cx, ids!(name)).set_text(cx, &format!("T{}", i + 1));
            for (i, layer) in TILE_LAYERS.iter().enumerate() {
                tile.view(cx, &[*layer]).set_visible(cx, i == visit.index());
            }
            let word = locale::key_for(visit.word())
                .map(|k| self.tr(k))
                .unwrap_or_else(|| visit.word().to_string());
            tile.widget(cx, ids!(word)).set_text(cx, &word);
            // A narrow tile cannot hold "26 min · ₹ 1,560" on one line (it was
            // cut at the tile edge on 360 px phones): minutes, then the bill.
            let meta = self.floor_meta(visit, *amount);
            let meta = if self.floor_narrow {
                meta.replace(" · ", "\n\n")
            } else {
                meta
            };
            tile.widget(cx, ids!(meta)).set_text(cx, &meta);
        }
        self.ui.redraw(cx);
    }

    fn handle_floor(&mut self, cx: &mut Cx, actions: &Actions) {
        let mut tables = self.tables.unwrap_or(OPENING_FLOOR);
        let mut changed = false;
        for (i, (path, _)) in TABLES.iter().enumerate() {
            if self.ui.widget(cx, path).button(cx, ids!(hit)).clicked(actions) {
                tables[i] = tables[i].next();
                changed = true;
            }
        }
        if changed {
            self.tables = Some(tables);
            self.paint_floor(cx);
        }
    }

    /// Note under both CTA rows (`locale::EN` key; repainted on a language change).
    fn show_cta_note(&mut self, cx: &mut Cx, key: &str) {
        self.cta_note_key = Some(key.to_string());
        let text = self.tr(key).replace("{message}", WHATSAPP_MESSAGE);
        for path in [ids!(cta_note_text), ids!(close_note_text)] {
            self.ui.widget(cx, path).set_text(cx, &text);
        }
        self.ui.redraw(cx);
    }

    fn download(&mut self, cx: &mut Cx) {
        if DOWNLOADS_LIVE {
            open_link(cx, DOWNLOAD_URL);
        } else {
            self.show_cta_note(cx, "cta_installers_note");
        }
    }

    fn download_microsoft(&mut self, cx: &mut Cx) {
        if DOWNLOADS_LIVE {
            open_link(cx, MICROSOFT_STORE_URL);
        } else {
            self.show_cta_note(cx, "cta_installers_note");
        }
    }

    fn whatsapp(&mut self, cx: &mut Cx) {
        match WHATSAPP_NUMBER {
            Some(number) => {
                let url = format!("https://wa.me/{number}?text={}", url_encode(WHATSAPP_MESSAGE));
                open_link(cx, &url);
            }
            None => self.show_cta_note(cx, "cta_whatsapp_soon"),
        }
    }

    fn kumkaj_url(&self, cx: &Cx) -> String {
        if let OsType::Web(page) = cx.os_type() {
            if page.hostname == "127.0.0.1" || page.hostname == "localhost" {
                return format!("{}//{}:8010/", page.protocol, page.hostname);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::var("SITE_LINKS").as_deref() == Ok("local") {
            return "http://127.0.0.1:8010/".to_string();
        }
        "https://kumkaj.com/".to_string()
    }

    /// Same-host page (privacy, terms): relative in the browser, the public
    /// host natively.
    fn site_url(&self, cx: &Cx, path: &str) -> String {
        if matches!(cx.os_type(), OsType::Web(_)) {
            path.to_string()
        } else {
            format!("{PUBLIC_HOST}{path}")
        }
    }

    fn apply_gates(&mut self, cx: &mut Cx) {
        for path in [ids!(kot_lan), ids!(offline_lan)] {
            self.ui.widget(cx, path).set_visible(cx, LAN_PILOT_PASSED);
        }
    }

    fn section_from_page(&self, cx: &Cx) -> Option<&'static str> {
        let OsType::Web(page) = cx.os_type() else {
            return None;
        };
        section_from_hash(&page.hash)
    }

    /// Floor toy: three tiles a row when the card is wide enough, else two
    /// (T3 / T6 drop on phones), tiles sized to the card.
    fn layout_floor(&mut self, cx: &mut Cx, content_w: f64) {
        let card_w = if content_w >= 900.0 { 520.0 } else { content_w };
        let inner = card_w - 40.0;
        let per_row = if inner >= 3.0 * 112.0 + 16.0 { 3 } else { 2 };
        let tile_w = ((inner - (per_row as f64 - 1.0) * 8.0) / per_row as f64).clamp(100.0, 170.0);
        // Under 150 px a tile stacks its minutes and bill (see paint_floor),
        // so it is one text line taller.
        let narrow = tile_w < 150.0;
        let tile_h = if narrow { 126.0 } else { 108.0 };
        // fit_copy grows the tiles past this when a status word wraps.
        self.floor_tile_h = tile_h;
        for (path, _) in TABLES {
            if let Some(mut view) = self.ui.view(cx, path).borrow_mut() {
                view.walk.width = Size::Fixed(tile_w);
                view.walk.height = Size::Fixed(tile_h);
            }
        }
        for path in [ids!(floor.t3), ids!(floor.t6)] {
            self.ui.widget(cx, path).set_visible(cx, per_row == 3);
        }
        if narrow != self.floor_narrow {
            self.floor_narrow = narrow;
            self.paint_floor(cx);
        }
    }

    /// Receipt lines are up to 25 columns of a mono face. Under 360 px the
    /// paper is narrower than that at desk size (each line broke before its
    /// amount at 320), so the lines step down and stay whole.
    fn fit_ticket_lines(&mut self, cx: &mut Cx, layout_w: f64) {
        let size: f32 = if layout_w < 360.0 { 12.0 } else { 14.0 };
        let lines = self.ui.widget(cx, ids!(ticket.lines));
        lines.children(&mut |_, child| {
            if let Some(mut md) = child.borrow_mut::<Markdown>() {
                md.font_size = size;
                md.draw_text.text_style.font_size = size;
                md.text_style_normal.font_size = size;
                md.text_style_bold.font_size = size;
            }
        });
    }

    /// Hide top-bar parts, least needed first, until the words of the language
    /// in use fit the width: the section links, the wordmark (the icon stays
    /// the home link), "Get it free" (the hero has its own download button),
    /// Login (the footer has Account). The language chip always stays, so a
    /// visitor can switch back. Widths are measured in the font each part
    /// draws with, so this holds for every pack and script (Burmese "Login"
    /// pushed the chip off a 320 px screen). Redraws only when the choice
    /// changes; runs again on draws so late-loading script faces count.
    fn fit_top_bar(&mut self, cx: &mut Cx) {
        let size = self.ui.window(cx, ids!(main_window)).get_inner_size(cx);
        if size.x < 1.0 || size.y < 1.0 {
            return;
        }
        let layout_w = size.x.max(MIN_WIDTH);
        let compact = layout_w < 360.0;
        let pad = if compact {
            12.0
        } else if Tier::from_size(layout_w, size.y) == Tier::Phone {
            16.0
        } else {
            20.0
        };
        let gap = if compact { 6.0 } else { 10.0 };
        let button_w = |cx: &mut Cx, ui: &WidgetRef, path: &[LiveId], side_pad: f64| -> f64 {
            let text = ui.widget(cx, path).text();
            match ui.button(cx, path).borrow() {
                Some(b) => site_i18n::text_width(cx, &b.draw_text, &text) + side_pad,
                None => 0.0,
            }
        };
        let ui = self.ui.clone();
        let name_w = {
            let text = ui.widget(cx, ids!(brand_name)).text();
            match ui.label(cx, ids!(brand_name)).borrow() {
                Some(l) => site_i18n::text_width(cx, &l.draw_text, &text),
                None => 0.0,
            }
        };
        // The account control is as wide as the face it shows.
        let login_w = if self.auth.face().photo_place() {
            AUTH_PHOTO_PLACE_W
        } else {
            button_w(cx, &ui, ids!(go_login), 20.0)
        };
        let lang_w = button_w(cx, &ui, ids!(go_lang), 20.0);
        let cta_w = button_w(cx, &ui, ids!(bar_cta), 32.0);
        let mut links_w = 0.0;
        for path in [
            ids!(go_menus),
            ids!(go_how),
            ids!(go_features),
            ids!(go_offline),
            ids!(go_pricing),
            ids!(go_faq),
        ] {
            links_w += button_w(cx, &ui, path, 20.0) + 2.0;
        }
        // [links, wordmark, CTA, Login]
        let need = |show: [bool; 4]| -> f64 {
            // brand (icon + its own 10 px gap + name) and the Fill spacer.
            let mut parts = vec![36.0 + if show[1] { 10.0 + name_w } else { 0.0 }, 0.0];
            if show[0] {
                parts.push(links_w);
            }
            if show[3] {
                parts.push(login_w);
            }
            parts.push(44.0); // GitHub mark chip
            parts.push(lang_w);
            if show[2] {
                parts.push(cta_w);
            }
            2.0 * pad + parts.iter().sum::<f64>() + gap * (parts.len() as f64 - 1.0) + 4.0
        };
        let mut show = [layout_w >= NAV_LINKS_FROM, true, true, true];
        for part in 0..4 {
            if need(show) <= layout_w {
                break;
            }
            show[part] = false;
        }
        if self.bar_fit == Some(show) {
            return;
        }
        self.bar_fit = Some(show);
        self.ui.widget(cx, ids!(nav_links)).set_visible(cx, show[0]);
        self.ui.widget(cx, ids!(brand_name)).set_visible(cx, show[1]);
        self.ui.widget(cx, ids!(bar_cta)).set_visible(cx, show[2]);
        self.paint_auth_face(cx); // show[3]: whether the account control has room
        self.ui.redraw(cx);
    }

    /// The top bar's account control shows exactly one face (`auth_face`):
    /// the `go_login` chip with "Login" or the visitor's initials, or — in
    /// its stead, in the same place in the bar — the profile photo
    /// (`go_face`). Never both, and the photo is never laid over the chip:
    /// the one not shown is hidden. Neither is shown where the bar has no
    /// room for the control (`fit_top_bar`).
    fn paint_auth_face(&mut self, cx: &mut Cx) {
        let face = self.auth.face();
        let room = self.bar_fit.is_none_or(|show| show[3]);
        let login = self.tr("login");
        let text = face.text(&login);
        if let Some(text) = text {
            self.ui.button(cx, ids!(go_login)).set_text(cx, text);
        }
        self.ui
            .button(cx, ids!(go_login))
            .set_visible(cx, room && text.is_some());
        self.ui
            .view(cx, ids!(go_face))
            .set_visible(cx, room && face.photo_place());
        self.ui
            .widget(cx, ids!(go_face_photo))
            .set_visible(cx, face.photo());
    }

    /// Shrink translated copy that is wider than its place in the language in
    /// use (`site_i18n` § fitting): every headline by its widest word (German
    /// and Finnish compounds broke inside the word at 320 px), the hero pill,
    /// the hero CTA buttons (Tibetan, Khmer, Lao and Burmese ran off the
    /// screen) and the floor-tile words (Khmer "Bill printed" was cut at the
    /// tile edge). Runs on draws while `fit_frames` lasts: widths are known
    /// after a draw and script faces arrive a few frames late.
    ///
    /// Shrinking stops at `site_i18n::FIT_MIN_SCALE`. A pill or tile word still
    /// wider than its place at that size wraps between its words instead
    /// (Malagasy pill at 390 px; Polish, Greek, Tamil "Bill printed" at 1280),
    /// and a CTA pair that does not fit its column side by side stacks.
    fn fit_copy(&mut self, cx: &mut Cx) {
        if self.fit_frames == 0 {
            return;
        }
        self.fit_frames -= 1;
        let mut sizes = std::mem::take(&mut self.fit_sizes);
        let mut changed = false;
        let fit = if site_i18n::writes_without_spaces(&self.lang.wanted) {
            site_i18n::Fit::Restore
        } else {
            site_i18n::Fit::Words
        };
        let min_scale = f64::from(site_i18n::FIT_MIN_SCALE);
        let page = self.ui.widget(cx, ids!(page));
        changed |= site_i18n::fit_headlines(cx, &page, fit, &mut sizes);
        let col_w = self.ui.view(cx, ids!(hero_copy)).area().rect(cx).size.x;
        if col_w > 1.0 {
            // Pill padding 12 + 12 and its 1 px border.
            let avail = col_w - 26.0;
            let pill = self.ui.widget(cx, ids!(hero_pill.label));
            let wraps = markdown_line_width(cx, &pill, &sizes) * min_scale > avail;
            if wraps != self.pill_wraps {
                self.pill_wraps = wraps;
                self.ui.widget(cx, ids!(hero_pill)).set_visible(cx, !wraps);
                self.ui.widget(cx, ids!(hero_pill_wrap)).set_visible(cx, wraps);
                changed = true;
            }
            if wraps {
                let twin = self.ui.widget(cx, ids!(hero_pill_wrap.label));
                changed |= site_i18n::fit_markdown(cx, &twin, avail, fit, &mut sizes);
            } else {
                changed |= site_i18n::fit_markdown(cx, &pill, avail, site_i18n::Fit::Line, &mut sizes);
            }
        }
        let mut reflowed = false;
        for path in CTA_BLOCKS {
            let block = self.ui.widget(cx, path);
            let block_w = block.area().rect(cx).size.x;
            if block_w > 1.0 {
                reflowed |= self.fit_cta(cx, path, block_w, &sizes);
            }
        }
        for path in CTA_BLOCKS {
            let block = self.ui.widget(cx, path);
            changed |= site_i18n::fit_buttons_in(cx, &block, &mut sizes);
        }
        if reflowed {
            // A stacked store pair reads top to bottom; side by side from the right.
            self.mirror_page(cx);
            changed = true;
        }
        // Floor tiles: each tile's own width less its 12 + 8 px inner padding.
        // The status word wraps (Fill), and the flow breaks a line a little
        // before the measured width: it keeps `TILE_WORD_SLACK` px spare, or a
        // word fitted to the exact width broke onto a second, shrunk line.
        let mut tile_need_h: f64 = 0.0;
        for (path, _) in TABLES {
            let tile = self.ui.widget(cx, path);
            let rect = tile.area().rect(cx);
            // Hidden (T3 / T6 on phones): its last rect is stale.
            if rect.size.x < 1.0 || !tile.visible() {
                continue;
            }
            let avail = rect.size.x - 20.0;
            let word = tile.widget(cx, ids!(word));
            let word_avail = avail - TILE_WORD_SLACK;
            let word_fit = if markdown_line_width(cx, &word, &sizes) * min_scale > word_avail {
                fit
            } else {
                site_i18n::Fit::Line
            };
            changed |= site_i18n::fit_markdown(cx, &word, word_avail, word_fit, &mut sizes);
            let meta = tile.widget(cx, ids!(meta));
            changed |= site_i18n::fit_markdown(cx, &meta, avail, site_i18n::Fit::Line, &mut sizes);
            // Height the drawn words take, with the tile's 8 px bottom padding.
            for part in [&word, &meta] {
                let r = part.area().rect(cx);
                tile_need_h = tile_need_h.max(r.pos.y + r.size.y + 8.0 - rect.pos.y);
            }
        }
        // A wrapped status word makes every tile one line taller (rows stay even).
        if tile_need_h > 0.0 && self.floor_tile_h > 0.0 {
            let tile_h = self.floor_tile_h.max(tile_need_h.ceil());
            for (path, _) in TABLES {
                if let Some(mut view) = self.ui.view(cx, path).borrow_mut()
                    && !matches!(view.walk.height, Size::Fixed(h) if (h - tile_h).abs() < 0.5)
                {
                    view.walk.height = Size::Fixed(tile_h);
                    changed = true;
                }
            }
        }
        self.fit_sizes = sizes;
        if changed {
            self.ui.redraw(cx);
        }
    }

    /// Play + Microsoft Store: side by side when both fit `avail`, else stacked.
    /// WhatsApp stays on the next line (outer CTA block is always Down) so a
    /// desk hero never becomes a three-button phone stack.
    /// Lay out one CTA block in a column `avail` px wide: all three buttons
    /// on one line when they fit, else the store pair on one line and
    /// WhatsApp under it, else all three stacked. True when anything moved.
    fn fit_cta(&mut self, cx: &mut Cx, path: &[LiveId], avail: f64, sizes: &FitSizes) -> bool {
        let block = self.ui.widget(cx, path);
        let row = block.widget(cx, ids!(store_row));
        let pair = cta_button_width(cx, &row.widget(cx, ids!(download)), sizes)
            + CTA_GAP
            + cta_button_width(cx, &row.widget(cx, ids!(download_ms)), sizes);
        let all = pair + CTA_GAP + cta_button_width(cx, &block.widget(cx, ids!(whatsapp)), sizes);
        let one_line = all <= avail;
        let pair_line = pair <= avail;
        let mut moved = false;
        if let Some(mut view) = self.ui.view(cx, path).borrow_mut()
            && matches!(view.layout.flow, Flow::Right { .. }) != one_line
        {
            view.layout.flow = if one_line { Flow::right() } else { Flow::Down };
            moved = true;
        }
        let row_path: Vec<LiveId> = path.iter().copied().chain([live_id!(store_row)]).collect();
        if let Some(mut view) = self.ui.view(cx, &row_path).borrow_mut() {
            if matches!(view.layout.flow, Flow::Right { .. }) != pair_line {
                view.layout.flow = if pair_line { Flow::right() } else { Flow::Down };
                moved = true;
            }
            // In a one-line block the pair takes only its own width, so
            // WhatsApp sits right after it; otherwise the pair has the column.
            if matches!(view.walk.width, Size::Fit { .. }) != one_line {
                view.walk.width = if one_line { Size::fit() } else { Size::fill() };
                moved = true;
            }
        }
        moved
    }

    /// Mirror the page for a right-to-left language, as `dir="rtl"` does on
    /// the HTML pages: a one-line row (`Flow::Right`) draws its children in
    /// reverse order and every view aligns what it holds to the right. The
    /// language walker only right-aligns text (`site_i18n` § Right to left):
    /// the hero pill and buttons stayed at the left edge of a right-aligned
    /// column, the floor card stayed right of the hero copy and the check
    /// dots left of their claims. Runs after a language change and whenever
    /// rows change flow: a stacked row keeps its order (it reads top to
    /// bottom). Left alone: the top bar (it keeps its order, like the HTML
    /// pages' bars), the parade's play controls (media controls are not
    /// mirrored) and the parade itself (its cards are placed by a left
    /// margin, `place_shelf_slot`, which a right alignment would undo).
    /// Copy with no translation (the ₹0 price, the company line) aligns with
    /// the translated copy around it.
    fn mirror_page(&mut self, cx: &mut Cx) {
        let rtl = site_i18n::is_rtl(self.lang.code());
        if !rtl && self.mirrored.is_empty() {
            return; // never mirrored: nothing to put back
        }
        let keep = [
            self.ui.widget(cx, ids!(shelf_bar)).widget_uid(),
            self.ui.widget(cx, ids!(shelf_parade)).widget_uid(),
        ];
        let page = self.ui.widget(cx, ids!(page));
        let mut mirror = Mirror {
            rtl,
            keep: &keep,
            untranslated: &self.untranslated,
            state: &mut self.mirrored,
        };
        mirror.views(&page);
        self.ui.redraw(cx);
    }

    /// Page copy the language walker leaves alone — Markdown with no `EN`
    /// key and not painted from code: names, the ₹0 price, the company line
    /// and address. Noted while the page is still English, for `mirror_page`.
    /// The example kitchen ticket keeps its lines at the left, as printed.
    fn note_untranslated(&mut self, cx: &mut Cx) {
        let mut skip: HashSet<WidgetUid> =
            CODE_TEXT.iter().map(|path| self.ui.widget(cx, path).widget_uid()).collect();
        for (path, _) in TABLES {
            let tile = self.ui.widget(cx, path);
            for part in [ids!(word), ids!(meta)] {
                skip.insert(tile.widget(cx, part).widget_uid());
            }
        }
        site_i18n::walk(&self.ui.widget(cx, ids!(ticket)), &mut |w| {
            skip.insert(w.widget_uid());
        });
        let mut found = HashSet::new();
        site_i18n::walk(&self.ui.widget(cx, ids!(page)), &mut |w| {
            let uid = w.widget_uid();
            if w.borrow::<Markdown>().is_some() && !skip.contains(&uid) && locale::key_for(&w.text()).is_none() {
                found.insert(uid);
            }
        });
        self.untranslated = found;
    }

    fn apply_responsive(&mut self, cx: &mut Cx) {
        let size = self.ui.window(cx, ids!(main_window)).get_inner_size(cx);
        if size.x < 1.0 || size.y < 1.0 {
            return;
        }
        // Layout math never goes below MIN_WIDTH; web shell scrolls when the
        // device is narrower (see static/css/site-shell.css).
        let layout_w = size.x.max(MIN_WIDTH);
        let tier = Tier::from_size(layout_w, size.y);
        let key = (tier, layout_w.round() as i64, size.y.round() as i64);
        if self.laid_out == Some(key) {
            return;
        }
        let tier_changed = self.laid_out.map(|(t, _, _)| t) != Some(tier);
        self.laid_out = Some(key);
        self.fit_frames = FIT_FRAMES;

        let (min_side, pad_v) = tier.spacing();
        let side = min_side.max((layout_w - tier.max_content()) / 2.0);
        let content_w = layout_w - 2.0 * side;
        for path in WRAPS {
            if let Some(mut view) = self.ui.view(cx, path).borrow_mut() {
                let footer = path == ids!(footer_wrap);
                view.layout.padding = Inset {
                    left: side,
                    right: side,
                    top: if footer { 32.0 } else { pad_v },
                    bottom: if footer { 36.0 } else { pad_v },
                };
            }
        }
        for (path, min_w) in ROWS {
            if let Some(mut view) = self.ui.view(cx, path).borrow_mut() {
                view.layout.flow = if content_w >= min_w { Flow::right() } else { Flow::Down };
            }
        }
        for (path, desk_w, row_min_w) in PROPS {
            if let Some(mut view) = self.ui.view(cx, path).borrow_mut() {
                view.walk.width = if content_w >= row_min_w { Size::Fixed(desk_w) } else { Size::fill() };
            }
        }
        // CTA rows from the layout math, so the first frame is already right;
        // fit_copy measures the drawn columns again once script faces load.
        // Hero copy column = content less the floor card and the 44 px gap
        // once hero_row is one row (ROWS / PROPS / ui.rs hero_row spacing).
        let hero_col = if content_w >= 900.0 { content_w - 520.0 - 44.0 } else { content_w };
        let sizes = std::mem::take(&mut self.fit_sizes);
        for (path, col_w) in CTA_BLOCKS.into_iter().zip([hero_col, content_w]) {
            self.fit_cta(cx, path, col_w, &sizes);
        }
        self.fit_sizes = sizes;
        self.layout_floor(cx, content_w);
        // Top bar: section links on wide windows (when they fit — see
        // fit_top_bar); tighter padding on phones.
        // Under 360 px the brand and "Get it free" do not both fit at desk
        // size: the button ran off the right edge at 320.
        let compact_bar = layout_w < 360.0;
        if let Some(mut bar) = self.ui.view(cx, ids!(top_bar)).borrow_mut() {
            let pad = if compact_bar {
                12.0
            } else if tier == Tier::Phone {
                16.0
            } else {
                20.0
            };
            bar.layout.padding = Inset { left: pad, right: pad, top: 0.0, bottom: 0.0 };
            bar.layout.spacing = if compact_bar { 6.0 } else { 10.0 };
        }
        if let Some(mut name) = self.ui.label(cx, ids!(brand_name)).borrow_mut() {
            name.draw_text.text_style.font_size = if compact_bar { 21.0 } else { 25.0 };
        }
        self.fit_top_bar(cx);
        // Parade keeps its own width; restart the NextFrame pump after layout.
        if self.shelf_playing {
            self.shelf_arm_anim(cx);
        }
        if tier_changed {
            let page = self.ui.widget(cx, ids!(page));
            if self.desk_font.is_empty() {
                collect_label_sizes(&page, &mut self.desk_font);
            }
            scale_labels(&page, tier, &self.desk_font);
        }
        self.fit_ticket_lines(cx, layout_w);
        // Rows that changed flow above: a stacked row keeps its order.
        self.mirror_page(cx);
        self.sync_auth_chip(cx);
        self.ui.redraw(cx);
    }

    /// Follow what the page scripts say in the hash — who is signed in
    /// (`auth=XX`, firebase-init.js) and their profile photo (`ap=`,
    /// auth-nav.js; see `auth_face`) — and repaint the account control when
    /// its face changes. A click on either face opens the Account / Sign out
    /// menu (`#authmenu`).
    fn sync_auth_chip(&mut self, cx: &mut Cx) {
        let initials = match cx.os_type() {
            OsType::Web(page) => auth_signal_from_hash(&page.hash),
            _ => None,
        }
        .unwrap_or_else(|| self.auth.initials().map(str::to_string));
        let photo = match cx.os_type() {
            OsType::Web(page) => auth_face::photo_signal(&page.hash),
            _ => auth_face::PhotoSignal::Unchanged,
        };
        let before = self.auth.face();
        match self.auth.take(initials, photo) {
            auth_face::Next::Fetch(png_url) => {
                let id = LiveId::unique();
                cx.http_request(id, HttpRequest::new(png_url, HttpMethod::GET));
                self.auth_photo_request = Some(id);
            }
            auth_face::Next::Forget => {
                self.auth_photo_request = None;
                self.ui.image(cx, ids!(go_face_photo)).set_texture(cx, None);
            }
            auth_face::Next::Nothing => {}
        }
        forget_bridge_segments(cx);
        if self.auth.face() != before {
            self.paint_auth_face(cx);
            self.fit_top_bar(cx);
            self.ui.redraw(cx);
        }
        if self.auth_chip_poll > 0 {
            self.auth_chip_poll = self.auth_chip_poll.saturating_sub(1);
            let _ = cx.new_next_frame();
        }
    }

    /// The profile photo's PNG is here (or could not be fetched): it goes
    /// into the account control's photo place, or the control falls back to
    /// the initials.
    fn handle_auth_photo_response(&mut self, cx: &mut Cx, responses: &NetworkResponsesEvent) {
        let Some(wanted) = self.auth_photo_request else {
            return;
        };
        for response in responses {
            let (request_id, body) = match response {
                NetworkResponse::HttpResponse { request_id, response } => (
                    *request_id,
                    (200..300)
                        .contains(&response.status_code)
                        .then(|| response.body.clone())
                        .flatten(),
                ),
                NetworkResponse::HttpError { request_id, .. } => (*request_id, None),
                _ => continue,
            };
            if request_id != wanted {
                continue;
            }
            self.auth_photo_request = None;
            let photo = self.ui.image(cx, ids!(go_face_photo));
            let drawn = body.is_some_and(|png| photo.load_png_from_data(cx, &png).is_ok())
                && photo.has_texture();
            self.auth.photo_fetched(drawn);
            self.paint_auth_face(cx);
            self.fit_top_bar(cx);
            self.ui.redraw(cx);
            return;
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn apply_native_preview(&mut self, cx: &mut Cx) {
        let Ok(spec) = std::env::var("SITE_PREVIEW") else {
            return;
        };
        let (size, section) = parse_preview(&spec);
        if let Some((w, h)) = size {
            self.ui
                .window(cx, ids!(main_window))
                .resize(cx, dvec2(w, h));
        }
        if section.is_some() {
            self.hold_section(section);
        }
        if let Ok(q) = std::env::var("SITE_SHELF_QUERY") {
            let q = q.trim().to_string();
            if !q.is_empty() {
                self.pending_shelf_query = Some(q);
            }
        }
    }

    /// Type the native preview's shelf search (`SITE_SHELF_QUERY`). Built
    /// for the web too, where there is never one: a native-only reader left
    /// the field unread in the wasm build (a warning).
    fn flush_pending_shelf_query(&mut self, cx: &mut Cx) {
        let Some(q) = self.pending_shelf_query.take() else {
            return;
        };
        self.ui
            .text_input(cx, ids!(menus.shelf_find))
            .set_text(cx, &q);
        self.ui
            .widget(cx, ids!(menus.shelf_find_hint))
            .set_visible(cx, q.is_empty());
        self.set_shelf_query(cx, q);
        // Skip the typing quiet window so preview screenshots see the card.
        self.shelf_search_quiet_until = 0.0;
        self.shelf_search_dirty = true;
        let _ = self.flush_shelf_search_paint(cx, 0.0);
        let _ = self.flush_shelf_search_paint(cx, 1.0);
    }

    /// Which content section owns the viewport (just under the sticky bar).
    fn active_nav_section(&self, cx: &Cx) -> Option<&'static str> {
        let page = self.ui.view(cx, ids!(page));
        if !page.area().is_valid(cx) {
            return None;
        }
        let bar = self.ui.view(cx, ids!(top_bar));
        let mark = if bar.area().is_valid(cx) {
            bar.area().rect(cx).pos.y + bar.area().rect(cx).size.y + 12.0
        } else {
            page.area().rect(cx).pos.y + 72.0
        };
        let mut active: Option<&'static str> = None;
        for (id, path) in SECTIONS {
            let w = self.ui.widget(cx, path);
            if !w.area().is_valid(cx) {
                continue;
            }
            let top = w.area().rect(cx).pos.y;
            if top <= mark {
                active = Some(id);
            }
        }
        active
    }

    /// Highlight the top-bar link for the section on screen.
    fn paint_nav_active(&mut self, cx: &mut Cx) {
        let active = self.active_nav_section(cx);
        // Only when the active section flips. Re-colouring every Draw/NextFrame
        // while the finger scrolls smears glyphs on wasm (Android Chrome).
        if active == self.nav_active {
            return;
        }
        self.nav_active = active;
        // Quiet peach idle; white when that section is under the bar.
        let idle = vec4(0.965, 0.863, 0.796, 1.0); // #F6DCCB
        let on = vec4(1.0, 1.0, 1.0, 1.0);
        for (path, section) in NAV_LINKS {
            let color = if active == Some(section) { on } else { idle };
            if let Some(mut btn) = self.ui.button(cx, path).borrow_mut() {
                btn.draw_text.color = color;
            }
        }
        self.ui.view(cx, ids!(nav_links)).redraw(cx);
    }

    fn shelf_speed_px(&self) -> f64 {
        SHELF_SPEED_STEP * f64::from(self.shelf_speed_level)
    }

    fn paint_shelf_chrome(&mut self, cx: &mut Cx) {
        // While searching, the parade is forced paused; the button still
        // shows the remembered choice that comes back when search clears.
        // Icons only — no "Pause"/"Play"/"Speed" labels (desk one-row + phone scroll).
        let playing = if self.shelf_query.trim().is_empty() {
            self.shelf_playing
        } else {
            self.shelf_want_playing
        };
        // FA solid pause / play (f04c / f04b). Not Unicode ⏸/▶ — those
        // paint .notdef tofu on Baloo/Plex (live khaynjo.com 2026-11-21).
        let play = if playing { "\u{f04c}" } else { "\u{f04b}" };
        self.ui
            .button(cx, ids!(menus.shelf_play))
            .set_text(cx, play);
        self.ui.button(cx, ids!(menus.shelf_speed)).set_text(
            cx,
            &format!("{}", self.shelf_speed_level),
        );
    }

    fn shelf_arm_anim(&mut self, cx: &mut Cx) {
        self.shelf_last_t = 0.0;
        self.shelf_anim_frame = cx.new_next_frame();
    }

    fn rebuild_shelf_hits(&mut self) {
        self.shelf_hits = shelf_filter_hits(&self.shelf_query);
    }

    /// Lay slots out in a row and assign consecutive hits (call after hits change).
    fn reset_shelf_slots(&mut self) {
        let len = self.shelf_hits.len();
        self.shelf_slot_country = [None; 10];
        self.shelf_slot_photo = [None; 10];
        if len == 0 {
            self.shelf_slot_x = [0.0; 10];
            self.shelf_slot_item = [0; 10];
            self.shelf_next_item = 0;
            self.shelf_prev_item = 0;
            return;
        }
        for i in 0..SHELF_SLOT_COUNT {
            self.shelf_slot_x[i] = i as f64 * SHELF_PITCH;
            self.shelf_slot_item[i] = i % len;
        }
        self.shelf_next_item = SHELF_SLOT_COUNT % len;
        self.shelf_prev_item = len.saturating_sub(1);
    }

    fn place_shelf_slot(&mut self, cx: &mut Cx, slot: usize) {
        // Overlay + margin.left acts like abs X (this Makepad has no walk.abs_pos).
        // Inset keeps the left of a snapped card off the content edge so the
        // right-hand peek reads as intentional carousel, not overflow.
        if let Some(mut view) = self.ui.view(cx, SHELF_SLOTS[slot]).borrow_mut() {
            view.walk.margin.left = self.shelf_slot_x[slot] + SHELF_EDGE_INSET;
            view.walk.margin.top = 0.0;
            view.walk.margin.right = 0.0;
            view.walk.margin.bottom = 0.0;
        }
    }

    /// Shift every slot so the nearest card sits at x=0 (plus edge inset on
    /// place). Used when pausing so a mid-scroll half-card does not look like
    /// a crop bug on a phone.
    fn snap_shelf_to_nearest_card(&mut self, cx: &mut Cx) {
        let mut best_i = 0usize;
        let mut best_abs = f64::INFINITY;
        for i in 0..SHELF_SLOT_COUNT {
            let a = self.shelf_slot_x[i].abs();
            if a < best_abs {
                best_abs = a;
                best_i = i;
            }
        }
        let shift = self.shelf_slot_x[best_i];
        if shift.abs() < 0.5 {
            return;
        }
        for i in 0..SHELF_SLOT_COUNT {
            self.shelf_slot_x[i] -= shift;
        }
        self.place_all_shelf_slots(cx);
        self.ui.view(cx, ids!(menus.shelf_parade)).redraw(cx);
    }

    fn place_all_shelf_slots(&mut self, cx: &mut Cx) {
        for i in 0..SHELF_SLOT_COUNT {
            self.place_shelf_slot(cx, i);
        }
    }

    /// Bind one slot's card to `shelf_slot_item[slot]`.
    /// `defer_photo`: queue WebP bind for a later frame (wrap path); false = load now.
    /// On wrap we keep the previous texture visible until the new file is ready —
    /// blanking the Image (or `set_texture(None)` while HTTP is in flight) is what
    /// showed as black frames in the parade.
    fn paint_shelf_slot(&mut self, cx: &mut Cx, slot: usize, defer_photo: bool) {
        let len = self.shelf_hits.len();
        if len == 0 {
            self.ui.view(cx, SHELF_SLOTS[slot]).set_visible(cx, false);
            return;
        }
        let item = self.shelf_slot_item[slot] % len;
        let d = self.shelf_hits[item];
        self.ui.view(cx, SHELF_SLOTS[slot]).set_visible(cx, true);
        let card = self.ui.widget(cx, SHELF_CARDS[slot]);
        if self.shelf_slot_country[slot] == Some(d.country) {
            return;
        }
        self.shelf_slot_country[slot] = Some(d.country);
        card.widget(cx, ids!(country)).set_text(cx, d.country);
        let line = shelf_native_line(d);
        card.widget(cx, ids!(native))
            .set_text(cx, line.as_deref().unwrap_or(""));
        card.widget(cx, ids!(dish)).set_text(cx, d.dish);
        let photo = card.image(cx, ids!(photo));
        let soon = card.view(cx, ids!(soon));
        if let Some(file) = d.photo {
            if self.shelf_slot_photo[slot] == Some(file) {
                photo.set_visible(cx, true);
                soon.set_visible(cx, false);
                return;
            }
            if defer_photo {
                // Keep whatever texture is already on the Image; swap next idle frame.
                self.shelf_photo_queue.retain(|(s, _)| *s != slot);
                self.shelf_photo_queue.push((slot, file));
                self.ensure_world_photo_bytes(cx, file);
            } else if self.bind_world_photo(cx, &photo, file) {
                self.shelf_slot_photo[slot] = Some(file);
                photo.set_visible(cx, true);
                soon.set_visible(cx, false);
            } else {
                // First paint, bytes not ready yet — placeholder until fetch lands.
                photo.set_visible(cx, false);
                soon.set_visible(cx, true);
                self.shelf_photo_queue.retain(|(s, _)| *s != slot);
                self.shelf_photo_queue.push((slot, file));
            }
        } else {
            photo.set_visible(cx, false);
            soon.set_visible(cx, true);
            if self.shelf_slot_photo[slot].is_some() {
                photo.set_texture(cx, None);
                self.shelf_slot_photo[slot] = None;
            }
        }
    }

    /// Bind at most one queued photo when bytes are already cached.
    /// Never clears the Image while a fetch is still in flight.
    fn flush_one_shelf_photo(&mut self, cx: &mut Cx) {
        let Some(qi) = self.shelf_photo_queue.iter().position(|(slot, file)| {
            if *slot >= SHELF_SLOT_COUNT {
                return false;
            }
            let len = self.shelf_hits.len();
            if len == 0 {
                return false;
            }
            let want = self.shelf_hits[self.shelf_slot_item[*slot] % len].photo;
            want == Some(*file) && self.photo_bytes.contains_key(*file)
        }) else {
            // Still waiting on HTTP — kick prefetch, leave textures alone.
            if let Some((_, file)) = self.shelf_photo_queue.first().copied() {
                self.ensure_world_photo_bytes(cx, file);
            }
            return;
        };
        let (slot, file) = self.shelf_photo_queue.remove(qi);
        let card = self.ui.widget(cx, SHELF_CARDS[slot]);
        let photo = card.image(cx, ids!(photo));
        let soon = card.view(cx, ids!(soon));
        if self.bind_world_photo(cx, &photo, file) {
            self.shelf_slot_photo[slot] = Some(file);
            photo.set_visible(cx, true);
            soon.set_visible(cx, false);
        }
    }

    /// Ask for the next few dishes' photos so a wrap rarely hits an empty cache.
    fn prefetch_shelf_photos(&mut self, cx: &mut Cx) {
        let len = self.shelf_hits.len();
        if len == 0 {
            return;
        }
        let start = if self.shelf_flow_left {
            self.shelf_next_item
        } else {
            self.shelf_prev_item
        };
        for k in 0..SHELF_SLOT_COUNT {
            let idx = if self.shelf_flow_left {
                (start + k) % len
            } else {
                shelf_wrap_index(start as isize - k as isize, len)
            };
            if let Some(file) = self.shelf_hits[idx].photo {
                self.ensure_world_photo_bytes(cx, file);
            }
        }
    }

    fn paint_shelf(&mut self, cx: &mut Cx) {
        if self.shelf_hits.is_empty() && self.shelf_query.trim().is_empty() {
            self.rebuild_shelf_hits();
            self.reset_shelf_slots();
        }
        let list_len = self.shelf_hits.len();
        if list_len == 0 {
            for path in SHELF_SLOTS {
                self.ui.view(cx, path).set_visible(cx, false);
            }
            self.paint_shelf_note(cx);
            self.paint_shelf_chrome(cx);
            self.ui.view(cx, ids!(menus.shelf_parade)).redraw(cx);
            return;
        }
        self.paint_shelf_note(cx);
        for i in 0..SHELF_SLOT_COUNT {
            self.paint_shelf_slot(cx, i, false);
            self.place_shelf_slot(cx, i);
        }
        self.prefetch_shelf_photos(cx);
        self.ui
            .view(cx, ids!(menus.shelf_parade))
            .set_scroll_pos(cx, dvec2(0.0, 0.0));
        self.paint_shelf_chrome(cx);
        self.ui.view(cx, ids!(menus.shelf_parade)).redraw(cx);
    }

    /// Backspace / clear: rebuild hits immediately, paint cards after a short quiet.
    fn flush_shelf_search_paint(&mut self, cx: &mut Cx, time: f64) -> bool {
        if !self.shelf_search_dirty {
            return false;
        }
        const QUIET: f64 = 0.14;
        if self.shelf_search_quiet_until <= 0.0 {
            self.shelf_search_quiet_until = time + QUIET;
            self.shelf_anim_frame = cx.new_next_frame();
            return true;
        }
        if time < self.shelf_search_quiet_until {
            self.shelf_anim_frame = cx.new_next_frame();
            return true;
        }
        self.shelf_search_dirty = false;
        self.shelf_search_quiet_until = 0.0;
        self.paint_shelf(cx);
        if self.shelf_playing {
            self.shelf_arm_anim(cx);
        }
        true
    }

    fn tick_shelf_anim(&mut self, cx: &mut Cx, time: f64) {
        // While the search field is being edited (backspace/clear), only flush
        // the deferred card paint — do not also scroll the parade this frame.
        if self.shelf_search_dirty {
            self.flush_shelf_search_paint(cx, time);
            return;
        }
        if !self.shelf_playing || self.shelf_speed_level == 0 {
            return;
        }
        let list_len = self.shelf_hits.len();
        if list_len < 2 {
            return;
        }
        if self.shelf_last_t <= 0.0 {
            self.shelf_last_t = time;
            self.shelf_anim_frame = cx.new_next_frame();
            return;
        }
        let dt = (time - self.shelf_last_t).clamp(0.0, 0.05);
        self.shelf_last_t = time;
        let step = self.shelf_speed_px() * dt;
        // Move each card; when one leaves, wrap it alone and rebind only that card.
        let mut wrapped: Option<usize> = None;
        if self.shelf_flow_left {
            for i in 0..SHELF_SLOT_COUNT {
                self.shelf_slot_x[i] -= step;
                if self.shelf_slot_x[i] <= -SHELF_PITCH {
                    self.shelf_slot_x[i] += SHELF_TRACK;
                    self.shelf_slot_item[i] = self.shelf_next_item;
                    self.shelf_next_item = (self.shelf_next_item + 1) % list_len;
                    self.shelf_prev_item = shelf_wrap_index(
                        self.shelf_slot_item[i] as isize - 1,
                        list_len,
                    );
                    wrapped = Some(i);
                }
            }
        } else {
            for i in 0..SHELF_SLOT_COUNT {
                self.shelf_slot_x[i] += step;
                if self.shelf_slot_x[i] >= SHELF_TRACK - SHELF_PITCH {
                    self.shelf_slot_x[i] -= SHELF_TRACK;
                    self.shelf_slot_item[i] = self.shelf_prev_item;
                    self.shelf_prev_item = shelf_wrap_index(
                        self.shelf_prev_item as isize - 1,
                        list_len,
                    );
                    self.shelf_next_item = shelf_wrap_index(
                        self.shelf_slot_item[i] as isize + SHELF_SLOT_COUNT as isize,
                        list_len,
                    );
                    wrapped = Some(i);
                }
            }
        }
        if let Some(slot) = wrapped {
            // Rebind labels; keep the old texture until the new file is cached.
            self.shelf_slot_country[slot] = None;
            self.paint_shelf_slot(cx, slot, true);
            self.prefetch_shelf_photos(cx);
        } else {
            // Idle frame: bind at most one deferred photo (never on a wrap frame).
            self.flush_one_shelf_photo(cx);
            self.prefetch_shelf_photos(cx);
        }
        self.place_all_shelf_slots(cx);
        self.ui.view(cx, ids!(menus.shelf_parade)).redraw(cx);
        self.shelf_anim_frame = cx.new_next_frame();
    }

    fn set_shelf_playing(&mut self, cx: &mut Cx, playing: bool) {
        self.shelf_playing = playing;
        if self.shelf_query.trim().is_empty() {
            self.shelf_want_playing = playing;
        }
        self.paint_shelf_chrome(cx);
        if playing {
            self.shelf_arm_anim(cx);
        } else {
            // Pause: land on a full card + intentional next-card peek.
            self.snap_shelf_to_nearest_card(cx);
        }
    }

    /// After hero shaders settle, reveal deferred bands and bind the parade.
    fn maybe_finish_shelf_warmup(&mut self, cx: &mut Cx) {
        if self.shelf_warmup_frames == 0 {
            return;
        }
        self.shelf_warmup_frames = self.shelf_warmup_frames.saturating_sub(1);
        if self.shelf_warmup_frames > 0 {
            let _ = cx.new_next_frame();
            return;
        }
        for path in DEFERRED_FIRST_PAINT {
            self.ui.view(cx, path).set_visible(cx, true);
        }
        self.paint_floor(cx);
        self.paint_shelf(cx);
        self.bind_feature_icons(cx);
        if self.shelf_want_playing {
            self.set_shelf_playing(cx, true);
        }
        self.ui.redraw(cx);
    }

    fn set_shelf_speed(&mut self, cx: &mut Cx, level: u8) {
        self.shelf_speed_level = level.min(SHELF_SPEED_MAX_LEVEL);
        self.paint_shelf_chrome(cx);
        if self.shelf_playing && self.shelf_speed_level > 0 {
            self.shelf_arm_anim(cx);
        }
    }

    fn set_shelf_query(&mut self, cx: &mut Cx, query: String) {
        if query == self.shelf_query {
            return;
        }
        let was_searching = !self.shelf_query.trim().is_empty();
        let searching = !query.trim().is_empty();
        if searching && !was_searching {
            self.shelf_want_playing = self.shelf_playing;
            self.shelf_playing = false;
        } else if !searching && was_searching {
            self.shelf_playing = self.shelf_want_playing;
        } else if searching {
            self.shelf_playing = false;
        }
        self.shelf_query = query;
        self.rebuild_shelf_hits();
        self.reset_shelf_slots();
        self.shelf_photo_queue.clear();
        // Paint after typing settles (flush_shelf_search_paint).
        self.shelf_search_dirty = true;
        self.shelf_search_quiet_until = 0.0;
        self.paint_shelf_note(cx);
        self.paint_shelf_chrome(cx);
        self.shelf_anim_frame = cx.new_next_frame();
    }

    /// Put `file` into a card's Image: decode cached bytes now, else clear
    /// Decode `file` into `image` when bytes are already cached. Returns false
    /// if the bytes are still missing (caller must not blank the Image).
    /// Synchronous WebP decode on purpose — Makepad's async image path
    /// decodes on a thread pool, which the `--no-threads` wasm build lacks
    /// (cards stayed black in the browser).
    fn bind_world_photo(&mut self, cx: &mut Cx, image: &ImageRef, file: &'static str) -> bool {
        self.ensure_world_photo_bytes(cx, file);
        let Some(bytes) = self.photo_bytes.get(file).cloned() else {
            return false;
        };
        if let Err(err) = image.load_webp_from_data(cx, &bytes) {
            log!("khaynjo-site: world photo {file}: {err:?}");
            return false;
        }
        true
    }

    /// Load disk / start HTTP for `file` without touching any Image texture.
    fn ensure_world_photo_bytes(&mut self, cx: &mut Cx, file: &'static str) {
        if self.photo_bytes.contains_key(file) {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = cx;
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("resources/dishes/world")
                .join(file);
            match std::fs::read(&path) {
                Ok(bytes) => {
                    self.photo_bytes
                        .insert(file.to_string(), std::rc::Rc::new(bytes));
                }
                Err(err) => log!("khaynjo-site: {}: {err}", path.display()),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            if self.photo_pending.iter().any(|(_, f)| f == file) {
                return;
            }
            let pathname = match cx.os_type() {
                OsType::Web(page) => page.pathname.clone(),
                _ => String::new(),
            };
            let id = LiveId::unique();
            cx.http_request(
                id,
                HttpRequest::new(world_photo_web_path(&pathname, file), HttpMethod::GET),
            );
            self.photo_pending.push((id, file.to_string()));
        }
    }

    /// Start HTTP / disk load for a feature-card icon (after first paint).
    fn ensure_feature_icon_bytes(&mut self, cx: &mut Cx, file: &'static str) {
        if self.photo_bytes.contains_key(file) {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = cx;
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("resources/icons")
                .join(file);
            match std::fs::read(&path) {
                Ok(bytes) => {
                    self.photo_bytes
                        .insert(file.to_string(), std::rc::Rc::new(bytes));
                }
                Err(err) => log!("khaynjo-site: {}: {err}", path.display()),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            if self.photo_pending.iter().any(|(_, f)| f == file) {
                return;
            }
            let pathname = match cx.os_type() {
                OsType::Web(page) => page.pathname.clone(),
                _ => String::new(),
            };
            let id = LiveId::unique();
            cx.http_request(
                id,
                HttpRequest::new(feature_icon_web_path(&pathname, file), HttpMethod::GET),
            );
            self.photo_pending.push((id, file.to_string()));
        }
    }

    /// Decode cached feature icons into the deferred features band.
    fn bind_feature_icons(&mut self, cx: &mut Cx) {
        for (path, file) in FEATURE_ICONS {
            self.ensure_feature_icon_bytes(cx, file);
            let Some(bytes) = self.photo_bytes.get(file).cloned() else {
                continue;
            };
            let image = self.ui.image(cx, path);
            if let Err(err) = image.load_webp_from_data(cx, &bytes) {
                log!("khaynjo-site: feature icon {file}: {err:?}");
            }
        }
    }

    /// Fetched photo/icon bytes land here; rebind shelf slots and feature cards.
    fn handle_photo_responses(&mut self, cx: &mut Cx, responses: &NetworkResponsesEvent) {
        let mut landed: Vec<String> = Vec::new();
        for response in responses {
            let (request_id, body) = match response {
                NetworkResponse::HttpResponse { request_id, response } => (
                    *request_id,
                    (200..300)
                        .contains(&response.status_code)
                        .then(|| response.body.clone())
                        .flatten(),
                ),
                NetworkResponse::HttpError { request_id, .. } => (*request_id, None),
                _ => continue,
            };
            let Some(pos) = self.photo_pending.iter().position(|(id, _)| *id == request_id) else {
                continue;
            };
            let (_, file) = self.photo_pending.remove(pos);
            match body {
                Some(bytes) => {
                    self.photo_bytes
                        .insert(file.clone(), std::rc::Rc::new(bytes));
                    landed.push(file);
                }
                None => log!("khaynjo-site: asset {file} did not load"),
            }
        }
        if landed.is_empty() {
            return;
        }
        if FEATURE_ICONS
            .iter()
            .any(|(_, file)| landed.iter().any(|f| f == *file))
        {
            self.bind_feature_icons(cx);
        }
        // Queue every visible slot that needs a just-landed file, then flush one.
        let len = self.shelf_hits.len();
        if len == 0 {
            return;
        }
        for slot in 0..SHELF_SLOT_COUNT {
            let want = self.shelf_hits[self.shelf_slot_item[slot] % len].photo;
            let Some(file) = want else {
                continue;
            };
            if !landed.iter().any(|f| f == file) {
                continue;
            }
            if self.shelf_slot_photo[slot] == Some(file) {
                continue;
            }
            self.shelf_photo_queue.retain(|(s, _)| *s != slot);
            self.shelf_photo_queue.push((slot, file));
        }
        self.flush_one_shelf_photo(cx);
        self.ui.view(cx, ids!(menus.shelf_parade)).redraw(cx);
    }

}

/// A language pack as this page draws it. IBM Plex Sans (the body faces)
/// gives U+02BB MODIFIER LETTER TURNED COMMA a 600-unit advance with the
/// ink in its middle — about a space of air each side — so every Uzbek
/// oʻ / gʻ read as "o ʻ zingizda". The page draws the same turned-comma
/// shape as U+2018, which Plex spaces like a letter. The packs keep the
/// Uzbek letter: the HTML pages draw it with the system font.
fn page_pack_text(text: String) -> String {
    if text.contains('\u{02BB}') {
        text.replace('\u{02BB}', "\u{2018}")
    } else {
        text
    }
}

/// The size the page asked for (before a fit pass shrank it) — the same
/// reading as `site_i18n`'s fit passes.
fn asked_size(sizes: &FitSizes, uid: WidgetUid, current: f32) -> f32 {
    match sizes.get(&uid) {
        Some(&(base, applied)) if (applied - current).abs() < 0.01 => base,
        _ => current,
    }
}

/// Width a Markdown's text takes on one line at the size the page asked for.
fn markdown_line_width(cx: &mut Cx, w: &WidgetRef, sizes: &FitSizes) -> f64 {
    let text = w.text();
    let uid = w.widget_uid();
    let Some(mut md) = w.borrow_mut::<Markdown>() else {
        return 0.0;
    };
    let saved = md.draw_text.text_style.clone();
    md.draw_text.text_style = md.text_style_normal.clone();
    md.draw_text.text_style.font_size = asked_size(sizes, uid, md.text_style_normal.font_size);
    let need = site_i18n::text_width(cx, &md.draw_text, &text);
    md.draw_text.text_style = saved;
    need
}

/// Width a CTA Button takes at the size the page asked for.
fn cta_button_width(cx: &mut Cx, w: &WidgetRef, sizes: &FitSizes) -> f64 {
    let text = w.text();
    let uid = w.widget_uid();
    let Some(mut b) = w.borrow_mut::<Button>() else {
        return 0.0;
    };
    let current = b.draw_text.text_style.font_size;
    b.draw_text.text_style.font_size = asked_size(sizes, uid, current);
    let need = site_i18n::text_width(cx, &b.draw_text, &text);
    b.draw_text.text_style.font_size = current;
    need + CTA_CHROME
}

/// `App::mirror_page` over a widget tree.
struct Mirror<'a> {
    rtl: bool,
    /// Subtrees left as they are.
    keep: &'a [WidgetUid],
    /// Markdown that aligns like the translated copy (`note_untranslated`).
    untranslated: &'a HashSet<WidgetUid>,
    /// Each view's own `align.x` and whether its children are reversed now;
    /// each untranslated Markdown's own `paragraph_align_x`.
    state: &'a mut HashMap<WidgetUid, (f64, bool)>,
}

impl Mirror<'_> {
    /// Every view under `w` but the `keep` subtrees: reverse a row's
    /// children while `rtl` (a stacked row keeps its order) and align to the
    /// right; put both back for a left-to-right language.
    fn views(&mut self, w: &WidgetRef) {
        w.children(&mut |_, child| {
            let uid = child.widget_uid();
            if self.keep.contains(&uid) {
                return;
            }
            if let Some(mut view) = child.borrow_mut::<View>() {
                let (own_align, reversed) = self.state.entry(uid).or_insert((view.layout.align.x, false));
                let want = self.rtl && matches!(view.layout.flow, Flow::Right { .. });
                if *reversed != want {
                    view.children.reverse();
                    *reversed = want;
                }
                view.layout.align.x = if self.rtl { 1.0 - *own_align } else { *own_align };
            } else if self.untranslated.contains(&uid)
                && let Some(mut md) = child.borrow_mut::<Markdown>()
            {
                let (own_align, _) = *self.state.entry(uid).or_insert((md.paragraph_align_x, false));
                md.paragraph_align_x = if self.rtl { 1.0 - own_align } else { own_align };
            }
            self.views(&child);
        });
    }
}

fn collect_label_sizes(widget: &WidgetRef, out: &mut HashMap<WidgetUid, f32>) {
    widget.children(&mut |_, child| {
        if let Some(label) = child.borrow::<Label>() {
            out.insert(child.widget_uid(), label.draw_text.text_style.font_size);
        } else if let Some(md) = child.borrow::<Markdown>() {
            out.insert(child.widget_uid(), md.draw_text.text_style.font_size);
        }
        collect_label_sizes(&child, out);
    });
}

fn scale_labels(widget: &WidgetRef, tier: Tier, desk: &HashMap<WidgetUid, f32>) {
    widget.children(&mut |_, child| {
        if let Some(&base) = desk.get(&child.widget_uid()) {
            let scaled = base * tier.type_scale(base);
            if let Some(mut label) = child.borrow_mut::<Label>() {
                label.draw_text.text_style.font_size = scaled;
            } else if let Some(mut md) = child.borrow_mut::<Markdown>() {
                md.font_size = scaled;
                md.draw_text.text_style.font_size = scaled;
                md.text_style_normal.font_size = scaled;
                md.text_style_bold.font_size = scaled;
                md.text_style_italic.font_size = scaled;
                md.text_style_bold_italic.font_size = scaled;
            }
        }
        scale_labels(&child, tier, desk);
    });
}

#[cfg(any(test, not(target_arch = "wasm32")))]
fn parse_preview(spec: &str) -> (Option<(f64, f64)>, Option<&'static str>) {
    let (size_part, section_part) = match spec.split_once(':') {
        Some((s, c)) => (s, Some(c)),
        None if spec.contains('x') => (spec, None),
        None => ("", Some(spec)),
    };
    let size = size_part.split_once('x').and_then(|(w, h)| {
        let w = w.trim().parse::<f64>().ok()?;
        let h = h.trim().parse::<f64>().ok()?;
        (w >= 200.0 && h >= 200.0).then_some((w, h))
    });
    let section = section_part.and_then(section_from_hash);
    (size, section)
}

fn url_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn open_link(cx: &mut Cx, url: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        // External destinations (Play, WhatsApp, other brands) → new tab.
        cx.open_url(url, OpenUrlInPlace::No);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = cx;
        #[cfg(target_os = "windows")]
        let spawned = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
        #[cfg(target_os = "macos")]
        let spawned = std::process::Command::new("open").arg(url).spawn();
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let spawned = std::process::Command::new("xdg-open").arg(url).spawn();
        if let Err(err) = spawned {
            log!("could not open {url}: {err}");
        }
    }
}

/// Same-site paths (Login /account, privacy, shop, …) replace this tab.
fn open_same_site(cx: &mut Cx, url: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        cx.open_url(url, OpenUrlInPlace::Yes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        open_link(cx, url);
    }
}

/// Makepad EN chip → `#lang` (keep `#auth=` so the Login chip stays signed-in).
fn open_lang_picker(cx: &mut Cx) {
    #[cfg(target_arch = "wasm32")]
    {
        let url = bridge_hash(cx, "lang");
        cx.open_url(&url, OpenUrlInPlace::Yes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = cx;
        log!("language picker is web-only");
    }
}

/// Signed-in chip → `#authmenu` (HTML Logout / Account menu).
fn open_auth_menu(cx: &mut Cx) {
    #[cfg(target_arch = "wasm32")]
    {
        let url = bridge_hash(cx, "authmenu");
        cx.open_url(&url, OpenUrlInPlace::Yes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = cx;
        log!("auth menu is web-only");
    }
}

/// `#<action>` for the HTML chrome (`lang` picker, `authmenu`) that keeps the
/// page's `l=` (language) segment.
#[cfg(target_arch = "wasm32")]
fn bridge_hash(cx: &Cx, action: &str) -> String {
    let mut url = format!("#{action}");
    if let OsType::Web(page) = cx.os_type() {
        if let Some(lang) = site_i18n::lang_from_hash(&page.hash) {
            url.push_str(&format!("&l={lang}"));
        }
    }
    url
}

/// `go_face` in ui.rs: the place of the profile photo in the top bar (as
/// wide as the GitHub mark's).
const AUTH_PHOTO_PLACE_W: f64 = 44.0;

/// Take the one-off segments — `auth=` (who is signed in) and `ap=` (the
/// profile photo's PNG, `auth_face`) — out of the address once they are read:
/// they are not kept, shared or reloaded, and the address bar shows only
/// what the visitor opened.
fn forget_bridge_segments(cx: &mut Cx) {
    let OsType::Web(page) = cx.os_type() else {
        return;
    };
    let Some(hash) = hash_without_bridge_segments(&page.hash) else {
        return;
    };
    let address = format!("{}{}{}", page.pathname, page.search, hash);
    cx.browser_update_url(&address, true);
}

impl MatchEvent for App {
    fn handle_startup(&mut self, cx: &mut Cx) {
        // Script #[rust] bools/u8 default to false/0 — set parade defaults here.
        // Shelf starts paused/hidden: first-wave WebGL on Mali-T830 cannot
        // compile hero + 10 Images + WorldFont together (blank cream canvas).
        self.shelf_playing = false;
        self.shelf_want_playing = true;
        self.shelf_flow_left = true;
        self.shelf_speed_level = SHELF_SPEED_DEFAULT_LEVEL;
        self.rebuild_shelf_hits();
        self.reset_shelf_slots();
        self.apply_gates(cx);
        for path in DEFERRED_FIRST_PAINT {
            self.ui.view(cx, path).set_visible(cx, false);
        }
        for path in SHELF_SLOTS {
            self.ui.view(cx, path).set_visible(cx, false);
        }
        self.paint_nav_active(cx);
        // Keys go to the page from the start (the `page` selection root also
        // answers Ctrl/Cmd+A with nothing focused).
        self.ui.view(cx, ids!(page)).set_key_focus(cx);
        self.hold_section(self.section_from_page(cx));
        // ~0.25s at 60fps — enough for hero RoundedView/text to compile alone.
        self.shelf_warmup_frames = 24;
        self.auth_chip_poll = 90;
        let _ = cx.new_next_frame();
        #[cfg(not(target_arch = "wasm32"))]
        self.apply_native_preview(cx);
        // While every word is still English (before a pack is applied).
        self.note_untranslated(cx);
        // `#l=<code>` from lang-nav.js (or SITE_LANG natively): fetch that pack.
        self.sync_lang(cx);
    }

    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        for (path, section) in NAV_LINKS {
            if self.ui.button(cx, path).clicked(actions) {
                self.scroll_to(cx, section);
            }
        }
        if self.ui.button(cx, ids!(brand_hit)).clicked(actions) {
            self.scroll_to(cx, "top");
        }
        self.handle_floor(cx, actions);
        if self.ui.button(cx, ids!(menus.shelf_flow_left)).clicked(actions) {
            // ← — world flows left (default).
            self.shelf_flow_left = true;
            if self.shelf_playing {
                self.shelf_arm_anim(cx);
            }
        }
        if self.ui.button(cx, ids!(menus.shelf_flow_right)).clicked(actions) {
            // → — world flows right.
            self.shelf_flow_left = false;
            if self.shelf_playing {
                self.shelf_arm_anim(cx);
            }
        }
        if self.ui.button(cx, ids!(menus.shelf_play)).clicked(actions) {
            if !self.shelf_query.trim().is_empty() {
                self.shelf_want_playing = !self.shelf_want_playing;
                self.paint_shelf_chrome(cx);
            } else {
                self.set_shelf_playing(cx, !self.shelf_playing);
            }
        }
        if self.ui.button(cx, ids!(menus.shelf_speed_down)).clicked(actions) {
            let next = self.shelf_speed_level.saturating_sub(1);
            self.set_shelf_speed(cx, next);
        }
        if self.ui.button(cx, ids!(menus.shelf_speed_up)).clicked(actions) {
            let next = self.shelf_speed_level.saturating_add(1);
            self.set_shelf_speed(cx, next);
        }
        if let Some(text) = self.ui.text_input(cx, ids!(menus.shelf_find)).changed(actions) {
            // The placeholder is a Label over the input (translatable, any script).
            self.ui
                .widget(cx, ids!(menus.shelf_find_hint))
                .set_visible(cx, text.is_empty());
            self.set_shelf_query(cx, text);
        }
        let download = self.ui.button(cx, ids!(bar_cta)).clicked(actions)
            || self.ui.button(cx, ids!(hero_cta.store_row.download)).clicked(actions)
            || self.ui.button(cx, ids!(close_cta.store_row.download)).clicked(actions)
            || self.ui.button(cx, ids!(to_play)).clicked(actions);
        if download {
            self.download(cx);
        }
        let download_ms = self
            .ui
            .button(cx, ids!(hero_cta.store_row.download_ms))
            .clicked(actions)
            || self
                .ui
                .button(cx, ids!(close_cta.store_row.download_ms))
                .clicked(actions)
            || self.ui.button(cx, ids!(to_microsoft)).clicked(actions);
        if download_ms {
            self.download_microsoft(cx);
        }
        let whatsapp = self.ui.button(cx, ids!(hero_cta.whatsapp)).clicked(actions)
            || self.ui.button(cx, ids!(close_cta.whatsapp)).clicked(actions);
        if whatsapp {
            self.whatsapp(cx);
        }
        if self.ui.button(cx, ids!(to_privacy)).clicked(actions) {
            let url = self.site_url(cx, PRIVACY_PATH);
            open_same_site(cx, &url);
        }
        if self.ui.button(cx, ids!(to_terms)).clicked(actions) {
            let url = self.site_url(cx, TERMS_PATH);
            open_same_site(cx, &url);
        }
        if self.ui.button(cx, ids!(to_cancellation)).clicked(actions) {
            let url = self.site_url(cx, CANCELLATION_PATH);
            open_same_site(cx, &url);
        }
        if self.ui.button(cx, ids!(to_photo_credits)).clicked(actions) {
            let url = self.site_url(cx, PHOTO_CREDITS_PATH);
            open_same_site(cx, &url);
        }
        if self.ui.button(cx, ids!(to_shop)).clicked(actions)
            || self.ui.button(cx, ids!(go_cloud_shop)).clicked(actions)
        {
            let url = self.site_url(cx, SHOP_PATH);
            open_same_site(cx, &url);
        }

        // Footer "Account" → manage account page (no bounce-back).
        if self.ui.button(cx, ids!(to_account)).clicked(actions) {
            let url = self.site_url(cx, ACCOUNT_PATH);
            open_same_site(cx, &url);
        }
        // Topbar Login → account; the signed-in face (initials or the profile
        // photo) → Logout/Account menu.
        if self.ui.button(cx, ids!(go_login)).clicked(actions)
            || self.ui.button(cx, ids!(open_auth_face)).clicked(actions)
        {
            if self.auth.signed_in() {
                open_auth_menu(cx);
            } else {
                let url = self.site_url(cx, "/account?next=/");
                open_same_site(cx, &url);
            }
        }
        // EN is a real topbar NavLink; opens the HTML 115-lang picker (hash bridge).
        if self.ui.button(cx, ids!(open_nav_github)).clicked(actions) {
            open_link(cx, "https://github.com/gotigin/khaynjo/tree/main/apps/khaynjo");
        }
        if self.ui.button(cx, ids!(go_lang)).clicked(actions) {
            open_lang_picker(cx);
        }
        if self.ui.button(cx, ids!(to_kumkaj)).clicked(actions)
            || self.ui.button(cx, ids!(foot_kumkaj)).clicked(actions)
        {
            let url = self.kumkaj_url(cx);
            open_link(cx, &url);
        }
        if self.ui.button(cx, ids!(foot_gotigin)).clicked(actions) {
            open_link(cx, "https://gotigin.com/");
        }
        if self.ui.button(cx, ids!(foot_product)).clicked(actions) {
            let url = self.site_url(cx, "/");
            open_link(cx, &url);
        }
    }
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        crate::makepad_widgets::script_mod(vm);
        self::script_mod(vm)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        if let Event::NetworkResponses(responses) = event {
            self.handle_photo_responses(cx, responses);
            self.handle_lang_responses(cx, responses);
            self.handle_auth_photo_response(cx, responses);
        }
        // The visitor scrolls, touches, clicks or types: the page is theirs.
        if matches!(
            event,
            Event::Scroll(_) | Event::TouchUpdate(_) | Event::MouseDown(_) | Event::KeyDown(_)
        ) {
            self.pending_section = None;
        }
        self.match_event(cx, event);
        self.ui.handle_event(cx, event, &mut Scope::empty());
        match event {
            Event::Startup | Event::WindowGeomChange(_) => {
                if matches!(event, Event::Startup) {
                    self.auth_chip_poll = 90; // ~1.5s at 60fps for Auth restore
                    let _ = cx.new_next_frame();
                }
                self.apply_responsive(cx);
            }
            // hashchange (incl. `#auth=`) arrives as Signal on web.
            Event::Signal => {
                self.sync_auth_chip(cx);
                self.sync_lang(cx);
            }
            Event::Scroll(_) => {
                self.paint_nav_active(cx);
            }
            Event::NextFrame(ne) => {
                if self.laid_out.is_none() {
                    self.apply_responsive(cx);
                }
                // firebase-init may write the chip after first paint.
                self.sync_auth_chip(cx);
                self.maybe_finish_shelf_warmup(cx);
                self.paint_nav_active(cx);
                if ne.set.contains(&self.shelf_anim_frame) {
                    self.tick_shelf_anim(cx, ne.time);
                }
                // Deep link (#menus) once the page has drawn and has a size.
                if self.follow_section(cx, event) {
                    self.flush_pending_shelf_query(cx);
                }
            }
            Event::Draw(_) => {
                if self.laid_out.is_none() {
                    self.apply_responsive(cx);
                }
                // Script faces load after the first draw; measure again.
                self.fit_top_bar(cx);
                self.fit_copy(cx);
                self.paint_nav_active(cx);
                if self.follow_section(cx, event) {
                    self.flush_pending_shelf_query(cx);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_opens_a_section_or_an_old_chapter() {
        assert_eq!(section_from_hash("#menus"), Some("menus"));
        assert_eq!(section_from_hash("#FAQ"), Some("faq"));
        // Old deck links keep working.
        assert_eq!(section_from_hash("#kot"), Some("how"));
        assert_eq!(section_from_hash("#menu"), Some("menus"));
        assert_eq!(section_from_hash("#3"), Some("how"));
        assert_eq!(section_from_hash("#10"), Some("start"));
        assert_eq!(section_from_hash("#11"), None);
        assert_eq!(section_from_hash(""), None);
        assert_eq!(section_from_hash("#auth=LO"), None);
        assert_eq!(section_from_hash("#menus&auth=LO"), Some("menus"));
        assert_eq!(auth_signal_from_hash("#auth=LO"), Some(Some("LO".into())));
        assert_eq!(auth_signal_from_hash("#menus&auth=AB"), Some(Some("AB".into())));
        assert_eq!(auth_signal_from_hash("#menus"), None);
        assert_eq!(auth_signal_from_hash("#auth=-"), Some(None));
        assert_eq!(auth_signal_from_hash("#auth="), Some(None));
        assert_eq!(hash_without_bridge_segments("#menus&l=hi"), None);
        assert_eq!(hash_without_bridge_segments("#auth=GS").as_deref(), Some(""));
        assert_eq!(
            hash_without_bridge_segments("#menus&auth=GS&ap=0&l=hi").as_deref(),
            Some("#menus&l=hi")
        );
        // Every old chapter maps to a real section.
        for (_, to) in OLD_CHAPTERS {
            assert!(SECTIONS.iter().any(|(id, _)| *id == to), "{to}");
        }
        for (_, to) in NAV_LINKS {
            assert!(SECTIONS.iter().any(|(id, _)| *id == to), "{to}");
        }
    }

    #[test]
    fn preview_spec_parses_size_and_section() {
        assert_eq!(parse_preview("390x844:menus"), (Some((390.0, 844.0)), Some("menus")));
        assert_eq!(parse_preview("1280x800"), (Some((1280.0, 800.0)), None));
        assert_eq!(parse_preview("kot"), (None, Some("how")));
    }

    #[test]
    fn opening_floor_shows_every_colour_but_paid() {
        let mut idx: Vec<_> = OPENING_FLOOR.iter().map(|v| v.index()).collect();
        idx.sort();
        assert_eq!(idx, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(TILE_LAYERS.len(), Visit::ALL.len());
    }

    #[test]
    fn owner_switches_match_shipped_state() {
        assert!(WHATSAPP_NUMBER.is_none());
        assert!(DOWNLOADS_LIVE);
        assert!(DOWNLOAD_URL.contains("play.google.com/store/apps/details?id=com.khaynjo"));
        assert!(MICROSOFT_STORE_URL.contains("apps.microsoft.com/detail/9n89hx706mqt"));
        assert!(!LAN_PILOT_PASSED);
    }

    #[test]
    fn layout_floor_is_phone_width() {
        assert_eq!(MIN_WIDTH, 320.0);
        assert!(Tier::from_size(MIN_WIDTH, 800.0) == Tier::Phone);
    }

    #[test]
    fn whatsapp_prefill_is_percent_encoded() {
        assert_eq!(
            url_encode(WHATSAPP_MESSAGE),
            "Khaynjo%20demo%20%E2%80%94%20restaurant%20type%2C%20tables%2C%20city"
        );
    }

    fn workspace(rel: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
    }

    /// "115+ languages" is the app's own catalogue size (the product floor
    /// says "115+": docs/WEBSITES.md § Language catalogue).
    #[test]
    fn language_count_matches_the_app() {
        let locale = std::fs::read_to_string(workspace("apps/khaynjo/src/locale.rs")).unwrap();
        let block = locale
            .split("pub const LANGUAGES: &[LanguageInfo] = &[")
            .nth(1)
            .and_then(|s| s.split("\n];").next())
            .unwrap();
        let n = block.matches("LanguageInfo {").count();
        let ui = include_str!("ui.rs");
        assert!(
            ui.contains(&format!("{n}+ languages")) || ui.contains(&format!("{n} languages")),
            "site says {n} languages"
        );
    }

    #[test]
    fn world_shelf_data_is_complete_and_photos_exist() {
        // 193 UN members + 6 extras from the research pack.
        assert_eq!(WORLD.len(), 199);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/dishes/world");
        let mut seen = std::collections::HashSet::new();
        for d in WORLD {
            assert!(!d.country.trim().is_empty() && !d.dish.trim().is_empty());
            assert!(!d.country_native.trim().is_empty() && !d.dish_native.trim().is_empty(), "{}", d.country);
            assert!(seen.insert(d.country), "duplicate {}", d.country);
            if let Some(file) = d.photo {
                assert!(dir.join(file).is_file(), "{file} shipped");
            }
        }
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.ends_with(".webp") {
                assert!(WORLD.iter().any(|d| d.photo == Some(name.as_str())), "orphan {name}");
            }
        }
        assert!(world_photo_count() >= 60, "most of the shelf has photos");
    }

    #[test]
    fn shelf_parade_wraps_the_whole_world() {
        let list = shelf_filter_hits("");
        assert_eq!(list.len(), WORLD.len());
        let mut seen = std::collections::HashSet::new();
        let mut i = 0isize;
        for _ in 0..list.len() {
            let idx = shelf_wrap_index(i, list.len());
            assert!(seen.insert(list[idx].country));
            i += 1;
        }
        assert_eq!(seen.len(), list.len());
        assert_eq!(shelf_wrap_index(-1, 199), 198);
        assert_eq!(shelf_filter_hits("india").len(), 1);
        assert!(shelf_filter_hits("zzzz-nope").is_empty());
    }

    #[test]
    fn world_photo_web_path_follows_page_path() {
        assert_eq!(
            world_photo_web_path("/", "india.webp"),
            "/khaynjo_site/resources/dishes/world/india.webp"
        );
        assert_eq!(
            world_photo_web_path("/preview/", "india.webp"),
            "/preview/khaynjo_site/resources/dishes/world/india.webp"
        );
    }

    #[test]
    fn feature_icon_web_path_follows_page_path() {
        assert_eq!(
            feature_icon_web_path("/", "floor.webp"),
            "/khaynjo_site/resources/icons/floor.webp"
        );
        assert_eq!(
            feature_icon_web_path("/preview/", "floor.webp"),
            "/preview/khaynjo_site/resources/icons/floor.webp"
        );
    }

    /// Feature icons are shipped under resources/icons and listed for lazy bind.
    #[test]
    fn feature_icons_are_shipped() {
        for (_, file) in FEATURE_ICONS {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("resources/icons")
                .join(file);
            assert!(path.is_file(), "{file}");
        }
    }
}
