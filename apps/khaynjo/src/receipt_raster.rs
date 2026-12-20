//! A ticket in a script receipt printers have no letters for — Gujarati,
//! Hindi, Tamil, Arabic, Thai… — goes to a network printer as a picture:
//! each line shaped with the app's own Noto fonts (rustybuzz; bidi order
//! for Arabic and Urdu), drawn 1-bit and sent as ESC/POS raster (`GS v 0`).
//! Chinese, Japanese and Korean are not drawn here (their font is 19 MB):
//! those letters print as "?"; a system printer's driver prints them.

use ab_glyph_rasterizer::{Point, Rasterizer, point};
use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder};
use rustybuzz::{Direction, Face, UnicodeBuffer};
use unicode_bidi::BidiInfo;

/// Dots across 58 mm paper (8 dots/mm); an 80 mm printer prints it too.
pub const PAPER_DOTS: usize = 384;
/// Most bytes of picture data in one `GS v 0` band: strictly under 3 KB.
pub const BAND_PAYLOAD_MAX: usize = 3 * 1024 - 1;

/// Rows per `GS v 0` command: a tall picture is several `GS v 0` bands in
/// one job (standard ESC/POS raster), each band's picture data under 3 KB,
/// at any width.
pub fn band_rows(row_bytes: usize) -> usize {
    (BAND_PAYLOAD_MAX / row_bytes.max(1)).max(1)
}
/// Coverage from which a dot is black (a little under half: thermal heads
/// print thin strokes faint).
const INK: f32 = 0.45;

/// Letter size, line pitch, baseline, side margin, and content width (dots).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RasterMetrics {
    pub em: f32,
    pub line: usize,
    pub baseline: f32,
    pub side: f32,
    /// Dots across the content. [`PAPER_DOTS`] is a 58 mm content width.
    pub width_dots: usize,
}

impl RasterMetrics {
    /// Built-in Standard (bill / OS document) metrics — generic product default.
    pub const fn standard() -> Self {
        Self {
            em: 20.0,
            line: 32,
            baseline: 22.0,
            side: 16.0,
            width_dots: PAPER_DOTS,
        }
    }

    /// Built-in KOT (kitchen) metrics.
    pub const fn kot() -> Self {
        Self {
            em: 24.0,
            line: 36,
            baseline: 26.0,
            side: 4.0,
            width_dots: PAPER_DOTS,
        }
    }

    /// Page width in dots, a multiple of 8 so each raster row is whole bytes.
    pub fn page_dots(self) -> usize {
        let dots = if self.width_dots == 0 {
            PAPER_DOTS
        } else {
            self.width_dots
        };
        dots.max(8) & !7
    }
}

/// Stroke weight for one styled line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RasterWeight {
    Light,
    Regular,
    Bold,
}

/// Where the line sits in the content width. Start is the left edge of the
/// paper; End is the right. The slip text already swapped these for RTL.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LineAlign {
    #[default]
    Start,
    Center,
    End,
}

/// How `\t` columns pack: flex name on the left, reserved slots on the right.
/// Bills and KOTs carry this so Qty / Price / Amount stay readable instead of
/// jamming against the dish name with a hairline gap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabColumnLayout {
    /// Space between columns, in em of the line's type size.
    pub gap_em: f32,
    /// Minimum slot width (em) for each right-hand cell, left-to-right
    /// (qty, then price, then amount, …). `0` = content width only.
    pub min_em: [f32; 4],
    /// Align glyph runs inside each numeric slot (End = money flush-right).
    pub cell_align: LineAlign,
    /// Paint a thin vertical rule in each inter-column gap.
    pub sep: bool,
}

impl TabColumnLayout {
    /// Legacy tight pack (pre-control default): ~0.35 em gap, no min slots.
    /// Numbers still flush-right inside their (content-sized) slot — same as
    /// the old monospace `{:>width$}` expand.
    pub const LEGACY: Self = Self {
        gap_em: 0.35,
        min_em: [0.0; 4],
        cell_align: LineAlign::End,
        sep: false,
    };

    /// Comfortable kitchen Item | Qty.
    pub const fn kot() -> Self {
        Self {
            gap_em: 0.7,
            min_em: [3.5, 0.0, 0.0, 0.0],
            cell_align: LineAlign::End,
            sep: false,
        }
    }

    /// Comfortable guest bill Item | Qty | Price | Amount.
    pub const fn bill() -> Self {
        Self {
            gap_em: 1.15,
            min_em: [3.5, 7.5, 8.5, 0.0],
            cell_align: LineAlign::End,
            sep: false,
        }
    }

    pub fn gap_dots(self, em: f32) -> f32 {
        (em * self.gap_em.max(0.0)).max(4.0)
    }

    pub fn slot_width(self, index: usize, content_w: f32, em: f32) -> f32 {
        let min = self
            .min_em
            .get(index)
            .copied()
            .unwrap_or(0.0)
            .max(0.0)
            * em;
        content_w.max(min)
    }
}

/// One slip line drawn at its own point size, weight, and alignment.
pub struct StyledLine {
    pub text: String,
    pub em: f32,
    pub weight: RasterWeight,
    pub align: LineAlign,
    /// Strike through the name (left of `\t`); qty column stays clear.
    pub strike: bool,
    /// How a `\t` line is laid out: the owner's item columns, a pair line's
    /// two halves, or (jobs from before columns) the old flexible layout.
    /// `None` = [`TabColumnLayout::LEGACY`].
    pub tab: Option<LineColumns>,
}

/// How a `\t` line is laid out.
#[derive(Clone, Debug, PartialEq)]
pub enum LineColumns {
    /// Jobs queued before owner columns: flexible name + reserved slots.
    Legacy(TabColumnLayout),
    /// The owner's item columns (docs/PRINTER.md "Item columns").
    Owner(std::sync::Arc<OwnerColumns>),
    /// A pair line (Date | Table): the line's text and style are the first
    /// half, this is the second. Halves are already in print order (start
    /// half first on the left in LTR; the caller swaps them for RTL).
    Pair(PairHalf),
    /// A picture line (the bill logo): its box, already in dots, placed by
    /// the line's alignment. The line's text is unused.
    Picture(std::sync::Arc<SlipPicture>),
}

/// A picture on a slip as the printer's dots: a box `width` × `height`
/// with the picture already fitted and placed inside it. A box with no ink
/// is blank space of that size (a shown logo line with no picture).
#[derive(Clone, PartialEq)]
pub struct SlipPicture {
    pub width: usize,
    pub height: usize,
    /// Row-major, 8 dots a byte, first dot in the high bit; each row padded
    /// to a whole byte (`width.div_ceil(8)` bytes).
    pub bits: Vec<u8>,
}

impl std::fmt::Debug for SlipPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SlipPicture({}×{})", self.width, self.height)
    }
}

impl SlipPicture {
    pub fn row_bytes(&self) -> usize {
        self.width.div_ceil(8)
    }

    /// Whether the dot at (`x`, `y`) is ink.
    pub fn ink(&self, x: usize, y: usize) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        self.bits
            .get(y * self.row_bytes() + x / 8)
            .is_some_and(|b| b & (0x80 >> (x % 8)) != 0)
    }
}

/// Item columns as the owner set them, in dots.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnerColumns {
    /// The start edge is the right edge (Arabic, Urdu, Persian, Hebrew):
    /// the first column sits at the right and start spaces are on the right.
    pub rtl: bool,
    pub cols: Vec<ColumnBox>,
    /// A thin rule on each border between two columns.
    pub sep: bool,
}

/// One column, like a CSS border box: `width` includes `start` and `end`.
/// All three are dots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnBox {
    pub width: f32,
    pub start: f32,
    pub end: f32,
    /// Start / Center / End of the text inside the column (follows `rtl`).
    pub align: LineAlign,
}

/// The second half of a pair line, with its own field's size, weight and
/// alignment (physical: start already turned for RTL by the caller).
#[derive(Clone, Debug, PartialEq)]
pub struct PairHalf {
    pub text: String,
    pub em: f32,
    pub weight: RasterWeight,
    pub align: LineAlign,
}

/// Smallest and largest size a slip line can have, in dots. A typo guard,
/// not a design limit: sizes are literal (owner, 2026-11-15).
pub const SIZE_MIN: f32 = 1.0;
pub const SIZE_MAX: f32 = 200.0;

/// Dots of the picture in one px. A px is the standard pixel, 1/96 inch —
/// what every other app means by a px (owner, 2026-11-15: "30px means
/// 30px"; 18 px is ordinary reading text). The picture has 576 dots per
/// 80 mm of content (7.2 per mm) on every content width, so a size is the
/// same on 58, 80 or 210 mm, in the preview and on paper.
pub const PX_DOTS: f32 = DOTS_PER_MM * 25.4 / 96.0;

/// Dots of the picture in one mm of content: 576 dots per 80 mm. Item
/// column widths, the OS-document paper size and the px above all use it.
pub const DOTS_PER_MM: f32 = 576.0 / 80.0;

/// A size in px, in the picture's dots.
pub fn px_dots(px: f32) -> f32 {
    px * PX_DOTS
}

/// How the slip is drawn: Standard (bills) vs KOT (kitchen tickets).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlipStyle {
    /// Bill / office-like: slightly wider side margin, tighter line pitch.
    Standard,
    /// Kitchen ticket: larger type, taller line pitch.
    Kot,
}

fn metrics(style: SlipStyle) -> RasterMetrics {
    match style {
        SlipStyle::Standard => RasterMetrics::standard(),
        SlipStyle::Kot => RasterMetrics::kot(),
    }
}


