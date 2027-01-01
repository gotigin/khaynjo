// Makepad script_mod! UI DSL — one macro invocation; cannot be include!-split inside the block.
script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    // Multi-script UI fonts: Makepad falls through FontFamily members when a
    // glyph is missing. Cover Indian scheduled scripts + famous world scripts.
    // `icons` (Font Awesome) supplies ✕ ⌫ ✓ etc. that Noto Sans lacks.
    // CJK (zh / zh-Hant / ja / ko): the AppCJK-*.otf cuts below (docs/FONTS.md).
    let WorldFonts = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/NotoSans-Regular.ttf") asc: -0.1 desc: 0.0}
        devanagari := FontMember{res: crate_resource("self:resources/fonts/NotoSansDevanagari-Regular.ttf") asc: 0.0 desc: 0.0}
        bengali := FontMember{res: crate_resource("self:resources/fonts/NotoSansBengali-Regular.ttf") asc: 0.0 desc: 0.0}
        tamil := FontMember{res: crate_resource("self:resources/fonts/NotoSansTamil-Regular.ttf") asc: 0.0 desc: 0.0}
        telugu := FontMember{res: crate_resource("self:resources/fonts/NotoSansTelugu-Regular.ttf") asc: 0.0 desc: 0.0}
        gujarati := FontMember{res: crate_resource("self:resources/fonts/NotoSansGujarati-Regular.ttf") asc: 0.0 desc: 0.0}
        kannada := FontMember{res: crate_resource("self:resources/fonts/NotoSansKannada-Regular.ttf") asc: 0.0 desc: 0.0}
        malayalam := FontMember{res: crate_resource("self:resources/fonts/NotoSansMalayalam-Regular.ttf") asc: 0.0 desc: 0.0}
        gurmukhi := FontMember{res: crate_resource("self:resources/fonts/NotoSansGurmukhi-Regular.ttf") asc: 0.0 desc: 0.0}
        odia := FontMember{res: crate_resource("self:resources/fonts/NotoSansOriya-Regular.ttf") asc: 0.0 desc: 0.0}
        arabic := FontMember{res: crate_resource("self:resources/fonts/NotoSansArabic-Regular.ttf") asc: 0.0 desc: 0.0}
        hebrew := FontMember{res: crate_resource("self:resources/fonts/NotoSansHebrew-Regular.ttf") asc: 0.0 desc: 0.0}
        thai := FontMember{res: crate_resource("self:resources/fonts/NotoSansThai-Regular.ttf") asc: 0.0 desc: 0.0}
        sinhala := FontMember{res: crate_resource("self:resources/fonts/NotoSansSinhala-Regular.ttf") asc: 0.0 desc: 0.0}
        myanmar := FontMember{res: crate_resource("self:resources/fonts/NotoSansMyanmar-Regular.ttf") asc: 0.0 desc: 0.0}
        khmer := FontMember{res: crate_resource("self:resources/fonts/NotoSansKhmer-Regular.ttf") asc: 0.0 desc: 0.0}
        lao := FontMember{res: crate_resource("self:resources/fonts/NotoSansLao-Regular.ttf") asc: 0.0 desc: 0.0}
        tibetan := FontMember{res: crate_resource("self:resources/fonts/NotoSansTibetan-Regular.ttf") asc: 0.0 desc: 0.0}
        ethiopic := FontMember{res: crate_resource("self:resources/fonts/NotoSansEthiopic-Regular.ttf") asc: 0.0 desc: 0.0}
        thaana := FontMember{res: crate_resource("self:resources/fonts/NotoSansThaana-Regular.ttf") asc: 0.0 desc: 0.0}
        georgian := FontMember{res: crate_resource("self:resources/fonts/NotoSansGeorgian-Regular.ttf") asc: 0.0 desc: 0.0}
        armenian := FontMember{res: crate_resource("self:resources/fonts/NotoSansArmenian-Regular.ttf") asc: 0.0 desc: 0.0}
        meetei := FontMember{res: crate_resource("self:resources/fonts/NotoSansMeeteiMayek-Regular.ttf") asc: 0.0 desc: 0.0}
        olchiki := FontMember{res: crate_resource("self:resources/fonts/NotoSansOlChiki-Regular.ttf") asc: 0.0 desc: 0.0}
        // CJK: four cuts of Noto Sans CJK (~7.4 MB together; the 19 MB LXGW
        // below stays out), one per language: the packs' words and the
        // everyday characters of each (GB 2312 / Big5 / JIS / KS X 1001
        // level 1) — so a dish name the owner types in Chinese, Japanese or
        // Korean draws too. Order = which face a Han character shared by two
        // of them is drawn from (SC first). Rebuild with
        // `scripts/site-cjk-font.sh apps/khaynjo` (docs/FONTS.md).
        cjk_sc := FontMember{res: crate_resource("self:resources/fonts/AppCJK-SC.otf") asc: 0.0 desc: 0.0}
        cjk_tc := FontMember{res: crate_resource("self:resources/fonts/AppCJK-TC.otf") asc: 0.0 desc: 0.0}
        cjk_jp := FontMember{res: crate_resource("self:resources/fonts/AppCJK-JP.otf") asc: 0.0 desc: 0.0}
        cjk_kr := FontMember{res: crate_resource("self:resources/fonts/AppCJK-KR.otf") asc: 0.0 desc: 0.0}
        // Icons only here. Do NOT attach LXGW (~19 MB) or NotoColorEmoji
        // (~11 MB): Makepad loads every FontFamily member on first use, and
        // those two alone left Android (Mali-T830 / AGS2) on a black
        // SurfaceView for tens of seconds. CJK/emoji stay on disk for a
        // later language-scoped family if needed. Desktop packages still
        // ship them under resources/fonts.
        icons := FontMember{res: crate_resource("self:resources/fonts/fa-solid-900.ttf") asc: 0.0 desc: 0.0}
    }
    // Card names/prices: Bold (one step under Black) + Gujarati Bold.
    let WorldFontsBold = FontFamily{
        latin := FontMember{res: crate_resource("self:resources/fonts/NotoSans-Bold.ttf") asc: -0.1 desc: 0.0}
        devanagari := FontMember{res: crate_resource("self:resources/fonts/NotoSansDevanagari-Regular.ttf") asc: 0.0 desc: 0.0}
        bengali := FontMember{res: crate_resource("self:resources/fonts/NotoSansBengali-Regular.ttf") asc: 0.0 desc: 0.0}
        tamil := FontMember{res: crate_resource("self:resources/fonts/NotoSansTamil-Regular.ttf") asc: 0.0 desc: 0.0}
        telugu := FontMember{res: crate_resource("self:resources/fonts/NotoSansTelugu-Regular.ttf") asc: 0.0 desc: 0.0}
        gujarati := FontMember{res: crate_resource("self:resources/fonts/NotoSansGujarati-Bold.ttf") asc: 0.0 desc: 0.0}
        kannada := FontMember{res: crate_resource("self:resources/fonts/NotoSansKannada-Regular.ttf") asc: 0.0 desc: 0.0}
        malayalam := FontMember{res: crate_resource("self:resources/fonts/NotoSansMalayalam-Regular.ttf") asc: 0.0 desc: 0.0}
        gurmukhi := FontMember{res: crate_resource("self:resources/fonts/NotoSansGurmukhi-Regular.ttf") asc: 0.0 desc: 0.0}
        odia := FontMember{res: crate_resource("self:resources/fonts/NotoSansOriya-Regular.ttf") asc: 0.0 desc: 0.0}
        arabic := FontMember{res: crate_resource("self:resources/fonts/NotoSansArabic-Regular.ttf") asc: 0.0 desc: 0.0}
        hebrew := FontMember{res: crate_resource("self:resources/fonts/NotoSansHebrew-Regular.ttf") asc: 0.0 desc: 0.0}
        thai := FontMember{res: crate_resource("self:resources/fonts/NotoSansThai-Regular.ttf") asc: 0.0 desc: 0.0}
        sinhala := FontMember{res: crate_resource("self:resources/fonts/NotoSansSinhala-Regular.ttf") asc: 0.0 desc: 0.0}
        myanmar := FontMember{res: crate_resource("self:resources/fonts/NotoSansMyanmar-Regular.ttf") asc: 0.0 desc: 0.0}
        khmer := FontMember{res: crate_resource("self:resources/fonts/NotoSansKhmer-Regular.ttf") asc: 0.0 desc: 0.0}
        lao := FontMember{res: crate_resource("self:resources/fonts/NotoSansLao-Regular.ttf") asc: 0.0 desc: 0.0}
        tibetan := FontMember{res: crate_resource("self:resources/fonts/NotoSansTibetan-Regular.ttf") asc: 0.0 desc: 0.0}
        ethiopic := FontMember{res: crate_resource("self:resources/fonts/NotoSansEthiopic-Regular.ttf") asc: 0.0 desc: 0.0}
        thaana := FontMember{res: crate_resource("self:resources/fonts/NotoSansThaana-Regular.ttf") asc: 0.0 desc: 0.0}
        georgian := FontMember{res: crate_resource("self:resources/fonts/NotoSansGeorgian-Regular.ttf") asc: 0.0 desc: 0.0}
        armenian := FontMember{res: crate_resource("self:resources/fonts/NotoSansArmenian-Regular.ttf") asc: 0.0 desc: 0.0}
        meetei := FontMember{res: crate_resource("self:resources/fonts/NotoSansMeeteiMayek-Regular.ttf") asc: 0.0 desc: 0.0}
        olchiki := FontMember{res: crate_resource("self:resources/fonts/NotoSansOlChiki-Regular.ttf") asc: 0.0 desc: 0.0}
        // CJK: four small cuts of Noto Sans CJK (~1.4 MB together), one per
        // language pack — NOT the 19 MB LXGW below. Order = which face a
        // Han character shared by two packs is drawn from (SC first).
        // Rebuild with `scripts/site-cjk-font.sh apps/khaynjo` after a
        // zh / zh-Hant / ja / ko row changes (docs/FONTS.md).
        cjk_sc := FontMember{res: crate_resource("self:resources/fonts/AppCJK-SC.otf") asc: 0.0 desc: 0.0}
        cjk_tc := FontMember{res: crate_resource("self:resources/fonts/AppCJK-TC.otf") asc: 0.0 desc: 0.0}
        cjk_jp := FontMember{res: crate_resource("self:resources/fonts/AppCJK-JP.otf") asc: 0.0 desc: 0.0}
        cjk_kr := FontMember{res: crate_resource("self:resources/fonts/AppCJK-KR.otf") asc: 0.0 desc: 0.0}
        // Same rule as WorldFonts: no LXGW / emoji in the family used by
        // every Label on first paint (Android black-screen / first-run).
        icons := FontMember{res: crate_resource("self:resources/fonts/fa-solid-900.ttf") asc: 0.0 desc: 0.0}
    }
    mod.theme.font_regular.font_family = WorldFonts
    mod.theme.font_label.font_family = WorldFonts
    mod.theme.font_bold.font_family = WorldFontsBold
    mod.theme.font_italic.font_family = WorldFonts
    mod.theme.font_bold_italic.font_family = WorldFontsBold
    // Widget classes copy the theme face when they are defined, which is
    // before this script runs. Point the classes themselves at WorldFonts
    // so every label, button, and field actually falls through to the
    // script fonts. A theme-only assignment leaves IBM Plex in place and
    // Gujarati, Devanagari, and the other scripts draw as garbage.
    mod.widgets.Label.draw_text.text_style.font_family = WorldFonts
    mod.widgets.Button.draw_text.text_style.font_family = WorldFonts
    mod.widgets.TextInput.draw_text.text_style.font_family = WorldFonts
    mod.widgets.TextInputFlat.draw_text.text_style.font_family = WorldFonts
    // Markdown / TextFlow / Html copy theme faces at class-def time (before
    // WorldFonts). Pin their text_style_* so shaping never sees an empty family.
    mod.widgets.Markdown.text_style_normal.font_family = WorldFonts
    mod.widgets.Markdown.text_style_italic.font_family = WorldFonts
    mod.widgets.Markdown.text_style_bold.font_family = WorldFontsBold
    mod.widgets.Markdown.text_style_bold_italic.font_family = WorldFontsBold
    mod.widgets.TextFlow.text_style_normal.font_family = WorldFonts
    mod.widgets.TextFlow.text_style_italic.font_family = WorldFonts
    mod.widgets.TextFlow.text_style_bold.font_family = WorldFontsBold
    mod.widgets.TextFlow.text_style_bold_italic.font_family = WorldFontsBold
    mod.widgets.Html.text_style_normal.font_family = WorldFonts
    mod.widgets.Html.text_style_italic.font_family = WorldFonts
    mod.widgets.Html.text_style_bold.font_family = WorldFontsBold
    mod.widgets.Html.text_style_bold_italic.font_family = WorldFontsBold
    // Contrast law: never pair two lights or two darks — theme OR local styles.
    // Palette from apps/khaynjo/assets/khaynjo-app-icon.png (deep red,
    // maroon, red-orange, gold, warm cream — sampled with ImageMagick).
    // Light face → dark ink (#260B08 / #6B4A3F / #8A6A5C) in EVERY state.
    // Deep-red face (#9A0E10) → white ink in EVERY state.
    // Makepad mixes color→color_hover→color_down; mismatched lightness = wash.
    // Gold (#F69D2C) is the selection/accent band — dark ink stays readable on it.
    mod.theme.color_bg_app = #xF9F4F0
    mod.theme.color_app_caption_bar = #x9A0E10
    mod.theme.color_text = #x260B08
    mod.theme.color_text_hover = #x260B08
    mod.theme.color_text_focus = #x260B08
    mod.theme.color_text_down = #x260B08
    mod.theme.color_text_hl = #x260B08
    mod.theme.color_text_disabled = #x8A6A5C
    mod.theme.color_text_val = #x6B4A3F
    mod.theme.color_text_meta = #x8A6A5C
    mod.theme.color_label_inner = #x260B08
    mod.theme.color_label_inner_hover = #x260B08
    mod.theme.color_label_inner_down = #x260B08
    mod.theme.color_label_inner_focus = #x260B08
    mod.theme.color_label_inner_active = #x260B08
    // Placeholders stay muted in every state — never body ink (#x260B08),
    // or empty wells look filled (hover/focus used to jump to typed colour).
    mod.theme.color_text_placeholder = #x8A6A5C
    mod.theme.color_text_placeholder_hover = #x8A6A5C
    // Caret must be dark on cool/white wells (stock theme uses white = invisible).
    mod.theme.color_text_cursor = #x69090C
    mod.theme.color_cursor = #x69090C
    mod.theme.color_cursor_focus = #x69090C
    mod.theme.color_cursor_empty = #x69090C
    mod.theme.color_cursor_border = #x69090C

    // Stock TextInput caret + placeholder colors are baked from theme at
    // widget-def time (often white on gray wells). Re-bind after our theme so
    // EVERY TextInput shows a visible caret and readable placeholders.
    // Do NOT use set_type_default() here (Android Animator UAF).
    mod.widgets.TextInputFlat = mod.widgets.TextInputFlat{
        blink_speed: 0.5
        draw_cursor +: {
            color: #x69090C
        }
        draw_text +: {
            color: #x260B08
            color_hover: #x260B08
            color_focus: #x260B08
            color_down: #x260B08
            color_empty: #x8A6A5C
            color_empty_hover: #x8A6A5C
            color_empty_focus: #x8A6A5C
        }
    }
    mod.widgets.TextInput = mod.widgets.TextInput{
        blink_speed: 0.5
        draw_cursor +: {
            color: #x69090C
        }
        draw_text +: {
            color: #x260B08
            color_hover: #x260B08
            color_focus: #x260B08
            color_down: #x260B08
            color_empty: #x8A6A5C
            color_empty_hover: #x8A6A5C
            color_empty_focus: #x8A6A5C
        }
    }
    mod.theme.color_icon = #x260B08
    mod.theme.color_icon_active = #x260B08
    mod.theme.color_icon_inactive = #x8A6A5C
    mod.theme.color_icon_disabled = #xD8BBA6
    // Cool inset wells — mid gray, never near-white cream on white cards.
    // Inset = white wells on cool canvas (readable placeholders). Never match color_bg_app.
    mod.theme.color_inset = #xffffff
    mod.theme.color_inset_hover = #xF6E3D3
    mod.theme.color_inset_down = #xEFD2BC
    mod.theme.color_inset_focus = #xffffff
    mod.theme.color_inset_empty = #xffffff
    // Solid light faces — color_2 must match color (never transparent wash).
    mod.theme.color_outset = #xffffff
    mod.theme.color_outset_hover = #xF6E3D3
    mod.theme.color_outset_down = #xEFD2BC
    mod.theme.color_outset_focus = #xffffff
    mod.theme.color_outset_1 = #xffffff
    mod.theme.color_outset_1_hover = #xF6E3D3
    mod.theme.color_outset_1_down = #xEFD2BC
    mod.theme.color_outset_1_focus = #xffffff
    // Same stop as color_outset — transparent color_2 washes light-on-light.
    mod.theme.color_outset_2 = #xffffff
    mod.theme.color_outset_2_hover = #xF6E3D3
    mod.theme.color_outset_2_down = #xEFD2BC
    mod.theme.color_outset_2_focus = #xffffff
    // Selection band: opaque light blue (DESIGN Khaynjo Selection token
    // #CFE3FF) — dark ink (#x260B08) stays readable; one band for copy and fields.
    mod.theme.color_selection = #xCFE3FFFF
    mod.theme.color_selection_hover = #xCFE3FFFF
    mod.theme.color_selection_down = #xB9D4F7FF
    mod.theme.color_selection_focus = #xCFE3FFFF
    mod.theme.color_selection_empty = #xCFE3FFFF
    mod.theme.color_selection_disabled = #xEFD2BC

    // Default Label ink. Keep stock flow — forcing Down drops glyphs on Android GLES.
    mod.widgets.Label = set_type_default() do mod.widgets.Label{
        height: Fit
        draw_text +: {
            color: #x260B08
        }
    }

    // Default Button: light face + dark ink (identical in every pointer state).
    // Set color_2* = color* so the bevel gradient never washes to a second light.
    // Label inset: padding does the face inset; label_walk.margin stays small
    // (padding+16+16 crushed short labels). Never omit margin entirely.
    mod.widgets.Button = set_type_default() do mod.widgets.Button{
        align: Center
        padding: Inset{left: 16. right: 16. top: 10. bottom: 10.}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #xffffff
            color_disabled: #xEFD2BC
            color_2: #xffffff
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #xffffff
            color_2_disabled: #xEFD2BC
            border_color: #xD8BBA6
            border_color_hover: #x9A0E10
            border_color_down: #x69090C
            border_color_focus: #xD8BBA6
            border_radius: 12.
            border_size: 1.
        }
        draw_text +: {
            color: #x260B08
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #x260B08
            color_disabled: #x8A6A5C
            // Icon glyphs (✕ ‹ › − + ℹ FA) sit on the baseline without this —
            // every face inherits it; left-aligned hubs may still set false.
            ink_centered: true
        }
    }

    // NEVER call set_type_default on TextInput — it rebuilds Animator apply
    // objects and Android then panics with GenVec use-after-free on NextFrame,
    // freezing the whole UI (PIN keypad included). Style fields via theme +
    // per-instance blink_speed/padding only (see FieldInput).

    // Makepad 2 ScrollYView: wheel/trackpad + mouse/touch press-drag + keys.
    // Pages swipe-scroll on touch; a selectable WrapLabel takes its own drag.
    // The page's scrollbar must be seen: the stock handle colour is almost
    // the page colour. A thin handle that darkens on hover / drag.
    // Right padding clears the bar (bar_size 10 + gap) so inputs never sit
    // flush against the scrollbar.
    mod.widgets.ScrollYView = mod.widgets.ViewBase {
        padding: Inset{right: 16.}
        scroll_bars: mod.widgets.ScrollBars {
            show_scroll_x: false show_scroll_y: true
            scroll_bar_y: mod.widgets.ScrollBar{
                drag_scrolling: true
                // Press-drag over cart / buttons / filled panes (not only
                // whitespace). Nested PortalList still claims via nested_touch.
                mouse_capture_overload: true
                // A drag that runs sideways (over a sideways strip or the
                // Floor's tables) is not the page's: direction decides who
                // scrolls, never a 2px jitter (patch scroll_axis_lock).
                axis_lock: true
                bounce_at_start: false
                bounce_at_end: false
                bar_size: 10.
                min_handle_size: 40.
                draw_bg +: {
                    size: 6.
                    border_radius: 3.
                    color: #xC9AFA2
                    color_hover: #x9A0E10
                    color_drag: #x69090C
                }
            }
        }
    }
    // Pages say `ScrollYView{…}`: bind the name to the definition above, not
    // the stock one imported earlier (whose scrollbar is nearly invisible).
    let ScrollYView = mod.widgets.ScrollYView

    // Plain sideways view. Mouse drag-scroll starts on whitespace only
    // (Makepad: no mouse capture overload); touch scrolls from a child too.
    // Chip strips (ChipStrip, FormScrollX) and desk panes opt in to
    // mouse_capture_overload so a drag from a chip scrolls them.
    mod.widgets.ScrollXView = mod.widgets.ViewBase {
        scroll_bars: mod.widgets.ScrollBars {
            show_scroll_x: true show_scroll_y: false
            scroll_bar_x.drag_scrolling: true
            scroll_bar_x.axis_lock: true
            scroll_bar_x.bar_size: 4.
        }
    }

    // Custom window chrome (Wayland / Windows): stock Makepad uses black
    // min/max/close glyphs on a light caption — invisible on our navy UI.
    mod.widgets.Window = set_type_default() do mod.widgets.Window{
        pass.clear_color: #xF9F4F0
        caption_bar +: {
            draw_bg.color: #x9A0E10
            caption_label +: {
                label +: {
                    draw_text.color: #xffffff
                }
            }
            windows_buttons +: {
                min +: {
                    draw_bg +: {
                        color: #xffffff
                        color_hover: #xffffff
                        color_down: #xEBD5C2
                        bg_color: #00000000
                        bg_color_hover: #xB43A12
                        bg_color_down: #x69090C
                    }
                }
                max +: {
                    draw_bg +: {
                        color: #xffffff
                        color_hover: #xffffff
                        color_down: #xEBD5C2
                        bg_color: #00000000
                        bg_color_hover: #xB43A12
                        bg_color_down: #x69090C
                    }
                }
                close +: {
                    draw_bg +: {
                        color: #xffffff
                        color_hover: #xffffff
                        color_down: #xffffff
                        bg_color: #00000000
                        bg_color_hover: #xE81123
                        // Dark red — never light pink (#F1707A) under white glyph
                        bg_color_down: #x93000a
                    }
                }
            }
            web_fullscreen +: {
                fullscreen +: {
                    draw_bg +: {
                        color: #xffffff
                        color_hover: #xffffff
                        color_down: #xEBD5C2
                    }
                }
            }
        }
    }

    // Face language (intent first — same job → same look):
    //   Navigate hub jump → HubDestBtn + mark
    //   Select in place → DeskTab / SegBtn / ChipBtn
    //   Submit / do → one StackPrimary / RowPrimary (or PayBtn on ticket)
    //   Quiet alt → StackSecondary / RowSecondary / NavBtn (outlined);
    //                QuietFitBtn for inline Fit actions (Show PIN, line Cancel)
    //   Destroy → DangerBtn
    // Never put Row*/Stack* (Fill + wrap) at width:Fit — wrap collapses to
    // one letter per line. Use QuietFitBtn instead.
    // Ordinary full-width action — outlined, not shouty.
    let NavBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff
            color_hover: #xFBEDE4
            color_down: #xEFD2BC
            color_focus: #xffffff
            color_disabled: #xF1ECE8
            color_2: #xffffff
            color_2_hover: #xFBEDE4
            color_2_down: #xEFD2BC
            color_2_focus: #xffffff
            color_2_disabled: #xF1ECE8
            border_color: #xD8BBA6
            border_color_hover: #xB43A12
            border_color_down: #x9A0E10
            border_color_focus: #xD8BBA6
            border_radius: 10.
            border_size: 1.
        }
        draw_text +: {
            color: #x69090C
            color_hover: #x69090C
            color_down: #x69090C
            color_focus: #x69090C
            color_disabled: #xA9806E
            ink_centered: true
            text_style +: {font_size: 14.}
        }
    }

    // Compact back control for More child screens (+ header).
    let BackBtn = Button{
        width: 128 height: 40
        align: Center
        padding: Inset{left: 14. right: 14. top: 8. bottom: 8.}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x9A0E10
            color_hover: #xB43A12
            color_down: #x69090C
            color_focus: #x9A0E10
            color_2: #x9A0E10
            color_2_hover: #xB43A12
            color_2_down: #x69090C
            color_2_focus: #x9A0E10
            border_color: #x9A0E10
            border_radius: 12.
            border_size: 0.
        }
        draw_text +: {
            color: #xffffff
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xffffff
            text_style +: {font_size: 14.}
        }
    }

    // Side-rail faces. Makepad 2 Button has NO selected state — only
    // hover/down/focus animators. Selection = TabBtnActive visible via Overlay
    // swap. Idle TabBtn must NEVER use the selected navy fill on hover/focus
    // (that made previous + current tabs look active at once).
    // Wrap + no Ellipsis: long/translated labels grow the row instead of clipping.
    let TabBtn = Button{
        width: Fill height: Fit
        // Left pad clears the colored PNG overlaid at x≈10 (22px mark + gap).
        align: Align{x: 0.0 y: 0.5}
        flow: Right{wrap: true}
        grab_key_focus: false
        reset_hover_on_click: true
        margin: Inset{top: 0. right: 0. bottom: 0. left: 0.}
        padding: Inset{left: 40. right: 12. top: 12. bottom: 12.}
        // Fit label inside wrap:true — Fill freezes the UI (Settings hang).
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 0. right: 8.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x00000000
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #x00000000
            color_disabled: #x00000000
            color_2: #x00000000
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #x00000000
            border_color: #x00000000
            border_radius: 12.
            border_size: 0.
        }
        draw_text +: {
            color: #xF2B183
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xF2B183
            color_disabled: #x8A6A5C
            text_style +: {font_size: 13.}
        }
    }
    // Hide / show the whole side rail (tablet/desktop chrome only).
    // Drawn ›/‹ (not a glyph): glyphs sit on the text baseline and read low
    // inside the hover pill. `draw_bg.point`: 1 = ›, -1 = ‹.
    let RailToggleBtn = Button{
        width: 36 height: 36
        align: Align{x: 0.5 y: 0.5}
        grab_key_focus: false
        reset_hover_on_click: true
        margin: Inset{top: 0. right: 0. bottom: 0. left: 0.}
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        text: ""
        label_walk: Walk{width: 0. height: 0.}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            point: uniform(1.0)
            mark_color: uniform(#xF2B183)
            color: #x00000000
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #x00000000
            color_disabled: #x00000000
            color_2: #x00000000
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #x00000000
            border_color: #x00000000
            border_radius: 8.
            border_size: 0.
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                sdf.box(0., 0., self.rect_size.x, self.rect_size.y, self.border_radius)
                let fill = self.color
                    .mix(self.color_hover, self.hover)
                    .mix(self.color_down, self.down)
                sdf.fill(fill)
                let c = self.rect_size * vec2(0.5, 0.5)
                let w = 4.0 * self.point
                let h = 7.5
                sdf.move_to(c.x - w, c.y - h)
                sdf.line_to(c.x + w, c.y)
                sdf.line_to(c.x - w, c.y + h)
                let mark = self.mark_color
                    .mix(#xffffff, self.hover)
                    .mix(#xffffff, self.down)
                sdf.stroke(mark, 2.4)
                return sdf.result
            }
        }
    }
    // One line + scroll (no wrap). Equal vertical pad sandwiches the label so
    // it lines up with the overlay icon; horizontal pad unchanged.
    // Fit min/max must be FitBound objects — bare numbers only work on Fill{min:}.
    let NavChip = Button{
        width: Fit{min: FitBound.Abs(96.)} height: Fit
        align: Align{x: 0.0 y: 0.5}
        flow: Right
        grab_key_focus: false
        reset_hover_on_click: true
        margin: Inset{top: 0. right: 0. bottom: 0. left: 0.}
        padding: Inset{left: 36. right: 12. top: 8. bottom: 8.}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 0. right: 2.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x00000000
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #x00000000
            color_disabled: #x00000000
            color_2: #x00000000
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #x00000000
            border_color: #x00000000
            border_radius: 12.
            border_size: 0.
        }
        draw_text +: {
            color: #xF2B183
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xF2B183
            color_disabled: #x8A6A5C
            text_style +: {font_size: 12.}
        }
    }
    let NavChipActive = Button{
        width: Fit{min: FitBound.Abs(96.)} height: Fit
        align: Align{x: 0.0 y: 0.5}
        flow: Right
        grab_key_focus: false
        reset_hover_on_click: true
        margin: Inset{top: 0. right: 0. bottom: 0. left: 0.}
        padding: Inset{left: 36. right: 12. top: 8. bottom: 8.}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 0. right: 2.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xB43A12
            color_hover: #xB43A12
            color_down: #x9A0E10
            color_focus: #xB43A12
            color_disabled: #xEFD2BC
            color_2: #xB43A12
            color_2_hover: #xB43A12
            color_2_down: #x9A0E10
            color_2_focus: #xB43A12
            border_color: #x00000000
            border_radius: 12.
            border_size: 0.
        }
        draw_text +: {
            color: #xffffff
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xffffff
            color_disabled: #x8A6A5C
            text_style +: {font_size: 12.}
        }
    }
    let TabBtnActive = Button{
        width: Fill height: Fit
        align: Align{x: 0.0 y: 0.5}
        flow: Right{wrap: true}
        grab_key_focus: false
        reset_hover_on_click: true
        margin: Inset{top: 0. right: 0. bottom: 0. left: 0.}
        padding: Inset{left: 40. right: 12. top: 12. bottom: 12.}
        // Fit label inside wrap:true — Fill freezes the UI (Settings hang).
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 0. right: 8.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x9A0E10
            color_hover: #x9A0E10
            color_down: #x9A0E10
            color_focus: #x9A0E10
            color_disabled: #x9A0E10
            color_2: #x9A0E10
            color_2_hover: #x9A0E10
            color_2_down: #x9A0E10
            color_2_focus: #x9A0E10
            color_2_disabled: #x9A0E10
            border_color: #x9A0E10
            border_radius: 12.
            border_size: 0.
        }
        draw_text +: {
            color: #xffffff
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xffffff
            color_disabled: #x8A6A5C
            text_style +: {font_size: 13.}
        }
    }

    // Ticket take-payment only — taller filled CTA with warm edge so it is
    // not Amend/Void twin and not a form StackPrimary.
    let PayBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 16. right: 16. top: 16. bottom: 16.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xB43A12
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #xB43A12
            color_disabled: #xA9806E
            color_2: #xB43A12
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #xB43A12
            color_2_disabled: #xA9806E
            border_color: #xF2B183
            border_color_hover: #xF2B183
            border_color_down: #xEFD2BC
            border_color_focus: #xF2B183
            border_radius: 12.
            border_size: 2.
        }
        draw_text +: {
            color: #xffffff
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xffffff
            color_disabled: #xEFD2BC
            ink_centered: true
            text_style +: {font_size: 16.}
        }
    }

    // Full-width primary CTA (onboard Done / pair) — not a digit pad key.
    let PinOkKey = Button{
        width: Fill height: 56
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 8. right: 8. top: 8. bottom: 8.}
        align: Center
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 8. right: 8.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x9A0E10
            color_hover: #xB43A12
            color_down: #x69090C
            color_focus: #x9A0E10
            color_2: #x9A0E10
            color_2_hover: #xB43A12
            color_2_down: #x69090C
            color_2_focus: #x9A0E10
            border_color: #x9A0E10
            border_radius: 8.
            border_size: 0.
        }
        draw_text +: {
            color: #xffffff
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xffffff
            ink_centered: true
            max_lines: 1
            text_style +: {font_size: 18.}
        }
    }

    // Side-by-side row actions — same height/margins so mixed primary/secondary
    // never sit on different baselines (Makepad Fill+theme margin misaligns).
    // Defined as full Button (not PinOkKey alias) so padding always applies.
    // Prefer ActionStack when labels are longer than ~4 chars at the 375px floor.
    // Row faces wrap (no ellipsis) so half-width ActionRow still shows full text.
    let RowPrimaryBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 16. right: 16. top: 12. bottom: 12.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x9A0E10
            color_hover: #xB43A12
            color_down: #x69090C
            color_focus: #x9A0E10
            color_2: #x9A0E10
            color_2_hover: #xB43A12
            color_2_down: #x69090C
            color_2_focus: #x9A0E10
            border_color: #x9A0E10
            border_radius: 14.
            border_size: 0.
        }
        draw_text +: {
            color: #xffffff
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xffffff
            ink_centered: true
            text_style +: {font_size: 15.}
        }
    }
    let RowSecondaryBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff
            color_hover: #xFBEDE4
            color_down: #xEFD2BC
            color_focus: #xffffff
            color_disabled: #xF1ECE8
            color_2: #xffffff
            color_2_hover: #xFBEDE4
            color_2_down: #xEFD2BC
            color_2_focus: #xffffff
            color_2_disabled: #xF1ECE8
            border_color: #xD8BBA6
            border_color_hover: #xB43A12
            border_color_down: #x9A0E10
            border_color_focus: #xD8BBA6
            border_radius: 8.
            border_size: 1.
        }
        draw_text +: {
            color: #x69090C
            color_hover: #x69090C
            color_down: #x69090C
            color_focus: #x69090C
            color_disabled: #xA9806E
            ink_centered: true
            text_style +: {font_size: 14.}
        }
    }
    // Icon-only eye next to a money figure (or the screen-level header eye).
    // FA glyph (eye ↔ lock via set_text); ink_centered keeps it in the face.
    let EyeIconBtn = Button{
        width: 36 height: 36
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        align: Align{x: 0.5 y: 0.5}
        grab_key_focus: false
        reset_hover_on_click: true
        label_walk: Walk{width: Fit height: Fit margin: Inset{left: 0. right: 0.}}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x00000000
            color_hover: #xFBEDE4
            color_down: #xEFD2BC
            color_focus: #x00000000
            color_2: #x00000000
            color_2_hover: #xFBEDE4
            color_2_down: #xEFD2BC
            color_2_focus: #x00000000
            border_color: #x00000000
            border_radius: 6.
            border_size: 0.
        }
        draw_text +: {
            color: #x69090C
            color_hover: #x69090C
            color_down: #x69090C
            color_focus: #x69090C
            ink_centered: true
            text_style +: {font_size: 14.}
        }
        text: "\u{f06e}"
    }
    // Books / setup / floor accordion header — FA chevron (›/˅) + title.
    // Glyph comes from WorldFonts `icons` (fa-solid); Noto has no ▸/▾.
    // Alone (Books): Fill — one painted face. With a tip (Device setup /
    // Floor): Fit caption + Fit InfoHelp + Fill `_ext` as AccordionHdrHitBtn
    // (invisible face) so the row reads as one header, ℹ hugs the title, and
    // the whole card still toggles (DEV 7c) — never three painted segments.
    // label_walk Fit (bug 7).
    // Wrap — long / translated section titles must not crop (bug 3).
    let AccordionHdrBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        // right: 0 — tip_btn.margin.left is the only title→ℹ gap.
        padding: Inset{left: 6. right: 0. top: 10. bottom: 10.}
        align: Align{x: 0.0 y: 0.5}
        flow: Right{wrap: true}
        grab_key_focus: false
        reset_hover_on_click: true
        label_walk: Walk{width: Fit height: Fit margin: Inset{left: 0. right: 0.}}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x00000000
            color_hover: #xFBEDE4
            color_down: #xEFD2BC
            color_focus: #x00000000
            color_2: #x00000000
            color_2_hover: #xFBEDE4
            color_2_down: #xEFD2BC
            color_2_focus: #x00000000
            border_color: #x00000000
            border_radius: 8.
            border_size: 0.
        }
        draw_text +: {
            color: #x69090C
            color_hover: #x3D0507
            color_down: #x3D0507
            color_focus: #x69090C
            ink_centered: true
            text_style +: {font_size: 14.}
        }
        text: "TODAY"
    }
    // Tip-row accordion hit: same metrics/text as AccordionHdrBtn, but never
    // paints a hover slab — Fit caption + Fit InfoHelp + Fill `_ext`.
    // **No wrap** — Fit+wrap expands the caption and parks ℹ at the far end
    // (LANGUAGE / THIS DEVICE, 2026-11). Alone Fill headers use AccordionHdrBtn
    // (wrap OK).
    let AccordionHdrHitBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 6. right: 0. top: 10. bottom: 10.}
        align: Align{x: 0.0 y: 0.5}
        // Right, no wrap — wrap at Fit parks ℹ at the far end.
        flow: Right
        grab_key_focus: false
        reset_hover_on_click: true
        label_walk: Walk{width: Fit height: Fit margin: Inset{left: 0. right: 0.}}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x00000000
            color_hover: #x00000000
            color_down: #x00000000
            color_focus: #x00000000
            color_2: #x00000000
            color_2_hover: #x00000000
            color_2_down: #x00000000
            color_2_focus: #x00000000
            border_color: #x00000000
            border_radius: 8.
            border_size: 0.
        }
        draw_text +: {
            color: #x69090C
            color_hover: #x3D0507
            color_down: #x3D0507
            color_focus: #x69090C
            ink_centered: true
            text_style +: {font_size: 14.}
        }
        text: ""
    }
    // InfoHelp DSL lives after WrapLabel (title is WrapLabel — Label+Fill+wrap
    // NaNs the turtle; see DEV bug 7). Register the type here so the widget
    // exists; set_type_default runs once WrapLabel is in scope.
    mod.widgets.InfoHelpBase = #(InfoHelp::register_widget(vm))
    // Inline quiet action — Fit width, NO wrap (Fill+wrap at Fit stacks
    // letters vertically). Same colours as RowSecondary; not a ChipBtn filter.
    let QuietFitBtn = Button{
        width: Fit height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 14. right: 14. top: 11. bottom: 11.}
        align: Center
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff
            color_hover: #xFBEDE4
            color_down: #xEFD2BC
            color_focus: #xffffff
            color_disabled: #xF1ECE8
            color_2: #xffffff
            color_2_hover: #xFBEDE4
            color_2_down: #xEFD2BC
            color_2_focus: #xffffff
            color_2_disabled: #xF1ECE8
            border_color: #xD8BBA6
            border_color_hover: #xB43A12
            border_color_down: #x9A0E10
            border_color_focus: #xD8BBA6
            border_radius: 8.
            border_size: 1.
        }
        draw_text +: {
            color: #x69090C
            color_hover: #x69090C
            color_down: #x69090C
            color_focus: #x69090C
            color_disabled: #xA9806E
            ink_centered: true
            max_lines: 1
            text_style +: {font_size: 13.}
        }
    }
    // Destroy — void / refund / delete. Outline danger; never solid primary.
    let DangerBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 16. right: 16. top: 12. bottom: 12.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff
            color_hover: #xFBEDE4
            color_down: #xEFD2BC
            color_focus: #xffffff
            color_2: #xffffff
            color_2_hover: #xFBEDE4
            color_2_down: #xEFD2BC
            color_2_focus: #xffffff
            border_color: #x9A0E10
            border_color_hover: #x69090C
            border_color_down: #x4A0608
            border_color_focus: #x9A0E10
            border_radius: 8.
            border_size: 1.5
        }
        draw_text +: {
            color: #x9A0E10
            color_hover: #x69090C
            color_down: #x4A0608
            color_focus: #x9A0E10
            ink_centered: true
            text_style +: {font_size: 15.}
        }
    }
    // Day-book hub destination — left-aligned with room for a colored nav mark.
    let HubDestBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 44. right: 16. top: 12. bottom: 12.}
        align: Align{x: 0.0 y: 0.5}
        flow: Right{wrap: true}
        // Fit label inside wrap:true — Fill freezes the UI.
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 0. right: 8.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff
            color_hover: #xFBEDE4
            color_down: #xEFD2BC
            color_focus: #xffffff
            color_2: #xffffff
            color_2_hover: #xFBEDE4
            color_2_down: #xEFD2BC
            color_2_focus: #xffffff
            border_color: #xD8BBA6
            border_radius: 10.
            border_size: 1.
        }
        draw_text +: {
            color: #x260B08
            color_hover: #x260B08
            color_down: #x260B08
            color_focus: #x260B08
            ink_centered: false
            text_style +: {font_size: 15.}
        }
    }
    // Prefer ActionStack for CTAs. ActionRow only for 2 ultra-short labels
    // (≤4 chars) — Fill NavBtn/PayBtn in a Right row becomes "..." near the 375px floor.
    let ActionRow = View{
        width: Fill height: Fit
        flow: Right spacing: 8
        align: Align{y: 0.5}
    }
    // Full-width stacked actions — required when labels are longer than ~4 chars.
    let ActionStack = View{
        width: Fill height: Fit
        flow: Down spacing: 14
    }
    // Equal-width fields only (price|unit, etc.). NEVER put NavBtn / Stack*
    // CTAs here — Fit+wrap beside Fill TextInputs collapses to a vertical
    // letter stack ("A d d r a t e"). Put CTAs in ActionStack under the row.
    // A section of a form: white card, roomy padding, one job per card.
    let FormCard = RoundedView{
        width: Fill height: Fit
        flow: Down spacing: 14
        padding: Inset{left: 18. right: 18. top: 16. bottom: 18.}
        draw_bg.color: #xffffff
        draw_bg.border_radius: 16.
        draw_bg.border_size: 1.
        draw_bg.border_color: #xE3D3C8
    }
    // Equal Fill fields only. Max two FieldInputs — a third long placeholder
    // wraps and makes the row look stair-stepped on Settings widths.
    let FormFieldRow = View{
        width: Fill height: Fit
        flow: Right spacing: 8
        align: Align{y: 0.5}
    }
    // ActionStack faces — full-width stacked CTAs (language source, Server/Client,
    // Add printer, etc.). Never ChipBtn for multi-word labels.
    // Centered + wrap (no ellipsis). Hang avoided by Makepad patch
    // `button_label_center`: wrap faces keep a Fit label walk (Fill label inside
    // wrap:true freezes the UI). Also never put width:Fill children in a
    // parent View with flow Right{wrap:true} — use ActionStack / flow Down.
    // Face padding insets the pill; label_walk.margin stays small (not another
    // 16+16) so long wrap lines like "Send → Kitchen5 · …" keep room to breathe.
    let StackPrimaryBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 16. right: 16. top: 14. bottom: 14.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x9A0E10
            color_hover: #xB43A12
            color_down: #x69090C
            color_focus: #x9A0E10
            color_2: #x9A0E10
            color_2_hover: #xB43A12
            color_2_down: #x69090C
            color_2_focus: #x9A0E10
            border_color: #x9A0E10
            border_radius: 14.
            border_size: 0.
        }
        draw_text +: {
            color: #xffffff
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xffffff
            ink_centered: true
            text_style +: {font_size: 15.}
        }
    }
    let StackSecondaryBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 16. right: 16. top: 14. bottom: 14.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xEFD2BC
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #xEFD2BC
            color_2: #xEFD2BC
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #xEFD2BC
            border_color: #xD8BBA6
            border_radius: 8.
            border_size: 1.
        }
        draw_text +: {
            color: #x260B08
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #x260B08
            ink_centered: true
            text_style +: {font_size: 15.}
        }
    }

    // Quiet stacked action (Print bill, Move table, Next order): white face,
    // thin border, smaller type — present, but not competing with the one
    // primary action on the ticket. Label margin stays small — padding already
    // insets the face (double 12+12 crushed long labels on the ticket).
    let StackLightBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 2. right: 2.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff
            color_hover: #xFBEDE4
            color_down: #xEFD2BC
            color_focus: #xffffff
            color_2: #xffffff
            color_2_hover: #xFBEDE4
            color_2_down: #xEFD2BC
            color_2_focus: #xffffff
            border_color: #xD8BBA6
            border_radius: 10.
            border_size: 1.
        }
        draw_text +: {
            color: #x69090C
            color_hover: #x69090C
            color_down: #x69090C
            color_focus: #x69090C
            ink_centered: true
            text_style +: {font_size: 13.}
        }
    }

    // RADIO SEGMENT — equal Fill share (order type, pay rail…). Stadium
    // outline; selected = filled brand red. Not a page tab (DeskTab) and
    // not a soft filter chip (ChipBtn).
    let SegBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 8. right: 8. top: 11. bottom: 11.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 2. right: 2.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xFFFFFF
            color_hover: #xFFF6EE
            color_down: #xFBE3D3
            color_focus: #xFFFFFF
            color_2: #xFFFFFF
            color_2_hover: #xFFF6EE
            color_2_down: #xFBE3D3
            color_2_focus: #xFFFFFF
            border_color: #x9A0E10
            border_radius: 22.
            border_size: 1.5
        }
        draw_text +: {
            color: #x9A0E10
            color_hover: #x9A0E10
            color_down: #x9A0E10
            color_focus: #x9A0E10
            ink_centered: true
            // 12: phone 2×2 / equal-share strips keep labels one line.
            text_style +: {font_size: 12.}
        }
    }
    // Full-width settings row. A real button, so a tap selects that row.
    // Wrap + Fit label (bug 7 / button_label_center). Bill/KOT lines are
    // "Name · show · 14 · Regular · Center" — no wrap cropped on 375.
    // Bottom margin = visible gap (parent spacing alone looked flush).
    let KotRowBtn = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 8.}
        padding: Inset{left: 12. right: 12. top: 10. bottom: 10.}
        align: Align{x: 0.0 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 2. right: 2.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff
            color_hover: #xFFF6EE
            color_down: #xFBE3D3
            color_focus: #xffffff
            color_2: #xffffff
            color_2_hover: #xFFF6EE
            color_2_down: #xFBE3D3
            color_2_focus: #xffffff
            border_color: #xE3D3C8
            border_radius: 10.
            border_size: 1.
        }
        draw_text +: {
            color: #x260B08
            color_hover: #x260B08
            color_down: #x260B08
            color_focus: #x260B08
            ink_centered: false
            text_style +: {font_size: 14.}
        }
    }
    let KotRowBtnOn = KotRowBtn{
        draw_bg +: {
            color: #x9A0E10
            color_hover: #xB43A12
            color_down: #x69090C
            color_focus: #x9A0E10
            color_2: #x9A0E10
            color_2_hover: #xB43A12
            color_2_down: #x69090C
            color_2_focus: #x9A0E10
            border_color: #x9A0E10
        }
        draw_text +: {
            color: #xffffff
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xffffff
        }
    }

    let SegBtnOn = SegBtn{
        draw_bg +: {
            color: #x9A0E10
            color_hover: #xB43A12
            color_down: #x69090C
            color_focus: #x9A0E10
            color_2: #x9A0E10
            color_2_hover: #xB43A12
            color_2_down: #x69090C
            color_2_focus: #x9A0E10
            border_color: #x9A0E10
            border_radius: 22.
            border_size: 1.5
        }
        draw_text +: {
            color: #xFFFFFF
            color_hover: #xFFFFFF
            color_down: #xFFFFFF
            color_focus: #xFFFFFF
        }
    }

    // One square of the 3 × 3 "where on the paper" grid beside a preview
    // (owner, 2026-11-17): the chips' own look, idle and picked.
    let PlaceCell = SegBtn{
        width: 40 height: 32
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        text: ""
    }
    let PlaceCellOn = SegBtnOn{
        width: 40 height: 32
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        text: ""
    }

    // PAGE TAB — flat label + underline (Booking Items|Payment). Not a chip.
    let DeskTab = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 8. right: 8. top: 12. bottom: 10.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        grab_key_focus: false
        reset_hover_on_click: true
        label_walk: Walk{width: Fit height: Fit}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x00000000
            color_hover: #x00000000
            color_down: #x00000000
            color_focus: #x00000000
            color_2: #x00000000
            color_2_hover: #x00000000
            color_2_down: #x00000000
            color_2_focus: #x00000000
            border_color: #x00000000
            border_radius: 0.
            border_size: 0.
        }
        draw_text +: {
            color: #x8A6A5C
            color_hover: #x9A0E10
            color_down: #x9A0E10
            color_focus: #x8A6A5C
            ink_centered: true
            text_style +: {font_size: 14.}
        }
    }
    let DeskTabOn = DeskTab{
        draw_text +: {
            color: #x9A0E10
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #x9A0E10
            text_style +: {font_size: 14.}
        }
    }

    // The ticket's table: dashed-feel outline in the brand red, left-aligned
    // like a field, so it reads as "this order's table — tap to change".
    let TablePickBtn = Button{
        width: Fill height: 46
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 14. right: 14. top: 8. bottom: 8.}
        align: Align{x: 0.0 y: 0.5}
        label_walk: Walk{width: Fill height: Fit}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xFFF6EE
            color_hover: #xFBE3D3
            color_down: #xEFD2BC
            color_focus: #xFFF6EE
            color_2: #xFFF6EE
            color_2_hover: #xFBE3D3
            color_2_down: #xEFD2BC
            color_2_focus: #xFFF6EE
            border_color: #x9A0E10
            border_radius: 12.
            border_size: 1.5
        }
        draw_text +: {
            color: #x69090C
            color_hover: #x69090C
            color_down: #x69090C
            color_focus: #x69090C
            text_style +: {font_size: 15.}
        }
    }

    // FILTER CHIP — Fit width in a ChipStrip (scroll sideways for long bilingual
    // names). Soft tag, not DeskTab / SegBtn. Never cap/ellipsis — full label.
    // NEVER use for multi-word CTAs — ActionStack + StackPrimary/Secondary.
    let ChipBtn = Button{
        width: Fit height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 12. right: 12. top: 11. bottom: 11.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xFFF6EE
            color_hover: #xFBE3D3
            color_down: #xEFD2BC
            color_focus: #xFFF6EE
            color_2: #xFFF6EE
            color_2_hover: #xFBE3D3
            color_2_down: #xEFD2BC
            color_2_focus: #xFFF6EE
            border_color: #x00000000
            border_radius: 16.
            border_size: 0.
        }
        draw_text +: {
            color: #x6B4A3F
            color_hover: #x260B08
            color_down: #x260B08
            color_focus: #x6B4A3F
            ink_centered: true
            text_style +: {font_size: 12.}
        }
    }
    let ChipBtnActive = Button{
        width: Fit height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 12. right: 12. top: 11. bottom: 11.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x9A0E10
            color_hover: #xB43A12
            color_down: #x69090C
            color_focus: #x9A0E10
            color_2: #x9A0E10
            color_2_hover: #xB43A12
            color_2_down: #x69090C
            color_2_focus: #x9A0E10
            border_color: #x00000000
            border_radius: 16.
            border_size: 0.
        }
        draw_text +: {
            color: #xffffff
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xffffff
            ink_centered: true
            text_style +: {font_size: 12.}
        }
    }
    // Inner row for ChipStrip — Fit-wide so the strip can scroll horizontally.
    let ChipStripRow = View{
        width: Fit height: Fill
        flow: Right spacing: 8
        align: Align{y: 0.5}
        padding: Inset{left: 0. right: 12. top: 4. bottom: 4.}
    }
    // Horizontally scrollable chip/tab strip. Children: ChipStripRow { ChipBtn… }.
    // ‹ / › at the ends of a sideways-scrolling tab strip.
    // Fills the strip's whole height (taller than the tabs, never smaller),
    // so it reads as the strip's own control, not a stray dot.
    // The chevron is drawn, not a "‹ ›" glyph: a glyph sits on the text
    // baseline and read low in the strip (2026-10-25); drawn, it is centred
    // exactly. `draw_bg.point`: 1 = › (default), -1 = ‹.
    let ChevronBtn = Button{
        width: 46 height: Fill
        margin: Inset{left: 0. right: 0. top: 1. bottom: 1.}
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        text: ""
        label_walk: Walk{width: 0. height: 0.}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            point: uniform(1.0)
            mark_color: uniform(#x69090C)
            color: #xffffff
            color_hover: #xFBEDE4
            color_down: #xEFD2BC
            border_color: #xD8BBA6
            border_radius: 5.
            border_size: 1.
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                sdf.box(
                    self.border_size,
                    self.border_size,
                    self.rect_size.x - self.border_size * 2.,
                    self.rect_size.y - self.border_size * 2.,
                    self.border_radius
                )
                let fill = self.color
                    .mix(self.color_hover, self.hover)
                    .mix(self.color_down, self.down)
                sdf.fill_keep(fill)
                sdf.stroke(self.border_color, self.border_size)
                let c = self.rect_size * vec2(0.5, 0.5)
                let w = 4.5 * self.point
                let h = 8.5
                sdf.move_to(c.x - w, c.y - h)
                sdf.line_to(c.x + w, c.y)
                sdf.line_to(c.x - w, c.y + h)
                sdf.stroke(self.mark_color, 2.5)
                return sdf.result
            }
        }
    }

    // Modifier pager ‹/› — same chrome as RoleChip, drawn mark (not glyph).
    let RoleChevronBtn = Button{
        width: 36 height: 40
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        text: ""
        label_walk: Walk{width: 0. height: 0.}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            point: uniform(1.0)
            mark_color: uniform(#x260B08)
            color: #xEFD2BC
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #xEFD2BC
            border_color: #xD8BBA6
            border_radius: 10.
            border_size: 1.
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                sdf.box(
                    self.border_size,
                    self.border_size,
                    self.rect_size.x - self.border_size * 2.,
                    self.rect_size.y - self.border_size * 2.,
                    self.border_radius
                )
                let fill = self.color
                    .mix(self.color_hover, self.hover)
                    .mix(self.color_down, self.down)
                sdf.fill_keep(fill)
                sdf.stroke(self.border_color, self.border_size)
                let c = self.rect_size * vec2(0.5, 0.5)
                let w = 4.0 * self.point
                let h = 7.5
                sdf.move_to(c.x - w, c.y - h)
                sdf.line_to(c.x + w, c.y)
                sdf.line_to(c.x - w, c.y + h)
                let mark = self.mark_color
                    .mix(#xffffff, self.hover)
                    .mix(#xffffff, self.down)
                sdf.stroke(mark, 2.4)
                return sdf.result
            }
        }
    }

    // Icon-only ✕ — drawn, never a glyph (glyphs sit low in the face).
    // Override face/mark colours per call site; keep text empty.
    let CloseIconBtn = Button{
        width: 36 height: 36
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        align: Align{x: 0.5 y: 0.5}
        text: ""
        label_walk: Walk{width: 0. height: 0.}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            mark_color: uniform(#xffffff)
            color: #xB43A12
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #xB43A12
            color_2: #xB43A12
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #xB43A12
            border_color: #x00000000
            border_radius: 10.
            border_size: 0.
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                sdf.box(
                    self.border_size,
                    self.border_size,
                    self.rect_size.x - self.border_size * 2.,
                    self.rect_size.y - self.border_size * 2.,
                    self.border_radius
                )
                let fill = self.color
                    .mix(self.color_hover, self.hover)
                    .mix(self.color_down, self.down)
                // Always stroke the face path so it is consumed — skipping this
                // when border_size is 0 left the box SDF active and snack
                // dismisses drew a white ring with no ✕.
                sdf.fill_keep(fill)
                sdf.stroke(self.border_color, self.border_size)
                let c = self.rect_size * vec2(0.5, 0.5)
                let side = if self.rect_size.x < self.rect_size.y self.rect_size.x else self.rect_size.y
                let s = side * 0.22
                let mark = self.mark_color
                sdf.move_to(c.x - s, c.y - s)
                sdf.line_to(c.x + s, c.y + s)
                sdf.stroke(mark, 2.4)
                sdf.move_to(c.x + s, c.y - s)
                sdf.line_to(c.x - s, c.y + s)
                sdf.stroke(mark, 2.4)
                return sdf.result
            }
        }
    }

    // A press-drag that starts ON a chip scrolls the strip too, with a mouse
    // as with a finger (mouse_capture_overload); a press that does not travel
    // past the slop stays the chip's tap. Only Floor area tabs (drag a tab to
    // swap) keep the whitespace-only mouse drag — see floor_area_strip.
    let ChipStrip = ScrollXView{
        width: Fill height: 52
        scroll_bars: mod.widgets.ScrollBars {
            show_scroll_x: true show_scroll_y: false
            scroll_bar_x.drag_scrolling: true
            scroll_bar_x.mouse_capture_overload: true
            scroll_bar_x.axis_lock: true
            scroll_bar_x.bar_size: 4.
        }
    }
    // Form/settings horizontal strips under a heading. Vertical margin so the
    // strip is not flush with siblings. Never put this margin on ChipStrip —
    // Overlay tabs (Lock roles) would float away from the chevrons.
    let FormScrollX = ScrollXView{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 8. bottom: 8.}
        // Same as ChipStrip: a press-drag from a chip scrolls (mouse + touch).
        scroll_bars: mod.widgets.ScrollBars {
            show_scroll_x: true show_scroll_y: false
            scroll_bar_x.drag_scrolling: true
            scroll_bar_x.mouse_capture_overload: true
            scroll_bar_x.axis_lock: true
            scroll_bar_x.bar_size: 4.
        }
    }

    // Fill chips in a row: wrap (no ellipsis) so translated labels stay whole.
    let RoleChip = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 10. right: 10. top: 11. bottom: 11.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 2. right: 2.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xEFD2BC
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #xEFD2BC
            color_2: #xEFD2BC
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #xEFD2BC
            border_color: #xD8BBA6
            border_radius: 10.
            border_size: 1.
        }
        draw_text +: {
            color: #x260B08
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #x260B08
            ink_centered: true
            text_style +: {font_size: 13.}
        }
    }

    let RoleChipActive = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 10. right: 10. top: 11. bottom: 11.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 2. right: 2.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x9A0E10
            color_hover: #xB43A12
            color_down: #x69090C
            color_focus: #x9A0E10
            color_2: #x9A0E10
            color_2_hover: #xB43A12
            color_2_down: #x69090C
            color_2_focus: #x9A0E10
            border_color: #x9A0E10
            border_radius: 10.
            border_size: 0.
        }
        draw_text +: {
            color: #xffffff
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xffffff
            ink_centered: true
            text_style +: {font_size: 13.}
        }
    }


    // Styled field — padding/blink/caret/placeholder for ALL app inputs.
    // White well on cool canvas so placeholders stay readable (never gray-on-gray).
    // Define draw_bg here only — do not mutate Animator color tracks at runtime
    // on Android (use-after-free).
    // Every form field: once it holds text, its placeholder's short form
    // stays as a small label in the top edge ("Qty", "Unit cost"), so a
    // filled form still says what each box is — nobody has to remember.
    // Single-line wells only. Stock TextInput is flow Right{wrap:true}: long
    // empty_text wraps then Fixed height clips the well — never re-enable wrap;
    // shorten *_ph instead.
    let FieldInput = TextInput{
        width: Fill
        // Fixed height so FormFieldRow peers stay level when one field is
        // focused (float caption) or a long placeholder would otherwise wrap.
        height: 56.
        // Extra vertical margin so scroll gestures miss the field (fewer
        // accidental keyboard opens mid-scroll).
        margin: Inset{left: 0. right: 0. top: 6. bottom: 6.}
        padding: Inset{left: 14. right: 14. top: 16. bottom: 12.}
        flow: Right
        is_multiline: false
        blink_speed: 0.5
        // Soft keyboard: Done/Go fires TextInputAction::Returned → form submit.
        return_key_type: ReturnKeyType.Done
        float_caption: true
        draw_caption +: {
            color: #x9A6A5C
            text_style: theme.font_regular{font_size: 10.5}
        }
        draw_bg +: {
            color: #xffffff
            color_hover: #xF6E3D3
            color_focus: #xffffff
            color_down: #xEFD2BC
            color_empty: #xffffff
            border_color: #x5A4238
            border_color_hover: #x9A0E10
            border_color_focus: #x9A0E10
            border_radius: 12.
            border_size: 1.5
        }
        draw_cursor +: {
            color: #x69090C
        }
        // Flat opaque selection — color_2 must match (no light gradient wash).
        // Same light-blue band as display copy (DESIGN Khaynjo Selection token).
        draw_selection +: {
            gradient_fill_horizontal: 0.0
            color: #xCFE3FFFF
            color_hover: #xCFE3FFFF
            color_focus: #xCFE3FFFF
            color_down: #xB9D4F7FF
            color_empty: #xCFE3FFFF
            color_2: #xCFE3FFFF
            color_2_hover: #xCFE3FFFF
            color_2_focus: #xCFE3FFFF
            color_2_down: #xB9D4F7FF
            color_2_empty: #xCFE3FFFF
        }
        draw_text +: {
            // Typed ink stays #x260B08; placeholders stay muted even on
            // hover/focus so empty fields never look pre-filled.
            color: #x260B08
            color_hover: #x260B08
            color_focus: #x260B08
            color_down: #x260B08
            color_empty: #x8A6A5C
            color_empty_hover: #x8A6A5C
            color_empty_focus: #x8A6A5C
            max_lines: 1
            text_overflow: Ellipsis
            // 12 on phone (was 16) — long empty_text ellipsis; shorten *_ph too.
            text_style +: {font_size: 12.}
        }
    }
    // A dropdown's face and its type-or-pick field: ComboField draws ˅ / ˄
    // over the control's last 38 px, so these keep that room (a long face
    // wraps before the mark instead of running under it; a face keeps its
    // centre). Every control directly inside a ComboField is one of these.
    let ComboFace = StackSecondaryBtn{
        padding: Inset{left: 48. right: 48. top: 14. bottom: 14.}
        // Wrap like every full-width face (DEV.md bug 7 / CTA faces): a long
        // value goes on to a second line instead of running under the mark.
        flow: Right{wrap: true}
    }
    let ComboInput = FieldInput{
        padding: Inset{left: 14. right: 48. top: 16. bottom: 12.}
    }

    // Compact cart / totals field — same caret as FieldInput; tighter padding.
    // Ticket fields sit beside their own labels: no floating caption.
    let CartField = FieldInput{
        float_caption: false
        padding: Inset{left: 10. right: 10. top: 12. bottom: 12.}
        draw_bg +: {
            color: #xffffff
            color_hover: #xF6E3D3
            color_focus: #xffffff
            color_down: #xEFD2BC
            color_empty: #xffffff
            border_color: #x5A4238
            border_color_hover: #x69090C
            border_color_focus: #x69090C
            border_radius: 10.
            border_size: 2.
        }
        draw_text +: {
            color: #x260B08
            color_empty: #x8A6A5C
            color_empty_hover: #x8A6A5C
            color_empty_focus: #x8A6A5C
            color_hover: #x260B08
            color_down: #x260B08
            color_focus: #x260B08
            text_style +: {font_size: 15.}
        }
    }

    // Full-width Markdown TextFlow with real `visible` support — stock
    // Markdown/TextFlow ignore set_visible. Use `body:`.
    // Default: selectable (DESIGN.md § Text selection & copy). Set
    // `selectable: false` only inside tap targets (cards, nav, snack,
    // button faces) — select-drag there steals the press / page swipe.
    mod.widgets.WrapLabelBase = #(WrapLabel::register_widget(vm))
    mod.widgets.WrapLabel = set_type_default() do mod.widgets.WrapLabelBase{
        width: Fill
        height: Fit
        // Same as stock Markdown — without wrap, Fill prose crops on the right.
        flow: Right{wrap: true}
        padding: 0.
        selectable: true
        paragraph_spacing: 0.
        pre_code_spacing: 0.
        font_size: 14.
        font_color: #x260B08
        // Markdown copies theme faces before WorldFonts is assigned — pin every
        // text_style so shaping never sees an empty FontFamily (console WARNING).
        draw_text +: {
            color: #x260B08
            text_style.font_family: WorldFonts
        }
        text_style_normal.font_family: WorldFonts
        text_style_italic.font_family: WorldFonts
        text_style_bold.font_family: WorldFontsBold
        text_style_bold_italic.font_family: WorldFontsBold
        // Selection band: light blue under dark ink (DESIGN § Text selection —
        // TextFlow paints `draw_selection`, not draw_block.selection_color).
        draw_selection +: {
            color: #xCFE3FF
        }
    }
    let WrapLabel = mod.widgets.WrapLabel{}

    // One parked counter cart on Drafts. Lives here, not with the other
    // cards above: it uses WrapLabel and StackLightBtn, and a face can only
    // name what the script has already defined (a too-early use is a
    // runtime `[E] variable … not found in scope`, the card then draws
    // without those children — found 2026-11-21 by the UI smoke).
    let DraftDeskTile = RoundedView{
        cursor: MouseCursor.Hand
        width: Fill height: Fit
        padding: Inset{left: 12. right: 12. top: 12. bottom: 12.}
        flow: Down spacing: 6
        draw_bg.color: #xffffff
        draw_bg.border_radius: 14.
        draw_bg.border_size: 2.
        draw_bg.border_color: #x4A5568
        kind := Label{
            text: "Draft"
            align: Align{x: 0.0}
            draw_text.color: #x072058
            draw_text.text_style.font_size: 11.
        }
        title := Label{
            width: Fill
            text: "Title"
            align: Align{x: 0.0}
            flow: Right{wrap: true}
            draw_text.color: #x0B1220
            draw_text.text_style.font_size: 14.
        }
        line2 := WrapLabel{
            width: Fill
            body: ""
            font_color: #x3A4554
            font_size: 12.
        }
        line3 := WrapLabel{
            width: Fill
            body: ""
            font_color: #x3A4554
            font_size: 11.
        }
        amount := Label{
            width: Fill
            text: "0"
            align: Align{x: 0.0}
            draw_text.color: #xC44E10
            draw_text.text_style.font_size: 15.
        }
        time := Label{
            width: Fill
            text: ""
            align: Align{x: 0.0}
            draw_text.color: #x3A4554
            draw_text.text_style.font_size: 11.
        }
        discard_draft := StackLightBtn{text: "Discard"}
    }
    // A slot with no draft keeps its width (only its tile hides), so one
    // draft is one column wide at 2 / 3 / 4 col instead of the full row.
    let DraftDeskCard = View{
        width: Fill height: Fit
        tile := DraftDeskTile{}
    }

    // Screen title + ℹ tip (CalloutTooltip via app_callout). Docs stay off the
    // work surface — tap/hover the icon when the tip is useful.
    // Titled: Fit title + tip + Fill trail — ℹ hugs the label on every screen
    // (never parks at the far end). Tip-only: trail hidden, walk Fit.
    // Never Label{wrap} (DEV bug 7). Parent rows beside InfoHelp use spacing: 0.
    mod.widgets.InfoHelp = set_type_default() do mod.widgets.InfoHelpBase{
        width: Fill
        height: Fit
        flow: Right
        spacing: 0
        align: Align{x: 0.0 y: 0.0}
        tip: ""
        icon := Image{
            width: 28 height: 28
            fit: ImageFit.Stretch
            visible: false
            margin: Inset{left: 0. right: 6. top: 0. bottom: 0.}
        }
        title := WrapLabel{
            width: Fit
            height: Fit
            body: ""
            // Hidden until set_title — empty title must not take layout.
            visible: false
            // Display title — selectable WrapLabel steals Android page swipe.
            // 16 (not 20): phone floor keeps long headings on one line.
            selectable: false
            font_size: 16.
            font_color: #x260B08
            margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        }
        // The same title when it is too long for the row: Fill, so it wraps
        // and ℹ stays on the row. A Fit title cannot wrap — a long one
        // ("Consignments & dispatch", "When does Today reset?") ran off a
        // 360 px phone and took its ℹ with it (2026-11-21). InfoHelp shows
        // one of the two (`title_wraps` in info_help.rs).
        title_wrap := WrapLabel{
            width: Fill
            height: Fit
            body: ""
            visible: false
            selectable: false
            font_size: 16.
            font_color: #x260B08
            margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        }
        tip_btn := Button{
            width: 32 height: 32
            text: ""
            margin: Inset{left: 6. right: 0. top: 0. bottom: 0.}
            padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
            align: Align{x: 0.5 y: 0.5}
            label_walk: Walk{width: 0. height: 0.}
            icon_walk: Walk{width: 0. height: 0.}
            draw_bg +: {
                mark_color: uniform(#x69090C)
                color: #xFBEDE4
                color_hover: #x9A0E10
                color_down: #x69090C
                color_focus: #xFBEDE4
                color_2: #xFBEDE4
                color_2_hover: #x9A0E10
                color_2_down: #x69090C
                color_2_focus: #xFBEDE4
                border_color: #xEFD2BC
                border_radius: 16.
                border_size: 1.
                pixel: fn() {
                    let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                    sdf.box(
                        self.border_size,
                        self.border_size,
                        self.rect_size.x - self.border_size * 2.,
                        self.rect_size.y - self.border_size * 2.,
                        self.border_radius
                    )
                    let fill = self.color
                        .mix(self.color_hover, self.hover)
                        .mix(self.color_down, self.down)
                    sdf.fill_keep(fill)
                    sdf.stroke(self.border_color, self.border_size)
                    let c = self.rect_size * vec2(0.5, 0.5)
                    let ink = self.mark_color
                        .mix(#xffffff, self.hover)
                        .mix(#ffffff, self.down)
                    // Dot + stem ≈ ℹ, centred in the face.
                    sdf.circle(c.x, c.y - 5.5, 1.6)
                    sdf.fill(ink)
                    sdf.move_to(c.x, c.y - 2.0)
                    sdf.line_to(c.x, c.y + 6.0)
                    sdf.stroke(ink, 2.2)
                    return sdf.result
                }
            }
        }

        // Absorbs leftover row width so Fit title+ℹ stay packed on the left.
        trail := View{width: Fill height: Fit visible: false}
    }
    let InfoHelp = mod.widgets.InfoHelp{}

    // Settings → Sidebar: reorder + show/hide chrome peers.
    // Settings → Sidebar row: icon+name (drag via nav_drag_ghost) +
    // pill toggle switch (grey off / brand on, white thumb). Settings/Lock
    // stay locked on, with an "Always on" caption.
    let SidebarNavRow = Button{
        width: Fill height: Fit
        align: Align{x: 0.0 y: 0.5}
        flow: Right{wrap: true}
        grab_key_focus: false
        reset_hover_on_click: true
        margin: Inset{top: 0. right: 0. bottom: 0. left: 0.}
        // Right pad clears what sits on the row's right: ↑, ↓ and the pill
        // toggle (about 170 px with gaps). At 110 the label ran under the
        // arrows on a phone ("Backup & rest[↑]", 2026-11-21); now it wraps.
        padding: Inset{left: 40. right: 176. top: 12. bottom: 12.}
        // Fit label inside wrap:true — Fill freezes the UI.
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 0. right: 8.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #xffffff
            color_disabled: #xF5EBE4
            color_2: #xffffff
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #xffffff
            border_color: #xD8BBA6
            border_radius: 12.
            border_size: 1.
        }
        draw_text +: {
            color: #x260B08
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #x260B08
            color_disabled: #xA08070
            text_style +: {font_size: 13.}
        }
    }
    // Settings home: one card per group of sections (owner, 2026-12-22).
    let SettingsGroupCard = RoundedView{
        width: Fill height: Fit
        flow: Down spacing: 6
        padding: Inset{left: 14. right: 14. top: 12. bottom: 14.}
        draw_bg.color: #xffffff
        draw_bg.border_radius: 16.
        draw_bg.border_size: 1.
        draw_bg.border_color: #xE3D3C8
    }
    // One section in a card: icon, name, ›. The whole row opens it.
    let SettingsGroupRow = View{
        width: Fill height: Fit
        flow: Overlay
        btn := SidebarNavRow{text: "" padding: Inset{left: 40. right: 32. top: 12. bottom: 12.}}
        View{
            width: Fit height: Fill
            align: Align{x: 0.0 y: 0.5}
            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
            icon := Image{width: 22 height: 22 fit: ImageFit.Stretch}
        }
        View{
            width: Fill height: Fill
            align: Align{x: 1.0 y: 0.5}
            padding: Inset{left: 0. right: 14. top: 0. bottom: 0.}
            chevron := Label{
                width: Fit height: Fit
                text: "\u{203A}"
                draw_text.color: #x9A0E10
                draw_text.text_style.font_size: 16.
            }
        }
    }
    // Transparent hit over the pill only — exception to “whole row toggles”
    // (DEV 7c): the row face still drag-reorders; a full-row switch hit would
    // fight that.
    let SidebarToggleHit = Button{
        width: Fill height: Fill
        margin: Inset{top: 0. right: 0. bottom: 0. left: 0.}
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        grab_key_focus: false
        reset_hover_on_click: true
        label_walk: Walk{width: 0. height: 0.}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #x00000000
            color_hover: #x00000000
            color_down: #x00000000
            color_focus: #x00000000
            color_disabled: #x00000000
            color_2: #x00000000
            color_2_hover: #x00000000
            color_2_down: #x00000000
            color_2_focus: #x00000000
            border_size: 0.
        }
        draw_text +: {
            color: #x00000000
            color_hover: #x00000000
            color_down: #x00000000
            color_focus: #x00000000
            color_disabled: #x00000000
        }
    }
    mod.widgets.SidebarNavListBase = #(SidebarNavList::register_widget(vm))
    mod.widgets.SidebarNavList = set_type_default() do mod.widgets.SidebarNavListBase{
        width: Fill height: Fit
        list := PortalList{
            width: Fill height: Fill
            spacing: 6
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                flow: Overlay
                // Full-row card; icon left, pill toggle inside on the right.
                face := SidebarNavRow{text: "Books"}
                View{
                    width: Fit height: 48
                    align: Align{x: 0.0 y: 0.5}
                    padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                    // No DSL src — paint_sidebar_settings_icons /
                    // load_nav_icon_once supply the real WebP.
                    icon := Image{
                        width: 22 height: 22
                        fit: ImageFit.Stretch
                    }
                }
                View{
                    width: Fill height: 48
                    align: Align{x: 1.0 y: 0.5}
                    padding: Inset{left: 0. right: 10. top: 0. bottom: 0.}
                    vis_toggle := View{
                        width: Fit height: Fit
                        flow: Right
                        spacing: 8
                        align: Align{y: 0.5}
                        // Reorder without drag (live nav drag is off): ↑ ↓ swap this
                        // row with its neighbour. Own hit targets on top of the face.
                        move_up := QuietFitBtn{text: "\u{2191}"}
                        move_down := QuietFitBtn{text: "\u{2193}"}
                        always_label := Label{
                            width: Fit height: Fit
                            visible: false
                            text: "Always on"
                            draw_text.color: #xA08070
                            draw_text.text_style.font_size: 12.
                        }
                        // Pill switch: grey track + left thumb (off) /
                        // brand track + right thumb (on).
                        toggle := View{
                            width: 46 height: 28
                            flow: Overlay
                            track_off := RoundedView{
                                width: Fill height: Fill
                                draw_bg.color: #xE0D4C8
                                draw_bg.border_radius: 14.
                            }
                            track_on := RoundedView{
                                width: Fill height: Fill
                                visible: false
                                draw_bg.color: #x9A0E10
                                draw_bg.border_radius: 14.
                            }
                            thumb_off := View{
                                width: Fill height: Fill
                                align: Align{x: 0.0 y: 0.5}
                                padding: Inset{left: 3. right: 0. top: 0. bottom: 0.}
                                RoundedView{
                                    width: 22 height: 22
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 11.
                                }
                            }
                            thumb_on := View{
                                width: Fill height: Fill
                                visible: false
                                align: Align{x: 1.0 y: 0.5}
                                padding: Inset{left: 0. right: 3. top: 0. bottom: 0.}
                                RoundedView{
                                    width: 22 height: 22
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 11.
                                }
                            }
                            toggle_hit := SidebarToggleHit{text: ""}
                        }
                    }
                }
            }
        }
    }


    // Photo or name-initials avatar. When no photo: navy well + 1–2 letters
    // (see menu_images::name_initials). Size overridden per call site.
    let ThumbAvatar = RoundedView{
        width: 64 height: 64
        margin: Inset{top: 4. bottom: 4. left: 4. right: 4.}
        flow: Overlay
        align: Align{x: 0.5 y: 0.5}
        draw_bg.color: #x9A0E10
        draw_bg.border_radius: 12.
        draw_bg.border_size: 0.
        // Centred both ways: a Fill label keeps its text at the top, so the
        // initials sit in a centring view at their own size.
        View{
            width: Fill height: Fill
            align: Align{x: 0.5 y: 0.5}
            // 16, not 20: two wide letters ("MA", "MW") were cut by the
            // 44-48 px circles on cart and category rows.
            thumb_initials := Label{
                width: Fit height: Fit
                text: ""
                draw_text.color: #xffffff
                draw_text.text_style.font_size: 16.
            }
        }
        thumb := Image{
            width: Fill height: Fill
            fit: ImageFit.CropToFill
            visible: false
        }
    }

    // − / + on a dish card: white on the deep-red pill in every state
    // (white ink only on deep red; ink never flips while the face does).
    // − / + on dish cards. Drawn mark (`draw_bg.mark`: 3 = +, 4 = −) — glyphs
    // sit low in the circle even with ink_centered.
    let CardStepBtn = Button{
        width: 40 height: 40
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        align: Align{x: 0.5 y: 0.5}
        text: ""
        label_walk: Walk{width: 0. height: 0.}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            mark: uniform(3.0)
            mark_color: uniform(#xffffff)
            color: #x9A0E10
            color_hover: #xB43A12
            color_down: #x69090C
            color_focus: #x9A0E10
            color_2: #x9A0E10
            color_2_hover: #xB43A12
            color_2_down: #x69090C
            color_2_focus: #x9A0E10
            border_color: #x9A0E10
            border_color_hover: #xB43A12
            border_color_down: #x69090C
            border_color_focus: #x9A0E10
            border_radius: 20.
            border_size: 0.
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                sdf.box(0., 0., self.rect_size.x, self.rect_size.y, self.border_radius)
                let fill = self.color
                    .mix(self.color_hover, self.hover)
                    .mix(self.color_down, self.down)
                sdf.fill(fill)
                let c = self.rect_size * vec2(0.5, 0.5)
                let s = 7.0
                sdf.move_to(c.x - s, c.y)
                sdf.line_to(c.x + s, c.y)
                if self.mark < 3.5 {
                    sdf.move_to(c.x, c.y - s)
                    sdf.line_to(c.x, c.y + s)
                }
                sdf.stroke(self.mark_color, 2.4)
                return sdf.result
            }
        }
    }

    // One dish in the menu window. The photo is the whole card (cropped to
    // fill, rounded with the card); a dark wash at the bottom carries the
    // name and, always on the same baseline, the price. No photo: a soft cream
    // plate with the initials in brand red (the old dark red block looked
    // heavy). A tap anywhere on the card adds one;
    // once the dish is on the order the − n + pill shows at the top and the
    // card wears a gold edge. A sold-out dish is dimmed. Layers are stacked and shown by state,
    // because a DSL colour cannot be restyled at runtime.
    // Experiment: one continuous card — left photo, right name/alias/price.
    // Dish tile: photo | text. Fixed 176 row (Fill+Fill collapsed the grid to
    // blank cards). −/qty/+ centered on photo. Name/alias ≤2 lines + Ellipsis,
    // natural LTR align, smaller type.
    let ProductCard = View{
        // Fixed height. Fit + Overlay children collapse while the grid
        // scrolls, and each row draws as a thick horizontal bar.
        width: Fill height: 176
        tile := View{
            cursor: MouseCursor.Hand
            width: Fill height: 176
            flow: Overlay
            RoundedView{
                width: Fill height: Fill
                draw_bg.color: #xFFF8F3
                draw_bg.color_2: #xF3E3DA
                draw_bg.border_radius: 16.
            }
            View{
                width: Fill height: 176
                flow: Right spacing: 0
                View{
                    width: Fill height: Fill
                    flow: Overlay
                    RoundedView{
                        width: Fill height: Fill
                        padding: Inset{top: 16.}
                        align: Align{x: 0.5 y: 0.}
                        draw_bg.color: #xF6E4D8
                        draw_bg.color_2: #xEBCDBD
                        draw_bg.border_radius: 16.
                        initials_plate := RoundedView{
                            width: 60 height: 60
                            align: Align{x: 0.5 y: 0.5}
                            draw_bg.color: #xFFFFFFB3
                            draw_bg.border_radius: 30.
                            draw_bg.border_size: 1.5
                            draw_bg.border_color: #x9A0E1033
                            thumb_initials := Label{
                                width: Fit height: Fit
                                text: ""
                                draw_text.color: #x9A0E10
                                draw_text.text_style: theme.font_bold{font_size: 20.}
                            }
                        }
                    }
                    thumb := Image{
                        width: Fill height: Fill
                        fit: ImageFit.CropToFill
                        visible: false
                        draw_bg +: {
                            radius: uniform(16.0)
                            pixel: fn() {
                                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                                sdf.box(0., 0., self.rect_size.x, self.rect_size.y, self.radius)
                                sdf.fill(self.get_color())
                                return sdf.result
                            }
                        }
                    }
                    View{
                        width: Fill height: Fill
                        align: Align{x: 0.5 y: 0.5}
                        stepper := RoundedView{
                            visible: false
                            width: Fit height: Fit
                            padding: Inset{left: 2. right: 2. top: 2. bottom: 2.}
                            flow: Right
                            align: Align{y: 0.5}
                            draw_bg.color: #x9A0E10
                            draw_bg.border_radius: 22.
                            draw_bg.border_size: 1.5
                            draw_bg.border_color: #xF69D2C
                            minus := CardStepBtn{draw_bg.mark: 4.0}
                            View{
                                width: Fit{min: FitBound.Abs(26.)} height: 40
                                align: Align{x: 0.5 y: 0.5}
                                step_qty := Label{
                                    width: Fit height: Fit
                                    text: "1"
                                    draw_text.color: #xFFFFFF
                                    draw_text.text_style.font_size: 15.
                                }
                            }
                            plus := CardStepBtn{draw_bg.mark: 3.0}
                        }
                    }
                }
                // Name/alias top; price pinned to the bottom so every card
                // lines up (centering the whole cluster put prices at different Y).
                View{
                    width: Fill height: Fill
                    flow: Down
                    padding: Inset{left: 12. right: 12. top: 10. bottom: 10.}
                    View{
                        width: Fill height: Fill
                        flow: Down spacing: 2
                        name := Label{
                            width: Fill
                            text: "Item"
                            flow: Right{wrap: true}
                            max_lines: 2
                            text_overflow: Ellipsis
                            draw_text.color: #x260B08
                            draw_text.text_style: theme.font_bold{font_size: 13.}
                        }
                        alias := Label{
                            visible: false
                            width: Fill
                            text: ""
                            flow: Right{wrap: true}
                            max_lines: 2
                            text_overflow: Ellipsis
                            draw_text.color: #x6B4A3F
                            draw_text.text_style: theme.font_bold{font_size: 12.}
                        }
                    }
                    price := Label{
                        width: Fill
                        text: "0"
                        flow: Right{wrap: false}
                        max_lines: 1
                        draw_text.color: #x9A0E10
                        draw_text.text_style: theme.font_bold{font_size: 14.}
                    }
                    price_off := Label{
                        visible: false
                        width: Fill
                        text: ""
                        flow: Right{wrap: false}
                        max_lines: 1
                        draw_text.color: #x6B4A3F
                        draw_text.text_style: theme.font_bold{font_size: 14.}
                    }
                }
            }
            dim := RoundedView{
                visible: false
                width: Fill height: Fill
                draw_bg.color: #x1A0505A6
                draw_bg.border_radius: 16.
            }
            edge := RoundedView{
                width: Fill height: Fill
                draw_bg.color: #x00000000
                draw_bg.border_radius: 16.
                draw_bg.border_size: 1.
                draw_bg.border_color: #xD8C7BD
            }
            edge_on := RoundedView{
                visible: false
                width: Fill height: Fill
                draw_bg.color: #x00000000
                draw_bg.border_radius: 16.
                draw_bg.border_size: 3.
                draw_bg.border_color: #xF69D2C
            }
        }
    }


        // Floor tab: one card per dining table — colour = visit state.
    // Icon actions only (no "Seat guests" text). Focus = stronger border.
    let FloorTileIconBtn = Button{
        width: 40 height: 40
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        align: Align{x: 0.5 y: 0.5}
        grab_key_focus: false
        reset_hover_on_click: true
        text: ""
        label_walk: Walk{width: Fit height: Fit margin: Inset{left: 0. right: 0.}}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xFFFFFF
            color_hover: #xF4E8E0
            color_down: #xE8D6CA
            color_focus: #xFFFFFF
            color_2: #xFFFFFF
            color_2_hover: #xF4E8E0
            color_2_down: #xE8D6CA
            color_2_focus: #xFFFFFF
            border_radius: 9.
            border_size: 1.5
            border_color: #x5A4238
            border_color_hover: #x5A4238
            border_color_down: #x5A4238
            border_color_focus: #x5A4238
        }
        draw_text +: {
            color: #x1F1A17
            color_hover: #x1F1A17
            color_down: #x1F1A17
            color_focus: #x1F1A17
            ink_centered: true
            text_style +: {font_size: 14.}
        }
    }
    let FloorTile = View{
        cursor: MouseCursor.Hand
        // One size on every screen (FLOOR_TILE_W × FLOOR_TILE_H): more
        // columns than fit scroll sideways instead of shrinking the cards.
        width: 280 height: 178
        flow: Overlay
        bg_free := RoundedView{
            width: Fill height: Fill
            visible: true
            draw_bg.color: #xFFFFFF
            draw_bg.border_radius: 14.
            draw_bg.border_size: 2.
            draw_bg.border_color: #xD8C7BD
        }
        bg_seated := RoundedView{
            width: Fill height: Fill
            visible: false
            draw_bg.color: #xFFF4CC
            draw_bg.border_radius: 14.
            draw_bg.border_size: 2.
            draw_bg.border_color: #xE8C200
        }
        bg_kitchen := RoundedView{
            width: Fill height: Fill
            visible: false
            draw_bg.color: #xFFE9A8
            draw_bg.border_radius: 14.
            draw_bg.border_size: 2.
            draw_bg.border_color: #xD9A400
        }
        bg_ready := RoundedView{
            width: Fill height: Fill
            visible: false
            draw_bg.color: #xFFC48A
            draw_bg.border_radius: 14.
            draw_bg.border_size: 2.
            draw_bg.border_color: #xE06A00
        }
        bg_eating := RoundedView{
            width: Fill height: Fill
            visible: false
            draw_bg.color: #xCFE3FF
            draw_bg.border_radius: 14.
            draw_bg.border_size: 2.
            draw_bg.border_color: #x3B7DD8
        }
        bg_bill := RoundedView{
            width: Fill height: Fill
            visible: false
            draw_bg.color: #xBFEBC8
            draw_bg.border_radius: 14.
            draw_bg.border_size: 2.
            draw_bg.border_color: #x2E9E4F
        }
        bg_paid := RoundedView{
            width: Fill height: Fill
            visible: false
            draw_bg.color: #xE3DCD7
            draw_bg.border_radius: 14.
            draw_bg.border_size: 2.
            draw_bg.border_color: #x8C7B72
        }
        bg_focus := RoundedView{
            width: Fill height: Fill
            visible: false
            draw_bg.color: #x00000000
            draw_bg.border_radius: 14.
            draw_bg.border_size: 3.
            draw_bg.border_color: #x9A0E10
        }
        View{
            width: Fill height: Fill
            // Extra bottom inset so status never kisses the stroke.
            padding: Inset{left: 14. right: 14. top: 12. bottom: 16.}
            flow: Down spacing: 6
            View{
                width: Fill height: Fit
                flow: Right spacing: 6
                align: Align{y: 0.5}
                name := Label{
                    width: Fill
                    text: "T1"
                    flow: Right{wrap: false}
                    max_lines: 1
                    text_overflow: Ellipsis
                    draw_text.color: #x1F1A17
                    draw_text.text_style.font_size: 18.
                }
                // Print / view sit with the primary act — never a bottom row
                // that clips under the tile height.
                print_ico := FloorTileIconBtn{text: "\u{f02f}" visible: false}
                view_ico := FloorTileIconBtn{text: "\u{f06e}" visible: false}
                act := FloorTileIconBtn{text: "\u{f234}"}
            }
            // Never wrap:true + Fill on Labels — turtle coerces every draw and
            // froze Floor on phones with dozens of tables (2026-11).
            meta := Label{
                width: Fill
                text: ""
                flow: Right{wrap: false}
                max_lines: 1
                text_overflow: Ellipsis
                draw_text.color: #x1F1A17
                draw_text.text_style.font_size: 15.
            }
            state := Label{
                width: Fill
                text: "Free"
                flow: Right{wrap: false}
                max_lines: 1
                text_overflow: Ellipsis
                draw_text.color: #x3A2C26
                draw_text.text_style.font_size: 12.
            }
            // An open waiter call: who is waiting and for how long, with
            // the ✓ that answers it on every device.
            call_row := View{
                width: Fill height: Fit
                visible: false
                flow: Right spacing: 6
                align: Align{y: 0.5}
                call := Label{
                    width: Fill
                    text: ""
                    flow: Right{wrap: false}
                    max_lines: 1
                    text_overflow: Ellipsis
                    draw_text.color: #x9A0E10
                    draw_text.text_style.font_size: 13.
                }
                call_done := FloorTileIconBtn{text: "\u{f00c}"}
            }
        }
    }

    // Kitchen tab: one card per open KOT — items + state, never prices.
    // Age colour via stacked backgrounds (same idea as FloorTile).
    // Fixed height. In a Fit Overlay a Fill layer drawn before the content
    // gets the height used so far — zero — so the ageing colour never
    // showed and rows collapsed while the list moved. KitchenList pitch
    // (KOT_ROW) is this height plus the item's bottom pad. Tall enough for
    // one dish per line (cooks cannot read a · run-on with a mid-name …).
    let KotCard = View{
        // The whole card is the kitchen's tap target, like its Start / Ready
        // / Done button (a View only hears the finger with a cursor). The
        // tap moves the ticket only from the state the card showed
        // (`advance_kot_from`), so a double tap never skips Preparing.
        cursor: MouseCursor.Hand
        width: Fill height: 320
        flow: Overlay
        bg_ok := RoundedView{
            width: Fill height: Fill
            visible: true
            draw_bg.color: #ffffff
            draw_bg.border_radius: 16.
            draw_bg.border_size: 2.
            draw_bg.border_color: #x5A4238
        }
        bg_amber := RoundedView{
            width: Fill height: Fill
            visible: false
            draw_bg.color: #xFFF4CC
            draw_bg.border_radius: 16.
            draw_bg.border_size: 2.
            draw_bg.border_color: #xD9A400
        }
        bg_red := RoundedView{
            width: Fill height: Fill
            visible: false
            draw_bg.color: #xFFD6D0
            draw_bg.border_radius: 16.
            draw_bg.border_size: 2.
            draw_bg.border_color: #xB43A12
        }
        View{
            width: Fill height: Fill
            padding: Inset{left: 12. right: 12. top: 12. bottom: 12.}
            flow: Down spacing: 6
            // Card is a kitchen tap target — plain Labels never take the press.
            // Summary is one dish per line (`kitchen_card_body`); max_lines
            // ellipsis only after many items — the paper still has them all.
            title := Label{
                width: Fill
                text: "Kitchen"
                flow: Right{wrap: true}
                max_lines: 2
                text_overflow: Ellipsis
                draw_text.color: #x69090C
                draw_text.text_style.font_size: 14.
            }
            View{
                width: Fill height: Fill
                summary := Label{
                    width: Fill
                    text: ""
                    flow: Right{wrap: true}
                    max_lines: 12
                    text_overflow: Ellipsis
                    draw_text.color: #x260B08
                    draw_text.text_style.font_size: 15.
                }
            }
            View{
                width: Fill height: Fit
                flow: Right spacing: 10
                align: Align{y: 0.5}
                state := Label{
                    width: Fill
                    text: "New"
                    flow: Right{wrap: false}
                    max_lines: 1
                    text_overflow: Ellipsis
                    draw_text.color: #x9A6206
                    draw_text.text_style.font_size: 13.
                }
                advance := Button{
                    text: "Start"
                    width: Fit height: 44
                    padding: Inset{left: 18. right: 18. top: 10. bottom: 10.}
                    draw_bg +: {
                        color: #xB43A12
                        color_hover: #x822801
                        color_down: #x6f2000
                        color_focus: #xB43A12
                        color_2: #xB43A12
                        color_2_hover: #x822801
                        color_2_down: #x6f2000
                        color_2_focus: #xB43A12
                        border_radius: 12.
                        border_size: 0.
                    }
                    draw_text +: {
                        color: #xffffff
                        color_hover: #xffffff
                        color_down: #xffffff
                        color_focus: #xffffff
                        text_style +: {font_size: 14.}
                    }
                }
            }
        }
    }

    // Items tab: manage catalogue. Photo fills the face; a dark foot band
    // under name/price keeps type readable. Actions float as frosted pills.
    // One dish on the Menu screen — the same card as Add dishes: photo on
    // the left, name and price on the cream, as many across as fit.
    // Remove / Unavailable / Restore stay on the card (they are the menu's
    // own actions). Fixed height: Overlay+Fit collapses the list.
    // Outer 272 = a 256 card + a 16 gap under it (PortalList ignores
    // spacing, so the gap is part of the item; ROW in MenuList and
    // RemovedList must match). Top: photo (about two fifths of the card,
    // menu_card_photo_width) | name, other name, then price and stock
    // pinned low so they line up across a row. Bottom: the action across
    // the whole card. In the old half-and-half card a two-line Gujarati
    // name, the English name, price, stock and a wrapped "Mark
    // unavailable" ran past the bottom and the button was cut; with the
    // action across the full width even Malayalam fits on one line.
    let MenuCard = View{
        width: Fill height: 272
        flow: Down
        tile := View{
            cursor: MouseCursor.Hand
            width: Fill height: 256
            flow: Overlay
            RoundedView{
                width: Fill height: Fill
                draw_bg.color: #xFFF8F3
                draw_bg.color_2: #xF3E3DA
                draw_bg.border_radius: 16.
            }
            View{
                width: Fill height: Fill
                flow: Down spacing: 0
                View{
                    width: Fill height: Fill
                    flow: Right spacing: 0
                    // Width set per row from the card width (menu_card_photo_width).
                    photo_box := View{
                        width: 128 height: Fill
                        margin: Inset{left: 8. top: 8.}
                        flow: Overlay
                        // No photo: a soft cream plate with the initials in the
                        // brand red (a full dark red block looked heavy next to
                        // the photos).
                        RoundedView{
                            width: Fill height: Fill
                            align: Align{x: 0.5 y: 0.5}
                            draw_bg.color: #xF6E4D8
                            draw_bg.color_2: #xEBCDBD
                            draw_bg.border_radius: 12.
                            initials_plate := RoundedView{
                                width: 64 height: 64
                                align: Align{x: 0.5 y: 0.5}
                                draw_bg.color: #xFFFFFFB3
                                draw_bg.border_radius: 32.
                                draw_bg.border_size: 1.5
                                draw_bg.border_color: #x9A0E1033
                                thumb_initials := Label{
                                    width: Fit height: Fit
                                    text: ""
                                    draw_text.color: #x9A0E10
                                    draw_text.text_style: theme.font_bold{font_size: 20.}
                                }
                            }
                        }
                        thumb := Image{
                            width: Fill height: Fill
                            fit: ImageFit.CropToFill
                            visible: false
                            draw_bg +: {
                                radius: uniform(12.0)
                                pixel: fn() {
                                    let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                                    sdf.box(0., 0., self.rect_size.x, self.rect_size.y, self.radius)
                                    sdf.fill(self.get_color())
                                    return sdf.result
                                }
                            }
                        }
                        dim := RoundedView{
                            visible: false
                            width: Fill height: Fill
                            draw_bg.color: #x1A050540
                            draw_bg.border_radius: 12.
                        }
                        View{
                            width: Fill height: Fit
                            flow: Right
                            align: Align{x: 1.0 y: 0.0}
                            padding: Inset{top: 8. right: 8.}
                            remove := CloseIconBtn{
                                width: 32 height: 32
                                draw_bg +: {
                                    mark_color: #xffffff
                                    color: #x1A0A08CC
                                    color_hover: #x9A0E10
                                    color_down: #x69090C
                                    color_focus: #x1A0A08CC
                                    color_2: #x1A0A08CC
                                    color_2_hover: #x9A0E10
                                    color_2_down: #x69090C
                                    color_2_focus: #x1A0A08CC
                                    border_color: #xFFFFFF88
                                    border_radius: 16.
                                    border_size: 1.
                                }
                            }
                        }
                    }
                    View{
                        width: Fill height: Fill
                        flow: Down spacing: 2
                        padding: Inset{left: 14. right: 12. top: 10. bottom: 0.}
                        View{
                            width: Fill height: Fill
                            flow: Down spacing: 2
                            name := Label{
                                width: Fill
                                text: "Item"
                                flow: Right{wrap: true}
                                max_lines: 2
                                text_overflow: Ellipsis
                                draw_text.color: #x260B08
                                draw_text.text_style: theme.font_bold{font_size: 14.}
                            }
                            alias := Label{
                                visible: false
                                width: Fill
                                text: ""
                                flow: Right{wrap: true}
                                max_lines: 1
                                text_overflow: Ellipsis
                                draw_text.color: #x6B4A3F
                                draw_text.text_style.font_size: 12.
                            }
                        }
                        price := Label{
                            width: Fill
                            text: "0"
                            flow: Right{wrap: false}
                            max_lines: 1
                            draw_text.color: #x9A0E10
                            draw_text.text_style: theme.font_bold{font_size: 14.}
                        }
                        // Two lines: "Marked unavailable" (and longer
                        // languages) is never cut on the narrowest card.
                        stock := Label{
                            width: Fill
                            text: " "
                            flow: Right{wrap: true}
                            max_lines: 2
                            text_overflow: Ellipsis
                            draw_text.color: #x6B4A3F
                            draw_text.text_style.font_size: 12.
                        }
                    }
                }
                // Footer across the whole card: the action gets the full
                // width, so even Malayalam / Odia wrap to two lines at most
                // and never squeeze the name.
                View{
                    width: Fill height: Fit
                    flow: Right spacing: 8
                    align: Align{y: 0.5}
                    padding: Inset{left: 8. right: 8. top: 8. bottom: 8.}
                    // Fill + wrap: "Mark unavailable" (and longer
                    // languages) wraps inside the card, never past it.
                    sold_out := Button{
                        text: "Mark unavailable"
                        width: Fill height: Fit
                        flow: Right{wrap: true}
                        align: Align{x: 0.5 y: 0.5}
                        padding: Inset{left: 8. right: 8. top: 9. bottom: 9.}
                        draw_bg +: {
                            color: #xFFF8F3
                            color_hover: #xF3E3DA
                            color_down: #xE8D0C4
                            color_focus: #xFFF8F3
                            color_2: #xFFF8F3
                            color_2_hover: #xF3E3DA
                            color_2_down: #xE8D0C4
                            color_2_focus: #xFFF8F3
                            border_color: #x9A0E10
                            border_radius: 10.
                            border_size: 1.
                        }
                        draw_text +: {
                            color: #x9A0E10
                            color_hover: #x9A0E10
                            color_down: #x69090C
                            color_focus: #x9A0E10
                            text_style +: {font_size: 12.}
                        }
                    }
                    restore := Button{
                        text: "Restore"
                        width: Fill height: Fit
                        visible: false
                        align: Align{x: 0.5 y: 0.5}
                        padding: Inset{left: 10. right: 10. top: 8. bottom: 8.}
                        draw_bg +: {
                            color: #x9A0E10
                            color_hover: #xB43A12
                            color_down: #x69090C
                            color_focus: #x9A0E10
                            color_2: #x9A0E10
                            color_2_hover: #xB43A12
                            color_2_down: #x69090C
                            color_2_focus: #x9A0E10
                            border_color: #x9A0E10
                            border_radius: 10.
                            border_size: 0.
                        }
                        draw_text +: {
                            color: #xffffff
                            color_hover: #xffffff
                            color_down: #xffffff
                            color_focus: #xffffff
                            text_style +: {font_size: 12.}
                        }
                    }
                }
            }
            edge := RoundedView{
                width: Fill height: Fill
                draw_bg.color: #x00000000
                draw_bg.border_radius: 16.
                draw_bg.border_size: 1.
                draw_bg.border_color: #xD8C7BD
            }
        }
    }

    // One dish on the ticket: a single compact line — [− qty +] · name ·
    // "2 × ₹250 · Sent" · amount. Tapping the line opens its details (price,
    // applied total, add-ons, note, and Cancel / NC / Move for sent lines),
    // one line at a time, so a ten-dish table still fits on screen.
    // Square ± only — never put a word label in this face (it clips).
    // Drawn mark (`draw_bg.mark`: 3 = +, 4 = −).
    let TicketStepBtn = Button{
        width: 40 height: 40
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        align: Align{x: 0.5 y: 0.5}
        text: ""
        label_walk: Walk{width: 0. height: 0.}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            mark: uniform(3.0)
            mark_color: uniform(#x69090C)
            color: #xffffff
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #xffffff
            color_2: #xffffff
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #xffffff
            border_color: #xC9B0A2
            border_color_hover: #x9A0E10
            border_color_down: #x69090C
            border_color_focus: #xC9B0A2
            border_radius: 9.
            border_size: 1.
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                sdf.box(
                    self.border_size,
                    self.border_size,
                    self.rect_size.x - self.border_size * 2.,
                    self.rect_size.y - self.border_size * 2.,
                    self.border_radius
                )
                let fill = self.color
                    .mix(self.color_hover, self.hover)
                    .mix(self.color_down, self.down)
                sdf.fill_keep(fill)
                sdf.stroke(
                    self.border_color
                        .mix(self.border_color_hover, self.hover)
                        .mix(self.border_color_down, self.down),
                    self.border_size
                )
                let c = self.rect_size * vec2(0.5, 0.5)
                let s = 7.0
                let ink = self.mark_color
                    .mix(#xffffff, self.hover)
                    .mix(#xffffff, self.down)
                sdf.move_to(c.x - s, c.y)
                sdf.line_to(c.x + s, c.y)
                if self.mark < 3.5 {
                    sdf.move_to(c.x, c.y - s)
                    sdf.line_to(c.x, c.y + s)
                }
                sdf.stroke(ink, 2.4)
                return sdf.result
            }
        }
    }
    // Word action on the ticket (Hold / Held / In print): Fit face — never
    // reuse TicketStepBtn's 34×34 square. Fixed height:34 clipped ink on
    // phone / Gujarati (2026-11).
    let TicketHoldBtn = Button{
        width: Fit height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 12. right: 12. top: 11. bottom: 11.}
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 2. right: 2.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #xffffff
            color_2: #xffffff
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #xffffff
            border_color: #xC9B0A2
            border_color_hover: #x9A0E10
            border_color_down: #x69090C
            border_color_focus: #xC9B0A2
            border_radius: 9.
            border_size: 1.
        }
        draw_text +: {
            color: #x69090C
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #x69090C
            ink_centered: true
            max_lines: 1
            text_style +: {font_size: 12.}
        }
    }
    let CartRow = RoundedView{
        width: Fill height: Fit
        padding: Inset{left: 12. right: 10. top: 8. bottom: 8.}
        flow: Down spacing: 8
        draw_bg.color: #xFBF7F4
        draw_bg.border_radius: 10.
        draw_bg.border_size: 1.
        draw_bg.border_color: #xE3D3C8
        // Plain (not selectable) text: a selectable WrapLabel takes the
        // press for itself and the row never sees the tap.
        summary := View{
            cursor: MouseCursor.Hand
            width: Fill height: Fit
            flow: Right spacing: 10
            // Thumb + name/meta | (− qty + above amount) — both columns
            // Top-align when action chips wrap to two lines beside the stepper.
            align: Align{y: 0.0}
            // The dish's photo (or initials), so a busy ticket reads at a glance.
            ThumbAvatar{
                width: 44 height: 44
                margin: Inset{top: 0. bottom: 0. left: 0. right: 0.}
            }
            View{
                width: Fill height: Fit
                flow: Down spacing: 4
                label := WrapLabel{
                    selectable: false
                    body: "Item"
                    font_color: #x260B08
                    font_size: 14.
                }
                line_meta := WrapLabel{
                    selectable: false
                    body: " "
                    font_color: #x6B4A3F
                    font_size: 11.
                }
                // Hold (unsent) / include-in-recovery-print (sent) under the meta.
                // Cancel sits here too — buried under tap-to-expand made "can't
                // cancel after KOT" feel broken (2026-11).
                View{
                    width: Fill height: Fit
                    flow: Right{wrap: true}
                    spacing: 6
                    hold_send_btn := TicketHoldBtn{text: "Hold"}
                    reprint_incl_btn := TicketHoldBtn{text: "In print" visible: false}
                    cancel_pick_btn := TicketHoldBtn{text: "Mark" visible: false}
                    line_cancel_sum := QuietFitBtn{text: "Cancel" visible: false}
                }
            }
            // Right column: same −/qty/+ as the menu card, stacked above the
            // line amount. Fit width keeps the amount's horizontal place;
            // column is vertically centred with the thumb/name block.
            View{
                width: Fit height: Fit
                flow: Down spacing: 6
                align: Align{x: 1.0 y: 0.5}
                stepper := View{
                    width: Fit height: Fit
                    flow: Right spacing: 4
                    align: Align{y: 0.5}
                    minus := TicketStepBtn{draw_bg.mark: 4.0}
                    // Centred in a fixed box so 1 and 12 sit in the same place.
                    View{
                        width: 36 height: 40
                        align: Align{x: 0.5 y: 0.5}
                        qty_label := Label{
                            width: Fit
                            text: "1"
                            draw_text.color: #x69090C
                            draw_text.text_style.font_size: 15.
                        }
                    }
                    plus := TicketStepBtn{draw_bg.mark: 3.0}
                }
                stepper_busy := View{
                    width: Fit height: Fit
                    visible: false
                    flow: Down spacing: 4
                    align: Align{x: 1.0 y: 0.5}
                    qty_busy_label := Label{
                        width: Fit
                        text: "Updating…"
                        draw_text.color: #x6B4A3F
                        draw_text.text_style.font_size: 11.
                    }
                    qty_busy_cancel := QuietFitBtn{text: "Cancel"}
                }
                line_amount := Label{
                    width: Fit
                    text: "0"
                    draw_text.color: #x69090C
                    draw_text.text_style.font_size: 14.
                }
            }
        }
        details := View{
            width: Fill height: Fit
            visible: false
            flow: Down spacing: 8
            padding: Inset{top: 6. left: 2.}
            FormFieldRow{
                h_unit_at_cap := Label{
                    width: 64
                    text: "Unit @"
                    draw_text.color: #x260B08
                    draw_text.text_style.font_size: 13.
                }
                unit_price := CartField{
                    empty_text: "0"
                    text: "0"
                }
            }
            FormFieldRow{
                h_applied := Label{
                    width: 64
                    text: "Applied"
                    draw_text.color: #xB43A12
                    draw_text.text_style.font_size: 13.
                }
                line_total := CartField{
                    empty_text: "0"
                    text: "0"
                }
            }
            mod_row := View{
                width: Fill height: Fit
                flow: Right spacing: 6
                align: Align{y: 0.5}
                mod_prev := RoleChevronBtn{draw_bg.point: -1.0}
                View{width: Fill height: Fit flow: Overlay
                    mod_0 := RoleChip{text: ""}
                    mod_0_on := RoleChipActive{text: "" visible: false}
                }
                View{width: Fill height: Fit flow: Overlay
                    mod_1 := RoleChip{text: ""}
                    mod_1_on := RoleChipActive{text: "" visible: false}
                }
                View{width: Fill height: Fit flow: Overlay
                    mod_2 := RoleChip{text: ""}
                    mod_2_on := RoleChipActive{text: "" visible: false}
                }
                mod_next := RoleChevronBtn{}
            }
            note := CartField{
                height: 44
                padding: Inset{left: 10. right: 10. top: 8. bottom: 8.}
                empty_text: "Note (optional)"
                text: ""
                draw_text +: {
                    text_style +: {font_size: 14.}
                }
            }
            // A line the kitchen already has changes only by Cancel
            // (reasoned), NC or Move. QuietFitBtn — never Row* at width:Fit
            // (Fill+wrap collapses to vertical letters).
            // Right, no wrap. Wrap on this row gave Cancel / NC / Move a
            // one-pixel label under the note (the faces stayed, the words
            // did not). Three short Fit buttons fit the ticket.
            sent_row := View{
                width: Fill height: Fit
                flow: Right
                spacing: 8
                align: Align{y: 0.5}
                visible: false
                line_cancel := QuietFitBtn{text: "Cancel"}
                line_nc := QuietFitBtn{text: "NC"}
                line_move := QuietFitBtn{text: "Move"}
            }
        }
    }

    // Action on a white/light card — ALWAYS navy face + white ink (never default white Button).
    let CardActionBtn = Button{
        width: Fill height: 48
        draw_bg +: {
            color: #x9A0E10
            color_hover: #xB43A12
            color_down: #x69090C
            color_focus: #x9A0E10
            color_disabled: #xA9806E
            color_2: #x9A0E10
            color_2_hover: #xB43A12
            color_2_down: #x69090C
            color_2_focus: #x9A0E10
            color_2_disabled: #xA9806E
            border_color: #x9A0E10
            border_color_hover: #xB43A12
            border_color_down: #x69090C
            border_color_focus: #x9A0E10
            border_radius: 12.
            border_size: 0.
        }
        draw_text +: {
            color: #xffffff
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #xffffff
            color_disabled: #xEFD2BC
            text_style +: {font_size: 15.}
        }
    }

    // One bill: amount and how it was paid, then when and who. The whole
    // row picks it (no separate Select button).
    let SaleRow = RoundedView{
        cursor: MouseCursor.Hand
        width: Fill height: Fit
        padding: Inset{left: 16. right: 16. top: 10. bottom: 10.}
        flow: Right spacing: 12
        align: Align{y: 0.5}
        draw_bg.color: #xffffff
        draw_bg.border_radius: 12.
        draw_bg.border_size: 1.
        draw_bg.border_color: #xE3D3C8
        View{
            width: Fill height: Fit
            flow: Down spacing: 2
            sale_main := Label{
                width: Fill
                text: ""
                draw_text.color: #x260B08
                draw_text.text_style.font_size: 15.
            }
            label := Label{
                width: Fill
                text: ""
                draw_text.color: #x8A6A5C
                draw_text.text_style.font_size: 12.
            }
        }
        sale_amount := Label{
            width: Fit
            text: ""
            draw_text.color: #x69090C
            draw_text.text_style.font_size: 16.
        }
    }

    let CustomerRow = RoundedView{
        width: Fill height: Fit
        padding: Inset{left: 16. right: 12. top: 12. bottom: 12.}
        flow: Right spacing: 12
        align: Align{y: 0.5}
        draw_bg.color: #xffffff
        draw_bg.border_radius: 14.
        draw_bg.border_size: 2.
        draw_bg.border_color: #x5A4238
        View{
            width: Fill height: Fit
            flow: Down spacing: 2
            // Pick-row face — do not steal press for select.
            label := WrapLabel{
                body: "customer"
                font_color: #x260B08
                font_size: 14.
                selectable: false
            }
            sublabel := WrapLabel{
                body: "id"
                font_color: #x6B4A3F
                font_size: 11.
                selectable: false
            }
        }
        pick := Button{
            text: "Pick"
            width: 72 height: 44
            draw_bg +: {
                color: #x9A0E10
                color_hover: #xB43A12
                color_down: #x69090C
                color_focus: #x9A0E10
                color_2: #x9A0E10
                color_2_hover: #xB43A12
                color_2_down: #x69090C
                color_2_focus: #x9A0E10
                border_color: #x9A0E10
                border_radius: 12.
                border_size: 0.
            }
            draw_text +: {
                color: #xffffff
                color_hover: #xffffff
                color_down: #xffffff
                color_focus: #xffffff
            }
        }
    }

    // Whole-row language pick (no separate Use button). Padding insets the
    // face; small label_walk.margin — long labels wrap, never crop.
    let LanguageRow = Button{
        width: Fill height: Fit
        align: Align{x: 0.5 y: 0.5}
        flow: Right{wrap: true}
        padding: Inset{left: 16. right: 16. top: 12. bottom: 12.}
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 4. right: 4.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        enable_long_press: true
        draw_bg +: {
            color: #xffffff
            color_hover: #x9A0E10
            color_down: #x69090C
            color_focus: #xffffff
            color_2: #xffffff
            color_2_hover: #x9A0E10
            color_2_down: #x69090C
            color_2_focus: #xffffff
            border_color: #x5A4238
            border_color_hover: #x9A0E10
            border_color_down: #x6B4A3F
            border_color_focus: #x5A4238
            border_radius: 14.
            border_size: 2.
        }
        draw_text +: {
            color: #x260B08
            color_hover: #xffffff
            color_down: #xffffff
            color_focus: #x260B08
            ink_centered: false
            text_style +: {font_size: 14.}
        }
    }

    let LocaleRow = RoundedView{
        cursor: MouseCursor.Hand
        width: Fill height: Fit
        padding: Inset{left: 16. right: 10. top: 10. bottom: 10.}
        flow: Right spacing: 10
        align: Align{y: 0.5}
        draw_bg.color: #xffffff
        draw_bg.color_hover: #xF0F4FF
        draw_bg.color_down: #xE0E8FF
        draw_bg.border_radius: 14.
        draw_bg.border_size: 2.
        draw_bg.border_color: #x5A4238
        // Row pick face — Use button + row tap; keep select off the label.
        label := WrapLabel{
            width: Fill
            body: "locale"
            font_color: #x260B08
            font_size: 14.
            selectable: false
        }
        pick := Button{
            text: "Use"
            width: 80 height: 48
            draw_bg +: {
                color: #x9A0E10
                color_hover: #xB43A12
                color_down: #x69090C
                color_focus: #x9A0E10
                color_2: #x9A0E10
                color_2_hover: #xB43A12
                color_2_down: #x69090C
                color_2_focus: #x9A0E10
                border_color: #x9A0E10
                border_radius: 12.
                border_size: 0.
            }
            draw_text +: {
                color: #xffffff
                color_hover: #xffffff
                color_down: #xffffff
                color_focus: #xffffff
            }
        }
    }

    // Local server pick: name wraps; Open + Remove share the row (never crop).
    let ServerRow = RoundedView{
        cursor: MouseCursor.Hand
        width: Fill height: Fit
        padding: Inset{left: 16. right: 10. top: 10. bottom: 10.}
        flow: Down spacing: 8
        align: Align{y: 0.5}
        draw_bg.color: #xffffff
        draw_bg.color_hover: #xF0F4FF
        draw_bg.color_down: #xE0E8FF
        draw_bg.border_radius: 14.
        draw_bg.border_size: 2.
        draw_bg.border_color: #x5A4238
        label := WrapLabel{
            width: Fill
            body: "server"
            font_color: #x260B08
            font_size: 14.
        }
        View{
            width: Fill height: Fit
            flow: Right spacing: 8
            pick := Button{
                text: "Open"
                width: Fill height: Fit
                padding: Inset{left: 12. right: 12. top: 10. bottom: 10.}
                align: Align{x: 0.5 y: 0.5}
                flow: Right{wrap: true}
                label_walk: Walk{width: Fit height: Fit margin: Inset{left: 2. right: 2.}}
                icon_walk: Walk{width: 0. height: 0.}
                draw_bg +: {
                    color: #x9A0E10
                    color_hover: #xB43A12
                    color_down: #x69090C
                    color_focus: #x9A0E10
                    color_2: #x9A0E10
                    color_2_hover: #xB43A12
                    color_2_down: #x69090C
                    color_2_focus: #x9A0E10
                    border_color: #x9A0E10
                    border_radius: 12.
                    border_size: 0.
                }
                draw_text +: {
                    color: #xffffff
                    color_hover: #xffffff
                    color_down: #xffffff
                    color_focus: #xffffff
                    ink_centered: true
                    text_style +: {font_size: 14.}
                }
            }
            remove := Button{
                text: "Remove"
                width: Fill height: Fit
                padding: Inset{left: 12. right: 12. top: 10. bottom: 10.}
                align: Align{x: 0.5 y: 0.5}
                flow: Right{wrap: true}
                label_walk: Walk{width: Fit height: Fit margin: Inset{left: 2. right: 2.}}
                icon_walk: Walk{width: 0. height: 0.}
                draw_bg +: {
                    color: #xffffff
                    color_hover: #xFBEDE4
                    color_down: #xEFD2BC
                    color_focus: #xffffff
                    color_2: #xffffff
                    color_2_hover: #xFBEDE4
                    color_2_down: #xEFD2BC
                    color_2_focus: #xffffff
                    border_color: #x9A0E10
                    border_radius: 12.
                    border_size: 1.5
                }
                draw_text +: {
                    color: #x9A0E10
                    color_hover: #x69090C
                    color_down: #x4A0608
                    color_focus: #x9A0E10
                    ink_centered: true
                    text_style +: {font_size: 14.}
                }
            }
        }
    }

    // Avatar row for categories and catalogue dishes: photo when one
    // exists, otherwise the name-initials placeholder (ThumbAvatar).
    let CategoryRow = RoundedView{
        cursor: MouseCursor.Hand
        width: Fill height: Fit
        padding: Inset{left: 10. right: 10. top: 8. bottom: 8.}
        flow: Right spacing: 10
        align: Align{y: 0.5}
        draw_bg.color: #xffffff
        draw_bg.color_hover: #xF0F4FF
        draw_bg.color_down: #xE0E8FF
        draw_bg.border_radius: 14.
        draw_bg.border_size: 2.
        draw_bg.border_color: #x5A4238
        ThumbAvatar{
            width: 48 height: 48
        }
        View{
            width: Fill height: Fit
            flow: Down spacing: 2
            label := WrapLabel{
                width: Fill
                body: "item"
                font_color: #x260B08
                font_size: 14.
            }
            alias := Label{
                visible: false
                width: Fill
                text: ""
                flow: Right{wrap: true}
                draw_text.color: #x7A5A4E
                draw_text.text_style.font_size: 12.
            }
        }
        photo := Button{
            text: "Photo"
            width: Fit height: 40
            padding: Inset{left: 12. right: 12. top: 6. bottom: 6.}
            draw_bg +: {
                color: #xffffff
                color_hover: #x9A0E10
                color_down: #x69090C
                color_focus: #xffffff
                color_2: #xffffff
                color_2_hover: #x9A0E10
                color_2_down: #x69090C
                color_2_focus: #xffffff
                border_radius: 10.
                border_size: 2.
                border_color: #x9A0E10
                border_color_hover: #x9A0E10
                border_color_down: #x69090C
                border_color_focus: #x9A0E10
            }
            draw_text +: {
                color: #x93000a
                color_hover: #xffffff
                color_down: #xffffff
                color_focus: #x93000a
                text_style +: {font_size: 13.}
            }
        }
        pick := Button{
            text: "Use"
            width: 80 height: 48
            draw_bg +: {
                color: #x9A0E10
                color_hover: #xB43A12
                color_down: #x69090C
                color_focus: #x9A0E10
                color_2: #x9A0E10
                color_2_hover: #xB43A12
                color_2_down: #x69090C
                color_2_focus: #x9A0E10
                border_color: #x9A0E10
                border_radius: 12.
                border_size: 0.
            }
            draw_text +: {
                color: #xffffff
                color_hover: #xffffff
                color_down: #xffffff
                color_focus: #xffffff
            }
        }
    }


    mod.widgets.ProductListBase = #(ProductList::register_widget(vm))
    // The menu window's dish grid: fills the window under the search and
    // category tabs and scrolls inside it; only rows on screen draw.
    // Self-scrolling Fill viewport (no page ScrollY behind it): opt into
    // mouse press-drag so laptops without a wheel can still scroll dishes.
    mod.widgets.ProductList = set_type_default() do mod.widgets.ProductListBase{
        width: Fill height: Fit
        list := PortalList{
            width: Fill height: Fill
            spacing: 12
            drag_scrolling: true
            mouse_drag_scrolling: true
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: true
            scroll_bar: ScrollBar{
                bar_size: 10.
                draw_bg +: {
                    size: 6.
                    border_radius: 3.
                    color: #xC9AFA2
                    color_hover: #x9A0E10
                    color_drag: #x69090C
                }
            }
            Item := View{
                width: Fill height: Fit
                flow: Right spacing: 20
                // Row gap under each card row (across gap is `spacing` above).
                // Right: the scroll bar's own lane, so the bar never lies over
                // the last card's photo or price (PRODUCT_LIST_BAR_LANE).
                padding: Inset{right: 14. bottom: 24.}
                texture_caching: false
                c0 := ProductCard{}
                c1 := ProductCard{}
                c2 := ProductCard{}
                c3 := ProductCard{}
                c4 := ProductCard{}
                c5 := ProductCard{}
            }
        }
    }

    mod.widgets.MenuPickPagerBase = #(MenuPickPager::register_widget(vm))
    // Add dishes: one category per horizontal page; swipes move the strip
    // and update the category chips (search collapses to a single page).
    mod.widgets.MenuPickPager = set_type_default() do mod.widgets.MenuPickPagerBase{
        width: Fill height: Fill
        pick_scroll := ScrollXView{
            width: Fill height: Fill
            scroll_bars: mod.widgets.ScrollBars {
                show_scroll_x: true show_scroll_y: false
                scroll_bar_x: mod.widgets.ScrollBar{
                    drag_scrolling: true
                    mouse_capture_overload: true
                    axis_lock: true
                    bounce_at_start: false
                    bounce_at_end: false
                    bar_size: 0.
                }
            }
            pick_strip := View{
                width: Fit height: Fill
                flow: Right
                pick_grid_0 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_1 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_2 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_3 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_4 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_5 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_6 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_7 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_8 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_9 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_10 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_11 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_12 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_13 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_14 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_15 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_16 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_17 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_18 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_19 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_20 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_21 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_22 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_23 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_24 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_25 := mod.widgets.ProductList{width: Fill height: Fill}
                pick_grid_26 := mod.widgets.ProductList{width: Fill height: Fill}
            }
        }
    }

    // One tile row inside an area's sideways scroller.
    // `width: Fit` — never Fill. Fill collapses to the ScrollX viewport
    // (~2×280 on a phone), so Columns=3 clipped the third tile with no
    // sideways scroll. Rust sets each row to floor_grid_width(cols).
    let FloorTileRow = View{
        width: Fit height: Fit
        padding: Inset{bottom: 10.}
        flow: Right spacing: 10
        texture_caching: false
        left_gap := View{width: 0 height: 1 visible: false}
        t0 := FloorTile{}
        t1 := FloorTile{}
        t2 := FloorTile{}
        t3 := FloorTile{}
        t4 := FloorTile{}
        t5 := FloorTile{}
        t6 := FloorTile{}
        t7 := FloorTile{}
        t8 := FloorTile{}
        t9 := FloorTile{}
        t10 := FloorTile{}
        t11 := FloorTile{}
        t12 := FloorTile{}
        t13 := FloorTile{}
        t14 := FloorTile{}
        t15 := FloorTile{}
        t16 := FloorTile{}
        t17 := FloorTile{}
        t18 := FloorTile{}
        t19 := FloorTile{}
        t20 := FloorTile{}
        t21 := FloorTile{}
        t22 := FloorTile{}
        t23 := FloorTile{}
    }
    mod.widgets.FloorListBase = #(FloorList::register_widget(vm))
    // One PortalList item per area. Each area has its own ScrollXView so
    // sideways pan on Dine In does not move Parcel (and the reverse).
    mod.widgets.FloorList = set_type_default() do mod.widgets.FloorListBase{
        width: Fill height: Fit
        flow: Down
        top_gap := View{width: Fill height: 0}
        list_box := View{
            width: Fill height: 0
            list := PortalList{
                width: Fill height: Fill
                spacing: 10
                drag_scrolling: false
                bounce_at_start: false
                bounce_at_end: false
                capture_overload: false
                scroll_bar: ScrollBar{bar_size: 0.}
                Item := View{
                    width: Fill height: Fit
                    flow: Down spacing: 4
                    texture_caching: false
                    area_label := Label{
                        width: Fit
                        text: ""
                        padding: Inset{top: 6. bottom: 2.}
                        draw_text.color: #x69090C
                        draw_text.text_style.font_size: 16.
                    }
                    // Desk pane (not a chip strip): mouse + touch press-drag
                    // pans sideways over tiles, gaps, and pads. `axis_lock`
                    // waits ~8px before scroll owns the gesture — a short
                    // press stays a tile tap / icon click (finger_up_is_tap).
                    // Capture overload must be on: rows/PortalList cover the
                    // body, so "whitespace only" overload-off never saw the
                    // pads or the gaps between tables.
                    // Top pad = lane above tiles (18) + Columns↔tables gap (10)
                    // that must live *inside* this ScrollX (not parent spacing)
                    // so that whitespace pans with the Area like the tiles.
                    // Height is set in FloorList draw (body + pads). Fit+Fill
                    // PortalList used to leave this ~padding-tall so the X bar
                    // painted in the Columns↔tables gap and stole taps there.
                    area_scroll := ScrollXView{
                        width: Fill height: Fit
                        // Top: Columns↔tables gap + lane. Bottom: ≥ bar_size so
                        // the X handle sits under the tiles, never under Columns.
                        padding: Inset{top: 28. bottom: 22.}
                        scroll_bars: mod.widgets.ScrollBars {
                            show_scroll_x: true show_scroll_y: false
                            scroll_bar_x: mod.widgets.ScrollBar{
                                drag_scrolling: true
                                mouse_capture_overload: true
                                axis_lock: true
                                bounce_at_start: false
                                bounce_at_end: false
                                bar_size: 10.
                                min_handle_size: 40.
                                draw_bg +: {
                                    size: 6.
                                    border_radius: 3.
                                    color: #xC9AFA2
                                    color_hover: #x9A0E10
                                    color_drag: #x69090C
                                }
                            }
                        }
                        area_body := View{
                            // Rust sets Fixed(floor_grid_width(cols)) so Columns=N
                            // is always N tiles wide (scroll sideways when needed).
                            width: Fit height: Fit
                            flow: Down
                            // Comfort pads above/below rows (same width as the
                            // grid) — press-drag here pans too.
                            padding: Inset{top: 10. bottom: 14.}
                            // Fill is fine once area_scroll + area_body get Fixed
                            // heights in FloorList draw (see product_menu_floor).
                            area_rows := PortalList{
                                width: Fill height: Fill
                                spacing: 10
                                drag_scrolling: false
                                bounce_at_start: false
                                bounce_at_end: false
                                capture_overload: false
                                scroll_bar: ScrollBar{bar_size: 0.}
                                Item := FloorTileRow{}
                            }
                        }
                    }
                }
            }
        }
    }

    mod.widgets.KitchenListBase = #(KitchenList::register_widget(vm))
    // Page owns scroll; only on-screen KOT cards draw (bug 6c — full-height
    // PortalList froze Android on every touch-move redraw).
    mod.widgets.KitchenList = set_type_default() do mod.widgets.KitchenListBase{
        width: Fill height: Fit
        flow: Down
        top_gap := View{width: Fill height: 0}
        list_box := View{
        width: Fill height: 0
        list := PortalList{
            width: Fill height: Fill
            spacing: 10
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{bottom: 8.}
                texture_caching: false
                kotcard := KotCard{}
            }
        }
        }
    }

    mod.widgets.MenuListBase = #(MenuList::register_widget(vm))
    // Part of the page (the page scrolls); only rows on screen are drawn —
    // see ProductList for the top_gap / list_box arrangement.
    mod.widgets.MenuList = set_type_default() do mod.widgets.MenuListBase{
        width: Fill height: Fit
        flow: Down
        margin: Inset{top: 8.}
        top_gap := View{width: Fill height: 0}
        list_box := View{
        width: Fill height: 0
        list := PortalList{
            width: Fill height: Fill
            spacing: 12
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                flow: Right spacing: 20
                padding: Inset{right: 14.}
                texture_caching: false
                c0 := MenuCard{}
                c1 := MenuCard{}
                c2 := MenuCard{}
                c3 := MenuCard{}
                c4 := MenuCard{}
                c5 := MenuCard{}
            }
        }
        }
    }

    // Items taken off the menu (archived). Same card as MenuList, but the only
    // action is Restore: Remove is an archive, never a delete, so an
    // app-provided dish (or the owner's own item) can always come back exactly
    // as it was — price, photo, category, station.
    mod.widgets.RemovedListBase = #(RemovedList::register_widget(vm))
    mod.widgets.RemovedList = set_type_default() do mod.widgets.RemovedListBase{
        width: Fill height: Fit
        list := PortalList{
            width: Fill height: Fill
            spacing: 12
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                flow: Right spacing: 20
                padding: Inset{right: 14.}
                texture_caching: false
                c0 := MenuCard{}
                c1 := MenuCard{}
                c2 := MenuCard{}
                c3 := MenuCard{}
                c4 := MenuCard{}
                c5 := MenuCard{}
            }
        }
    }

    mod.widgets.CartListBase = #(CartList::register_widget(vm))
    // Full ticket height; outer Order ScrollYView scrolls. No page-window
    // slice — variable open/closed line heights made that flicker.
    mod.widgets.CartList = set_type_default() do mod.widgets.CartListBase{
        width: Fill height: Fit
        flow: Down
        top_gap := View{width: Fill height: 0}
        list_box := View{
            width: Fill height: 0
            list := PortalList{
                width: Fill height: Fill
                spacing: 8
                drag_scrolling: false
                bounce_at_start: false
                bounce_at_end: false
                capture_overload: false
                scroll_bar: ScrollBar{bar_size: 0.}
                Item := View{
                    width: Fill height: Fit
                    flow: Down spacing: 4
                    padding: Inset{bottom: 8.}
                    texture_caching: false
                    // Group header over the first line of each KOT ("KOT 3 ·
                    // 20:40") and over the lines not sent yet.
                    kot_head := Label{
                        visible: false
                        width: Fill
                        text: ""
                        padding: Inset{left: 4. top: 4.}
                        draw_text.color: #x8A5A48
                        draw_text.text_style.font_size: 12.
                    }
                    CartRow{}
                }
            }
        }
    }

    mod.widgets.CounterDraftsListBase = #(CounterDraftsList::register_widget(vm))
    mod.widgets.CounterDraftsList = set_type_default() do mod.widgets.CounterDraftsListBase{
        width: Fill height: Fit
        list := PortalList{
            width: Fill height: Fill
            spacing: 10
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                flow: Right spacing: 12
                padding: Inset{bottom: 8.}
                texture_caching: false
                c0 := DraftDeskCard{}
                c1 := DraftDeskCard{}
                c2 := DraftDeskCard{}
                c3 := DraftDeskCard{}
            }
        }
    }

    mod.widgets.SaleListBase = #(SaleList::register_widget(vm))
    mod.widgets.SaleList = set_type_default() do mod.widgets.SaleListBase{
        width: Fill height: Fit
        list := PortalList{
            width: Fill height: Fill
            spacing: 8
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{bottom: 0.}
                texture_caching: false
                row := SaleRow{}
            }
        }
    }

    mod.widgets.CustomerListBase = #(CustomerList::register_widget(vm))
    mod.widgets.CustomerList = set_type_default() do mod.widgets.CustomerListBase{
        width: Fill height: Fit
        margin: Inset{top: 4. bottom: 4.}
        // Page-scroll like SaleList: full content height, no inner scroll.
        // A capped nested PortalList left a stuck scroll offset → huge blank
        // gap under "Saved parties" until you scrub the list.
        list := PortalList{
            width: Fill height: Fill
            spacing: 6
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{bottom: 8.}
                texture_caching: false
                CustomerRow{}
            }
        }
    }

    mod.widgets.LanguageListBase = #(LanguageList::register_widget(vm))
    mod.widgets.LanguageList = set_type_default() do mod.widgets.LanguageListBase{
        // Fixed viewport so nested touch scroll chains to the page at edges.
        width: Fill height: Fixed(220.)
        list := PortalList{
            width: Fill height: Fill
            spacing: 6
            drag_scrolling: true
            mouse_drag_scrolling: true
            bounce_at_start: false
            bounce_at_end: false
            scroll_bar: ScrollBar{bar_size: 6.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{bottom: 10.}
                texture_caching: false
                pick := LanguageRow{text: "language"}
            }
        }
    }

    // Server pick rows use LocaleRow (~60px) + item pad — PortalList height
    // must be ≥ one full Open row or the pick button is clipped top/bottom.
    // Devices paired to this Server: name, when last seen, Forget.
    mod.widgets.PairedListBase = #(PairedList::register_widget(vm))
    mod.widgets.PairedList = set_type_default() do mod.widgets.PairedListBase{
        width: Fill height: Fit
        margin: Inset{top: 4. bottom: 4.}
        // As tall as the devices. The settings page scrolls.
        list := PortalList{
            width: Fill height: Fill
            spacing: 10
            drag_scrolling: false
            mouse_drag_scrolling: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{top: 2. bottom: 8.}
                texture_caching: false
                LocaleRow{}
            }
        }
    }

    // A booking: who, how many, when, table — Seated / Cancel.
    let ResvRow = RoundedView{
        width: Fill height: Fit
        padding: Inset{left: 16. right: 10. top: 10. bottom: 10.}
        flow: Right spacing: 8
        align: Align{y: 0.5}
        draw_bg.color: #xffffff
        draw_bg.border_radius: 14.
        draw_bg.border_size: 1.5
        draw_bg.border_color: #xD8C7BD
        label := WrapLabel{
            width: Fill
            body: " "
            font_color: #x260B08
            font_size: 14.
        }
        seat := RowSecondaryBtn{text: "Seated" width: 150}
        cancel := RowSecondaryBtn{text: "Cancel" width: 150}
    }

    mod.widgets.ResvListBase = #(ResvList::register_widget(vm))
    mod.widgets.ResvList = set_type_default() do mod.widgets.ResvListBase{
        width: Fill height: Fit
        list := PortalList{
            width: Fill height: Fill
            spacing: 8
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                texture_caching: false
                ResvRow{}
            }
        }
    }

    mod.widgets.ServerListBase = #(ServerList::register_widget(vm))
    mod.widgets.ServerList = set_type_default() do mod.widgets.ServerListBase{
        width: Fill height: Fit
        margin: Inset{top: 4. bottom: 4.}
        // Capped (~3 rows / 360px) — mouse press-drag when there is no wheel.
        list := PortalList{
            width: Fill height: Fill
            spacing: 10
            drag_scrolling: true
            mouse_drag_scrolling: true
            scroll_bar: ScrollBar{bar_size: 6.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{top: 2. bottom: 8.}
                texture_caching: false
                ServerRow{}
            }
        }
    }

    // ClientPair: one full-width tap target per found shop (nested Button+label
    // rows miss taps inside PortalList on Android — same rule as DishRow).
    let FoundServerRow = Button{
        width: Fill height: Fit
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 16. right: 16. top: 14. bottom: 14.}
        align: Align{x: 0.0 y: 0.5}
        flow: Right{wrap: true}
        grab_key_focus: false
        reset_hover_on_click: true
        label_walk: Walk{
            width: Fit
            height: Fit
            margin: Inset{left: 2. right: 2.}
        }
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff
            color_hover: #xFBEDE4
            color_down: #xEFD2BC
            color_focus: #xffffff
            color_2: #xffffff
            color_2_hover: #xFBEDE4
            color_2_down: #xEFD2BC
            color_2_focus: #xffffff
            border_color: #x5A4238
            border_radius: 14.
            border_size: 2.
        }
        draw_text +: {
            color: #x260B08
            color_hover: #x260B08
            color_down: #x260B08
            color_focus: #x260B08
            ink_centered: false
            text_style +: {font_size: 14.}
        }
    }

    mod.widgets.FoundServerListBase = #(FoundServerList::register_widget(vm))
    mod.widgets.FoundServerList = set_type_default() do mod.widgets.FoundServerListBase{
        width: Fill height: Fit
        margin: Inset{top: 4. bottom: 4.}
        list := PortalList{
            width: Fill height: Fill
            spacing: 10
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{bottom: 8.}
                texture_caching: false
                pick := FoundServerRow{text: "shop"}
            }
        }
    }

    // First run → Restore from Khaynjo Cloud: one full-width row per shop of
    // the account (same tap rule as FoundServerRow).
    mod.widgets.CloudShopListBase = #(CloudShopList::register_widget(vm))
    mod.widgets.CloudShopList = set_type_default() do mod.widgets.CloudShopListBase{
        width: Fill height: Fit
        margin: Inset{top: 4. bottom: 4.}
        list := PortalList{
            width: Fill height: Fill
            spacing: 10
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{bottom: 8.}
                texture_caching: false
                pick := FoundServerRow{text: "shop"}
            }
        }
    }

    // Settings → Backup → a setup file's review: one full-width row per
    // change or question (a tap ticks / unticks, or picks which record).
    mod.widgets.SetupChangeListBase = #(SetupChangeList::register_widget(vm))
    mod.widgets.SetupChangeList = set_type_default() do mod.widgets.SetupChangeListBase{
        width: Fill height: Fit
        margin: Inset{top: 4. bottom: 4.}
        list := PortalList{
            width: Fill height: Fill
            spacing: 6
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{bottom: 4.}
                texture_caching: false
                pick := FoundServerRow{text: "change"}
            }
        }
    }

    // View on demand: the day's bills of a shop viewed from the cloud.
    mod.widgets.CloudBillListBase = #(CloudBillList::register_widget(vm))
    mod.widgets.CloudBillList = set_type_default() do mod.widgets.CloudBillListBase{
        width: Fill height: Fit
        margin: Inset{top: 4. bottom: 4.}
        list := PortalList{
            width: Fill height: Fill
            spacing: 6
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{bottom: 4.}
                texture_caching: false
                pick := FoundServerRow{text: "bill"}
            }
        }
    }

    // Settings → Printers: name + per-printer how-the-job-is-sent (Down SegBtns).
    // Settings → Printers: the saved printers, one list in two parts around
    // the open printer's paper (PrinterPaperRows) — any number of printers.
    mod.widgets.PrinterPaperRowsBase = #(PrinterPaperRows::register_widget(vm))
    mod.widgets.PrinterPaperRows = set_type_default() do mod.widgets.PrinterPaperRowsBase{
        width: Fill height: Fit
        list := PortalList{
            width: Fill height: Fill
            spacing: 0
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                flow: Overlay
                texture_caching: false
                row := KotRowBtn{text: " "}
                row_on := KotRowBtnOn{text: " " visible: false}
            }
        }
    }

    mod.widgets.PrinterDeliveryListBase = #(PrinterDeliveryList::register_widget(vm))
    mod.widgets.PrinterDeliveryList = set_type_default() do mod.widgets.PrinterDeliveryListBase{
        width: Fill height: Fit
        margin: Inset{top: 4. bottom: 4.}
        list := PortalList{
            width: Fill height: Fill
            spacing: 12
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                flow: Down spacing: 6
                padding: Inset{bottom: 10.}
                texture_caching: false
                name := WrapLabel{
                    width: Fill
                    body: " "
                    font_color: #x260B08
                    font_size: 14.
                }
                View{width: Fill height: Fit flow: Down spacing: 6
                    View{width: Fill height: Fit flow: Overlay
                        deliv_os := SegBtn{text: "OS document (system spooler)"}
                        deliv_os_on := SegBtnOn{text: "OS document (system spooler)" visible: false}
                    }
                    View{width: Fill height: Fit flow: Overlay
                        deliv_escpos := SegBtn{text: "ESC/POS thermal commands"}
                        deliv_escpos_on := SegBtnOn{text: "ESC/POS thermal commands" visible: false}
                    }
                }
            }
        }
    }

    mod.widgets.CurrencyListBase = #(CurrencyList::register_widget(vm))
    mod.widgets.CurrencyList = set_type_default() do mod.widgets.CurrencyListBase{
        width: Fill height: Fit
        // Fixed 280px viewport — mouse press-drag when there is no wheel.
        list := PortalList{
            width: Fill height: Fill
            spacing: 6
            drag_scrolling: true
            mouse_drag_scrolling: true
            scroll_bar: ScrollBar{bar_size: 6.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{bottom: 10.}
                texture_caching: false
                LocaleRow{}
            }
        }
    }

    // Item-form pick card: same split as Add dishes (photo | name),
    // with Use on the cream so it stays visible. The whole card taps.
    // Fixed height — Overlay+Fit collapses the picker.
    let PickCard = View{
        width: Fill height: 176
        tile := View{
            cursor: MouseCursor.Hand
            width: Fill height: 176
            flow: Overlay
            RoundedView{
                width: Fill height: Fill
                draw_bg.color: #xFFF8F3
                draw_bg.color_2: #xF3E3DA
                draw_bg.border_radius: 16.
            }
            View{
                width: Fill height: 176
                flow: Right spacing: 0
                View{
                    width: Fill height: Fill
                    flow: Overlay
                    RoundedView{
                        width: Fill height: Fill
                        align: Align{x: 0.5 y: 0.5}
                        draw_bg.color: #xB43A12
                        draw_bg.color_2: #x69090C
                        draw_bg.border_radius: 16.
                        initials_plate := RoundedView{
                            width: 60 height: 60
                            align: Align{x: 0.5 y: 0.5}
                            draw_bg.color: #xFFFFFF24
                            draw_bg.border_radius: 30.
                            draw_bg.border_size: 1.5
                            draw_bg.border_color: #xFFFFFF66
                            thumb_initials := Label{
                                width: Fit height: Fit
                                text: ""
                                draw_text.color: #xFFFFFF
                                draw_text.text_style.font_size: 20.
                            }
                        }
                    }
                    thumb := Image{
                        width: Fill height: Fill
                        fit: ImageFit.CropToFill
                        visible: false
                        draw_bg +: {
                            radius: uniform(16.0)
                            pixel: fn() {
                                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                                sdf.box(0., 0., self.rect_size.x, self.rect_size.y, self.radius)
                                sdf.fill(self.get_color())
                                return sdf.result
                            }
                        }
                    }
                }
                View{
                    width: Fill height: Fill
                    flow: Down spacing: 2
                    padding: Inset{left: 12. right: 12. top: 10. bottom: 10.}
                    View{
                        width: Fill height: Fill
                        flow: Down spacing: 2
                        title := Label{
                            width: Fill
                            text: ""
                            flow: Right{wrap: true}
                            max_lines: 2
                            text_overflow: Ellipsis
                            draw_text.color: #x260B08
                            draw_text.text_style: theme.font_bold{font_size: 14.}
                        }
                        alias := Label{
                            visible: false
                            width: Fill
                            text: ""
                            flow: Right{wrap: true}
                            max_lines: 1
                            text_overflow: Ellipsis
                            draw_text.color: #x6B4A3F
                            draw_text.text_style.font_size: 12.
                        }
                        subtitle := Label{
                            width: Fill
                            text: ""
                            flow: Right{wrap: true}
                            max_lines: 2
                            text_overflow: Ellipsis
                            draw_text.color: #x6B4A3F
                            draw_text.text_style.font_size: 12.
                        }
                    }
                    action := Label{
                        width: Fill
                        text: "Use"
                        flow: Right{wrap: false}
                        max_lines: 1
                        draw_text.color: #x9A0E10
                        draw_text.text_style: theme.font_bold{font_size: 14.}
                    }
                }
            }
            edge := RoundedView{
                width: Fill height: Fill
                draw_bg.color: #x00000000
                draw_bg.border_radius: 16.
                draw_bg.border_size: 1.
                draw_bg.border_color: #xD8C7BD
            }
        }
    }


    // The item form's picker: its own scrolling viewport (height set in
    // draw_walk), so only the rows on screen draw — the shelf has ~1,400
    // dishes. A page-height list draws every row, which is how the old shelf
    // decoded a whole folder of photos in one frame and froze the app.
    // The item form's category picker: same rows and viewport as the
    // item picker.
    // One "type or pick" row: Labels on a clear RoundedView (Button does not
    // draw child widgets — empty pills). The list Item / ItemSel background is
    // the resting / selected face under the labels; hover/down from a clear
    // hit Button on top.
    let SuggestRowView = RoundedView{
        cursor: MouseCursor.Hand
        width: Fill height: Fit
        padding: Inset{left: 14. right: 14. top: 12. bottom: 12.}
        flow: Right spacing: 10
        align: Align{y: 0.5}
        draw_bg.color: #xffffff00
        draw_bg.border_radius: 10.
        draw_bg.border_size: 0.
        title := Label{
            width: Fill
            text: ""
            flow: Right{wrap: true}
            draw_text.color: #x260B08
            draw_text.text_style.font_size: 15.
        }
        subtitle := Label{
            width: Fit
            text: ""
            flow: Right{wrap: true}
            draw_text.color: #x6B4A3F
            draw_text.text_style.font_size: 13.
        }
        action := Label{
            width: Fit
            text: "Use"
            draw_text.color: #x9A0E10
            draw_text.text_style.font_size: 13.
        }
    }
    // Transparent hit face over SuggestRowView — hover / down wash only.
    let SuggestRowHit = Button{
        width: Fill height: Fill
        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        grab_key_focus: false
        reset_hover_on_click: true
        text: ""
        label_walk: Walk{width: 0. height: 0.}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xffffff00
            color_hover: #xFBEDE4CC
            color_down: #xEFD2BCCC
            color_focus: #xffffff00
            color_2: #xffffff00
            color_2_hover: #xFBEDE4CC
            color_2_down: #xEFD2BCCC
            color_2_focus: #xffffff00
            border_radius: 10.
            border_size: 0.
        }
    }
    // ˅ / ˄ on every control that opens a pick list (ComboField in
    // widgets/pick_lists.rs): drawn after the control, at its right edge,
    // from the list's own open flag — never a stale "Done" face. A white
    // under-stroke keeps the mark visible on a hovered (dark) button.
    mod.widgets.ComboFieldBase = #(ComboField::register_widget(vm))
    mod.widgets.ComboField = set_type_default() do mod.widgets.ComboFieldBase{
        width: Fill height: Fit
        flow: Overlay
        draw_closed +: {
            mark_color: uniform(#x260B08)
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                let c = self.rect_size * vec2(0.5, 0.5)
                sdf.move_to(c.x - 6.0, c.y - 3.0)
                sdf.line_to(c.x, c.y + 3.0)
                sdf.line_to(c.x + 6.0, c.y - 3.0)
                sdf.stroke_keep(#xFFFFFFB0, 5.0)
                sdf.stroke(self.mark_color, 2.2)
                return sdf.result
            }
        }
        draw_open +: {
            mark_color: uniform(#x260B08)
            pixel: fn() {
                let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                let c = self.rect_size * vec2(0.5, 0.5)
                sdf.move_to(c.x - 6.0, c.y + 3.0)
                sdf.line_to(c.x, c.y - 3.0)
                sdf.line_to(c.x + 6.0, c.y + 3.0)
                sdf.stroke_keep(#xFFFFFFB0, 5.0)
                sdf.stroke(self.mark_color, 2.2)
                return sdf.result
            }
        }
    }
    mod.widgets.SuggestListBase = #(SuggestList::register_widget(vm))
    mod.widgets.SuggestList = set_type_default() do mod.widgets.SuggestListBase{
        width: Fill height: Fit
        // Capped viewport (not expand-to-content): mouse press-drag scrolls
        // the list when there is no wheel (page still owns full-height lists).
        list := PortalList{
            width: Fill height: Fill
            spacing: 6
            drag_scrolling: true
            mouse_drag_scrolling: true
            scroll_bar: ScrollBar{bar_size: 6.}
            // The row's own background is its wash. Fill washes drawn before
            // the row in a Fit Overlay got the height used so far (zero), so
            // rows showed no card and could collapse while the list moved.
            // A selected row uses ItemSel. Right margin: the bar's lane.
            Item := RoundedView{
                width: Fill height: Fit
                margin: Inset{right: 8.}
                flow: Overlay
                texture_caching: false
                draw_bg.color: #xffffff
                draw_bg.border_radius: 10.
                draw_bg.border_size: 1.
                draw_bg.border_color: #xE3D3C8
                row := SuggestRowView{}
                // After the row: a Fill layer takes the row's height.
                hit := SuggestRowHit{}
            }
            ItemSel := RoundedView{
                width: Fill height: Fit
                margin: Inset{right: 8.}
                flow: Overlay
                texture_caching: false
                draw_bg.color: #xF6E3D3
                draw_bg.border_radius: 10.
                draw_bg.border_size: 1.
                draw_bg.border_color: #xE3D3C8
                row := SuggestRowView{}
                hit := SuggestRowHit{}
            }
        }
    }
    // Kitchen station row: drawn box + ✓ (Noto has ✓; ☐ was missing → tofu).
    // ↑↓ swap print order.
    let StationPrioBtn = Button{
        width: 36 height: 36
        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
        align: Align{x: 0.5 y: 0.5}
        grab_key_focus: false
        reset_hover_on_click: true
        text: ""
        label_walk: Walk{width: Fit height: Fit}
        icon_walk: Walk{width: 0. height: 0.}
        draw_bg +: {
            color: #xF7EFE8
            color_hover: #xF4E8E0
            color_down: #xE8D6CA
            color_focus: #xF7EFE8
            color_2: #xF7EFE8
            color_2_hover: #xF4E8E0
            color_2_down: #xE8D6CA
            color_2_focus: #xF7EFE8
            border_radius: 8.
            border_size: 0.
        }
        draw_text +: {
            color: #x8A5A48
            color_hover: #x8A5A48
            color_down: #x8A5A48
            color_focus: #x8A5A48
            ink_centered: true
            text_style +: {font_size: 16.}
        }
    }
    // Whole row toggles the checkbox (finger_up on `row`); ↑↓ stay their own
    // hits so priority reorder is not swallowed by the check action.
    let StationCheckRow = RoundedView{
        cursor: MouseCursor.Hand
        width: Fill height: Fit
        padding: Inset{left: 8. right: 8. top: 10. bottom: 10.}
        flow: Right spacing: 8
        align: Align{y: 0.5}
        draw_bg.color: #xffffff
        draw_bg.border_radius: 10.
        draw_bg.border_size: 1.
        draw_bg.border_color: #xE3D3C8
        // Drawn checkbox — never depends on a missing Private-Use / ballot glyph.
        View{
            width: 22 height: 22
            flow: Overlay
            align: Align{x: 0.5 y: 0.5}
            check_off := RoundedView{
                width: 18 height: 18
                draw_bg.color: #xffffff
                draw_bg.border_radius: 3.
                draw_bg.border_size: 1.5
                draw_bg.border_color: #x8A5A48
            }
            check_on := RoundedView{
                width: 18 height: 18
                visible: false
                flow: Overlay
                align: Align{x: 0.5 y: 0.5}
                draw_bg.color: #x9A0E10
                draw_bg.border_radius: 3.
                draw_bg.border_size: 0.
                Label{
                    text: "\u{2713}"
                    draw_text.color: #xffffff
                    draw_text.text_style.font_size: 12.
                }
            }
        }
        prio := Label{
            width: Fit
            text: ""
            draw_text.color: #x8A5A48
            draw_text.text_style.font_size: 13.
        }
        title := Label{
            width: Fill
            text: ""
            flow: Right{wrap: true}
            draw_text.color: #x260B08
            draw_text.text_style.font_size: 15.
        }
        subtitle := Label{
            width: Fit
            text: ""
            flow: Right{wrap: true}
            draw_text.color: #x6B4A3F
            draw_text.text_style.font_size: 13.
        }
        prio_up := StationPrioBtn{text: "\u{2191}"}
        prio_down := StationPrioBtn{text: "\u{2193}"}
    }
    // Floating dropdown (popup.rs): PopupAnchor marks the field (last child
    // of its flow: Overlay box, Fill × Fill); AnchoredPopup at the window
    // root draws `content` under it every frame while the app state has
    // that list open. Never a Modal: no focus juggling, no backdrop that
    // outlives the state, and it follows the field when the page scrolls.
    mod.widgets.PopupAnchorBase = #(PopupAnchor::register_widget(vm))
    mod.widgets.PopupAnchor = set_type_default() do mod.widgets.PopupAnchorBase{
        width: Fill height: Fill
    }
    mod.widgets.AnchoredPopupBase = #(AnchoredPopup::register_widget(vm))
    // `content` is Fill×Fill inside a Fixed walk from AnchoredPopup::draw_walk
    // so draw_bg paints a solid opaque card over the page (Fit left the Floor
    // showing through between SuggestList rows).
    mod.widgets.AnchoredPopup = set_type_default() do mod.widgets.AnchoredPopupBase{
        content := RoundedView{
            width: Fill height: Fill
            padding: Inset{left: 6. right: 6. top: 6. bottom: 6.}
            flow: Down
            draw_bg.color: #xFFF8F3
            draw_bg.border_radius: 12.
            draw_bg.border_size: 1.
            draw_bg.border_color: #xE3D3C8
        }
    }
    // Copy / Select all menu (selection_menu.rs): floats at the pointer on
    // the overlay, open state in AppState::sel_menu. Never a Modal (same
    // reason as AnchoredPopup). Rows never take key focus, so the block whose
    // selection Copy reads keeps it.
    mod.widgets.SelectionMenuBase = #(SelectionMenu::register_widget(vm))
    mod.widgets.SelectionMenu = set_type_default() do mod.widgets.SelectionMenuBase{
        content := RoundedView{
            width: Fill height: Fit
            padding: Inset{left: 6. right: 6. top: 6. bottom: 6.}
            flow: Down spacing: 4
            draw_bg.color: #xFFF8F3
            draw_bg.border_radius: 12.
            draw_bg.border_size: 1.
            draw_bg.border_color: #xE3D3C8
        }
    }
    mod.widgets.StationCheckListBase = #(StationCheckList::register_widget(vm))
    mod.widgets.StationCheckList = set_type_default() do mod.widgets.StationCheckListBase{
        width: Fill height: Fit
        // Capped checklist (printers / Kitchen / Team stations): touch fling +
        // mouse press-drag (wheel still chains to page at the edges).
        list := PortalList{
            width: Fill height: Fill
            spacing: 6
            drag_scrolling: true
            mouse_drag_scrolling: true
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: true
            scroll_bar: ScrollBar{bar_size: 6.}
            Item := View{
                width: Fill height: Fit
                texture_caching: false
                row := StationCheckRow{}
            }
            // No printer saved yet: the list's one row is this button
            // (opens the Printers sheet — `FIND_PRINTERS_ROW`).
            FindItem := View{
                width: Fill height: Fit
                texture_caching: false
                padding: Inset{top: 2. bottom: 2.}
                find_printers_row := StackSecondaryBtn{text: "Find printers"}
            }
        }
    }

    // A report on screen (day close, books, …): headings, "label  value"
    // rows with the value at the right, and plain lines — in a white card,
    // never one run-on paragraph. Fed with the same text that prints.
    mod.widgets.ReportTextBase = #(ReportText::register_widget(vm))
    mod.widgets.ReportText = set_type_default() do mod.widgets.ReportTextBase{
        width: Fill height: Fit
        card := RoundedView{
            width: Fill height: Fit
            padding: Inset{left: 16. right: 16. top: 6. bottom: 12.}
            draw_bg.color: #xffffff
            draw_bg.border_radius: 16.
            draw_bg.border_size: 1.
            draw_bg.border_color: #xE3D3C8
            list := PortalList{
                width: Fill height: Fill
                spacing: 0
                drag_scrolling: false
                bounce_at_start: false
                bounce_at_end: false
                capture_overload: false
                scroll_bar: ScrollBar{bar_size: 0.}
                Head := View{
                    width: Fill height: Fit
                    padding: Inset{top: 14. bottom: 4.}
                    head := WrapLabel{
                        body: ""
                        margin: Inset{right: 8.}
                        font_color: #x9A0E10
                        font_size: 14.
                    }
                }
                Kv := View{
                    width: Fill height: Fit
                    row := View{
                        width: Fill height: Fit
                        padding: Inset{top: 5. bottom: 5.}
                        flow: Right spacing: 8
                        align: Align{y: 0.5}
                        k := WrapLabel{
                            width: Fill
                            body: ""
                            font_color: #x6B4A3F
                            font_size: 14.
                        }
                        v := WrapLabel{
                            width: Fit
                            body: ""
                            font_color: #x260B08
                            font_size: 15.
                        }
                        // Per-figure eye for money values (same rules as Books).
                        eye := EyeIconBtn{visible: false}
                    }
                }
                // Right-to-left languages: the label at the right, its
                // value at the left. Text set right-aligned overruns its box
                // by a few px, so the labels keep a margin at the right.
                KvRtl := View{
                    width: Fill height: Fit
                    row := View{
                        width: Fill height: Fit
                        padding: Inset{top: 5. bottom: 5.}
                        flow: Right spacing: 8
                        align: Align{y: 0.5}
                        eye := EyeIconBtn{visible: false}
                        v := WrapLabel{
                            width: Fit
                            body: ""
                            font_color: #x260B08
                            font_size: 15.
                        }
                        k := WrapLabel{
                            width: Fill
                            body: ""
                            margin: Inset{right: 8.}
                            font_color: #x6B4A3F
                            font_size: 14.
                        }
                    }
                }
                // A value too wide to sit beside its label: the label
                // above, the value under it, both wrapping at the row's
                // width. Makepad has no flex-shrink — the Fit value kept its
                // width and the Fill label got what was left, a letter per
                // line (`kv_stacks` picks this row; DEV.md bug 7j).
                KvStack := View{
                    width: Fill height: Fit
                    row := View{
                        width: Fill height: Fit
                        padding: Inset{top: 5. bottom: 5.}
                        flow: Down spacing: 2
                        k := WrapLabel{
                            body: ""
                            margin: Inset{right: 8.}
                            font_color: #x6B4A3F
                            font_size: 14.
                        }
                        vrow := View{
                            width: Fill height: Fit
                            flow: Right spacing: 8
                            align: Align{y: 0.5}
                            v := WrapLabel{
                                width: Fill
                                body: ""
                                margin: Inset{right: 8.}
                                font_color: #x260B08
                                font_size: 15.
                            }
                            eye := EyeIconBtn{visible: false}
                        }
                    }
                }
                KvStackRtl := View{
                    width: Fill height: Fit
                    row := View{
                        width: Fill height: Fit
                        padding: Inset{top: 5. bottom: 5.}
                        flow: Down spacing: 2
                        k := WrapLabel{
                            body: ""
                            margin: Inset{right: 8.}
                            font_color: #x6B4A3F
                            font_size: 14.
                        }
                        vrow := View{
                            width: Fill height: Fit
                            flow: Right spacing: 8
                            align: Align{y: 0.5}
                            eye := EyeIconBtn{visible: false}
                            v := WrapLabel{
                                width: Fill
                                body: ""
                                margin: Inset{right: 8.}
                                font_color: #x260B08
                                font_size: 15.
                            }
                        }
                    }
                }
                Line := View{
                    width: Fill height: Fit
                    // `row` hit target — same as Kv (tap / drag-reorder).
                    row := View{
                        width: Fill height: Fit
                        padding: Inset{top: 4. bottom: 4.}
                        cursor: MouseCursor.Hand
                        line := WrapLabel{
                            body: ""
                            margin: Inset{right: 8.}
                            font_color: #x260B08
                            font_size: 14.
                        }
                    }
                }
                Sub := View{
                    width: Fill height: Fit
                    padding: Inset{left: 12. top: 3. bottom: 3.}
                    line := WrapLabel{
                        body: ""
                        margin: Inset{right: 8.}
                        font_color: #x3A2C26
                        font_size: 13.
                    }
                }
                // Print `\t` columns (bill Item|Qty|Price|Amount, Date|Table):
                // first cell Fill (wraps); Qty/Price/Amount are Fixed so every
                // row shares the same gutters — Fit resized per value and
                // drifted under the wrong header on phone bills. Values wrap
                // inside their slot when a long amount needs it.
                Cols := View{
                    width: Fill height: Fit
                    padding: Inset{top: 4. bottom: 4.}
                    flow: Right spacing: 14
                    align: Align{y: 0.0}
                    c0 := WrapLabel{
                        width: Fill
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                    c1 := WrapLabel{
                        width: Fixed(44.)
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                    c2 := WrapLabel{
                        width: Fixed(96.)
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                    c3 := WrapLabel{
                        width: Fixed(96.)
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                }
                ColsRtl := View{
                    width: Fill height: Fit
                    padding: Inset{top: 4. bottom: 4.}
                    flow: Right spacing: 14
                    align: Align{y: 0.0}
                    c3 := WrapLabel{
                        width: Fixed(96.)
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                    c2 := WrapLabel{
                        width: Fixed(96.)
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                    c1 := WrapLabel{
                        width: Fixed(44.)
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                    c0 := WrapLabel{
                        width: Fill
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                }
                // The same row on a phone: the name on its own line, the numbers
                // under it. Side by side, the three Fixed slots (44 + 96 + 96
                // and their gaps) leave the name a few px at 360 — it wrapped
                // one letter per line and the bill showed no dish names
                // (2026-11-21). `cols_stack` in report_sidebar.rs picks this.
                ColsNarrow := View{
                    width: Fill height: Fit
                    padding: Inset{top: 4. bottom: 4.}
                    flow: Down spacing: 2
                    c0 := WrapLabel{
                        width: Fill
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                    View{
                        width: Fill height: Fit
                        flow: Right spacing: 14
                        align: Align{x: 1.0 y: 0.0}
                        c1 := WrapLabel{
                            width: Fixed(44.)
                            body: ""
                            flow: Right{wrap: true}
                            font_color: #x260B08
                            font_size: 14.
                        }
                        c2 := WrapLabel{
                            width: Fixed(96.)
                            body: ""
                            flow: Right{wrap: true}
                            font_color: #x260B08
                            font_size: 14.
                        }
                        c3 := WrapLabel{
                            width: Fixed(96.)
                            body: ""
                            flow: Right{wrap: true}
                            font_color: #x260B08
                            font_size: 14.
                        }
                    }
                }
                ColsNarrowRtl := View{
                    width: Fill height: Fit
                    padding: Inset{top: 4. bottom: 4.}
                    flow: Down spacing: 2
                    c0 := WrapLabel{
                        width: Fill
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                    View{
                        width: Fill height: Fit
                        flow: Right spacing: 14
                        align: Align{x: 0.0 y: 0.0}
                        c3 := WrapLabel{
                            width: Fixed(96.)
                            body: ""
                            flow: Right{wrap: true}
                            font_color: #x260B08
                            font_size: 14.
                        }
                        c2 := WrapLabel{
                            width: Fixed(96.)
                            body: ""
                            flow: Right{wrap: true}
                            font_color: #x260B08
                            font_size: 14.
                        }
                        c1 := WrapLabel{
                            width: Fixed(44.)
                            body: ""
                            flow: Right{wrap: true}
                            font_color: #x260B08
                            font_size: 14.
                        }
                    }
                }
                // A two-cell meta row ("Bill No.:" | "Cashier: Owner") on a phone:
                // one under the other, each the full width — in the 96 px
                // Amount slot the second cell broke after every word.
                ColsNarrowPair := View{
                    width: Fill height: Fit
                    padding: Inset{top: 4. bottom: 4.}
                    flow: Down spacing: 2
                    c0 := WrapLabel{
                        width: Fill
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                    c3 := WrapLabel{
                        width: Fill
                        body: ""
                        flow: Right{wrap: true}
                        font_color: #x260B08
                        font_size: 14.
                    }
                }
                Gap := View{
                    width: Fill height: 10
                }
            }
        }
    }

    // Kitchen-slip preview. A tab is a real column: the header "Qty." and
    // the counts share one fixed right-hand box. This is not a report, so
    // a table code is never an amount and "Qty." is never a heading.
    mod.widgets.KotSlipPreviewBase = #(KotSlipPreview::register_widget(vm))
    mod.widgets.KotSlipPreview = set_type_default() do mod.widgets.KotSlipPreviewBase{
        width: Fill height: Fit
        card := RoundedView{
            width: Fill height: Fit
            // Down: side by side, the picture and the zero-height list split
            // the width and the print picture drew squeezed into half the
            // card (owner report 2026-11-15). The preview is the print.
            flow: Down
            padding: 0.
            draw_bg.color: #ffffff
            draw_bg.border_radius: 16.
            draw_bg.border_size: 1.
            draw_bg.border_color: #xE3D3C8
            slip := Image{
                width: Fill
                height: Fit
                fit: ImageFit.Stretch
            }
            // Zero height keeps it off screen (PortalList has no `visible`).
            list := PortalList{
                width: Fill height: 0.
                spacing: 0
                drag_scrolling: false
                bounce_at_start: false
                bounce_at_end: false
                capture_overload: false
                scroll_bar: ScrollBar{bar_size: 0.}
                Line := View{
                    width: Fill height: Fit
                    line := WrapLabel{
                        body: ""
                        margin: Inset{right: 8.}
                        font_color: #x260B08
                        font_size: 14.
                    }
                }
                Qty := View{
                    width: Fill height: Fit
                    padding: Inset{top: 2. bottom: 2.}
                    flow: Right spacing: 8
                    align: Align{y: 0.5}
                    k := WrapLabel{
                        width: Fill
                        body: ""
                        font_color: #x260B08
                        font_size: 14.
                    }
                    v := WrapLabel{
                        width: 80
                        body: ""
                        font_color: #x260B08
                        font_size: 15.
                    }
                }
                QtyRtl := View{
                    width: Fill height: Fit
                    padding: Inset{top: 2. bottom: 2.}
                    flow: Right spacing: 8
                    align: Align{y: 0.5}
                    v := WrapLabel{
                        width: 80
                        body: ""
                        font_color: #x260B08
                        font_size: 15.
                    }
                    k := WrapLabel{
                        width: Fill
                        body: ""
                        font_color: #x260B08
                        font_size: 14.
                    }
                }
                Gap := View{
                    width: Fill height: 8
                }
            }
        }
    }

    // One stock item: name and kind, what is on hand, and a Low mark.
    let StockRowView = RoundedView{
        cursor: MouseCursor.Hand
        width: Fill height: Fit
        padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
        flow: Right spacing: 12
        align: Align{y: 0.5}
        draw_bg.color: #xffffff
        draw_bg.border_radius: 12.
        draw_bg.border_size: 1.
        draw_bg.border_color: #xE3D3C8
        View{
            width: Fill height: Fit
            flow: Down spacing: 2
            stock_name := Label{
                width: Fill
                text: ""
                draw_text.color: #x260B08
                draw_text.text_style.font_size: 15.
            }
            stock_kind := Label{
                width: Fill
                text: ""
                draw_text.color: #x8A6A5C
                draw_text.text_style.font_size: 12.
            }
        }
        stock_low := RoundedView{
            visible: false
            width: Fit height: Fit
            padding: Inset{left: 8. right: 8. top: 3. bottom: 3.}
            draw_bg.color: #xFBE3D3
            draw_bg.border_radius: 8.
            stock_low_text := Label{
                text: "Low"
                draw_text.color: #x9A0E10
                draw_text.text_style.font_size: 12.
            }
        }
        stock_qty := Label{
            width: Fit
            text: ""
            draw_text.color: #x260B08
            draw_text.text_style.font_size: 16.
        }
    }
    mod.widgets.StockListBase = #(StockList::register_widget(vm))
    mod.widgets.StockList = set_type_default() do mod.widgets.StockListBase{
        width: Fill height: Fit
        list := PortalList{
            width: Fill height: Fill
            spacing: 6
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                texture_caching: false
                row := StockRowView{}
            }
        }
    }

    // Expense paid in several ways: one row per way (method chips, amount,
    // remove). A blank amount takes what is left.
    mod.widgets.PartsListBase = #(PartsList::register_widget(vm))
    mod.widgets.PartsList = set_type_default() do mod.widgets.PartsListBase{
        width: Fill height: Fit
        list := PortalList{
            width: Fill height: Fill
            spacing: 6
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                flow: Down spacing: 6
                texture_caching: false
                // Four SegBtns at Fill share become circles on phone — scroll.
                part_methods_scroll := FormScrollX{
                    scroll_bars: mod.widgets.ScrollBars {
                        show_scroll_x: true show_scroll_y: false
                        scroll_bar_x: mod.widgets.ScrollBar{
                            drag_scrolling: true
                            mouse_capture_overload: true
                            axis_lock: true
                            bounce_at_start: false
                            bounce_at_end: false
                            bar_size: 6.
                            min_handle_size: 24.
                            draw_bg +: {
                                size: 4. border_radius: 2.
                                color: #xC9AFA2
                                color_hover: #x9A0E10
                                color_drag: #x69090C
                            }
                        }
                    }
                    part_chip_strip := View{
                        width: Fit height: Fit
                        flow: Right spacing: 4
                        View{width: Fixed(76.) height: Fit flow: Overlay
                            part_cash := SegBtn{text: "Cash"}
                            part_cash_on := SegBtnOn{text: "Cash" visible: false}
                        }
                        View{width: Fixed(76.) height: Fit flow: Overlay
                            part_upi := SegBtn{text: "UPI"}
                            part_upi_on := SegBtnOn{text: "UPI" visible: false}
                        }
                        View{width: Fixed(76.) height: Fit flow: Overlay
                            part_card := SegBtn{text: "Card"}
                            part_card_on := SegBtnOn{text: "Card" visible: false}
                        }
                        View{width: Fixed(76.) height: Fit flow: Overlay
                            part_bank := SegBtn{text: "Bank"}
                            part_bank_on := SegBtnOn{text: "Bank" visible: false}
                        }
                    }
                }
                View{
                    width: Fill height: Fit
                    flow: Right spacing: 8
                    align: Align{y: 0.5}
                    part_amount := FieldInput{
                        empty_text: "Rest"
                        float_caption: false
                    }
                    part_remove := CloseIconBtn{
                    width: 40 height: 40
                    draw_bg +: {
                        mark_color: #x69090C
                        color: #xffffff
                        color_hover: #xFBE3D3
                        color_down: #xEFD2BC
                        color_focus: #xffffff
                        color_2: #xffffff
                        color_2_hover: #xFBE3D3
                        color_2_down: #xEFD2BC
                        color_2_focus: #xffffff
                        border_color: #xD8BBA6
                        border_radius: 10.
                        border_size: 1.
                    }
                    }
                }
            }
        }
    }

    mod.widgets.CategoryPickListBase = #(CategoryPickList::register_widget(vm))
    mod.widgets.CategoryPickList = set_type_default() do mod.widgets.CategoryPickListBase{
        width: Fill height: Fit
        margin: Inset{top: 8. bottom: 4.}
        // Capped viewport (DISH_PICK_MAX_HEIGHT) — mouse press-drag when no wheel.
        list := PortalList{
            width: Fill height: Fill
            spacing: 12
            drag_scrolling: true
            mouse_drag_scrolling: true
            scroll_bar: ScrollBar{bar_size: 6.}
            Item := View{
                width: Fill height: Fit
                flow: Right spacing: 20
                padding: Inset{right: 14.}
                texture_caching: false
                c0 := PickCard{}
                c1 := PickCard{}
                c2 := PickCard{}
                c3 := PickCard{}
                c4 := PickCard{}
                c5 := PickCard{}
            }
        }
    }

    mod.widgets.DishPickListBase = #(DishPickList::register_widget(vm))
    mod.widgets.DishPickList = set_type_default() do mod.widgets.DishPickListBase{
        width: Fill height: Fit
        margin: Inset{top: 8. bottom: 4.}
        // Capped viewport (DISH_PICK_MAX_HEIGHT) — mouse press-drag when no wheel.
        list := PortalList{
            width: Fill height: Fill
            spacing: 12
            drag_scrolling: true
            mouse_drag_scrolling: true
            scroll_bar: ScrollBar{bar_size: 6.}
            Item := View{
                width: Fill height: Fit
                flow: Right spacing: 20
                padding: Inset{right: 14.}
                texture_caching: false
                c0 := PickCard{}
                c1 := PickCard{}
                c2 := PickCard{}
                c3 := PickCard{}
                c4 := PickCard{}
                c5 := PickCard{}
            }
        }
    }

    // Food photos grid tile: the photo over its name. The whole tile taps.
    // Fixed height — must match FOOD_ROW_H in widgets/pick_lists.rs.
    let FoodTile = View{
        width: Fill height: 176
        tile := View{
            cursor: MouseCursor.Hand
            width: Fill height: 176
            flow: Down spacing: 4
            View{
                width: Fill height: 120
                flow: Overlay
                RoundedView{
                    width: Fill height: Fill
                    align: Align{x: 0.5 y: 0.5}
                    draw_bg.color: #xB43A12
                    draw_bg.color_2: #x69090C
                    draw_bg.border_radius: 12.
                    thumb_initials := Label{
                        width: Fit height: Fit
                        text: ""
                        draw_text.color: #xFFFFFF
                        draw_text.text_style.font_size: 18.
                    }
                }
                thumb := Image{
                    width: Fill height: Fill
                    fit: ImageFit.CropToFill
                    visible: false
                    draw_bg +: {
                        radius: uniform(12.0)
                        pixel: fn() {
                            let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                            sdf.box(0., 0., self.rect_size.x, self.rect_size.y, self.radius)
                            sdf.fill(self.get_color())
                            return sdf.result
                        }
                    }
                }
            }
            title := Label{
                width: Fill
                text: ""
                flow: Right{wrap: true}
                max_lines: 2
                text_overflow: Ellipsis
                draw_text.color: #x260B08
                draw_text.text_style.font_size: 12.
            }
        }
    }

    mod.widgets.FoodPhotoGridBase = #(FoodPhotoGrid::register_widget(vm))
    mod.widgets.FoodPhotoGrid = set_type_default() do mod.widgets.FoodPhotoGridBase{
        width: Fill height: Fit
        margin: Inset{top: 4. bottom: 4.}
        list := PortalList{
            width: Fill height: Fill
            spacing: 10
            drag_scrolling: true
            mouse_drag_scrolling: true
            scroll_bar: ScrollBar{bar_size: 6.}
            Item := View{
                width: Fill height: Fit
                flow: Right spacing: 10
                padding: Inset{right: 14.}
                texture_caching: false
                c0 := FoodTile{}
                c1 := FoodTile{}
                c2 := FoodTile{}
                c3 := FoodTile{}
                c4 := FoodTile{}
                c5 := FoodTile{}
            }
        }
    }

    mod.widgets.CategoryListBase = #(CategoryList::register_widget(vm))
    mod.widgets.CategoryList = set_type_default() do mod.widgets.CategoryListBase{
        width: Fill height: Fit
        list := PortalList{
            width: Fill height: Fill
            spacing: 6
            drag_scrolling: false
            bounce_at_start: false
            bounce_at_end: false
            capture_overload: false
            scroll_bar: ScrollBar{bar_size: 0.}
            Item := View{
                width: Fill height: Fit
                padding: Inset{bottom: 10.}
                texture_caching: false
                CategoryRow{}
            }
        }
    }

    startup() do #(App::script_component(vm)){
        ui: Root{
            main_window := Window{
                // Startup renames it to `store::APP_LABEL` (restore_window_geom).
                window.title: "Khaynjo"
                // First-run desktop default (not a phone frame). Later launches
                // restore last size/position from window_geom.json in App code.
                // Layout content still never goes below 360 css px (app_shell).
                window.inner_size: vec2(1024, 768)
                pass.clear_color: #xF9F4F0
                caption_bar +: {
                    draw_bg.color: #x9A0E10
                    // Left cluster in the title bar: size · app name (not over content).
                    caption_label: View{
                        width: Fill height: Fill
                        flow: Right
                        align: Align{x: 0.0 y: 0.5}
                        padding: Inset{left: 10. right: 10.}
                        spacing: 8
                        dev_size_badge := View{
                            width: Fit height: Fit
                            align: Align{y: 0.5}
                            dev_size_label := Label{
                                width: Fit height: Fit
                                text: "—"
                                draw_text.color: #xfe8357
                                draw_text.text_style.font_size: 11.
                            }
                        }
                        label := Label{
                            text: "Khaynjo"
                            draw_text.color: #xffffff
                        }
                    }
                }
                body +: {
                    width: Fill height: Fill
                    // body is Makepad's KeyboardView: it alone lifts the
                    // focused field above the soft keyboard from measured
                    // DidShow/DidHide and snaps to 0 on hide (DEV.md 6f).
                    // Overlay — app_callout must NOT be a Down sibling of
                    // app_hscroll or it steals half the window height.
                    flow: Overlay
                    // Min layout width 360 css px — the width of most Android
                    // phones. Narrower viewports scroll horizontally instead of
                    // crushing faces below that floor. It was 375 until
                    // 2026-11-21: on a 360 px phone every screen then sat
                    // 15 px off the right edge (toasts, the Order type pills
                    // and the bottom bar's › were cut).
                    app_hscroll := ScrollXView{
                        width: Fill height: Fill
                        app_shell := View{
                            width: Fill{min: 360.} height: Fill
                            // Wide (≥720): side rail. Narrow: bottom tabs. See apply_shell_layout.
                            flow: Right spacing: 0

                    // Tablet / desktop nav. More hub expanded into its destinations.
                    nav_rail := SolidView{
                        visible: false
                        width: 220 height: Fill
                        draw_bg.color: #x69090C
                        rail_scroll := ScrollYView{
                            width: Fill height: Fill
                            View{
                                width: Fill height: Fit
                                padding: Inset{left: 12. right: 12. top: 12. bottom: 12.}
                                flow: Down spacing: 6
                                View{
                                    width: Fill height: Fit
                                    flow: Right
                                    align: Align{x: 1.0 y: 0.5}
                                    rail_collapse_btn := RailToggleBtn{draw_bg.point: -1.0}
                                }
                                rail_books_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_books := TabBtn{text: "Books"}
                                    rail_books_on := TabBtnActive{text: "Books" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_books_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_sell_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_sell := TabBtn{text: "Order"}
                                    rail_sell_on := TabBtnActive{text: "Order" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_sell_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_buy_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_buy := TabBtn{text: "Buy"}
                                    rail_buy_on := TabBtnActive{text: "Buy" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_buy_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_rates_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_rates := TabBtn{text: "Menu"}
                                    rail_rates_on := TabBtnActive{text: "Menu" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_rates_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_ops_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_ops := TabBtn{text: "Floor"}
                                    rail_ops_on := TabBtnActive{text: "Floor" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_ops_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_cod_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_cod := TabBtn{text: "Kitchen"}
                                    rail_cod_on := TabBtnActive{text: "Kitchen" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_cod_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_sales_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_sales := TabBtn{text: "Sales"}
                                    rail_sales_on := TabBtnActive{text: "Sales" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_sales_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_day_close_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_day_close := TabBtn{text: "Day close"}
                                    rail_day_close_on := TabBtnActive{text: "Day close" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_day_close_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_reports_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_reports := TabBtn{text: "Reports"}
                                    rail_reports_on := TabBtnActive{text: "Reports" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_reports_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_inventory_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_inventory := TabBtn{text: "Stock"}
                                    rail_inventory_on := TabBtnActive{text: "Stock" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_inventory_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_branches_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_branches := TabBtn{text: "Branches"}
                                    rail_branches_on := TabBtnActive{text: "Branches" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_branches_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_credit_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_credit := TabBtn{text: "Parties"}
                                    rail_credit_on := TabBtnActive{text: "Parties" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_credit_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                // Team is Settings → Team (not a chrome peer).
                                rail_team_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_team := TabBtn{text: "Team"}
                                    rail_team_on := TabBtnActive{text: "Team" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_team_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_settings_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_settings := TabBtn{text: "Settings"}
                                    rail_settings_on := TabBtnActive{text: "Settings" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_settings_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_lock_slot := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_lock := TabBtn{text: "Lock"}
                                    rail_lock_on := TabBtnActive{text: "Lock" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_lock_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                // More slots: Settings sections are nav items too (2026-11-15).
                                rail_x14_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x14 := TabBtn{text: ""}
                                    rail_x14_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x14_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x15_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x15 := TabBtn{text: ""}
                                    rail_x15_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x15_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x16_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x16 := TabBtn{text: ""}
                                    rail_x16_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x16_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x17_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x17 := TabBtn{text: ""}
                                    rail_x17_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x17_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x18_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x18 := TabBtn{text: ""}
                                    rail_x18_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x18_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x19_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x19 := TabBtn{text: ""}
                                    rail_x19_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x19_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x20_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x20 := TabBtn{text: ""}
                                    rail_x20_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x20_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x21_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x21 := TabBtn{text: ""}
                                    rail_x21_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x21_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x22_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x22 := TabBtn{text: ""}
                                    rail_x22_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x22_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x23_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x23 := TabBtn{text: ""}
                                    rail_x23_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x23_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x24_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x24 := TabBtn{text: ""}
                                    rail_x24_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x24_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x25_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x25 := TabBtn{text: ""}
                                    rail_x25_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x25_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x26_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x26 := TabBtn{text: ""}
                                    rail_x26_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x26_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x27_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x27 := TabBtn{text: ""}
                                    rail_x27_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x27_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x28_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x28 := TabBtn{text: ""}
                                    rail_x28_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x28_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x29_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x29 := TabBtn{text: ""}
                                    rail_x29_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x29_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x30_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x30 := TabBtn{text: ""}
                                    rail_x30_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x30_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x31_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x31 := TabBtn{text: ""}
                                    rail_x31_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x31_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                                rail_x32_slot := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Overlay
                                    rail_x32 := TabBtn{text: ""}
                                    rail_x32_on := TabBtnActive{text: "" visible: false}
                                    View{
                                        width: Fit height: 40
                                        align: Align{x: 0.0 y: 0.5}
                                        padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                        rail_x32_icon := Image{
                                            width: 22 height: 22
                                            fit: ImageFit.Stretch
                                        }
                                    }
                                }
                            }
                        }
                    }
                    // Drag handle between rail and main (wider than the hairline for hit).
                    rail_divider := SolidView{
                        visible: false
                        width: 6 height: Fill
                        cursor: MouseCursor.ColResize
                        draw_bg.color: #x9A0E10
                    }
                    main_column := View{
                        width: Fill height: Fill
                        flow: Down spacing: 0
                        // One selection root for every screen (selection_menu.rs):
                        // Ctrl/Cmd+A selects every selectable block shown here.
                        selection_root: true

                    header := SolidView{
                        width: Fill height: Fit
                        padding: Inset{left: 16. right: 16. top: 12. bottom: 12.}
                        flow: Down spacing: 8
                        draw_bg.color: #x69090C

                        View{
                            width: Fill height: Fit
                            flow: Right spacing: 10
                            align: Align{y: 0.5}
                            rail_expand_btn := RailToggleBtn{visible: false}
                            // Elegant back — left of the shop mark; body "Back" buttons stay hidden.
                            // Drawn ‹ (not FA glyph): glyphs sit low in the 36×36 hit target.
                            header_back := Button{
                                width: 36 height: 36
                                visible: false
                                align: Center
                                padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                margin: Inset{left: 0. right: 2. top: 0. bottom: 0.}
                                text: ""
                                label_walk: Walk{width: 0. height: 0.}
                                icon_walk: Walk{width: 0. height: 0.}
                                draw_bg +: {
                                    point: uniform(-1.0)
                                    mark_color: uniform(#xffffff)
                                    color: #x00000000
                                    color_hover: #x9A0E10
                                    color_down: #x3D0507
                                    color_focus: #x00000000
                                    color_2: #x00000000
                                    color_2_hover: #x9A0E10
                                    color_2_down: #x3D0507
                                    color_2_focus: #x00000000
                                    border_color: #x00000000
                                    border_radius: 18.
                                    border_size: 0.
                                    pixel: fn() {
                                        let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                                        sdf.box(0., 0., self.rect_size.x, self.rect_size.y, self.border_radius)
                                        let fill = self.color
                                            .mix(self.color_hover, self.hover)
                                            .mix(self.color_down, self.down)
                                        sdf.fill(fill)
                                        let c = self.rect_size * vec2(0.5, 0.5)
                                        let w = 4.0 * self.point
                                        let h = 7.5
                                        sdf.move_to(c.x - w, c.y - h)
                                        sdf.line_to(c.x + w, c.y)
                                        sdf.line_to(c.x - w, c.y + h)
                                        sdf.stroke(self.mark_color, 2.4)
                                        return sdf.result
                                    }
                                }
                            }
                            brand_mark := Image{
                                // No DSL src — async bundled mark used to overwrite the shop logo after sync.
                                // sync_venue_brand loads the shop mark (or default) inline.
                                width: 36 height: 36
                                fit: ImageFit.Stretch
                            }
                            // Fill stack — Fit title+id beside the eye cropped
                            // "Khaynjo (2282(" on phone chrome.
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 2
                                brand_title := WrapLabel{
                                    // Light ink on chrome: a mark, not copy (a light band would hide it).
                                    selectable: false
                                    width: Fill
                                    body: "Khaynjo"
                                    font_color: #xffffff
                                    font_size: 18.
                                }
                                brand_server_id := WrapLabel{
                                    // Light ink on chrome: a mark, not copy (a light band would hide it).
                                    selectable: false
                                    width: Fill
                                    body: ""
                                    font_color: #xE8C4B0
                                    font_size: 11.
                                    visible: false
                                }
                                session_label := WrapLabel{
                                    // Light ink on chrome: a mark, not copy (a light band would hide it).
                                    selectable: false
                                    width: Fill
                                    body: "Sell"
                                    font_color: #xC4A18C
                                    font_size: 11.
                                }
                            }
                            // Screen eye/lock — was the body-top control; lives
                            // here in place of the old "Shop" word. Terracotta
                            // ink so the glyph reads on the maroon header.
                            amounts_eye := EyeIconBtn{
                                margin: Inset{left: 4. right: 0. top: 0. bottom: 0.}
                                draw_bg +: {
                                    color_hover: #x00000040
                                    color_down: #x00000055
                                    color_2_hover: #x00000040
                                    color_2_down: #x00000055
                                }
                                draw_text +: {
                                    color: #xfe8357
                                    color_hover: #xfe8357
                                    color_down: #xfe8357
                                    color_focus: #xfe8357
                                }
                            }
                        }
                    }

                    today_bar := SolidView{
                        width: Fill height: Fit
                        flow: Right
                        spacing: 8
                        align: Align{y: 0.5}
                        padding: Inset{left: 16. right: 12. top: 8. bottom: 8.}
                        draw_bg.color: #xEFD2BC
                        today_label := WrapLabel{
                            width: Fill
                            body: "Today: —"
                            font_color: #x260B08
                            font_size: 12.
                        }
                    }

                    body_stack := View{
                        width: Fill height: Fill
                        flow: Overlay
                        padding: 0.

                        device_setup_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: true

                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 16
                                padding: Inset{left: 22. right: 22. top: 16. bottom: 120.}

                                // The whole picture, at its own shape. It was a 96-high
                                // strip cropped to fill: 2:1 art in a slot four times as
                                // wide as high on a phone and thirteen times on a desk,
                                // so the logo and half the words were cut off (seen on the
                                // first Android capture, 2026-11-21). The cap keeps it a
                                // banner on a wide window instead of half the screen.
                                // Hidden with the band, shop card and language card
                                // while the server list is open, so the list is on
                                // screen without a scroll (`paint_server_pick_layer`).
                                setup_hero_wrap := View{
                                    width: Fill height: Fit
                                    align: Align{x: 0.5}
                                    setup_hero_banner := Image{
                                        width: Fill{max: 520.} height: Fit
                                        fit: ImageFit.Horizontal
                                        src: crate_resource("self:resources/brand/hero-banner.webp")
                                    }
                                }

                                setup_band := RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 12. right: 12. top: 8. bottom: 8.}
                                    flow: Right
                                    align: Align{y: 0.5}
                                    draw_bg.color: #x9A0E10
                                    draw_bg.border_radius: 10.
                                    View{
                                        width: Fill height: Fit
                                        device_setup_banner := WrapLabel{
                                    // Light ink on chrome: a mark, not copy (a light band would hide it).
                                    selectable: false
                                            body: "THIS DEVICE"
                                            font_color: #xffffff
                                            font_size: 10.
                                        }
                                    }
                                    h_local_badge := Label{
                                        text: "LOCAL"
                                        draw_text.color: #xF7B043
                                        draw_text.text_style.font_size: 10.
                                    }
                                }

                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 16. right: 16. top: 16. bottom: 16.}
                                    flow: Down spacing: 14
                                    draw_bg.color: #xF9F4F0
                                    draw_bg.border_radius: 16.

                                    setup_brand_card := RoundedView{
                                        width: Fill height: Fit
                                        padding: Inset{left: 14. right: 14. top: 14. bottom: 14.}
                                        flow: Down spacing: 8
                                        draw_bg.color: #xffffff
                                        draw_bg.border_radius: 12.
                                        draw_bg.border_size: 1.
                                        draw_bg.border_color: #xEFD2BC
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 12
                                            align: Align{y: 0.5}
                                            setup_brand_mark := Image{
                                                // No DSL src — async bundled mark used to overwrite the shop logo after sync.
                                // sync_venue_brand loads the shop mark (or default) inline.
                                                width: 64 height: 64
                                                fit: ImageFit.Stretch
                                                            }
                                            View{
                                                width: Fill height: Fit
                                                flow: Down spacing: 2
                                                setup_brand_title := WrapLabel{
                                                    width: Fill
                                                    body: "Your shop"
                                                    font_color: #x69090C
                                                    font_size: 18.
                                                }
                                                setup_brand_server_id := WrapLabel{
                                                    width: Fill
                                                    body: ""
                                                    font_color: #x6B4A3F
                                                    font_size: 11.
                                                    visible: false
                                                }
                                                device_use_question := WrapLabel{
                                                    width: Fill
                                                    body: ""
                                                    font_color: #x6B4A3F
                                                    font_size: 12.
                                                    visible: false
                                                }
                                            }
                                        }
                                    }

                                    setup_lang_card := RoundedView{
                                        width: Fill height: Fit
                                        padding: Inset{left: 10. right: 10. top: 8. bottom: 8.}
                                        flow: Down spacing: 8
                                        draw_bg.color: #xffffff
                                        draw_bg.border_radius: 12.
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{y: 0.5}
                                            // One header: invisible hits + ℹ (not three painted segments).
                                            setup_lang_hdr := AccordionHdrHitBtn{width: Fit text: "LANGUAGE"}
                                            setup_lang_help := InfoHelp{
                                                tip: "Follow this device’s language, or pick one yourself."
                                            }
                                            setup_lang_hdr_ext := AccordionHdrHitBtn{text: ""}
                                        }
                                        setup_lang_body := View{
                                            width: Fill height: Fit
                                            flow: Down spacing: 8
                                            visible: false
                                            ActionStack{
                                                View{
                                                    width: Fill height: Fit
                                                    flow: Overlay
                                                    lang_setup_platform := StackSecondaryBtn{text: "Device language"}
                                                    lang_setup_platform_on := StackPrimaryBtn{text: "Device language" visible: false}
                                                }
                                                View{
                                                    width: Fill height: Fit
                                                    flow: Overlay
                                                    lang_setup_user := StackSecondaryBtn{text: "Choose language"}
                                                    lang_setup_user_on := StackPrimaryBtn{text: "Choose language" visible: false}
                                                }
                                            }
                                            setup_lang_selected := WrapLabel{
                                                body: ""
                                                font_color: #x260B08
                                                font_size: 13.
                                                selectable: false
                                            }
                                            setup_lang_list := mod.widgets.LanguageList{}
                                        }
                                    }

                                    RoundedView{
                                        width: Fill height: Fit
                                        padding: Inset{left: 10. right: 10. top: 8. bottom: 8.}
                                        flow: Down spacing: 8
                                        draw_bg.color: #xffffff
                                        draw_bg.border_radius: 12.
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{y: 0.5}
                                            setup_role_hdr := AccordionHdrHitBtn{width: Fit text: "THIS DEVICE"}
                                            setup_device_help := InfoHelp{
                                                tip: "Server keeps the books here. Client pairs to a Server."
                                            }
                                            setup_role_hdr_ext := AccordionHdrHitBtn{text: ""}
                                        }
                                        setup_role_body := View{
                                            width: Fill height: Fit
                                            flow: Down spacing: 8
                                            visible: true
                                            device_role_actions := ActionStack{
                                                device_role_server := StackSecondaryBtn{text: "Server"}
                                                device_role_server_on := StackPrimaryBtn{text: "Server" visible: false}
                                                device_role_client := StackSecondaryBtn{text: "Client"}
                                                device_role_client_on := StackPrimaryBtn{text: "Client" visible: false}
                                                // First-run only (no Server yet): reuse Settings restore checks.
                                                device_role_restore := StackSecondaryBtn{text: "Restore backup"}
                                                // Reinstall / new device: sign in, pick the
                                                // account's shop, bring it back (cloud_restore.rs).
                                                device_role_cloud_restore := StackSecondaryBtn{text: "Restore from Khaynjo Cloud"}
                                            }
                                            // Once a Server exists: another shop on this install
                                            // (its own books). Quiet — opening the shop stays the
                                            // main action; this opens the server list.
                                            device_role_new_server := QuietFitBtn{text: "Create new server" visible: false}
                                            // A helper opens a shop's copy sent for setup help
                                            // (store_setup.rs): its own books, no bills, no cloud.
                                            device_role_setup_copy := QuietFitBtn{text: "Open a setup copy…"}
                                            // Busy: replace Server/Client with status + Cancel
                                            // (DEV.md 7b — never set_text on wrapping Stack* faces).
                                            device_role_busy_label := WrapLabel{
                                                visible: false
                                                body: "Opening client…"
                                                font_color: #x260B08
                                                font_size: 15.
                                            }
                                            device_role_cancel := QuietFitBtn{text: "Cancel" visible: false}
                                            // Servers on this install: open one, create another,
                                            // or remove one with that shop's Owner PIN. Shown by
                                            // Server when several exist, and by Create new server.
                                            // The list comes first: opening a shop is the everyday
                                            // action, creating one is rare.
                                            server_pick_section := View{
                                                width: Fill height: Fit
                                                flow: Down spacing: 12
                                                visible: false
                                                View{
                                                    width: Fill height: Fit
                                                    flow: Right spacing: 0
                                                    align: Align{y: 0.5}
                                                    server_pick_title := WrapLabel{
                                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                                        wrap_long: true beside: 38.
                                                        width: Fit
                                                        body: "Choose a server"
                                                        font_color: #x260B08
                                                        font_size: 14.
                                                    }
                                                    server_pick_help := InfoHelp{
                                                        tip: "Open an existing server, or create one for another business."
                                                    }
                                                }
                                                setup_server_list := mod.widgets.ServerList{}
                                                // Remove needs that shop's Owner PIN (vision §17) — not on Open.
                                                server_remove_pin := FieldInput{
                                                    empty_text: "Owner PIN to remove a server"
                                                    is_password: true
                                                }
                                                server_name_input := FieldInput{empty_text: "New server name (optional)"}
                                                server_create_new := NavBtn{text: "Create new server"}
                                                server_pick_cancel := BackBtn{text: "Back"}
                                            }
                                            // Restore from Khaynjo Cloud: sign in before any
                                            // shop exists, list the account's shops, pick one.
                                            cloud_restore_section := View{
                                                width: Fill height: Fit
                                                flow: Down spacing: 10
                                                visible: false
                                                View{
                                                    width: Fill height: Fit
                                                    flow: Right spacing: 0
                                                    align: Align{y: 0.5}
                                                    cloud_restore_title := WrapLabel{
                                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                                        wrap_long: true beside: 38.
                                                        width: Fit
                                                        body: "Restore a shop from Khaynjo Cloud"
                                                        font_color: #x260B08
                                                        font_size: 14.
                                                    }
                                                    cloud_restore_help := InfoHelp{
                                                        tip: "Sign in with the account the shop was linked to, then pick the shop."
                                                    }
                                                }
                                                cloud_restore_sign_in_box := View{
                                                    width: Fill height: Fit
                                                    flow: Down spacing: 8
                                                    cloud_restore_email := FieldInput{empty_text: "Email"}
                                                    // Its eye shows what was typed (the header eye only hides money).
                                                    View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                                        cloud_restore_password := FieldInput{
                                                            empty_text: "Password"
                                                            is_password: true
                                                        }
                                                        cloud_restore_password_eye := EyeIconBtn{}
                                                    }
                                                    cloud_restore_sign_in := StackPrimaryBtn{text: "Sign in"}
                                                    cloud_restore_forgot := QuietFitBtn{text: "Forgot password?"}
                                                    cloud_restore_google := QuietFitBtn{text: "Continue with Google" visible: false}
                                                    cloud_restore_microsoft := QuietFitBtn{text: "Continue with Microsoft" visible: false}
                                                    cloud_restore_github := QuietFitBtn{text: "Continue with GitHub" visible: false}
                                                }
                                                cloud_restore_progress := WrapLabel{
                                                    body: "Signing in…"
                                                    font_color: #x6B4A3F
                                                    font_size: 13.
                                                    visible: false
                                                }
                                                cloud_restore_reopen := QuietFitBtn{text: "Open the page again" visible: false}
                                                cloud_restore_who := WrapLabel{
                                                    body: " "
                                                    font_color: #x260B08
                                                    font_size: 13.
                                                    visible: false
                                                }
                                                cloud_restore_pick := WrapLabel{
                                                    body: "Pick the shop to bring back to this device:"
                                                    font_color: #x6B4A3F
                                                    font_size: 13.
                                                    visible: false
                                                }
                                                // Restore the picked shop here, or only view it.
                                                cloud_mode_row := View{
                                                    width: Fill height: Fit
                                                    flow: Right spacing: 6
                                                    visible: false
                                                    View{width: Fit height: Fit flow: Overlay
                                                        cloud_mode_restore := SegBtn{width: Fit text: "Restore here"}
                                                        cloud_mode_restore_on := SegBtnOn{width: Fit text: "Restore here" visible: false}
                                                    }
                                                    View{width: Fit height: Fit flow: Overlay
                                                        cloud_mode_view := SegBtn{width: Fit text: "View only"}
                                                        cloud_mode_view_on := SegBtnOn{width: Fit text: "View only" visible: false}
                                                    }
                                                }
                                                cloud_view_help := WrapLabel{
                                                    body: " "
                                                    font_color: #x6B4A3F
                                                    font_size: 12.
                                                    visible: false
                                                }
                                                cloud_restore_list := mod.widgets.CloudShopList{visible: false}
                                                // View on demand: one shop, one screen at a time.
                                                cloud_view_box := View{
                                                    width: Fill height: Fit
                                                    flow: Down spacing: 8
                                                    visible: false
                                                    cloud_view_title := WrapLabel{
                                                        body: " "
                                                        font_color: #x260B08
                                                        font_size: 14.
                                                    }
                                                    View{
                                                        width: Fill height: Fit
                                                        flow: Right spacing: 6
                                                        align: Align{y: 0.5}
                                                        cloud_view_sales := SegBtn{text: "Sales"}
                                                        cloud_view_items := SegBtn{text: "Items and stock"}
                                                    }
                                                    cloud_view_day_row := View{
                                                        width: Fill height: Fit
                                                        flow: Down spacing: 6
                                                        cloud_view_day := FieldInput{empty_text: "Day (YYYY-MM-DD), empty for today"}
                                                        View{
                                                            width: Fill height: Fit
                                                            flow: Right spacing: 6
                                                            cloud_view_prev := QuietFitBtn{text: "Day before"}
                                                            cloud_view_next := QuietFitBtn{text: "Next day"}
                                                        }
                                                    }
                                                    cloud_view_body := WrapLabel{
                                                        body: " "
                                                        font_color: #x260B08
                                                        font_size: 13.
                                                    }
                                                    cloud_view_bills := mod.widgets.CloudBillList{visible: false}
                                                    cloud_view_bill := WrapLabel{
                                                        body: " "
                                                        font_color: #x260B08
                                                        font_size: 13.
                                                        visible: false
                                                    }
                                                    cloud_view_shops := StackSecondaryBtn{text: "Other shops"}
                                                }
                                                cloud_restore_back := BackBtn{text: "Back"}
                                            }
                                            device_setup_status := WrapLabel{
                                                body: " "
                                                font_color: #xB43A12
                                                font_size: 12.
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        lock_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false

                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 12
                                padding: Inset{left: 22. right: 22. top: 16. bottom: 120.}

                                // Back to Server / Client: another shop, Create new
                                // server, Restore from Khaynjo Cloud (same as Esc,
                                // mouse Back, Android Back).
                                lock_back := BackBtn{text: "Back"}
                                // Offline strip (Stitch screen 01)
                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 12. right: 12. top: 8. bottom: 8.}
                                    flow: Right
                                    align: Align{y: 0.5}
                                    draw_bg.color: #x9A0E10
                                    draw_bg.border_radius: 10.
                                    View{
                                        width: Fill height: Fit
                                        h_offline_badge := WrapLabel{
                                    // Light ink on chrome: a mark, not copy (a light band would hide it).
                                    selectable: false
                                            body: "OFFLINE"
                                            font_color: #xffffff
                                            font_size: 10.
                                        }
                                    }
                                    h_local_badge_2 := Label{
                                        text: "LOCAL"
                                        draw_text.color: #xF7B043
                                        draw_text.text_style.font_size: 10.
                                    }
                                }

                                // Brand + lock card
                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 16. right: 16. top: 16. bottom: 16.}
                                    flow: Down spacing: 14
                                    draw_bg.color: #xF9F4F0
                                    draw_bg.border_radius: 16.

                                    RoundedView{
                                        width: Fill height: Fit
                                        padding: Inset{left: 14. right: 14. top: 14. bottom: 14.}
                                        flow: Down spacing: 8
                                        draw_bg.color: #xffffff
                                        draw_bg.border_radius: 12.
                                        draw_bg.border_size: 1.
                                        draw_bg.border_color: #xEFD2BC
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 12
                                            align: Align{y: 0.5}
                                            lock_brand_mark := Image{
                                                // No DSL src — async bundled mark used to overwrite the shop logo after sync.
                                // sync_venue_brand loads the shop mark (or default) inline.
                                                width: 64 height: 64
                                                fit: ImageFit.Stretch
                                                            }
                                            View{
                                                width: Fill height: Fit
                                                flow: Down spacing: 2
                                                lock_brand_title := WrapLabel{
                                                    width: Fill
                                                    body: "Your shop"
                                                    font_color: #x69090C
                                                    font_size: 18.
                                                }
                                                lock_brand_server_id := WrapLabel{
                                                    width: Fill
                                                    body: ""
                                                    font_color: #x6B4A3F
                                                    font_size: 11.
                                                    visible: false
                                                }
                                                h_counter_locked := WrapLabel{
                                                    width: Fill
                                                    body: "Counter 01 · Locked"
                                                    font_color: #x6B4A3F
                                                    font_size: 12.
                                                }
                                            }
                                            h_shop := Label{
                                                width: Fit
                                                text: "Shop"
                                                draw_text.color: #xB43A12
                                                draw_text.text_style.font_size: 10.
                                            }
                                        }
                                    }

                                    // Tabs that scroll sideways: ‹ › at the ends, each only while there
                                    // is more that way (sync_tab_chevrons).
                                    lock_role_tabs := View{
                                        width: Fill height: Fit
                                        flow: Overlay
                                        tabs := ChipStrip{
                                            ChipStripRow{
                                                View{width: Fit height: Fit flow: Overlay
                                                    role_owner := ChipBtn{
                                                        text: "Owner"
                                                        padding: Inset{left: 18. right: 18. top: 11. bottom: 11.}
                                                    }
                                                    role_owner_on := ChipBtnActive{
                                                        text: "Owner"
                                                        visible: false
                                                        padding: Inset{left: 18. right: 18. top: 11. bottom: 11.}
                                                    }
                                                }
                                                View{width: Fit height: Fit flow: Overlay
                                                    role_staff := ChipBtn{
                                                        text: "Staff"
                                                        visible: false
                                                        padding: Inset{left: 18. right: 18. top: 11. bottom: 11.}
                                                    }
                                                    role_staff_on := ChipBtnActive{
                                                        text: "Staff"
                                                        visible: false
                                                        padding: Inset{left: 18. right: 18. top: 11. bottom: 11.}
                                                    }
                                                }
                                            }
                                        }
                                        View{
                                            width: Fill height: 52
                                            align: Align{x: 0.0 y: 0.5}
                                            chev_l := ChevronBtn{draw_bg.point: -1.0 visible: false}
                                        }
                                        View{
                                            width: Fill height: 52
                                            align: Align{x: 1.0 y: 0.5}
                                            chev_r := ChevronBtn{visible: false}
                                        }
                                    }

                                    lock_staff_row := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: false
                                        h_who_unlocking := WrapLabel{
                                            body: "Who is unlocking?"
                                            font_color: #x260B08
                                            font_size: 11.
                                        }
                                        lock_staff_pick := StackPrimaryBtn{text: "Choose staff"}
                                        lock_staff_label := WrapLabel{
                                            width: Fill
                                            body: "No staff yet — unlock as Owner, then Team"
                                            font_color: #x260B08
                                            font_size: 14.
                                        }
                                    }

                                    RoundedView{
                                        width: Fill height: Fit
                                        padding: Inset{left: 12. right: 12. top: 16. bottom: 16.}
                                        flow: Down spacing: 10
                                        draw_bg.color: #xffffff
                                        draw_bg.border_radius: 12.
                                        draw_bg.border_size: 1.
                                        draw_bg.border_color: #xEFD2BC
                                        // DEV InfoHelp tip-row: Fit caption + tip-only
                                        // InfoHelp (draw_walk → Fit). Never Fill caption
                                        // — that parks ℹ at the far edge / crops it.
                                        // 12pt + short PIN copy: one line on 375 (15pt
                                        // "PASSCODE" overflowed and clipped ℹ).
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{y: 0.5}
                                            pin_prompt := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit
                                                body: "ENTER OWNER PIN"
                                                font_color: #x260B08
                                                font_size: 12.
                                                selectable: false
                                            }
                                            pin_help := InfoHelp{
                                                tip: "4–12 digits. System keyboard only — Enter unlocks."
                                            }
                                        }
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 8
                                            align: Align{y: 0.5}
                                            lock_pin_input := FieldInput{
                                                empty_text: "PIN"
                                                is_password: true
                                                is_numeric_only: true
                                            }
                                            pin_reveal := EyeIconBtn{}
                                        }
                                        pin_ok := StackPrimaryBtn{text: "Unlock"}
                                        // Fill — Fit cropped "Too many wrong PINs — …".
                                        pin_status := WrapLabel{
                                            width: Fill
                                            body: " "
                                            font_color: #xB43A12
                                            font_size: 12.
                                        }
                                    }

                                    // A new shop, before its Owner PIN: load the setup someone
                                    // prepared for it (store_setup.rs, fresh).
                                    lock_setup_box := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: false
                                        lock_setup_load := QuietFitBtn{text: "Load a setup file…"}
                                        lock_setup_card := RoundedView{
                                            width: Fill height: Fit
                                            visible: false
                                            padding: Inset{left: 12. right: 12. top: 12. bottom: 12.}
                                            flow: Down spacing: 8
                                            draw_bg.color: #xffffff
                                            draw_bg.border_radius: 12.
                                            draw_bg.border_size: 1.
                                            draw_bg.border_color: #xEFD2BC
                                            lock_setup_summary := WrapLabel{
                                                width: Fill
                                                body: " "
                                                font_color: #x260B08
                                                font_size: 13.
                                            }
                                            ActionStack{
                                                lock_setup_apply := StackPrimaryBtn{text: "Load it"}
                                                lock_setup_skip := StackLightBtn{text: "Cancel"}
                                            }
                                        }
                                    }

                                    // Cloud account (same Firebase project as khaynjo.com/account).
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        lock_cloud_title := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                            width: Fit
                                            body: "Khaynjo account"
                                            font_color: #x260B08
                                            font_size: 12.
                                            selectable: false
                                        }
                                        lock_cloud_help := InfoHelp{
                                            tip: "Register or sign in with the same account as khaynjo.com/account. Creates your cloud id and free plan."
                                        }
                                    }
                                    // The account this shop is linked to (and its cloud shop id): shown
                                    // per shop, so opening another shop says at once which one it is.
                                    lock_cloud_linked := WrapLabel{
                                        visible: false
                                        body: ""
                                        font_color: #x260B08
                                        font_size: 12.
                                    }
                                    // One box, so the typed fields hide together (a TextInput has
                                    // no visibility of its own).
                                    lock_cloud_fields := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 12
                                        lock_cloud_name := FieldInput{empty_text: "Name (optional)"}
                                        lock_cloud_email := FieldInput{empty_text: "Email"}
                                        // Its eye shows what was typed (the header eye only hides money).
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            lock_cloud_password := FieldInput{
                                                empty_text: "Password"
                                                is_password: true
                                            }
                                            lock_cloud_password_eye := EyeIconBtn{}
                                        }
                                    }
                                    lock_cloud_ok := StackPrimaryBtn{text: "Continue"}
                                    lock_cloud_progress := WrapLabel{
                                        visible: false
                                        body: "Signing in…"
                                        font_color: #x260B08
                                        font_size: 15.
                                    }
                                    lock_cloud_cancel := QuietFitBtn{text: "Cancel" visible: false}
                                    lock_cloud_reopen := QuietFitBtn{text: "Open the page again" visible: false}
                                    lock_cloud_forgot := QuietFitBtn{text: "Forgot password?"}
                                    // Phone (SMS code) and Google / Microsoft / GitHub, in the app
                                    // (cloud_auth_inapp). Shown only where this build can use them.
                                    lock_cloud_phone_row := View{
                                        visible: false
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        lock_cloud_phone := FieldInput{empty_text: "Phone with country code (+91…)"}
                                        lock_cloud_phone_send := QuietFitBtn{text: "Text me a code"}
                                    }
                                    lock_cloud_code_row := View{
                                        visible: false
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        lock_cloud_phone_code := FieldInput{empty_text: "6-digit code"}
                                        lock_cloud_phone_verify := StackPrimaryBtn{text: "Verify code"}
                                    }
                                    lock_cloud_google := QuietFitBtn{text: "Continue with Google" visible: false}
                                    lock_cloud_microsoft := QuietFitBtn{text: "Continue with Microsoft" visible: false}
                                    lock_cloud_github := QuietFitBtn{text: "Continue with GitHub" visible: false}
                                    lock_cloud_shop := QuietFitBtn{text: "Cloud shop"}
                                    // Android in place of the button (cloud_auth::can_link_to_purchase).
                                    lock_cloud_shop_web := WrapLabel{
                                        visible: false
                                        width: Fill
                                        body: "Buy or renew Khaynjo Cloud on khaynjo.com"
                                    }
                                    // Same tip-row contract as pin_prompt (Fit + tip-only).
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        lock_login_title := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                            width: Fit
                                            body: "Or unlock with shop login"
                                            font_color: #x260B08
                                            font_size: 12.
                                            selectable: false
                                        }
                                        lock_login_help := InfoHelp{
                                            tip: "Optional: unlock with this shop's staff username and password instead of PIN (works offline)."
                                        }
                                    }
                                    lock_login_id := FieldInput{empty_text: "Username"}
                                    // Its eye shows what was typed (the header eye only hides money).
                                    View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                        lock_login_password := FieldInput{
                                            empty_text: "Password"
                                            is_password: true
                                        }
                                        lock_login_password_eye := EyeIconBtn{}
                                    }
                                    lock_login_ok := StackPrimaryBtn{text: "Unlock with login"}
                                    // Client: reach Find / pick among Servers without unlocking.
                                    lock_client_connection := NavBtn{
                                        text: "Connection to the shop"
                                        visible: false
                                    }
                                }
                            }
                        }

                        onboard_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 12
                                padding: Inset{left: 22. right: 22. top: 16. bottom: 120.}
                                // Auth header is hidden here — body Back like ClientPair
                                // (→ DeviceSetup / previous onboard step).
                                onboard_back := BackBtn{text: "Back"}
                                // What the shop gets is the heading's ℹ — no inline
                                // paragraph under it (the ℹ exists to keep screens clean).
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_setup_app_khaynjo := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit
                                        body: "Set up Khaynjo"
                                        font_color: #x260B08
                                        font_size: 22.
                                    }
                                    onboard_tmpl_help := InfoHelp{
                                        tip: " "
                                    }
                                }
                                // Only "Setup complete" — step hints live in the ℹ tips.
                                onboard_status := WrapLabel{
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 13.
                                    visible: false
                                }
                                onboard_venue_input := FieldInput{empty_text: "Restaurant name (optional)"}
                                onboard_org_input := FieldInput{empty_text: "Organization (optional)"}
                                onboard_save_venue := StackPrimaryBtn{text: "Save names"}
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 12
                                    align: Align{y: 0.5}
                                    onboard_brand_mark := Image{
                                        // No DSL src — async bundled mark used to overwrite the shop logo after sync.
                                // sync_venue_brand loads the shop mark (or default) inline.
                                        width: 64 height: 64
                                        fit: ImageFit.Stretch
                                            }
                                    View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 4
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{y: 0.5}
                                            h_shop_logo_optional := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                    width: Fit
                                                body: "Shop logo (optional)"
                                                font_color: #x260B08
                                                font_size: 15.
                                            }
                                            onboard_icon_help := InfoHelp{
                                                tip: "Optional shop mark on screens in the app."
                                            }
                                        }
                                        // The mark beside it already shows default vs
                                        // custom — no "Logo: Kumkaj mark (default)…" line.
                                        onboard_icon_status := WrapLabel{
                                            body: " "
                                            font_color: #x6B4A3F
                                            font_size: 12.
                                            visible: false
                                        }
                                    }
                                }
                                onboard_icon_pick := NavBtn{text: "Choose logo"}
                                // Legacy id (hot-reload): was a redundant "Khaynjo" under Choose logo.
                                h_product_locked_khaynjo := WrapLabel{
                                    body: ""
                                    visible: false
                                    font_color: #x260B08
                                    font_size: 15.
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_how_start := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit
                                        body: "How do you want to start?"
                                        font_color: #x260B08
                                        font_size: 15.
                                    }
                                    onboard_start_help := InfoHelp{
                                        tip: "Fresh = empty menu (add dishes later in Menu). Book = type opening items and who owes you below."
                                    }
                                }
                                View{
                                    width: Fill height: 52
                                    flow: Overlay
                                    onboard_fresh := RowSecondaryBtn{text: "Start fresh"}
                                    onboard_fresh_on := RowPrimaryBtn{text: "Start fresh" visible: false}
                                }
                                // Whole-shop App Template (Rajdhani) is offered
                                // once on DeviceSetup right after create server —
                                // before Owner PIN. Menu-only imports stay here
                                // on Menu (Client menu / shelf).
                                View{
                                    width: Fill height: 52
                                    flow: Overlay
                                    onboard_book := RowSecondaryBtn{text: "Bring my book"}
                                    onboard_book_on := RowPrimaryBtn{text: "Bring my book" visible: false}
                                }
                                h_fresh_book_khaynjo := WrapLabel{
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                onboard_book_panel := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 8
                                    visible: false
                                    h_book_add_dish := WrapLabel{body: "Book — add dish / item" font_color: #x260B08 font_size: 15.}
                                    onboard_item_name := FieldInput{empty_text: "Item name"}
                                    onboard_item_price := FieldInput{empty_text: "Price" input_mode: InputMode.Decimal}
                                    onboard_add_item := NavBtn{text: "Add item"}
                                    h_book_opening_credit := WrapLabel{body: "Book — opening credit" font_color: #x260B08 font_size: 15.}
                                    onboard_cust_name := FieldInput{empty_text: "Customer name"}
                                    onboard_cust_bal := FieldInput{empty_text: "Amount owed" input_mode: InputMode.Decimal}
                                    onboard_add_credit := NavBtn{text: "Add opening balance"}
                                }
                                onboard_done := PinOkKey{text: "Done — open books"}
                                h_later_country_pack := WrapLabel{
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                            }
                        }

                        client_pair_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 12
                                padding: Inset{left: 22. right: 22. top: 16. bottom: 120.}
                                // Auth header is hidden here — body Back calls navigate_back
                                // (→ DeviceSetup). Unlocked screens use header_back instead.
                                client_pair_back := BackBtn{text: "Back"}
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_connect_to_server := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit
                                        body: "Connect to the Server"
                                        font_color: #x260B08
                                        font_size: 22.
                                    }
                                    client_pair_help := InfoHelp{
                                        tip: "Find the shop's server on Wi‑Fi, or type its address and pairing code."
                                    }
                                }
                                client_pair_status := WrapLabel{
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 13.
                                }
                                // First pair / re-pair after Forget. Hidden while already
                                // paired (FieldInput ignores set_visible — wrap the block).
                                client_pair_new_block := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    // No typing IPs: the shop's server answers on this Wi‑Fi.
                                    ActionStack{
                                        client_find_btn := StackPrimaryBtn{text: "Find the shop's server"}
                                        client_find_cancel := StackLightBtn{text: "Cancel" visible: false}
                                    }
                                    client_found_label := WrapLabel{
                                        body: " "
                                        font_color: #x6B4A3F
                                        font_size: 13.
                                    }
                                    client_found_list := mod.widgets.FoundServerList{}
                                    client_host_input := FieldInput{empty_text: "Server IP (e.g. 192.168.1.10)"}
                                    // 6-digit shop code — numeric pad on Android (same idea as Lock PIN).
                                    client_code_input := FieldInput{
                                        empty_text: "Pairing code"
                                        is_numeric_only: true
                                    }
                                    // How the shop's server lists this device (Forget picks it by this).
                                    client_name_input := FieldInput{empty_text: "This device's name"}
                                    client_pair_btn := PinOkKey{text: "Pair now"}
                                    client_pair_progress := WrapLabel{
                                        visible: false
                                        body: "Connecting…"
                                        font_color: #x260B08
                                        font_size: 15.
                                    }
                                    client_pair_cancel := QuietFitBtn{text: "Cancel" visible: false}
                                }
                                client_sync_btn := NavBtn{text: "Refresh from shop"}
                                client_queue_label := mod.widgets.ReportText{}
                                client_clear_refused := NavBtn{text: "Checked — clear this list" visible: false}
                                client_unpair := NavBtn{text: "Forget this shop"}
                                client_skip_lock := NavBtn{text: "Enter PIN" visible: false}
                            }
                        }

                        // Books home — today's position (commons: not Sell-first).
                        books_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 120.}
                                books_help := InfoHelp{
                                    tip: "Today’s position. Order = orders in. Buy = purchases & expenses. Parties = credit customers & suppliers."
                                }
                                books_low_stock := WrapLabel{body: " " font_color: #x9A0E10 font_size: 14. visible: false}
                                books_backup_warning := WrapLabel{body: " " font_color: #x9A0E10 font_size: 14. visible: false}
                                // Hub jumps only — every row navigates, so every
                                // row is HubDestBtn + mark (never a filled primary).
                                ActionStack{
                                    books_to_sell_slot := View{
                                        width: Fill height: Fit
                                        flow: Overlay
                                        books_to_sell := HubDestBtn{text: "Sell (money in)"}
                                        View{
                                            width: Fill height: Fill
                                            flow: Right
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 14. right: 0. top: 0. bottom: 0.}
                                            books_to_sell_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                                src: crate_resource("self:resources/nav/sell.webp")
                                            }
                                        }
                                    }
                                    books_to_buy_slot := View{
                                        width: Fill height: Fit
                                        flow: Overlay
                                        books_to_buy := HubDestBtn{text: "Buy (money out)"}
                                        View{
                                            width: Fill height: Fill
                                            flow: Right
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 14. right: 0. top: 0. bottom: 0.}
                                            books_to_buy_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                                src: crate_resource("self:resources/nav/buy.webp")
                                            }
                                        }
                                    }
                                    books_day_close_slot := View{
                                        width: Fill height: Fit
                                        flow: Overlay
                                        books_day_close := HubDestBtn{text: "Day close"}
                                        View{
                                            width: Fill height: Fill
                                            flow: Right
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 14. right: 0. top: 0. bottom: 0.}
                                            books_day_close_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                                src: crate_resource("self:resources/nav/day_close.webp")
                                            }
                                        }
                                    }
                                    books_reports_slot := View{
                                        width: Fill height: Fit
                                        flow: Overlay
                                        books_reports := HubDestBtn{text: "Reports & bank"}
                                        View{
                                            width: Fill height: Fill
                                            flow: Right
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 14. right: 0. top: 0. bottom: 0.}
                                            books_reports_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                                src: crate_resource("self:resources/nav/reports.webp")
                                            }
                                        }
                                    }
                                    books_credit_slot := View{
                                        width: Fill height: Fit
                                        flow: Overlay
                                        books_credit := HubDestBtn{text: "Parties / credit"}
                                        View{
                                            width: Fill height: Fill
                                            flow: Right
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 14. right: 0. top: 0. bottom: 0.}
                                            books_credit_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                                src: crate_resource("self:resources/nav/credit.webp")
                                            }
                                        }
                                    }
                                }
// Accordion sections — only TODAY open by default.
                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                    flow: Down spacing: 7
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 14.
                                    books_sec_today_hdr := AccordionHdrBtn{text: "TODAY"}
                                    books_sec_today_body := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 7
                                        visible: false
                                        h_caption_today := Label{text: "TODAY" visible: false draw_text.color: #x93705F draw_text.text_style.font_size: 10.}
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_money_in_sales := WrapLabel{width: Fill body: "Money in (sales)" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_in_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_in_eye := EyeIconBtn{}
                                        }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_purchases_cogs := WrapLabel{width: Fill body: "Purchases (COGS)" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_purchases_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_purchases_eye := EyeIconBtn{}
                                        }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_expenses_word := WrapLabel{width: Fill body: "Expenses" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_expenses_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_expenses_eye := EyeIconBtn{}
                                        }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_gross_word := WrapLabel{width: Fill body: "Gross" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_gross_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_gross_eye := EyeIconBtn{}
                                        }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_net_word := WrapLabel{width: Fill body: "Net" font_color: #x9A0E10 font_size: 13.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_net_value := WrapLabel{width: Fit body: "—" font_color: #x9A0E10 font_size: 15.}
                                            books_net_eye := EyeIconBtn{}
                                        }
                                        }
                                    }
                                }
                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                    flow: Down spacing: 7
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 14.
                                    books_sec_bills_hdr := AccordionHdrBtn{text: "BILLS"}
                                    books_sec_bills_body := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 7
                                        visible: false
                                        h_caption_bills := Label{text: "BILLS" visible: false draw_text.color: #x93705F draw_text.text_style.font_size: 10.}
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            books_declared_name := WrapLabel{width: Fill body: "Tax invoice" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_declared_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_declared_eye := EyeIconBtn{}
                                        }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            books_owner_name := WrapLabel{width: Fill body: "Cash memo" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_owner_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_owner_eye := EyeIconBtn{}
                                        }
                                        }
                                    }
                                }
                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                    flow: Down spacing: 7
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 14.
                                    books_sec_payments_hdr := AccordionHdrBtn{text: "PAYMENTS TODAY"}
                                    books_sec_payments_body := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 7
                                        visible: false
                                        h_caption_payments_today := Label{text: "PAYMENTS TODAY" visible: false draw_text.color: #x93705F draw_text.text_style.font_size: 10.}
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_cash := WrapLabel{width: Fill body: "Cash" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_cash_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_cash_eye := EyeIconBtn{}
                                        }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            books_digital_name := WrapLabel{width: Fill body: "UPI" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_digital_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_digital_eye := EyeIconBtn{}
                                        }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_card := WrapLabel{width: Fill body: "Card" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_card_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_card_eye := EyeIconBtn{}
                                        }
                                        }
                                    }
                                }
                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                    flow: Down spacing: 7
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 14.
                                    books_sec_outstanding_hdr := AccordionHdrBtn{text: "OUTSTANDING"}
                                    books_sec_outstanding_body := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 7
                                        visible: false
                                        h_caption_outstanding := Label{text: "OUTSTANDING" visible: false draw_text.color: #x93705F draw_text.text_style.font_size: 10.}
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_they_owe_us := WrapLabel{width: Fill body: "They owe us" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_they_owe_value := WrapLabel{width: Fit body: "—" font_color: #x137333 font_size: 13.}
                                            books_they_owe_eye := EyeIconBtn{}
                                        }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_we_owe_them := WrapLabel{width: Fill body: "We owe them" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_we_owe_value := WrapLabel{width: Fit body: "—" font_color: #xB3261E font_size: 13.}
                                            books_we_owe_eye := EyeIconBtn{}
                                        }
                                        }
                                    }
                                }
                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                    flow: Down spacing: 7
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 14.
                                    books_sec_bank_hdr := AccordionHdrBtn{text: "BANK"}
                                    books_sec_bank_body := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 7
                                        visible: false
                                        h_caption_bank := Label{text: "BANK" visible: false draw_text.color: #x93705F draw_text.text_style.font_size: 10.}
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_bank_balance := WrapLabel{width: Fill body: "Bank balance" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_bank_balance_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_bank_balance_eye := EyeIconBtn{}
                                        }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_cash_in_hand := WrapLabel{width: Fill body: "Cash in hand (till)" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_till_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_till_eye := EyeIconBtn{}
                                        }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_bank_net_today := WrapLabel{width: Fill body: "Bank net today" font_color: #x6B4A3F font_size: 12.}
                                            View{width: Fit height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                            books_bank_net_value := WrapLabel{width: Fit body: "—" font_color: #x260B08 font_size: 13.}
                                            books_bank_net_eye := EyeIconBtn{}
                                        }
                                        }
                                    }
                                }
                            }
                        }

                        // Seller: tap items → pay.
                        // Sticky = ONLY Dine-in|Takeaway|Delivery|Counter.
                        // Title, total, table pick, Add dishes live in the
                        // scrolling Added-items column so the ticket gets height.
                        pos_screen := View{
                            width: Fill height: Fill
                            visible: false
                            flow: Down spacing: 0
                            // Sticky: the four order-type buttons — nothing else.
                            pos_sticky := SolidView{
                                width: Fill height: Fit
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 8.}
                                flow: Down spacing: 0
                                draw_bg.color: #xEFD2BC
                                // 2×2 equal Fill rows (not Right{wrap}+Fill —
                                // turtle coerces that; mid-word labels at 375).
                                otype_strip := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 8
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        View{width: Fill height: Fit flow: Overlay
                                            otype_dinein := SegBtn{text: "Dine-in"}
                                            otype_dinein_on := SegBtnOn{text: "Dine-in" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            otype_takeaway := SegBtn{text: "Takeaway"}
                                            otype_takeaway_on := SegBtnOn{text: "Takeaway" visible: false}
                                        }
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        View{width: Fill height: Fit flow: Overlay
                                            otype_delivery := SegBtn{text: "Delivery"}
                                            otype_delivery_on := SegBtnOn{text: "Delivery" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            otype_counter := SegBtn{text: "Counter"}
                                            otype_counter_on := SegBtnOn{text: "Counter" visible: false}
                                        }
                                    }
                                }
                            }
                            // Ticket: Added items | Counter under the four sticky chips.
                            pos_ticket := ScrollXView{
                                width: Fill height: Fill
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 16.}
                                scroll_bars: mod.widgets.ScrollBars {
                                    show_scroll_x: true show_scroll_y: false
                                    scroll_bar_x.drag_scrolling: true
                                    scroll_bar_x.mouse_capture_overload: true
                                    scroll_bar_x.axis_lock: true
                                    scroll_bar_x.bar_size: 8.
                                }
                                pos_ticket_row := View{
                                    width: Fit height: Fill
                                    flow: Right spacing: 16
                                pos_scroll := ScrollYView{
                                    width: 600 height: Fill
                                    // Mouse drag over cart rows / buttons must still
                                    // pan the Order page (touch already co-captures).
                                    scroll_bars: mod.widgets.ScrollBars {
                                        show_scroll_x: false show_scroll_y: true
                                        scroll_bar_y: mod.widgets.ScrollBar{
                                            drag_scrolling: true
                                            mouse_capture_overload: true
                                            axis_lock: true
                                            bounce_at_start: false
                                            bounce_at_end: false
                                            bar_size: 10.
                                            min_handle_size: 40.
                                            draw_bg +: {
                                                size: 6.
                                                border_radius: 3.
                                                color: #xC9AFA2
                                                color_hover: #x9A0E10
                                                color_drag: #x69090C
                                            }
                                        }
                                    }
                                    pos_page := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 10
                                        padding: Inset{top: 4. bottom: 32.}

                                    // Scrolls with the ticket — not sticky.
                                    sell_help := InfoHelp{
                                        tip: "Tap an item to add it."
                                    }
                                    sticky_total := WrapLabel{
                                        width: Fill
                                        body: "Total · ₹0.00"
                                        font_color: #x260B08
                                        font_size: 15.
                                    }
                                    table_pick_wrap := View{
                                        width: Fill height: Fit
                                        table_pick_btn := TablePickBtn{text: "Choose a table"}
                                    }
                                    catalog_header := View{
                                        width: Fill height: Fit
                                        align: Align{x: 0.5 y: 0.5}
                                        flow: Down spacing: 10
                                        menu_open_btn := TablePickBtn{
                                            text: "+ Add dishes"
                                            align: Align{x: 0.5 y: 0.5}
                                            label_walk: Walk{width: Fit height: Fit}
                                            draw_text +: {ink_centered: true}
                                        }
                                    }
                                    pos_catalog := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 10
                                        order_help := WrapLabel{
                                            visible: false
                                            body: "Tap an item to add it."
                                            font_color: #x6B4A3F
                                            font_size: 12.
                                        }
                                        empty_catalog := WrapLabel{
                                            body: ""
                                            font_color: #x260B08
                                            font_size: 14.
                                        }
                                        catalog_cta := ActionStack{
                                            add_items_btn := StackSecondaryBtn{text: "Add dishes & items"}
                                        }
                                    }

                                    // Operational strip (Stitch screen 02)
                                    pos_strip := RoundedView{
                                        // The header names who is on, the ticket names the
                                        // table: on the order desk this strip only cost height.
                                        visible: false
                                        width: Fill height: Fit
                                        padding: Inset{left: 10. right: 10. top: 8. bottom: 8.}
                                        flow: Right spacing: 8
                                        align: Align{y: 0.5}
                                        draw_bg.color: #xF6E3D3
                                        draw_bg.border_radius: 12.
                                        View{
                                            width: Fill height: Fit
                                            flow: Down spacing: 2
                                            session_chip := WrapLabel{
                                                body: "Counter"
                                                font_color: #x260B08
                                                font_size: 12.
                                            }
                                            table_chip := WrapLabel{
                                                body: "Ready to order"
                                                font_color: #x260B08
                                                font_size: 11.
                                            }
                                        }
                                        h_local_badge_3 := Label{
                                            text: "LOCAL"
                                            draw_text.color: #x9A6206
                                            draw_text.text_style.font_size: 10.
                                        }
                                    }

                                    items_body := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 10
                                        padding: Inset{bottom: 8.}
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 12
                                            align: Align{y: 0.5}
                                            // Hidden: cart / pay / KOT messages are in the
                                            // snackbar; a second copy here lingered between
                                            // + Add dishes and the items (owner, 2026-11-13).
                                            receipt_label := WrapLabel{
                                                width: Fill
                                                body: " "
                                                font_color: #x6B4A3F
                                                font_size: 13.
                                                visible: false
                                            }
                                        }

                                        // Only while the ticket has lines — an empty bordered
                                        // card is noise; + Add dishes already says what to do.
                                        cart_ticket_card := RoundedView{
                                            width: Fill height: Fit
                                            visible: false
                                            padding: Inset{left: 16. right: 16. top: 14. bottom: 14.}
                                            flow: Down spacing: 10
                                            draw_bg.color: #xffffff
                                            draw_bg.border_radius: 16.
                                            draw_bg.border_size: 2.
                                            draw_bg.border_color: #x5A4238
                                            cart_list := mod.widgets.CartList{}
                                            // Kept for locale/align; card is hidden when empty.
                                            cart_empty_hint := WrapLabel{
                                                width: Fit
                                                visible: false
                                                body: "Order empty — tap items to add."
                                                font_color: #x6B4A3F
                                                font_size: 12.
                                            }

                                            // Right under the lines just punched: pick a
                                            // station for dishes that have none, then send.
                                            kot_dest_help := InfoHelp{
                                                tip: " "
                                                visible: false
                                            }
                                            kot_station_wrap := View{
                                                width: Fill height: Fit
                                                visible: false
                                                flow: Down spacing: 6
                                                // Dropdown — opens checkbox station list (not a type-in field).
                                                mod.widgets.ComboField{field: "kot_station"
                                                    kot_station_dd := ComboFace{text: "Kitchen"}
                                                }
                                                // TextInput has no `visible` — collapse height; wrap hides the strip.
                                                kot_station_input := FieldInput{
                                                    height: 0.
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                                    padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                                    empty_text: "Kitchen"
                                                }
                                                kot_station_suggest := mod.widgets.StationCheckList{field: "kot_station"}
                                            }
                                            send_stack := ActionStack{
                                                kot_set_station := StackLightBtn{text: "Use this station" visible: false}
                                                send_kot_btn := StackPrimaryBtn{text: "Send KOT to kitchen"}
                                                // Next step once the kitchen has everything:
                                                // the bill, without opening Table actions.
                                                print_bill_quick := StackSecondaryBtn{text: "Print bill" visible: false}
                                                reprint_kot_btn := StackLightBtn{text: "Print selected again" visible: false}
                                                batch_cancel_btn := StackLightBtn{text: "Cancel marked" visible: false}
                                                print_cancelled_kot_btn := StackLightBtn{text: "Print all cancelled" visible: false}
                                                next_order_btn := StackLightBtn{text: "Next order (clear desk)" visible: false}
                                                park_draft_btn := StackSecondaryBtn{text: "Park draft"}
                                            }
                                        }
                                        // Foot of the ticket column: Print bill · Move /
                                        // merge · split · coursing — under the lines and
                                        // Next order so the cart stays the hero.
                                        table_actions_wrap := RoundedView{
                                            width: Fill height: Fit
                                            visible: false
                                            padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                            flow: Down spacing: 7
                                            draw_bg.color: #xffffff
                                            draw_bg.border_radius: 14.
                                            table_actions_hdr := AccordionHdrBtn{text: "TABLE ACTIONS"}
                                            table_actions_body := View{
                                                width: Fill height: Fit
                                                flow: Down spacing: 8
                                                visible: false
                                                table_actions := ActionStack{
                                                    print_bill_btn := StackLightBtn{text: "Print bill"}
                                                    table_move_btn := StackLightBtn{text: "Move / merge table"}
                                                    table_split_btn := StackLightBtn{text: "Split bill"}
                                                    split_evenly_btn := StackLightBtn{text: "Split evenly"}
                                                    fire_course_btn := StackLightBtn{text: "Fire course"}
                                                    hold_item_btn := StackLightBtn{text: "Hold item"}
                                                    waiter_call_btn := StackLightBtn{text: "Call waiter"}
                                                }
                                            }
                                        }
                                        // Split: tap the dishes one guest pays for, then make
                                        // their separate bill (a companion table, e.g. D3/2).
                                        split_bar := RoundedView{
                                            width: Fill height: Fit
                                            visible: false
                                            padding: Inset{left: 14. right: 14. top: 12. bottom: 12.}
                                            flow: Down spacing: 8
                                            draw_bg.color: #xFFF6EE
                                            draw_bg.border_radius: 14.
                                            draw_bg.border_size: 2.
                                            draw_bg.border_color: #xB43A12
                                            View{
                                                width: Fill height: Fit
                                                flow: Right spacing: 0
                                                align: Align{x: 0.0 y: 0.5}
                                                h_split_bill := WrapLabel{
                                                    // Long words (a phone, a longer language) wrap beside the ℹ.
                                                    wrap_long: true beside: 38.
                                                    width: Fit
                                                    body: "Split bill"
                                                    font_color: #x260B08
                                                    font_size: 14.
                                                }
                                                split_bill_help := InfoHelp{
                                                    tip: "Tap the dishes one guest pays for, then make their separate bill."
                                                }
                                            }
                                            split_help := WrapLabel{
                                                body: " "
                                                font_color: #x260B08
                                                font_size: 13.
                                                visible: false
                                            }
                                            ActionStack{
                                                split_go := StackPrimaryBtn{text: "Make separate bill"}
                                                split_cancel := StackSecondaryBtn{text: "Cancel"}
                                            }
                                        }
                                        table_move_panel := RoundedView{
                                            width: Fill height: Fit
                                            visible: false
                                            padding: Inset{left: 14. right: 14. top: 12. bottom: 12.}
                                            flow: Down spacing: 8
                                            draw_bg.color: #xFFF6EE
                                            draw_bg.border_radius: 14.
                                            draw_bg.border_size: 2.
                                            draw_bg.border_color: #xB43A12
                                            View{
                                                width: Fill height: Fit
                                                flow: Right spacing: 0
                                                align: Align{x: 0.0 y: 0.5}
                                                h_move_table := WrapLabel{
                                                    // Long words (a phone, a longer language) wrap beside the ℹ.
                                                    wrap_long: true beside: 38.
                                                    width: Fit
                                                    body: "Move / merge"
                                                    font_color: #x260B08
                                                    font_size: 14.
                                                }
                                                move_table_help := InfoHelp{
                                                    tip: "Move this table's order to a free table, or merge it into a running one."
                                                }
                                            }
                                            move_help := WrapLabel{
                                                body: ""
                                                font_color: #x260B08
                                                font_size: 13.
                                                visible: false
                                            }
                                            mod.widgets.ComboField{field: "move_table"
                                                move_target_input := ComboInput{empty_text: "Table name (e.g. D5, P2)"}
                                            }
                                            move_target_suggest := mod.widgets.SuggestList{field: "move_table"}
                                            move_pin_input := FieldInput{empty_text: "Manager PIN (only if asked)"}
                                            ActionStack{
                                                move_table_go := StackPrimaryBtn{text: "Move here"}
                                                merge_table_go := StackSecondaryBtn{text: "Merge into it"}
                                            }
                                        }
                                        // One sent line's Cancel / NC / Move: reason, cooked or
                                        // not, how many, where to, and a manager PIN when the
                                        // person's right says "with approval".
                                        line_action_panel := RoundedView{
                                            width: Fill height: Fit
                                            visible: false
                                            padding: Inset{left: 14. right: 14. top: 12. bottom: 12.}
                                            flow: Down spacing: 8
                                            draw_bg.color: #xFFF6EE
                                            draw_bg.border_radius: 14.
                                            draw_bg.border_size: 2.
                                            draw_bg.border_color: #xB43A12
                                            line_action_title := WrapLabel{
                                                body: "Cancel item"
                                                font_color: #x69090C
                                                font_size: 15.
                                            }
                                            // Inputs hide through their wrapper (TextInput has no
                                            // `visible`).
                                            line_reason_wrap := View{
                                                width: Fill height: Fit
                                                line_reason_input := FieldInput{empty_text: "Reason (e.g. guest changed mind, out of stock)"}
                                            }
                                            line_qty_wrap := View{
                                                width: Fill height: Fit
                                                line_qty_input := FieldInput{empty_text: "How many to cancel (blank = all)"}
                                            }
                                            line_cooked_wrap := View{
                                                width: Fill height: Fit
                                                flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    line_cooked_raw := SegBtn{text: "Not cooked yet"}
                                                    line_cooked_raw_on := SegBtnOn{text: "Not cooked yet" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    line_cooked_done := SegBtn{text: "Already cooked"}
                                                    line_cooked_done_on := SegBtnOn{text: "Already cooked" visible: false}
                                                }
                                            }
                                            line_target_wrap := View{
                                                width: Fill height: Fit
                                                mod.widgets.ComboField{field: "line_table"
                                                    line_target_input := ComboInput{empty_text: "Move to table (e.g. D5)"}
                                                }
                                                line_target_suggest := mod.widgets.SuggestList{field: "line_table"}
                                            }
                                            line_pin_input := FieldInput{empty_text: "Manager PIN (only if asked)"}
                                            ActionStack{
                                                line_action_back := StackSecondaryBtn{text: "Back"}
                                                line_action_go := StackPrimaryBtn{text: "Confirm"}
                                            }
                                        }
                                    }
                                    } // pos_page
                                } // pos_scroll
                                counter_dock := ScrollYView{
                                    width: 520 height: Fill
                                    View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        padding: Inset{bottom: 12.}
                                    ticket_body := RoundedView{
                                    width: Fill height: Fit
                                    flow: Down spacing: 10
                                    padding: Inset{left: 16. right: 16. top: 14. bottom: 14.}
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 16.
                                    draw_bg.border_size: 1.5
                                    draw_bg.border_color: #xD8C7BD

                                    // The bill: one big total (tap it to round), with the
                                    // menu-vs-applied detail only when lines were re-priced.
                                    RoundedView{
                                        width: Fill height: Fit
                                        padding: Inset{left: 14. right: 10. top: 8. bottom: 8.}
                                        flow: Right spacing: 10
                                        align: Align{y: 0.5}
                                        draw_bg.color: #xEFD2BC
                                        draw_bg.border_radius: 12.
                                        View{
                                            width: Fill height: Fit
                                            flow: Down spacing: 0
                                            total_word := Label{
                                                text: "Total"
                                                draw_text.color: #x260B08
                                                draw_text.text_style.font_size: 18.
                                            }
                                            cart_charge_caption := WrapLabel{
                                                selectable: false
                                                body: "ROUNDED"
                                                font_color: #xB43A12
                                                font_size: 10.
                                            }
                                        }
                                        cart_total_input := CartField{
                                            width: 140
                                            empty_text: "0"
                                            text: "0"
                                            draw_bg +: {
                                                border_color: #xB43A12
                                                border_color_hover: #x822801
                                                border_color_focus: #x69090C
                                                border_radius: 8.
                                                border_size: 1.
                                            }
                                            draw_text +: {
                                                color: #x822801
                                                color_hover: #x822801
                                                color_down: #x822801
                                                color_focus: #x822801
                                                color_empty: #x8A6A5C
                                                color_empty_hover: #x8A6A5C
                                                color_empty_focus: #x8A6A5C
                                                text_style +: {font_size: 16.}
                                            }
                                        }
                                    }
                                    total_detail := View{
                                        width: Fill height: Fit
                                        visible: false
                                        RoundedView{
                                            width: Fill height: Fit
                                            padding: Inset{left: 8. right: 8. top: 8. bottom: 8.}
                                            flow: Right spacing: 4
                                            draw_bg.color: #xEFD2BC
                                            draw_bg.border_radius: 12.
                                            View{
                                                width: Fill height: Fit
                                                flow: Down spacing: 2
                                                align: Align{x: 0.5}
                                                h_actual_total_cap := WrapLabel{
                                                    body: "ACTUAL TOTAL"
                                                    font_color: #x6B4A3F
                                                    font_size: 10.
                                                }
                                                cart_natural_label := WrapLabel{
                                                    body: "0"
                                                    font_color: #x260B08
                                                    font_size: 14.
                                                }
                                            }
                                            View{
                                                width: Fill height: Fit
                                                flow: Down spacing: 2
                                                align: Align{x: 0.5}
                                                h_applied_total_cap := WrapLabel{
                                                    body: "APPLIED TOTAL"
                                                    font_color: #x6B4A3F
                                                    font_size: 10.
                                                }
                                                cart_applied_label := WrapLabel{
                                                    body: "0"
                                                    font_color: #x260B08
                                                    font_size: 14.
                                                }
                                            }
                                        }
                                    }
                                    // Exclusive-tax shops quote net prices, so the strip above is
                                    // not what the customer pays — this line is.
                                    tax_estimate_label := WrapLabel{
                                        body: " "
                                        font_color: #xB43A12
                                        font_size: 13.
                                    }

                                    // Bill discount: 10% or an amount, always with a reason;
                                    // a manager's PIN when the person's right asks for it.
                                    discount_label := WrapLabel{
                                        body: " "
                                        font_color: #x69090C
                                        font_size: 13.
                                    }
                                    ActionStack{
                                        discount_toggle := StackLightBtn{text: "Discount"}
                                    }
                                    discount_panel := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: false
                                        discount_input := FieldInput{empty_text: "10% or 50"}
                                        discount_reason_input := FieldInput{empty_text: "Reason (e.g. regular guest, late food)"}
                                        discount_pin_input := FieldInput{empty_text: "Manager PIN (only if asked)"}
                                        ActionStack{
                                            discount_remove := StackSecondaryBtn{text: "Remove discount"}
                                            discount_apply := StackPrimaryBtn{text: "Apply discount"}
                                        }
                                    }
                                    // Bill type: one compact segmented row.
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 6
                                        lane_declared_wrap := View{width: Fill height: Fit flow: Overlay
                                            lane_declared := SegBtn{text: "Tax invoice"}
                                            lane_declared_on := SegBtnOn{text: "Tax invoice" visible: false}
                                        }
                                        lane_owner_wrap := View{width: Fill height: Fit flow: Overlay
                                            lane_owner := SegBtn{text: "Cash memo"}
                                            lane_owner_on := SegBtnOn{text: "Cash memo" visible: false}
                                        }
                                    }
                                    money_lane_label := WrapLabel{
                                        body: " "
                                        visible: false
                                    }
                                    // How they pay: one tap. A single method takes the
                                    // whole bill; Split opens the amounts. Visibility of
                                    // each wrap follows Settings → pay methods (Rajdhani:
                                    // Cash only by default).
                                    till_pay_scroll := FormScrollX{
                                        scroll_bars: mod.widgets.ScrollBars {
                                            show_scroll_x: true show_scroll_y: false
                                            scroll_bar_x: mod.widgets.ScrollBar{
                                                drag_scrolling: true
                                                mouse_capture_overload: true
                                                axis_lock: true
                                                bounce_at_start: false
                                                bounce_at_end: false
                                                bar_size: 6.
                                                min_handle_size: 24.
                                                draw_bg +: {
                                                    size: 4. border_radius: 2.
                                                    color: #xC9AFA2
                                                    color_hover: #x9A0E10
                                                    color_drag: #x69090C
                                                }
                                            }
                                        }
                                        till_pay_strip := View{
                                            width: Fit height: Fit
                                            flow: Right spacing: 4
                                            pm_cash_wrap := View{width: Fixed(76.) height: Fit flow: Overlay
                                                pm_cash := SegBtn{text: "Cash"}
                                                pm_cash_on := SegBtnOn{text: "Cash" visible: false}
                                            }
                                            pm_upi_wrap := View{width: Fixed(76.) height: Fit flow: Overlay
                                                pm_upi := SegBtn{text: "UPI"}
                                                pm_upi_on := SegBtnOn{text: "UPI" visible: false}
                                            }
                                            pm_card_wrap := View{width: Fixed(76.) height: Fit flow: Overlay
                                                pm_card := SegBtn{text: "Card"}
                                                pm_card_on := SegBtnOn{text: "Card" visible: false}
                                            }
                                            pm_credit_wrap := View{width: Fixed(88.) height: Fit flow: Overlay
                                                pm_credit := SegBtn{text: "Credit"}
                                                pm_credit_on := SegBtnOn{text: "Credit" visible: false}
                                            }
                                            pm_split_wrap := View{width: Fixed(76.) height: Fit flow: Overlay
                                                pm_split := SegBtn{text: "Split"}
                                                pm_split_on := SegBtnOn{text: "Split" visible: false}
                                            }
                                        }
                                    }
                                    split_panel := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: false
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{x: 0.0 y: 0.5}
                                            h_split_payment := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                    width: Fit
                                                body: "Split"
                                                font_color: #x260B08
                                                font_size: 14.
                                            }
                                            payment_help := InfoHelp{
                                                tip: "Split across cash / UPI / card / credit if needed. Credit needs a customer above."
                                            }
                                        }
                                        h_mix_type_hint_khaynjo := WrapLabel{
                                            body: ""
                                            font_color: #x6B4A3F
                                            font_size: 11.
                                            visible: false
                                        }
                                        mix_cash_input := FieldInput{empty_text: "Cash amount" input_mode: InputMode.Decimal}
                                        mix_upi_input := FieldInput{empty_text: "UPI amount" input_mode: InputMode.Decimal}
                                        mix_card_input := FieldInput{empty_text: "Card amount" input_mode: InputMode.Decimal}
                                        mix_credit_input := FieldInput{empty_text: "Credit / khata amount" input_mode: InputMode.Decimal}
                                    }
                                    // Settle & Save: cash handed over → change to return;
                                    // tip is the staff's (not a sale).
                                    cash_panel := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        tendered_input := FieldInput{empty_text: "Customer paid" input_mode: InputMode.Decimal}
                                        tip_input := FieldInput{empty_text: "Tip" input_mode: InputMode.Decimal}
                                        change_label := WrapLabel{
                                            body: " "
                                            font_color: #x260B08
                                            font_size: 14.
                                        }
                                    }
                                    // The bill's customer, optional, where the payment is
                                    // taken: name and/or phone, and Send via WhatsApp.
                                    till_customer_box := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        credit_chip := WrapLabel{
                                            body: "No customer yet — type a name, then tap Credit"
                                            font_color: #x260B08
                                            font_size: 13.
                                        }
                                        mod.widgets.ComboField{field: "customer_name"
                                            customer_name_input := ComboInput{
                                                empty_text: "Customer name"
                                            }
                                        }
                                        customer_name_suggest := mod.widgets.SuggestList{field: "customer_name"}
                                        customer_phone_input := FieldInput{empty_text: "Phone"}
                                        customer_use := StackLightBtn{text: "Add / use this name"}
                                        customer_clear := StackLightBtn{text: "Clear customer"}
                                        // Send this bill on WhatsApp on Take payment: a tick
                                        // this till keeps for the next bills, shown once
                                        // WhatsApp is connected. A bill goes only to a
                                        // customer with a number. One row of ticks, each
                                        // half the width: room for SMS beside WhatsApp.
                                        // One box per line: side by side, a phone cuts the labels.
                                        till_send_row := View{
                                            width: Fill height: Fit
                                            flow: Down spacing: 0
                                            visible: false
                                            till_wa_box := View{
                                                width: Fill height: 40
                                                flow: Overlay
                                                View{
                                                    width: Fill height: Fill
                                                    flow: Right spacing: 8
                                                    align: Align{y: 0.5}
                                                    View{
                                                        width: 22 height: 22
                                                        flow: Overlay
                                                        align: Align{x: 0.5 y: 0.5}
                                                        till_wa_check_off := RoundedView{
                                                            width: 20 height: 20
                                                            draw_bg.color: #xffffff
                                                            draw_bg.border_radius: 3.
                                                            draw_bg.border_size: 1.5
                                                            draw_bg.border_color: #x8A5A48
                                                        }
                                                        till_wa_check_on := RoundedView{
                                                            width: 20 height: 20
                                                            visible: false
                                                            flow: Overlay
                                                            align: Align{x: 0.5 y: 0.5}
                                                            draw_bg.color: #x9A0E10
                                                            draw_bg.border_radius: 3.
                                                            draw_bg.border_size: 0.
                                                            Label{
                                                                width: Fit height: Fit
                                                                padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                                                margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                                                text: "\u{2713}"
                                                                draw_text.color: #xffffff
                                                                draw_text.text_style.font_size: 12.
                                                            }
                                                        }
                                                    }
                                                    till_wa_label := Label{
                                                        width: Fit
                                                        text: "Send via WhatsApp"
                                                        draw_text.color: #x260B08
                                                        draw_text.text_style.font_size: 14.
                                                    }
                                                }
                                                // The whole box ticks and unticks, label too.
                                                till_wa_hit := SidebarToggleHit{text: ""}
                                            }
                                            till_sms_box := View{
                                                width: Fill height: 40
                                                flow: Overlay
                                                View{
                                                    width: Fill height: Fill
                                                    flow: Right spacing: 8
                                                    align: Align{y: 0.5}
                                                    View{
                                                        width: 22 height: 22
                                                        flow: Overlay
                                                        align: Align{x: 0.5 y: 0.5}
                                                        till_sms_check_off := RoundedView{
                                                            width: 20 height: 20
                                                            draw_bg.color: #xffffff
                                                            draw_bg.border_radius: 3.
                                                            draw_bg.border_size: 1.5
                                                            draw_bg.border_color: #x8A5A48
                                                        }
                                                        till_sms_check_on := RoundedView{
                                                            width: 20 height: 20
                                                            visible: false
                                                            flow: Overlay
                                                            align: Align{x: 0.5 y: 0.5}
                                                            draw_bg.color: #x9A0E10
                                                            draw_bg.border_radius: 3.
                                                            draw_bg.border_size: 0.
                                                            Label{
                                                                width: Fit height: Fit
                                                                padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                                                margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                                                text: "\u{2713}"
                                                                draw_text.color: #xffffff
                                                                draw_text.text_style.font_size: 12.
                                                            }
                                                        }
                                                    }
                                                    till_sms_label := Label{
                                                        width: Fit
                                                        text: "Send SMS"
                                                        draw_text.color: #x260B08
                                                        draw_text.text_style.font_size: 14.
                                                    }
                                                }
                                                till_sms_hit := SidebarToggleHit{text: ""}
                                            }
                                        }
                                    }
                                    ActionStack{
                                        show_upi_qr := StackLightBtn{text: "Show UPI QR"}
                                        pay_mix := PayBtn{text: "Take payment"}
                                    }
                                }
                                // Rounding note, saved customers and loyalty (the bill's
                                // customer itself is in the payment area above), once
                                // there is something on the ticket.
                                ticket_extras := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 10
                                    cart_round_hint := WrapLabel{
                                        body: ""
                                        font_color: #x260B08
                                        font_size: 12.
                                        visible: false
                                    }
                                    customers_empty_hint := WrapLabel{
                                        body: "Saved customers show up here for quick pick."
                                        font_color: #x260B08
                                        font_size: 12.
                                    }
                                    customer_list_sell := mod.widgets.CustomerList{till: true}
                                    // Loyalty / wallet / voucher — applied as a bill discount on Take payment.
                                    till_loyalty_panel := View{
                                        width: Fill height: Fit
                                        visible: false
                                        flow: Down spacing: 6
                                        till_loyalty_chip := WrapLabel{
                                            body: ""
                                            font_color: #x69090C
                                            font_size: 12.
                                        }
                                        FormFieldRow{
                                            till_loyalty_input := FieldInput{empty_text: "Points to redeem"}
                                            till_wallet_input := FieldInput{empty_text: "Wallet ₹ to spend" input_mode: InputMode.Decimal}
                                        }
                                        FormFieldRow{
                                            till_voucher_input := FieldInput{empty_text: "Voucher code"}
                                            till_voucher_amt_input := FieldInput{empty_text: "Voucher ₹ (blank = all)" input_mode: InputMode.Decimal}
                                        }
                                        FormFieldRow{
                                            till_wallet_topup_input := FieldInput{empty_text: "Top-up wallet ₹" input_mode: InputMode.Decimal}
                                            till_voucher_issue_amt_input := FieldInput{empty_text: "Issue voucher ₹" input_mode: InputMode.Decimal}
                                        }
                                        till_voucher_issue_code := FieldInput{empty_text: "New voucher code"}
                                        ActionStack{
                                            till_apply_redeem := StackPrimaryBtn{text: "Apply on bill"}
                                            till_clear_redeem := StackLightBtn{text: "Clear redeem"}
                                            till_wallet_topup := StackLightBtn{text: "Top up wallet"}
                                            till_issue_voucher := StackLightBtn{text: "Issue voucher"}
                                        }
                                    }
                                    // Delivery orders: who takes it out (day report totals by them).
                                    delivery_by_box := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 0
                                        visible: false
                                        mod.widgets.ComboField{field: "delivery_by"
                                            delivery_by_input := ComboInput{empty_text: "Delivery by (rider or staff name)"}
                                        }
                                        delivery_by_suggest := mod.widgets.SuggestList{field: "delivery_by"}
                                    }
                                }
                                    } // counter dock inner
                                } // counter_dock
                                } // pos_ticket_row
                            } // pos_ticket
                        } // pos_screen

                        drafts_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 12
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 120.}
                                drafts_help := InfoHelp{
                                    tip: "Parked counter carts — not books until Take payment. Tap a card to resume on Order; Discard drops the draft. Day close does not clear these."
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Right{wrap: true} spacing: 8
                                    drafts_col_2 := ChipBtn{text: "2 col"}
                                    drafts_col_2_on := ChipBtnActive{text: "2 col" visible: false}
                                    drafts_col_3 := ChipBtn{text: "3 col"}
                                    drafts_col_3_on := ChipBtnActive{text: "3 col" visible: false}
                                    drafts_col_4 := ChipBtn{text: "4 col"}
                                    drafts_col_4_on := ChipBtnActive{text: "4 col" visible: false}
                                    // No Fill spacer before it: in a wrapping row the
                                    // spacer takes the rest of the line and this button
                                    // always dropped to a line of its own (2026-11-21).
                                    drafts_refresh := QuietFitBtn{text: "Refresh"}
                                }
                                drafts_summary := WrapLabel{
                                    width: Fill
                                    body: ""
                                    font_color: #x3A4554
                                    font_size: 13.
                                }
                                drafts_empty := WrapLabel{
                                    width: Fill
                                    body: "No drafts yet. On Counter, add dishes and tap Park draft."
                                    font_color: #x3A4554
                                    font_size: 14.
                                    visible: false
                                }
                                counter_drafts_list := mod.widgets.CounterDraftsList{}
                            }
                        }

                        floor_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 120.}
                                // Came here from the order desk to seat an order: say
                                // so, and offer the way back without choosing.
                                floor_pick_bar := RoundedView{
                                    width: Fill height: Fit
                                    visible: false
                                    padding: Inset{left: 16. right: 12. top: 10. bottom: 10.}
                                    flow: Right spacing: 12
                                    align: Align{y: 0.5}
                                    draw_bg.color: #x9A0E10
                                    draw_bg.border_radius: 14.
                                    floor_pick_label := WrapLabel{
                                        width: Fill
                                        selectable: false
                                        body: "Pick a table for this order"
                                        font_color: #xFFFFFF
                                        font_size: 15.
                                    }
                                    floor_pick_back := Button{
                                        text: "Back to order"
                                        width: Fit height: 40
                                        padding: Inset{left: 16. right: 16. top: 6. bottom: 6.}
                                        draw_bg +: {
                                            color: #xFFFFFF
                                            color_hover: #xFBE3D3
                                            color_down: #xEFD2BC
                                            color_focus: #xFFFFFF
                                            border_radius: 10.
                                            border_size: 0.
                                        }
                                        draw_text +: {
                                            color: #x69090C
                                            color_hover: #x69090C
                                            color_down: #x69090C
                                            color_focus: #x69090C
                                            text_style +: {font_size: 14.}
                                        }
                                    }
                                }
                                floor_help := InfoHelp{
                                    tip: "Tap a table to open its order. Icons on the card: seat · free · bill · print · view. Active table uses a stronger border."
                                }
                                floor_bill_view := RoundedView{
                                    width: Fill height: Fit
                                    visible: false
                                    padding: Inset{left: 8. right: 8. top: 8. bottom: 12.}
                                    flow: Down spacing: 8
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 14.
                                    draw_bg.border_size: 1.
                                    draw_bg.border_color: #xE3D3C8
                                    // Same ReportText layout as printed day books —
                                    // WrapLabel flattened newlines into one paragraph.
                                    floor_bill_text := mod.widgets.ReportText{}
                                    floor_bill_close := StackSecondaryBtn{text: "Close bill" flow: Right}
                                }
                                // At a glance: busy tables, bills to collect, money on
                                // the floor.
                                floor_summary := WrapLabel{
                                    width: Fill
                                    body: " "
                                    font_color: #x3A2C26
                                    font_size: 14.
                                }
                                // Colour key — one line; scroll sideways if the
                                // labels do not fit (never wrap to a second line).
                                floor_legend := ScrollXView{
                                    width: Fill height: Fit
                                    padding: Inset{bottom: 4.}
                                    scroll_bars: mod.widgets.ScrollBars {
                                        show_scroll_x: true show_scroll_y: false
                                        scroll_bar_x: mod.widgets.ScrollBar{
                                            drag_scrolling: true
                                            mouse_capture_overload: true
                                            axis_lock: true
                                            bounce_at_start: false
                                            bounce_at_end: false
                                            bar_size: 6.
                                            min_handle_size: 24.
                                            draw_bg +: {
                                                size: 4.
                                                border_radius: 2.
                                                color: #xC9AFA2
                                                color_hover: #x9A0E10
                                                color_drag: #x69090C
                                            }
                                        }
                                    }
                                    View{
                                        width: Fit height: Fit
                                        // End pad clears the last key past the
                                        // phone edge / scroll gutter.
                                        padding: Inset{left: 0. right: 24. top: 0. bottom: 0.}
                                        flow: Right{wrap: false}
                                        spacing: 14
                                        align: Align{y: 0.5}
                                        View{
                                            width: Fit height: Fit
                                            flow: Right spacing: 6
                                            align: Align{y: 0.5}
                                            RoundedView{
                                                width: 16 height: 16
                                                draw_bg.color: #xFFFFFF
                                                draw_bg.border_radius: 4.
                                                draw_bg.border_size: 1.5
                                                draw_bg.border_color: #xD8C7BD
                                            }
                                            lg_free := Label{
                                                width: Fit
                                                text: "free"
                                                draw_text.color: #x3A2C26
                                                draw_text.text_style.font_size: 12.
                                            }
                                        }
                                        View{
                                            width: Fit height: Fit
                                            flow: Right spacing: 6
                                            align: Align{y: 0.5}
                                            RoundedView{
                                                width: 16 height: 16
                                                draw_bg.color: #xFFF4CC
                                                draw_bg.border_radius: 4.
                                                draw_bg.border_size: 1.5
                                                draw_bg.border_color: #xE8C200
                                            }
                                            lg_seated := Label{
                                                width: Fit
                                                text: "occupied"
                                                draw_text.color: #x3A2C26
                                                draw_text.text_style.font_size: 12.
                                            }
                                        }
                                        View{
                                            width: Fit height: Fit
                                            flow: Right spacing: 6
                                            align: Align{y: 0.5}
                                            RoundedView{
                                                width: 16 height: 16
                                                draw_bg.color: #xFFE9A8
                                                draw_bg.border_radius: 4.
                                                draw_bg.border_size: 1.5
                                                draw_bg.border_color: #xD9A400
                                            }
                                            lg_kitchen := Label{
                                                width: Fit
                                                text: "kitchen"
                                                draw_text.color: #x3A2C26
                                                draw_text.text_style.font_size: 12.
                                            }
                                        }
                                        View{
                                            width: Fit height: Fit
                                            flow: Right spacing: 6
                                            align: Align{y: 0.5}
                                            RoundedView{
                                                width: 16 height: 16
                                                draw_bg.color: #xFFC48A
                                                draw_bg.border_radius: 4.
                                                draw_bg.border_size: 1.5
                                                draw_bg.border_color: #xE06A00
                                            }
                                            lg_ready := Label{
                                                width: Fit
                                                text: "ready"
                                                draw_text.color: #x3A2C26
                                                draw_text.text_style.font_size: 12.
                                            }
                                        }
                                        View{
                                            width: Fit height: Fit
                                            flow: Right spacing: 6
                                            align: Align{y: 0.5}
                                            RoundedView{
                                                width: 16 height: 16
                                                draw_bg.color: #xCFE3FF
                                                draw_bg.border_radius: 4.
                                                draw_bg.border_size: 1.5
                                                draw_bg.border_color: #x3B7DD8
                                            }
                                            lg_eating := Label{
                                                width: Fit
                                                text: "eating"
                                                draw_text.color: #x3A2C26
                                                draw_text.text_style.font_size: 12.
                                            }
                                        }
                                        View{
                                            width: Fit height: Fit
                                            flow: Right spacing: 6
                                            align: Align{y: 0.5}
                                            RoundedView{
                                                width: 16 height: 16
                                                draw_bg.color: #xBFEBC8
                                                draw_bg.border_radius: 4.
                                                draw_bg.border_size: 1.5
                                                draw_bg.border_color: #x2E9E4F
                                            }
                                            lg_bill := Label{
                                                width: Fit
                                                text: "bill"
                                                draw_text.color: #x3A2C26
                                                draw_text.text_style.font_size: 12.
                                            }
                                        }
                                        View{
                                            width: Fit height: Fit
                                            flow: Right spacing: 6
                                            align: Align{y: 0.5}
                                            RoundedView{
                                                width: 16 height: 16
                                                draw_bg.color: #xE3DCD7
                                                draw_bg.border_radius: 4.
                                                draw_bg.border_size: 1.5
                                                draw_bg.border_color: #x8C7B72
                                            }
                                            lg_paid := Label{
                                                width: Fit
                                                text: "paid"
                                                draw_text.color: #x3A2C26
                                                draw_text.text_style.font_size: 12.
                                            }
                                        }
                                    }
                                }
                                // Areas as a sideways tab strip (‹ › when needed).
                                // Each tab's body below = that area's Columns + tables.
                                floor_area_strip := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    visible: false
                                    tabs := ChipStrip{
                                        // Drag a tab to swap (pointer_floor_area_drag): a mouse
                                        // drag pans this strip from whitespace only.
                                        scroll_bars: mod.widgets.ScrollBars {
                                            show_scroll_x: true show_scroll_y: false
                                            scroll_bar_x.drag_scrolling: true
                                            scroll_bar_x.axis_lock: true
                                            scroll_bar_x.bar_size: 4.
                                        }
                                        ChipStripRow{
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_0 := ChipBtn{text: " "}
                                                floor_area_0_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_1 := ChipBtn{text: " "}
                                                floor_area_1_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_2 := ChipBtn{text: " "}
                                                floor_area_2_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_3 := ChipBtn{text: " "}
                                                floor_area_3_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_4 := ChipBtn{text: " "}
                                                floor_area_4_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_5 := ChipBtn{text: " "}
                                                floor_area_5_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_6 := ChipBtn{text: " "}
                                                floor_area_6_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_7 := ChipBtn{text: " "}
                                                floor_area_7_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_8 := ChipBtn{text: " "}
                                                floor_area_8_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_9 := ChipBtn{text: " "}
                                                floor_area_9_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_10 := ChipBtn{text: " "}
                                                floor_area_10_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_11 := ChipBtn{text: " "}
                                                floor_area_11_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_12 := ChipBtn{text: " "}
                                                floor_area_12_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_13 := ChipBtn{text: " "}
                                                floor_area_13_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_14 := ChipBtn{text: " "}
                                                floor_area_14_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_15 := ChipBtn{text: " "}
                                                floor_area_15_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_16 := ChipBtn{text: " "}
                                                floor_area_16_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_17 := ChipBtn{text: " "}
                                                floor_area_17_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_18 := ChipBtn{text: " "}
                                                floor_area_18_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_19 := ChipBtn{text: " "}
                                                floor_area_19_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_20 := ChipBtn{text: " "}
                                                floor_area_20_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_21 := ChipBtn{text: " "}
                                                floor_area_21_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_22 := ChipBtn{text: " "}
                                                floor_area_22_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                floor_area_23 := ChipBtn{text: " "}
                                                floor_area_23_on := ChipBtnActive{text: " " visible: false}
                                            }
                                        }
                                    }
                                    View{
                                        width: Fill height: 52
                                        align: Align{x: 0.0 y: 0.5}
                                        chev_l := ChevronBtn{draw_bg.point: -1.0 visible: false}
                                    }
                                    View{
                                        width: Fill height: 52
                                        align: Align{x: 1.0 y: 0.5}
                                        chev_r := ChevronBtn{visible: false}
                                    }
                                }
                                // Columns + tables for the selected area. spacing: 0
                                // so the Columns↔tables whitespace is *inside*
                                // area_scroll's top pad (not a dead parent gap) —
                                // press-drag there pans with the Area. Keep the
                                // visual gap; see FloorList area_scroll padding.
                                floor_area_body := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 0
                                    // Columns + zoom (− / + / Auto) for this area (this device).
                                    // Phone: stack — Fixed(176)+44+44+72 in one Right
                                    // cropped Auto past the edge with no scroll.
                                    // Dropdown Fill; zoom row equal Fill shares.
                                    // Pick-only dropdown (no FieldInput / soft keyboard):
                                    // every value is already in the list. The list floats
                                    // in floor_cols_popup (window root, anchored here) so
                                    // opening it cannot stretch this row or shove the grid.
                                    // One quiet row (redesign 2026-11-13): tile size − + Auto,
                                    // then the Columns pick. Fixed widths first and the Fill pick
                                    // last (no flex-shrink). Was a full-width filled "4" bar plus a
                                    // full-width zoom row — ~90 px of chrome over the tables.
                                    floor_cols_row := View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        align: Align{y: 0.5}
                                        padding: Inset{top: 2. bottom: 2.}
                                        View{
                                            width: 52 height: Fit
                                            floor_zoom_out := SegBtn{text: "\u{f068}"}
                                        }
                                        View{
                                            width: 52 height: Fit
                                            floor_zoom_in := SegBtn{text: "\u{f067}"}
                                        }
                                        View{
                                            width: 96 height: Fit
                                            flow: Overlay
                                            floor_zoom_auto := SegBtn{text: "Auto"}
                                            floor_zoom_auto_on := SegBtnOn{text: "Auto" visible: false}
                                        }
                                        floor_cols_box := View{
                                            width: Fill height: Fit
                                            flow: Overlay
                                            align: Align{x: 0.0 y: 0.5}
                                            floor_cols_dd := StackLightBtn{
                                                text: "Columns"
                                                flow: Right
                                            }
                                            // FieldInput has no `visible`. Keep the legacy
                                            // id collapsed so SuggestField::input() still
                                            // resolves without opening an IME.
                                            View{width: Fill height: Fit visible: false
                                                floor_cols_input := FieldInput{
                                                    height: 0.
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                                    padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                                    empty_text: "Columns"
                                                }
                                            }
                                            // Last, Fill: takes the button's height.
                                            mod.widgets.PopupAnchor{key: "floor_cols"}
                                        }
                                    }
                                    // Tables for the selected area; sideways ScrollXView
                                    // inside FloorList when columns exceed the viewport.
                                    floor_scroll := View{
                                        width: Fill height: Fit
                                        padding: Inset{bottom: 8.}
                                        floor_list := mod.widgets.FloorList{}
                                    }
                                }
                                // Secondary Floor tools — collapsed by default so
                                // tables stay the hero (not a wall of ops text).
                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                    flow: Down spacing: 7
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 14.
                                    floor_ops_hdr := AccordionHdrBtn{text: "LOCAL OPS"}
                                    floor_ops_body := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: false
                                        floor_ops_label := mod.widgets.ReportText{}
                                        mod.widgets.ComboField{field: "floor_waiter"
                                            floor_waiter_filter := ComboInput{empty_text: "Filter floor by waiter name"}
                                        }
                                        floor_waiter_suggest := mod.widgets.SuggestList{field: "floor_waiter"}
                                    }
                                }
                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                    flow: Down spacing: 7
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 14.
                                    waitlist_hdr := AccordionHdrBtn{text: "WAITLIST"}
                                    waitlist_body := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: false
                                        waitlist_heading := WrapLabel{body: "Waitlist" font_color: #x260B08 font_size: 15. visible: false}
                                        FormCard{
                                            wait_name_input := FieldInput{empty_text: "Guest name"}
                                            FormFieldRow{
                                                wait_party_input := FieldInput{empty_text: "Party size"}
                                                wait_mins_input := FieldInput{empty_text: "Wait (min)"}
                                            }
                                            ActionStack{
                                                waitlist_add := StackPrimaryBtn{text: "Add to waitlist"}
                                            }
                                        }
                                    }
                                }
                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                    flow: Down spacing: 7
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 14.
                                    resv_hdr := AccordionHdrBtn{text: "RESERVATIONS"}
                                    resv_body := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: false
                                        resv_heading := WrapLabel{body: "Reservations" font_color: #x260B08 font_size: 15. visible: false}
                                        resv_list := mod.widgets.ResvList{}
                                        resv_empty := WrapLabel{body: " " font_color: #x6B4A3F font_size: 13.}
                                        FormCard{
                                            FormFieldRow{
                                                resv_name_input := FieldInput{empty_text: "Guest name"}
                                                resv_phone_input := FieldInput{empty_text: "Phone"}
                                            }
                                            FormFieldRow{
                                                resv_guests_input := FieldInput{empty_text: "Guests"}
                                                resv_when_input := FieldInput{empty_text: "When"}
                                            }
                                            mod.widgets.ComboField{field: "resv_table"
                                                resv_table_input := ComboInput{empty_text: "Table (optional)"}
                                            }
                                            resv_table_suggest := mod.widgets.SuggestList{field: "resv_table"}
                                            ActionStack{
                                                resv_add := StackPrimaryBtn{text: "Book"}
                                            }
                                        }
                                    }
                                }
                                RoundedView{
                                    width: Fill height: Fit
                                    padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                    flow: Down spacing: 7
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 14.
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        floor_add_hdr := AccordionHdrHitBtn{width: Fit text: "ADD TABLES"}
                                        floor_areas_help := InfoHelp{
                                            tip: "Areas are rooms or zones (Dine In, Parcel, AC …). Add an area first, then put tables in it — each area is a separate group on the floor."
                                        }
                                        floor_add_hdr_ext := AccordionHdrHitBtn{text: ""}
                                    }
                                    floor_add_body := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: false
                                        floor_add_heading := WrapLabel{
                                            width: Fit
                                            body: "Add a table"
                                            font_color: #x260B08
                                            font_size: 15.
                                            visible: false
                                        }
                                        area_new_input := FieldInput{empty_text: "New area / room (e.g. AC, Garden)"}
                                        area_new_add := NavBtn{text: "Add area"}
                                        table_name_input := FieldInput{empty_text: "Table name (e.g. Patio 1, Counter 2)"}
                                        // Areas group the floor (Dine In, Parcel, AC …); a
                                        // parcel waiting for pickup is a table too.
                                        mod.widgets.ComboField{field: "table_area"
                                            table_area_input := ComboInput{empty_text: "Area (e.g. Dine In, Parcel, AC)"}
                                        }
                                        table_area_suggest := mod.widgets.SuggestList{field: "table_area"}
                                        table_add := StackPrimaryBtn{text: "Add table"}
                                        table_range_input := FieldInput{empty_text: "Many at once: D1-D20"}
                                        table_range_add := NavBtn{text: "Add these tables"}
                                        // Fresh shops start with T1..T24 + Parcel P1..P24;
                                        // a floor of its own stays clear after Remove.
                                        table_remove_input := FieldInput{empty_text: "Remove: T1-T24, P1-P24, or one name"}
                                        table_remove_btn := DangerBtn{text: "Remove these tables"}
                                    }
                                }
                            }
                        }

                        kitchen_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 120.}
                                kitchen_help := InfoHelp{
                                    tip: "Kitchen tickets (KOT), newest last. Start → Ready → Done moves a ticket along. Tickets never show prices. Use Live / Recall / Stations tabs — do not bury tools under a long scroll."
                                }
                                // Live | Recall | Stations — one panel at a time
                                // (phone/desk; same SegBtn pattern as Bill|KOT).
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        kitchen_tab_live := SegBtn{text: "Live"}
                                        kitchen_tab_live_on := SegBtnOn{text: "Live" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        kitchen_tab_recall := SegBtn{text: "Recall"}
                                        kitchen_tab_recall_on := SegBtnOn{text: "Recall" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        kitchen_tab_stations := SegBtn{text: "Stations"}
                                        kitchen_tab_stations_on := SegBtnOn{text: "Stations" visible: false}
                                    }
                                }
                                kitchen_panel_live := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 10
                                    // Per-dish still-to-cook (ReportText rows, not one · wall).
                                    kitchen_counts := mod.widgets.ReportText{}
                                    kitchen_list := mod.widgets.KitchenList{}
                                    kitchen_empty := WrapLabel{
                                        body: "No open tickets. Send a KOT from the Ordering screen."
                                        font_color: #x6B4A3F
                                        font_size: 13.
                                    }
                                }
                                kitchen_panel_recall := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 10
                                    visible: false
                                    recently_done_heading := WrapLabel{body: "Recently done" font_color: #x260B08 font_size: 15. visible: false}
                                    recently_done_label := mod.widgets.ReportText{}
                                    recall_kot_input := FieldInput{empty_text: "KOT # to recall (or tap Recall below)"}
                                    recall_kot_btn := NavBtn{text: "Recall"}
                                }
                                kitchen_panel_stations := RoundedView{
                                    width: Fill height: Fit
                                    visible: false
                                    padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                    flow: Down spacing: 7
                                    draw_bg.color: #xffffff
                                    draw_bg.border_radius: 14.
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        stations_hdr := AccordionHdrHitBtn{width: Fit text: "KITCHEN STATIONS"}
                                        stations_help := InfoHelp{
                                            tip: "Add kitchen stations for dishes and KOT. On each station, attach its printers (found under Settings → Printers), set priority, and choose First that works or Print on all. Changes save as you go — no Save button."
                                        }
                                        stations_hdr_ext := AccordionHdrHitBtn{text: ""}
                                    }
                                    stations_body := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: true
                                        stations_heading := WrapLabel{
                                            width: Fit
                                            body: "Kitchen stations"
                                            font_color: #x260B08
                                            font_size: 15.
                                            visible: false
                                        }
                                        stations_label := mod.widgets.ReportText{}
                                        station_add_heading := WrapLabel{body: "Add a kitchen station" font_color: #x260B08 font_size: 15.}
                                        station_name_input := FieldInput{empty_text: "Station name (e.g. Tandoor, Fryer, Cold)"}
                                        station_add := StackPrimaryBtn{text: "Add station"}
                                        station_remove_heading := WrapLabel{body: "Remove a kitchen station" font_color: #x260B08 font_size: 15.}
                                        mod.widgets.ComboField{field: "station_remove"
                                            station_remove_input := ComboInput{empty_text: "Tap a station in the list to remove it"}
                                        }
                                        station_remove_suggest := mod.widgets.SuggestList{field: "station_remove"}
                                        // Pick removes immediately; button kept for typed + tap.
                                        station_remove := StackSecondaryBtn{text: "Remove station"}
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{y: 0.5}
                                            h_station_print := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit
                                                body: "Printers for this station"
                                                font_color: #x260B08
                                                font_size: 15.
                                            }
                                            station_print_help := InfoHelp{
                                                tip: "Pick a station, then attach one or more printers. ↑↓ sets try order. First that works stops after the first success; Print on all sends to every attached printer. Each change saves immediately."
                                            }
                                        }
                                        mod.widgets.ComboField{field: "station_print"
                                            station_print_input := ComboInput{empty_text: "Station to set printers"}
                                        }
                                        station_print_suggest := mod.widgets.SuggestList{field: "station_print"}
                                        station_print_mode_row := View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 6
                                            View{width: Fill height: Fit flow: Overlay
                                                station_print_first := SegBtn{text: "First that works"}
                                                station_print_first_on := SegBtnOn{text: "First that works" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                station_print_all := SegBtn{text: "Print on all"}
                                                station_print_all_on := SegBtnOn{text: "Print on all" visible: false}
                                            }
                                        }
                                        ActionStack{
                                            mod.widgets.ComboField{field: "station_vps"
                                                station_vps_dd := ComboFace{text: "Printers for this station"}
                                            }
                                        }
                                        station_vps_input := FieldInput{
                                            height: 0.
                                            margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                            padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                            empty_text: ""
                                        }
                                        station_vps_suggest := mod.widgets.StationCheckList{field: "station_vps"}
                                        station_print_summary := WrapLabel{
                                            width: Fill
                                            body: ""
                                            font_color: #x6B4A3F
                                            font_size: 12.
                                        }
                                    }
                                }
                            }
                        }

                        menu_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 14
                                padding: Inset{left: 22. right: 22. top: 16. bottom: 120.}
                                items_help_label := InfoHelp{
                                    tip: "Tap an item to edit it. New item clears the form. Sales already recorded keep the name they were charged with."
                                }
                                // Form errors and confirmations have to be visible
                                // where the form is: this screen had no status line,
                                // so "Name required" / "Set a price …" failed
                                // silently (2026-10-22).
                                // One line is kept for it even when empty: it appeared
                                // after the name was typed and pushed every field down
                                // under a finger on its way to Price (touch, 2026-12-28).
                                View{
                                    width: Fill height: Fit{min: FitBound.Abs(20.)}
                                    menu_status := WrapLabel{
                                        body: " "
                                        font_color: #x69090C
                                        font_size: 13.
                                    }
                                }
                                menu_mode_label := WrapLabel{body: "Adding a new item" font_color: #x69090C font_size: 14.}
                                menu_name_input := FieldInput{
                                    empty_text: "Item name"
                                }
                                // Picker under the name: opens when the field is
                                // focused (empty = browse every dish), typing searches
                                // our dishes and your menu, and the typed name itself
                                // is always the first row, so your own name is one
                                // tap. Draws nothing while closed.
                                dish_pick_list := mod.widgets.DishPickList{}
                                ActionStack{
                                }
                                // What this item is: cooked here, or bought and sold as
                                // is (counted in Inventory, offered on Buy).
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        menu_kind_dish := SegBtn{text: "Dish we make"}
                                        menu_kind_dish_on := SegBtnOn{text: "Dish we make" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        menu_kind_resale := SegBtn{text: "Bought & resold"}
                                        menu_kind_resale_on := SegBtnOn{text: "Bought & resold" visible: false}
                                    }
                                }
                                menu_aliases_input := FieldInput{
                                    empty_text: "Aliases — other names, comma separated"
                                }
                                FormFieldRow{
                                    menu_price_input := FieldInput{empty_text: "Price" input_mode: InputMode.Decimal}
                                    mod.widgets.ComboField{field: "menu_unit"
                                        menu_unit_input := ComboInput{empty_text: "Unit (blank = each)"}
                                    }
                                }
                                menu_unit_suggest := mod.widgets.SuggestList{field: "menu_unit"}
                                mod.widgets.ComboField{field: "menu_tax"
                                    menu_tax_input := ComboInput{
                                        empty_text: "Tax rate name or % — Standard, Reduced, 0, 5, 12, 18, 20"
                                    }
                                }
                                menu_tax_suggest := mod.widgets.SuggestList{field: "menu_tax"}
                                mod.widgets.ComboField{field: "category"
                                    menu_category_input := ComboInput{empty_text: "Category — search yours or type a new one"}
                                }
                                // Category picker: opens on tap / typing / ↓
                                // (never focus alone); typed name is always a row.
                                category_pick_list := mod.widgets.CategoryPickList{}
                                ActionStack{
                                }
                                mod.widgets.ComboField{field: "menu_station"
                                    menu_station_input := ComboInput{empty_text: "Kitchen station (optional, e.g. Tandoor — created if new)"}
                                }
                                menu_station_suggest := mod.widgets.SuggestList{field: "menu_station"}
                                // Variations (* pick one) and add-ons (+ multi), or a flat add-on list.
                                menu_modifiers_input := FieldInput{empty_text: "Options — Size*: Small=199, Large=399 | Toppings+3: Cheese=40"}
                                // Quick entry: Half / Full become items of their own
                                // (own UUID, price, stock, station), grouped by name.
                                menu_variations_input := FieldInput{empty_text: "Sizes as separate items (optional) — Half=120, Full=200"}
                                mod.widgets.ComboField{field: "menu_group"
                                    menu_group_input := ComboInput{empty_text: "Dish group (optional) — e.g. Paneer Tikka"}
                                }
                                menu_group_suggest := mod.widgets.SuggestList{field: "menu_group"}
                                // A dearer area (AC) or a parcel price; other areas pay
                                // the item price.
                                menu_area_prices_input := FieldInput{empty_text: "Area prices (optional) — AC=220, Parcel=210"}
                                menu_schedule_input := FieldInput{empty_text: "Hours / happy hour — Mon-Fri 07:00-11:00 or HappyHour 17:00-19:00=150"}
                                // What one portion takes off the shelf.
                                menu_recipe_input := FieldInput{empty_text: "Recipe (optional) — one portion uses: Rice=0.2, Paneer=0.15"}
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_item_photo := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                                    width: Fit
                                        body: "Photo"
                                        font_color: #x260B08
                                        font_size: 15.
                                    }
                                    item_photo_help := InfoHelp{
                                        tip: "Optional. Without a photo we show initials from the item name."
                                    }
                                }
                                // The thumb below shows the photo or the initials; the
                                // ℹ says initials come from the name — no hint line.
                                image_status := WrapLabel{
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                draft_preview := ThumbAvatar{
                                    width: 96 height: 96
                                    margin: Inset{top: 0. bottom: 0. left: 0. right: 0.}
                                }
                                ActionStack{
                                    image_clear := RowSecondaryBtn{text: "Clear photo"}
                                    image_pick := RowSecondaryBtn{text: "From my device"}
                                    image_food := RowPrimaryBtn{text: "Food photos"}
                                }
                                // Food photos carried in the app (food_photos.rs): search, a
                                // category strip and a grid; a tap puts the photo on the item.
                                food_photos_panel := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 8
                                    visible: false
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        h_food_photos := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                            width: Fit
                                            body: "Food photos"
                                            font_color: #x260B08
                                            font_size: 15.
                                        }
                                        food_photos_help := InfoHelp{
                                            tip: "Photos of 1,459 dishes, inside the app: no internet needed. Tap one to put it on this item."
                                        }
                                    }
                                    food_photos_search := FieldInput{empty_text: "Search food photos"}
                                    food_photos_cats := ChipStrip{
                                        ChipStripRow{
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_0 := ChipBtn{text: " "}
                                                fp_cat_0_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_1 := ChipBtn{text: " "}
                                                fp_cat_1_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_2 := ChipBtn{text: " "}
                                                fp_cat_2_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_3 := ChipBtn{text: " "}
                                                fp_cat_3_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_4 := ChipBtn{text: " "}
                                                fp_cat_4_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_5 := ChipBtn{text: " "}
                                                fp_cat_5_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_6 := ChipBtn{text: " "}
                                                fp_cat_6_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_7 := ChipBtn{text: " "}
                                                fp_cat_7_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_8 := ChipBtn{text: " "}
                                                fp_cat_8_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_9 := ChipBtn{text: " "}
                                                fp_cat_9_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_10 := ChipBtn{text: " "}
                                                fp_cat_10_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_11 := ChipBtn{text: " "}
                                                fp_cat_11_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_12 := ChipBtn{text: " "}
                                                fp_cat_12_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_13 := ChipBtn{text: " "}
                                                fp_cat_13_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_14 := ChipBtn{text: " "}
                                                fp_cat_14_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_15 := ChipBtn{text: " "}
                                                fp_cat_15_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_16 := ChipBtn{text: " "}
                                                fp_cat_16_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_17 := ChipBtn{text: " "}
                                                fp_cat_17_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_18 := ChipBtn{text: " "}
                                                fp_cat_18_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_19 := ChipBtn{text: " "}
                                                fp_cat_19_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_20 := ChipBtn{text: " "}
                                                fp_cat_20_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_21 := ChipBtn{text: " "}
                                                fp_cat_21_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_22 := ChipBtn{text: " "}
                                                fp_cat_22_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_23 := ChipBtn{text: " "}
                                                fp_cat_23_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_24 := ChipBtn{text: " "}
                                                fp_cat_24_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                fp_cat_25 := ChipBtn{text: " "}
                                                fp_cat_25_on := ChipBtnActive{text: " " visible: false}
                                            }
                                        }
                                    }
                                    food_photos_empty := WrapLabel{
                                        body: "No food photo matches. Try another word or category."
                                        font_color: #x6B4A3F
                                        font_size: 13.
                                        visible: false
                                    }
                                    food_photo_grid := mod.widgets.FoodPhotoGrid{}
                                    food_photos_close := RowSecondaryBtn{text: "Close food photos"}
                                }
                                // Add / Save closes the form, after every field
                                // and the photo — the last thing the owner does.
                                ActionStack{
                                    menu_new := StackSecondaryBtn{
                                        text: "New item"
                                        visible: false
                                    }
                                    menu_add := StackPrimaryBtn{text: "Add item"}
                                }
                                menu_empty := WrapLabel{
                                    body: "No items yet — add one above."
                                    font_color: #x260B08
                                    font_size: 14.
                                }
                                // A full menu is hundreds of dishes: find one by name.
                                menu_list_search := FieldInput{empty_text: "Find in your menu"}
                                // Shown while dishes have no price yet (a fresh
                                // template import): how many, and a filter to
                                // price them one after another.
                                menu_unpriced_note := WrapLabel{
                                    body: " "
                                    font_color: #x9A0E10
                                    font_size: 13.
                                    visible: false
                                }
                                menu_unpriced_btn := RowSecondaryBtn{text: "Show only dishes without a price" visible: false}
                                product_list_menu := mod.widgets.MenuList{}
                                // Remove is an archive, not a delete — these are
                                // the items taken off the menu, restorable
                                // exactly as they were. Hidden while none are.
                                h_removed_items := WrapLabel{body: "Removed items" font_color: #x260B08 font_size: 15.}
                                removed_help := WrapLabel{
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                }
                                removed_list := mod.widgets.RemovedList{}
                                h_your_categories := WrapLabel{body: "Your categories" font_color: #x260B08 font_size: 15.}
                                categories_help := WrapLabel{
                                    width: Fit
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                }
                                category_list := mod.widgets.CategoryList{}
                            }
                        }

                        // Money out — purchase + expense (peer of Sell).
                        // Money out, in the two shapes it takes: goods the kitchen
                        // received (raw material and resold goods — never its own
                        // dishes) and running costs. One card each.
                        buy_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 14
                                padding: Inset{left: 22. right: 22. top: 16. bottom: 120.}
                                buy_help := InfoHelp{
                                    tip: "Expense vouchers and supplier bills (money out). On-account stays on the party ledger."
                                }
                                buy_low_stock := WrapLabel{body: " " font_color: #x9A0E10 font_size: 14. visible: false}
                                FormCard{
                                    h_goods_received := WrapLabel{body: "Goods received" font_color: #x260B08 font_size: 17.}
                                    mod.widgets.ComboField{field: "buy_item"
                                        buy_item_input := ComboInput{empty_text: "Item name"}
                                    }
                                    buy_item_suggest := mod.widgets.SuggestList{field: "buy_item"}
                                    FormFieldRow{
                                        buy_qty_input := FieldInput{empty_text: "Qty" input_mode: InputMode.Decimal}
                                        mod.widgets.ComboField{field: "buy_unit"
                                            buy_unit_input := ComboInput{empty_text: "Unit"}
                                        }
                                    }
                                    buy_unit_suggest := mod.widgets.SuggestList{field: "buy_unit"}
                                    buy_cost_input := FieldInput{empty_text: "Unit cost" input_mode: InputMode.Decimal}
                                    mod.widgets.ComboField{field: "buy_supplier"
                                        buy_supplier_input := ComboInput{empty_text: "Supplier name (or party)"}
                                    }
                                    buy_supplier_suggest := mod.widgets.SuggestList{field: "buy_supplier"}
                                    // The chips (or the default, Supplier) set it — never typed.
                                    View{
                                        width: Fill height: Fit
                                        visible: false
                                        buy_party_kind := FieldInput{empty_text: "New party kind (Supplier)"}
                                    }
                                    buy_note_input := FieldInput{empty_text: "Note (optional)"}
                                    buy_pay_mode_scroll := FormScrollX{
                                        scroll_bars: mod.widgets.ScrollBars {
                                            show_scroll_x: true show_scroll_y: false
                                            scroll_bar_x: mod.widgets.ScrollBar{
                                                drag_scrolling: true
                                                mouse_capture_overload: true
                                                axis_lock: true
                                                bounce_at_start: false
                                                bounce_at_end: false
                                                bar_size: 6.
                                                min_handle_size: 24.
                                                draw_bg +: {
                                                    size: 4. border_radius: 2.
                                                    color: #xC9AFA2
                                                    color_hover: #x9A0E10
                                                    color_drag: #x69090C
                                                }
                                            }
                                        }
                                        View{
                                            width: Fit height: Fit
                                            flow: Right spacing: 6
                                            View{width: Fixed(120.) height: Fit flow: Overlay
                                                buy_paid := SegBtn{text: "Paid now"}
                                                buy_paid_on := SegBtnOn{text: "Paid now" visible: false}
                                            }
                                            View{width: Fixed(168.) height: Fit flow: Overlay
                                                buy_on_account := SegBtn{text: "On account (AP)"}
                                                buy_on_account_on := SegBtnOn{text: "On account (AP)" visible: false}
                                            }
                                        }
                                    }
                                    ActionStack{
                                        buy_purchase := StackPrimaryBtn{text: "Record purchase"}
                                    }
                                }
                                FormCard{
                                    h_buy_expense := WrapLabel{body: "Expense" font_color: #x260B08 font_size: 17.}
                                    buy_expense_amount := FieldInput{empty_text: "Amount" input_mode: InputMode.Decimal}
                                    buy_expense_note := FieldInput{empty_text: "Note (fuel, rent, …)"}
                                    // Paid in as many ways as it was: one row per way; a
                                    // blank amount takes what is left.
                                    buy_parts := mod.widgets.PartsList{}
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 10
                                        align: Align{y: 0.5}
                                        buy_parts_status := WrapLabel{
                                            width: Fill
                                            body: ""
                                            font_color: #x6B4A3F
                                            font_size: 13.
                                        }
                                        buy_parts_add := Button{
                                            text: "+ Add another way"
                                            width: Fit height: 40
                                            padding: Inset{left: 14. right: 14. top: 6. bottom: 6.}
                                            draw_bg +: {
                                                color: #xffffff
                                                color_hover: #xFBE3D3
                                                color_down: #xEFD2BC
                                                color_focus: #xffffff
                                                border_color: #xD8BBA6
                                                border_radius: 10.
                                                border_size: 1.
                                            }
                                            draw_text +: {
                                                color: #x69090C
                                                color_hover: #x69090C
                                                color_down: #x69090C
                                                color_focus: #x69090C
                                                text_style +: {font_size: 13.}
                                            }
                                        }
                                    }
                                    ActionStack{
                                        buy_expense_add := StackPrimaryBtn{text: "Save expense"}
                                    }
                                    // The bill for the expense just saved (its note is the
                                    // Note above — no second note field).
                                    View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        expense_attach_photo := StackLightBtn{text: "Attach bill photo"}
                                        expense_attach_pdf := StackLightBtn{text: "Attach PDF"}
                                    }
                                }
                            }
                        }


                        sales_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 120.}
                                sales_help := InfoHelp{
                                    tip: "Select a sale to amend, void, or refund. Amendments keep full history. Rounded Total starts equal to Applied — edit only to round. Void and refund may need an Owner or Manager PIN."
                                }
                                // The day's sales first; the picked sale's details
                                // (copy, print, amend, void, refund, notes) under them.
                                sale_list := mod.widgets.SaleList{}
                                sale_detail := FormCard{
                                    visible: false
                                    sale_selected_label := WrapLabel{
                                        body: "No sale selected"
                                        font_color: #x260B08
                                        font_size: 13.
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        receipt_share_btn := NavBtn{text: "Copy receipt"}
                                        receipt_whatsapp_btn := NavBtn{text: "Share WhatsApp"}
                                        receipt_whatsapp_cloud_btn := NavBtn{text: "Send via WhatsApp" visible: false}
                                        receipt_print_btn := NavBtn{text: "Print / open"}
                                    }
                                    amend_cart_list := mod.widgets.CartList{}
                                    amend_natural_label := WrapLabel{
                                        body: "Actual Total 0"
                                        font_color: #x260B08
                                        font_size: 13.
                                    }
                                    amend_applied_label := WrapLabel{
                                        body: "Applied Total 0"
                                        font_color: #x260B08
                                        font_size: 13.
                                    }
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 8
                                            align: Align{y: 0.5}
                                            h_rounded_total := WrapLabel{
                                                body: "Rounded Total"
                                                font_color: #xB43A12
                                                font_size: 14.
                                            }
                                            amend_total_input := CartField{
                                            padding: Inset{left: 14. right: 14. top: 14. bottom: 14.}
                                            empty_text: "0"
                                            text: "0"
                                            draw_bg +: {
                                                border_color: #xB43A12
                                                border_color_hover: #x822801
                                                border_color_focus: #x69090C
                                                border_radius: 12.
                                                border_size: 2.
                                            }
                                            draw_text +: {
                                                color: #x822801
                                                color_hover: #x822801
                                                color_down: #x822801
                                                color_focus: #x822801
                                                color_empty: #x8A6A5C
                                                color_empty_hover: #x8A6A5C
                                                color_empty_focus: #x8A6A5C
                                                text_style +: {font_size: 16.}
                                            }
                                        }
                                    }
                                    amend_round_hint := WrapLabel{
                                        body: ""
                                        font_color: #x260B08
                                        font_size: 12.
                                        visible: false
                                    }
                                    amend_pay_scroll := FormScrollX{
                                        scroll_bars: mod.widgets.ScrollBars {
                                            show_scroll_x: true show_scroll_y: false
                                            scroll_bar_x: mod.widgets.ScrollBar{
                                                drag_scrolling: true
                                                mouse_capture_overload: true
                                                axis_lock: true
                                                bounce_at_start: false
                                                bounce_at_end: false
                                                bar_size: 6.
                                                min_handle_size: 24.
                                                draw_bg +: {
                                                    size: 4. border_radius: 2.
                                                    color: #xC9AFA2
                                                    color_hover: #x9A0E10
                                                    color_drag: #x69090C
                                                }
                                            }
                                        }
                                        View{
                                            width: Fit height: Fit
                                            flow: Right spacing: 6
                                            View{width: Fixed(76.) height: Fit flow: Overlay
                                                amend_pay_cash := SegBtn{text: "Cash"}
                                                amend_pay_cash_on := SegBtnOn{text: "Cash" visible: false}
                                            }
                                            View{width: Fixed(76.) height: Fit flow: Overlay
                                                amend_pay_upi := SegBtn{text: "UPI"}
                                                amend_pay_upi_on := SegBtnOn{text: "UPI" visible: false}
                                            }
                                            View{width: Fixed(76.) height: Fit flow: Overlay
                                                amend_pay_card := SegBtn{text: "Card"}
                                                amend_pay_card_on := SegBtnOn{text: "Card" visible: false}
                                            }
                                            // Only for a sale taken on credit (its ledger line follows
                                            // the amended total); a cash sale cannot become credit here.
                                            amend_pay_credit_box := View{width: Fixed(76.) height: Fit flow: Overlay visible: false
                                                amend_pay_credit := SegBtn{text: "Credit"}
                                                amend_pay_credit_on := SegBtnOn{text: "Credit" visible: false}
                                            }
                                        }
                                    }
                                    reason_input := FieldInput{
                                        empty_text: "Reason for amend / void / refund"
                                    }
                                    approval_pin_input := FieldInput{
                                        empty_text: "Manager PIN to approve (only if you cannot void)"
                                    }
                                    approval_hint := WrapLabel{
                                        body: " "
                                        font_color: #x6B4A3F
                                        font_size: 12.
                                        visible: false
                                    }
                                    ActionStack{
                                        amend_btn := StackPrimaryBtn{text: "Amend"}
                                        void_btn := DangerBtn{text: "Void"}
                                        refund_btn := DangerBtn{text: "Refund"}
                                    }
                                    sale_history_label := mod.widgets.ReportText{}
                                    h_notes_attach_sale := WrapLabel{body: "Notes & attachments (selected sale)" font_color: #x260B08 font_size: 15.}
                                    sale_attach_note := FieldInput{empty_text: "Extra note on this bill / sale"}
                                    ActionStack{
                                        sale_attach_add_note := RowSecondaryBtn{text: "Add note"}
                                        sale_attach_photo := RowSecondaryBtn{text: "Attach photo"}
                                        sale_attach_pdf := RowSecondaryBtn{text: "Attach PDF"}
                                    }
                                    sale_attach_hint := WrapLabel{
                                        width: Fit
                                        body: "(select a sale)"
                                        font_color: #x6B4A3F
                                        font_size: 12.
                                    }
                                    sale_attach_list := mod.widgets.ReportText{}
                                }
                            }
                        }

                        credit_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 120.}
                                credit_help := InfoHelp{
                                    tip: "Each party has a unique id (names may repeat). A Customer runs a khata tab (owes us); a Supplier sells us stock (we owe them); Both does the two. Khata and payables stay separate; net who-owes-whom is in Reports."
                                }
                                credit_summary_label := WrapLabel{
                                    body: ""
                                    font_color: #x260B08
                                    font_size: 13.
                                }
                                credit_recent_list := mod.widgets.ReportText{}
                                // New party, or the picked one being edited.
                                FormCard{
                                    party_selected_label := WrapLabel{
                                        body: ""
                                        font_color: #x9A0E10
                                        font_size: 13.
                                    }
                                    FormFieldRow{
                                        credit_add_name := FieldInput{empty_text: "Party name"}
                                        credit_add_phone := FieldInput{empty_text: "Phone"}
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        party_wa_ok_label := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                            width: Fit body: "WhatsApp OK" font_color: #x260B08 font_size: 14.
                                        }
                                        party_wa_ok_help := InfoHelp{
                                            tip: "Guest agreed to receive WhatsApp messages. A phone number alone is not consent."
                                        }
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 6
                                        View{width: Fill height: Fit flow: Overlay
                                            party_wa_ok_off := SegBtn{text: "No"}
                                            party_wa_ok_off_on := SegBtnOn{text: "No" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            party_wa_ok_on := SegBtn{text: "Yes"}
                                            party_wa_ok_on_on := SegBtnOn{text: "Yes" visible: false}
                                        }
                                    }
                                    credit_add_birthday := FieldInput{empty_text: "Birthday (MM-DD or YYYY-MM-DD)"}
                                    h_account_kind := WrapLabel{
                                        body: "Account kind (tap one)"
                                        font_color: #x6B4A3F
                                        font_size: 12.
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Right{wrap: true} spacing: 6
                                        View{width: Fit height: Fit flow: Overlay
                                            credit_kind_customer := SegBtn{width: Fit text: "Customer"}
                                            credit_kind_customer_on := SegBtnOn{width: Fit text: "Customer" visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            credit_kind_both := SegBtn{width: Fit text: "Both"}
                                            credit_kind_both_on := SegBtnOn{width: Fit text: "Both" visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            credit_kind_supplier := SegBtn{width: Fit text: "Supplier"}
                                            credit_kind_supplier_on := SegBtnOn{width: Fit text: "Supplier" visible: false}
                                        }
                                    }
                                    // Kept for the code that reads it; the chips (or the default,
                                    // Supplier) set it — never typed from memory.
                                    View{
                                        width: Fill height: Fit
                                        visible: false
                                        credit_add_kind := FieldInput{empty_text: "Roles (Customer, Supplier, Both…)"}
                                    }
                                    credit_add_btn := StackPrimaryBtn{text: "Add party"}
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        party_form_clear := RowSecondaryBtn{text: "New party (clear form)"}
                                        party_delete := DangerBtn{text: "Delete selected party"}
                                    }
                                }
                                // Local CRM: pick a guest segment, preview, queue SMS / WhatsApp
                                // intents (Net optional to deliver — never auto-blasts).
                                FormCard{
                                    crm_heading := WrapLabel{body: "Guests & messages" font_color: #x260B08 font_size: 15.}
                                    crm_help := WrapLabel{
                                        width: Fill
                                        body: ""
                                        font_color: #x6B4A3F
                                        font_size: 12.
                                        visible: false
                                    }
                                    // SegBtn is width:Fill — cannot sit in wrap:true (freezes UI).
                                    // Overlay idle/on pairs so the selected segment stays lit.
                                    ActionStack{
                                        View{width: Fill height: Fit flow: Overlay
                                            crm_seg_bday_week := SegBtn{text: "Birthday week"}
                                            crm_seg_bday_week_on := SegBtnOn{text: "Birthday week" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            crm_seg_bday_month := SegBtn{text: "Birthday month"}
                                            crm_seg_bday_month_on := SegBtnOn{text: "Birthday month" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            crm_seg_phone := SegBtn{text: "With phone"}
                                            crm_seg_phone_on := SegBtnOn{text: "With phone" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            crm_seg_loyalty := SegBtn{text: "Loyalty"}
                                            crm_seg_loyalty_on := SegBtnOn{text: "Loyalty" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            crm_seg_inactive := SegBtn{text: "Inactive"}
                                            crm_seg_inactive_on := SegBtnOn{text: "Inactive" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            crm_seg_top := SegBtn{text: "Top spenders"}
                                            crm_seg_top_on := SegBtnOn{text: "Top spenders" visible: false}
                                        }
                                    }
                                    crm_preview := mod.widgets.ReportText{}
                                    crm_message_input := FieldInput{empty_text: "Happy birthday {name}! You have {points} points."}
                                    ActionStack{
                                        crm_queue_sms := StackPrimaryBtn{text: "Queue SMS"}
                                        crm_queue_wa := StackLightBtn{text: "Queue WhatsApp"}
                                    }
                                }
                                customer_list_credit := mod.widgets.CustomerList{}
                                // Everything about the picked party: limit, money in and
                                // out, write-offs, notes. Hidden until one is picked.
                                party_detail := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 10
                                    visible: false
                                    FormCard{
                                    h_credit_limit_heading := WrapLabel{body: "Credit limit" font_color: #x260B08 font_size: 15.}
                                    FormFieldRow{
                                        credit_limit_input := FieldInput{empty_text: "Credit limit (0 = none)"}
                                        View{
                                            width: Fill height: Fit
                                            visible: false
                                            mod.widgets.ComboField{field: "credit_party"
                                                credit_limit_party := ComboInput{empty_text: "Party name (or use selected)"}
                                            }
                                        }
                                    }
                                    credit_party_suggest := mod.widgets.SuggestList{field: "credit_party"}
                                    ActionStack{
                                        credit_limit_set := RowSecondaryBtn{text: "Apply limit to party"}
                                    }
                                    }
                                    FormCard{
                                    h_pay_selected_heading := WrapLabel{body: "Pay selected (settle debt / take advance)" font_color: #x260B08 font_size: 15.}
                                    settle_amount_input := FieldInput{empty_text: "Amount received" input_mode: InputMode.Decimal}
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        settle_cash := NavBtn{text: "Pay cash"}
                                        settle_upi := NavBtn{text: "Pay UPI"}
                                        settle_card := NavBtn{text: "Pay card"}
                                    }
                                    settle_open_bills := mod.widgets.ReportText{}
                                    settle_bill_input := FieldInput{empty_text: "Against bill # above (optional)"}
                                    h_write_off_heading := WrapLabel{body: "Write off (clear without payment)" font_color: #x260B08 font_size: 15.}
                                    writeoff_amount_input := FieldInput{empty_text: "Amount (blank = full balance)" input_mode: InputMode.Decimal}
                                    writeoff_reason_input := FieldInput{empty_text: "Reason (required)"}
                                    credit_writeoff := NavBtn{text: "Write off / nil balance"}
                                    h_pay_ap_heading := WrapLabel{body: "Pay what we owe them (AP)" font_color: #x260B08 font_size: 15.}
                                    payable_amount_input := FieldInput{empty_text: "Amount we pay" input_mode: InputMode.Decimal}
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        payable_cash := NavBtn{text: "Pay AP cash"}
                                        payable_upi := NavBtn{text: "Pay AP UPI"}
                                        payable_card := NavBtn{text: "Pay AP card"}
                                    }
                                    payable_open_bills := mod.widgets.ReportText{}
                                    payable_bill_input := FieldInput{empty_text: "Against bill # above (optional)"}
                                    payable_writeoff := NavBtn{text: "Write off AP"}
                                    }
                                    FormCard{
                                    h_notes_attach_party := WrapLabel{body: "Notes & attachments" font_color: #x260B08 font_size: 15.}
                                    party_attach_note := FieldInput{empty_text: "Note / GSTIN / agreement reminder"}
                                    ActionStack{
                                        party_attach_add_note := RowSecondaryBtn{text: "Add note"}
                                        party_attach_photo := RowSecondaryBtn{text: "Attach photo"}
                                        party_attach_pdf := RowSecondaryBtn{text: "Attach PDF"}
                                    }
                                    party_attach_hint := WrapLabel{
                                        width: Fit
                                        body: "(select a party)"
                                        font_color: #x6B4A3F
                                        font_size: 12.
                                    }
                                    party_attach_list := mod.widgets.ReportText{}
                                    }
                                }
                            }
                        }

                        team_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 120.}
                                team_help := InfoHelp{
                                    tip: "Pick a job (Waiter / Counter / Kitchen / Manager), optional copy from someone who already works, then Add. Open screens and money actions only if this person differs. Everyone changes their own PIN below — Owner cannot change anyone else's."
                                }
                                // Hire / edit others — hidden when the signed-in
                                // person only has My PIN (Waiter, Kitchen, …).
                                team_admin_block := View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                staff_label := mod.widgets.ReportText{}
                                mod.widgets.ComboField{field: "team_pick"
                                    team_pick_input := ComboInput{empty_text: "Pick a person to edit — leave empty to add someone"}
                                }
                                team_pick_suggest := mod.widgets.SuggestList{field: "team_pick"}
                                // Same words as the field's placeholder — hidden (no repeat line).
                                team_pick_hint := WrapLabel{
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                team_hire_card := View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                FormCard{
                                staff_name_input := FieldInput{empty_text: "Staff name"}
                                staff_title_input := FieldInput{empty_text: "Role title (e.g. Captain, Head cook)"}
                                staff_pin_input := FieldInput{empty_text: "Starting PIN (4–12 digits)" input_mode: InputMode.Numeric}
                                h_permission_preset := WrapLabel{
                                    body: "Job"
                                    font_color: #x260B08
                                    font_size: 13.
                                }
                                h_preset_help_khaynjo := WrapLabel{
                                    width: Fill
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                // A restaurant's people: who takes orders, who takes
                                // money, who cooks, who manages.
                                // Wraps whole chips to a second line on a phone
                                // instead of splitting "Manager" inside a narrow
                                // fifth of the row (seen at 360 dp, 2026-12-24).
                                View{
                                    width: Fill height: Fit
                                    flow: Right{wrap: true} spacing: 6
                                    View{width: Fit height: Fit flow: Overlay
                                        staff_role_waiter := SegBtn{width: Fit text: "Waiter"}
                                        staff_role_waiter_on := SegBtnOn{width: Fit text: "Waiter" visible: false}
                                    }
                                    View{width: Fit height: Fit flow: Overlay
                                        staff_role_cashier := SegBtn{width: Fit text: "Cashier"}
                                        staff_role_cashier_on := SegBtnOn{width: Fit text: "Cashier" visible: false}
                                    }
                                    View{width: Fit height: Fit flow: Overlay
                                        staff_role_kitchen := SegBtn{width: Fit text: "Kitchen"}
                                        staff_role_kitchen_on := SegBtnOn{width: Fit text: "Kitchen" visible: false}
                                    }
                                    View{width: Fit height: Fit flow: Overlay
                                        staff_role_manager := SegBtn{width: Fit text: "Manager"}
                                        staff_role_manager_on := SegBtnOn{width: Fit text: "Manager" visible: false}
                                    }
                                    View{width: Fit height: Fit flow: Overlay
                                        staff_role_admin := SegBtn{width: Fit text: "Admin"}
                                        staff_role_admin_on := SegBtnOn{width: Fit text: "Admin" visible: false}
                                    }
                                }
                                // Hire only: optional copy of role/title/rights into
                                // this form — then Add creates a new id. Remove is
                                // not here (it belongs with the selected person below).
                                mod.widgets.ComboField{field: "team_copy_hire"
                                    staff_copy_hire_input := ComboInput{
                                        empty_text: "Copy setup from (optional)"
                                    }
                                }
                                staff_copy_hire_suggest := mod.widgets.SuggestList{field: "team_copy_hire"}
                                staff_copy_hire_btn := RowSecondaryBtn{text: "Use this person's setup"}
                                // Hire-only optional login — used by Add staff, not Apply.
                                h_optional_login_help := WrapLabel{
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                staff_login_input := FieldInput{empty_text: "Username (required, unique)"}
                                staff_password_input := FieldInput{empty_text: "Starting password (optional)"}
                                staff_add_cashier := StackPrimaryBtn{text: "Add staff"}
                                }
                                } // team_hire_card
                                FormCard{
                                // One form for the person you picked. Name, username,
                                // and password save with the job — not as extra forms.
                                // Hidden until a person is selected.
                                team_selected_setup := View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                visible: false
                                team_selected_label := WrapLabel{
                                    body: " "
                                    font_color: #x69090C
                                    font_size: 13.
                                }
                                staff_edit_name_input := FieldInput{empty_text: "Display name"}
                                staff_edit_login_input := FieldInput{empty_text: "Username"}
                                staff_edit_password_input := FieldInput{empty_text: "New password — leave blank to keep"}
                                // Only for someone with no PIN yet (an app template
                                // brings the team in without PINs): the Owner gives
                                // the first one; after that only they change it.
                                staff_first_pin_row := View{width: Fill height: Fit visible: false
                                    staff_edit_pin_input := FieldInput{
                                        empty_text: "Starting PIN (4–12 digits)"
                                        input_mode: InputMode.Numeric
                                    }
                                }
                                // Ids kept so an older session still finds them. Save does this work.
                                View{width: Fill height: Fit visible: false
                                    staff_rename_btn := RowSecondaryBtn{text: "Save name"}
                                    staff_set_login := RowSecondaryBtn{text: "Apply login to selected"}
                                }
                                // Owner row: name / username / password only — job block hidden.
                                team_owner_identity_hint := WrapLabel{
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 13.
                                    visible: false
                                }
                                // Screens, rights, stations, copy, remove — staff only.
                                team_job_setup := View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                mod.widgets.ComboField{field: "team_copy_edit"
                                    staff_copy_edit_input := ComboInput{
                                        empty_text: "Copy setup from another person"
                                    }
                                }
                                staff_copy_edit_suggest := mod.widgets.SuggestList{field: "team_copy_edit"}
                                staff_copy_edit_btn := RowSecondaryBtn{text: "Copy their setup onto selected"}
                                staff_deactivate := DangerBtn{text: "Remove selected"}
                                h_feature_access_help := WrapLabel{
                                    body: "What they can open (optional)"
                                    font_color: #x260B08
                                    font_size: 13.
                                }
                                // Tabs that scroll sideways: ‹ › at the ends, each only while there
                                // is more that way (sync_tab_chevrons).
                                feat_tabs := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    tabs := ChipStrip{
                                        ChipStripRow{
                                            View{width: Fit height: Fit flow: Overlay
                                                feat_sell := ChipBtn{text: "Sell"}
                                                feat_sell_on := ChipBtnActive{text: "Sell" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                feat_items := ChipBtn{text: "Items"}
                                                feat_items_on := ChipBtnActive{text: "Items" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                feat_sales := ChipBtn{text: "Sales"}
                                                feat_sales_on := ChipBtnActive{text: "Sales" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                feat_credit := ChipBtn{text: "Credit"}
                                                feat_credit_on := ChipBtnActive{text: "Credit" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                feat_floor := ChipBtn{text: "Floor"}
                                                feat_floor_on := ChipBtnActive{text: "Floor" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                feat_kitchen := ChipBtn{text: "Kitchen"}
                                                feat_kitchen_on := ChipBtnActive{text: "Kitchen" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                feat_team := ChipBtn{text: "Team"}
                                                feat_team_on := ChipBtnActive{text: "Team" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                feat_backup := ChipBtn{text: "Backup"}
                                                feat_backup_on := ChipBtnActive{text: "Backup" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                feat_inventory := ChipBtn{text: "Inventory"}
                                                feat_inventory_on := ChipBtnActive{text: "Inventory" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                feat_branches := ChipBtn{text: "Branches"}
                                                feat_branches_on := ChipBtnActive{text: "Branches" visible: false}
                                            }
                                        }
                                    }
                                    View{
                                        width: Fill height: 52
                                        align: Align{x: 0.0 y: 0.5}
                                        chev_l := ChevronBtn{draw_bg.point: -1.0 visible: false}
                                    }
                                    View{
                                        width: Fill height: 52
                                        align: Align{x: 1.0 y: 0.5}
                                        chev_r := ChevronBtn{visible: false}
                                    }
                                }
                                h_rights_help := WrapLabel{
                                    body: ""
                                    font_color: #x260B08
                                    font_size: 13.
                                }
                                // Each right: label + three SegBtn levels (tap sets, no cycle).
                                right_settle_lbl := WrapLabel{body: "Take payment" font_color: #x260B08 font_size: 13.}
                                View{width: Fill height: Fit flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        right_settle_allowed := SegBtn{text: "Allowed"}
                                        right_settle_allowed_on := SegBtnOn{text: "Allowed" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_settle_ask := SegBtn{text: "Ask"}
                                        right_settle_ask_on := SegBtnOn{text: "Ask" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_settle_deny := SegBtn{text: "No"}
                                        right_settle_deny_on := SegBtnOn{text: "No" visible: false}
                                    }
                                }
                                right_cancel_lbl := WrapLabel{body: "Cancel a sent item" font_color: #x260B08 font_size: 13.}
                                View{width: Fill height: Fit flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        right_cancel_allowed := SegBtn{text: "Allowed"}
                                        right_cancel_allowed_on := SegBtnOn{text: "Allowed" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_cancel_ask := SegBtn{text: "Ask"}
                                        right_cancel_ask_on := SegBtnOn{text: "Ask" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_cancel_deny := SegBtn{text: "No"}
                                        right_cancel_deny_on := SegBtnOn{text: "No" visible: false}
                                    }
                                }
                                right_nc_lbl := WrapLabel{body: "Complimentary (NC)" font_color: #x260B08 font_size: 13.}
                                View{width: Fill height: Fit flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        right_nc_allowed := SegBtn{text: "Allowed"}
                                        right_nc_allowed_on := SegBtnOn{text: "Allowed" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_nc_ask := SegBtn{text: "Ask"}
                                        right_nc_ask_on := SegBtnOn{text: "Ask" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_nc_deny := SegBtn{text: "No"}
                                        right_nc_deny_on := SegBtnOn{text: "No" visible: false}
                                    }
                                }
                                right_move_lbl := WrapLabel{body: "Move / merge tables" font_color: #x260B08 font_size: 13.}
                                View{width: Fill height: Fit flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        right_move_allowed := SegBtn{text: "Allowed"}
                                        right_move_allowed_on := SegBtnOn{text: "Allowed" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_move_ask := SegBtn{text: "Ask"}
                                        right_move_ask_on := SegBtnOn{text: "Ask" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_move_deny := SegBtn{text: "No"}
                                        right_move_deny_on := SegBtnOn{text: "No" visible: false}
                                    }
                                }
                                right_reprint_lbl := WrapLabel{body: "Print bill again" font_color: #x260B08 font_size: 13.}
                                View{width: Fill height: Fit flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        right_reprint_allowed := SegBtn{text: "Allowed"}
                                        right_reprint_allowed_on := SegBtnOn{text: "Allowed" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_reprint_ask := SegBtn{text: "Ask"}
                                        right_reprint_ask_on := SegBtnOn{text: "Ask" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_reprint_deny := SegBtn{text: "No"}
                                        right_reprint_deny_on := SegBtnOn{text: "No" visible: false}
                                    }
                                }
                                right_discount_lbl := WrapLabel{body: "Give a discount" font_color: #x260B08 font_size: 13.}
                                View{width: Fill height: Fit flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        right_discount_allowed := SegBtn{text: "Allowed"}
                                        right_discount_allowed_on := SegBtnOn{text: "Allowed" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_discount_ask := SegBtn{text: "Ask"}
                                        right_discount_ask_on := SegBtnOn{text: "Ask" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        right_discount_deny := SegBtn{text: "No"}
                                        right_discount_deny_on := SegBtnOn{text: "No" visible: false}
                                    }
                                }
                                // Kitchen stations this person may send / print KOTs to.
                                // Bill reprint above is bills only — not kitchen.
                                h_team_stations_help := WrapLabel{
                                    body: "Kitchen stations they may use"
                                    font_color: #x260B08
                                    font_size: 13.
                                }
                                // Always-open checklist while this person is selected
                                // (see SuggestField::TeamKotStations + sync_chrome).
                                // Hidden type-in anchor — FieldInput has no `visible`.
                                View{
                                    width: Fill height: 0.
                                    clip_y: true
                                    team_stations_anchor := FieldInput{
                                        height: 0.
                                    }
                                }
                                team_stations_list := mod.widgets.StationCheckList{field: "team_kot_stations"}
                                } // team_job_setup
                                feat_save := StackPrimaryBtn{text: "Save job setup"}
                                } // team_selected_setup
                                }
                                } // team_admin_block
                                FormCard{
                                h_change_my_pin_heading := WrapLabel{
                                    body: "My sign-in"
                                    font_color: #x260B08
                                    font_size: 15.
                                }
                                my_pin_input := FieldInput{empty_text: "New PIN (4–12 digits) — leave blank to keep"}
                                my_password_input := FieldInput{empty_text: "New password — leave blank to keep"}
                                change_my_pin := StackPrimaryBtn{text: "Update my sign-in"}
                                View{width: Fill height: Fit visible: false
                                    change_my_password := RowSecondaryBtn{text: "Update my password"}
                                }
                                }
                                // Owner-only. FieldInput ignores set_visible — hide
                                // the whole card with this wrapper (Waiter must never
                                // see Emergency PIN fields).
                                duress_owner_block := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 0
                                    visible: false
                                // Emergency unlock PIN: looks like a normal login
                                // but wipes books entries first (sales/ledgers/
                                // history). Menu, staff, settings, schema stay —
                                // never deletes the local server.
                                FormCard{
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_duress_heading := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit
                                        body: "Emergency unlock PIN (Owner only)"
                                        font_color: #x260B08
                                        font_size: 15.
                                    }
                                    h_duress_help := InfoHelp{
                                        tip: "Silent wipe when coerced. Off by default. At unlock, if this PIN is typed instead of a real staff PIN, trading books are wiped and the till opens as Owner looking normal — no prompt. Cloud is not deleted; pull is paused so history cannot refill. Never the same as anyone's PIN. Separate from Backup cloud wipe policy."
                                    }
                                }
                                duress_status := WrapLabel{
                                    width: Fit
                                    body: " "
                                    font_color: #x69090C
                                    font_size: 12.
                                }
                                duress_pin_input := FieldInput{
                                    empty_text: "Emergency PIN (4–12 digits)"
                                    is_password: true
                                }
                                duress_pin_confirm := FieldInput{
                                    empty_text: "Type again to confirm"
                                    is_password: true
                                }
                                save_duress_pin := StackPrimaryBtn{text: "Save emergency PIN"}
                                clear_duress_pin := RowSecondaryBtn{text: "Turn off emergency PIN"}
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_duress_cloud_heading := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit
                                        body: "Emergency server login (Owner only)"
                                        font_color: #x260B08
                                        font_size: 15.
                                    }
                                    h_duress_cloud_help := InfoHelp{
                                        tip: "Same silent wipe as the emergency PIN, for cloud / server username+password. If this login is used on Connect, trading books wipe with no prompt and login looks successful. Must not match your normal cloud email or staff logins."
                                    }
                                }
                                duress_cloud_status := WrapLabel{
                                    width: Fit
                                    body: " "
                                    font_color: #x69090C
                                    font_size: 12.
                                }
                                duress_cloud_user := FieldInput{
                                    empty_text: "Emergency username or email"
                                }
                                duress_cloud_password := FieldInput{
                                    empty_text: "Emergency password (6+)"
                                    is_password: true
                                }
                                duress_cloud_confirm := FieldInput{
                                    empty_text: "Type password again"
                                    is_password: true
                                }
                                save_duress_cloud := StackPrimaryBtn{text: "Save emergency server login"}
                                clear_duress_cloud := RowSecondaryBtn{text: "Turn off emergency server login"}
                                }
                                }
                            }
                        }

                        settings_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 12
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 120.}
                                settings_hub := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 8
                                    settings_hub_help := InfoHelp{
                                        tip: "Open one area at a time — language, printers, bill format, backup, and more."
                                    }
                                    // Grouped sections (owner, 2026-12-22): each card opens one
                                    // section; which screens sit on the side menu, and their
                                    // order, moved to its own "Side menu" page.
                                    settings_groups := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 12
                                        sg_card_shop := SettingsGroupCard{
                                            sg_head_shop := WrapLabel{body: "" font_color: #x9A0E10 font_size: 15.}
                                            sg_brand := SettingsGroupRow{}
                                            sg_country := SettingsGroupRow{}
                                            sg_language := SettingsGroupRow{}
                                        }
                                        sg_card_selling := SettingsGroupCard{
                                            sg_head_selling := WrapLabel{body: "" font_color: #x9A0E10 font_size: 15.}
                                            sg_pickers := SettingsGroupRow{}
                                            sg_units := SettingsGroupRow{}
                                            sg_selling := SettingsGroupRow{}
                                        }
                                        sg_card_printing := SettingsGroupCard{
                                            sg_head_printing := WrapLabel{body: "" font_color: #x9A0E10 font_size: 15.}
                                            sg_printers := SettingsGroupRow{}
                                            sg_bill := SettingsGroupRow{}
                                        }
                                        sg_card_people := SettingsGroupCard{
                                            sg_head_people := WrapLabel{body: "" font_color: #x9A0E10 font_size: 15.}
                                            sg_team := SettingsGroupRow{}
                                            sg_privacy := SettingsGroupRow{}
                                        }
                                        sg_card_devices := SettingsGroupCard{
                                            sg_head_devices := WrapLabel{body: "" font_color: #x9A0E10 font_size: 15.}
                                            sg_tills := SettingsGroupRow{}
                                            sg_backup := SettingsGroupRow{}
                                            sg_updates := SettingsGroupRow{}
                                            sg_diag := SettingsGroupRow{}
                                            sg_alerts := SettingsGroupRow{}
                                        }
                                        sg_card_cloud := SettingsGroupCard{
                                            sg_head_cloud := WrapLabel{body: "" font_color: #x9A0E10 font_size: 15.}
                                            sg_whatsapp := SettingsGroupRow{}
                                            sg_sms := SettingsGroupRow{}
                                            sg_cloud := SettingsGroupRow{}
                                        }
                                    }
                                    sg_side_menu := SettingsGroupRow{}
                                    // Staff who manage only their own PIN: this one row, no nav list.
                                    settings_hub_team_row := View{
                                        width: Fill height: Fit
                                        flow: Overlay
                                        settings_hub_team := SidebarNavRow{text: "Team & PINs" padding: Inset{left: 40. right: 16. top: 12. bottom: 12.}}
                                        View{
                                            width: Fit height: 48
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            Image{width: 22 height: 22 fit: ImageFit.Stretch src: crate_resource("self:resources/nav/team.webp")}
                                        }
                                    }
                                }
                                settings_detail_back := StackLightBtn{text: "Back" visible: false}
                                settings_panel_sidemenu := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    h_side_menu := WrapLabel{body: "Side menu" font_color: #x260B08 font_size: 16.}
                                    h_side_menu_help := WrapLabel{
                                        width: Fill
                                        body: ""
                                        font_color: #x260B08
                                        font_size: 12.
                                    }
                                    settings_nav_bulk := View{
                                        width: Fill height: Fit
                                        flow: Right
                                        spacing: 8
                                        sidebar_enable_all := NavBtn{text: "Enable All"}
                                        sidebar_disable_all := NavBtn{text: "Disable All"}
                                    }
                                    sidebar_nav_list := mod.widgets.SidebarNavList{}
                                }
                                settings_panel_language := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        settings_title := WrapLabel{body: "Language & currency" font_color: #x260B08 font_size: 16.}
                                    }
                                    locale_label := mod.widgets.ReportText{}
                                    h_language := WrapLabel{body: "Language" font_color: #x260B08 font_size: 15.}
                                    h_language_setup_hint := WrapLabel{
                                        width: Fill
                                        body: "Follow this device’s language, or pick one yourself."
                                        font_color: #x260B08
                                        font_size: 12.
                                    }
                                    ActionStack{
                                        View{
                                            width: Fill height: Fit
                                            flow: Overlay
                                            settings_lang_platform := StackSecondaryBtn{text: "Use platform native language"}
                                            settings_lang_platform_on := StackPrimaryBtn{text: "Use platform native language" visible: false}
                                        }
                                        View{
                                            width: Fill height: Fit
                                            flow: Overlay
                                            settings_lang_user := StackSecondaryBtn{text: "Use user selected language"}
                                            settings_lang_user_on := StackPrimaryBtn{text: "Use user selected language" visible: false}
                                        }
                                    }
                                    settings_lang_selected := WrapLabel{
                                        body: ""
                                        font_color: #x260B08
                                        font_size: 13.
                                    }
                                    language_list := mod.widgets.LanguageList{}
                                    h_currency := WrapLabel{body: "Currency" font_color: #x260B08 font_size: 15.}
                                    h_currency_use_help := WrapLabel{
                                        width: Fill
                                        body: "Scroll and tap Use for any supported currency."
                                        font_color: #x260B08
                                        font_size: 12.
                                    }
                                    currency_list := mod.widgets.CurrencyList{}
                                }
                                settings_panel_country := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    h_country_tax := WrapLabel{body: "Country & tax" font_color: #x260B08 font_size: 16.}
                                    h_country_pack_help := WrapLabel{
                                        width: Fill
                                        body: ""
                                        font_color: #x260B08
                                        font_size: 12.
                                        visible: false
                                    }
                                    FormCard{
                                    fiscal_label := mod.widgets.ReportText{}
                                    mod.widgets.ComboField{field: "country"
                                        country_code_input := ComboInput{
                                            empty_text: "Country code e.g. IN, GB, US, AE, BR"
                                        }
                                    }
                                    country_suggest := mod.widgets.SuggestList{field: "country"}
                                    ActionStack{
                                    }
                                    country_apply := StackPrimaryBtn{text: "Apply country pack"}
                                    country_hint := mod.widgets.ReportText{}
                                    }
                                    FormCard{
                                    // Where tax sits: one choice of two, the current one filled.
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 6
                                        View{width: Fill height: Fit flow: Overlay
                                            tax_inclusive_btn := SegBtn{text: "Tax inclusive"}
                                            tax_inclusive_btn_on := SegBtnOn{text: "Tax inclusive" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            tax_exclusive_btn := SegBtn{text: "Tax exclusive"}
                                            tax_exclusive_btn_on := SegBtnOn{text: "Tax exclusive" visible: false}
                                        }
                                    }
                                    business_tax_id_input := FieldInput{empty_text: "Business tax id"}
                                    service_bps_input := FieldInput{
                                        empty_text: "Service % optional 0/10/12"
                                    }
                                    fiscal_save := StackPrimaryBtn{text: "Save business id"}
                                    }
                                    FormCard{
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{x: 0.0 y: 0.5}
                                            h_tax_chrome := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit
                                                body: "Tax labels on till"
                                                font_color: #x260B08
                                                font_size: 15.
                                            }
                                            settings_tax_chrome_help := InfoHelp{
                                                tip: "When off, the order desk hides GST/tax estimate lines and GST-in-price placeholders. Tax rates and Country & tax settings stay — turn labels back on any time."
                                            }
                                        }
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 6
                                            View{width: Fill height: Fit flow: Overlay
                                                tax_chrome_on_btn := SegBtn{text: "Show"}
                                                tax_chrome_on_btn_on := SegBtnOn{text: "Show" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                tax_chrome_off_btn := SegBtn{text: "Hide"}
                                                tax_chrome_off_btn_on := SegBtnOn{text: "Hide" visible: false}
                                            }
                                        }
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{x: 0.0 y: 0.5}
                                            h_tax_invoice := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit
                                                body: "Tax invoice on till"
                                                font_color: #x260B08
                                                font_size: 15.
                                            }
                                            settings_tax_invoice_help := InfoHelp{
                                                tip: "When off, bills are Cash memo only and the Tax invoice / Cash memo chips are hidden on the order desk."
                                            }
                                        }
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 6
                                            View{width: Fill height: Fit flow: Overlay
                                                tax_invoice_on_btn := SegBtn{text: "Show"}
                                                tax_invoice_on_btn_on := SegBtnOn{text: "Show" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                tax_invoice_off_btn := SegBtn{text: "Hide"}
                                                tax_invoice_off_btn_on := SegBtnOn{text: "Hide" visible: false}
                                            }
                                        }
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{x: 0.0 y: 0.5}
                                            h_pay_methods := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit
                                                body: "Payment methods"
                                                font_color: #x260B08
                                                font_size: 15.
                                            }
                                            settings_pay_methods_help := InfoHelp{
                                                tip: "Which chips appear on Take payment. Cash always stays."
                                            }
                                        }
                                        // Five chips > phone width — scroll, don't
                                        // squash. FormScrollX adds top/bottom gap.
                                        pay_m_scroll := FormScrollX{
                                            scroll_bars: mod.widgets.ScrollBars {
                                                show_scroll_x: true show_scroll_y: false
                                                scroll_bar_x: mod.widgets.ScrollBar{
                                                    drag_scrolling: true
                                                    mouse_capture_overload: true
                                                    axis_lock: true
                                                    bounce_at_start: false
                                                    bounce_at_end: false
                                                    bar_size: 6.
                                                    min_handle_size: 24.
                                                    draw_bg +: {
                                                        size: 4. border_radius: 2.
                                                        color: #xC9AFA2
                                                        color_hover: #x9A0E10
                                                        color_drag: #x69090C
                                                    }
                                                }
                                            }
                                            pay_m_strip := View{
                                                width: Fit height: Fit
                                                flow: Right spacing: 4
                                                View{width: Fixed(108.) height: Fit flow: Overlay
                                                    pay_m_cash := SegBtn{text: "Cash"}
                                                    pay_m_cash_on := SegBtnOn{text: "Cash" visible: false}
                                                }
                                                View{width: Fixed(108.) height: Fit flow: Overlay
                                                    pay_m_upi := SegBtn{text: "UPI"}
                                                    pay_m_upi_on := SegBtnOn{text: "UPI" visible: false}
                                                }
                                                View{width: Fixed(108.) height: Fit flow: Overlay
                                                    pay_m_card := SegBtn{text: "Card"}
                                                    pay_m_card_on := SegBtnOn{text: "Card" visible: false}
                                                }
                                                View{width: Fixed(108.) height: Fit flow: Overlay
                                                    pay_m_credit := SegBtn{text: "Credit"}
                                                    pay_m_credit_on := SegBtnOn{text: "Credit" visible: false}
                                                }
                                                View{width: Fixed(108.) height: Fit flow: Overlay
                                                    pay_m_split := SegBtn{text: "Split"}
                                                    pay_m_split_on := SegBtnOn{text: "Split" visible: false}
                                                }
                                            }
                                        }
                                    }
                                    FormCard{
                                    // Title + ℹ (the explanation was a grey
                                    // paragraph under it — cluster text, 2026-11-14).
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        h_datetime_appearance := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                            width: Fit
                                            body: "Date & time appearance"
                                            font_color: #x260B08
                                            font_size: 15.
                                        }
                                        datetime_appearance_help := InfoHelp{
                                            tip: "Books keep year-first RFC3339 inside. These only change how dates and clocks look on bills, KOT, reports, and the screen."
                                        }
                                    }
                                    datetime_example_label := WrapLabel{
                                        width: Fill
                                        body: ""
                                        font_color: #x260B08
                                        font_size: 13.
                                    }
                                    h_date_order := WrapLabel{body: "Date order" font_color: #x260B08 font_size: 13.}
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 6
                                        View{width: Fill height: Fit flow: Overlay
                                            date_order_dmy := SegBtn{text: "D/M/Y"}
                                            date_order_dmy_on := SegBtnOn{text: "D/M/Y" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            date_order_mdy := SegBtn{text: "M/D/Y"}
                                            date_order_mdy_on := SegBtnOn{text: "M/D/Y" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            date_order_ymd := SegBtn{text: "Y-M-D"}
                                            date_order_ymd_on := SegBtnOn{text: "Y-M-D" visible: false}
                                        }
                                    }
                                    h_time_format := WrapLabel{body: "Clock" font_color: #x260B08 font_size: 13.}
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 6
                                        View{width: Fill height: Fit flow: Overlay
                                            time_format_24h := SegBtn{text: "24-hour"}
                                            time_format_24h_on := SegBtnOn{text: "24-hour" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            time_format_12h := SegBtn{text: "12-hour"}
                                            time_format_12h_on := SegBtnOn{text: "12-hour" visible: false}
                                        }
                                    }
                                    }
                                }
                                settings_panel_tills := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_extra_tills_heading := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit
                                        body: "Extra tills"
                                        font_color: #x260B08
                                        font_size: 16.
                                    }
                                    server_pair_help := InfoHelp{
                                        tip: "On the other device: Client Mode → Find server → enter this pairing code."
                                    }
                                }
                                h_other_devices_help_heading := WrapLabel{
                                    body: "Set up other devices"
                                    font_color: #x260B08
                                    font_size: 15.
                                    visible: false
                                }
                                h_other_devices_help := WrapLabel{
                                    width: Fill
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                // Big digits stay visible even when firewall/listen notes fill the status line.
                                // Display/copy only — not a TextInput (no soft keyboard). Tap Copy for clipboard.
                                pairing_code_value := WrapLabel{
                                    width: Fit
                                    body: " "
                                    font_color: #x260B08
                                    font_size: 28.
                                    selectable: true
                                    visible: false
                                }
                                server_pair_label := WrapLabel{
                                    width: Fill
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 13.
                                }
                                ActionStack{
                                    allow_extra_tills := RowPrimaryBtn{text: "Allow extra tills"}
                                    stop_extra_tills := RowSecondaryBtn{text: "Stop extra tills"}
                                    allow_firewall := RowPrimaryBtn{text: "Allow other devices to connect" visible: false}
                                }
                                autostart_btn := RowSecondaryBtn{text: "Start with this computer" visible: false}
                                copy_pair_code := RowSecondaryBtn{text: "Copy pairing code" visible: false}
                                new_pair_code := RowSecondaryBtn{text: "New pairing code" visible: false}
                                paired_list := mod.widgets.PairedList{}
                                // A paired device: its link, what waits, what was not accepted.
                                client_connection_btn := RowSecondaryBtn{text: "Connection to the shop" visible: false}
                                h_start_template := WrapLabel{body: "Product" font_color: #x260B08 font_size: 16.}
                                settings_tmpl_label := WrapLabel{
                                    body: "Khaynjo"
                                    font_color: #x6B4A3F
                                    font_size: 13.
                                }
                                h_product_only_khaynjo := WrapLabel{
                                    width: Fill
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                                                }
                                settings_panel_brand := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                FormCard{
h_your_brand := WrapLabel{body: "Your brand (in-app)" font_color: #x260B08 font_size: 16.}
                                h_brand_shown_help := WrapLabel{
                                    width: Fill
                                    body: ""
                                    font_color: #x260B08
                                    font_size: 12.
                                    visible: false
                                }
                                venue_title_input := FieldInput{empty_text: "Name of this place"}
                                org_name_input := FieldInput{empty_text: "Business name"}
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_venue_icon := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                                    width: Fit
                                        body: "App icon"
                                        font_color: #x260B08
                                        font_size: 15.
                                    }
                                    venue_icon_help := InfoHelp{
                                        tip: "Shown on screens inside the app. The installed app name and icon on this device stay as the platform listing."
                                    }
                                }
                                // The header mark shows the icon in use — no
                                // "Icon: Kumkaj mark (default)…" line.
                                venue_icon_status := WrapLabel{
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                ActionStack{
                                    venue_icon_pick := RowSecondaryBtn{text: "Choose icon"}
                                    venue_icon_clear := RowSecondaryBtn{text: "Clear icon"}
                                }
                                venue_brand_save := StackPrimaryBtn{text: "Save brand"}
                                }
                                FormCard{
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_print_brand := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                                    width: Fit
                                                    body: "Print brand kit" font_color: #x260B08 font_size: 18.}
                                    print_brand_help := InfoHelp{
                                        tip: "Optional stamp and payment QR images on bill faces and the LAN guest display. Dynamic UPI QR from the VPA on the bill still works when no payment QR image is set."
                                    }
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_stamp := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                                    width: Fit
                                                    body: "Stamp" font_color: #x260B08 font_size: 15.}
                                    print_stamp_help := InfoHelp{
                                        tip: "Optional stamp image on printed bills and the guest display."
                                    }
                                }
                                print_stamp_status := WrapLabel{
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                }
                                ActionStack{
                                    print_stamp_pick := StackSecondaryBtn{text: "Choose stamp"}
                                    print_stamp_clear := StackSecondaryBtn{text: "Clear stamp"}
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_payment_qr := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                                    width: Fit
                                                    body: "Payment QR" font_color: #x260B08 font_size: 15.}
                                    payment_qr_image_help := InfoHelp{
                                        tip: "Static QR on bills and guest display; otherwise paying uses a dynamic UPI QR from the VPA on the bill."
                                    }
                                }
                                payment_qr_status := WrapLabel{
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                }
                                ActionStack{
                                    payment_qr_pick := StackSecondaryBtn{text: "Choose payment QR"}
                                    payment_qr_clear := StackSecondaryBtn{text: "Clear payment QR"}
                                }
                                }
                                                                }
                                settings_panel_units := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                FormCard{
h_units_heading := WrapLabel{body: "Units" font_color: #x260B08 font_size: 16.}
                                h_units_help := WrapLabel{
                                    width: Fill
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                h_units_picker_help := WrapLabel{
                                    width: Fill
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                units_label := mod.widgets.ReportText{tappable: true}
                                FormFieldRow{
                                    unit_code_input := FieldInput{empty_text: "Code (bag)"}
                                    unit_name_input := FieldInput{empty_text: "Name (Bag)"}
                                }
                                ActionStack{
                                    unit_add := StackPrimaryBtn{text: "Add unit"}
                                }
                                }
                                FormCard{
                                mod.widgets.ComboField{field: "conv_from"
                                    conv_from_input := ComboInput{empty_text: "From code (bag)"}
                                }
                                conv_from_suggest := mod.widgets.SuggestList{field: "conv_from"}
                                mod.widgets.ComboField{field: "conv_to"
                                    conv_to_input := ComboInput{empty_text: "To code (kg)"}
                                }
                                conv_to_suggest := mod.widgets.SuggestList{field: "conv_to"}
                                conv_factor_input := FieldInput{empty_text: "Factor (1 bag → kg)"}
                                ActionStack{
                                    conv_add := StackPrimaryBtn{text: "Add conversion"}
                                }
                                }
                                                                }
                                settings_panel_pickers := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
sibling_pickers_heading := WrapLabel{body: "Areas · stations · tax rates" font_color: #x260B08 font_size: 18.}
                                sibling_pickers_help := WrapLabel{
                                    width: Fill
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                sibling_pickers_label := mod.widgets.ReportText{tappable: true}
                                FormCard{
                                station_manage_heading := WrapLabel{
                                    body: "Add or remove a kitchen station"
                                    font_color: #x260B08
                                    font_size: 15.
                                }
                                // Own ids (Kitchen screen already has station_*).
                                settings_station_name_input := FieldInput{empty_text: "Station name (e.g. Tandoor, Fryer, Cold)"}
                                settings_station_add := StackPrimaryBtn{text: "Add station"}
                                mod.widgets.ComboField{field: "settings_station_remove"
                                    settings_station_remove_input := ComboInput{empty_text: "Station name to remove"}
                                }
                                settings_station_remove_suggest := mod.widgets.SuggestList{field: "settings_station_remove"}
                                settings_station_remove := StackSecondaryBtn{text: "Remove station"}
                                }
                                FormCard{
                                bulk_price_heading := WrapLabel{ width: Fit
                                                    body: "Bulk menu price" font_color: #x260B08 font_size: 18.}
                                mod.widgets.ComboField{field: "bulk_cat"
                                    bulk_cat_input := ComboInput{empty_text: "Category name"}
                                }
                                bulk_cat_suggest := mod.widgets.SuggestList{field: "bulk_cat"}
                                FormFieldRow{
                                    bulk_pct_input := FieldInput{empty_text: "% change"}
                                    bulk_set_input := FieldInput{empty_text: "Or set ₹" input_mode: InputMode.Decimal}
                                }
                                ActionStack{
                                    bulk_price_apply := StackPrimaryBtn{text: "Apply bulk price"}
                                }
                                }
                                settings_lan_help := InfoHelp{
                                    tip: "On this shop’s Wi‑Fi, guest pages work for display board, tokens, expo, kiosk, table QR, and feedback. Guests on mobile data need Cloud later. Card terminal / payment link is optional when the internet is up — it never blocks the counter."
                                }
                                                                }
                                settings_panel_printers := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    FormCard{
                                    printers_panel_help := InfoHelp{
                                        tip: "Find lists the printers this device can use and saves them for this shop. Bill printers: Bill & KOT format → Bill. Kitchen: Kitchen → Kitchen stations."
                                    }
                                    View{width: Fit height: Fit flow: Overlay visible: false
                                        kot_print_off := ChipBtn{text: "Auto-print kitchen tickets: Off"}
                                        kot_print_on := ChipBtnActive{text: "Auto-print kitchen tickets: On" visible: false}
                                    }
                                    // Legacy id — must stay hidden (no second “Printers” title).
                                    printers_find_help := InfoHelp{
                                        tip: ""
                                        visible: false
                                    }
                                    ActionStack{
                                        find_printers_btn := StackSecondaryBtn{text: "Find printers" flow: Down}
                                    }
                                    find_printers_cancel := QuietFitBtn{text: "Cancel" visible: false}
                                    printers_found_label := WrapLabel{
                                        width: Fill
                                        body: ""
                                        font_color: #x6B4A3F
                                        font_size: 12.
                                    }
                                    // The saved printers, each `name · paper`, in one list (owner
                                    // 2026-11-16: the printer owns its paper). Tapping one opens its
                                    // Width / Length where it sits (one list in two parts around the open one,
                                    // as the Bill lines; docs/PRINTER.md § Paper and preview).
                                    printers_rows := mod.widgets.PrinterPaperRows{part: "before" visible: false}
                                    printer_paper_editor := RoundedView{
                                        width: Fill height: Fit flow: Down spacing: 8 visible: false
                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 8.}
                                        padding: Inset{left: 12. right: 12. top: 10. bottom: 12.}
                                        draw_bg.color: #xFFF8F4
                                        draw_bg.border_radius: 12.
                                        draw_bg.border_size: 1.5
                                        draw_bg.border_color: #x9A0E10
                                        View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                            h_printer_paper := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit body: "Virtual paper" font_color: #x260B08 font_size: 14.
                                            }
                                            printer_paper_help := InfoHelp{tip: " "}
                                        }
                                        // Row by row — what the printer's driver reports (read-only; "N/A"
                                        // when nothing reported it), then the virtual paper the owner sets
                                        // (owner, 2026-11-17) — so the two boxes stay level whatever the
                                        // labels' lengths, in any language at any width.
                                        View{width: Fill height: Fit flow: Down spacing: 4
                                            View{width: Fill height: Fit flow: Right spacing: 8
                                                h_printer_reported_w := WrapLabel{width: Fill body: "Reported width (mm)" font_color: #x6B4A3F font_size: 12.}
                                                h_printer_reported_l := WrapLabel{width: Fill body: "Reported length (mm)" font_color: #x6B4A3F font_size: 12.}
                                            }
                                            View{width: Fill height: Fit flow: Right spacing: 8
                                                printer_reported_w := WrapLabel{width: Fill body: "N/A" font_color: #x260B08 font_size: 14.}
                                                printer_reported_l := WrapLabel{width: Fill body: "N/A" font_color: #x260B08 font_size: 14.}
                                            }
                                            View{width: Fill height: Fit flow: Right spacing: 8
                                                h_printer_paper_w := WrapLabel{width: Fill body: "Virtual width (mm)" font_color: #x6B4A3F font_size: 12.}
                                                h_printer_paper_l := WrapLabel{width: Fill body: "Virtual length (mm)" font_color: #x6B4A3F font_size: 12.}
                                            }
                                            View{width: Fill height: Fit flow: Right spacing: 8
                                                printer_paper_w_input := FieldInput{width: Fill empty_text: ""}
                                                printer_paper_l_input := FieldInput{width: Fill empty_text: ""}
                                            }
                                        }
                                        // The thermal head's width in dots (ESC/POS): typed, or one of the
                                        // three common heads — 58 mm 384, 80 mm 576, 104 mm 832 — as
                                        // chips that are only numbers (nothing to translate).
                                        // docs/PRINTER.md § How the job is sent.
                                        View{width: Fill height: Fit flow: Down spacing: 4
                                            margin: Inset{left: 0. right: 0. top: 8. bottom: 0.}
                                            View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                                h_printer_head := WrapLabel{
                                                    // Long words (a phone, a longer language) wrap beside the ℹ.
                                                    wrap_long: true beside: 38.
                                                    width: Fit body: "Print head width (dots)" font_color: #x6B4A3F font_size: 12.
                                                }
                                                printer_head_help := InfoHelp{tip: " "}
                                            }
                                            View{width: Fill height: Fit flow: Right{wrap: true} spacing: 8 align: Align{y: 0.5}
                                                printer_head_input := FieldInput{width: 120 empty_text: ""}
                                                head_dots_384 := ChipBtn{text: "384"}
                                                head_dots_576 := ChipBtn{text: "576"}
                                                head_dots_832 := ChipBtn{text: "832"}
                                            }
                                        }
                                    }
                                    printers_after_rows := mod.widgets.PrinterPaperRows{part: "after" visible: false}
                                    // The saved printers, names only — Find fills and saves
                                    // them (printers.json). Owner 2026-11-13: this screen is
                                    // Find + the list, nothing else (no per-printer send
                                    // method, no test-page picker; Test bill / Test KOT live
                                    // under Bill & KOT format). Hidden while empty.
                                    printers_pool_label := mod.widgets.ReportText{visible: false}
                                    printers_delivery_list := mod.widgets.PrinterDeliveryList{visible: false}
                                    // Legacy — Find used to mirror the pool in a second list.
                                    printers_found_list := mod.widgets.ReportText{visible: false}
                                    printers_pool_help := InfoHelp{tip: " " visible: false}
                                    mod.widgets.ComboField{field: "test_printers"
                                        printers_test_dd := ComboFace{text: "Printers for a test page" visible: false}
                                    }
                                    printers_test_input := FieldInput{
                                        height: 0.
                                        empty_text: ""
                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                    }
                                    printers_test_suggest := mod.widgets.StationCheckList{field: "test_printers"}
                                    // Legacy ids (hot-reload) — Find owns the pool; no manual Add/Remove.
                                    printer_manual_legacy := View{width: Fill height: Fit visible: false
                                        printer_target_input := FieldInput{height: 0. empty_text: ""}
                                        printer_target_suggest := mod.widgets.SuggestList{field: "printer_target"}
                                        printer_add := StackPrimaryBtn{text: "Add printer" flow: Down}
                                        printer_remove := StackSecondaryBtn{text: "Remove" flow: Down}
                                        printer_add_cancel := QuietFitBtn{text: "Cancel"}
                                    }
                                    printers_routes_help := InfoHelp{tip: " " visible: false}
                                    View{width: Fill height: Fit visible: false
                                        mod.widgets.ComboField{field: "printer_place"
                                            printer_place_dd := ComboFace{text: "Bill"}
                                        }
                                    }
                                    // FieldInput has no `visible`. A hidden wrapper keeps the
                                    // legacy id without a script error on every launch.
                                    View{width: Fill height: Fit visible: false
                                        printer_place_input := FieldInput{
                                            height: 0.
                                            margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                            padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                            empty_text: ""
                                        }
                                        printer_place_suggest := mod.widgets.SuggestList{field: "printer_place"}
                                    }
                                    // Legacy ids kept for hot-reload — no named Config catalog.
                                    View{width: Fill height: Fit visible: false
                                        h_profiles := WrapLabel{
                                            body: ""
                                            font_color: #x260B08
                                            font_size: 14.
                                        }
                                        profiles_list := mod.widgets.ReportText{}
                                        profile_name_input := FieldInput{
                                            empty_text: ""
                                            height: 0.
                                            margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                            padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                        }
                                        ActionStack{
                                            profile_new_btn := StackSecondaryBtn{text: "" flow: Down}
                                            profile_delete_btn := StackLightBtn{text: "" flow: Down}
                                        }
                                    }
                                    // Leftover virtual-printer form. A text field ignores set_visible,
                                    // so the whole block stays inside a hidden view.
                                    virtual_printer_legacy := View{
                                        width: Fill height: Fit
                                        visible: false
                                    h_station_group := WrapLabel{
                                        body: "Virtual printers"
                                        font_color: #x260B08
                                        font_size: 14.
                                    }
                                    route_assigned_empty := WrapLabel{
                                        width: Fill
                                        body: ""
                                        font_color: #x6B4A3F
                                        font_size: 12.
                                        margin: Inset{left: 0. right: 0. top: 6. bottom: 4.}
                                    }
                                    route_assigned_list := mod.widgets.ReportText{}
                                    station_group_name_input := FieldInput{
                                        empty_text: "Virtual printer name (optional)"
                                    }
                                    ActionStack{
                                        mod.widgets.ComboField{field: "printer_assign"
                                            printer_assign_dd := ComboFace{text: "Select real printer"}
                                        }
                                    }
                                    printer_assign_input := FieldInput{
                                        height: 0.
                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                        padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                        empty_text: ""
                                    }
                                    printer_assign_suggest := mod.widgets.StationCheckList{field: "printer_assign"}
                                    h_printer_profile := WrapLabel{
                                        body: "Layout"
                                        font_color: #x260B08
                                        font_size: 14.
                                    }
                                    printer_profile_row := View{
                                        width: Fill height: Fit
                                        flow: Right{wrap: true}
                                        spacing: 6
                                        View{width: Fit height: Fit flow: Overlay visible: false
                                            printer_wire_escpos := ChipBtn{text: ""}
                                            printer_wire_escpos_on := ChipBtnActive{text: "" visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            printer_wire_os := ChipBtn{text: "Portrait"}
                                            printer_wire_os_on := ChipBtnActive{text: "Portrait" visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            printer_wire_os_landscape := ChipBtn{text: "Landscape"}
                                            printer_wire_os_landscape_on := ChipBtnActive{text: "Landscape" visible: false}
                                        }
                                    }
                                    // Legacy hot-reload ids — content decides size/wrap/margins, not VP form.
                                    View{width: Fill height: Fit visible: false
                                        h_vp_type_size := WrapLabel{body: ""}
                                        vp_type_size_row := View{width: Fit height: Fit
                                            vp_size_s := SegBtn{text: ""}
                                            vp_size_s_on := SegBtnOn{text: "" visible: false}
                                            vp_size_m := SegBtn{text: ""}
                                            vp_size_m_on := SegBtnOn{text: "" visible: false}
                                            vp_size_l := SegBtn{text: ""}
                                            vp_size_l_on := SegBtnOn{text: "" visible: false}
                                        }
                                        h_vp_wrap := WrapLabel{body: ""}
                                        vp_wrap_row := View{width: Fit height: Fit
                                            vp_wrap_32 := SegBtn{text: ""}
                                            vp_wrap_32_on := SegBtnOn{text: "" visible: false}
                                            vp_wrap_40 := SegBtn{text: ""}
                                            vp_wrap_40_on := SegBtnOn{text: "" visible: false}
                                            vp_wrap_48 := SegBtn{text: ""}
                                            vp_wrap_48_on := SegBtnOn{text: "" visible: false}
                                        }
                                        h_vp_margin := WrapLabel{body: ""}
                                        vp_margin_row := View{width: Fit height: Fit
                                            vp_margin_tight := SegBtn{text: ""}
                                            vp_margin_tight_on := SegBtnOn{text: "" visible: false}
                                            vp_margin_normal := SegBtn{text: ""}
                                            vp_margin_normal_on := SegBtnOn{text: "" visible: false}
                                            vp_margin_narrow := SegBtn{text: ""}
                                            vp_margin_narrow_on := SegBtnOn{text: "" visible: false}
                                        }
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        h_vp_paper_width := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                            width: Fit
                                            body: "Content width (mm)"
                                            font_color: #x260B08
                                            font_size: 14.
                                        }
                                        vp_paper_width_help := InfoHelp{
                                            tip: "How wide the printed content is on this virtual printer. Kitchen tickets and standard bills from this printer both use it."
                                        }
                                    }
                                    vp_paper_width_choices := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 6
                                        View{width: Fill height: Fit flow: Overlay
                                            vp_paper_58 := SegBtn{text: "58 mm"}
                                            vp_paper_58_on := SegBtnOn{text: "58 mm" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            vp_paper_80 := SegBtn{text: "80 mm"}
                                            vp_paper_80_on := SegBtnOn{text: "80 mm" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            vp_paper_112 := SegBtn{text: "112 mm"}
                                            vp_paper_112_on := SegBtnOn{text: "112 mm" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            vp_paper_210 := SegBtn{text: "210 mm"}
                                            vp_paper_210_on := SegBtnOn{text: "210 mm" visible: false}
                                        }
                                    }
                                    vp_paper_width_input := TextInput{
                                        width: Fill height: Fit
                                        empty_text: "Or type a content width, 40–210 mm"
                                    }
                                    // Tip hugs the section label — never a lone ℹ on its own Down row.
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        h_vp_delivery := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                            width: Fit
                                            body: "Delivery"
                                            font_color: #x260B08
                                            font_size: 14.
                                        }
                                        vp_delivery_help := InfoHelp{
                                            tip: "How this virtual printer sends jobs — OS document, raw bytes, or ESC/POS. Slip field type size and weight live under Bill & KOT format."
                                        }
                                    }
                                    // Down + Fill SegBtns — never Right{wrap} (empty slab / crop).
                                    printer_mode_row := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 6
                                        View{width: Fill height: Fit flow: Overlay
                                            printer_mode_first := SegBtn{text: "OS document (system spooler)"}
                                            printer_mode_first_on := SegBtnOn{text: "OS document (system spooler)" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            vp_deliv_escpos := SegBtn{text: "ESC/POS thermal commands"}
                                            vp_deliv_escpos_on := SegBtnOn{text: "ESC/POS thermal commands" visible: false}
                                        }
                                    }
                                    ActionStack{
                                        virtual_printer_new_btn := StackLightBtn{text: "New virtual printer" flow: Down}
                                        station_group_save_btn := StackSecondaryBtn{text: "Save virtual printer" flow: Down}
                                        station_group_apply_btn := StackSecondaryBtn{text: "Delete virtual printer" flow: Down}
                                    }
                                    }
                                    route_place_btns := View{width: Fill height: Fit visible: false
                                        route_place_slot_0 := View{width: Fit height: Fit flow: Overlay
                                            route_place_0 := ChipBtn{text: "Bill"}
                                            route_place_0_on := ChipBtnActive{text: "Bill" visible: false}
                                        }
                                        route_place_slot_1 := View{width: Fit height: Fit flow: Overlay visible: false
                                            route_place_1 := ChipBtn{text: ""}
                                            route_place_1_on := ChipBtnActive{text: "" visible: false}
                                        }
                                        route_place_slot_2 := View{width: Fit height: Fit flow: Overlay visible: false
                                            route_place_2 := ChipBtn{text: ""}
                                            route_place_2_on := ChipBtnActive{text: "" visible: false}
                                        }
                                        route_place_slot_3 := View{width: Fit height: Fit flow: Overlay visible: false
                                            route_place_3 := ChipBtn{text: ""}
                                            route_place_3_on := ChipBtnActive{text: "" visible: false}
                                        }
                                        route_place_slot_4 := View{width: Fit height: Fit flow: Overlay visible: false
                                            route_place_4 := ChipBtn{text: ""}
                                            route_place_4_on := ChipBtnActive{text: "" visible: false}
                                        }
                                        route_place_slot_5 := View{width: Fit height: Fit flow: Overlay visible: false
                                            route_place_5 := ChipBtn{text: ""}
                                            route_place_5_on := ChipBtnActive{text: "" visible: false}
                                        }
                                        route_place_slot_6 := View{width: Fit height: Fit flow: Overlay visible: false
                                            route_place_6 := ChipBtn{text: ""}
                                            route_place_6_on := ChipBtnActive{text: "" visible: false}
                                        }
                                        route_place_slot_7 := View{width: Fit height: Fit flow: Overlay visible: false
                                            route_place_7 := ChipBtn{text: ""}
                                            route_place_7_on := ChipBtnActive{text: "" visible: false}
                                        }
                                    }
                                    printer_routes_label := mod.widgets.ReportText{visible: false}
                                    route_editing_label := WrapLabel{body: "" visible: false}
                                    printer_wire_legacy := View{width: Fit height: Fit visible: false}
                                    // Legacy +chips — assign is printer_assign_dd checklist now.
                                    route_add_printers := View{
                                        width: Fill height: Fit
                                        visible: false
                                        flow: Right{wrap: true}
                                        spacing: 8
                                        route_add_prn_0 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_1 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_2 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_3 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_4 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_5 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_6 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_7 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_8 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_9 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_10 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_11 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_12 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_13 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_14 := QuietFitBtn{text: "" visible: false}
                                        route_add_prn_15 := QuietFitBtn{text: "" visible: false}
                                    }
                                    // Legacy place-route actions — not on Printers (PRINTER.md).
                                    ActionStack{
                                        visible: false
                                        route_clear := StackSecondaryBtn{text: "Clear" flow: Down}
                                    }
                                    ActionStack{
                                        visible: false
                                        print_test_btn := StackSecondaryBtn{text: "Print a test page" flow: Down}
                                    }
                                    // Legacy ids kept for RTL / paint paths.
                                    h_kitchen_printing := WrapLabel{body: "" visible: false}
                                    h_kot_print_help_khaynjo := WrapLabel{body: "" visible: false}
                                    h_printers_find := WrapLabel{body: "" visible: false}
                                    h_printers_help := WrapLabel{body: "" visible: false}
                                    h_printers_pool := WrapLabel{body: "" visible: false}
                                    h_printers_routes := WrapLabel{body: "" visible: false}
                                    h_printers_routes_help := WrapLabel{body: "" visible: false}
                                    h_route_pick := WrapLabel{body: "" visible: false}
                                    h_printer_wire := WrapLabel{body: "" visible: false}
                                    h_route_assigned := WrapLabel{body: "" visible: false}
                                    h_route_add := WrapLabel{body: "" visible: false}
                                    h_printers := WrapLabel{body: "" visible: false}
                                    }
                                                                }
                                settings_panel_bill := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    // Screen title + ℹ — same pattern as books_help (not buried in a card).
                                    bill_kot_panel_help := InfoHelp{
                                        tip: "Bill and kitchen slip layout, each with its own content width. Bill Cashier is who issued or settled the bill; KOT Waiter is who sent that kitchen ticket."
                                    }
                                    // Bill | KOT tabs under the section title.
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 6
                                        View{width: Fill height: Fit flow: Overlay
                                            bill_kot_tab_bill := SegBtn{text: "Bill"}
                                            bill_kot_tab_bill_on := SegBtnOn{text: "Bill" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            bill_kot_tab_kot := SegBtn{text: "KOT"}
                                            bill_kot_tab_kot_on := SegBtnOn{text: "KOT" visible: false}
                                        }
                                        // The bill sent on WhatsApp: its own format, on A4 pages.
                                        View{width: Fill height: Fit flow: Overlay
                                            bill_kot_tab_wa := SegBtn{text: "WhatsApp"}
                                            bill_kot_tab_wa_on := SegBtnOn{text: "WhatsApp" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            bill_kot_tab_sms := SegBtn{text: "SMS"}
                                            bill_kot_tab_sms_on := SegBtnOn{text: "SMS" visible: false}
                                        }
                                    }
                                    // A WhatsApp bill is always a page wide: no width to pick.
                                    content_width_block := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        h_content_width := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                            width: Fit
                                            body: "Content width (mm)"
                                            font_color: #x260B08
                                            font_size: 14.
                                        }
                                        content_width_help := InfoHelp{
                                            tip: "How wide this slip prints. Bill and KOT each keep their own width."
                                        }
                                    }
                                    // Four widths: one row when wide, two by two otherwise.
                                    content_width_choices := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 6
                                        cw_row_a := View{width: Fill height: Fit flow: Right spacing: 6
                                            View{width: Fill height: Fit flow: Overlay
                                                content_width_58 := SegBtn{text: "58 mm"}
                                                content_width_58_on := SegBtnOn{text: "58 mm" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                content_width_80 := SegBtn{text: "80 mm"}
                                                content_width_80_on := SegBtnOn{text: "80 mm" visible: false}
                                            }
                                        }
                                        cw_row_b := View{width: Fill height: Fit flow: Right spacing: 6
                                            View{width: Fill height: Fit flow: Overlay
                                                content_width_112 := SegBtn{text: "112 mm"}
                                                content_width_112_on := SegBtnOn{text: "112 mm" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                content_width_210 := SegBtn{text: "210 mm"}
                                                content_width_210_on := SegBtnOn{text: "210 mm" visible: false}
                                            }
                                        }
                                    }
                                    content_width_input := FieldInput{
                                        empty_text: "Or type a content width, 40–210 mm"
                                    }
                                    } // content_width_block
                                bill_format_body := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                wa_format_note := WrapLabel{
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 13.
                                    visible: false
                                }
                                bill_print_card := FormCard{
                                h_bill_layout := WrapLabel{body: "Layout" font_color: #x260B08 font_size: 14.}
                                View{width: Fill height: Fit flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        bill_layout_portrait := SegBtn{text: "Portrait"}
                                        bill_layout_portrait_on := SegBtnOn{text: "Portrait" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        bill_layout_landscape := SegBtn{text: "Landscape"}
                                        bill_layout_landscape_on := SegBtnOn{text: "Landscape" visible: false}
                                    }
                                }
                                View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                    h_bill_delivery := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit body: "How the job is sent" font_color: #x260B08 font_size: 14.
                                    }
                                    bill_delivery_help := InfoHelp{tip: "Fallback for printers that have no send method yet. Prefer Settings → Printers — each device has its own. Bill and kitchen tickets may use any printer."}
                                }
                                bill_deliv_row := View{width: Fill height: Fit flow: Down spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        bill_deliv_os := SegBtn{text: "OS document (system spooler)"}
                                        bill_deliv_os_on := SegBtnOn{text: "OS document (system spooler)" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        bill_deliv_escpos := SegBtn{text: "ESC/POS thermal commands"}
                                        bill_deliv_escpos_on := SegBtnOn{text: "ESC/POS thermal commands" visible: false}
                                    }
                                }
                                // Several bill printers: the first that works, or all of them.
                                bill_print_mode_row := View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        bill_print_first := SegBtn{text: "First that works"}
                                        bill_print_first_on := SegBtnOn{text: "First that works" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        bill_print_all := SegBtn{text: "Print on all"}
                                        bill_print_all_on := SegBtnOn{text: "Print on all" visible: false}
                                    }
                                }
                                mod.widgets.ComboField{field: "bill_printers"
                                    bill_printers_dd := ComboFace{text: "Printers for the bill"}
                                }
                                bill_printers_input := FieldInput{
                                    height: 0.
                                    empty_text: ""
                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                    padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                }
                                bill_printers_suggest := mod.widgets.StationCheckList{field: "bill_printers"}
                                h_bill_copies := WrapLabel{body: "Copies" font_color: #x260B08 font_size: 14.}
                                View{width: Fill height: Fit flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        bill_copies_1 := SegBtn{text: "1"}
                                        bill_copies_1_on := SegBtnOn{text: "1" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        bill_copies_2 := SegBtn{text: "2"}
                                        bill_copies_2_on := SegBtnOn{text: "2" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        bill_copies_3 := SegBtn{text: "3"}
                                        bill_copies_3_on := SegBtnOn{text: "3" visible: false}
                                    }
                                }
                                }
                                bill_split := View{width: Fill height: Fit flow: Down spacing: 12
                                bill_form_col := View{width: Fill height: Fit flow: Down
                                FormCard{
                                View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                    h_bill_format := WrapLabel{width: Fit body: "Bill format" font_color: #x260B08 font_size: 16.}
                                    View{width: Fill height: Fit}
                                    bill_custom_add := QuietFitBtn{text: "Add line"}
                                    bill_apply_all := QuietFitBtn{text: "Apply to all"}
                                }
                                // Lines before the open one (the list is the print order).
                                View{width: Fill height: Fit flow: Down spacing: 4
                                    bill_pick_row_0 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_shop := KotRowBtn{text: "Shop"}
                                        bill_pick_shop_on := KotRowBtnOn{text: "Shop" visible: false}
                                    }
                                    bill_pick_row_1 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_header := KotRowBtn{text: "Address"}
                                        bill_pick_header_on := KotRowBtnOn{text: "Address" visible: false}
                                    }
                                    bill_pick_row_2 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_fssai := KotRowBtn{text: "FSSAI"}
                                        bill_pick_fssai_on := KotRowBtnOn{text: "FSSAI" visible: false}
                                    }
                                    bill_pick_row_3 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_title := KotRowBtn{text: "Title"}
                                        bill_pick_title_on := KotRowBtnOn{text: "Title" visible: false}
                                    }
                                    bill_pick_row_4 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_customer := KotRowBtn{text: "Customer"}
                                        bill_pick_customer_on := KotRowBtnOn{text: "Customer" visible: false}
                                    }
                                    bill_pick_row_5 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_billno := KotRowBtn{text: "Bill no"}
                                        bill_pick_billno_on := KotRowBtnOn{text: "Bill no" visible: false}
                                    }
                                    bill_pick_row_6 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_time := KotRowBtn{text: "Time"}
                                        bill_pick_time_on := KotRowBtnOn{text: "Time" visible: false}
                                    }
                                    bill_pick_row_7 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_cashier := KotRowBtn{text: "Cashier"}
                                        bill_pick_cashier_on := KotRowBtnOn{text: "Cashier" visible: false}
                                    }
                                    bill_pick_row_8 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_table := KotRowBtn{text: "Table"}
                                        bill_pick_table_on := KotRowBtnOn{text: "Table" visible: false}
                                    }
                                    bill_pick_row_9 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_items := KotRowBtn{text: "Items"}
                                        bill_pick_items_on := KotRowBtnOn{text: "Items" visible: false}
                                    }
                                    bill_pick_row_10 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_total := KotRowBtn{text: "Total"}
                                        bill_pick_total_on := KotRowBtnOn{text: "Total" visible: false}
                                    }
                                    bill_pick_row_11 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_footer := KotRowBtn{text: "Footer"}
                                        bill_pick_footer_on := KotRowBtnOn{text: "Footer" visible: false}
                                    }
                                    bill_pick_row_12 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_upi := KotRowBtn{text: "UPI"}
                                        bill_pick_upi_on := KotRowBtnOn{text: "UPI" visible: false}
                                    }
                                    bill_pick_row_13 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_13 := KotRowBtn{text: ""}
                                        bill_pick_13_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_pick_row_14 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_14 := KotRowBtn{text: ""}
                                        bill_pick_14_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_pick_row_15 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_15 := KotRowBtn{text: ""}
                                        bill_pick_15_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_pick_row_16 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_16 := KotRowBtn{text: ""}
                                        bill_pick_16_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_pick_row_17 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_17 := KotRowBtn{text: ""}
                                        bill_pick_17_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_pick_row_18 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_18 := KotRowBtn{text: ""}
                                        bill_pick_18_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_pick_row_19 := View{width: Fill height: Fit flow: Overlay
                                        bill_pick_19 := KotRowBtn{text: ""}
                                        bill_pick_19_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                }
                                // The open line, edited where it sits: every control of the line in
                                // its own row (wraps on narrow screens), its extras right under it.
                                bill_line_editor := RoundedView{
                                    width: Fill height: Fit flow: Down spacing: 8
                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 8.}
                                    padding: Inset{left: 12. right: 12. top: 10. bottom: 12.}
                                    draw_bg.color: #xFFF8F4
                                    draw_bg.border_radius: 12.
                                    draw_bg.border_size: 1.5
                                    draw_bg.border_color: #x9A0E10
                                    bill_line_head := View{width: Fill height: Fit flow: Down spacing: 8
                                        bill_line_main := View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            bill_line_id := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                bill_field_up := ChipBtn{text: "↑"}
                                                bill_field_down := ChipBtn{text: "↓"}
                                                bill_line_name := WrapLabel{width: Fill body: "" font_color: #x260B08 font_size: 15.}
                                            }
                                            bill_line_vis := View{width: Fit height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                View{width: Fit height: Fit flow: Overlay
                                                    bill_field_show := SegBtn{width: Fit text: "Show"}
                                                    bill_field_show_on := SegBtnOn{width: Fit text: "Show" visible: false}
                                                }
                                                View{width: Fit height: Fit flow: Overlay
                                                    bill_field_hide := SegBtn{width: Fit text: "Hide"}
                                                    bill_field_hide_on := SegBtnOn{width: Fit text: "Hide" visible: false}
                                                }
                                                bill_custom_remove := QuietFitBtn{text: "Remove" visible: false}
                                                // Font size; the Logo line has its box size below instead.
                                                bill_size_box := View{width: Fit height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                    h_bill_field_size := WrapLabel{width: Fit body: "Font size" font_color: #x260B08 font_size: 13.}
                                                    bill_field_size_input := FieldInput{width: 88 empty_text: "px"}
                                                }
                                            }
                                        }
                                        bill_line_style := View{width: Fill height: Fit flow: Right spacing: 8
                                            bill_line_weight := View{width: Fill height: Fit flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    bill_w_light := SegBtn{text: "Light"}
                                                    bill_w_light_on := SegBtnOn{text: "Light" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    bill_w_reg := SegBtn{text: "Regular"}
                                                    bill_w_reg_on := SegBtnOn{text: "Regular" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    bill_w_bold := SegBtn{text: "Bold"}
                                                    bill_w_bold_on := SegBtnOn{text: "Bold" visible: false}
                                                }
                                            }
                                            bill_line_align := View{width: Fill height: Fit flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    bill_a_start := SegBtn{text: "Start"}
                                                    bill_a_start_on := SegBtnOn{text: "Start" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    bill_a_center := SegBtn{text: "Center"}
                                                    bill_a_center_on := SegBtnOn{text: "Center" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    bill_a_end := SegBtn{text: "End"}
                                                    bill_a_end_on := SegBtnOn{text: "End" visible: false}
                                                }
                                            }
                                        }
                                    }
                                    // One box. Hint is the selected line (address, FSSAI, title,
                                    // footer, UPI, or meta print label Name / Cashier / …).
                                    bill_value_row := View{width: Fill height: Fit
                                        bill_field_value := FieldInput{empty_text: "Address | phone"}
                                    }
                                    // Meta lines only: what to print when the live value is missing.
                                    bill_meta_empty := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 6
                                        visible: false
                                        h_bill_meta_empty := WrapLabel{body: "When empty" font_color: #x260B08 font_size: 14.}
                                        View{width: Fill height: Fit flow: Right spacing: 6
                                            View{width: Fill height: Fit flow: Overlay
                                                bill_empty_always := SegBtn{text: "Always show"}
                                                bill_empty_always_on := SegBtnOn{text: "Always show" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                bill_empty_omit := SegBtn{text: "Omit when empty"}
                                                bill_empty_omit_on := SegBtnOn{text: "Omit when empty" visible: false}
                                            }
                                        }
                                    }
                                    // Logo open: its picture, box size and greys (docs/PRINTER.md "Logo").
                                    bill_logo_pieces := View{width: Fill height: Fit flow: Down spacing: 8 visible: false
                                        bill_logo_head := View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                            h_bill_logo_picture := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit body: "Picture" font_color: #x260B08 font_size: 14.
                                            }
                                            bill_logo_help := InfoHelp{tip: ""}
                                            bill_logo_status := WrapLabel{width: Fill body: "" font_color: #x6B4A3F font_size: 13.}
                                        }
                                        bill_logo_btns := View{width: Fill height: Fit flow: Right spacing: 8
                                            bill_logo_choose := StackSecondaryBtn{width: Fill text: "Choose picture"}
                                            bill_logo_remove := StackSecondaryBtn{width: Fill text: "Remove picture"}
                                        }
                                        bill_logo_size := View{width: Fill height: Fit flow: Right spacing: 8
                                            bill_logo_width_input := FieldInput{width: Fill empty_text: "Width (px)"}
                                            bill_logo_height_input := FieldInput{width: Fill empty_text: "Height (px)"}
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                            h_bill_logo_tones := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit body: "Greys" font_color: #x260B08 font_size: 14.
                                            }
                                            bill_logo_tones_help := InfoHelp{tip: ""}
                                        }
                                        bill_logo_tones := View{width: Fill height: Fit flow: Right spacing: 6
                                            View{width: Fill height: Fit flow: Overlay
                                                bill_logo_solid := SegBtn{text: "Solid"}
                                                bill_logo_solid_on := SegBtnOn{text: "Solid" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                bill_logo_shaded := SegBtn{text: "Shaded"}
                                                bill_logo_shaded_on := SegBtnOn{text: "Shaded" visible: false}
                                            }
                                        }
                                    }
                                    bill_meta_pair := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: false
                                        h_bill_meta_pair := WrapLabel{body: "Share line with" font_color: #x260B08 font_size: 14.}
                                        View{width: Fill height: Fit flow: Right spacing: 6
                                            View{width: Fill height: Fit flow: Overlay
                                                bill_pair_alone := SegBtn{text: "Alone"}
                                                bill_pair_alone_on := SegBtnOn{text: "Alone" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                bill_pair_customer := SegBtn{text: "Customer"}
                                                bill_pair_customer_on := SegBtnOn{text: "Customer" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                bill_pair_billno := SegBtn{text: "Bill no"}
                                                bill_pair_billno_on := SegBtnOn{text: "Bill no" visible: false}
                                            }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 6
                                            View{width: Fill height: Fit flow: Overlay
                                                bill_pair_time := SegBtn{text: "Time"}
                                                bill_pair_time_on := SegBtnOn{text: "Time" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                bill_pair_cashier := SegBtn{text: "Cashier"}
                                                bill_pair_cashier_on := SegBtnOn{text: "Cashier" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                bill_pair_table := SegBtn{text: "Table"}
                                                bill_pair_table_on := SegBtnOn{text: "Table" visible: false}
                                            }
                                        }
                                    }
                                    // Per-piece toggles for Items / Total — only
                                    // visible while that line is open.
                                    // Items: switches, then one row per column (in print order).
                                    bill_item_pieces := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 10
                                        visible: false
                                        bill_item_opts_a := View{width: Fill height: Fit flow: Right spacing: 12
                                            View{width: Fill height: Fit flow: Down spacing: 4
                                                h_bill_item_layout := WrapLabel{body: "Item layout" font_color: #x260B08 font_size: 14.}
                                                View{width: Fill height: Fit flow: Right spacing: 6
                                                    View{width: Fill height: Fit flow: Overlay
                                                        bill_item_layout_columns := SegBtn{text: "Columns"}
                                                        bill_item_layout_columns_on := SegBtnOn{text: "Columns" visible: false}
                                                    }
                                                    View{width: Fill height: Fit flow: Overlay
                                                        bill_item_layout_stacked := SegBtn{text: "Stacked"}
                                                        bill_item_layout_stacked_on := SegBtnOn{text: "Stacked" visible: false}
                                                    }
                                                }
                                            }
                                            View{width: Fill height: Fit flow: Down spacing: 4
                                                h_bill_item_header := WrapLabel{body: "Column headers" font_color: #x260B08 font_size: 14.}
                                                View{width: Fill height: Fit flow: Right spacing: 6
                                                    View{width: Fill height: Fit flow: Overlay
                                                        bill_item_header_on := SegBtn{text: "On"}
                                                        bill_item_header_on_on := SegBtnOn{text: "On" visible: false}
                                                    }
                                                    View{width: Fill height: Fit flow: Overlay
                                                        bill_item_header_off := SegBtn{text: "Off"}
                                                        bill_item_header_off_on := SegBtnOn{text: "Off" visible: false}
                                                    }
                                                }
                                            }
                                        }
                                        bill_item_opts_b := View{width: Fill height: Fit flow: Right spacing: 12
                                            bill_item_sep_box := View{width: Fill height: Fit flow: Down spacing: 4
                                                h_bill_item_col_sep := WrapLabel{body: "Column rules" font_color: #x260B08 font_size: 14.}
                                                View{width: Fill height: Fit flow: Right spacing: 6
                                                    View{width: Fill height: Fit flow: Overlay
                                                        bill_item_sep_on := SegBtn{text: "On"}
                                                        bill_item_sep_on_on := SegBtnOn{text: "On" visible: false}
                                                    }
                                                    View{width: Fill height: Fit flow: Overlay
                                                        bill_item_sep_off := SegBtn{text: "Off"}
                                                        bill_item_sep_off_on := SegBtnOn{text: "Off" visible: false}
                                                    }
                                                }
                                            }
                                            View{width: Fill height: Fit flow: Down spacing: 4
                                                h_bill_item_note := WrapLabel{body: "Dish note" font_color: #x260B08 font_size: 14.}
                                                View{width: Fill height: Fit flow: Right spacing: 6
                                                    View{width: Fill height: Fit flow: Overlay
                                                        bill_item_note_on := SegBtn{text: "On"}
                                                        bill_item_note_on_on := SegBtnOn{text: "On" visible: false}
                                                    }
                                                    View{width: Fill height: Fit flow: Overlay
                                                        bill_item_note_off := SegBtn{text: "Off"}
                                                        bill_item_note_off_on := SegBtnOn{text: "Off" visible: false}
                                                    }
                                                }
                                            }
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                            h_bill_item_col_order := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit body: "Columns" font_color: #x260B08 font_size: 14.
                                            }
                                            bill_columns_help := InfoHelp{tip: ""}
                                        }
                                        bill_col_row_0 := View{width: Fill height: Fit flow: Down spacing: 6
                                            padding: Inset{left: 0. right: 0. top: 6. bottom: 6.}
                                            col_main := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                col_up := ChipBtn{text: "↑"}
                                                col_down := ChipBtn{text: "↓"}
                                                col_name := WrapLabel{width: Fill body: "" font_color: #x260B08 font_size: 14.}
                                                View{width: Fit height: Fit flow: Right spacing: 6
                                                    View{width: Fit height: Fit flow: Overlay
                                                        col_show_on := SegBtn{width: Fit text: "On"}
                                                        col_show_on_on := SegBtnOn{width: Fit text: "On" visible: false}
                                                    }
                                                    View{width: Fit height: Fit flow: Overlay
                                                        col_show_off := SegBtn{width: Fit text: "Off"}
                                                        col_show_off_on := SegBtnOn{width: Fit text: "Off" visible: false}
                                                    }
                                                }
                                            }
                                            col_fields := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                // A text box ignores being hidden; this box does not.
                                                col_header_box := View{width: Fill height: Fit
                                                    col_header := FieldInput{width: Fill empty_text: ""}
                                                }
                                                // The three numbers stay one row on every width.
                                                col_nums := View{width: 348 height: Fit flow: Right spacing: 6
                                                    col_width := FieldInput{width: Fill empty_text: ""}
                                                    col_start := FieldInput{width: Fill empty_text: ""}
                                                    col_end := FieldInput{width: Fill empty_text: ""}
                                                }
                                            }
                                            col_align := View{width: Fill height: Fit flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_start := SegBtn{text: "Start"}
                                                    col_a_start_on := SegBtnOn{text: "Start" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_center := SegBtn{text: "Center"}
                                                    col_a_center_on := SegBtnOn{text: "Center" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_end := SegBtn{text: "End"}
                                                    col_a_end_on := SegBtnOn{text: "End" visible: false}
                                                }
                                            }
                                        }
                                        bill_col_row_1 := View{width: Fill height: Fit flow: Down spacing: 6
                                            padding: Inset{left: 0. right: 0. top: 6. bottom: 6.}
                                            col_main := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                col_up := ChipBtn{text: "↑"}
                                                col_down := ChipBtn{text: "↓"}
                                                col_name := WrapLabel{width: Fill body: "" font_color: #x260B08 font_size: 14.}
                                                View{width: Fit height: Fit flow: Right spacing: 6
                                                    View{width: Fit height: Fit flow: Overlay
                                                        col_show_on := SegBtn{width: Fit text: "On"}
                                                        col_show_on_on := SegBtnOn{width: Fit text: "On" visible: false}
                                                    }
                                                    View{width: Fit height: Fit flow: Overlay
                                                        col_show_off := SegBtn{width: Fit text: "Off"}
                                                        col_show_off_on := SegBtnOn{width: Fit text: "Off" visible: false}
                                                    }
                                                }
                                            }
                                            col_fields := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                // A text box ignores being hidden; this box does not.
                                                col_header_box := View{width: Fill height: Fit
                                                    col_header := FieldInput{width: Fill empty_text: ""}
                                                }
                                                // The three numbers stay one row on every width.
                                                col_nums := View{width: 348 height: Fit flow: Right spacing: 6
                                                    col_width := FieldInput{width: Fill empty_text: ""}
                                                    col_start := FieldInput{width: Fill empty_text: ""}
                                                    col_end := FieldInput{width: Fill empty_text: ""}
                                                }
                                            }
                                            col_align := View{width: Fill height: Fit flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_start := SegBtn{text: "Start"}
                                                    col_a_start_on := SegBtnOn{text: "Start" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_center := SegBtn{text: "Center"}
                                                    col_a_center_on := SegBtnOn{text: "Center" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_end := SegBtn{text: "End"}
                                                    col_a_end_on := SegBtnOn{text: "End" visible: false}
                                                }
                                            }
                                        }
                                        bill_col_row_2 := View{width: Fill height: Fit flow: Down spacing: 6
                                            padding: Inset{left: 0. right: 0. top: 6. bottom: 6.}
                                            col_main := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                col_up := ChipBtn{text: "↑"}
                                                col_down := ChipBtn{text: "↓"}
                                                col_name := WrapLabel{width: Fill body: "" font_color: #x260B08 font_size: 14.}
                                                View{width: Fit height: Fit flow: Right spacing: 6
                                                    View{width: Fit height: Fit flow: Overlay
                                                        col_show_on := SegBtn{width: Fit text: "On"}
                                                        col_show_on_on := SegBtnOn{width: Fit text: "On" visible: false}
                                                    }
                                                    View{width: Fit height: Fit flow: Overlay
                                                        col_show_off := SegBtn{width: Fit text: "Off"}
                                                        col_show_off_on := SegBtnOn{width: Fit text: "Off" visible: false}
                                                    }
                                                }
                                            }
                                            col_fields := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                // A text box ignores being hidden; this box does not.
                                                col_header_box := View{width: Fill height: Fit
                                                    col_header := FieldInput{width: Fill empty_text: ""}
                                                }
                                                // The three numbers stay one row on every width.
                                                col_nums := View{width: 348 height: Fit flow: Right spacing: 6
                                                    col_width := FieldInput{width: Fill empty_text: ""}
                                                    col_start := FieldInput{width: Fill empty_text: ""}
                                                    col_end := FieldInput{width: Fill empty_text: ""}
                                                }
                                            }
                                            col_align := View{width: Fill height: Fit flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_start := SegBtn{text: "Start"}
                                                    col_a_start_on := SegBtnOn{text: "Start" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_center := SegBtn{text: "Center"}
                                                    col_a_center_on := SegBtnOn{text: "Center" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_end := SegBtn{text: "End"}
                                                    col_a_end_on := SegBtnOn{text: "End" visible: false}
                                                }
                                            }
                                        }
                                        bill_col_row_3 := View{width: Fill height: Fit flow: Down spacing: 6
                                            padding: Inset{left: 0. right: 0. top: 6. bottom: 6.}
                                            col_main := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                col_up := ChipBtn{text: "↑"}
                                                col_down := ChipBtn{text: "↓"}
                                                col_name := WrapLabel{width: Fill body: "" font_color: #x260B08 font_size: 14.}
                                                View{width: Fit height: Fit flow: Right spacing: 6
                                                    View{width: Fit height: Fit flow: Overlay
                                                        col_show_on := SegBtn{width: Fit text: "On"}
                                                        col_show_on_on := SegBtnOn{width: Fit text: "On" visible: false}
                                                    }
                                                    View{width: Fit height: Fit flow: Overlay
                                                        col_show_off := SegBtn{width: Fit text: "Off"}
                                                        col_show_off_on := SegBtnOn{width: Fit text: "Off" visible: false}
                                                    }
                                                }
                                            }
                                            col_fields := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                // A text box ignores being hidden; this box does not.
                                                col_header_box := View{width: Fill height: Fit
                                                    col_header := FieldInput{width: Fill empty_text: ""}
                                                }
                                                // The three numbers stay one row on every width.
                                                col_nums := View{width: 348 height: Fit flow: Right spacing: 6
                                                    col_width := FieldInput{width: Fill empty_text: ""}
                                                    col_start := FieldInput{width: Fill empty_text: ""}
                                                    col_end := FieldInput{width: Fill empty_text: ""}
                                                }
                                            }
                                            col_align := View{width: Fill height: Fit flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_start := SegBtn{text: "Start"}
                                                    col_a_start_on := SegBtnOn{text: "Start" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_center := SegBtn{text: "Center"}
                                                    col_a_center_on := SegBtnOn{text: "Center" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_end := SegBtn{text: "End"}
                                                    col_a_end_on := SegBtnOn{text: "End" visible: false}
                                                }
                                            }
                                        }
                                    }
                                    // Totals: one row each — show, and its caption (Grand total also
                                    // holds its caption on a paid bill) — then where it prints.
                                    bill_total_pieces := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: false
                                        bill_total_row_qty := View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_bill_total_qty := WrapLabel{width: 140 body: "Total qty" font_color: #x260B08 font_size: 14.}
                                            View{width: Fit height: Fit flow: Right spacing: 6
                                                View{width: Fit height: Fit flow: Overlay
                                                    bill_total_qty_on := SegBtn{width: Fit text: "On"}
                                                    bill_total_qty_on_on := SegBtnOn{width: Fit text: "On" visible: false}
                                                }
                                                View{width: Fit height: Fit flow: Overlay
                                                    bill_total_qty_off := SegBtn{width: Fit text: "Off"}
                                                    bill_total_qty_off_on := SegBtnOn{width: Fit text: "Off" visible: false}
                                                }
                                            }
                                            bill_total_qty_label_input := FieldInput{width: Fill empty_text: "Total Qty"}
                                        }
                                        // Where this total prints: its number under an item column (on a row
                                        // shared with the other totals) or on its own line, and its caption.
                                        // Pills as wide as their words in a strip that wraps: any width, any
                                        // language (a wrap strip never holds a Fill child — DEV.md bug 7).
                                        bill_total_place_qty := View{width: Fill height: Fit flow: Down spacing: 6
                                            padding: Inset{left: 0. right: 0. top: 0. bottom: 2.}
                                            visible: false
                                            View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                                tp_number_h := WrapLabel{
                                                    // Long words (a phone, a longer language) wrap beside the ℹ.
                                                    wrap_long: true beside: 38.
                                                    width: Fit body: "Number under" font_color: #x260B08 font_size: 14.
                                                }
                                                tp_help := InfoHelp{tip: ""}
                                            }
                                            tp_number_segs := View{width: Fill height: Fit flow: Right{wrap: true} spacing: 6
                                                tp_n_own_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_own := SegBtn{width: Fit text: "Own line"}
                                                    tp_n_own_on := SegBtnOn{width: Fit text: "Own line" visible: false}
                                                }
                                                tp_n_name_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_name := SegBtn{width: Fit text: "Dish name"}
                                                    tp_n_name_on := SegBtnOn{width: Fit text: "Dish name" visible: false}
                                                }
                                                tp_n_qty_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_qty := SegBtn{width: Fit text: "Qty"}
                                                    tp_n_qty_on := SegBtnOn{width: Fit text: "Qty" visible: false}
                                                }
                                                tp_n_price_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_price := SegBtn{width: Fit text: "Price"}
                                                    tp_n_price_on := SegBtnOn{width: Fit text: "Price" visible: false}
                                                }
                                                tp_n_amount_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_amount := SegBtn{width: Fit text: "Amount"}
                                                    tp_n_amount_on := SegBtnOn{width: Fit text: "Amount" visible: false}
                                                }
                                            }
                                            // Only while the number sits under a column.
                                            tp_caption := View{width: Fill height: Fit flow: Down spacing: 6
                                                visible: false
                                                tp_caption_h := WrapLabel{width: Fill body: "Caption under" font_color: #x260B08 font_size: 14.}
                                                tp_caption_segs := View{width: Fill height: Fit flow: Right{wrap: true} spacing: 6
                                                    tp_c_with_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_with := SegBtn{width: Fit text: "With the number"}
                                                        tp_c_with_on := SegBtnOn{width: Fit text: "With the number" visible: false}
                                                    }
                                                    tp_c_none_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_none := SegBtn{width: Fit text: "No caption"}
                                                        tp_c_none_on := SegBtnOn{width: Fit text: "No caption" visible: false}
                                                    }
                                                    tp_c_name_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_name := SegBtn{width: Fit text: "Dish name"}
                                                        tp_c_name_on := SegBtnOn{width: Fit text: "Dish name" visible: false}
                                                    }
                                                    tp_c_qty_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_qty := SegBtn{width: Fit text: "Qty"}
                                                        tp_c_qty_on := SegBtnOn{width: Fit text: "Qty" visible: false}
                                                    }
                                                    tp_c_price_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_price := SegBtn{width: Fit text: "Price"}
                                                        tp_c_price_on := SegBtnOn{width: Fit text: "Price" visible: false}
                                                    }
                                                    tp_c_amount_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_amount := SegBtn{width: Fit text: "Amount"}
                                                        tp_c_amount_on := SegBtnOn{width: Fit text: "Amount" visible: false}
                                                    }
                                                }
                                                tp_span := View{width: Fill height: Fit flow: Right spacing: 6
                                                    visible: false
                                                    View{width: Fill height: Fit flow: Overlay
                                                        tp_span_off := SegBtn{text: "Caption one column"}
                                                        tp_span_off_on := SegBtnOn{text: "Caption one column" visible: false}
                                                    }
                                                    View{width: Fill height: Fit flow: Overlay
                                                        tp_span_on := SegBtn{text: "Span to the number"}
                                                        tp_span_on_on := SegBtnOn{text: "Span to the number" visible: false}
                                                    }
                                                }
                                            }
                                        }
                                        bill_total_row_sub := View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_bill_total_subtotal := WrapLabel{width: 140 body: "Sub total" font_color: #x260B08 font_size: 14.}
                                            View{width: Fit height: Fit flow: Right spacing: 6
                                                View{width: Fit height: Fit flow: Overlay
                                                    bill_total_subtotal_on := SegBtn{width: Fit text: "On"}
                                                    bill_total_subtotal_on_on := SegBtnOn{width: Fit text: "On" visible: false}
                                                }
                                                View{width: Fit height: Fit flow: Overlay
                                                    bill_total_subtotal_off := SegBtn{width: Fit text: "Off"}
                                                    bill_total_subtotal_off_on := SegBtnOn{width: Fit text: "Off" visible: false}
                                                }
                                            }
                                            bill_total_subtotal_label_input := FieldInput{width: Fill empty_text: "Sub Total"}
                                        }
                                        // Where this total prints: its number under an item column (on a row
                                        // shared with the other totals) or on its own line, and its caption.
                                        // Pills as wide as their words in a strip that wraps: any width, any
                                        // language (a wrap strip never holds a Fill child — DEV.md bug 7).
                                        bill_total_place_sub := View{width: Fill height: Fit flow: Down spacing: 6
                                            padding: Inset{left: 0. right: 0. top: 0. bottom: 2.}
                                            visible: false
                                            View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                                tp_number_h := WrapLabel{
                                                    // Long words (a phone, a longer language) wrap beside the ℹ.
                                                    wrap_long: true beside: 38.
                                                    width: Fit body: "Number under" font_color: #x260B08 font_size: 14.
                                                }
                                                tp_help := InfoHelp{tip: ""}
                                            }
                                            tp_number_segs := View{width: Fill height: Fit flow: Right{wrap: true} spacing: 6
                                                tp_n_own_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_own := SegBtn{width: Fit text: "Own line"}
                                                    tp_n_own_on := SegBtnOn{width: Fit text: "Own line" visible: false}
                                                }
                                                tp_n_name_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_name := SegBtn{width: Fit text: "Dish name"}
                                                    tp_n_name_on := SegBtnOn{width: Fit text: "Dish name" visible: false}
                                                }
                                                tp_n_qty_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_qty := SegBtn{width: Fit text: "Qty"}
                                                    tp_n_qty_on := SegBtnOn{width: Fit text: "Qty" visible: false}
                                                }
                                                tp_n_price_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_price := SegBtn{width: Fit text: "Price"}
                                                    tp_n_price_on := SegBtnOn{width: Fit text: "Price" visible: false}
                                                }
                                                tp_n_amount_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_amount := SegBtn{width: Fit text: "Amount"}
                                                    tp_n_amount_on := SegBtnOn{width: Fit text: "Amount" visible: false}
                                                }
                                            }
                                            // Only while the number sits under a column.
                                            tp_caption := View{width: Fill height: Fit flow: Down spacing: 6
                                                visible: false
                                                tp_caption_h := WrapLabel{width: Fill body: "Caption under" font_color: #x260B08 font_size: 14.}
                                                tp_caption_segs := View{width: Fill height: Fit flow: Right{wrap: true} spacing: 6
                                                    tp_c_with_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_with := SegBtn{width: Fit text: "With the number"}
                                                        tp_c_with_on := SegBtnOn{width: Fit text: "With the number" visible: false}
                                                    }
                                                    tp_c_none_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_none := SegBtn{width: Fit text: "No caption"}
                                                        tp_c_none_on := SegBtnOn{width: Fit text: "No caption" visible: false}
                                                    }
                                                    tp_c_name_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_name := SegBtn{width: Fit text: "Dish name"}
                                                        tp_c_name_on := SegBtnOn{width: Fit text: "Dish name" visible: false}
                                                    }
                                                    tp_c_qty_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_qty := SegBtn{width: Fit text: "Qty"}
                                                        tp_c_qty_on := SegBtnOn{width: Fit text: "Qty" visible: false}
                                                    }
                                                    tp_c_price_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_price := SegBtn{width: Fit text: "Price"}
                                                        tp_c_price_on := SegBtnOn{width: Fit text: "Price" visible: false}
                                                    }
                                                    tp_c_amount_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_amount := SegBtn{width: Fit text: "Amount"}
                                                        tp_c_amount_on := SegBtnOn{width: Fit text: "Amount" visible: false}
                                                    }
                                                }
                                                tp_span := View{width: Fill height: Fit flow: Right spacing: 6
                                                    visible: false
                                                    View{width: Fill height: Fit flow: Overlay
                                                        tp_span_off := SegBtn{text: "Caption one column"}
                                                        tp_span_off_on := SegBtnOn{text: "Caption one column" visible: false}
                                                    }
                                                    View{width: Fill height: Fit flow: Overlay
                                                        tp_span_on := SegBtn{text: "Span to the number"}
                                                        tp_span_on_on := SegBtnOn{text: "Span to the number" visible: false}
                                                    }
                                                }
                                            }
                                        }
                                        bill_total_row_grand := View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            h_bill_total_grand := WrapLabel{width: 140 body: "Grand total" font_color: #x260B08 font_size: 14.}
                                            View{width: Fit height: Fit flow: Right spacing: 6
                                                View{width: Fit height: Fit flow: Overlay
                                                    bill_total_grand_on := SegBtn{width: Fit text: "On"}
                                                    bill_total_grand_on_on := SegBtnOn{width: Fit text: "On" visible: false}
                                                }
                                                View{width: Fit height: Fit flow: Overlay
                                                    bill_total_grand_off := SegBtn{width: Fit text: "Off"}
                                                    bill_total_grand_off_on := SegBtnOn{width: Fit text: "Off" visible: false}
                                                }
                                            }
                                            bill_total_grand_label_input := FieldInput{width: Fill empty_text: "Grand Total"}
                                            // The same line on a paid bill.
                                            bill_total_paid_label_input := FieldInput{width: Fill empty_text: "Total"}
                                        }
                                        // Where this total prints: its number under an item column (on a row
                                        // shared with the other totals) or on its own line, and its caption.
                                        // Pills as wide as their words in a strip that wraps: any width, any
                                        // language (a wrap strip never holds a Fill child — DEV.md bug 7).
                                        bill_total_place_grand := View{width: Fill height: Fit flow: Down spacing: 6
                                            padding: Inset{left: 0. right: 0. top: 0. bottom: 2.}
                                            visible: false
                                            View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                                tp_number_h := WrapLabel{
                                                    // Long words (a phone, a longer language) wrap beside the ℹ.
                                                    wrap_long: true beside: 38.
                                                    width: Fit body: "Number under" font_color: #x260B08 font_size: 14.
                                                }
                                                tp_help := InfoHelp{tip: ""}
                                            }
                                            tp_number_segs := View{width: Fill height: Fit flow: Right{wrap: true} spacing: 6
                                                tp_n_own_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_own := SegBtn{width: Fit text: "Own line"}
                                                    tp_n_own_on := SegBtnOn{width: Fit text: "Own line" visible: false}
                                                }
                                                tp_n_name_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_name := SegBtn{width: Fit text: "Dish name"}
                                                    tp_n_name_on := SegBtnOn{width: Fit text: "Dish name" visible: false}
                                                }
                                                tp_n_qty_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_qty := SegBtn{width: Fit text: "Qty"}
                                                    tp_n_qty_on := SegBtnOn{width: Fit text: "Qty" visible: false}
                                                }
                                                tp_n_price_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_price := SegBtn{width: Fit text: "Price"}
                                                    tp_n_price_on := SegBtnOn{width: Fit text: "Price" visible: false}
                                                }
                                                tp_n_amount_box := View{width: Fit height: Fit flow: Overlay
                                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                    tp_n_amount := SegBtn{width: Fit text: "Amount"}
                                                    tp_n_amount_on := SegBtnOn{width: Fit text: "Amount" visible: false}
                                                }
                                            }
                                            // Only while the number sits under a column.
                                            tp_caption := View{width: Fill height: Fit flow: Down spacing: 6
                                                visible: false
                                                tp_caption_h := WrapLabel{width: Fill body: "Caption under" font_color: #x260B08 font_size: 14.}
                                                tp_caption_segs := View{width: Fill height: Fit flow: Right{wrap: true} spacing: 6
                                                    tp_c_with_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_with := SegBtn{width: Fit text: "With the number"}
                                                        tp_c_with_on := SegBtnOn{width: Fit text: "With the number" visible: false}
                                                    }
                                                    tp_c_none_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_none := SegBtn{width: Fit text: "No caption"}
                                                        tp_c_none_on := SegBtnOn{width: Fit text: "No caption" visible: false}
                                                    }
                                                    tp_c_name_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_name := SegBtn{width: Fit text: "Dish name"}
                                                        tp_c_name_on := SegBtnOn{width: Fit text: "Dish name" visible: false}
                                                    }
                                                    tp_c_qty_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_qty := SegBtn{width: Fit text: "Qty"}
                                                        tp_c_qty_on := SegBtnOn{width: Fit text: "Qty" visible: false}
                                                    }
                                                    tp_c_price_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_price := SegBtn{width: Fit text: "Price"}
                                                        tp_c_price_on := SegBtnOn{width: Fit text: "Price" visible: false}
                                                    }
                                                    tp_c_amount_box := View{width: Fit height: Fit flow: Overlay
                                                        margin: Inset{left: 0. right: 0. top: 0. bottom: 6.}
                                                        tp_c_amount := SegBtn{width: Fit text: "Amount"}
                                                        tp_c_amount_on := SegBtnOn{width: Fit text: "Amount" visible: false}
                                                    }
                                                }
                                                tp_span := View{width: Fill height: Fit flow: Right spacing: 6
                                                    visible: false
                                                    View{width: Fill height: Fit flow: Overlay
                                                        tp_span_off := SegBtn{text: "Caption one column"}
                                                        tp_span_off_on := SegBtnOn{text: "Caption one column" visible: false}
                                                    }
                                                    View{width: Fill height: Fit flow: Overlay
                                                        tp_span_on := SegBtn{text: "Span to the number"}
                                                        tp_span_on_on := SegBtnOn{text: "Span to the number" visible: false}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                // Lines after the open one.
                                View{width: Fill height: Fit flow: Down spacing: 4
                                    bill_after_row_0 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_0 := KotRowBtn{text: ""}
                                        bill_after_0_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_1 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_1 := KotRowBtn{text: ""}
                                        bill_after_1_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_2 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_2 := KotRowBtn{text: ""}
                                        bill_after_2_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_3 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_3 := KotRowBtn{text: ""}
                                        bill_after_3_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_4 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_4 := KotRowBtn{text: ""}
                                        bill_after_4_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_5 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_5 := KotRowBtn{text: ""}
                                        bill_after_5_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_6 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_6 := KotRowBtn{text: ""}
                                        bill_after_6_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_7 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_7 := KotRowBtn{text: ""}
                                        bill_after_7_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_8 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_8 := KotRowBtn{text: ""}
                                        bill_after_8_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_9 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_9 := KotRowBtn{text: ""}
                                        bill_after_9_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_10 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_10 := KotRowBtn{text: ""}
                                        bill_after_10_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_11 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_11 := KotRowBtn{text: ""}
                                        bill_after_11_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_12 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_12 := KotRowBtn{text: ""}
                                        bill_after_12_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_13 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_13 := KotRowBtn{text: ""}
                                        bill_after_13_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_14 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_14 := KotRowBtn{text: ""}
                                        bill_after_14_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_15 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_15 := KotRowBtn{text: ""}
                                        bill_after_15_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_16 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_16 := KotRowBtn{text: ""}
                                        bill_after_16_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_17 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_17 := KotRowBtn{text: ""}
                                        bill_after_17_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_18 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_18 := KotRowBtn{text: ""}
                                        bill_after_18_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    bill_after_row_19 := View{width: Fill height: Fit flow: Overlay visible: false
                                        bill_after_19 := KotRowBtn{text: ""}
                                        bill_after_19_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                }
                                }
                                } // bill_form_col
                                bill_preview_col := View{width: Fill height: Fit flow: Down
                                // Wide screens: grows so the preview sits beside the open line.
                                bill_preview_lead := View{width: Fill height: 0}
                                FormCard{
                                View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                    h_bill_preview := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit body: "Preview" font_color: #x260B08 font_size: 14.
                                    }
                                    bill_preview_help := InfoHelp{tip: " "}
                                }
                                mod.widgets.ComboField{field: "bill_preview_source"
                                    bill_preview_source_dd := ComboFace{text: "Sample"}
                                }
                                bill_preview_source_input := FieldInput{
                                    height: 0.
                                    empty_text: ""
                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                    padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                }
                                bill_preview_source_suggest := mod.widgets.SuggestList{field: "bill_preview_source"}
                                // Which printer's paper the preview is drawn on — every saved
                                // printer; picking one changes the preview only (docs/PRINTER.md
                                // § Paper and preview).
                                // Hidden on the WhatsApp tab: that bill is an A4 PDF.
                                bill_paper_block := View{width: Fill height: Fit flow: Down spacing: 14
                                mod.widgets.ComboField{field: "bill_preview_paper"
                                    bill_preview_paper_dd := ComboFace{text: "Paper"}
                                }
                                bill_preview_paper_input := FieldInput{
                                    height: 0.
                                    empty_text: ""
                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                    padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                }
                                bill_preview_paper_suggest := mod.widgets.SuggestList{field: "bill_preview_paper"}
                                // The picked printer's two papers, read-only: what its
                                // driver reports, and the virtual paper the preview draws.
                                bill_preview_reported := WrapLabel{width: Fill body: " " font_color: #x6B4A3F font_size: 12.}
                                bill_preview_virtual := WrapLabel{width: Fill body: " " font_color: #x6B4A3F font_size: 12.}
                                // Where the slip sits on a paper bigger than it: a picture of
                                // the paper in nine squares (owner, 2026-11-17); the Preview ℹ
                                // explains them (docs/PRINTER.md § Paper and preview).
                                bill_place_grid := View{width: Fit height: Fit flow: Down spacing: 4 margin: Inset{left: 0. right: 0. top: 2. bottom: 8.}
                                    View{width: Fit height: Fit flow: Right spacing: 4
                                        View{width: Fit height: Fit flow: Overlay
                                            bill_place_0_0 := PlaceCell{}
                                            bill_place_0_0_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            bill_place_0_1 := PlaceCell{}
                                            bill_place_0_1_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            bill_place_0_2 := PlaceCell{}
                                            bill_place_0_2_on := PlaceCellOn{visible: false}
                                        }
                                    }
                                    View{width: Fit height: Fit flow: Right spacing: 4
                                        View{width: Fit height: Fit flow: Overlay
                                            bill_place_1_0 := PlaceCell{}
                                            bill_place_1_0_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            bill_place_1_1 := PlaceCell{}
                                            bill_place_1_1_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            bill_place_1_2 := PlaceCell{}
                                            bill_place_1_2_on := PlaceCellOn{visible: false}
                                        }
                                    }
                                    View{width: Fit height: Fit flow: Right spacing: 4
                                        View{width: Fit height: Fit flow: Overlay
                                            bill_place_2_0 := PlaceCell{}
                                            bill_place_2_0_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            bill_place_2_1 := PlaceCell{}
                                            bill_place_2_1_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            bill_place_2_2 := PlaceCell{}
                                            bill_place_2_2_on := PlaceCellOn{visible: false}
                                        }
                                    }
                                }
                                } // bill_paper_block
                                bill_format_preview_card := View{
                                    width: Fill height: Fit
                                    bill_format_preview := mod.widgets.KotSlipPreview{}
                                }
                                bill_format_reset := StackSecondaryBtn{text: "Reset to default"}
                                bill_format_test := StackSecondaryBtn{text: "Test bill"}
                                }
                                } // bill_preview_col
                                } // bill_split
                                FormCard{
                                visible: false
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{x: 0.0 y: 0.5}
                                    h_std_print := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                                    width: Fit
                                                    body: "Bill print size" font_color: #x260B08 font_size: 16.}
                                    std_print_help := InfoHelp{
                                        tip: "Font size for Standard Portrait and Landscape bill jobs on OS / document printers (enter points). Same size on both orientations. Kitchen slip sizes are on the KOT tab."
                                    }
                                }
                                h_std_size := WrapLabel{
                                    body: "Font size"
                                    font_color: #x260B08
                                    font_size: 14.
                                }
                                std_size_input := FieldInput{empty_text: "e.g. 18, 20, 26…"}
                                // Legacy hot-reload ids — hidden; numeric size replaces Small/Normal/Large.
                                View{width: Fill height: Fit visible: false
                                    std_size_s := SegBtn{text: ""}
                                    std_size_s_on := SegBtnOn{text: "" visible: false}
                                    std_size_m := SegBtn{text: ""}
                                    std_size_m_on := SegBtnOn{text: "" visible: false}
                                    std_size_l := SegBtn{text: ""}
                                    std_size_l_on := SegBtnOn{text: "" visible: false}
                                }
                                std_print_save := StackPrimaryBtn{text: "Save bill print size"}
                                }
                                } // bill_format_body
                                kot_format_body := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                FormCard{
                                h_kot_layout := WrapLabel{body: "Layout" font_color: #x260B08 font_size: 14.}
                                View{width: Fill height: Fit flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        kot_layout_portrait := SegBtn{text: "Portrait"}
                                        kot_layout_portrait_on := SegBtnOn{text: "Portrait" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        kot_layout_landscape := SegBtn{text: "Landscape"}
                                        kot_layout_landscape_on := SegBtnOn{text: "Landscape" visible: false}
                                    }
                                }
                                View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                    h_kot_delivery := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit body: "How the job is sent" font_color: #x260B08 font_size: 14.
                                    }
                                    kot_delivery_help := InfoHelp{tip: "Fallback for printers that have no send method yet. Prefer Settings → Printers — each device has its own. Bill and kitchen tickets may use any printer."}
                                }
                                kot_deliv_row := View{width: Fill height: Fit flow: Down spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        kot_deliv_os := SegBtn{text: "OS document (system spooler)"}
                                        kot_deliv_os_on := SegBtnOn{text: "OS document (system spooler)" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        kot_deliv_escpos := SegBtn{text: "ESC/POS thermal commands"}
                                        kot_deliv_escpos_on := SegBtnOn{text: "ESC/POS thermal commands" visible: false}
                                    }
                                }
                                h_kot_copies := WrapLabel{
                                    body: "Copies"
                                    font_color: #x260B08
                                    font_size: 14.
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        kot_copies_1 := SegBtn{text: "1"}
                                        kot_copies_1_on := SegBtnOn{text: "1" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        kot_copies_2 := SegBtn{text: "2"}
                                        kot_copies_2_on := SegBtnOn{text: "2" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        kot_copies_3 := SegBtn{text: "3"}
                                        kot_copies_3_on := SegBtnOn{text: "3" visible: false}
                                    }
                                }
                                }
                                kot_split := View{width: Fill height: Fit flow: Down spacing: 12
                                kot_form_col := View{width: Fill height: Fit flow: Down
                                FormCard{
                                // Kind first: every line below is styled for the kind picked here.
                                h_kot_kind := WrapLabel{body: "KOT kind" font_color: #x260B08 font_size: 14.}
                                kot_kind_row := View{width: Fill height: Fit flow: Down spacing: 6
                                    kot_kind_a := View{width: Fill height: Fit flow: Right spacing: 6
                                        View{width: Fill height: Fit flow: Overlay
                                            kot_kind_original := SegBtn{text: "Original"}
                                            kot_kind_original_on := SegBtnOn{text: "Original" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            kot_kind_duplicate := SegBtn{text: "Duplicate"}
                                            kot_kind_duplicate_on := SegBtnOn{text: "Duplicate" visible: false}
                                        }
                                    }
                                    kot_kind_b := View{width: Fill height: Fit flow: Right spacing: 6
                                        View{width: Fill height: Fit flow: Overlay
                                            kot_kind_modified := SegBtn{text: "Modified"}
                                            kot_kind_modified_on := SegBtnOn{text: "Modified" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            kot_kind_cancelled := SegBtn{text: "Cancelled"}
                                            kot_kind_cancelled_on := SegBtnOn{text: "Cancelled" visible: false}
                                        }
                                    }
                                }
                                // Copy the line styles of another kind into this one (the kind being
                                // edited hides its own button).
                                kot_copy_row := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                    View{width: Fit height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                        h_kot_copy_from := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                            width: Fit body: "Copy from" font_color: #x260B08 font_size: 14.
                                        }
                                        kot_copy_from_help := InfoHelp{tip: ""}
                                    }
                                    View{width: Fill height: Fit flow: Right spacing: 6
                                        kot_copy_original := StackLightBtn{text: "Original"}
                                        kot_copy_duplicate := StackLightBtn{text: "Duplicate"}
                                        kot_copy_modified := StackLightBtn{text: "Modified"}
                                        kot_copy_cancelled := StackLightBtn{text: "Cancelled"}
                                    }
                                }
                                View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                    h_kot_format_fields := WrapLabel{width: Fit body: "Fields" font_color: #x260B08 font_size: 16.}
                                    View{width: Fill height: Fit}
                                    kot_custom_add := QuietFitBtn{text: "Add line"}
                                    kot_apply_all := QuietFitBtn{text: "Apply to all"}
                                }
                                // Lines before the open one (the list is the print order).
                                View{width: Fill height: Fit flow: Down spacing: 4
                                    kot_row_0 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_0 := KotRowBtn{text: ""}
                                        kot_pick_0_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_1 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_1 := KotRowBtn{text: ""}
                                        kot_pick_1_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_2 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_2 := KotRowBtn{text: ""}
                                        kot_pick_2_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_3 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_3 := KotRowBtn{text: ""}
                                        kot_pick_3_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_4 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_4 := KotRowBtn{text: ""}
                                        kot_pick_4_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_5 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_5 := KotRowBtn{text: ""}
                                        kot_pick_5_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_6 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_6 := KotRowBtn{text: ""}
                                        kot_pick_6_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_7 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_7 := KotRowBtn{text: ""}
                                        kot_pick_7_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_8 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_8 := KotRowBtn{text: ""}
                                        kot_pick_8_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_9 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_9 := KotRowBtn{text: ""}
                                        kot_pick_9_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_10 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_10 := KotRowBtn{text: ""}
                                        kot_pick_10_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_11 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_11 := KotRowBtn{text: ""}
                                        kot_pick_11_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_12 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_12 := KotRowBtn{text: ""}
                                        kot_pick_12_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_row_13 := View{width: Fill height: Fit flow: Overlay
                                        kot_pick_13 := KotRowBtn{text: ""}
                                        kot_pick_13_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                }
                                // The open line, edited where it sits (same as the Bill tab).
                                kot_line_editor := RoundedView{
                                    width: Fill height: Fit flow: Down spacing: 8
                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 8.}
                                    padding: Inset{left: 12. right: 12. top: 10. bottom: 12.}
                                    draw_bg.color: #xFFF8F4
                                    draw_bg.border_radius: 12.
                                    draw_bg.border_size: 1.5
                                    draw_bg.border_color: #x9A0E10
                                    kot_line_head := View{width: Fill height: Fit flow: Down spacing: 8
                                        kot_line_main := View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                            kot_line_id := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                kot_field_up := ChipBtn{text: "↑"}
                                                kot_field_down := ChipBtn{text: "↓"}
                                                kot_line_name := WrapLabel{width: Fill body: "" font_color: #x260B08 font_size: 15.}
                                            }
                                            kot_line_vis := View{width: Fit height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                kot_vis_chips := View{width: Fit height: Fit flow: Right spacing: 6
                                                    View{width: Fit height: Fit flow: Overlay
                                                        kot_field_show := SegBtn{width: Fit text: "Show"}
                                                        kot_field_show_on := SegBtnOn{width: Fit text: "Show" visible: false}
                                                    }
                                                    View{width: Fit height: Fit flow: Overlay
                                                        kot_field_hide := SegBtn{width: Fit text: "Hide"}
                                                        kot_field_hide_on := SegBtnOn{width: Fit text: "Hide" visible: false}
                                                    }
                                                }
                                                kot_custom_remove := QuietFitBtn{text: "Remove" visible: false}
                                                h_kot_field_size := WrapLabel{width: Fit body: "Font size" font_color: #x260B08 font_size: 13.}
                                                kot_field_size_input := FieldInput{width: 88 empty_text: "px"}
                                            }
                                        }
                                        kot_line_style := View{width: Fill height: Fit flow: Right spacing: 8
                                            kot_line_weight := View{width: Fill height: Fit flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    kot_field_weight_light := SegBtn{text: "Light"}
                                                    kot_field_weight_light_on := SegBtnOn{text: "Light" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    kot_field_weight_reg := SegBtn{text: "Regular"}
                                                    kot_field_weight_reg_on := SegBtnOn{text: "Regular" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    kot_field_weight_bold := SegBtn{text: "Bold"}
                                                    kot_field_weight_bold_on := SegBtnOn{text: "Bold" visible: false}
                                                }
                                            }
                                            kot_line_align := View{width: Fill height: Fit flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    kot_align_start := SegBtn{text: "Start"}
                                                    kot_align_start_on := SegBtnOn{text: "Start" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    kot_align_center := SegBtn{text: "Center"}
                                                    kot_align_center_on := SegBtnOn{text: "Center" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    kot_align_end := SegBtn{text: "End"}
                                                    kot_align_end_on := SegBtnOn{text: "End" visible: false}
                                                }
                                            }
                                        }
                                    }
                                    kot_custom_value_row := View{width: Fill height: Fit visible: false
                                        kot_custom_value := FieldInput{empty_text: "Custom line text"}
                                    }
                                    // Title: its text, and this kind's banner printed above it in the
                                    // same style.
                                    kot_title_pieces := View{width: Fill height: Fit flow: Down spacing: 8 visible: false
                                        kot_title_input := FieldInput{width: Fill empty_text: "Title"}
                                        // The banner has its own name and its own On / Off: it
                                        // printed on when the Title was set to Hide.
                                        View{width: Fill height: Fit flow: Down spacing: 4
                                            h_kot_banner := WrapLabel{body: "Kind banner" font_color: #x260B08 font_size: 14.}
                                            kot_banner_input := FieldInput{width: Fill empty_text: "Kind banner"}
                                            View{width: Fill height: Fit flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    kot_banner_on := SegBtn{text: "On"}
                                                    kot_banner_on_on := SegBtnOn{text: "On" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    kot_banner_off := SegBtn{text: "Off"}
                                                    kot_banner_off_on := SegBtnOn{text: "Off" visible: false}
                                                }
                                            }
                                        }
                                    }
                                    // Item / Qty: switches, one row per column, the kitchen note last.
                                    kot_item_pieces := View{width: Fill height: Fit flow: Down spacing: 10 visible: false
                                        kot_item_opts_a := View{width: Fill height: Fit flow: Right spacing: 12
                                            View{width: Fill height: Fit flow: Down spacing: 4
                                                h_kot_item_header := WrapLabel{body: "Column headers" font_color: #x260B08 font_size: 14.}
                                                View{width: Fill height: Fit flow: Right spacing: 6
                                                    View{width: Fill height: Fit flow: Overlay
                                                        kot_item_header_on := SegBtn{text: "On"}
                                                        kot_item_header_on_on := SegBtnOn{text: "On" visible: false}
                                                    }
                                                    View{width: Fill height: Fit flow: Overlay
                                                        kot_item_header_off := SegBtn{text: "Off"}
                                                        kot_item_header_off_on := SegBtnOn{text: "Off" visible: false}
                                                    }
                                                }
                                            }
                                            View{width: Fill height: Fit flow: Down spacing: 4
                                                h_kot_strike := WrapLabel{body: "Strike dish name" font_color: #x260B08 font_size: 14.}
                                                View{width: Fill height: Fit flow: Right spacing: 6
                                                    View{width: Fill height: Fit flow: Overlay
                                                        kot_strike_on := SegBtn{text: "On"}
                                                        kot_strike_on_on := SegBtnOn{text: "On" visible: false}
                                                    }
                                                    View{width: Fill height: Fit flow: Overlay
                                                        kot_strike_off := SegBtn{text: "Off"}
                                                        kot_strike_off_on := SegBtnOn{text: "Off" visible: false}
                                                    }
                                                }
                                            }
                                        }
                                        kot_item_opts_b := View{width: Fill height: Fit flow: Right spacing: 12 align: Align{y: 1.0}
                                            View{width: Fill height: Fit flow: Down spacing: 4
                                                h_kot_strike_note := WrapLabel{body: "Strike dish note" font_color: #x260B08 font_size: 14.}
                                                View{width: Fill height: Fit flow: Right spacing: 6
                                                    View{width: Fill height: Fit flow: Overlay
                                                        kot_strike_note_on := SegBtn{text: "On"}
                                                        kot_strike_note_on_on := SegBtnOn{text: "On" visible: false}
                                                    }
                                                    View{width: Fill height: Fit flow: Overlay
                                                        kot_strike_note_off := SegBtn{text: "Off"}
                                                        kot_strike_note_off_on := SegBtnOn{text: "Off" visible: false}
                                                    }
                                                }
                                            }
                                            kot_item_prefix_input := FieldInput{width: Fill empty_text: "Item prefix"}
                                        }
                                        View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                            h_kot_item_cols := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit body: "Columns" font_color: #x260B08 font_size: 14.
                                            }
                                            kot_columns_help := InfoHelp{tip: ""}
                                        }
                                        kot_col_row_0 := View{width: Fill height: Fit flow: Down spacing: 6
                                            padding: Inset{left: 0. right: 0. top: 6. bottom: 6.}
                                            col_name := WrapLabel{width: Fill body: "Dish name" font_color: #x260B08 font_size: 14.}
                                            col_fields := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                // A text box ignores being hidden; this box does not.
                                                col_header_box := View{width: Fill height: Fit
                                                    col_header := FieldInput{width: Fill empty_text: ""}
                                                }
                                                // The three numbers stay one row on every width.
                                                col_nums := View{width: 348 height: Fit flow: Right spacing: 6
                                                    col_width := FieldInput{width: Fill empty_text: ""}
                                                    col_start := FieldInput{width: Fill empty_text: ""}
                                                    col_end := FieldInput{width: Fill empty_text: ""}
                                                }
                                            }
                                            col_align := View{width: Fill height: Fit flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_start := SegBtn{text: "Start"}
                                                    col_a_start_on := SegBtnOn{text: "Start" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_center := SegBtn{text: "Center"}
                                                    col_a_center_on := SegBtnOn{text: "Center" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_end := SegBtn{text: "End"}
                                                    col_a_end_on := SegBtnOn{text: "End" visible: false}
                                                }
                                            }
                                        }
                                        kot_col_row_1 := View{width: Fill height: Fit flow: Down spacing: 6
                                            padding: Inset{left: 0. right: 0. top: 6. bottom: 6.}
                                            col_name := WrapLabel{width: Fill body: "Qty" font_color: #x260B08 font_size: 14.}
                                            col_fields := View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                // A text box ignores being hidden; this box does not.
                                                col_header_box := View{width: Fill height: Fit
                                                    col_header := FieldInput{width: Fill empty_text: ""}
                                                }
                                                // The three numbers stay one row on every width.
                                                col_nums := View{width: 348 height: Fit flow: Right spacing: 6
                                                    col_width := FieldInput{width: Fill empty_text: ""}
                                                    col_start := FieldInput{width: Fill empty_text: ""}
                                                    col_end := FieldInput{width: Fill empty_text: ""}
                                                }
                                            }
                                            col_align := View{width: Fill height: Fit flow: Right spacing: 6
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_start := SegBtn{text: "Start"}
                                                    col_a_start_on := SegBtnOn{text: "Start" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_center := SegBtn{text: "Center"}
                                                    col_a_center_on := SegBtnOn{text: "Center" visible: false}
                                                }
                                                View{width: Fill height: Fit flow: Overlay
                                                    col_a_end := SegBtn{text: "End"}
                                                    col_a_end_on := SegBtnOn{text: "End" visible: false}
                                                }
                                            }
                                        }
                                        kot_footer_input := FieldInput{width: Fill empty_text: "Kitchen note (optional)"}
                                    }
                                }
                                // Lines after the open one.
                                View{width: Fill height: Fit flow: Down spacing: 4
                                    kot_after_row_0 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_0 := KotRowBtn{text: ""}
                                        kot_after_0_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_1 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_1 := KotRowBtn{text: ""}
                                        kot_after_1_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_2 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_2 := KotRowBtn{text: ""}
                                        kot_after_2_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_3 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_3 := KotRowBtn{text: ""}
                                        kot_after_3_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_4 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_4 := KotRowBtn{text: ""}
                                        kot_after_4_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_5 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_5 := KotRowBtn{text: ""}
                                        kot_after_5_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_6 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_6 := KotRowBtn{text: ""}
                                        kot_after_6_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_7 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_7 := KotRowBtn{text: ""}
                                        kot_after_7_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_8 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_8 := KotRowBtn{text: ""}
                                        kot_after_8_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_9 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_9 := KotRowBtn{text: ""}
                                        kot_after_9_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_10 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_10 := KotRowBtn{text: ""}
                                        kot_after_10_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_11 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_11 := KotRowBtn{text: ""}
                                        kot_after_11_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_12 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_12 := KotRowBtn{text: ""}
                                        kot_after_12_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                    kot_after_row_13 := View{width: Fill height: Fit flow: Overlay visible: false
                                        kot_after_13 := KotRowBtn{text: ""}
                                        kot_after_13_on := KotRowBtnOn{text: "" visible: false}
                                    }
                                }
                                }
                                } // kot_form_col
                                kot_preview_col := View{width: Fill height: Fit flow: Down
                                // Wide screens: grows so the preview sits beside the open line.
                                kot_preview_lead := View{width: Fill height: 0}
                                FormCard{
                                View{width: Fill height: Fit flow: Right spacing: 0 align: Align{y: 0.5}
                                    h_kot_preview := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit body: "Preview" font_color: #x260B08 font_size: 14.
                                    }
                                    kot_preview_help := InfoHelp{tip: " "}
                                }
                                mod.widgets.ComboField{field: "kot_preview_source"
                                    kot_preview_source_dd := ComboFace{text: "Sample"}
                                }
                                kot_preview_source_input := FieldInput{
                                    height: 0.
                                    empty_text: ""
                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                    padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                }
                                kot_preview_source_suggest := mod.widgets.SuggestList{field: "kot_preview_source"}
                                // Which printer's paper the preview is drawn on — every saved
                                // printer; picking one changes the preview only (docs/PRINTER.md
                                // § Paper and preview).
                                mod.widgets.ComboField{field: "kot_preview_paper"
                                    kot_preview_paper_dd := ComboFace{text: "Paper"}
                                }
                                kot_preview_paper_input := FieldInput{
                                    height: 0.
                                    empty_text: ""
                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                    padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                }
                                kot_preview_paper_suggest := mod.widgets.SuggestList{field: "kot_preview_paper"}
                                // The picked printer's two papers, read-only: what its
                                // driver reports, and the virtual paper the preview draws.
                                kot_preview_reported := WrapLabel{width: Fill body: " " font_color: #x6B4A3F font_size: 12.}
                                kot_preview_virtual := WrapLabel{width: Fill body: " " font_color: #x6B4A3F font_size: 12.}
                                // Where the slip sits on a paper bigger than it: a picture of
                                // the paper in nine squares (owner, 2026-11-17); the Preview ℹ
                                // explains them (docs/PRINTER.md § Paper and preview).
                                kot_place_grid := View{width: Fit height: Fit flow: Down spacing: 4 margin: Inset{left: 0. right: 0. top: 2. bottom: 8.}
                                    View{width: Fit height: Fit flow: Right spacing: 4
                                        View{width: Fit height: Fit flow: Overlay
                                            kot_place_0_0 := PlaceCell{}
                                            kot_place_0_0_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            kot_place_0_1 := PlaceCell{}
                                            kot_place_0_1_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            kot_place_0_2 := PlaceCell{}
                                            kot_place_0_2_on := PlaceCellOn{visible: false}
                                        }
                                    }
                                    View{width: Fit height: Fit flow: Right spacing: 4
                                        View{width: Fit height: Fit flow: Overlay
                                            kot_place_1_0 := PlaceCell{}
                                            kot_place_1_0_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            kot_place_1_1 := PlaceCell{}
                                            kot_place_1_1_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            kot_place_1_2 := PlaceCell{}
                                            kot_place_1_2_on := PlaceCellOn{visible: false}
                                        }
                                    }
                                    View{width: Fit height: Fit flow: Right spacing: 4
                                        View{width: Fit height: Fit flow: Overlay
                                            kot_place_2_0 := PlaceCell{}
                                            kot_place_2_0_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            kot_place_2_1 := PlaceCell{}
                                            kot_place_2_1_on := PlaceCellOn{visible: false}
                                        }
                                        View{width: Fit height: Fit flow: Overlay
                                            kot_place_2_2 := PlaceCell{}
                                            kot_place_2_2_on := PlaceCellOn{visible: false}
                                        }
                                    }
                                }
                                kot_format_preview_card := View{
                                    width: Fill height: Fit
                                    kot_format_preview := mod.widgets.KotSlipPreview{}
                                }
                                kot_format_reset := StackSecondaryBtn{text: "Reset to default"}
                                mod.widgets.ComboField{field: "kot_test_printers"
                                    kot_test_printers_dd := ComboFace{text: "Printers for Test KOT"}
                                }
                                kot_test_printers_input := FieldInput{
                                    height: 0.
                                    empty_text: ""
                                    margin: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                    padding: Inset{left: 0. right: 0. top: 0. bottom: 0.}
                                }
                                kot_test_printers_suggest := mod.widgets.StationCheckList{field: "kot_test_printers"}
                                kot_format_test := StackSecondaryBtn{text: "Test KOT"}
                                }
                                } // kot_preview_col
                                } // kot_split
                                } // kot_format_body
                                // The bill as an SMS: a short text with ready-made
                                // fields, sent from the shop's own SMS phone.
                                sms_format_body := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                FormCard{
                                    sms_format_note := WrapLabel{
                                        body: ""
                                        font_color: #x6B4A3F
                                        font_size: 13.
                                    }
                                    sms_no_gateway := WrapLabel{
                                        body: ""
                                        font_color: #x9A0E10
                                        font_size: 13.
                                        visible: false
                                    }
                                    sms_text_input := FieldInput{empty_text: "Your bill SMS text"}
                                    // Tap a field: it goes at the end of the text.
                                    View{
                                        width: Fill height: Fit
                                        flow: Right{wrap: true} spacing: 6
                                        sms_field_shop := QuietFitBtn{text: "Shop name"}
                                        sms_field_bill_no := QuietFitBtn{text: "Bill number"}
                                        sms_field_total := QuietFitBtn{text: "Total"}
                                        sms_field_date := QuietFitBtn{text: "Date"}
                                    }
                                    RoundedView{
                                        width: Fill height: Fit
                                        padding: Inset{left: 14. right: 14. top: 12. bottom: 12.}
                                        draw_bg.color: #xF7EFE8
                                        draw_bg.border_radius: 12.
                                        sms_preview := WrapLabel{
                                            body: ""
                                            font_color: #x260B08
                                            font_size: 14.
                                        }
                                    }
                                    sms_count := WrapLabel{
                                        body: ""
                                        font_color: #x6B4A3F
                                        font_size: 12.
                                    }
                                    sms_format_reset := StackSecondaryBtn{text: "Reset to default"}
                                }
                                } // sms_format_body
                                                                }
                                settings_panel_selling := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    FormCard{
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{x: 0.0 y: 0.5}
                                            h_schemes := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit
                                                body: "Schemes / offers" font_color: #x260B08 font_size: 16.}
                                            settings_schemes_help := InfoHelp{
                                                tip: "Buy X get Y — applied automatically when you settle. Example: Buy 2 Thali get 1 Chaas."
                                            }
                                        }
                                        schemes_label := mod.widgets.ReportText{}
                                        scheme_bogo_input := FieldInput{empty_text: "Buy 2 Thali get 1 Chaas"}
                                        scheme_add := StackPrimaryBtn{text: "Add BOGO"}
                                    }
                                    FormCard{
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{x: 0.0 y: 0.5}
                                            h_zero_sales := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit
                                                body: "Zero-value sales" font_color: #x260B08 font_size: 16.}
                                            settings_zero_sales_help := InfoHelp{
                                                tip: "Allow dishes priced at zero and bills settled at zero (complimentary). On by default so free covers still appear in Frequent and day books."
                                            }
                                        }
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 6
                                            View{width: Fill height: Fit flow: Overlay
                                                zero_sales_on_btn := SegBtn{text: "Allow ₹0"}
                                                zero_sales_on_btn_on := SegBtnOn{text: "Allow ₹0" visible: false}
                                            }
                                            View{width: Fill height: Fit flow: Overlay
                                                zero_sales_off_btn := SegBtn{text: "Require price"}
                                                zero_sales_off_btn_on := SegBtnOn{text: "Require price" visible: false}
                                            }
                                        }
                                    }
                                    FormCard{
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{x: 0.0 y: 0.5}
                                            h_aggregator_import := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit
                                                body: "Aggregator orders (file)" font_color: #x260B08 font_size: 18.}
                                            settings_aggregator_help := InfoHelp{
                                                tip: "Optional: put import_aggregator_orders.json in the backups folder, then tap Import. Never blocks the counter; live delivery apps are Cloud."
                                            }
                                        }
                                        ActionStack{
                                            aggregator_import_btn := StackSecondaryBtn{text: "Import aggregator file"}
                                            aggregator_import_cancel := StackLightBtn{text: "Cancel" visible: false}
                                            aggregator_import_progress := WrapLabel{visible: false body: "" font_color: #x260B08 font_size: 15.}
                                        }
                                    }
                                }
                                settings_panel_alerts := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    FormCard{
                                        // Explanation in the ℹ (heading row), not a paragraph.
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{y: 0.5}
                                            h_alerts := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit body: "Alerts" font_color: #x260B08 font_size: 16.
                                            }
                                            h_alerts_help := InfoHelp{
                                                tip: "How long status messages stay on screen for you (this login)."
                                            }
                                        }
                                        snack_secs_input := FieldInput{empty_text: "Seconds (3–60, default 10)"}
                                        snack_secs_save := StackPrimaryBtn{text: "Save alert time"}
                                    }
                                }
                                settings_panel_whatsapp := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    FormCard{
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{y: 0.5}
                                            h_whatsapp := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit body: "WhatsApp" font_color: #x260B08 font_size: 16.
                                            }
                                            h_whatsapp_help := InfoHelp{
                                                tip: "Connect the shop's own WhatsApp Business number. Bills then go to customers as a PDF from that number. Comes with a live cloud year; Meta bills WhatsApp messages to the shop directly."
                                            }
                                        }
                                        whatsapp_server_hint := WrapLabel{
                                            width: Fill
                                            body: ""
                                            font_color: #x6B4A3F
                                            font_size: 13.
                                            visible: false
                                        }
                                        wa_status_label := WrapLabel{
                                            width: Fill
                                            body: ""
                                            font_color: #x260B08
                                            font_size: 14.
                                        }
                                        wa_review_label := WrapLabel{
                                            width: Fill
                                            body: ""
                                            font_color: #x6B4A3F
                                            font_size: 13.
                                            visible: false
                                        }
                                        ActionStack{
                                            wa_connect_btn := StackPrimaryBtn{text: "Connect WhatsApp"}
                                            wa_check_btn := StackSecondaryBtn{text: "Check again"}
                                            wa_disconnect_btn := DangerBtn{text: "Disconnect" visible: false}
                                        }
                                    }
                                }
                                settings_panel_sms := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    FormCard{
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{y: 0.5}
                                            h_sms := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit body: "Local SMS" font_color: #x260B08 font_size: 16.
                                            }
                                            h_sms_help := InfoHelp{
                                                tip: "On the phone: SMS Gateway, Allow a new app, then type that 6-digit code here. Same Wi-Fi. With no phone paired, SMS stays queued and the counter keeps working."
                                            }
                                        }
                                        sms_status_label := WrapLabel{
                                            width: Fill
                                            body: ""
                                            font_color: #x260B08
                                            font_size: 14.
                                        }
                                        sms_code_input := FieldInput{empty_text: "6-digit Allow code"}
                                        ActionStack{
                                            sms_pair_btn := StackPrimaryBtn{text: "Pair phone"}
                                            sms_forget_btn := DangerBtn{text: "Forget phone"}
                                        }
                                    }
                                }
                                // Cloud account — same Firebase path as Lock; findable while unlocked.
                                settings_panel_cloud := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    FormCard{
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 0
                                            align: Align{y: 0.5}
                                            h_cloud := WrapLabel{
                                                // Long words (a phone, a longer language) wrap beside the ℹ.
                                                wrap_long: true beside: 38.
                                                width: Fit body: "Khaynjo account" font_color: #x260B08 font_size: 16.
                                            }
                                            h_cloud_help := InfoHelp{
                                                tip: "Sign in with the same account as khaynjo.com/account. Links this shop for live cloud sync."
                                            }
                                        }
                                        settings_cloud_linked := WrapLabel{
                                            width: Fill
                                            body: ""
                                            font_color: #x260B08
                                            font_size: 13.
                                            visible: false
                                        }
                                        // This shop's id, as khaynjo.com's shop and Account
                                        // pages show it next to the shop's name: the buyer
                                        // matches the two. Selectable, plus Copy.
                                        settings_shop_id_row := View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 10
                                            align: Align{y: 0.5}
                                            visible: false
                                            settings_shop_id := WrapLabel{
                                                width: Fill
                                                body: ""
                                                font_color: #x260B08
                                                font_size: 13.
                                            }
                                            settings_shop_id_copy := QuietFitBtn{text: "Copy"}
                                        }
                                        // The Owner, on the shop device, when signed in or linked
                                        // (cloud_auth::may_sign_out): drops the session and the link here.
                                        settings_cloud_sign_out := QuietFitBtn{text: "Sign out" visible: false}
                                        // One box, so the typed fields hide together (a TextInput has
                                        // no visibility of its own).
                                        settings_cloud_fields := View{
                                            width: Fill height: Fit
                                            flow: Down spacing: 14
                                            settings_cloud_name := FieldInput{empty_text: "Name (optional)"}
                                            settings_cloud_email := FieldInput{empty_text: "Email"}
                                            // Its eye shows what was typed (the header eye only hides money).
                                            View{width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                                settings_cloud_password := FieldInput{
                                                    empty_text: "Password"
                                                    is_password: true
                                                }
                                                settings_cloud_password_eye := EyeIconBtn{}
                                            }
                                        }
                                        settings_cloud_ok := StackPrimaryBtn{text: "Continue"}
                                        settings_cloud_progress := WrapLabel{
                                            visible: false
                                            body: "Signing in…"
                                            font_color: #x260B08
                                            font_size: 15.
                                        }
                                        settings_cloud_cancel := QuietFitBtn{text: "Cancel" visible: false}
                                        settings_cloud_reopen := QuietFitBtn{text: "Open the page again" visible: false}
                                        settings_cloud_forgot := QuietFitBtn{text: "Forgot password?"}
                                        // Phone (SMS code) and Google / Microsoft / GitHub, in the app
                                        // (cloud_auth_inapp). Shown only where this build can use them.
                                        settings_cloud_phone_row := View{
                                            visible: false
                                            width: Fill height: Fit
                                            flow: Down spacing: 8
                                            settings_cloud_phone := FieldInput{empty_text: "Phone with country code (+91…)"}
                                            settings_cloud_phone_send := QuietFitBtn{text: "Text me a code"}
                                        }
                                        settings_cloud_code_row := View{
                                            visible: false
                                            width: Fill height: Fit
                                            flow: Down spacing: 8
                                            settings_cloud_phone_code := FieldInput{empty_text: "6-digit code"}
                                            settings_cloud_phone_verify := StackPrimaryBtn{text: "Verify code"}
                                        }
                                        settings_cloud_google := QuietFitBtn{text: "Continue with Google" visible: false}
                                        settings_cloud_microsoft := QuietFitBtn{text: "Continue with Microsoft" visible: false}
                                        settings_cloud_github := QuietFitBtn{text: "Continue with GitHub" visible: false}
                                        settings_cloud_shop := QuietFitBtn{text: "Cloud shop"}
                                        // Android in place of the button (cloud_auth::can_link_to_purchase).
                                        settings_cloud_shop_web := WrapLabel{
                                            visible: false
                                            width: Fill
                                            body: "Buy or renew Khaynjo Cloud on khaynjo.com"
                                        }
                                        // Delete the account, or get a deleted one back: the website's
                                        // page (sells nothing; Google Play asks for this in the app).
                                        settings_cloud_delete := QuietFitBtn{text: "Delete or restore account"}
                                    }
                                }
                                settings_panel_backup := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
h_backup := WrapLabel{body: "Backup" font_color: #x260B08 font_size: 16.}
                                // Shop setup files (store_setup.rs): config only, never bills.
                                setup_files_box := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 8
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        h_setup_files := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                            width: Fit
                                            body: "Shop setup file"
                                            font_color: #x260B08
                                            font_size: 15.
                                        }
                                        setup_files_help := InfoHelp{tip: ""}
                                    }
                                    setup_copy_banner := WrapLabel{
                                        width: Fill
                                        visible: false
                                        body: " "
                                        font_color: #xB43A12
                                        font_size: 13.
                                    }
                                    setup_actions := ActionStack{
                                        setup_changes_btn := StackPrimaryBtn{text: "Save my changes as a file…" visible: false}
                                        setup_save_btn := NavBtn{text: "Save shop setup as a file…"}
                                        setup_help_btn := NavBtn{text: "Send a copy for setup help…"}
                                        setup_load_btn := NavBtn{text: "Load a setup file…"}
                                        setup_undo_btn := NavBtn{text: "Undo the last setup import" visible: false}
                                    }
                                    // The review of a picked file: what it changes here.
                                    setup_review := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        visible: false
                                        setup_review_title := WrapLabel{
                                            width: Fill
                                            body: "Check what the file changes"
                                            font_color: #x260B08
                                            font_size: 15.
                                        }
                                        setup_review_summary := WrapLabel{
                                            width: Fill
                                            body: " "
                                            font_color: #x6B4A3F
                                            font_size: 12.
                                        }
                                        setup_review_list := mod.widgets.SetupChangeList{}
                                        setup_review_yes := FoundServerRow{text: " " visible: false}
                                        ActionStack{
                                            setup_apply_btn := StackPrimaryBtn{text: "Apply"}
                                            setup_review_print_only := StackSecondaryBtn{text: "Only print settings"}
                                            setup_review_cancel := StackLightBtn{text: "Cancel"}
                                        }
                                    }
                                }
                                backup_auto_label := WrapLabel{
                                    width: Fill
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                }
                                ActionStack{
                                    backup_copy_btn := NavBtn{text: "Also copy backups to a folder…"}
                                    backup_copy_cancel := StackLightBtn{text: "Cancel" visible: false}
                                    backup_copy_progress := WrapLabel{visible: false body: "" font_color: #x260B08 font_size: 15.}
                                }
                                db_path_label := WrapLabel{body: "" font_color: #x260B08}
                                audit_label := mod.widgets.ReportText{}
                                ActionStack{
                                    backup_btn := StackPrimaryBtn{text: "Create backup"}
                                    backup_cancel := StackLightBtn{text: "Cancel" visible: false}
                                    backup_progress := WrapLabel{visible: false body: "" font_color: #x260B08 font_size: 15.}
                                }
                                backup_path_label := WrapLabel{body: "" font_color: #x260B08}
                                // Windows / Linux: the manual backup sits in the shop's own
                                // folder, which Remove server deletes: show the folder and
                                // save a copy anywhere (Android uses backup_copy_btn).
                                ActionStack{
                                    backup_open_folder := NavBtn{text: "Open backups folder"}
                                    backup_save_copy_btn := NavBtn{text: "Save a backup copy…"}
                                }
                                h_restore_help := WrapLabel{
                                    width: Fill
                                    body: ""
                                    font_color: #x260B08
                                }
                                ActionStack{
                                    restore_btn := NavBtn{text: "Restore backup"}
                                    restore_cancel := StackLightBtn{text: "Cancel" visible: false}
                                    restore_progress := WrapLabel{visible: false body: "" font_color: #x260B08 font_size: 15.}
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_history_retention := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit
                                        body: "Trading history"
                                        font_color: #x260B08
                                        font_size: 17.
                                    }
                                    history_retention_help := InfoHelp{
                                        tip: "Auto-clear old sales and KOTs. Menu, staff, and settings stay. Clear now wipes all trading rows and keeps setup."
                                    }
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        history_off := SegBtn{text: "Keep"}
                                        history_off_on := SegBtnOn{text: "Keep" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        history_day_close := SegBtn{text: "On day close"}
                                        history_day_close_on := SegBtnOn{text: "On day close" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        history_after_hours := SegBtn{text: "After hours"}
                                        history_after_hours_on := SegBtnOn{text: "After hours" visible: false}
                                    }
                                }
                                // After hours: how long, in hours, days or months (no upper
                                // limit, owner 2027-01-02). Shown on the chip's tap; saved
                                // only by Start clearing, tapped twice.
                                history_hours_box := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 6
                                    visible: false
                                    history_hours_input := FieldInput{empty_text: "24"}
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 6
                                        View{width: Fill height: Fit flow: Overlay
                                            history_unit_h := SegBtn{text: "Hours"}
                                            history_unit_h_on := SegBtnOn{text: "Hours" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            history_unit_d := SegBtn{text: "Days"}
                                            history_unit_d_on := SegBtnOn{text: "Days" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            history_unit_m := SegBtn{text: "Months"}
                                            history_unit_m_on := SegBtnOn{text: "Months" visible: false}
                                        }
                                    }
                                    history_hours_save := StackPrimaryBtn{text: "Start clearing"}
                                }
                                // What automatic clearing deletes (both on by default).
                                history_options := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 6
                                    visible: false
                                    View{width: Fill height: Fit flow: Overlay
                                        history_cloud := SegBtn{text: "Also delete from the cloud"}
                                        history_cloud_on := SegBtnOn{text: "✓ Also delete from the cloud" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        history_keep := SegBtn{text: "Keep customer balances"}
                                        history_keep_on := SegBtnOn{text: "✓ Keep customer balances" visible: false}
                                    }
                                    history_options_note := WrapLabel{width: Fill body: " " font_color: #x6B4A3F font_size: 12.}
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_cloud_wipe_policy := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit
                                        body: "Cloud after Backup wipe"
                                        font_color: #x260B08
                                        font_size: 17.
                                    }
                                    cloud_wipe_policy_help := InfoHelp{
                                        tip: "Only for intentional Clear history / Business records — not the emergency PIN or emergency server login. 1 Keep cloud and ask before restore. 2 Keep cloud and auto-restore on next sync. 3 Also delete this shop's cloud diary (type DELETE CLOUD when wiping)."
                                    }
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        cloud_wipe_pause := SegBtn{text: "Keep cloud · ask"}
                                        cloud_wipe_pause_on := SegBtnOn{text: "Keep cloud · ask" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        cloud_wipe_auto := SegBtn{text: "Keep cloud · restore"}
                                        cloud_wipe_auto_on := SegBtnOn{text: "Keep cloud · restore" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        cloud_wipe_delete := SegBtn{text: "Delete cloud too"}
                                        cloud_wipe_delete_on := SegBtnOn{text: "Delete cloud too" visible: false}
                                    }
                                }
                                cloud_wipe_confirm := FieldInput{
                                    empty_text: "Type DELETE CLOUD if deleting cloud"
                                    is_password: false
                                }
                                history_clear_now := DangerBtn{text: "Clear history now"}
                                cloud_restore_btn := StackPrimaryBtn{text: "Restore from cloud"}
                                cloud_fresh_btn := StackSecondaryBtn{text: "Start fresh shop"}
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_wipe_data := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit
                                        body: "Delete local data"
                                        font_color: #x260B08
                                        font_size: 17.
                                    }
                                    wipe_data_help := InfoHelp{
                                        tip: "Owner only — same choices as Windows uninstall. Business records keeps menu/setup. Shop setup removes the books. Confirm with Owner PIN. Emergency PIN / emergency server login are separate and never use this cloud policy."
                                    }
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 6
                                    View{width: Fill height: Fit flow: Overlay
                                        wipe_trading := SegBtn{text: "Business records"}
                                        wipe_trading_on := SegBtnOn{text: "Business records" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        wipe_schema := SegBtn{text: "Shop setup"}
                                        wipe_schema_on := SegBtnOn{text: "Shop setup" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        wipe_ui := SegBtn{text: "Screen preferences"}
                                        wipe_ui_on := SegBtnOn{text: "Screen preferences" visible: false}
                                    }
                                }
                                wipe_owner_pin := FieldInput{
                                    empty_text: "Owner PIN to delete"
                                    is_password: true
                                }
                                wipe_data_btn := DangerBtn{text: "Delete selected"}
                                // The owner's actions on the cloud copy only (cloud_controls).
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{y: 0.5}
                                    h_cloud_copy := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit
                                        body: "Cloud copy"
                                        font_color: #x260B08
                                        font_size: 17.
                                    }
                                    cloud_copy_help := InfoHelp{
                                        tip: "Owner only, on the shop's Server. These change only the cloud copy; this device keeps everything."
                                    }
                                }
                                cloud_clear_date := FieldInput{empty_text: "Clear cloud history before (YYYY-MM-DD)"}
                                cloud_ctl_pin := FieldInput{
                                    empty_text: "Owner PIN"
                                    is_password: true
                                }
                                cloud_ctl_confirm := FieldInput{
                                    empty_text: "Type the words on the button"
                                    is_password: false
                                }
                                cloud_clear_btn := DangerBtn{text: "Clear history · CLEAR CLOUD"}
                                cloud_photos_btn := DangerBtn{text: "Delete photos · DELETE PHOTOS"}
                                cloud_shop_btn := DangerBtn{text: "Delete cloud shop · DELETE CLOUD SHOP"}
                                }
                                // Settings → App updates (app_update.rs): this
                                // copy's version and where it came from, the
                                // newest one, and the buttons. Nothing installs
                                // or restarts without a tap here or on the bar.
                                settings_panel_updates := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        h_updates := WrapLabel{
                                            wrap_long: true beside: 38.
                                            width: Fit
                                            body: "App updates" font_color: #x260B08 font_size: 16.}
                                        updates_help := InfoHelp{
                                            tip: "Khaynjo looks for a new version twice a day. Nothing is installed until you tap. Before it restarts, a copy of the books is saved, and other devices connected to this one reconnect by themselves."
                                        }
                                    }
                                    upd_version_label := WrapLabel{width: Fill body: "" font_color: #x260B08 font_size: 14.}
                                    upd_status_label := WrapLabel{width: Fill body: "" font_color: #x260B08 font_size: 14.}
                                    upd_note_label := WrapLabel{width: Fill body: "" font_color: #x6B4A3F font_size: 13.}
                                    ActionStack{
                                        upd_action := StackPrimaryBtn{text: "Update" visible: false}
                                        upd_check := StackSecondaryBtn{text: "Check for updates"}
                                    }
                                }
                                settings_panel_diag := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        h_diag := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                                    width: Fit
                                                    body: "Diagnostics" font_color: #x260B08 font_size: 16.}
                                        diag_privacy_help := InfoHelp{
                                            tip: "Logs stay on this device. Secrets (PIN, passwords) are never stored. Sharing a package off the device needs your explicit approval each time — never sold or given to third parties."
                                        }
                                    }
                                    diag_status_label := WrapLabel{
                                        width: Fill
                                        body: ""
                                        font_color: #x260B08
                                        font_size: 12.
                                    }
                                    h_diag_level := WrapLabel{body: "Detail level" font_color: #x260B08 font_size: 15.}
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 6
                                        View{width: Fill height: Fit flow: Overlay
                                            diag_level_error := SegBtn{text: "Errors"}
                                            diag_level_error_on := SegBtnOn{text: "Errors" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            diag_level_warn := SegBtn{text: "Warnings"}
                                            diag_level_warn_on := SegBtnOn{text: "Warnings" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            diag_level_info := SegBtn{text: "Info"}
                                            diag_level_info_on := SegBtnOn{text: "Info" visible: false}
                                        }
                                        View{width: Fill height: Fit flow: Overlay
                                            diag_level_debug := SegBtn{text: "Debug"}
                                            diag_level_debug_on := SegBtnOn{text: "Debug" visible: false}
                                        }
                                    }
                                    // Start/End: idle = quiet, on = filled primary for the
                                    // live session state (select-in-place faces, not two CTAs).
                                    View{width: Fill height: Fit flow: Overlay
                                        diag_support_start := StackSecondaryBtn{text: "Start 30-min support session"}
                                        diag_support_start_on := StackPrimaryBtn{text: "Start 30-min support session" visible: false}
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        diag_support_stop := StackSecondaryBtn{text: "End support session"}
                                        diag_support_stop_on := StackPrimaryBtn{text: "End support session" visible: false}
                                    }
                                    ActionStack{
                                        diag_export_local := StackSecondaryBtn{text: "Export local copy"}
                                        diag_export_local_cancel := StackLightBtn{text: "Cancel" visible: false}
                                        diag_export_local_progress := WrapLabel{visible: false body: "" font_color: #x260B08 font_size: 15.}
                                    }
                                    diag_send_help := InfoHelp{
                                        tip: "Approval is one package, then expires. Temporary — used only to fix or improve the product. Not shared with third parties. Works on Linux, Windows, macOS, and Android."
                                    }
                                    View{width: Fill height: Fit flow: Overlay
                                        diag_approve_send := StackPrimaryBtn{text: "Approve share off this device"}
                                        diag_approve_send_on := StackSecondaryBtn{text: "Share approved" visible: false}
                                    }
                                    ActionStack{
                                        diag_export_send := StackSecondaryBtn{text: "Create share package (needs approval)"}
                                        diag_export_send_cancel := StackLightBtn{text: "Cancel" visible: false}
                                        diag_export_send_progress := WrapLabel{visible: false body: "" font_color: #x260B08 font_size: 15.}
                                    }
                                    diag_clear := NavBtn{text: "Clear diagnostic logs"}
                                }
                                settings_panel_privacy := View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 12
                                    visible: false
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 0
                                        align: Align{y: 0.5}
                                        h_privacy := WrapLabel{
                                            // Long words (a phone, a longer language) wrap beside the ℹ.
                                            wrap_long: true beside: 38.
                                            width: Fit
                                            body: "Privacy"
                                            font_color: #x260B08
                                            font_size: 16.
                                        }
                                        privacy_help := InfoHelp{
                                            tip: "Formatted from the same PRIVACY.md as https://khaynjo.com/privacy — not a separate copy."
                                        }
                                    }
                                    // WrapLabel is Makepad Markdown (pulldown-cmark) — headings,
                                    // lists, links, emphasis render like a preview, not source.
                                    privacy_body := WrapLabel{
                                        width: Fill
                                        body: ""
                                        font_color: #x260B08
                                        font_size: 14.
                                    }
                                }
                            }
                        }

                        day_close_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 120.}
                                day_close_help := InfoHelp{
                                    tip: "Recording a day close saves this summary (and drawer variance if counted) to the audit log. It does not stop selling."
                                }
                                // Titled InfoHelp (not WrapLabel + tip-only): ℹ beside the label.
                                business_day_help := InfoHelp{
                                    tip: "Until Day close keeps Day book going past midnight until you record day close. Calendar midnight cuts at 12:00 am local."
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Right{wrap: true} spacing: 8
                                    View{width: Fit height: Fit flow: Overlay
                                        biz_day_until_close := SegBtn{width: Fit text: "Until Day close"}
                                        biz_day_until_close_on := SegBtnOn{width: Fit text: "Until Day close" visible: false}
                                    }
                                    View{width: Fit height: Fit flow: Overlay
                                        biz_day_midnight := SegBtn{width: Fit text: "Calendar midnight"}
                                        biz_day_midnight_on := SegBtnOn{width: Fit text: "Calendar midnight" visible: false}
                                    }
                                }
                                day_close_label := mod.widgets.ReportText{translate_rows: true}
                                // Morning float, then drawer handovers between billers
                                // (BUSINESS_BOOKS.md § Shift and day-end cash).
                                h_opening_float := WrapLabel{body: "Opening cash (float)" font_color: #x260B08 font_size: 15.}
                                opening_float_input := FieldInput{empty_text: "Cash put in the drawer this morning"}
                                opening_float_save := StackPrimaryBtn{text: "Save opening cash"}
                                h_shift_close := WrapLabel{body: "Shift handover" font_color: #x260B08 font_size: 15.}
                                shift_so_far_label := mod.widgets.ReportText{}
                                shift_counted_input := FieldInput{empty_text: "Cash counted at handover"}
                                shift_close_btn := StackPrimaryBtn{text: "Close shift and print slip"}
                                h_drawer_count := WrapLabel{ width: Fit
                                                    body: "Drawer count (optional)" font_color: #x260B08 font_size: 15.}
                                day_close_counted_input := FieldInput{empty_text: "Counted cash in drawer"}
                                day_close_copy := NavBtn{text: "Copy day close"}
                                day_close_commit := StackPrimaryBtn{text: "Record day close"}
                            }
                        }

                        reports_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 120.}
                                reports_help := InfoHelp{
                                    tip: "Day books, party aging, bank posts, and period P&L — same books for every entity."
                                }
                                // Titled InfoHelp (not WrapLabel + tip-only): ℹ beside the label.
                                report_day_lens_help := InfoHelp{
                                    tip: "View only — does not change when Day close resets Today. By Day close follows the last day close; By midnight cuts at local 12:00 am."
                                }
                                View{
                                    width: Fill height: Fit
                                    flow: Right{wrap: true} spacing: 8
                                    View{width: Fit height: Fit flow: Overlay
                                        report_lens_day_close := SegBtn{width: Fit text: "By Day close"}
                                        report_lens_day_close_on := SegBtnOn{width: Fit text: "By Day close" visible: false}
                                    }
                                    View{width: Fit height: Fit flow: Overlay
                                        report_lens_midnight := SegBtn{width: Fit text: "By midnight"}
                                        report_lens_midnight_on := SegBtnOn{width: Fit text: "By midnight" visible: false}
                                    }
                                }
                                // Which report: one segmented row, not four big buttons.
                                // Fit segments that wrap: four equal Fill segments broke the
                                // longest word in two at phone width ("Outstan-ding", 2026-11-21).
                                reports_books_btns := View{
                                    width: Fill height: Fit
                                    flow: Right{wrap: true} spacing: 6
                                    View{width: Fit height: Fit flow: Overlay
                                        reports_today := SegBtn{width: Fit text: "Today books"}
                                        reports_today_on := SegBtnOn{width: Fit text: "Today books" visible: false}
                                    }
                                    View{width: Fit height: Fit flow: Overlay
                                        reports_month := SegBtn{width: Fit text: "This month"}
                                        reports_month_on := SegBtnOn{width: Fit text: "This month" visible: false}
                                    }
                                    View{width: Fit height: Fit flow: Overlay
                                        reports_aging := SegBtn{width: Fit text: "Outstanding / Dr-Cr"}
                                        reports_aging_on := SegBtnOn{width: Fit text: "Outstanding / Dr-Cr" visible: false}
                                    }
                                    View{width: Fit height: Fit flow: Overlay
                                        reports_balance_sheet := SegBtn{width: Fit text: "Balance sheet"}
                                        reports_balance_sheet_on := SegBtnOn{width: Fit text: "Balance sheet" visible: false}
                                    }
                                }
                                reports_label := mod.widgets.ReportText{translate_rows: true}
                                expense_attach_hint := WrapLabel{
                                    body: "(log an expense first)"
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                }
                                expense_attach_list := mod.widgets.ReportText{}
                                reports_bank_heading := WrapLabel{body: "Bank / cashbook" font_color: #x260B08 font_size: 15.}
                                bank_amount_input := FieldInput{empty_text: "Amount" input_mode: InputMode.Decimal}
                                bank_note_input := FieldInput{empty_text: "Note (deposit, withdrawal, …)"}
                                ActionStack{
                                    bank_till_to_bank := RowSecondaryBtn{text: "Till → bank"}
                                    bank_bank_to_till := RowSecondaryBtn{text: "Bank → till"}
                                    bank_in := RowSecondaryBtn{text: "Bank in"}
                                    bank_out := RowSecondaryBtn{text: "Bank out"}
                                }
                                reports_copy := NavBtn{text: "Copy report"}
                                h_bank_reconciliation := WrapLabel{body: "Bank reconciliation" font_color: #x260B08 font_size: 15.}
                                bank_recon_label := mod.widgets.ReportText{}
                                bank_clear_input := FieldInput{empty_text: "Uncleared # above"}
                                ActionStack{
                                    bank_mark_cleared := RowSecondaryBtn{text: "Mark cleared"}
                                    bank_mark_uncleared := RowSecondaryBtn{text: "Unmark"}
                                }
                                h_spreadsheet_csv := WrapLabel{body: "Spreadsheet (CSV)" font_color: #x260B08 font_size: 15.}
                                ActionStack{
                                    csv_copy_day := RowSecondaryBtn{text: "Copy day book CSV"}
                                    csv_copy_outstanding := RowSecondaryBtn{text: "Copy outstanding CSV"}
                                }
                                ActionStack{
                                    csv_copy_parties := RowSecondaryBtn{text: "Copy parties CSV"}
                                    csv_copy_items := RowSecondaryBtn{text: "Copy items CSV"}
                                }
                                ActionStack{
                                    csv_copy_ledger := RowSecondaryBtn{text: "Copy party ledger CSV"}
                                    csv_import_parties := RowSecondaryBtn{text: "Import parties CSV…"}
                                }
                                ActionStack{
                                    csv_import_items := NavBtn{text: "Import items CSV…"}
                                    csv_import_cancel := StackLightBtn{text: "Cancel" visible: false}
                                    csv_import_progress := WrapLabel{visible: false body: "" font_color: #x260B08 font_size: 15.}
                                }
                            }
                        }

                        // What the kitchen has: change stock in one card, then
                        // every stock item as a row (tap one to pick it), then the
                        // latest changes. Purchases are recorded on Buy.
                        inventory_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 14
                                padding: Inset{left: 22. right: 22. top: 16. bottom: 120.}
                                inventory_help := InfoHelp{
                                    tip: "Type the item name (part of it is enough), a quantity, then adjust. + Stock starts counting an item that is not counted yet."
                                }
                                FormCard{
                                    mod.widgets.ComboField{field: "inv_item"
                                        inv_item_input := ComboInput{empty_text: "Item name"}
                                    }
                                    inv_item_suggest := mod.widgets.SuggestList{field: "inv_item"}
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        View{
                                            width: 132 height: Fit
                                            inv_qty_input := FieldInput{empty_text: "Quantity"}
                                        }
                                        inv_note_input := FieldInput{empty_text: "Reason / note (wastage, count, …)"}
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        inv_adjust_plus := StackPrimaryBtn{text: "+ Stock"}
                                        inv_adjust_minus := StackLightBtn{text: "− Stock"}
                                    }
                                    // When this item counts as low (Day book and Buy say so).
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        align: Align{y: 0.5}
                                        View{
                                            width: 132 height: Fit
                                            inv_reorder_input := FieldInput{empty_text: "Buy more at"}
                                        }
                                        inv_reorder_save := StackLightBtn{text: "Set reorder level"}
                                    }
                                }
                                stock_list := mod.widgets.StockList{}
                                stock_empty := WrapLabel{
                                    width: Fit
                                    visible: false
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 14.
                                }
                                inventory_label := mod.widgets.ReportText{}
                            }
                        }

                        branches_screen := ScrollYView{
                            width: Fill height: Fill
                            visible: false
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                padding: Inset{left: 16. right: 16. top: 8. bottom: 120.}
                                branches_help := InfoHelp{
                                    tip: "Export writes a day snapshot into the backups folder and copies it to the clipboard. To import another outlet’s day, save its file as import_branch_snapshot.json in that folder, then tap Import."
                                }
                                // Business name is edited under Settings → Your brand
                                // (single-outlet shops never see this Branches tab).
                                branches_label := mod.widgets.ReportText{}
                                // A branch is its own restaurant (vision §5): open
                                // another in Server Mode, never switch inside these
                                // books. These controls stay hidden; export/import
                                // below compares separate restaurants.
                                View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 10
                                    visible: false
                                    branch_name_input := FieldInput{empty_text: "New branch name"}
                                    branch_code_input := FieldInput{empty_text: "Short code (MG02)"}
                                    branch_add := StackPrimaryBtn{text: "Add branch"}
                                    mod.widgets.ComboField{field: "branch_switch"
                                        branch_switch_input := ComboInput{empty_text: "Branch name to sell from"}
                                    }
                                    branch_switch_suggest := mod.widgets.SuggestList{field: "branch_switch"}
                                    branch_switch := NavBtn{text: "Switch this device"}
                                }
                                h_branch_export_title := WrapLabel{
                                    body: "Outlet day transfer"
                                    font_color: #x260B08
                                    font_size: 15.
                                }
                                ActionStack{
                                    branch_export := RowSecondaryBtn{text: "Export day"}
                                    branch_import := RowSecondaryBtn{text: "Import day"}
                                    branch_consolidated := RowSecondaryBtn{text: "Roll-up"}
                                }
                            }
                        }

                    }

                    // Standard snackbar: Overlay faces by kind (info/ok/warn/error).
                    // Only Error is red. Info = neutral slate, Warn = amber with dark
                    // ink, Success = green (owner 2026-11-13: an info/next-step note in
                    // brand maroon read as "you did something wrong").
                    // Snack is a tap/dismiss surface — keep selectable:false (DESIGN exception).
                    app_snackbar := View{
                        visible: false
                        width: Fill height: Fit
                        flow: Overlay
                        snack_face_info := RoundedView{
                            visible: false
                            width: Fill height: Fit
                            padding: Inset{left: 12. right: 8. top: 10. bottom: 10.}
                            margin: Inset{left: 8. right: 8. bottom: 4.}
                            flow: Right spacing: 8
                            align: Align{y: 0.5}
                            draw_bg.color: #x33414F
                            draw_bg.border_radius: 12.
                            snack_label_info := WrapLabel{width: Fill body: "" font_color: #xffffff font_size: 13. selectable: false}
                            snack_dismiss_info := CloseIconBtn{
                                draw_bg +: { mark_color: #xffffff color: #x4A5866 color_hover: #x4A5866 color_down: #x24303B color_focus: #x4A5866 color_2: #x4A5866 color_2_hover: #x4A5866 color_2_down: #x24303B color_2_focus: #x4A5866 border_radius: 10. border_size: 0. }
                            }
                        }
                        snack_face_ok := RoundedView{
                            visible: false
                            width: Fill height: Fit
                            padding: Inset{left: 12. right: 8. top: 10. bottom: 10.}
                            margin: Inset{left: 8. right: 8. bottom: 4.}
                            flow: Right spacing: 8
                            align: Align{y: 0.5}
                            draw_bg.color: #x2F5D3A
                            draw_bg.border_radius: 12.
                            snack_label_ok := WrapLabel{width: Fill body: "" font_color: #ffffff font_size: 13. selectable: false}
                            snack_dismiss_ok := CloseIconBtn{
                                draw_bg +: { mark_color: #xffffff color: #x1E3D28 color_hover: #x1E3D28 color_down: #x152A1C color_focus: #x1E3D28 color_2: #x1E3D28 color_2_hover: #x1E3D28 color_2_down: #x152A1C color_2_focus: #x1E3D28 border_radius: 10. border_size: 0. }
                            }
                        }
                        snack_face_warn := RoundedView{
                            visible: false
                            width: Fill height: Fit
                            padding: Inset{left: 12. right: 8. top: 10. bottom: 10.}
                            margin: Inset{left: 8. right: 8. bottom: 4.}
                            flow: Right spacing: 8
                            align: Align{y: 0.5}
                            draw_bg.color: #xF7B043
                            draw_bg.border_radius: 12.
                            snack_label_warn := WrapLabel{width: Fill body: "" font_color: #x2B1A00 font_size: 13. selectable: false}
                            // "No printer" warning on a device with none saved:
                            // find them right here (Printers sheet).
                            snack_find_printers := Button{
                                visible: false
                                text: "Find printers"
                                width: Fit height: 36
                                padding: Inset{left: 14. right: 14.}
                                draw_bg +: {
                                    color: #x2B1A00
                                    color_hover: #x4A2E00
                                    color_down: #x1C1100
                                    color_focus: #x2B1A00
                                    color_2: #x2B1A00
                                    color_2_hover: #x4A2E00
                                    color_2_down: #x1C1100
                                    color_2_focus: #x2B1A00
                                    border_radius: 10.
                                    border_size: 0.
                                }
                                draw_text +: {
                                    color: #xFFF3DF
                                    color_hover: #xffffff
                                    color_down: #xffffff
                                    color_focus: #xFFF3DF
                                    text_style +: {font_size: 13.}
                                }
                            }
                            snack_dismiss_warn := CloseIconBtn{
                                draw_bg +: { mark_color: #x2B1A00 color: #xE09A2C color_hover: #xE09A2C color_down: #xC7831D color_focus: #xE09A2C color_2: #xE09A2C color_2_hover: #xE09A2C color_2_down: #xC7831D color_2_focus: #xE09A2C border_radius: 10. border_size: 0. }
                            }
                        }
                        snack_face_err := RoundedView{
                            visible: false
                            width: Fill height: Fit
                            padding: Inset{left: 12. right: 8. top: 10. bottom: 10.}
                            margin: Inset{left: 8. right: 8. bottom: 4.}
                            flow: Right spacing: 8
                            align: Align{y: 0.5}
                            draw_bg.color: #x9A0E10
                            draw_bg.border_radius: 12.
                            snack_label_err := WrapLabel{width: Fill body: "" font_color: #ffffff font_size: 13. selectable: false}
                            snack_dismiss_err := CloseIconBtn{
                                draw_bg +: { mark_color: #xffffff color: #xB43A12 color_hover: #xB43A12 color_down: #x69090C color_focus: #xB43A12 color_2: #xB43A12 color_2_hover: #xB43A12 color_2_down: #x69090C color_2_focus: #xB43A12 border_radius: 10. border_size: 0. }
                            }
                        }
                    }

                    // A new Khaynjo (app_update.rs): shown to people who may
                    // change Settings, above the tabs, until Update or Later.
                    // Info slate like the info snack: news, not a fault.
                    update_bar := RoundedView{
                        visible: false
                        width: Fill height: Fit
                        padding: Inset{left: 12. right: 8. top: 10. bottom: 10.}
                        margin: Inset{left: 8. right: 8. bottom: 4.}
                        flow: Right spacing: 8
                        align: Align{y: 0.5}
                        draw_bg.color: #x33414F
                        draw_bg.border_radius: 12.
                        update_bar_label := WrapLabel{
                            width: Fill
                            body: ""
                            font_color: #ffffff
                            font_size: 13.
                            selectable: false
                        }
                        update_bar_btn := Button{
                            text: "Update"
                            width: Fit height: 36
                            padding: Inset{left: 14. right: 14.}
                            draw_bg +: {
                                color: #xF7B043
                                color_hover: #xffffff
                                color_down: #xEFD2BC
                                color_focus: #xF7B043
                                color_2: #xF7B043
                                color_2_hover: #xffffff
                                color_2_down: #xEFD2BC
                                color_2_focus: #xF7B043
                                border_radius: 10.
                                border_size: 0.
                            }
                            draw_text +: {
                                color: #x69090C
                                color_hover: #x69090C
                                color_down: #x69090C
                                color_focus: #x69090C
                                text_style +: {font_size: 13.}
                            }
                        }
                        update_bar_later := CloseIconBtn{
                            draw_bg +: { mark_color: #xffffff color: #x4A5866 color_hover: #x4A5866 color_down: #x24303B color_focus: #x4A5866 color_2: #x4A5866 color_2_hover: #x4A5866 color_2_down: #x24303B color_2_focus: #x4A5866 border_radius: 10. border_size: 0. }
                        }
                    }

                    // Post-charge undo snackbar (above tabs; auto-hides after 10s).
                    // "Sale recorded" is a success — green like the ok snack, not red.
                    undo_snackbar := RoundedView{
                        visible: false
                        width: Fill height: Fit
                        padding: Inset{left: 12. right: 8. top: 10. bottom: 10.}
                        margin: Inset{left: 8. right: 8. bottom: 4.}
                        flow: Right spacing: 8
                        align: Align{y: 0.5}
                        draw_bg.color: #x2F5D3A
                        draw_bg.border_radius: 12.
                        undo_snack_label := WrapLabel{
                            width: Fill
                            body: "Sale recorded"
                            font_color: #ffffff
                            font_size: 13.
                            selectable: false
                        }
                        undo_snack_btn := Button{
                            text: "Undo"
                            width: Fit height: 36
                            padding: Inset{left: 14. right: 14.}
                            draw_bg +: {
                                color: #xF7B043
                                color_hover: #xffffff
                                color_down: #xEFD2BC
                                color_focus: #xF7B043
                                color_2: #xF7B043
                                color_2_hover: #xffffff
                                color_2_down: #xEFD2BC
                                color_2_focus: #xF7B043
                                border_radius: 10.
                                border_size: 0.
                            }
                            draw_text +: {
                                color: #x69090C
                                color_hover: #x69090C
                                color_down: #x69090C
                                color_focus: #x69090C
                                text_style +: {font_size: 13.}
                            }
                        }
                        undo_snack_dismiss := CloseIconBtn{
                            draw_bg +: {
                                mark_color: #xffffff
                                color: #x1E3D28
                                color_hover: #x1E3D28
                                color_down: #x152A1C
                                color_focus: #x1E3D28
                                color_2: #x1E3D28
                                color_2_hover: #x1E3D28
                                color_2_down: #x152A1C
                                color_2_focus: #x1E3D28
                                border_radius: 10.
                                border_size: 0.
                            }
                        }
                    }

                    // Phone chrome: all peers in one scroll row (Books · Order · Buy …).
                    // Selected peer = *Active face visible (paint_nav_tabs), not focus.
                    bottom_nav := SolidView{
                        width: Fill height: Fit
                        // Bottom pad 0 so the ScrollX scrollbar sits on the
                        // chrome edge (lift_footer adds safe-area only).
                        // Top pad keeps air above the chips.
                        padding: Inset{left: 4. right: 4. top: 6. bottom: 0.}
                        draw_bg.color: #x69090C
                        bottom_nav_tabs := View{
                            width: Fill height: Fit
                            flow: Overlay
                            bottom_nav_scroll := ScrollXView{
                                width: Fill height: Fit
                                // Dark bar on maroon — stock handle reads as a
                                // cream strip at the footer floor.
                                scroll_bars: mod.widgets.ScrollBars {
                                    show_scroll_x: true show_scroll_y: false
                                    scroll_bar_x: mod.widgets.ScrollBar{
                                        drag_scrolling: true
                                        mouse_capture_overload: true
                                        axis_lock: true
                                        bounce_at_start: false
                                        bounce_at_end: false
                                        bar_size: 4.
                                        draw_bg +: {
                                            size: 3.
                                            border_radius: 2.
                                            color: #x3D0507
                                            color_hover: #x9A0E10
                                            color_drag: #xfe8357
                                        }
                                    }
                                }
                                // Whitespace lanes around the chips (top,
                                // bottom, ends, gaps): a press there belongs
                                // to the scroll view, a press on a chip is a
                                // tap or a drag — see pointer_nav_drag.
                                // End pad ≥ ChevronBtn (46) so first/last tabs
                                // can scroll clear of overlay ‹ › (2026-11).
                                // Strip bottom ≥ bar_size: ScrollX paints the
                                // bar over this pad (chips stay clear). Parent
                                // bottom_nav.padding.bottom stays 0 — nothing
                                // under the bar.
                                View{
                                    width: Fit height: Fit
                                    // End pad ≥ chevron clear so Kitchen / last
                                    // peers can sit fully on screen (not under ›).
                                    padding: Inset{left: 52. right: 52. top: 6. bottom: 8.}
                                    flow: Right spacing: 16
                                    nav_books_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_books := NavChip{text: "Books"}
                                        nav_books_on := NavChipActive{text: "Books" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_books_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_sell_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_sell := NavChip{text: "Order"}
                                        nav_sell_on := NavChipActive{text: "Order" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_sell_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_buy_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_buy := NavChip{text: "Buy"}
                                        nav_buy_on := NavChipActive{text: "Buy" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_buy_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_menu_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_menu := NavChip{text: "Menu"}
                                        nav_menu_on := NavChipActive{text: "Menu" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_menu_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_floor_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_floor := NavChip{text: "Floor"}
                                        nav_floor_on := NavChipActive{text: "Floor" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_floor_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_kitchen_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_kitchen := NavChip{text: "Kitchen"}
                                        nav_kitchen_on := NavChipActive{text: "Kitchen" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_kitchen_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_sales_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_sales := NavChip{text: "Sales"}
                                        nav_sales_on := NavChipActive{text: "Sales" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_sales_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_day_close_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_day_close := NavChip{text: "Close"}
                                        nav_day_close_on := NavChipActive{text: "Close" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_day_close_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_reports_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_reports := NavChip{text: "Reports"}
                                        nav_reports_on := NavChipActive{text: "Reports" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_reports_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_inventory_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_inventory := NavChip{text: "Stock"}
                                        nav_inventory_on := NavChipActive{text: "Stock" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_inventory_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_branches_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_branches := NavChip{text: "Branches"}
                                        nav_branches_on := NavChipActive{text: "Branches" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_branches_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_credit_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_credit := NavChip{text: "Parties"}
                                        nav_credit_on := NavChipActive{text: "Parties" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_credit_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    // Team is Settings → Team (not a chrome peer).
                                    nav_team_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_team := NavChip{text: "Team"}
                                        nav_team_on := NavChipActive{text: "Team" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_team_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_settings_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_settings := NavChip{text: "Settings"}
                                        nav_settings_on := NavChipActive{text: "Settings" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_settings_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_lock_slot := View{
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_lock := NavChip{text: "Lock"}
                                        nav_lock_on := NavChipActive{text: "Lock" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_lock_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    // More slots: Settings sections are nav items too (2026-11-15).
                                    nav_x14_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x14 := NavChip{text: ""}
                                        nav_x14_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x14_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x15_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x15 := NavChip{text: ""}
                                        nav_x15_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x15_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x16_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x16 := NavChip{text: ""}
                                        nav_x16_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x16_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x17_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x17 := NavChip{text: ""}
                                        nav_x17_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x17_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x18_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x18 := NavChip{text: ""}
                                        nav_x18_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x18_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x19_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x19 := NavChip{text: ""}
                                        nav_x19_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x19_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x20_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x20 := NavChip{text: ""}
                                        nav_x20_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x20_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x21_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x21 := NavChip{text: ""}
                                        nav_x21_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x21_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x22_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x22 := NavChip{text: ""}
                                        nav_x22_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x22_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x23_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x23 := NavChip{text: ""}
                                        nav_x23_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x23_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x24_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x24 := NavChip{text: ""}
                                        nav_x24_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x24_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x25_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x25 := NavChip{text: ""}
                                        nav_x25_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x25_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x26_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x26 := NavChip{text: ""}
                                        nav_x26_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x26_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x27_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x27 := NavChip{text: ""}
                                        nav_x27_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x27_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x28_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x28 := NavChip{text: ""}
                                        nav_x28_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x28_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x29_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x29 := NavChip{text: ""}
                                        nav_x29_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x29_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x30_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x30 := NavChip{text: ""}
                                        nav_x30_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x30_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x31_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x31 := NavChip{text: ""}
                                        nav_x31_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x31_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                    nav_x32_slot := View{
                                        visible: false
                                        width: Fit{min: FitBound.Abs(72.)} height: Fit
                                        flow: Overlay
                                        nav_x32 := NavChip{text: ""}
                                        nav_x32_on := NavChipActive{text: "" visible: false}
                                        View{
                                            width: Fit height: Fill
                                            align: Align{x: 0.0 y: 0.5}
                                            padding: Inset{left: 10. right: 0. top: 0. bottom: 0.}
                                            nav_x32_icon := Image{
                                                width: 22 height: 22
                                                fit: ImageFit.Stretch
                                            }
                                        }
                                    }
                                }
                            }
                            // Fill the strip (tabs + padding) so ‹ › sit on the
                            // same vertical centre as the chips — height:56
                            // pinned them to the top of the taller Overlay.
                            View{
                                width: Fill height: Fill
                                align: Align{x: 0.0 y: 0.5}
                                chev_l := ChevronBtn{draw_bg.point: -1.0 height: 46 visible: false}
                            }
                            View{
                                width: Fill height: Fill
                                align: Align{x: 1.0 y: 0.5}
                                chev_r := ChevronBtn{height: 46 visible: false}
                            }
                        }
                    }
                    } // main_column
                    } // app_shell
                    } // app_hscroll

                    // Floating chip that follows the pointer while a nav item
                    // is dragged to another slot (see pointer_nav_drag). It
                    // lives in a Modal because a Modal paints on the overlay
                    // draw list — above every scroll view. A plain sibling
                    // was covered by the page scroll view's own pass (the
                    // ghost showed over the rail but not over the page, and
                    // not in bottom-bar mode at all). The modal's dim
                    // backdrop is overridden transparent and its content
                    // fills the window, so the ghost's abs_pos is in window
                    // coordinates and nothing else is visible.
                    // Loading screen: a screen switch that took ≥ 1 s last time
                    // shows this for one frame first (go_with → NextFrame), so a
                    // tap is answered at once instead of by a frozen window.
                    nav_loading := SolidView{
                        visible: false
                        width: Fill height: Fill
                        align: Align{x: 0.5 y: 0.5}
                        draw_bg.color: #xFFF8F3
                        nav_loading_label := WrapLabel{
                            width: Fit
                            body: "Loading…"
                            font_color: #x6B4A44
                            font_size: 16.
                            // Status, not copy.
                            selectable: false
                        }
                    }
                    // Right-click / touch-selection menu: Copy, Select all.
                    sel_menu := mod.widgets.SelectionMenu{
                        content +: {
                            sel_menu_copy := StackLightBtn{text: "Copy" grab_key_focus: false}
                            sel_menu_all := StackLightBtn{text: "Select all" grab_key_focus: false}
                        }
                    }
                    // Floor Columns pick list: floats under floor_cols_box
                    // (PopupAnchor "floor_cols") so the open menu never
                    // stretches floor_cols_row or shoves the tables, and
                    // follows the field while the Floor scrolls (popup.rs).
                    floor_cols_popup := mod.widgets.AnchoredPopup{
                        key: "floor_cols"
                        min_width: 176.
                        content +: {
                            // Fill the opaque card; list height is capped in
                            // SuggestList via popup_draw_limit (popup.rs).
                            floor_cols_suggest := mod.widgets.SuggestList{
                                field: "floor_cols"
                                width: Fill
                                height: Fill
                            }
                        }
                    }
                    // Lock → pick who is unlocking (replaces Prev/Next). Fit
                    // panel so outside press dismisses (DEV bug 7e).
                    lock_staff_modal := Modal{
                        can_dismiss: true
                        content +: {
                            width: Fill height: Fill
                            align: Align{x: 0.5 y: 0.5}
                            padding: Inset{left: 24. right: 24. top: 24. bottom: 24.}
                            lock_staff_sheet := RoundedView{
                                width: Fixed(320.) height: Fit
                                padding: Inset{left: 16. right: 16. top: 16. bottom: 16.}
                                flow: Down spacing: 8
                                draw_bg.color: #xFFF8F3
                                draw_bg.border_radius: 14.
                                draw_bg.border_size: 1.
                                draw_bg.border_color: #xE3D3C8
                                lock_staff_sheet_title := WrapLabel{
                                    body: "Who is unlocking?"
                                    font_color: #x260B08
                                    font_size: 15.
                                }
                                ActionStack{
                                    lock_s0 := NavBtn{text: "" visible: false}
                                    lock_s1 := NavBtn{text: "" visible: false}
                                    lock_s2 := NavBtn{text: "" visible: false}
                                    lock_s3 := NavBtn{text: "" visible: false}
                                    lock_s4 := NavBtn{text: "" visible: false}
                                    lock_s5 := NavBtn{text: "" visible: false}
                                    lock_s6 := NavBtn{text: "" visible: false}
                                    lock_s7 := NavBtn{text: "" visible: false}
                                    lock_s8 := NavBtn{text: "" visible: false}
                                    lock_s9 := NavBtn{text: "" visible: false}
                                    lock_s10 := NavBtn{text: "" visible: false}
                                    lock_s11 := NavBtn{text: "" visible: false}
                                }
                                lock_staff_sheet_done := StackSecondaryBtn{text: "Done"}
                            }
                        }
                    }
                    nav_drag_modal := Modal{
                        can_dismiss: false
                        bg_view +: {
                            draw_bg +: {color: #x00000000}
                        }
                        content +: {
                            width: Fill height: Fill
                            flow: Overlay
                            nav_drag_ghost := RoundedView{
                                visible: false
                                width: Fit height: Fit
                                flow: Right
                                spacing: 8
                                align: Align{x: 0.0 y: 0.5}
                                padding: Inset{left: 12. right: 16. top: 10. bottom: 10.}
                                draw_bg.color: #x9A0E10E6
                                draw_bg.border_radius: 12.
                                draw_bg.border_color: #xF2B183
                                draw_bg.border_size: 1.
                                nav_drag_ghost_icon := Image{
                                    width: 22 height: 22
                                    fit: ImageFit.Stretch
                                }
                                nav_drag_ghost_label := Label{
                                    width: Fit height: Fit
                                    text: ""
                                    draw_text.color: #xffffff
                                    draw_text.text_style.font_size: 13.
                                }
                            }
                        }
                    }

                    // Printers, wherever a printer is needed and none is saved
                    // (owner 2026-11-14): the Printers panel's own Find, Cancel and
                    // saved list in a sheet — never "go to Settings → Printers".
                    // Opened by a printer checklist's Find printers row or a
                    // "no printer" warning's Find printers button.
                    printers_modal := Modal{
                        content +: {
                            width: Fill height: Fill
                            align: Align{x: 0.5 y: 0.5}
                            padding: Inset{left: 16. right: 16. top: 20. bottom: 20.}
                            printers_sheet := RoundedView{
                                selection_root: true
                                width: Fill{max: 480.} height: Fit
                                flow: Down spacing: 12
                                padding: Inset{left: 20. right: 20. top: 18. bottom: 18.}
                                draw_bg.color: #xF9F4F0
                                draw_bg.border_radius: 18.
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{x: 0.0 y: 0.5}
                                    pm_title := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                        width: Fit
                                        body: "Printers" font_color: #x260B08 font_size: 16.}
                                    pm_title_help := InfoHelp{
                                        tip: "Find lists the printers this device can use and saves them for this shop."
                                    }
                                }
                                ActionStack{
                                    pm_find_btn := StackSecondaryBtn{text: "Find printers" flow: Down}
                                }
                                // Fit + no wrap — safe to show/hide while Find runs.
                                pm_find_cancel := QuietFitBtn{text: "Cancel" visible: false}
                                pm_found_label := WrapLabel{
                                    width: Fill
                                    body: ""
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                pm_pool_label := mod.widgets.ReportText{visible: false}
                                pm_close := StackPrimaryBtn{text: "Done"}
                            }
                        }
                    }
                    // The order desk's menu: search, category tabs and the dishes as
                    // tiles (several per row), over the order. Add dishes opens it; it
                    // stays open while dishes are tapped in, Done / Escape / Back close it.
                    upi_qr_modal := Modal{
                        content +: {
                            width: Fill height: Fill
                            align: Align{x: 0.5 y: 0.5}
                            padding: Inset{left: 16. right: 16. top: 20. bottom: 20.}
                            // The visible sheet: a press outside it closes the
                            // modal (content fills the window, so Makepad's own
                            // outside test never fires — see `sheet_press`).
                            upi_qr_sheet := RoundedView{
                                // Ctrl/Cmd+A here selects the sheet, not the page under it.
                                selection_root: true
                                width: Fill{max: 420.} height: Fit
                                flow: Down spacing: 12
                                padding: Inset{left: 20. right: 20. top: 18. bottom: 18.}
                                draw_bg.color: #xF9F4F0
                                draw_bg.border_radius: 18.
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 0
                                    align: Align{x: 0.0 y: 0.5}
                                    upi_qr_title := WrapLabel{
                                        // Long words (a phone, a longer language) wrap beside the ℹ.
                                        wrap_long: true beside: 38.
                                                    width: Fit
                                                    body: "UPI" font_color: #x260B08 font_size: 16.}
                                    upi_qr_title_help := InfoHelp{
                                        tip: "Guest scans and pays. Tap Take payment after they pay."
                                    }
                                }
                                upi_qr_amount := WrapLabel{body: " " font_color: #x69090C font_size: 18.}
                                upi_qr_image := Image{
                                    width: 240 height: 240
                                    fit: ImageFit.Smallest
                                }
                                upi_qr_help := WrapLabel{
                                    width: Fill
                                    body: "Guest scans and pays. Tap Take payment after they pay."
                                    font_color: #x6B4A3F
                                    font_size: 12.
                                    visible: false
                                }
                                upi_qr_close := StackPrimaryBtn{text: "Close"}
                            }
                        }
                    }

                    menu_modal := Modal{
                        content +: {
                            width: Fill height: Fill
                            align: Align{x: 0.5 y: 0.5}
                            padding: Inset{left: 16. right: 16. top: 20. bottom: 20.}
                                menu_panel := RoundedView{
                                // Ctrl/Cmd+A here selects the sheet, not the page under it.
                                selection_root: true
                                width: Fill{max: 980.} height: Fill
                                flow: Down spacing: 10
                                // Header (Done) is tested before the search and the
                                // dish grid. The default last-first order let those
                                // take the press, so Done never closed the window.
                                event_order: Down
                                padding: Inset{left: 16. right: 16. top: 14. bottom: 16.}
                                draw_bg.color: #xF9F4F0
                                draw_bg.border_radius: 18.
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 10
                                    align: Align{y: 0.5}
                                    View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 2
                                        menu_modal_title := WrapLabel{
                                            width: Fill
                                            body: "Add dishes"
                                            font_color: #x260B08
                                            font_size: 18.
                                        }
                                        // How the order stands, so nobody leaves the window to check.
                                        menu_modal_summary := WrapLabel{
                                            width: Fill
                                            body: " "
                                            font_color: #x6B4A3F
                                            font_size: 13.
                                        }
                                    }
                                    // Not RowSecondaryBtn: that face wraps, and its hit box was not
                                    // the pill on screen, so Done never received the press.
                                    menu_pick_done := Button{
                                        text: "Done"
                                        width: 140
                                        height: 44
                                        grab_key_focus: false
                                        align: Align{x: 0.5 y: 0.5}
                                        padding: Inset{left: 14. right: 14. top: 10. bottom: 10.}
                                        draw_bg +: {
                                            color: #xffffff
                                            color_hover: #xFBEDE4
                                            color_down: #xEFD2BC
                                            color_focus: #xffffff
                                            border_color: #xD8BBA6
                                            border_radius: 8.
                                            border_size: 1.
                                        }
                                        draw_text +: {
                                            color: #x69090C
                                            color_hover: #x69090C
                                            color_down: #x69090C
                                            color_focus: #x69090C
                                            ink_centered: true
                                            text_style +: {font_size: 14.}
                                        }
                                    }
                                }
                                // Name, alias or short code (aliases double as short codes,
                                // e.g. "101"); typing looks through every category.
                                menu_search_input := FieldInput{
                                    empty_text: "Search item or short code"
                                    draw_text +: {text_style +: {font_size: 15.}}
                                }
                                // Categories as one scrollable strip: All, Frequent,
                                // Added Item(s), then the shop's own, in its order.
                                cat_strip := View{
                                    width: Fill height: Fit
                                    flow: Overlay
                                    tabs := ChipStrip{
                                        ChipStripRow{
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_all := ChipBtn{text: "All items"}
                                                cat_all_on := ChipBtnActive{text: "All items" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_frequent := ChipBtn{text: "Frequent"}
                                                cat_frequent_on := ChipBtnActive{text: "Frequent" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_added := ChipBtn{text: "Added Item(s)"}
                                                cat_added_on := ChipBtnActive{text: "Added Item(s)" visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_0 := ChipBtn{text: " "}
                                                cat_0_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_1 := ChipBtn{text: " "}
                                                cat_1_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_2 := ChipBtn{text: " "}
                                                cat_2_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_3 := ChipBtn{text: " "}
                                                cat_3_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_4 := ChipBtn{text: " "}
                                                cat_4_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_5 := ChipBtn{text: " "}
                                                cat_5_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_6 := ChipBtn{text: " "}
                                                cat_6_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_7 := ChipBtn{text: " "}
                                                cat_7_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_8 := ChipBtn{text: " "}
                                                cat_8_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_9 := ChipBtn{text: " "}
                                                cat_9_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_10 := ChipBtn{text: " "}
                                                cat_10_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_11 := ChipBtn{text: " "}
                                                cat_11_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_12 := ChipBtn{text: " "}
                                                cat_12_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_13 := ChipBtn{text: " "}
                                                cat_13_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_14 := ChipBtn{text: " "}
                                                cat_14_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_15 := ChipBtn{text: " "}
                                                cat_15_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_16 := ChipBtn{text: " "}
                                                cat_16_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_17 := ChipBtn{text: " "}
                                                cat_17_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_18 := ChipBtn{text: " "}
                                                cat_18_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_19 := ChipBtn{text: " "}
                                                cat_19_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_20 := ChipBtn{text: " "}
                                                cat_20_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_21 := ChipBtn{text: " "}
                                                cat_21_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_22 := ChipBtn{text: " "}
                                                cat_22_on := ChipBtnActive{text: " " visible: false}
                                            }
                                            View{width: Fit height: Fit flow: Overlay
                                                cat_23 := ChipBtn{text: " "}
                                                cat_23_on := ChipBtnActive{text: " " visible: false}
                                            }
                                        }
                                    }
                                    View{
                                        width: Fill height: 52
                                        align: Align{x: 0.0 y: 0.5}
                                        chev_l := ChevronBtn{draw_bg.point: -1.0 visible: false}
                                    }
                                    View{
                                        width: Fill height: 52
                                        align: Align{x: 1.0 y: 0.5}
                                        chev_r := ChevronBtn{visible: false}
                                    }
                                }
                                // Shown only on the Frequent tab — period + how many.
                                // Apply sits under the fields (ActionStack): Stack*
                                // beside Fit inputs collapses to a vertical letter stack.
                                frequent_config := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Down spacing: 6
                                    frequent_config_help := WrapLabel{
                                        width: Fill
                                        body: ""
                                        font_color: #x6B4A3F
                                        font_size: 12.
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        align: Align{y: 0.5}
                                        frequent_days_input := FieldInput{
                                            width: Fill
                                            empty_text: "Days (1)"
                                        }
                                        frequent_limit_input := FieldInput{
                                            width: Fill
                                            empty_text: "Items (24)"
                                        }
                                    }
                                    ActionStack{
                                        frequent_config_save := StackLightBtn{text: "Apply"}
                                    }
                                }
                                menu_no_match := WrapLabel{
                                    visible: false
                                    width: Fill
                                    body: " "
                                    font_color: #x6B4A3F
                                    font_size: 14.
                                }
                                product_list := mod.widgets.MenuPickPager{height: Fill}
                            }
                        }
                    }

                    // Host for every InfoHelp ℹ tip (hover / tap).
                    app_callout := CalloutTooltip{}
                }
            }
        }
    }
}
