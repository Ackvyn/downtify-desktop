//! Downtify's Material 3 Expressive theme, ported from `core/designsystem/theme`
//! (Color.kt, Theme.kt, Shape.kt) onto the `egui-material3` theme system.

use crate::model::AppFont;
use eframe::egui::{self, Color32, Context};
use egui_material3::tokens::{ColorRole, ColorScheme};
use egui_material3::MaterialTheme;
use std::sync::atomic::{AtomicU8, Ordering};

fn c(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

static UI_FONT: AtomicU8 = AtomicU8::new(0);

fn set_font(font: AppFont) {
    UI_FONT.store(
        match font {
            AppFont::GoogleSansFlex => 0,
            AppFont::Downtify => 1,
            AppFont::System => 2,
        },
        Ordering::Relaxed,
    );
}

fn ui_font() -> AppFont {
    match UI_FONT.load(Ordering::Relaxed) {
        1 => AppFont::Downtify,
        2 => AppFont::System,
        _ => AppFont::GoogleSansFlex,
    }
}

/// Reads a system font file for the "System" option. Returns `None` when no
/// known OS font is found, so the bundled face is used instead.
fn read_system_font(kind: usize) -> Option<Vec<u8>> {
    let names: &[&str] = match kind {
        0 => &["segoeui.ttf", "DejaVuSans.ttf", "LiberationSans-Regular.ttf", "NotoSans-Regular.ttf"],
        1 => &["segoeui.ttf", "DejaVuSans.ttf", "LiberationSans-Regular.ttf", "NotoSans-Medium.ttf"],
        2 => &["seguisb.ttf", "DejaVuSans-Bold.ttf", "LiberationSans-Bold.ttf", "NotoSans-SemiBold.ttf"],
        _ => &["segoeuib.ttf", "DejaVuSans-Bold.ttf", "LiberationSans-Bold.ttf", "NotoSans-Bold.ttf"],
    };
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(windir) = std::env::var("WINDIR") {
        dirs.push(std::path::PathBuf::from(windir).join("Fonts"));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        dirs.push(std::path::PathBuf::from(local).join("Microsoft").join("Windows").join("Fonts"));
    }
    for dir in [
        "/usr/share/fonts/truetype/dejavu",
        "/usr/share/fonts/truetype/liberation",
        "/usr/share/fonts/truetype/liberation2",
        "/usr/share/fonts/noto",
        "/usr/share/fonts/google-noto",
        "/usr/share/fonts/truetype/noto",
        "/Library/Fonts",
        "/System/Library/Fonts",
    ] {
        dirs.push(std::path::PathBuf::from(dir));
    }
    for dir in dirs {
        for name in names {
            let p = dir.join(name);
            if p.is_file() {
                if let Ok(bytes) = std::fs::read(&p) {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

/// Installs the bundled and system font families for the chosen app font.
pub fn install_fonts(ctx: &Context, font: AppFont) {
    use egui::{FontData, FontFamily};
    use std::sync::Arc;
    // Start from the Material 3 font set so the icon font and symbol families stay.
    let mut fonts = egui_material3::fonts::material_font_definitions();
    let mut put = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    put("dm-regular", include_bytes!("../assets/fonts/DMSans-Regular.ttf"));
    put("dm-medium", include_bytes!("../assets/fonts/DMSans-Medium.ttf"));
    put("dm-semibold", include_bytes!("../assets/fonts/DMSans-SemiBold.ttf"));
    put("sora-bold", include_bytes!("../assets/fonts/Sora-Bold.ttf"));
    put("sora-semibold", include_bytes!("../assets/fonts/Sora-SemiBold.ttf"));
    put("gsf-regular", include_bytes!("../assets/fonts/GoogleSansFlex-Regular.ttf"));
    put("gsf-medium", include_bytes!("../assets/fonts/GoogleSansFlex-Medium.ttf"));
    put("gsf-semibold", include_bytes!("../assets/fonts/GoogleSansFlex-SemiBold.ttf"));
    put("gsf-bold", include_bytes!("../assets/fonts/GoogleSansFlex-Bold.ttf"));
    // Monochrome emoji fallback so playlist names like "Finance Bro House Music 📈💸💼"
    // do not show empty boxes in the custom DM Sans and Sora families.
    put("emoji", include_bytes!("../assets/fonts/NotoEmoji-Regular.ttf"));
    // System font: use OS font files when present, else fall back to DM Sans.
    for (index, name) in ["sys-regular", "sys-medium", "sys-semibold", "sys-bold"].into_iter().enumerate() {
        let data = match read_system_font(index) {
            Some(bytes) => Some(Arc::new(FontData::from_owned(bytes))),
            None => {
                let fallback = match index {
                    1 => "dm-medium",
                    2 | 3 => "dm-semibold",
                    _ => "dm-regular",
                };
                fonts.font_data.get(fallback).cloned()
            }
        };
        if let Some(data) = data {
            fonts.font_data.insert(name.to_owned(), data);
        }
    }
    let families = [
        "dm-regular",
        "dm-medium",
        "dm-semibold",
        "sora-bold",
        "sora-semibold",
        "gsf-regular",
        "gsf-medium",
        "gsf-semibold",
        "gsf-bold",
        "sys-regular",
        "sys-medium",
        "sys-semibold",
        "sys-bold",
    ];
    for name in families {
        fonts
            .families
            .insert(FontFamily::Name(name.into()), vec![name.to_owned(), "emoji".to_owned()]);
    }
    // Default text: the chosen font's regular face, then the egui fallbacks.
    let body = match font {
        AppFont::GoogleSansFlex => "gsf-regular",
        AppFont::Downtify => "dm-regular",
        AppFont::System => "sys-regular",
    };
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, body.to_owned());
    prop.push("emoji".to_owned());
    let mono = fonts.families.entry(FontFamily::Monospace).or_default();
    mono.push("emoji".to_owned());
    // Keep the icon font first for the material icon family.
    ctx.set_fonts(fonts);
}

pub fn family(name: &'static str) -> egui::FontFamily {
    egui::FontFamily::Name(name.into())
}

fn regular_family() -> &'static str {
    match ui_font() {
        AppFont::GoogleSansFlex => "gsf-regular",
        AppFont::Downtify => "dm-regular",
        AppFont::System => "sys-regular",
    }
}

fn medium_family() -> &'static str {
    match ui_font() {
        AppFont::GoogleSansFlex => "gsf-medium",
        AppFont::Downtify => "dm-medium",
        AppFont::System => "sys-medium",
    }
}

fn semibold_family() -> &'static str {
    match ui_font() {
        AppFont::GoogleSansFlex => "gsf-semibold",
        AppFont::Downtify => "dm-semibold",
        AppFont::System => "sys-semibold",
    }
}

fn bold_family() -> &'static str {
    match ui_font() {
        AppFont::GoogleSansFlex => "gsf-bold",
        AppFont::Downtify => "sora-bold",
        AppFont::System => "sys-bold",
    }
}

fn display_semibold_family() -> &'static str {
    match ui_font() {
        AppFont::GoogleSansFlex => "gsf-semibold",
        AppFont::Downtify => "sora-semibold",
        AppFont::System => "sys-semibold",
    }
}