/// Fonts tried in order for each letter: Latin/Cyrillic/Greek first, then
/// every script the app's 110 language packs are written in — a bill or KOT
/// in any of them prints its words, never an empty box
/// (`every_language_prints_with_the_receipt_fonts`, locale.rs).
const FONTS: &[&[u8]] = &[
    include_bytes!("../resources/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansDevanagari-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansGujarati-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansBengali-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansTamil-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansTelugu-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansKannada-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansMalayalam-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansGurmukhi-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansOriya-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansArabic-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansThai-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansHebrew-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansSinhala-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansMyanmar-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansKhmer-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansLao-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansTibetan-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansEthiopic-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansThaana-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansGeorgian-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansArmenian-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansMeeteiMayek-Regular.ttf"),
    include_bytes!("../resources/fonts/NotoSansOlChiki-Regular.ttf"),
    // Chinese, Japanese, Korean: the everyday characters of each (and the
    // language packs' own words) — scripts/site-cjk-font.sh apps/<app>. The
    // screen does not load these (AppCJK, not AppCJK): they are only here.
    // Order is which face a Han character two of them share is drawn from.
    include_bytes!("../resources/fonts/AppCJK-SC.otf"),
    include_bytes!("../resources/fonts/AppCJK-TC.otf"),
    include_bytes!("../resources/fonts/AppCJK-JP.otf"),
    include_bytes!("../resources/fonts/AppCJK-KR.otf"),
];

pub(crate) fn faces() -> Vec<Face<'static>> {
    FONTS.iter().filter_map(|f| Face::from_slice(f, 0)).collect()
}

/// The ESC/POS bytes that print `text` as a picture (kitchen / KOT metrics).
pub fn escpos_picture(text: &str) -> Vec<u8> {
    escpos_picture_style(text, SlipStyle::Kot)
}

/// Standard (bill) raster ESC/POS job.
pub fn escpos_picture_standard(text: &str) -> Vec<u8> {
    escpos_picture_style(text, SlipStyle::Standard)
}

/// KOT raster ESC/POS job (same as [`escpos_picture`]).
pub fn escpos_picture_kot(text: &str) -> Vec<u8> {
    escpos_picture_style(text, SlipStyle::Kot)
}

/// The ESC/POS bytes that print `text` as a picture: reset, the picture in
/// bands, a few blank lines, cut.
pub fn escpos_picture_style(text: &str, style: SlipStyle) -> Vec<u8> {
    escpos_picture_metrics(text, &metrics(style))
}

/// ESC/POS raster using explicit metrics (custom formats).
pub fn escpos_picture_metrics(text: &str, m: &RasterMetrics) -> Vec<u8> {
    let width = m.page_dots();
    pack_escpos_picture(draw_metrics(text, m), width)
}

/// ESC/POS raster where each line keeps its own point size and weight.
pub fn escpos_picture_lines(lines: &[StyledLine], m: &RasterMetrics) -> Vec<u8> {
    let width = m.page_dots();
    pack_escpos_picture(draw_lines(lines, m), width)
}

/// ESC/POS raster of drawn 1-bit rows `width_dots` wide ([`draw_lines`],
/// [`draw_metrics`]).
pub fn escpos_from_drawn(drawn: (Vec<u8>, usize), width_dots: usize) -> Vec<u8> {
    pack_escpos_picture(drawn, width_dots)
}

/// Drawn 1-bit rows `width` dots wide, laid with their left edge at dot `x`
/// (negative: starting past the left) on a line `roll` dots wide and cut at
/// its edges — a format's place across a wider or narrower ESC/POS roll.
pub fn place_drawn(drawn: (Vec<u8>, usize), width: usize, roll: usize, x: i64) -> (Vec<u8>, usize) {
    let (rows, height) = drawn;
    let rb = (width.max(8) & !7) / 8;
    let ob = (roll.max(8) & !7) / 8;
    let mut out = vec![0u8; ob * height];
    for y in 0..height {
        for d in 0..rb * 8 {
            if rows.get(y * rb + d / 8).is_none_or(|b| b & (0x80 >> (d % 8)) == 0) {
                continue;
            }
            let t = x + d as i64;
            if t < 0 || t >= (ob * 8) as i64 {
                continue;
            }
            let t = t as usize;
            out[y * ob + t / 8] |= 0x80 >> (t % 8);
        }
    }
    (out, height)
}

fn pack_escpos_picture(drawn: (Vec<u8>, usize), width_dots: usize) -> Vec<u8> {
    let (rows, height) = drawn;
    let row_bytes = (width_dots.max(8) & !7) / 8;
    let band = band_rows(row_bytes);
    let mut out = vec![0x1B, 0x40]; // ESC @: reset
    for top in (0..height).step_by(band) {
        let h = band.min(height - top);
        // GS v 0, normal size, width in bytes, height in dots (little-endian).
        out.extend_from_slice(&[
            0x1D,
            0x76,
            0x30,
            0x00,
            (row_bytes & 0xFF) as u8,
            (row_bytes >> 8) as u8,
            (h & 0xFF) as u8,
            (h >> 8) as u8,
        ]);
        out.extend_from_slice(&rows[top * row_bytes..(top + h) * row_bytes]);
    }
    // LF only (never CR — overstrike). Then the most common full-cut form.
    out.extend_from_slice(b"\n\n\n\n\n");
    out.extend_from_slice(&[0x1D, 0x56, 0x00]); // GS V 0: full cut
    out
}


/// `text` drawn with kitchen metrics.
pub fn draw(text: &str) -> (Vec<u8>, usize) {
    draw_style(text, SlipStyle::Kot)
}

/// `text` drawn `PAPER_DOTS` wide with a built-in style.
pub fn draw_style(text: &str, style: SlipStyle) -> (Vec<u8>, usize) {
    draw_metrics(text, &metrics(style))
}

// A size of N px is N standard pixels (`PX_DOTS` dots each) on every
// content width; the content width only moves the end edge. A size scaled
// by the width (2026-11-07) and a size read as printer dots (micro text,
// 2026-11-15) were both wrong (docs/PRINTER.md "Sizes", lessons 11).

fn rule_thickness(em: f32, weight: RasterWeight) -> usize {
    let f = match weight {
        RasterWeight::Light => 0.045,
        RasterWeight::Regular => 0.07,
        RasterWeight::Bold => 0.11,
    };
    ((em * f).round() as usize).clamp(2, 8)
}

fn paint_rule(dots: &mut [bool], width: usize, y: usize, side: f32, thick: usize) {
    if width == 0 || thick == 0 {
        return;
    }
    let height = dots.len() / width;
    let x0 = side.ceil().max(0.0) as usize;
    let x1 = ((width as f32) - side).floor().max(0.0) as usize;
    let x1 = x1.min(width);
    if x0 >= x1 {
        return;
    }
    for dy in 0..thick {
        let yy = y + dy;
        if yy >= height {
            break;
        }
        for x in x0..x1 {
            dots[yy * width + x] = true;
        }
    }
}

/// `text` drawn `PAPER_DOTS` wide: packed rows (leftmost dot in the high
/// bit, 1 = black) and the height in dots.
pub fn draw_metrics(text: &str, src: &RasterMetrics) -> (Vec<u8>, usize) {
    let faces = faces();
    let width = src.page_dots();
    // Type size, line spacing and baseline are px; the side margin is dots.
    let m = RasterMetrics {
        em: px_dots(src.em),
        line: ((src.line.max(1) as f32) * PX_DOTS).round().max(1.0) as usize,
        baseline: px_dots(src.baseline),
        width_dots: width,
        ..*src
    };
    let room = width as f32 - 2.0 * m.side;
    enum Built {
        Text(Vec<Placed>),
        Rule,
    }
    let mut built: Vec<Built> = Vec::new();
    for line in text.lines() {
        if is_rule_line(line) {
            built.push(Built::Rule);
        } else {
            built.extend(wrap(&faces, line, room, &m).0.into_iter().map(Built::Text));
        }
    }
    let rule_px = rule_thickness(m.em, RasterWeight::Regular);
    let height = if built.is_empty() {
        m.line
    } else {
        built
            .iter()
            .map(|row| match row {
                Built::Rule => rule_px + 4,
                Built::Text(_) => m.line,
            })
            .sum()
    };
    let mut dots = vec![false; width * height.max(1)];
    let mut y = 0usize;
    for row in &built {
        match row {
            Built::Rule => paint_rule(&mut dots, width, y, m.side, rule_px),
            Built::Text(glyphs) => {
                let baseline = y as f32 + m.baseline;
                for g in glyphs {
                    stamp(&faces[g.face], g, baseline, &m, &mut dots, INK, 0.0);
                }
            }
        }
        y += match row {
            Built::Rule => rule_px + 4,
            Built::Text(_) => m.line,
        };
    }
    let mut rows = vec![0u8; width / 8 * height.max(1)];
    for (i, _) in dots.iter().enumerate().filter(|(_, on)| **on) {
        rows[i / 8] |= 0x80 >> (i % 8);
    }
    (rows, height.max(1))
}

