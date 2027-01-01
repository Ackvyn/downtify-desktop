//! Downtify's Material 3 Expressive theme, ported from `core/designsystem/theme`
//! (Color.kt, Theme.kt, Shape.kt) onto the `egui-material3` theme system.

use eframe::egui::{self, Color32, Context};
use egui_material3::tokens::{ColorRole, ColorScheme};
use egui_material3::MaterialTheme;

fn c(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The web app's fonts: DM Sans for text, Sora for display headings.
pub fn install_fonts(ctx: &Context) {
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
    // Monochrome emoji fallback so playlist names like "Finance Bro House Music 📈💸💼"
    // do not show empty boxes in the custom DM Sans and Sora families.
    put("emoji", include_bytes!("../assets/fonts/NotoEmoji-Regular.ttf"));
    for name in ["dm-regular", "dm-medium", "dm-semibold", "sora-bold", "sora-semibold"] {
        fonts
            .families
            .insert(FontFamily::Name(name.into()), vec![name.to_owned(), "emoji".to_owned()]);
    }
    // Default text: DM Sans, then the egui fallbacks.
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "dm-regular".to_owned());
    prop.push("emoji".to_owned());
    let mono = fonts.families.entry(FontFamily::Monospace).or_default();
    mono.push("emoji".to_owned());
    // Keep the icon font first for the material icon family.
    ctx.set_fonts(fonts);
}

pub fn family(name: &'static str) -> egui::FontFamily {
    egui::FontFamily::Name(name.into())
}

/// DM Sans Medium, used for buttons and labels.
pub fn medium(size: f32) -> egui::FontId {
    egui::FontId::new(size, family("dm-medium"))
}

/// DM Sans SemiBold, used for active rows and titles.
pub fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, family("dm-semibold"))
}

/// Sora Bold, used for page headings and the brand.
pub fn display(size: f32) -> egui::FontId {
    egui::FontId::new(size, family("sora-bold"))
}

/// Sora SemiBold, used for section headings.
pub fn display_semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, family("sora-semibold"))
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
pub fn apply(ctx: &Context, dark: bool, amoled: bool) {
    install_fonts(ctx);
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
            (TextStyle::Heading, FontId::new(28.0, family("sora-bold"))),
            (TextStyle::Body, FontId::new(15.0, family("dm-regular"))),
            (TextStyle::Button, FontId::new(14.0, family("dm-medium"))),
            (TextStyle::Small, FontId::new(12.0, family("dm-regular"))),
            (TextStyle::Monospace, FontId::new(13.0, family("dm-regular"))),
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
pub mod web {
    use eframe::egui::Color32;

    pub const BG: Color32 = Color32::from_rgb(0x0b, 0x0c, 0x0e);
    pub const SIDE: Color32 = Color32::from_rgb(0x0f, 0x10, 0x12);
    pub const SURFACE: Color32 = Color32::from_rgb(0x14, 0x15, 0x18);
    pub const SURFACE2: Color32 = Color32::from_rgb(0x1a, 0x1b, 0x1f);
    pub const RAISED: Color32 = Color32::from_rgb(0x25, 0x26, 0x2b);
    pub const LINE: Color32 = Color32::from_rgb(0x1c, 0x1d, 0x21);
    pub const LINE2: Color32 = Color32::from_rgb(0x1f, 0x20, 0x25);
    pub const LINE3: Color32 = Color32::from_rgb(0x26, 0x27, 0x2c);
    pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xed, 0xef);
    pub const TEXT2: Color32 = Color32::from_rgb(0xd3, 0xd5, 0xda);
    pub const MUTED: Color32 = Color32::from_rgb(0x8b, 0x8f, 0x98);
    pub const FAINT: Color32 = Color32::from_rgb(0x5d, 0x61, 0x6a);
    pub const ACCENT: Color32 = Color32::from_rgb(0x1a, 0xd0, 0x5c);
    pub const ACCENT_HI: Color32 = Color32::from_rgb(0x48, 0xdd, 0x87);
    pub const ON_ACCENT: Color32 = Color32::from_rgb(0x04, 0x14, 0x0a);
    pub const DANGER: Color32 = Color32::from_rgb(0xf2, 0x6d, 0x6d);
    pub const INVERT: Color32 = Color32::from_rgb(0xec, 0xed, 0xef);
    pub const ON_INVERT: Color32 = Color32::from_rgb(0x0b, 0x0c, 0x0e);
    pub const GLASS: Color32 = Color32::from_rgba_premultiplied(19, 20, 23, 220);
}