/// Medium weight, used for buttons and labels.
pub fn medium(size: f32) -> egui::FontId {
    egui::FontId::new(size, family(medium_family()))
}

/// SemiBold weight, used for active rows and titles.
pub fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, family(semibold_family()))
}

/// Bold display face, used for page headings and the brand.
pub fn display(size: f32) -> egui::FontId {
    egui::FontId::new(size, family(bold_family()))
}

/// SemiBold display face, used for section headings.
pub fn display_semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, family(display_semibold_family()))
}

/// Downtify's dark scheme — the default (`DowntifyDarkColors`).
fn dark_colors(amoled: bool) -> ColorScheme {
    let mut s = ColorScheme::baseline_dark();
    let set = |s: &mut ColorScheme, role: ColorRole, hex: u32| s.set(role, c(hex));
    set(&mut s, ColorRole::Primary, 0x1AD05C);
    set(&mut s, ColorRole::SurfaceTint, 0x1AD05C);
    set(&mut s, ColorRole::OnPrimary, 0x04140A);
    set(&mut s, ColorRole::PrimaryContainer, 0x0F3F24);
    set(&mut s, ColorRole::OnPrimaryContainer, 0x9DF2B8);
    set(&mut s, ColorRole::InversePrimary, 0x006D32);
    set(&mut s, ColorRole::Secondary, 0xB4CCBB);
    set(&mut s, ColorRole::OnSecondary, 0x1F352A);
    set(&mut s, ColorRole::SecondaryContainer, 0x243A2D);
    set(&mut s, ColorRole::OnSecondaryContainer, 0xCDEBD6);
    set(&mut s, ColorRole::Tertiary, 0xA3C9D6);
    set(&mut s, ColorRole::OnTertiary, 0x04323D);
    set(&mut s, ColorRole::TertiaryContainer, 0x1E4A57);
    set(&mut s, ColorRole::OnTertiaryContainer, 0xC8E6F0);
    set(&mut s, ColorRole::Background, 0x0B0C0E);
    set(&mut s, ColorRole::OnBackground, 0xE6E8E7);
    set(&mut s, ColorRole::Surface, 0x0B0C0E);
    set(&mut s, ColorRole::OnSurface, 0xE6E8E7);
    set(&mut s, ColorRole::SurfaceVariant, 0x282A2E);
    set(&mut s, ColorRole::OnSurfaceVariant, 0xA7ACAA);
    set(&mut s, ColorRole::InverseSurface, 0xE6E8E7);
    set(&mut s, ColorRole::InverseOnSurface, 0x1E2023);
    set(&mut s, ColorRole::Error, 0xFFB4AB);
    set(&mut s, ColorRole::OnError, 0x690005);
    set(&mut s, ColorRole::ErrorContainer, 0x93000A);
    set(&mut s, ColorRole::OnErrorContainer, 0xFFDAD6);
    set(&mut s, ColorRole::Outline, 0x6E7471);
    set(&mut s, ColorRole::OutlineVariant, 0x34373A);
    set(&mut s, ColorRole::Scrim, 0x000000);
    set(&mut s, ColorRole::Shadow, 0x000000);
    set(&mut s, ColorRole::SurfaceBright, 0x2E3134);
    set(&mut s, ColorRole::SurfaceDim, 0x0B0C0E);
    set(&mut s, ColorRole::SurfaceContainerLowest, 0x08090A);
    set(&mut s, ColorRole::SurfaceContainerLow, 0x121416);
    set(&mut s, ColorRole::SurfaceContainer, 0x17191C);
    set(&mut s, ColorRole::SurfaceContainerHigh, 0x1E2023);
    set(&mut s, ColorRole::SurfaceContainerHighest, 0x282A2E);
    // Fixed roles (M3 tonal spot).
    set(&mut s, ColorRole::PrimaryFixed, 0x7EF8A6);
    set(&mut s, ColorRole::OnPrimaryFixed, 0x00210C);
    set(&mut s, ColorRole::PrimaryFixedDim, 0x4CD97D);
    set(&mut s, ColorRole::OnPrimaryFixedVariant, 0x005226);
    set(&mut s, ColorRole::SecondaryFixed, 0xCFE9D6);
    set(&mut s, ColorRole::OnSecondaryFixed, 0x0B2014);
    set(&mut s, ColorRole::SecondaryFixedDim, 0xB4CCBB);
    set(&mut s, ColorRole::OnSecondaryFixedVariant, 0x374B3D);
    set(&mut s, ColorRole::TertiaryFixed, 0xBEE9FA);
    set(&mut s, ColorRole::OnTertiaryFixed, 0x001F28);
    set(&mut s, ColorRole::TertiaryFixedDim, 0xA3C9D6);
    set(&mut s, ColorRole::OnTertiaryFixedVariant, 0x214B59);

    if amoled {
        // `ColorScheme.amoled()`: true black behind everything, raised surfaces stay visible.
        set(&mut s, ColorRole::Background, 0x000000);
        set(&mut s, ColorRole::Surface, 0x000000);
        set(&mut s, ColorRole::SurfaceDim, 0x000000);
        set(&mut s, ColorRole::SurfaceContainerLowest, 0x000000);
        set(&mut s, ColorRole::SurfaceContainerLow, 0x0A0B0D);
        set(&mut s, ColorRole::SurfaceContainer, 0x101214);
        set(&mut s, ColorRole::SurfaceContainerHigh, 0x17191C);
        set(&mut s, ColorRole::SurfaceContainerHighest, 0x1E2023);
        set(&mut s, ColorRole::SurfaceBright, 0x1E2124);
    }
    s
}