/// Each line at its own size and weight. Bold is a second stamp one dot
/// to the right (no bold cut of every script). Light keeps only the core
/// of the stroke so it is thinner than Regular.
pub fn draw_lines(lines: &[StyledLine], page: &RasterMetrics) -> (Vec<u8>, usize) {
    let faces = faces();
    let width = page.page_dots();
    let side = page.side.max(0.0);
    let room = width as f32 - 2.0 * side;
    let mut rows: Vec<Row> = Vec::new();
    for line in lines {
        // A picture line is its box: as tall as the box (blank when it has
        // no picture), placed by the line's alignment across the content,
        // cut at the content edges like a column.
        if let Some(LineColumns::Picture(pic)) = &line.tab {
            if pic.height == 0 {
                continue;
            }
            let w = pic.width as f32;
            let x = side
                + match line.align {
                    LineAlign::Start => 0.0,
                    LineAlign::Center => (room - w) * 0.5,
                    LineAlign::End => room - w,
                };
            rows.push(Row {
                runs: Vec::new(),
                pitch: pic.height,
                rule_px: 0,
                strike: None,
                strike_em: 0.0,
                sep_xs: Vec::new(),
                picture: Some((pic.clone(), x.round() as i64)),
            });
            continue;
        }
        // A hidden field must not leave a blank band. Empty text is absence.
        if line.text.trim().is_empty() && !matches!(line.tab, Some(LineColumns::Pair(_))) {
            continue;
        }
        let em = px_dots(line.em.clamp(SIZE_MIN, SIZE_MAX));
        if is_rule_line(&line.text) {
            let rule_px = rule_thickness(em, line.weight);
            let gap = ((em * 0.35).round() as usize).clamp(4, 18);
            rows.push(Row {
                picture: None,
                runs: Vec::new(),
                pitch: rule_px + gap,
                rule_px,
                strike: None,
                strike_em: em,
                sep_xs: Vec::new(),
            });
            continue;
        }
        let pitch = line_pitch(em);
        let baseline = em * 0.92;
        let m = RasterMetrics {
            em,
            line: pitch,
            baseline,
            side,
            width_dots: width,
        };
        let page_clip = (0.0, width as f32);
        match &line.tab {
            Some(LineColumns::Owner(cols)) if line.text.contains('\t') => {
                let mut cells: Vec<&str> = line.text.split('\t').collect();
                // A lone column's line ends in a tab (it has no other cell
                // to mark it as a column line): empty trailing cells go.
                while cells.len() > cols.cols.len() && cells.last().is_some_and(|c| c.trim().is_empty()) {
                    cells.pop();
                }
                if cells.len() <= cols.cols.len() {
                    rows.extend(owner_column_rows(&faces, &cells, cols, room, side, &m, line));
                    continue;
                }
                // More cells than columns (a line the columns were not made
                // for): the flexible layout, so nothing is silently dropped.
            }
            Some(LineColumns::Pair(right)) => {
                rows.push(pair_row(&faces, line, right, room, side, width));
                continue;
            }
            _ => {}
        }
        let tab = match &line.tab {
            Some(LineColumns::Legacy(tab)) => *tab,
            _ => TabColumnLayout::LEGACY,
        };
        let strike = line
            .strike
            .then(|| (side, strike_name_end_x(&faces, &line.text, room, &m, side, tab)));
        let (wrapped, sep_xs) = wrap_aligned(&faces, &line.text, room, &m, line.align, tab);
        let sep_xs: Vec<f32> = sep_xs.into_iter().map(|x| side + x).collect();
        for (i, glyphs) in wrapped.into_iter().enumerate() {
            rows.push(Row {
                runs: vec![Run {
                    glyphs,
                    em,
                    weight: line.weight,
                    baseline,
                    clip: page_clip,
                }],
                pitch,
                rule_px: 0,
                // Strike every wrapped name row; qty lives only on row 0.
                strike,
                strike_em: em,
                // Column rules only on the first (header-aligned) wrap row.
                sep_xs: if i == 0 { sep_xs.clone() } else { Vec::new() },
                picture: None,
            });
        }
    }
    if rows.is_empty() {
        // Nothing to print. One dot, not a stack of blank line-heights.
        let row_bytes = width / 8;
        return (vec![0u8; row_bytes], 1);
    }
    let height: usize = rows.iter().map(|r| r.pitch).sum();
    let mut dots = vec![false; width * height];
    let mut y = 0usize;
    for row in &rows {
        if row.rule_px > 0 {
            paint_rule(&mut dots, width, y, side, row.rule_px);
            y += row.pitch;
            continue;
        }
        if let Some((pic, left)) = &row.picture {
            paint_picture(&mut dots, width, y, pic, *left, side);
            y += row.pitch;
            continue;
        }
        for run in &row.runs {
            let baseline = y as f32 + run.baseline;
            let m = RasterMetrics {
                em: run.em,
                line: row.pitch,
                baseline: run.baseline,
                side,
                width_dots: width,
            };
            let ink = match run.weight {
                RasterWeight::Light => 0.72,
                RasterWeight::Regular => INK,
                RasterWeight::Bold => 0.38,
            };
            for g in &run.glyphs {
                stamp_clipped(StampIn {
                    face: &faces[g.face],
                    g,
                    baseline,
                    m: &m,
                    dots: &mut dots,
                    ink,
                    x_shift: 0.0,
                    clip: run.clip,
                });
                if run.weight == RasterWeight::Bold {
                    stamp_clipped(StampIn {
                        face: &faces[g.face],
                        g,
                        baseline,
                        m: &m,
                        dots: &mut dots,
                        ink,
                        x_shift: 0.85,
                        clip: run.clip,
                    });
                }
            }
        }
        if let Some((x0, x1)) = row.strike {
            let first = row.runs.first().map(|r| r.baseline).unwrap_or(row.strike_em * 0.92);
            let mid_y = (y as f32 + first - row.strike_em * 0.28).round().max(0.0) as usize;
            paint_strike_line(&mut dots, width, mid_y, x0, x1, row.strike_em);
        }
        for &sx in &row.sep_xs {
            paint_col_sep(&mut dots, width, y, row.pitch, sx);
        }
        y += row.pitch;
    }
    let mut packed = vec![0u8; width / 8 * height];
    for (i, _) in dots.iter().enumerate().filter(|(_, on)| **on) {
        packed[i / 8] |= 0x80 >> (i % 8);
    }
    (packed, height)
}

/// Ink `pic`'s dots with its left edge at page-x `left`, inside the content
/// (`side` .. `width - side`): what lies past the content edge is cut.
fn paint_picture(dots: &mut [bool], width: usize, y: usize, pic: &SlipPicture, left: i64, side: f32) {
    if width == 0 {
        return;
    }
    let height = dots.len() / width;
    let x_min = side.ceil().max(0.0) as i64;
    let x_max = ((width as f32) - side).floor().max(0.0) as i64;
    for py in 0..pic.height {
        let yy = y + py;
        if yy >= height {
            break;
        }
        for px in 0..pic.width {
            let x = left + px as i64;
            if x < x_min || x >= x_max || !pic.ink(px, py) {
                continue;
            }
            dots[yy * width + x as usize] = true;
        }
    }
}

/// Row pitch for a size: the line's own, nothing hidden (no floor of 16).
fn line_pitch(em: f32) -> usize {
    ((em * 1.45).round() as usize).max(1)
}

/// One drawn row of a slip: glyph runs (each with its own size, weight,
/// baseline and clip), or a solid rule.
struct Row {
    runs: Vec<Run>,
    pitch: usize,
    /// 0 for text. A separator is one solid line, not a row of hyphen glyphs.
    rule_px: usize,
    /// Strike from page-x .0 to .1 (cancelled dish names).
    strike: Option<(f32, f32)>,
    strike_em: f32,
    /// Vertical rules between columns (page-x, including side margin).
    sep_xs: Vec<f32>,
    /// A picture box and its left edge in page-x (may start before the
    /// content or run past it; only the content is inked).
    picture: Option<(std::sync::Arc<SlipPicture>, i64)>,
}

struct Run {
    glyphs: Vec<Placed>,
    em: f32,
    weight: RasterWeight,
    /// Baseline from the row's top.
    baseline: f32,
    /// Page-x range the run may ink.
    clip: (f32, f32),
}

/// The owner's columns for one `\t` line: each cell in its column's border
/// box, wrapped inside the box less its start and end space, aligned there;
/// a column past the content edge is cut at it. The row block is as tall as
/// the tallest cell. RTL lays the columns from the right.
fn owner_column_rows(
    faces: &[Face],
    cells: &[&str],
    cols: &OwnerColumns,
    room: f32,
    side: f32,
    m: &RasterMetrics,
    line: &StyledLine,
) -> Vec<Row> {
    struct Cell {
        lines: Vec<(Vec<Placed>, f32)>,
        left: f32,
        content: f32,
        clip: (f32, f32),
        align: LineAlign,
    }
    let mut placed: Vec<Cell> = Vec::new();
    let mut sep_xs = Vec::new();
    let mut at = 0.0f32;
    for (i, text) in cells.iter().enumerate() {
        let col = cols.cols[i];
        let width = col.width.max(0.0);
        // Border box in content-x (0 = start of the room after the margin).
        let (box_l, box_r) = if cols.rtl {
            (room - at - width, room - at)
        } else {
            (at, at + width)
        };
        at += width;
        let (pad_l, pad_r) = if cols.rtl {
            (col.end.max(0.0), col.start.max(0.0))
        } else {
            (col.start.max(0.0), col.end.max(0.0))
        };
        let content = (width - pad_l - pad_r).max(1.0);
        let clip_l = box_l.max(0.0);
        let clip_r = box_r.min(room);
        if i + 1 < cells.len() && cols.sep {
            let border = if cols.rtl { box_l } else { box_r };
            if border > 0.0 && border < room {
                sep_xs.push(side + border);
            }
        }
        if clip_r <= clip_l {
            continue; // wholly past the content edge: cut
        }
        let align = match (cols.rtl, col.align) {
            (true, LineAlign::Start) => LineAlign::End,
            (true, LineAlign::End) => LineAlign::Start,
            (_, a) => a,
        };
        placed.push(Cell {
            lines: wrap_box(faces, text.trim(), content, m),
            left: box_l + pad_l,
            content,
            clip: (side + clip_l, side + clip_r),
            align,
        });
    }
    let tall = placed.iter().map(|c| c.lines.len()).max().unwrap_or(0).max(1);
    let mut rows = Vec::with_capacity(tall);
    for r in 0..tall {
        let mut runs = Vec::new();
        let mut strike = None;
        for (ci, cell) in placed.iter().enumerate() {
            let Some((glyphs, w)) = cell.lines.get(r) else {
                continue;
            };
            let dx = cell.left
                + match cell.align {
                    LineAlign::Start => 0.0,
                    LineAlign::Center => ((cell.content - w) * 0.5).max(0.0),
                    LineAlign::End => (cell.content - w).max(0.0),
                };
            let glyphs: Vec<Placed> = glyphs
                .iter()
                .map(|g| Placed { x: g.x + dx, ..g.clone() })
                .collect();
            // Strike the dish name (the first cell); the qty stays clear.
            if line.strike && ci == 0 && !glyphs.is_empty() {
                let x0 = (side + dx).max(cell.clip.0);
                let x1 = (side + dx + w).min(cell.clip.1);
                if x1 > x0 {
                    strike = Some((x0, x1));
                }
            }
            runs.push(Run {
                glyphs,
                em: m.em,
                weight: line.weight,
                baseline: m.baseline,
                clip: cell.clip,
            });
        }
        rows.push(Row {
            runs,
            pitch: m.line,
            rule_px: 0,
            strike,
            strike_em: m.em,
            sep_xs: sep_xs.clone(),
            picture: None,
        });
    }
    rows
}

