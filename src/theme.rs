//! Downtify's Material 3 Expressive theme, shared with the Downtify web UI
//! (dark, warm cream light and pure black OLED) on the `egui-material3` theme system.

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

fn read_color_emoji_font() -> Option<Vec<u8>> {
    let mut paths: Vec<std::path::PathBuf> = Vec::new();
    for dir in [
        "/usr/share/fonts/google-noto-color-emoji-fonts",
        "/usr/share/fonts/truetype/noto",
        "/usr/share/fonts/noto",
        "/usr/share/fonts/google-noto-emoji-color",
        "/usr/share/fonts/truetype/noto-emoji",
        "/usr/share/fonts/emoji",
    ] {
        for name in [
            "Noto-COLRv1.ttf",
            "NotoColorEmoji.ttf",
            "NotoColorEmoji-COLRv1.ttf",
            "EmojiOneColor-SVGinOT.ttf",
        ] {
            paths.push(std::path::PathBuf::from(dir).join(name));
        }
    }
    if let Ok(windir) = std::env::var("WINDIR") {
        paths.push(std::path::PathBuf::from(windir).join("Fonts").join("seguiemj.ttf"));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        paths.push(
            std::path::PathBuf::from(local)
                .join("Microsoft")
                .join("Windows")
                .join("Fonts")
                .join("seguiemj.ttf"),
        );
    }
    paths.push(std::path::PathBuf::from("/System/Library/Fonts/Apple Color Emoji.ttc"));
    for path in paths {
        if path.is_file() {
            if let Ok(bytes) = std::fs::read(&path) {
                if !bytes.is_empty() {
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
    // Prefer a system colour emoji font when one is present, so artist names,
    // album titles and playlist names show full-colour emoji.
    let color_emoji = read_color_emoji_font();
    let has_color_emoji = color_emoji.is_some();
    if let Some(bytes) = color_emoji {
        fonts
            .font_data
            .insert("emoji-color".to_owned(), Arc::new(FontData::from_owned(bytes)));
    }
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
    let mut emoji_fallbacks: Vec<String> = Vec::new();
    if has_color_emoji {
        emoji_fallbacks.push("emoji-color".to_owned());
    }
    emoji_fallbacks.push("emoji".to_owned());
    for name in families {
        let mut chain = vec![name.to_owned()];
        chain.extend(emoji_fallbacks.iter().cloned());
        fonts.families.insert(FontFamily::Name(name.into()), chain);
    }
    // Default text: the chosen font's regular face, then the egui fallbacks.
    let body = match font {
        AppFont::GoogleSansFlex => "gsf-regular",
        AppFont::Downtify => "dm-regular",
        AppFont::System => "sys-regular",
    };
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, body.to_owned());
    if has_color_emoji && !prop.iter().any(|f| f == "emoji-color") {
        prop.push("emoji-color".to_owned());
    }
    if !prop.iter().any(|f| f == "emoji") {
        prop.push("emoji".to_owned());
    }
    let mono = fonts.families.entry(FontFamily::Monospace).or_default();
    if has_color_emoji && !mono.iter().any(|f| f == "emoji-color") {
        mono.push("emoji-color".to_owned());
    }
    if !mono.iter().any(|f| f == "emoji") {
        mono.push("emoji".to_owned());
    }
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

/// Grey theme: the dark layout on mid greys, matching the web grey palette.
fn grey_colors() -> ColorScheme {
    let mut s = dark_colors(false);
    let set = |s: &mut ColorScheme, role: ColorRole, hex: u32| s.set(role, c(hex));
    set(&mut s, ColorRole::Primary, 0x2BD468);
    set(&mut s, ColorRole::SurfaceTint, 0x2BD468);
    set(&mut s, ColorRole::OnPrimary, 0x04140A);
    set(&mut s, ColorRole::PrimaryContainer, 0x17452C);
    set(&mut s, ColorRole::OnPrimaryContainer, 0xB9F2CC);
    set(&mut s, ColorRole::Background, 0x2B2D31);
    set(&mut s, ColorRole::OnBackground, 0xE0E1E4);
    set(&mut s, ColorRole::Surface, 0x2B2D31);
    set(&mut s, ColorRole::OnSurface, 0xE0E1E4);
    set(&mut s, ColorRole::SurfaceVariant, 0x43454B);
    set(&mut s, ColorRole::OnSurfaceVariant, 0xCDCFD3);
    set(&mut s, ColorRole::InverseSurface, 0xE0E1E4);
    set(&mut s, ColorRole::InverseOnSurface, 0x2B2D31);
    set(&mut s, ColorRole::Outline, 0x9A9DA4);
    set(&mut s, ColorRole::OutlineVariant, 0x45474D);
    set(&mut s, ColorRole::SurfaceBright, 0x43454B);
    set(&mut s, ColorRole::SurfaceDim, 0x2B2D31);
    set(&mut s, ColorRole::SurfaceContainerLowest, 0x26282C);
    set(&mut s, ColorRole::SurfaceContainerLow, 0x2B2D31);
    set(&mut s, ColorRole::SurfaceContainer, 0x313338);
    set(&mut s, ColorRole::SurfaceContainerHigh, 0x383A40);
    set(&mut s, ColorRole::SurfaceContainerHighest, 0x43454B);
    s
}

/// Downtify's light scheme, matching the web light tokens.
fn light_colors() -> ColorScheme {
    let mut s = ColorScheme::baseline_light();
    let set = |s: &mut ColorScheme, role: ColorRole, hex: u32| s.set(role, c(hex));
    set(&mut s, ColorRole::Primary, 0x0E9F48);
    set(&mut s, ColorRole::SurfaceTint, 0x0E9F48);
    set(&mut s, ColorRole::OnPrimary, 0xFFFFFF);
    set(&mut s, ColorRole::PrimaryContainer, 0xBFEBCB);
    set(&mut s, ColorRole::OnPrimaryContainer, 0x05210F);
    set(&mut s, ColorRole::InversePrimary, 0x1AD05C);
    set(&mut s, ColorRole::Secondary, 0x4E6354);
    set(&mut s, ColorRole::OnSecondary, 0xFFFDF7);
    set(&mut s, ColorRole::SecondaryContainer, 0xDCE8DA);
    set(&mut s, ColorRole::OnSecondaryContainer, 0x17251B);
    set(&mut s, ColorRole::Tertiary, 0x3A6472);
    set(&mut s, ColorRole::OnTertiary, 0xFFFDF7);
    set(&mut s, ColorRole::TertiaryContainer, 0xCFE9F0);
    set(&mut s, ColorRole::OnTertiaryContainer, 0x102A33);
    set(&mut s, ColorRole::Background, 0xF6F7F8);
    set(&mut s, ColorRole::OnBackground, 0x0E0F11);
    set(&mut s, ColorRole::Surface, 0xF6F7F8);
    set(&mut s, ColorRole::OnSurface, 0x0E0F11);
    set(&mut s, ColorRole::SurfaceVariant, 0xEEF0F2);
    set(&mut s, ColorRole::OnSurfaceVariant, 0x3E434A);
    set(&mut s, ColorRole::InverseSurface, 0x0E0F11);
    set(&mut s, ColorRole::InverseOnSurface, 0xFFFFFF);
    set(&mut s, ColorRole::Error, 0xD0393A);
    set(&mut s, ColorRole::OnError, 0xFFFFFF);
    set(&mut s, ColorRole::ErrorContainer, 0xF9DEDC);
    set(&mut s, ColorRole::OnErrorContainer, 0x410E0B);
    set(&mut s, ColorRole::Outline, 0x8D939C);
    set(&mut s, ColorRole::OutlineVariant, 0xD8DCE1);
    set(&mut s, ColorRole::Scrim, 0x000000);
    set(&mut s, ColorRole::Shadow, 0x000000);
    set(&mut s, ColorRole::SurfaceBright, 0xFFFFFF);
    set(&mut s, ColorRole::SurfaceDim, 0xE4E7EB);
    set(&mut s, ColorRole::SurfaceContainerLowest, 0xFFFFFF);
    set(&mut s, ColorRole::SurfaceContainerLow, 0xF6F7F8);
    set(&mut s, ColorRole::SurfaceContainer, 0xFFFFFF);
    set(&mut s, ColorRole::SurfaceContainerHigh, 0xEEF0F2);
    set(&mut s, ColorRole::SurfaceContainerHighest, 0xE4E7EB);
    s
}

/// Installs Downtify's scheme into `egui-material3` and keeps raw egui widgets in step.
pub fn apply(ctx: &Context, dark: bool, amoled: bool, grey: bool, font: AppFont, accent: &str) {
    set_font(font);
    web::set_theme(dark, amoled);
    web::set_grey(grey && dark);
    web::set_accent(accent);
    install_fonts(ctx, font);
    let mut colors = if dark {
        if grey {
            grey_colors()
        } else {
            dark_colors(amoled)
        }
    } else {
        light_colors()
    };
    if web::has_accent() {
        retint_accent(&mut colors, dark);
    }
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
        // The web app does not fade scroll content at the top or bottom.
        style.spacing.scroll.fade.strength = 0.0;
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating_width = 3.0;
        style.spacing.scroll.bar_inner_margin = 2.0;
        style.spacing.scroll.bar_outer_margin = 0.0;
        style.spacing.scroll.foreground_color = false;
        style.spacing.scroll.dormant_handle_opacity = 0.0;
        style.spacing.scroll.active_handle_opacity = 0.14;
        style.spacing.scroll.interact_handle_opacity = 0.55;
        style.spacing.scroll.dormant_background_opacity = 0.0;
        style.spacing.scroll.active_background_opacity = 0.0;
        style.spacing.scroll.interact_background_opacity = 0.12;
    });
}

/// Replaces the green Material roles with the chosen accent colour.
fn retint_accent(s: &mut ColorScheme, dark: bool) {
    let accent = web::accent();
    let on = web::on_accent();
    let hi = web::accent_hi();
    let surface = s.get(ColorRole::Surface);
    let container = web::mix(surface, accent, if dark { 0.24 } else { 0.15 });
    let on_container = web::mix(accent, if dark { Color32::WHITE } else { Color32::BLACK }, 0.74);
    let secondary = web::mix(surface, accent, if dark { 0.42 } else { 0.32 });
    let on_secondary = web::contrast_color(secondary);
    let secondary_container = web::mix(surface, accent, if dark { 0.28 } else { 0.18 });
    let on_secondary_container = web::mix(accent, if dark { Color32::WHITE } else { Color32::BLACK }, 0.70);
    let set = |s: &mut ColorScheme, role: ColorRole, color: Color32| s.set(role, color);
    set(s, ColorRole::Primary, accent);
    set(s, ColorRole::SurfaceTint, accent);
    set(s, ColorRole::OnPrimary, on);
    set(s, ColorRole::PrimaryContainer, container);
    set(s, ColorRole::OnPrimaryContainer, on_container);
    set(s, ColorRole::InversePrimary, web::mix(accent, if dark { Color32::BLACK } else { Color32::WHITE }, 0.45));
    set(s, ColorRole::PrimaryFixed, web::mix(accent, Color32::WHITE, 0.62));
    set(s, ColorRole::OnPrimaryFixed, web::mix(accent, Color32::BLACK, 0.80));
    set(s, ColorRole::PrimaryFixedDim, hi);
    set(s, ColorRole::OnPrimaryFixedVariant, web::mix(accent, Color32::BLACK, 0.55));
    set(s, ColorRole::Secondary, secondary);
    set(s, ColorRole::OnSecondary, on_secondary);
    set(s, ColorRole::SecondaryContainer, secondary_container);
    set(s, ColorRole::OnSecondaryContainer, on_secondary_container);
}

/// A colour role of the active Material theme.
pub fn color(ctx: &Context, role: ColorRole) -> Color32 {
    MaterialTheme::of(ctx).color(role)
}

pub const SPACING: f32 = 8.0;
pub const CARD_CORNER: u8 = 24;
pub const HERO_CORNER: u8 = 32;
pub const ARTWORK_CORNER: u8 = 28;


/// Colours from the web UI design tokens, with dark, pure black OLED and a warm
/// cream light palette. The desktop shell uses these for every screen.
pub mod web {
    use eframe::egui::Color32;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    static LIGHT: AtomicBool = AtomicBool::new(false);
    static AMOLED: AtomicBool = AtomicBool::new(false);
    static GREY: AtomicBool = AtomicBool::new(false);
    /// Chosen accent colour, packed as 0x01000000 | RGB. Zero means the default green.
    static ACCENT: AtomicU32 = AtomicU32::new(0);

    pub const ACCENT_PRESETS: [(&str, &str); 9] = [
        ("Green", ""),
        ("Teal", "#14b8a6"),
        ("Blue", "#3b82f6"),
        ("Indigo", "#6366f1"),
        ("Purple", "#a855f7"),
        ("Pink", "#ec4899"),
        ("Red", "#ef4444"),
        ("Orange", "#f97316"),
        ("Yellow", "#eab308"),
    ];

    /// Parses `#rrggbb` or `#rgb` into a colour.
    pub fn parse_hex(value: &str) -> Option<Color32> {
        let raw = value.trim().trim_start_matches('#');
        let hex = if raw.len() == 3 {
            raw.chars().flat_map(|c| [c, c]).collect::<String>()
        } else if raw.len() == 6 {
            raw.to_string()
        } else {
            return None;
        };
        let n = u32::from_str_radix(&hex, 16).ok()?;
        Some(Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
    }

    /// Sets the user's accent colour. An empty value uses the default green.
    pub fn set_accent(value: &str) {
        let packed = match parse_hex(value) {
            Some(c) => 0x0100_0000 | ((c.r() as u32) << 16) | ((c.g() as u32) << 8) | c.b() as u32,
            None => 0,
        };
        ACCENT.store(packed, Ordering::Relaxed);
    }

    pub fn has_accent() -> bool {
        ACCENT.load(Ordering::Relaxed) != 0
    }

    fn accent_base() -> Option<Color32> {
        let v = ACCENT.load(Ordering::Relaxed);
        if v == 0 {
            None
        } else {
            Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
        }
    }

    pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
        let t = t.clamp(0.0, 1.0);
        let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
        Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
    }

    fn linear(v: u8) -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(c: Color32) -> f32 {
        0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
    }

    fn ratio(a: Color32, b: Color32) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// Chooses black or white text that reads best on `background`.
    pub fn contrast_color(background: Color32) -> Color32 {
        if ratio(background, Color32::WHITE) >= ratio(background, Color32::BLACK) {
            Color32::WHITE
        } else {
            Color32::BLACK
        }
    }

    /// Nudges `color` toward black or white until it stands out from `against`.
    fn readable(color: Color32, against: Color32, target: f32) -> Color32 {
        let mut c = color;
        let toward_white = luminance(against) < 0.5;
        for _ in 0..28 {
            if ratio(c, against) >= target {
                break;
            }
            c = mix(c, if toward_white { Color32::WHITE } else { Color32::BLACK }, 0.08);
        }
        c
    }

    /// Sets the active palette: light or dark, with optional pure black in dark mode.
    pub fn set_theme(dark: bool, amoled: bool) {
        LIGHT.store(!dark, Ordering::Relaxed);
        AMOLED.store(dark && amoled, Ordering::Relaxed);
    }

    pub fn set_amoled(on: bool) {
        AMOLED.store(on, Ordering::Relaxed);
    }

    /// Grey is the dark layout on mid greys, like the web Grey theme.
    pub fn set_grey(on: bool) {
        GREY.store(on, Ordering::Relaxed);
    }

    pub fn is_light() -> bool {
        LIGHT.load(Ordering::Relaxed)
    }

    fn on() -> bool {
        AMOLED.load(Ordering::Relaxed)
    }

    fn is_grey() -> bool {
        GREY.load(Ordering::Relaxed)
    }

    fn c(hex: u32) -> Color32 {
        Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
    }

    fn pick(dark: u32, amoled: u32, grey: u32, light: u32) -> Color32 {
        if is_light() {
            c(light)
        } else if is_grey() {
            c(grey)
        } else if on() {
            c(amoled)
        } else {
            c(dark)
        }
    }

    /// Makes a translucent version of a palette colour.
    pub fn alpha(color: Color32, a: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
    }

    pub fn bg() -> Color32 { pick(0x0b0c0e, 0x000000, 0x2b2d31, 0xf6f7f8) }
    pub fn side() -> Color32 { pick(0x0f1012, 0x000000, 0x26282c, 0xffffff) }
    pub fn surface() -> Color32 { pick(0x141518, 0x070809, 0x313338, 0xffffff) }
    pub fn surface2() -> Color32 { pick(0x1a1b1f, 0x0d0e11, 0x383a40, 0xeef0f2) }
    pub fn raised() -> Color32 { pick(0x25262b, 0x1c1d21, 0x43454b, 0xe4e7eb) }
    pub fn line() -> Color32 { pick(0x1c1d21, 0x0f1012, 0x36383d, 0xe6e8eb) }
    pub fn line2() -> Color32 { pick(0x1f2025, 0x121316, 0x3b3d43, 0xe1e4e8) }
    pub fn line3() -> Color32 { pick(0x26272c, 0x1b1c20, 0x45474d, 0xd8dce1) }
    pub fn text() -> Color32 { pick(0xecedef, 0xecedef, 0xe0e1e4, 0x0e0f11) }
    pub fn text2() -> Color32 { pick(0xd3d5da, 0xd3d5da, 0xcdcfd3, 0x24272c) }
    pub fn text3() -> Color32 { pick(0xb5b8bf, 0xb5b8bf, 0xb9bbc0, 0x3e434a) }
    pub fn muted() -> Color32 { pick(0x8b8f98, 0x8b8f98, 0x9a9da4, 0x4b5058) }
    pub fn faint() -> Color32 { pick(0x5d616a, 0x5d616a, 0x7b7e86, 0x6c727b) }
    pub fn accent() -> Color32 {
        match accent_base() {
            Some(base) => readable(base, bg(), 3.5),
            None => pick(0x1ad05c, 0x1ad05c, 0x2bd468, 0x0e9f48),
        }
    }
    pub fn accent_hi() -> Color32 {
        match accent_base() {
            Some(_) => {
                let a = accent();
                if is_light() {
                    mix(a, Color32::BLACK, 0.12)
                } else {
                    mix(a, Color32::WHITE, 0.18)
                }
            }
            None => pick(0x48dd87, 0x48dd87, 0x52de8b, 0x0b8a3e),
        }
    }
    pub fn on_accent() -> Color32 {
        if accent_base().is_some() {
            contrast_color(accent())
        } else {
            pick(0x04140a, 0x04140a, 0x04140a, 0xffffff)
        }
    }

    /// Shadow for cards and cover art, from the web `--sh-cover` token.
    /// The light theme uses a deeper shadow, like the grey theme.
    pub fn shadow_cover() -> eframe::egui::epaint::Shadow {
        if is_light() {
            eframe::egui::epaint::Shadow { offset: [0, 8], blur: 22, spread: 0, color: Color32::from_rgba_unmultiplied(16, 24, 40, 72) }
        } else if is_grey() {
            eframe::egui::epaint::Shadow { offset: [0, 8], blur: 22, spread: 0, color: Color32::from_black_alpha(76) }
        } else {
            eframe::egui::epaint::Shadow { offset: [0, 8], blur: 22, spread: 0, color: Color32::from_black_alpha(84) }
        }
    }

    /// Bigger shadow for floating surfaces, from the web `--sh-float` token.
    pub fn shadow_float() -> eframe::egui::epaint::Shadow {
        if is_light() {
            eframe::egui::epaint::Shadow { offset: [0, 12], blur: 34, spread: 0, color: Color32::from_rgba_unmultiplied(16, 24, 40, 96) }
        } else if is_grey() {
            eframe::egui::epaint::Shadow { offset: [0, 16], blur: 40, spread: 0, color: Color32::from_black_alpha(104) }
        } else {
            eframe::egui::epaint::Shadow { offset: [0, 16], blur: 44, spread: 0, color: Color32::from_black_alpha(118) }
        }
    }

    /// Colored glow shadow for accent-coloured buttons and badges, like the web
    /// play buttons that use a mix of the accent colour in their shadow.
    pub fn shadow_accent() -> eframe::egui::epaint::Shadow {
        let a = accent();
        let alpha = if is_light() { 38 } else if is_grey() { 46 } else { 52 };
        eframe::egui::epaint::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), alpha),
        }
    }

    /// Larger accent glow for big round play buttons.
    pub fn shadow_accent_large() -> eframe::egui::epaint::Shadow {
        let a = accent();
        let alpha = if is_light() { 44 } else if is_grey() { 54 } else { 60 };
        eframe::egui::epaint::Shadow {
            offset: [0, 6],
            blur: 20,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), alpha),
        }
    }
    pub fn danger() -> Color32 { pick(0xf26d6d, 0xf26d6d, 0xf47f7f, 0xd0393a) }
    pub fn warning() -> Color32 { pick(0xe8b04b, 0xe8b04b, 0xeab55a, 0xb7791f) }
    pub fn invert() -> Color32 { pick(0xecedef, 0xecedef, 0xe0e1e4, 0x0e0f11) }
    pub fn on_invert() -> Color32 { pick(0x0b0c0e, 0x0b0c0e, 0x2b2d31, 0xffffff) }
    pub fn invert_hover() -> Color32 { pick(0xffffff, 0xffffff, 0xf0f1f3, 0x24272c) }
    pub fn invert_pressed() -> Color32 { pick(0xd9dbdf, 0xd9dbdf, 0xc9cbd0, 0x000000) }
    pub fn glass() -> Color32 {
        if is_light() {
            Color32::from_rgba_premultiplied(225, 225, 225, 224)
        } else if is_grey() {
            Color32::from_rgba_premultiplied(43, 45, 49, 224)
        } else if on() {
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
    fn theme_switches_shell_palette() {
        web::set_theme(true, false);
        assert_eq!(web::bg(), Color32::from_rgb(0x0b, 0x0c, 0x0e));
        web::set_theme(true, true);
        assert_eq!(web::bg(), Color32::from_rgb(0, 0, 0));
        assert_eq!(web::side(), Color32::from_rgb(0, 0, 0));
        assert_eq!(web::surface(), Color32::from_rgb(0x07, 0x08, 0x09));
        assert_ne!(web::surface2(), web::bg());
        web::set_theme(false, false);
        assert!(web::is_light());
        assert_eq!(web::bg(), Color32::from_rgb(0xf6, 0xf7, 0xf8));
        assert_ne!(web::text(), web::bg());
        assert_ne!(web::surface(), web::bg());
        assert_ne!(web::side(), web::bg());
        assert_ne!(web::surface2(), web::surface());
        web::set_theme(true, false);
        web::set_grey(true);
        assert_eq!(web::bg(), Color32::from_rgb(0x2b, 0x2d, 0x31));
        web::set_grey(false);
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