/// Downtify's light scheme (`DowntifyLightColors`).
fn light_colors() -> ColorScheme {
    let mut s = ColorScheme::baseline_light();
    let set = |s: &mut ColorScheme, role: ColorRole, hex: u32| s.set(role, c(hex));
    set(&mut s, ColorRole::Primary, 0x006D32);
    set(&mut s, ColorRole::SurfaceTint, 0x006D32);
    set(&mut s, ColorRole::OnPrimary, 0xFFFFFF);
    set(&mut s, ColorRole::PrimaryContainer, 0x7EF8A6);
    set(&mut s, ColorRole::OnPrimaryContainer, 0x00210C);
    set(&mut s, ColorRole::InversePrimary, 0x1AD05C);
    set(&mut s, ColorRole::Secondary, 0x4E6354);
    set(&mut s, ColorRole::OnSecondary, 0xFFFFFF);
    set(&mut s, ColorRole::SecondaryContainer, 0xCFE9D6);
    set(&mut s, ColorRole::OnSecondaryContainer, 0x0B2014);
    set(&mut s, ColorRole::Tertiary, 0x3A6472);
    set(&mut s, ColorRole::OnTertiary, 0xFFFFFF);
    set(&mut s, ColorRole::TertiaryContainer, 0xBEE9FA);
    set(&mut s, ColorRole::OnTertiaryContainer, 0x001F28);
    set(&mut s, ColorRole::Background, 0xF8FAF8);
    set(&mut s, ColorRole::OnBackground, 0x141715);
    set(&mut s, ColorRole::Surface, 0xF8FAF8);
    set(&mut s, ColorRole::OnSurface, 0x141715);
    set(&mut s, ColorRole::SurfaceVariant, 0xE0E3E1);
    set(&mut s, ColorRole::OnSurfaceVariant, 0x4A504C);
    set(&mut s, ColorRole::InverseSurface, 0x2D312E);
    set(&mut s, ColorRole::InverseOnSurface, 0xEFF1EF);
    set(&mut s, ColorRole::Error, 0xBA1A1A);
    set(&mut s, ColorRole::OnError, 0xFFFFFF);
    set(&mut s, ColorRole::ErrorContainer, 0xFFDAD6);
    set(&mut s, ColorRole::OnErrorContainer, 0x410002);
    set(&mut s, ColorRole::Outline, 0x7A807C);
    set(&mut s, ColorRole::OutlineVariant, 0xC3C8C4);
    set(&mut s, ColorRole::Scrim, 0x000000);
    set(&mut s, ColorRole::Shadow, 0x000000);
    set(&mut s, ColorRole::SurfaceBright, 0xF8FAF8);
    set(&mut s, ColorRole::SurfaceDim, 0xD8DBD9);
    set(&mut s, ColorRole::SurfaceContainerLowest, 0xFFFFFF);
    set(&mut s, ColorRole::SurfaceContainerLow, 0xF2F4F2);
    set(&mut s, ColorRole::SurfaceContainer, 0xEDF0EE);
    set(&mut s, ColorRole::SurfaceContainerHigh, 0xE6E9E7);
    set(&mut s, ColorRole::SurfaceContainerHighest, 0xE0E3E1);
    s
}