/// A pair line: the content split in two halves, the line's text in the
/// first, `right` in the second — each at its own size, weight and
/// alignment, wrapped inside its half. One block as tall as the taller half.
fn pair_row(
    faces: &[Face],
    line: &StyledLine,
    right: &PairHalf,
    room: f32,
    side: f32,
    width: usize,
) -> Row {
    let half = room * 0.5;
    let mut runs = Vec::new();
    let mut height = 0usize;
    for (text, em, weight, align, left) in [
        (line.text.as_str(), line.em, line.weight, line.align, 0.0f32),
        (right.text.as_str(), right.em, right.weight, right.align, half),
    ] {
        let em = px_dots(em.clamp(SIZE_MIN, SIZE_MAX));
        let pitch = line_pitch(em);
        let m = RasterMetrics {
            em,
            line: pitch,
            baseline: em * 0.92,
            side,
            width_dots: width,
        };
        let lines = if text.trim().is_empty() {
            Vec::new()
        } else {
            wrap_box(faces, text.trim(), half.max(1.0), &m)
        };
        height = height.max(lines.len() * pitch);
        let clip = (side + left, side + left + half);
        for (j, (glyphs, w)) in lines.into_iter().enumerate() {
            let dx = left
                + match align {
                    LineAlign::Start => 0.0,
                    LineAlign::Center => ((half - w) * 0.5).max(0.0),
                    LineAlign::End => (half - w).max(0.0),
                };
            runs.push(Run {
                glyphs: glyphs.into_iter().map(|g| Placed { x: g.x + dx, ..g }).collect(),
                em,
                weight,
                baseline: (j * pitch) as f32 + em * 0.92,
                clip,
            });
        }
    }
    Row {
        runs,
        pitch: height.max(1),
        rule_px: 0,
        strike: None,
        strike_em: px_dots(line.em.clamp(SIZE_MIN, SIZE_MAX)),
        sep_xs: Vec::new(),
        picture: None,
    }
}

/// `text` in lines no wider than `room`: broken at spaces; a word wider than
/// `room` on its own is broken inside, between letters (never inside a
/// letter with its vowel signs). Each line with its width.
fn wrap_box(faces: &[Face], text: &str, room: f32, m: &RasterMetrics) -> Vec<(Vec<Placed>, f32)> {
    let mut out: Vec<(Vec<Placed>, f32)> = Vec::new();
    let mut current = String::new();
    let push = |out: &mut Vec<(Vec<Placed>, f32)>, s: &str| {
        let (g, w) = layout(faces, s, m);
        out.push((g, w));
    };
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        if layout(faces, &candidate, m).1 <= room {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            push(&mut out, &current);
            current.clear();
        }
        if layout(faces, word, m).1 <= room {
            current = word.to_string();
            continue;
        }
        // One word wider than the room: break it between letters.
        let mut piece = String::new();
        for cluster in letter_clusters(word) {
            let next = format!("{piece}{cluster}");
            if !piece.is_empty() && layout(faces, &next, m).1 > room {
                push(&mut out, &piece);
                piece = cluster.to_string();
            } else {
                piece = next;
            }
        }
        current = piece;
    }
    if !current.is_empty() {
        push(&mut out, &current);
    }
    out
}

/// `word` cut where a break cannot split a letter from its vowel signs,
/// nukta, virama or joiner (Indic, Thai, combining marks).
fn letter_clusters(word: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut prev: Option<char> = None;
    for (i, c) in word.char_indices() {
        if i > 0 && !joins_previous(c) && !prev.is_some_and(holds_next) {
            out.push(&word[start..i]);
            start = i;
        }
        prev = Some(c);
    }
    out.push(&word[start..]);
    out
}

/// A character drawn with the letter before it.
fn joins_previous(c: char) -> bool {
    let u = c as u32;
    if matches!(u, 0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05C7 | 0x0610..=0x061A
        | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED | 0x200C | 0x200D | 0xFE00..=0xFE0F
        | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E)
    {
        return true;
    }
    // Indic blocks (Devanagari … Malayalam) share one layout per 0x80.
    if (0x0900..=0x0D7F).contains(&u) {
        let o = u & 0x7F;
        return matches!(o, 0x00..=0x03 | 0x3A..=0x3C | 0x3E..=0x4F | 0x51..=0x57 | 0x62..=0x63);
    }
    false
}

/// A virama: the next consonant joins it into one conjunct.
fn holds_next(c: char) -> bool {
    let u = c as u32;
    (0x0900..=0x0D7F).contains(&u) && (u & 0x7F) == 0x4D
}

/// Letters of `text` no bundled font has (they print as "?").
pub fn missing_letters(text: &str) -> Vec<char> {
    let faces = faces();
    text.chars().filter(|&c| !drawable(&faces, c)).collect()
}

/// Scale factor when turning the 1-bit slip into a PNG for Standard
/// (office / PrintManager) printers — same Noto glyphs as thermal raster.
const DOCUMENT_PNG_SCALE: u32 = 3;

/// PNG of `text` drawn with Standard metrics and bundled Noto fonts.
/// Used for **every** Standard document job (Linux / Windows / Android) so
/// Gujarati/Hindi names never depend on the printer driver's fonts.
pub fn png_document(text: &str) -> Result<Vec<u8>, String> {
    png_metrics(text, &RasterMetrics::standard())
}

/// PNG of `text` with explicit metrics (custom formats).
pub fn png_metrics(text: &str, m: &RasterMetrics) -> Result<Vec<u8>, String> {
    let (rows, height) = draw_metrics(text, m);
    png_from_dots(&rows, height, m.page_dots())
}

/// PNG where each line keeps its own size, weight, and alignment.
/// Alignment is a shift across `m.width_dots` (the selected content width).
pub fn png_lines(lines: &[StyledLine], m: &RasterMetrics) -> Result<Vec<u8>, String> {
    let (rows, height) = draw_lines(lines, m);
    png_from_dots(&rows, height, m.page_dots())
}

/// Body-type height in the PNG, in pixels. The on-screen preview uses this
/// so a uniform scale can stay readable.
pub fn drawn_type_px(em: f32, width_dots: usize) -> f64 {
    let drawn = px_dots(em.clamp(SIZE_MIN, SIZE_MAX));
    drawn as f64 * png_pixel_scale(width_dots.max(1)) as f64
}

fn png_pixel_scale(page: usize) -> u32 {
    let mut scale = DOCUMENT_PNG_SCALE;
    // A 210 mm raster at 3× is wider than a 4096 texture, so the preview
    // keeps a slice and the rest of the page never appears.
    while scale > 1 && page.saturating_mul(scale as usize) > 4096 {
        scale -= 1;
    }
    scale.max(1)
}

/// The same pixels as [`png_lines`], one grey byte each (0 ink, 255 paper),
/// for the on-screen preview. A PNG encode then decode of a 3× page cost the
/// UI thread ~1 s per Bill & KOT open in dev builds (2026-11-13).
pub fn gray_lines(lines: &[StyledLine], m: &RasterMetrics) -> (Vec<u8>, u32, u32) {
    let (rows, height) = draw_lines(lines, m);
    gray_from_dots(&rows, height, m.page_dots())
}

/// White paper around a bill sent as a PDF, mm on each side.
const BILL_PDF_MARGIN_MM: f64 = 4.0;

/// A bill as a one-page PDF, for WhatsApp: `text` (the receipt file's words,
/// no printer marks) drawn like a Standard slip with the bundled Noto fonts,
/// so the currency sign and every script show on any phone. The page is the
/// slip's own size with a narrow white margin.
pub fn bill_pdf(text: &str) -> Vec<u8> {
    let m = RasterMetrics::standard();
    let page = m.page_dots();
    let (rows, height) = draw_metrics(text, &m);
    let (px, w, h) = gray_from_dots(&rows, height, page);
    let px_per_mm = f64::from(w) / (page as f64 / f64::from(DOTS_PER_MM));
    let margin = (BILL_PDF_MARGIN_MM * px_per_mm).round() as u32;
    let mut sheet = image::GrayImage::from_pixel(w + 2 * margin, h + 2 * margin, image::Luma([255]));
    if let Some(slip) = image::GrayImage::from_raw(w, h, px) {
        image::imageops::replace(&mut sheet, &slip, i64::from(margin), i64::from(margin));
    }
    let area = (
        f64::from(sheet.width()) / px_per_mm,
        f64::from(sheet.height()) / px_per_mm,
    );
    crate::slip_pdf::slip_pdf(area, &[sheet], px_per_mm)
}

