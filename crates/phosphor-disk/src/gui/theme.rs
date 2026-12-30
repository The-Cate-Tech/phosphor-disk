// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Looks. "Phosphor Modern" (the default) uses Phosphor Mic's tokens, copied token for
//! token. Light, Dark and "follow the desktop" use libadwaita's own colors.

use gtk::gdk;

pub const LOOKS: [(&str, &str); 4] = [("modern", "Phosphor Modern"), ("dark", "Dark"), ("light", "Light"), ("system", "Follow the desktop")];

#[allow(dead_code)]
/// Phosphor MODERN tokens (phosphor/ui/theme.py, `_MODERN`).
pub mod modern {
    pub const DEFAULT_BG: &str = "#111318"; // window
    pub const DEFAULT_FG: &str = "#e3e6ec";
    pub const PANEL_BG: &str = "#0d0f13"; // header bar
    pub const PANEL_FACE: &str = "#171a21"; // cards / rows
    pub const PANEL_EDGE: &str = "#262b35";
    pub const LABEL: &str = "#c4c9d4";
    pub const DIM: &str = "#737b8a";
    pub const SELECT_BG: &str = "#24314a";
    pub const BTN: &str = "#1b1f27";
    pub const INPUT_BG: &str = "#14171d";
    pub const STATUS_BG: &str = "#0b0d10";
    pub const GREEN: &str = "#4ade80";
    pub const AMBER: &str = "#f2b25c";
    pub const RED: &str = "#f26b6b";
    pub const FONT: &str = r#""Inter", "Noto Sans", "Cantarell", "DejaVu Sans", sans-serif"#;
}

fn base_css(look: &str) -> String {
    let (green, amber, red, line, code) = match look {
        "modern" => (modern::GREEN, modern::AMBER, modern::RED, "rgba(255,255,255,0.20)", modern::STATUS_BG),
        _ => ("@success_color", "@warning_color", "@error_color", "alpha(currentColor,0.18)", "alpha(currentColor,0.06)"),
    };
    format!(
        r#"
.by-line {{ font-size: 0.72em; opacity: 0.6; }}
.by-line button, button.by-line {{ font-size: 0.78em; min-height: 0; padding: 1px 6px; font-weight: normal; }}
.sheet {{ border: 1px solid {line}; border-radius: 14px; background-color: @card_bg_color; padding: 16px 18px; }}
.section {{ font-weight: 700; font-size: 0.82em; letter-spacing: 1px; opacity: 0.65; }}
.code {{ font-family: "JetBrains Mono", "Source Code Pro", "Noto Sans Mono", "DejaVu Sans Mono", monospace; font-size: 0.92em; }}
.block {{ background-color: {code}; border: 1px solid alpha(currentColor,0.12); border-radius: 9px; padding: 10px 12px; }}
.command {{ color: {green}; }}
.dot {{ min-width: 10px; min-height: 10px; border-radius: 99px; }}
.dot.serious {{ background-color: {red}; }}
.dot.problem {{ background-color: {amber}; }}
.dot.note {{ background-color: alpha(currentColor,0.45); }}
.dot.fine {{ background-color: {green}; }}
.dot.unknown {{ background-color: transparent; border: 2px solid {amber}; min-width: 7px; min-height: 7px; }}
.dot.absent {{ background-color: transparent; border: 2px solid alpha(currentColor,0.3); min-width: 7px; min-height: 7px; }}
.level {{ font-weight: 700; font-size: 0.8em; letter-spacing: 1px; }}
.level.serious {{ color: {red}; }}
.level.problem {{ color: {amber}; }}
.level.note {{ opacity: 0.7; }}
.level.fine {{ color: {green}; }}
.good {{ color: {green}; font-weight: 700; }}
.row-title {{ font-weight: 700; font-size: 1.05em; }}
.big {{ font-weight: 700; font-size: 1.12em; }}
.card-button {{ padding: 16px 18px; border: 1px solid {line}; border-radius: 14px; background-color: @card_bg_color; font-weight: normal; }}
.card-button:hover {{ border-color: {green}; background-color: @card_bg_color; }}
.card-button.serious {{ border-color: {red}; }}
.level.unknown {{ opacity: 0.7; }}
.bar trough, .bar progress {{ min-height: 5px; border-radius: 99px; }}
.bar.full progress {{ background-color: {amber}; }}
.map {{ border: 1px solid {line}; border-radius: 12px; }}
.navigation-sidebar row {{ padding: 9px 10px; border-radius: 9px; }}
"#
    )
}