/// Installs Downtify's scheme into `egui-material3` and keeps raw egui widgets in step.
pub fn apply(ctx: &Context, dark: bool, amoled: bool, font: AppFont) {
    set_font(font);
    web::set_amoled(amoled);
    install_fonts(ctx, font);
    let colors = if dark { dark_colors(amoled) } else { light_colors() };
    let theme = MaterialTheme { colors: colors.clone(), is_dark: dark, ..MaterialTheme::baseline(dark) };
    let get = |role| colors.get(role);
    MaterialTheme::set(ctx, theme);

    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = get(ColorRole::Surface);
    v.window_fill = get(ColorRole::SurfaceContainer);
    v.extreme_bg_color = get(ColorRole::SurfaceContainerHighest);
    v.faint_bg_color = get(ColorRole::SurfaceContainerLow);
    v.code_bg_color = get(ColorRole::SurfaceContainerHigh);
    v.override_text_color = Some(get(ColorRole::OnSurface));
    v.hyperlink_color = get(ColorRole::Primary);
    v.selection.bg_fill = get(ColorRole::PrimaryContainer);
    v.selection.stroke.color = get(ColorRole::OnPrimaryContainer);
    v.widgets.noninteractive.bg_fill = get(ColorRole::SurfaceContainerLow);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, get(ColorRole::OutlineVariant));
    v.widgets.noninteractive.fg_stroke.color = get(ColorRole::OnSurfaceVariant);
    v.widgets.inactive.bg_fill = get(ColorRole::SurfaceContainerHigh);
    v.widgets.inactive.weak_bg_fill = get(ColorRole::SurfaceContainerHigh);
    v.widgets.inactive.fg_stroke.color = get(ColorRole::OnSurface);
    v.widgets.hovered.bg_fill = get(ColorRole::SurfaceContainerHighest);
    v.widgets.hovered.weak_bg_fill = get(ColorRole::SurfaceContainerHighest);
    v.widgets.active.bg_fill = get(ColorRole::PrimaryContainer);
    v.widgets.active.weak_bg_fill = get(ColorRole::PrimaryContainer);
    v.window_stroke = egui::Stroke::new(1.0, get(ColorRole::OutlineVariant));
    ctx.set_visuals_of(if dark { egui::Theme::Dark } else { egui::Theme::Light }, v.clone());
    ctx.set_theme(if dark { egui::ThemePreference::Dark } else { egui::ThemePreference::Light });

    ctx.all_styles_mut(|style| {
        use egui::{FontId, TextStyle};
        style.text_styles = [
            (TextStyle::Heading, FontId::new(28.0, family(bold_family()))),
            (TextStyle::Body, FontId::new(15.0, family(regular_family()))),
            (TextStyle::Button, FontId::new(14.0, family(medium_family()))),
            (TextStyle::Small, FontId::new(12.0, family(regular_family()))),
            (TextStyle::Monospace, FontId::new(13.0, family(regular_family()))),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.interact_size.y = 36.0;
        // Quiet floating scroll bars, like the web app's thin scroll bars.
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating_width = 4.0;
        style.spacing.scroll.bar_inner_margin = 2.0;
        style.spacing.scroll.bar_outer_margin = 0.0;
        style.spacing.scroll.foreground_color = false;
        style.spacing.scroll.dormant_handle_opacity = 0.0;
        style.spacing.scroll.active_handle_opacity = 0.45;
        style.spacing.scroll.interact_handle_opacity = 0.8;
        style.spacing.scroll.dormant_background_opacity = 0.0;
        style.spacing.scroll.active_background_opacity = 0.0;
        style.spacing.scroll.interact_background_opacity = 0.25;
    });
}