fn gray_from_dots(rows: &[u8], height: usize, page: usize) -> (Vec<u8>, u32, u32) {
    let scale = png_pixel_scale(page);
    let w = (page as u32).saturating_mul(scale);
    let h = (height as u32).saturating_mul(scale).max(scale);
    let (wu, s) = (w as usize, scale as usize);
    let row_bytes = page / 8;
    let mut px = vec![255u8; wu * h as usize];
    for y in 0..height {
        let top = y * s * wu;
        for x in 0..page {
            if rows[y * row_bytes + x / 8] & (0x80 >> (x % 8)) != 0 {
                px[top + x * s..top + x * s + s].fill(0);
            }
        }
        // The other rows of this dot row are copies of the first.
        for dy in 1..s {
            px.copy_within(top..top + wu, top + dy * wu);
        }
    }
    (px, w, h)
}

fn png_from_dots(rows: &[u8], height: usize, page: usize) -> Result<Vec<u8>, String> {
    let scale = png_pixel_scale(page);
    let w = (page as u32).saturating_mul(scale);
    let h = (height as u32).saturating_mul(scale).max(scale);
    let row_bytes = page / 8;
    let mut rgba = vec![255u8; (w as usize) * (h as usize) * 4];
    for y in 0..height {
        for x in 0..page {
            let on = rows[y * row_bytes + x / 8] & (0x80 >> (x % 8)) != 0;
            if !on {
                continue;
            }
            for dy in 0..scale {
                for dx in 0..scale {
                    let i = (((y as u32 * scale + dy) * w + x as u32 * scale + dx) * 4) as usize;
                    rgba[i] = 0;
                    rgba[i + 1] = 0;
                    rgba[i + 2] = 0;
                    // alpha stays 255
                }
            }
        }
    }
    let img = image::RgbaImage::from_raw(w, h, rgba)
        .ok_or_else(|| "could not build bill image".to_string())?;
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| format!("PNG encode failed: {e}"))?;
    Ok(buf.into_inner())
}

/// One glyph placed on a line: which font, which glyph, where (dots from
/// the left margin; `dy` up from the baseline).
#[derive(Clone)]
struct Placed {
    face: usize,
    glyph: u16,
    x: f32,
    dy: f32,
}

fn is_rule_line(line: &str) -> bool {
    let t = line.trim();
    t.chars().count() >= 4 && t.chars().all(|c| c == '-' || c == '_' || c == '─')
}

/// Repeat one dash until it meets the right content edge.
fn rule_across(faces: &[Face], room: f32, m: &RasterMetrics) -> Vec<Placed> {
    let (one, w) = layout(faces, "-", m);
    if w < 1.0 || one.is_empty() || room < 1.0 {
        return one;
    }
    let mut row = Vec::new();
    let mut x = 0.0;
    while x + w <= room + 0.5 {
        for g in &one {
            row.push(Placed {
                face: g.face,
                glyph: g.glyph,
                x: x + g.x,
                dy: g.dy,
            });
        }
        x += w;
        if row.len() > 4000 {
            break;
        }
    }
    row
}

fn drawable(faces: &[Face], c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{200c}' | '\u{200d}') || faces.iter().any(|f| f.glyph_index(c).is_some())
}

/// `line` laid out, broken at spaces into as many lines as `room` needs.
/// `\t` marks columns: the first cell is the flex name on the left; every
/// following cell packs from the right (Item | Qty | Price | Amount). One
/// tab is the kitchen Item/Qty case. Proportional fonts cannot pad with
/// spaces — columns are placed in dots.
fn wrap(faces: &[Face], line: &str, room: f32, m: &RasterMetrics) -> (Vec<Vec<Placed>>, Vec<f32>) {
    wrap_aligned(
        faces,
        line,
        room,
        m,
        LineAlign::Start,
        TabColumnLayout::LEGACY,
    )
}

fn wrap_aligned(
    faces: &[Face],
    line: &str,
    room: f32,
    m: &RasterMetrics,
    align: LineAlign,
    tab: TabColumnLayout,
) -> (Vec<Vec<Placed>>, Vec<f32>) {
    let parts: Vec<&str> = line.split('\t').collect();
    if parts.len() >= 2 {
        return wrap_tab_columns(faces, &parts, room, m, align, tab);
    }
    // A run of dashes is the header rule. Tile it to the content edge so a
    // wider page grows the line instead of leaving a short underscore.
    if is_rule_line(line) {
        return (vec![rule_across(faces, room, m)], Vec::new());
    }
    let (mut placed, width) = layout(faces, line, m);
    if width <= room {
        shift_glyphs(&mut placed, width, room, align);
        return (vec![placed], Vec::new());
    }
    let mut out = Vec::new();
    let mut current = String::new();
    for word in line.split(' ') {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        if !current.is_empty() && layout(faces, &candidate, m).1 > room {
            let (mut row, w) = layout(faces, &current, m);
            shift_glyphs(&mut row, w, room, align);
            out.push(row);
            current = word.to_string();
        } else {
            current = candidate;
        }
    }
    let (mut row, w) = layout(faces, &current, m);
    shift_glyphs(&mut row, w, room, align);
    out.push(row);
    (out, Vec::new())
}

fn shift_glyphs(glyphs: &mut [Placed], width: f32, room: f32, align: LineAlign) {
    let gap = (room - width).max(0.0);
    let dx = match align {
        LineAlign::Start => 0.0,
        LineAlign::Center => gap * 0.5,
        LineAlign::End => gap,
    };
    if dx > 0.25 {
        for g in glyphs {
            g.x += dx;
        }
    }
}

/// Content-x where a name strike should end: before the qty column when `\t`
/// is present, otherwise the drawn name width.
fn strike_name_end_x(
    faces: &[Face],
    line: &str,
    room: f32,
    m: &RasterMetrics,
    side: f32,
    tab: TabColumnLayout,
) -> f32 {
    if line.contains('\t') {
        let parts: Vec<&str> = line.split('\t').collect();
        let left = parts[0].trim_end();
        let gap = tab.gap_dots(m.em);
        let rights_w: f32 = parts[1..]
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let content = layout(faces, p.trim(), m).1;
                tab.slot_width(i, content, m.em)
            })
            .sum::<f32>()
            + gap * parts[1..].len() as f32;
        let name_room = (room - rights_w).max(m.em * 2.0);
        let name_w = layout(faces, left, m).1.min(name_room);
        return side + name_w;
    }
    let name_w = layout(faces, line, m).1.min(room);
    side + name_w
}

/// Horizontal strike through dish names (qty stays clear).
fn paint_strike_line(
    dots: &mut [bool],
    width: usize,
    y: usize,
    side: f32,
    end_x: f32,
    em: f32,
) {
    let thickness = ((em * 0.08).round() as usize).clamp(1, 3);
    let x0 = side.round().max(0.0) as usize;
    let x1 = end_x.round().clamp(0.0, width as f32) as usize;
    if x1 <= x0 || y >= dots.len() / width.max(1) {
        return;
    }
    for dy in 0..thickness {
        let row = y + dy;
        if row >= dots.len() / width.max(1) {
            break;
        }
        let base = row * width;
        for x in x0..x1.min(width) {
            dots[base + x] = true;
        }
    }
}

/// Thin vertical rule between item columns (one or two dots wide).
fn paint_col_sep(dots: &mut [bool], width: usize, y0: usize, pitch: usize, x: f32) {
    let xi = x.round().clamp(0.0, (width.saturating_sub(1)) as f32) as usize;
    let y1 = (y0 + pitch.saturating_sub(2)).min(dots.len() / width.max(1));
    let y_start = y0.saturating_add(1);
    for y in y_start..y1 {
        let base = y * width;
        if xi < width {
            dots[base + xi] = true;
        }
        if xi + 1 < width {
            dots[base + xi + 1] = true;
        }
    }
}

/// First cell flexes on the left; later cells pack from the right edge in
/// reserved slots ([`TabColumnLayout`]). Long names wrap under the name
/// column only — numeric columns stay on the first line with the header.
/// Returns rows plus content-x positions for optional vertical separators.
fn wrap_tab_columns(
    faces: &[Face],
    parts: &[&str],
    room: f32,
    m: &RasterMetrics,
    align: LineAlign,
    tab: TabColumnLayout,
) -> (Vec<Vec<Placed>>, Vec<f32>) {
    let left = parts[0].trim_end();
    let rights: Vec<&str> = parts[1..].iter().map(|p| p.trim()).collect();
    let gap = tab.gap_dots(m.em);
    let right_layouts: Vec<(Vec<Placed>, f32, f32)> = rights
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (glyphs, content_w) = layout(faces, r, m);
            let slot = tab.slot_width(i, content_w, m.em);
            (glyphs, content_w, slot)
        })
        .collect();
    let rights_w: f32 = right_layouts.iter().map(|(_, _, slot)| *slot).sum::<f32>()
        + gap * right_layouts.len() as f32;
    let name_room = (room - rights_w).max(m.em * 2.0);
    let mut name_rows = if left.is_empty() {
        vec![Vec::new()]
    } else {
        wrap(faces, left, name_room, m).0
    };
    if name_rows.len() == 1 && !left.is_empty() {
        let name_w = layout(faces, left, m).1;
        shift_glyphs(&mut name_rows[0], name_w, name_room, align);
    }
    let mut sep_xs = Vec::new();
    let place_rights = |row: &mut Vec<Placed>, seps: &mut Vec<f32>| {
        let mut cursor = room;
        for (glyphs, content_w, slot) in right_layouts.iter().rev() {
            cursor = (cursor - *slot).max(0.0);
            let mut cell = glyphs.clone();
            shift_glyphs(&mut cell, *content_w, *slot, tab.cell_align);
            for g in cell {
                row.push(Placed {
                    face: g.face,
                    glyph: g.glyph,
                    x: cursor + g.x,
                    dy: g.dy,
                });
            }
            let gap_start = (cursor - gap).max(0.0);
            if tab.sep && gap > 2.0 {
                seps.push(gap_start + gap * 0.5);
            }
            cursor = gap_start;
        }
    };
    let mut out = Vec::with_capacity(name_rows.len().max(1));
    for (i, mut row) in name_rows.into_iter().enumerate() {
        if i == 0 {
            place_rights(&mut row, &mut sep_xs);
        }
        out.push(row);
    }
    if out.is_empty() {
        let mut row = Vec::new();
        place_rights(&mut row, &mut sep_xs);
        out.push(row);
    }
    (out, sep_xs)
}

