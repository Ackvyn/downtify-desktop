//! The web app's icon set: 24 px stroke SVGs (1.8 stroke), rasterised to white PNGs
//! and tinted at draw time, so the desktop app matches the web icons exactly.

use crate::ui::icons_data::ICONS;
use eframe::egui::{self, Color32, ColorImage, Context, Rect, Response, Sense, TextureHandle, TextureOptions, Ui, Vec2};
use std::collections::HashMap;

/// Maps the old Material icon names used in the code to the web icon names.
pub fn canonical(name: &str) -> &str {
    match name {
        "add_to_queue" => "queue",
        "album" => "disc",
        "arrow_back" => "arrow-left",
        "arrow_upward" => "arrow-up-to-line",
        "arrow_downward" => "arrow-down-to-line",
        "auto_awesome" => "wand",
        "check_circle" => "check-circle",
        "close" => "x",
        "delete" | "delete_sweep" => "trash",
        "dns" => "server",
        "done_all" => "check-circle",
        "drag_handle" => "grip",
        "error" => "alert",
        "favorite" => "heart",
        "favorite_border" => "heart-outline",
        "graphic_eq" => "equalizer",
        "library_music" => "library",
        "more_horiz" => "more",
        "more_vert" => "more-vertical",
        "music_note" => "music",
        "person" => "user",
        "play_arrow" => "play",
        "playlist_play" => "playlist",
        "queue_music" => "queue",
        "remove" => "minus",
        "add" => "plus",
        "schedule" => "clock",
        "skip_next" => "next",
        "skip_previous" => "prev",
        "sync" => "refresh",
        "trending_up" => "trending",
        "expand_less" => "chevron-up",
        "expand_more" => "chevron-down",
        "volume_up" => "volume",
        "volume_off" => "volume-mute",
        "radio" => "music",
        "repeat_one" => "repeat-one",
        "chevron_left" => "chevron-left",
        "chevron_right" => "chevron-right",
        "play_circle" => "play",
        "keyboard" => "keyboard",
        "lock" => "lock",
        "mic" => "mic",
        "info" => "info",
        other => other,
    }
}

fn texture(ctx: &Context, name: &str) -> Option<TextureHandle> {
    let key = canonical(name);
    let cache_id = egui::Id::new("web-icon-textures");
    if let Some(handle) = ctx
        .data(|d| d.get_temp::<HashMap<String, TextureHandle>>(cache_id))
        .and_then(|m| m.get(key).cloned())
    {
        return Some(handle);
    }
    let bytes = ICONS
        .iter()
        .find(|(n, _)| *n == key)
        .or_else(|| ICONS.iter().find(|(n, _)| *n == "music"))
        .map(|(_, b)| *b)?;
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let image = ColorImage::from_rgba_unmultiplied([w, h], rgba.as_raw());
    let handle = ctx.load_texture(format!("webicon:{key}"), image, TextureOptions::LINEAR);
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<HashMap<String, TextureHandle>>(cache_id)
            .insert(key.to_string(), handle.clone());
    });
    Some(handle)
}

/// Paints one web icon into `rect` in `color`.
pub fn paint_icon(ui: &Ui, rect: Rect, name: &str, color: Color32) {
    if let Some(tex) = texture(ui.ctx(), name) {
        ui.painter().image(
            tex.id(),
            rect,
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            color,
        );
    }
}

/// A web icon widget: `ui.add(icon("home").size(18.0).color(c))`.
pub struct WebIcon {
    name: String,
    size: f32,
    color: Color32,
}

/// Like `egui_material3::icon`, but with the web app's icons.
pub fn icon(name: &str) -> WebIcon {
    WebIcon { name: name.to_string(), size: 18.0, color: crate::theme::web::text() }
}

impl WebIcon {
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }
}

impl egui::Widget for WebIcon {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(self.size), Sense::hover());
        paint_icon(ui, rect, &self.name, self.color);
        resp
    }
}