/// A colour role of the active Material theme.
pub fn color(ctx: &Context, role: ColorRole) -> Color32 {
    MaterialTheme::of(ctx).color(role)
}

pub const SPACING: f32 = 8.0;
pub const CARD_CORNER: u8 = 24;
pub const HERO_CORNER: u8 = 32;
pub const ARTWORK_CORNER: u8 = 28;


/// Colours from the web app's design tokens (`frontend/src/styles/tokens.css`).
/// The desktop app uses these for the shell so it matches the web look.
/// The palette follows the Pure black (OLED) switch when the dark theme is on.
pub mod web {
    use eframe::egui::Color32;
    use std::sync::atomic::{AtomicBool, Ordering};

    static AMOLED: AtomicBool = AtomicBool::new(false);

    pub fn set_amoled(on: bool) {
        AMOLED.store(on, Ordering::Relaxed);
    }

    fn on() -> bool {
        AMOLED.load(Ordering::Relaxed)
    }

    fn c(hex: u32) -> Color32 {
        Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
    }

    fn pick(amoled: u32, normal: u32) -> Color32 {
        if on() { c(amoled) } else { c(normal) }
    }

    pub fn bg() -> Color32 { pick(0x000000, 0x0b0c0e) }
    pub fn side() -> Color32 { pick(0x000000, 0x0f1012) }
    pub fn surface() -> Color32 { pick(0x070809, 0x141518) }
    pub fn surface2() -> Color32 { pick(0x0d0e11, 0x1a1b1f) }
    pub fn raised() -> Color32 { pick(0x1c1d21, 0x25262b) }
    pub fn line() -> Color32 { pick(0x0f1012, 0x1c1d21) }
    pub fn line2() -> Color32 { pick(0x121316, 0x1f2025) }
    pub fn line3() -> Color32 { pick(0x1b1c20, 0x26272c) }
    pub fn text() -> Color32 { c(0xecedef) }
    pub fn text2() -> Color32 { c(0xd3d5da) }
    pub fn muted() -> Color32 { c(0x8b8f98) }
    pub fn faint() -> Color32 { c(0x5d616a) }
    pub fn accent() -> Color32 { c(0x1ad05c) }
    pub fn accent_hi() -> Color32 { c(0x48dd87) }
    pub fn on_accent() -> Color32 { c(0x04140a) }
    pub fn danger() -> Color32 { c(0xf26d6d) }
    pub fn invert() -> Color32 { c(0xecedef) }
    pub fn on_invert() -> Color32 { c(0x0b0c0e) }
    pub fn glass() -> Color32 {
        if on() {
            Color32::from_rgba_premultiplied(0, 0, 0, 220)
        } else {
            Color32::from_rgba_premultiplied(19, 20, 23, 220)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amoled_switch_changes_shell_palette() {
        web::set_amoled(false);
        assert_eq!(web::bg(), Color32::from_rgb(0x0b, 0x0c, 0x0e));
        web::set_amoled(true);
        assert_eq!(web::bg(), Color32::from_rgb(0, 0, 0));
        assert_eq!(web::side(), Color32::from_rgb(0, 0, 0));
        assert_eq!(web::surface(), Color32::from_rgb(0x07, 0x08, 0x09));
        assert_ne!(web::surface2(), web::bg());
        web::set_amoled(false);
        assert_eq!(web::bg(), Color32::from_rgb(0x0b, 0x0c, 0x0e));
    }

    #[test]
    fn font_choice_changes_text_families() {
        set_font(AppFont::Downtify);
        assert_eq!(medium(14.0).family, family("dm-medium"));
        assert_eq!(display(24.0).family, family("sora-bold"));
        set_font(AppFont::GoogleSansFlex);
        assert_eq!(medium(14.0).family, family("gsf-medium"));
        assert_eq!(display(24.0).family, family("gsf-bold"));
        set_font(AppFont::System);
        assert_eq!(medium(14.0).family, family("sys-medium"));
        set_font(AppFont::GoogleSansFlex);
    }
}