/// One line shaped left to right as it will be seen: bidi runs in visual
/// order, each split by font and shaped; returns the glyphs and the width.
fn layout(faces: &[Face], line: &str, m: &RasterMetrics) -> (Vec<Placed>, f32) {
    // Tabs are handled in `wrap` / `wrap_item_qty` — never as a space here.
    let line: String = line
        .chars()
        .map(|c| match c {
            '\t' => ' ', // defensive; column lines should not reach layout
            c if drawable(faces, c) => c,
            _ => '?',
        })
        .collect();
    let bidi = BidiInfo::new(&line, None);
    let runs: Vec<(std::ops::Range<usize>, bool)> = match bidi.paragraphs.first() {
        Some(para) if bidi.has_rtl() => {
            let (levels, runs) = bidi.visual_runs(para, para.range.clone());
            runs.into_iter()
                .map(|r| {
                    let rtl = levels[r.start].is_rtl();
                    (r, rtl)
                })
                .collect()
        }
        _ => vec![(0..line.len(), false)],
    };
    let mut placed = Vec::new();
    let mut pen = 0.0f32;
    let han = han_face_for(faces, &line);
    for (range, rtl) in runs {
        let mut pieces = font_runs(faces, &line[range], han);
        if rtl {
            pieces.reverse();
        }
        for (face, piece) in pieces {
            let mut buf = UnicodeBuffer::new();
            buf.push_str(piece);
            buf.set_direction(if rtl {
                Direction::RightToLeft
            } else {
                Direction::LeftToRight
            });
            buf.guess_segment_properties();
            let shaped = rustybuzz::shape(&faces[face], &[], buf);
            let scale = m.em / faces[face].units_per_em() as f32;
            for (info, pos) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
                placed.push(Placed {
                    face,
                    glyph: info.glyph_id as u16,
                    x: pen + pos.x_offset as f32 * scale,
                    dy: pos.y_offset as f32 * scale,
                });
                pen += pos.x_advance as f32 * scale;
            }
        }
    }
    (placed, pen)
}

/// The four CJK faces are the last four of `FONTS`: Simplified, Traditional,
/// Japanese, Korean (AppCJK-*.otf). A Han character the languages share is
/// one code point drawn with a different shape in each, so the face that
/// draws a line's Han characters follows the line: kana → Japanese, Hangul →
/// Korean, a character only Traditional has → Traditional, else Simplified
/// (the first face with the glyph, as before). `None` when the line has no
/// Han character or the chain carries no CJK faces.
fn han_face_for(faces: &[Face], line: &str) -> Option<usize> {
    let n = faces.len();
    if n < 4 || !line.chars().any(is_han) {
        return None;
    }
    let (tc, jp, kr) = (n - 3, n - 2, n - 1);
    if line.chars().any(|c| matches!(c, '\u{3040}'..='\u{30FF}')) {
        return Some(jp);
    }
    if line.chars().any(|c| matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7AF}')) {
        return Some(kr);
    }
    let sc = n - 4;
    if line.chars().any(|c| is_han(c) && faces[sc].glyph_index(c).is_none() && faces[tc].glyph_index(c).is_some()) {
        return Some(tc);
    }
    None
}

fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}')
}

/// `text` cut into pieces each drawn by one font (logical order). Spaces
/// and joiners stay with the piece they are in. `han`: the face the line's
/// Han characters take when it has them ([`han_face_for`]).
fn font_runs<'s>(faces: &[Face], text: &'s str, han: Option<usize>) -> Vec<(usize, &'s str)> {
    let mut runs = Vec::new();
    let mut start = 0;
    let mut current: Option<usize> = None;
    for (i, c) in text.char_indices() {
        let neutral = c.is_whitespace() || matches!(c, '\u{200c}' | '\u{200d}');
        let face = han
            .filter(|&h| is_han(c) && faces[h].glyph_index(c).is_some())
            .or_else(|| current.filter(|&f| neutral || faces[f].glyph_index(c).is_some()))
            .or_else(|| faces.iter().position(|f| f.glyph_index(c).is_some()))
            .unwrap_or(0);
        match current {
            Some(f) if f != face => {
                runs.push((f, &text[start..i]));
                start = i;
                current = Some(face);
            }
            Some(_) => {}
            None => current = Some(face),
        }
    }
    if let Some(f) = current {
        runs.push((f, &text[start..]));
    }
    runs
}

enum Seg {
    Line(Point, Point),
    Quad(Point, Point, Point),
    Cubic(Point, Point, Point, Point),
}

/// A glyph's outline in dots on the page.
struct Outline {
    scale: f32,
    x: f32,
    y: f32,
    start: Point,
    last: Point,
    segs: Vec<Seg>,
}

impl Outline {
    fn at(&self, x: f32, y: f32) -> Point {
        point(self.x + x * self.scale, self.y - y * self.scale)
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = self.at(x, y);
        self.last = self.start;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.at(x, y);
        self.segs.push(Seg::Line(self.last, p));
        self.last = p;
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (c, p) = (self.at(x1, y1), self.at(x, y));
        self.segs.push(Seg::Quad(self.last, c, p));
        self.last = p;
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (c1, c2, p) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.segs.push(Seg::Cubic(self.last, c1, c2, p));
        self.last = p;
    }
    fn close(&mut self) {
        if self.last != self.start {
            self.segs.push(Seg::Line(self.last, self.start));
        }
        self.last = self.start;
    }
}

/// Ink one glyph onto `dots` (`PAPER_DOTS` wide), clipped to the page.
fn stamp(
    face: &Face,
    g: &Placed,
    baseline: f32,
    m: &RasterMetrics,
    dots: &mut [bool],
    ink: f32,
    x_shift: f32,
) {
    stamp_clipped(StampIn {
        face,
        g,
        baseline,
        m,
        dots,
        ink,
        x_shift,
        clip: (f32::MIN, f32::MAX),
    });
}

/// Inputs for [`stamp_clipped`] — face, glyph, page metrics and clip box.
struct StampIn<'a, 'face> {
    face: &'a Face<'face>,
    g: &'a Placed,
    baseline: f32,
    m: &'a RasterMetrics,
    dots: &'a mut [bool],
    ink: f32,
    x_shift: f32,
    clip: (f32, f32),
}