/// Phosphor Modern as libadwaita colors. libadwaita 1.6+ reads CSS variables,
/// 1.5 reads `@define-color`. 1.5 never gets the variables, which it would warn about.
fn modern_css() -> String {
    use modern::*;
    let pairs: [(&str, &str); 29] = [
        ("window_bg_color", DEFAULT_BG),
        ("window_fg_color", DEFAULT_FG),
        ("view_bg_color", DEFAULT_BG),
        ("view_fg_color", DEFAULT_FG),
        ("headerbar_bg_color", PANEL_BG),
        ("headerbar_fg_color", DEFAULT_FG),
        ("headerbar_border_color", PANEL_EDGE),
        ("headerbar_backdrop_color", PANEL_BG),
        ("headerbar_shade_color", "rgba(0,0,0,0.6)"),
        ("sidebar_bg_color", PANEL_BG),
        ("sidebar_fg_color", DEFAULT_FG),
        ("sidebar_backdrop_color", PANEL_BG),
        ("card_bg_color", PANEL_FACE),
        ("card_fg_color", DEFAULT_FG),
        ("card_shade_color", "rgba(0,0,0,0.5)"),
        ("popover_bg_color", PANEL_FACE),
        ("popover_fg_color", DEFAULT_FG),
        ("dialog_bg_color", PANEL_FACE),
        ("dialog_fg_color", DEFAULT_FG),
        ("accent_bg_color", "#1f6b3d"),
        ("accent_fg_color", "#ffffff"),
        ("accent_color", GREEN),
        ("success_color", GREEN),
        ("success_bg_color", "#1f6b3d"),
        ("warning_color", AMBER),
        ("warning_bg_color", "#7a5520"),
        ("error_color", RED),
        ("destructive_bg_color", "#a63a3a"),
        ("borders", PANEL_EDGE),
    ];
    let mut css = String::new();
    if adw::major_version() > 1 || adw::minor_version() >= 6 {
        css.push_str(":root {\n");
        for (k, v) in pairs {
            css.push_str(&format!("  --{}: {v};\n", k.replace('_', "-")));
        }
        css.push_str("}\n");
    }
    for (k, v) in pairs {
        css.push_str(&format!("@define-color {k} {v};\n"));
    }
    css.push_str(&format!(
        r#"
window, .background {{ font-family: {FONT}; }}
.dim-label, row .subtitle, preferencesgroup .description {{ color: #8d95a5; opacity: 1; }}
row .title {{ color: {LABEL}; }}
.boxed-list, list.boxed-list {{ box-shadow: 0 0 0 1px {PANEL_EDGE}; }}
button.flat:hover, menubutton > button:hover {{ background-color: {BTN}; }}
dropdown > button {{ background-color: {INPUT_BG}; }}
progressbar trough {{ background-color: {PANEL_EDGE}; }}
progressbar progress {{ background-color: {GREEN}; }}
switch:checked, check:checked {{ background-color: #1f6b3d; }}
button.suggested-action {{ background-color: #1f6b3d; color: #ffffff; }}
.navigation-sidebar row:selected {{ background-color: {SELECT_BG}; }}
"#
    ));
    css
}

/// Keeps the providers so looks can be switched live.
pub struct Themer {
    base: gtk::CssProvider,
    look: gtk::CssProvider,
}

impl Themer {
    pub fn install() -> Themer {
        let t = Themer { base: gtk::CssProvider::new(), look: gtk::CssProvider::new() };
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(&display, &t.look, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
            gtk::style_context_add_provider_for_display(&display, &t.base, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
        }
        t
    }

    pub fn apply(&self, look: &str) {
        adw::StyleManager::default().set_color_scheme(match look {
            "light" => adw::ColorScheme::ForceLight,
            "system" => adw::ColorScheme::Default,
            _ => adw::ColorScheme::ForceDark,
        });
        self.look.load_from_string(&if look == "modern" { modern_css() } else { String::new() });
        self.base.load_from_string(&base_css(look));
    }
}