/// [`stamp`], keeping only dots whose page-x is inside `clip` — a column's
/// border box, cut at the content edge.
fn stamp_clipped(job: StampIn<'_, '_>) {
    let StampIn {
        face,
        g,
        baseline,
        m,
        dots,
        ink,
        x_shift,
        clip,
    } = job;
    let mut outline = Outline {
        scale: m.em / face.units_per_em() as f32,
        x: m.side + g.x + x_shift,
        y: baseline - g.dy,
        start: point(0.0, 0.0),
        last: point(0.0, 0.0),
        segs: Vec::new(),
    };
    if face.outline_glyph(GlyphId(g.glyph), &mut outline).is_none() || outline.segs.is_empty() {
        return; // a space, or a glyph with no outline
    }
    let points = outline.segs.iter().flat_map(|s| match s {
        Seg::Line(a, b) => vec![*a, *b],
        Seg::Quad(a, b, c) => vec![*a, *b, *c],
        Seg::Cubic(a, b, c, d) => vec![*a, *b, *c, *d],
    });
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in points {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    let (left, top) = (x0.floor(), y0.floor());
    let (w, h) = ((x1.ceil() - left) as usize + 1, (y1.ceil() - top) as usize + 1);
    let shift = |p: &Point| point(p.x - left, p.y - top);
    let mut raster = Rasterizer::new(w, h);
    for s in &outline.segs {
        match s {
            Seg::Line(a, b) => raster.draw_line(shift(a), shift(b)),
            Seg::Quad(a, b, c) => raster.draw_quad(shift(a), shift(b), shift(c)),
            Seg::Cubic(a, b, c, d) => raster.draw_cubic(shift(a), shift(b), shift(c), shift(d)),
        }
    }
    let width = m.page_dots();
    let height = dots.len() / width;
    raster.for_each_pixel_2d(|x, y, coverage| {
        let (px, py) = (left as i64 + x as i64, top as i64 + y as i64);
        let inside = (px as f32) >= clip.0.floor() && (px as f32) < clip.1.ceil();
        if coverage >= ink && inside && (0..width as i64).contains(&px) && (0..height as i64).contains(&py) {
            dots[py as usize * width + px as usize] = true;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bill on WhatsApp is a real one-page PDF with the slip as its
    /// picture, a rupee sign and Gujarati included (they used to be dropped
    /// by a Helvetica-only text PDF).
    #[test]
    fn bill_pdf_is_one_page_with_the_slip_drawn() {
        let pdf = bill_pdf("Rani Stores\nચા 2 x ₹20.00\nTotal ₹40.00");
        let text = String::from_utf8_lossy(&pdf);
        assert!(pdf.starts_with(b"%PDF-"), "not a PDF");
        assert!(text.trim_end().ends_with("%%EOF"));
        assert_eq!(text.matches("/Type /Page ").count(), 1, "one page");
        assert!(text.contains("/Image"));
        // A longer bill is a longer page, never a second one.
        let long = String::from_utf8_lossy(&bill_pdf(&"line\n".repeat(80))).into_owned();
        assert_eq!(long.matches("/Type /Page ").count(), 1);
        let height = |t: &str| -> f64 {
            let at = t.find("/MediaBox [0 0 ").unwrap() + 15;
            t[at..].split_whitespace().nth(1).unwrap().trim_end_matches(']').parse().unwrap()
        };
        assert!(height(&long) > 2.0 * height(&text));
    }

    fn ink(rows: &[u8]) -> u32 {
        rows.iter().map(|b| b.count_ones()).sum()
    }

    #[test]
    fn every_language_the_app_speaks_can_be_printed() {
        // A dish name or label in each script the shipped languages use —
        // Chinese, Japanese and Korean too (AppCJK-*.otf, 2026-11-28).
        for sample in [
            "Paneer Tikka x 2 — ₹480",
            "दाल मखनी",
            "ખીચડી કઢી",
            "মাছের ঝোল",
            "சாம்பார் சாதம்",
            "పులిహోర",
            "ಬಿಸಿ ಬೇಳೆ ಬಾತ್",
            "അവിയൽ",
            "ਸਰ੍ਹੋਂ ਦਾ ਸਾਗ",
            "ଦାଲମା",
            "چکن بریانی",
            "شاورما دجاج",
            "ข้าวผัด",
            "Борщ",
            "Phở bò",
            "Çay · Ağustos",
            "宫保鸡丁 炒饭",
            "宮保雞丁 炒飯",
            "かつ丼 ラーメン",
            "김치찌개 비빔밥",
            "שווארמה",
            "ጥብስ",
        ] {
            assert!(missing_letters(sample).is_empty(), "{sample}: {:?}", missing_letters(sample));
            let (rows, height) = draw(sample);
            // Kitchen type is px: whole lines of `line` px each (it may wrap).
            let line = ((metrics(SlipStyle::Kot).line as f32) * PX_DOTS).round() as usize;
            assert_eq!(height % line, 0, "{sample}: whole lines");
            assert!(ink(&rows) > 150, "{sample} left ink on the paper");
        }
        // What no font here holds is still reported, not drawn as a guess.
        assert_eq!(missing_letters("炒\u{13000}饭"), vec!['\u{13000}']);
    }

    #[test]
    fn a_dash_rule_reaches_the_content_edge() {
        let line = [StyledLine {
            text: "--------".into(),
            em: 20.0,
            weight: RasterWeight::Regular,
            align: LineAlign::Start,
            strike: false,
            tab: None,
        }];
        let metrics = |dots: usize| RasterMetrics {
            em: 20.0,
            line: 32,
            baseline: 18.0,
            side: 4.0,
            width_dots: dots,
        };
        let rightmost = |rows: &[u8], width: usize| -> usize {
            let row_bytes = width / 8;
            let mut best = 0usize;
            for (i, b) in rows.iter().enumerate() {
                if *b == 0 {
                    continue;
                }
                let x0 = (i % row_bytes) * 8;
                for bit in 0..8 {
                    if b & (0x80 >> bit) != 0 {
                        best = best.max(x0 + bit);
                    }
                }
            }
            best
        };
        let (narrow, _) = draw_lines(&line, &metrics(384));
        let (wide, _) = draw_lines(&line, &metrics(576));
        let n = rightmost(&narrow, 384);
        let w = rightmost(&wide, 576);
        assert!(n > 300, "58 mm rule stops at dot {n}");
        assert!(w > 500, "80 mm rule stops at dot {w}");
        assert!(w > n + 100, "wider paper must lengthen the rule ({n} vs {w})");
    }

    #[test]
    fn a_long_line_wraps_inside_the_paper() {
        let line = "2 x ખીચડી કઢી with extra ghee and papad on the side, no onion";
        let (rows, height) = draw(line);
        let line_h = metrics(SlipStyle::Kot).line;
        assert!(height >= 2 * line_h, "wrapped onto more lines");
        // Nothing drawn in the last dot column: the text stayed inside.
        let row_bytes = PAPER_DOTS / 8;
        assert!((0..height).all(|y| rows[y * row_bytes + row_bytes - 1] & 1 == 0));
    }

    #[test]
    fn right_to_left_text_starts_at_the_left_margin_like_any_line() {
        // "Shawarma 2" in Arabic: read right to left, so the digit — last
        // in reading order — is drawn first, at the left margin.
        let faces = faces();
        let m = metrics(SlipStyle::Kot);
        let (placed, width) = layout(&faces, "شاورما 2", &m);
        assert!(width > 0.0);
        let arabic = faces.iter().position(|f| f.glyph_index('ش').is_some()).unwrap();
        assert_eq!(placed.first().map(|g| g.face), Some(0), "the digit, in the Latin font, comes first");
        assert!(placed.first().is_some_and(|g| g.x < 1.0));
        assert_eq!(placed.last().map(|g| g.face), Some(arabic));
    }

    #[test]
    fn every_script_a_bill_can_be_in_prints_real_glyphs_not_empty_boxes() {
        let faces = faces();
        let m = metrics(SlipStyle::Standard);
        for (script, line) in [
            ("Hebrew", "סך הכל 2 × שווארמה"),
            ("Sinhala", "මුළු එකතුව"),
            ("Burmese", "စုစုပေါင်း"),
            ("Khmer", "សរុប"),
            ("Lao", "ລວມທັງໝົດ"),
            ("Tibetan", "བསྡོམས་པ།"),
            ("Amharic", "ጠቅላላ"),
            ("Dhivehi", "ޖުމްލަ"),
            ("Georgian", "ჯამი"),
            ("Armenian", "Ընդամենը"),
            ("Meetei", "ꯀꯨꯝꯄꯥꯛ"),
            ("Santali", "ᱡᱷᱚᱛᱚ"),
            ("Chinese", "合计 宫保鸡丁"),
            ("Traditional", "合計 宮保雞丁"),
            ("Japanese", "合計 かつ丼 ラーメン"),
            ("Korean", "합계 김치찌개"),
        ] {
            let (placed, width) = layout(&faces, line, &m);
            assert!(width > 0.0, "{script}: nothing laid out");
            assert!(!placed.is_empty(), "{script}: no glyphs");
            assert!(
                placed.iter().all(|g| g.glyph != 0),
                "{script}: {line:?} has an empty-box glyph (.notdef)"
            );
        }
    }

    /// A Han character shared by Chinese, Japanese and Korean is one code
    /// point with a different shape in each: a line takes the CJK face of its
    /// own language (kana → Japanese, Hangul → Korean, a Traditional-only
    /// character → Traditional), not always the first face that has it.
    #[test]
    fn a_han_character_is_drawn_in_the_face_of_its_lines_language() {
        let faces = faces();
        let n = faces.len();
        let (sc, tc, jp, kr) = (n - 4, n - 3, n - 2, n - 1);
        assert_eq!(han_face_for(&faces, "Tea 2"), None);
        assert_eq!(han_face_for(&faces, "宫保鸡丁"), None, "Simplified: the first face, as before");
        assert_eq!(han_face_for(&faces, "宮保雞丁"), Some(tc));
        assert_eq!(han_face_for(&faces, "直 かつ丼"), Some(jp));
        assert_eq!(han_face_for(&faces, "김치 直"), Some(kr));
        let m = metrics(SlipStyle::Standard);
        let used = |line: &str| -> std::collections::BTreeSet<usize> {
            layout(&faces, line, &m).0.iter().map(|g| g.face).collect()
        };
        assert!(used("直 かつ丼").contains(&jp) && !used("直 かつ丼").contains(&sc), "{:?}", used("直 かつ丼"));
        assert!(used("直 炒饭").contains(&sc), "{:?}", used("直 炒饭"));
        assert!(used("宮保雞丁 直").contains(&tc));
    }

    /// Opt-in: draw a sample ticket to look at (`KUMKAJ_RASTER_OUT=x.pbm`).
    #[test]
    #[ignore]
    fn draw_a_sample_ticket_to_look_at() {
        let Some(out) = std::env::var_os("KUMKAJ_RASTER_OUT") else { return };
        let ticket = "KOT — KITCHEN ORDER\nKOT No: 12\nTable: D3 · By: Ramesh\n--------------------------------\n2 x ખીચડી કઢી\n1 x दाल मखनी (कम तीखा)\n3 x சாம்பார் சாதம்\n1 x চিকেন বিরিয়ানি\n2 x چکن بریانی\n1 x שווארמה עוף\n2 x 宫保鸡丁 炒饭\n1 x 宮保雞丁\n3 x かつ丼 ラーメン\n1 x 김치찌개 비빔밥\n1 x ගෝවා සම්බෝල\n1 x ပုတ်ပြုတ်\n1 x Paneer Tikka — ₹240\n--------------------------------";
        let (rows, height) = draw(ticket);
        let mut pbm = format!("P4\n{PAPER_DOTS} {height}\n").into_bytes();
        pbm.extend_from_slice(&rows);
        std::fs::write(out, pbm).unwrap();
    }

    #[test]
    fn document_png_embeds_indic_not_boxes() {
        let png = png_document("ખીચડી  1 x Rs.80\nTotal Rs.80\n").unwrap();
        assert!(png.starts_with(b"\x89PNG"), "must be a PNG");
        assert!(png.len() > 500, "expected real ink, got {} bytes", png.len());
    }

    #[test]
    fn item_qty_tab_right_aligns_digits_in_one_column() {
        let m = RasterMetrics::kot();
        let room = PAPER_DOTS as f32 - 2.0 * m.side;
        let faces = faces();
        let header = wrap(&faces, "Item\tQty.", room, &m).0;
        let row_a = wrap(&faces, "બટર રોટી\t3", room, &m).0;
        let row_b = wrap(&faces, "રોસ્ટેડ પાપડ\t2", room, &m).0;
        assert_eq!(header.len(), 1);
        assert_eq!(row_a.len(), 1);
        assert_eq!(row_b.len(), 1);
        let right_edge = |row: &[Placed]| {
            row.iter()
                .map(|g| {
                    let face = &faces[g.face];
                    let scale = m.em / face.units_per_em() as f32;
                    let adv = face
                        .glyph_hor_advance(GlyphId(g.glyph))
                        .map(|a| a as f32 * scale)
                        .unwrap_or(0.0);
                    g.x + adv
                })
                .fold(0.0f32, f32::max)
        };
        let e_h = right_edge(&header[0]);
        let e_a = right_edge(&row_a[0]);
        let e_b = right_edge(&row_b[0]);
        // All qty / Qty. trails share the right margin (±1 dot).
        assert!(
            (e_h - room).abs() < 1.5 && (e_a - room).abs() < 1.5 && (e_b - room).abs() < 1.5,
            "edges h={e_h} a={e_a} b={e_b} room={room}"
        );
    }

    #[test]
    fn bill_four_column_tabs_share_the_right_edge() {
        let m = RasterMetrics::standard();
        let room = PAPER_DOTS as f32 - 2.0 * m.side;
        let faces = faces();
        let header = wrap(&faces, "Item\tQty.\tPrice\tAmount", room, &m).0;
        let row = wrap(&faces, "Tea\t5\t10.00\t50.00", room, &m).0;
        assert_eq!(header.len(), 1);
        assert_eq!(row.len(), 1);
        let right_edge = |placed: &[Placed]| {
            placed
                .iter()
                .map(|g| {
                    let face = &faces[g.face];
                    let scale = m.em / face.units_per_em() as f32;
                    let adv = face
                        .glyph_hor_advance(GlyphId(g.glyph))
                        .map(|a| a as f32 * scale)
                        .unwrap_or(0.0);
                    g.x + adv
                })
                .fold(0.0f32, f32::max)
        };
        let e_h = right_edge(&header[0]);
        let e_r = right_edge(&row[0]);
        assert!(
            (e_h - room).abs() < 1.5 && (e_r - room).abs() < 1.5,
            "Amount column must sit on the right edge: h={e_h} r={e_r} room={room}"
        );
    }

    #[test]
    fn tab_column_layout_mins_and_gap() {
        let t = TabColumnLayout::bill();
        assert!((t.slot_width(0, 10.0, 16.0) - 3.5 * 16.0).abs() < 0.01);
        assert!((t.slot_width(0, 80.0, 16.0) - 80.0).abs() < 0.01);
        assert!((t.gap_dots(16.0) - 16.0 * 1.15).abs() < 0.01);
        let m = RasterMetrics {
            em: 16.0,
            line: 24,
            baseline: 14.0,
            side: 8.0,
            width_dots: 1512,
        };
        let room = m.page_dots() as f32 - 2.0 * m.side;
        let faces = faces();
        let (tight, _) = wrap_tab_columns(
            &faces,
            &["Tea", "2", "40.00", "80.00"],
            room,
            &m,
            LineAlign::Start,
            TabColumnLayout::LEGACY,
        );
        let (airy, _) = wrap_tab_columns(
            &faces,
            &["Tea", "2", "40.00", "80.00"],
            room,
            &m,
            LineAlign::Start,
            TabColumnLayout::bill(),
        );
        assert_eq!(tight.len(), 1);
        assert_eq!(airy.len(), 1);
        // Comfortable mins push the left edge of the right pack leftward.
        let pack_left = |row: &[Placed]| {
            row.iter()
                .filter(|g| g.x > room * 0.2)
                .map(|g| g.x)
                .fold(f32::MAX, f32::min)
        };
        assert!(
            pack_left(&airy[0]) + 12.0 < pack_left(&tight[0]),
            "bill layout must reserve more right space than legacy (airy={} tight={})",
            pack_left(&airy[0]),
            pack_left(&tight[0])
        );
    }

    #[test]
    fn the_picture_goes_in_bands_a_printer_can_hold() {
        let ticket = "ખીચડી\n".repeat(10);
        let (_, height) = draw(&ticket);
        let job = escpos_picture(&ticket);
        assert_eq!(&job[..2], &[0x1B, 0x40]);
        let headers = job.windows(4).filter(|w| *w == [0x1D, 0x76, 0x30, 0x00]).count();
        assert_eq!(headers, height.div_ceil(band_rows(PAPER_DOTS / 8)));
        assert!(job.ends_with(&[0x1D, 0x56, 0x00]));
        let row_bytes = PAPER_DOTS / 8;
        assert_eq!(job.len(), 2 + headers * 8 + height * row_bytes + 4 + 4);
    }

    /// Every band's picture data stays under 3 KB at 58 mm, 80 mm, and a
    /// 210 mm page, and the width field is little-endian.
    #[test]
    fn every_band_payload_is_under_three_kilobytes() {
        for dots in [384usize, 576, 1680] {
            let m = RasterMetrics {
                em: 24.0,
                line: 34,
                baseline: 24.0,
                side: 8.0,
                width_dots: dots,
            };
            let job = escpos_picture_metrics(&"ખીચડી 2\nMasala Dosa 1\n".repeat(30), &m);
            let mut i = 0;
            let mut bands = 0;
            while i + 8 <= job.len() {
                if job[i..i + 4] == [0x1D, 0x76, 0x30, 0x00] {
                    let w = job[i + 4] as usize + ((job[i + 5] as usize) << 8);
                    let h = job[i + 6] as usize + ((job[i + 7] as usize) << 8);
                    assert_eq!(w, dots / 8, "width bytes at {dots} dots");
                    assert!(w * h < 3 * 1024, "band of {} bytes at {dots} dots", w * h);
                    bands += 1;
                    i += 8 + w * h;
                    continue;
                }
                i += 1;
            }
            assert!(bands > 1, "a long ticket goes in several bands ({dots} dots)");
        }
        assert!(band_rows(48) * 48 <= BAND_PAYLOAD_MAX);
        assert!(band_rows(210) * 210 <= BAND_PAYLOAD_MAX);
        assert_eq!(band_rows(5000), 1);
    }




    fn ink_rows(rows: &[u8], width: usize, height: usize) -> usize {
        let row_bytes = width / 8;
        (0..height)
            .filter(|y| rows[y * row_bytes..(y + 1) * row_bytes].iter().any(|b| *b != 0))
            .count()
    }

    /// A size is standard px (owner, 2026-11-15): size 30 is 30 × 1/96 inch
    /// type — `PX_DOTS` dots per px, about 57 dots — with its own pitch, the
    /// same at 58, 80, 112 and 210 mm alike. Never one dot per px (micro
    /// text) and never scaled by the width.
    #[test]
    fn a_size_is_the_same_dots_on_every_content_width() {
        let draw = |dots: usize| {
            let page = RasterMetrics {
                em: 30.0,
                line: 44,
                baseline: 28.0,
                side: 8.0,
                width_dots: dots,
            };
            let lines = [StyledLine {
                text: "M".into(),
                em: 30.0,
                weight: RasterWeight::Bold,
                align: LineAlign::Start,
                strike: false,
                tab: None,
            }];
            let (rows, height) = draw_lines(&lines, &page);
            (ink_rows(&rows, page.page_dots(), height), height)
        };
        let slip = draw(576);
        assert!(slip.0 > 8, "80 mm type left no ink ({slip:?})");
        assert_eq!(slip.1, (px_dots(30.0) * 1.45).round() as usize, "pitch of size 30 is its own");
        // 30 px of type: an M's ink is most of its em, far above 30 dots.
        assert!(slip.0 as f32 > px_dots(30.0) * 0.55, "size 30 drew micro type ({slip:?})");
        assert!((PX_DOTS - 1.905).abs() < 0.001, "a px is 1/96 inch at 7.2 dots per mm");
        for dots in [384, 808, 1512] {
            assert_eq!(draw(dots), slip, "{dots} dots drew size 30 at another size");
        }
    }

    #[test]
    fn a_rule_is_one_solid_line_not_a_dashed_underscore() {
        let page = RasterMetrics {
            em: 30.0,
            line: 44,
            baseline: 28.0,
            side: 8.0,
            width_dots: 1512,
        };
        let lines = [StyledLine {
            text: "--------------------".into(),
            em: 30.0,
            weight: RasterWeight::Regular,
            align: LineAlign::Start,
            strike: false,
            tab: None,
        }];
        let (rows, height) = draw_lines(&lines, &page);
        let width = page.page_dots();
        let row_bytes = width / 8;
        let y = (0..height)
            .find(|y| rows[y * row_bytes..(y + 1) * row_bytes].iter().any(|b| *b != 0))
            .expect("rule left no ink");
        let mut gap = 0usize;
        let mut worst = 0usize;
        let start = width / 10;
        let end = width - start;
        for x in start..end {
            let on = rows[y * row_bytes + x / 8] & (0x80 >> (x % 8)) != 0;
            if on {
                worst = worst.max(gap);
                gap = 0;
            } else {
                gap += 1;
            }
        }
        worst = worst.max(gap);
        assert!(
            worst <= 1,
            "210 mm rule has a {worst}-dot gap — it is a dashed underscore"
        );
    }
}
