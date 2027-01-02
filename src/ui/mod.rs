//! Desktop UI shell and shared Material 3 components.

pub mod charts;
pub mod discover;
pub mod artist_edit;
pub mod connect;
pub mod downloads;
pub mod home;
pub mod library;
pub mod now_playing;
pub mod palette;
pub mod podcasts;
pub mod recap_card;
pub mod search;
pub mod settings;
pub mod shortcuts;
pub mod stats;
pub mod icons;
pub mod icons_data;
pub mod similar;
pub mod web_widgets;

use crate::app::{App, CoverState, Route};
use crate::model::*;
use crate::player::QueueItem;
use crate::theme;
use eframe::egui::{self, Align, Color32, ColorImage, Context, CornerRadius, Layout, Margin, RichText, Sense, TextureHandle, TextureOptions, Ui};
use egui_material3::tokens::ColorRole;
use crate::ui::icons::{icon, paint_icon};
use crate::ui::web_widgets::{MaterialButton, MaterialIconButton};
use egui_material3::MaterialProgress;

pub fn m3(ctx: &Context, role: ColorRole) -> Color32 {
    theme::color(ctx, role)
}

// The Downtify mark, flattened from the web `AppLogo.vue` SVG path
// (viewBox 0 0 28 28). It is drawn as vector geometry so it stays sharp at
// any size and follows the active accent colour.
const LOGO_PATH: &[(f32, f32)] = &[
    (9.50, 8.20), (10.40, 8.12), (11.30, 8.06), (12.20, 8.01),
    (13.10, 7.98), (14.00, 7.97), (14.90, 7.98), (15.80, 8.01),
    (16.70, 8.06), (17.60, 8.12), (18.50, 8.20), (18.50, 11.30),
    (21.10, 11.30), (21.21, 11.31), (21.32, 11.33), (21.40, 11.37),
    (21.48, 11.42), (21.54, 11.49), (21.58, 11.56), (21.61, 11.64),
    (21.62, 11.72), (21.62, 11.81), (21.60, 11.90), (21.08, 13.37),
    (20.44, 14.77), (19.71, 16.09), (18.92, 17.32), (18.10, 18.45),
    (17.28, 19.47), (16.49, 20.38), (15.76, 21.16), (15.12, 21.80),
    (14.60, 22.30), (14.47, 22.40), (14.32, 22.47), (14.16, 22.51),
    (14.00, 22.53), (13.84, 22.51), (13.68, 22.47), (13.53, 22.40),
    (13.40, 22.30), (12.88, 21.80), (12.24, 21.16), (11.51, 20.38),
    (10.72, 19.47), (9.90, 18.45), (9.08, 17.32), (8.29, 16.09),
    (7.56, 14.77), (6.92, 13.37), (6.40, 11.90), (6.38, 11.81),
    (6.38, 11.72), (6.39, 11.64), (6.42, 11.56), (6.46, 11.49),
    (6.52, 11.42), (6.60, 11.37), (6.68, 11.33), (6.79, 11.31),
    (6.90, 11.30), (9.50, 11.30),
];

/// Draws the Downtify logo in `rect`, using the current accent colour.
pub fn paint_logo(ui: &Ui, rect: egui::Rect) {
    let accent = theme::web::accent();
    let hole = theme::web::bg();
    let size = rect.width().min(rect.height());
    let radius = size / 2.0;
    let p = ui.painter();
    p.circle_filled(rect.center(), radius, accent);
    let points: Vec<egui::Pos2> = LOGO_PATH
        .iter()
        .map(|(x, y)| rect.min + egui::vec2(x / 28.0 * size, y / 28.0 * size))
        .collect();
    let triangles = triangulate_logo(&points);
    let mut mesh = egui::Mesh::default();
    for point in &points {
        mesh.colored_vertex(*point, hole);
    }
    for [a, b, c] in triangles {
        mesh.add_triangle(a as u32, b as u32, c as u32);
    }
    p.add(egui::Shape::mesh(mesh));
    // A thin edge stroke hides the polygon steps at small sizes.
    let edge = (size / 56.0).clamp(0.4, 0.9);
    p.add(egui::Shape::closed_line(points, egui::Stroke::new(edge, hole)));
}

fn logo_cross(a: egui::Pos2, b: egui::Pos2, c: egui::Pos2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn point_in_triangle(pt: egui::Pos2, a: egui::Pos2, b: egui::Pos2, c: egui::Pos2, positive: bool) -> bool {
    let c1 = logo_cross(a, b, pt);
    let c2 = logo_cross(b, c, pt);
    let c3 = logo_cross(c, a, pt);
    if positive {
        c1 >= -1e-4 && c2 >= -1e-4 && c3 >= -1e-4
    } else {
        c1 <= 1e-4 && c2 <= 1e-4 && c3 <= 1e-4
    }
}

/// Ear-clipping triangulation for the simple concave logo outline.
fn triangulate_logo(points: &[egui::Pos2]) -> Vec<[usize; 3]> {
    let mut out = Vec::new();
    let n = points.len();
    if n < 3 {
        return out;
    }
    let area: f32 = (0..n)
        .map(|i| {
            let a = points[i];
            let b = points[(i + 1) % n];
            a.x * b.y - b.x * a.y
        })
        .sum();
    let positive = area > 0.0;
    let mut idx: Vec<usize> = (0..n).collect();
    let mut guard = 0;
    while idx.len() > 3 && guard < 512 {
        guard += 1;
        let len = idx.len();
        let mut clipped = false;
        for i in 0..len {
            let i0 = idx[(i + len - 1) % len];
            let i1 = idx[i];
            let i2 = idx[(i + 1) % len];
            let (a, b, c) = (points[i0], points[i1], points[i2]);
            let convex = if positive { logo_cross(a, b, c) > 1e-5 } else { logo_cross(a, b, c) < -1e-5 };
            if !convex {
                continue;
            }
            let blocked = idx.iter().any(|&j| {
                j != i0 && j != i1 && j != i2 && point_in_triangle(points[j], a, b, c, positive)
            });
            if !blocked {
                out.push([i0, i1, i2]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// Paints the web-style radial accent glow in a card: strongest in the top
/// left or top right corner, fading to transparent. Corner masks keep the
/// rounded card corners free of the tint.
pub fn paint_card_glow(ui: &Ui, rect: egui::Rect, radius: f32, top_right: bool) {
    let accent = theme::web::accent();
    let (cx, cy) = if top_right {
        (rect.right(), rect.top())
    } else {
        (rect.left(), rect.top())
    };
    let rx = (rect.width() * 1.2).max(1.0);
    let ry = (rect.height() * if top_right { 1.2 } else { 1.4 }).max(1.0);
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let cols = 14usize;
    let rows = 20usize;
    let mut mesh = egui::Mesh::default();
    for iy in 0..=rows {
        let y = rect.top() + rect.height() * iy as f32 / rows as f32;
        // Keep the mesh inside the rounded card shape so the corner shadows
        // stay round and are not cut off by a square mask.
        let edge = (y - rect.top()).min(rect.bottom() - y);
        let inset = if r > 0.5 && edge < r {
            let dy = r - edge;
            r - (r * r - dy * dy).max(0.0).sqrt()
        } else {
            0.0
        };
        let x0 = rect.left() + inset;
        let x1 = rect.right() - inset;
        for ix in 0..=cols {
            let x = x0 + (x1 - x0) * ix as f32 / cols as f32;
            let dx = (x - cx) / rx;
            let dy = (y - cy) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            let t = (1.0 - d / 0.7).clamp(0.0, 1.0);
            let alpha = (255.0 * 0.26 * t).round() as u8;
            mesh.colored_vertex(
                egui::pos2(x, y),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha),
            );
        }
    }
    let stride = (cols + 1) as u32;
    for iy in 0..rows as u32 {
        for ix in 0..cols as u32 {
            let a = iy * stride + ix;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            mesh.add_triangle(a, b, d);
            mesh.add_triangle(a, d, c);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Height of one virtualised song row (48 px cover + margins + row gap).
pub const TRACK_ROW_HEIGHT: f32 = 64.0;

/// Shortens text with an ellipsis so it fits `max_w`, using the real font width.
fn fit_text_width(ui: &Ui, text: &str, font: &egui::FontId, max_w: f32) -> String {
    let full = ui.painter().layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    if full.size().x <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate: String = chars[..mid].iter().collect::<String>() + "…";
        let galley = ui.painter().layout_no_wrap(candidate, font.clone(), Color32::WHITE);
        if galley.size().x <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        "…".to_string()
    } else {
        chars[..lo].iter().collect::<String>().trim_end().to_string() + "…"
    }
}

/// Cover key for an artist photo/banner URL from the server. Server files
/// get the server base URL and their version query; external URLs stay as is.
pub fn artist_asset_key(base_url: Option<&str>, path: &str, version: Option<i64>) -> Option<String> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    if path.starts_with("http://") || path.starts_with("https://") {
        return Some(format!("url:{path}"));
    }
    let base = base_url?.trim_end_matches('/');
    let encoded = path
        .trim_start_matches('/')
        .split('/')
        .map(crate::model::encode_component)
        .collect::<Vec<_>>()
        .join("/");
    let mut url = format!("{base}/{encoded}");
    if let Some(v) = version {
        url.push_str(&format!("?v={v}"));
    }
    Some(format!("authurl:{url}"))
}

/// Center-crop a texture to fill a rectangle with any aspect ratio.
fn fill_uv(tex_size: egui::Vec2, target: egui::Vec2) -> egui::Rect {
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 || target.x <= 0.0 || target.y <= 0.0 {
        return egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    }
    let tex_aspect = tex_size.x / tex_size.y;
    let target_aspect = target.x / target.y;
    let (w, h) = if tex_aspect > target_aspect {
        ((target_aspect / tex_aspect).clamp(0.0, 1.0), 1.0)
    } else {
        (1.0, (tex_aspect / target_aspect).clamp(0.0, 1.0))
    };
    egui::Rect::from_min_size(egui::pos2((1.0 - w) * 0.5, (1.0 - h) * 0.5), egui::vec2(w, h))
}

/// A rounded image that fills a rectangle (for artist banners).
pub fn cover_rect(app: &mut App, ui: &mut Ui, key: Option<&str>, size: egui::Vec2, corner: u8) -> egui::Rect {
    let ctx = ui.ctx().clone();
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if let Some(k) = key {
        let sized = sized_cover_key(k, size.x.max(size.y));
        app.ensure_cover(&ctx, &sized, size.x.max(size.y));
        if let Some(tex) = app.cover_texture(&sized).cloned() {
            let uv = fill_uv(tex.size_vec2(), size);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
            );
            child.add(
                egui::Image::new(egui::load::SizedTexture::new(tex.id(), rect.size()))
                    .uv(uv)
                    .corner_radius(corner),
            );
            return rect;
        }
    }
    ui.painter().rect_filled(rect, CornerRadius::same(corner), m3(ui.ctx(), ColorRole::PrimaryContainer));
    rect
}

/// Paints a cover image that fills an existing rectangle, with optional
/// vertical focus (0.0 = top, 0.5 = center, 1.0 = bottom) and rounded corners.
pub fn paint_cover_fill(
    app: &mut App,
    ui: &mut Ui,
    key: &str,
    rect: egui::Rect,
    corner: u8,
    focus_y: f32,
) {
    let ctx = ui.ctx().clone();
    let size = rect.size();
    let sized = sized_cover_key(key, size.x.max(size.y));
    app.ensure_cover(&ctx, &sized, size.x.max(size.y));
    let Some(tex) = app.cover_texture(&sized).cloned() else {
        return;
    };
    let mut uv = fill_uv(tex.size_vec2(), size);
    let spare = (1.0 - uv.height()).max(0.0);
    let top = spare * focus_y.clamp(0.0, 1.0);
    uv = egui::Rect::from_min_size(egui::pos2(uv.left(), top), uv.size());
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
    );
    child.add(
        egui::Image::new(egui::load::SizedTexture::new(tex.id(), rect.size()))
            .uv(uv)
            .corner_radius(corner),
    );
}

/// Paints a loading skeleton on a rectangle. The pulse uses the same rounded
/// shape as the content, so no sheen band can spill past circles or cards.
pub fn paint_skeleton(ui: &Ui, rect: egui::Rect, corner: u8) {
    let ctx = ui.ctx();
    let t = ctx.input(|i| i.time) as f32;
    let phase = (t % 1.6) / 1.6;
    let wave = (-(phase * std::f32::consts::TAU).cos() * 0.5 + 0.5).clamp(0.0, 1.0);
    let base = theme::web::surface2();
    let c = theme::web::text();
    let mix = 0.035 + wave * 0.065;
    let color = Color32::from_rgb(
        (base.r() as f32 + (c.r() as f32 - base.r() as f32) * mix).round() as u8,
        (base.g() as f32 + (c.g() as f32 - base.g() as f32) * mix).round() as u8,
        (base.b() as f32 + (c.b() as f32 - base.b() as f32) * mix).round() as u8,
    );
    ui.painter()
        .rect_filled(rect, CornerRadius::same(corner), color);
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
}

/// Allocates a skeleton block of `size`.
pub fn skeleton_rect(ui: &mut Ui, size: egui::Vec2, corner: u8) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    paint_skeleton(ui, rect, corner);
    rect
}

/// Placeholder rows that match the shape of a song table while it loads.
pub fn skeleton_track_rows(ui: &mut Ui, count: usize) {
    let width = ui.available_width();
    for _ in 0..count {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 64.0), Sense::hover());
        let left = rect.left();
        let num = egui::Rect::from_min_size(
            egui::pos2(left + 24.0, rect.center().y - 6.0),
            egui::vec2(16.0, 12.0),
        );
        paint_skeleton(ui, num, 4);
        let cover = egui::Rect::from_min_size(
            egui::pos2(left + 54.0, rect.center().y - 20.0),
            egui::vec2(40.0, 40.0),
        );
        paint_skeleton(ui, cover, 6);
        let title_w = (rect.width() * 0.34).clamp(120.0, 360.0);
        let t1 = egui::Rect::from_min_size(
            egui::pos2(left + 106.0, rect.center().y - 15.0),
            egui::vec2(title_w, 13.0),
        );
        paint_skeleton(ui, t1, 4);
        let sub_w = (rect.width() * 0.22).clamp(80.0, 240.0);
        let t2 = egui::Rect::from_min_size(
            egui::pos2(left + 106.0, rect.center().y + 4.0),
            egui::vec2(sub_w, 11.0),
        );
        paint_skeleton(ui, t2, 4);
        let time = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 150.0, rect.center().y - 5.5),
            egui::vec2(32.0, 11.0),
        );
        paint_skeleton(ui, time, 4);
        let download = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 104.0, rect.center().y - 8.0),
            egui::vec2(16.0, 16.0),
        );
        paint_skeleton(ui, download, 4);
        let dot = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 52.0, rect.center().y - 8.0),
            egui::vec2(16.0, 16.0),
        );
        paint_skeleton(ui, dot, 255);
    }
}

/// Placeholder media cards in a responsive grid (covers, albums, shows, artists).
pub fn skeleton_card_grid(ui: &mut Ui, count: usize, min_width: f32, cover_height: f32, round: bool, label_lines: usize) {
    let avail = ui.available_width().max(1.0);
    let gap = 20.0f32;
    let cols = (((avail + gap) / (min_width + gap)).floor() as usize).max(1);
    let w = ((avail - gap * (cols.saturating_sub(1)) as f32) / cols as f32).max(40.0);
    let ch = if (cover_height - min_width).abs() < 0.5 { w } else { cover_height };
    let rows = (count + cols - 1) / cols;
    for row in 0..rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for col in 0..cols {
                if row * cols + col >= count {
                    break;
                }
                ui.vertical(|ui| {
                    ui.set_width(w);
                    skeleton_rect(ui, egui::vec2(w, ch), if round { 255 } else { 12 });
                    ui.add_space(8.0);
                    for line in 0..label_lines.max(1) {
                        let lw = if line == 0 { w * 0.64 } else { w * 0.42 };
                        let lh = if line == 0 { 13.0 } else { 11.0 };
                        if round {
                            ui.allocate_ui_with_layout(
                                egui::vec2(w, lh),
                                Layout::centered_and_justified(egui::Direction::TopDown),
                                |ui| {
                                    skeleton_rect(ui, egui::vec2(lw, lh), 4);
                                },
                            );
                        } else {
                            skeleton_rect(ui, egui::vec2(lw, lh), 4);
                        }
                        if line + 1 < label_lines {
                            ui.add_space(5.0);
                        }
                    }
                });
            }
        });
        if row + 1 < rows {
            ui.add_space(28.0);
        }
    }
}

/// A rounded cover image, or a tonal placeholder with a Material Symbol.
pub fn cover_image(app: &mut App, ui: &mut Ui, key: Option<&str>, size: f32, corner: u8) -> egui::Rect {
    cover_image_icon(app, ui, key, size, corner, "music_note")
}

/// Like [`cover_image`], with a chosen placeholder symbol (for example `person` for artists).
/// The cover or placeholder always takes exactly `size` by `size`, so the gap
/// before the text stays the same while art is loading or missing.
pub fn cover_image_icon(app: &mut App, ui: &mut Ui, key: Option<&str>, size: f32, corner: u8, placeholder: &str) -> egui::Rect {
    let ctx = ui.ctx().clone();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    if size >= 80.0 {
        ui.painter().add(egui::Shape::Rect(
            crate::theme::web::shadow_cover().as_shape(rect, CornerRadius::same(corner)),
        ));
    }
    if key == Some("liked") {
        let tex = liked_cover_texture(app, &ctx);
        draw_square_cover(ui, rect, &tex, corner);
        let glyph = (size * 0.4).max(14.0);
        let inner = egui::Rect::from_center_size(rect.center(), egui::vec2(glyph, glyph));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
        );
        child.add(
            icon("favorite")
                .size(glyph)
                .color(Color32::from_rgba_unmultiplied(255, 255, 255, 230)),
        );
        return rect;
    }
    if let Some(mosaic) = key.and_then(|k| k.strip_prefix("mosaic:")) {
        let parts: Vec<&str> = mosaic.split('|').filter(|p| !p.is_empty()).take(4).collect();
        if !parts.is_empty() {
            draw_cover_mosaic(app, ui, &ctx, rect, &parts, size, corner);
            return rect;
        }
    }
    let texture = key.and_then(|k| {
        let sized = sized_cover_key(k, size);
        app.ensure_cover(&ctx, &sized, size);
        app.cover_texture(&sized).cloned()
    });
    if let Some(tex) = texture {
        draw_square_cover(ui, rect, &tex, corner);
        return rect;
    }
    let bg = m3(ui.ctx(), ColorRole::PrimaryContainer);
    let fg = m3(ui.ctx(), ColorRole::OnPrimaryContainer);
    ui.painter().rect_filled(rect, CornerRadius::same(corner), bg);
    let glyph = (size * 0.45).max(16.0);
    let inner = egui::Rect::from_center_size(rect.center(), egui::vec2(glyph, glyph));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
    );
    child.add(icon(placeholder).size(glyph).color(fg));
    rect
}

/// The web app's liked songs cover: a purple-to-blue diagonal gradient.
fn liked_cover_texture(app: &mut App, ctx: &Context) -> TextureHandle {
    if let Some(tex) = &app.liked_cover_tex {
        return tex.clone();
    }
    const N: usize = 64;
    let start = [122.0f32, 65.0, 175.0];
    let end = [40.0f32, 141.0, 212.0];
    let mut pixels = Vec::with_capacity(N * N * 3);
    for y in 0..N {
        for x in 0..N {
            let t = (x + y) as f32 / (2.0 * (N - 1) as f32);
            for c in 0..3 {
                let v = start[c] + (end[c] - start[c]) * t;
                pixels.push(v.round() as u8);
            }
        }
    }
    let image = ColorImage::from_rgb([N, N], &pixels);
    let tex = ctx.load_texture("liked-songs-cover", image, TextureOptions::LINEAR);
    app.liked_cover_tex = Some(tex.clone());
    tex
}

/// Center-crop a texture to fill a square instead of squishing it.
fn square_uv(tex_size: egui::Vec2) -> egui::Rect {
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 {
        return egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    }
    let aspect = tex_size.x / tex_size.y;
    let (w, h) = if aspect > 1.0 { (1.0 / aspect, 1.0) } else { (1.0, aspect) };
    egui::Rect::from_min_size(egui::pos2((1.0 - w) * 0.5, (1.0 - h) * 0.5), egui::vec2(w, h))
}

fn draw_cover_tile(ui: &mut Ui, rect: egui::Rect, tex: Option<&egui::TextureHandle>, corner: u8) {
    if rect.width() >= 80.0 {
        ui.painter().add(egui::Shape::Rect(
            crate::theme::web::shadow_cover().as_shape(rect, CornerRadius::same(corner)),
        ));
    }
    if let Some(tex) = tex {
        let uv = square_uv(tex.size_vec2());
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
        );
        child.add(
            egui::Image::new(egui::load::SizedTexture::new(tex.id(), rect.size()))
                .uv(uv)
                .corner_radius(corner),
        );
    } else {
        let bg = m3(ui.ctx(), ColorRole::PrimaryContainer);
        ui.painter().rect_filled(rect, CornerRadius::same(corner), bg);
    }
}

fn draw_square_cover(ui: &mut Ui, rect: egui::Rect, tex: &egui::TextureHandle, corner: u8) {
    if rect.width() >= 80.0 {
        ui.painter().add(egui::Shape::Rect(
            crate::theme::web::shadow_cover().as_shape(rect, CornerRadius::same(corner)),
        ));
    }
    let uv = square_uv(tex.size_vec2());
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
    );
    child.add(
        egui::Image::new(egui::load::SizedTexture::new(tex.id(), rect.size()))
            .uv(uv)
            .corner_radius(corner),
    );
}

/// Draws the web playlist placeholder art: up to four song covers in a grid.
/// Two songs sit side by side, three use a tall left tile and two stacked
/// right tiles, four use a 2 x 2 grid.
fn draw_cover_mosaic(
    app: &mut App,
    ui: &mut Ui,
    ctx: &Context,
    rect: egui::Rect,
    parts: &[&str],
    size: f32,
    corner: u8,
) {
    let half = size * 0.5;
    let gap = (size * 0.015).clamp(1.0, 3.0);
    let tile_size = (half - gap).max(4.0);
    let c = corner as u8;
    let rects: Vec<(egui::Rect, u8)> = match parts.len() {
        1 => vec![(rect, c)],
        2 => vec![
            (egui::Rect::from_min_size(rect.min, egui::vec2(half - gap * 0.5, size)), c),
            (egui::Rect::from_min_size(egui::pos2(rect.center().x + gap * 0.5, rect.min.y), egui::vec2(half - gap * 0.5, size)), c),
        ],
        3 => vec![
            (egui::Rect::from_min_size(rect.min, egui::vec2(half - gap * 0.5, size)), c),
            (egui::Rect::from_min_size(egui::pos2(rect.center().x + gap * 0.5, rect.min.y), egui::vec2(half - gap * 0.5, half - gap * 0.5)), c),
            (egui::Rect::from_min_size(egui::pos2(rect.center().x + gap * 0.5, rect.center().y + gap * 0.5), egui::vec2(half - gap * 0.5, half - gap * 0.5)), c),
        ],
        _ => vec![
            (egui::Rect::from_min_size(rect.min, egui::vec2(half - gap * 0.5, half - gap * 0.5)), c),
            (egui::Rect::from_min_size(egui::pos2(rect.center().x + gap * 0.5, rect.min.y), egui::vec2(half - gap * 0.5, half - gap * 0.5)), c),
            (egui::Rect::from_min_size(egui::pos2(rect.min.x, rect.center().y + gap * 0.5), egui::vec2(half - gap * 0.5, half - gap * 0.5)), c),
            (egui::Rect::from_min_size(egui::pos2(rect.center().x + gap * 0.5, rect.center().y + gap * 0.5), egui::vec2(half - gap * 0.5, half - gap * 0.5)), c),
        ],
    };
    for (part, (tile_rect, tile_corner)) in parts.iter().zip(rects.iter()) {
        let sized = sized_cover_key(part, tile_size);
        app.ensure_cover(ctx, &sized, tile_size);
        let tex = app.cover_texture(&sized).cloned();
        draw_cover_tile(ui, *tile_rect, tex.as_ref(), *tile_corner);
    }
}

pub fn track_cover_key(track: &Track) -> Option<String> {
    let url = track.cover_url.trim();
    let youtube_thumb = url.contains("i.ytimg.com") || url.contains("img.youtube.com");
    if !url.is_empty()
        && (!track.has_cover || track.id.starts_with("remote:") || youtube_thumb)
    {
        return Some(format!("url:{url}"));
    }
    track.has_cover.then(|| format!("track:{}", track.id))
}

/// Cover textures are cached per size bucket: 150 px for small rows, 300 px for cards,
/// and the original full-size picture for large views (playlist hero, Now Playing).
pub fn sized_cover_key(key: &str, size: f32) -> String {
    if key.starts_with("url:") || key.starts_with("authurl:") || key.starts_with("mosaic:") {
        return key.to_string();
    }
    let bucket = if size <= 64.0 {
        "150"
    } else if size <= 120.0 {
        "300"
    } else {
        "full"
    };
    format!("{key}@{bucket}")
}

/// What the three-dot menu on a song row can do.
enum TrackMenuAction {
    Play,
    PlayNext,
    AddToQueue,
    ToggleLike,
    GoToAlbum,
    GoToArtist,
    Similar,
    DownloadLocal,
    DownloadServer,
}

/// The items shared by the three-dot menu and the right-click menu on a song row.
fn track_menu_ui(ui: &mut Ui, track: &Track, liked: bool, action: &mut Option<TrackMenuAction>) {
    ui.set_min_width(196.0);
    let item_color = theme::web::text2();
    let mut item = |ui: &mut Ui, label: &str, ic: &str| -> bool {
        ui.add(MaterialButton::text(label).leading_icon(ic).text_color(item_color)).clicked()
    };
    if item(ui, "Play", "play_arrow") {
        *action = Some(TrackMenuAction::Play);
        ui.close();
    }
    if item(ui, "Play next", "skip_next") {
        *action = Some(TrackMenuAction::PlayNext);
        ui.close();
    }
    if item(ui, "Add to queue", "add_to_queue") {
        *action = Some(TrackMenuAction::AddToQueue);
        ui.close();
    }
    if !track.id.starts_with("local:") && item(ui, "Download locally", "download") {
        *action = Some(TrackMenuAction::DownloadLocal);
        ui.close();
    }
    if track.id.starts_with("remote:") && item(ui, "Download to Downtify", "download") {
        *action = Some(TrackMenuAction::DownloadServer);
        ui.close();
    }
    ui.separator();
    if !track.album_id.is_empty() && item(ui, "Go to album", "album") {
        *action = Some(TrackMenuAction::GoToAlbum);
        ui.close();
    }
    if !track.display_artist().trim().is_empty() && item(ui, "Go to artist", "person") {
        *action = Some(TrackMenuAction::GoToArtist);
        ui.close();
    }
    if !track.display_artist().is_empty() && !track.display_title().is_empty() && item(ui, "Find similar", "auto_awesome") {
        *action = Some(TrackMenuAction::Similar);
        ui.close();
    }
    ui.separator();
    let like_label = if liked { "Remove from liked" } else { "Add to liked" };
    let like_icon = if liked { "favorite" } else { "favorite_border" };
    if item(ui, like_label, like_icon) {
        *action = Some(TrackMenuAction::ToggleLike);
        ui.close();
    }
}

/// A song row in the web TrackList style: flat, 56 px high, hover fill, equalizer bars when playing.
/// A click on the row plays it; the heart toggles the like; the three-dot button and a
/// right-click both open the same menu.
pub fn track_row(
    app: &mut App,
    ui: &mut Ui,
    track: &Track,
    context: &PlaybackContext,
    show_album: bool,
    compact: bool,
    index: usize,
) {
    let current = app.player.current().map(|it| it.track.id == track.id).unwrap_or(false);
    let liked = app.liked(&track.id);
    let local_only = App::is_local_only(track);
    let has_local = app.has_local(track);
    let unavailable = !app.track_available(track);
    let searching = app.is_youtube_searching(&track.id);
    let remote_track = track.id.starts_with("remote:");
    let server_pending = remote_track && app.server_track_pending.contains(&track.id);
    let server_queued = remote_track && app.server_track_queued.contains(&track.id);
    let show_server_download = remote_track && !app.server_offline && !server_pending && !server_queued;
    let searchable = unavailable && !local_only && !track.id.starts_with("local:");
    let mut action: Option<TrackMenuAction> = None;
    let mut row_clicked = false;
    let want_album_column = show_album && app.store.settings.show_album_column;
    let want_format_column = app.store.settings.show_format_column;

    egui::Frame::new()
        .fill(Color32::TRANSPARENT)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let content_rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), 56.0));
            let row_rect = egui::Rect::from_min_size(
                egui::pos2(content_rect.left() - 14.0, content_rect.top()),
                egui::vec2(content_rect.width() + 28.0, 56.0),
            );
            let cols = track_columns(content_rect.width(), compact, want_album_column, want_format_column);
            let row_resp = ui.interact(row_rect, ui.id().with(("track-row", &track.id)), Sense::click());
            if current || row_resp.hovered() {
                ui.painter().rect_filled(row_rect, CornerRadius::same(10), theme::web::surface());
            }
            if row_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if row_resp.clicked() && (!unavailable || searchable) && !searching {
                row_clicked = true;
            }
            row_resp.context_menu(|ui| track_menu_ui(ui, track, liked, &mut action));
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(content_rect),
                |ui| {
                    ui.set_width(content_rect.width());
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        if !compact {
                            ui.allocate_ui_with_layout(
                                egui::vec2(28.0, 56.0),
                                Layout::centered_and_justified(egui::Direction::LeftToRight),
                                |ui| {
                                    if searching {
                                        ui.add(MaterialProgress::circular().indeterminate(true).size(egui::vec2(14.0, 14.0)));
                                    } else if current && !unavailable {
                                        eq_bars(ui, 14.0, app.player.playing && !app.player.buffering);
                                    } else if unavailable && searchable {
                                        if row_resp.hovered() {
                                            ui.add(icon("search").size(15.0).color(theme::web::text2()));
                                        } else {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new((index + 1).to_string())
                                                        .size(12.5)
                                                        .color(theme::web::faint()),
                                                )
                                                .selectable(false),
                                            );
                                        }
                                    } else if row_resp.hovered() {
                                        ui.add(icon("play_arrow").size(15.0).color(theme::web::text2()));
                                    } else {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new((index + 1).to_string())
                                                    .size(12.5)
                                                    .color(theme::web::faint()),
                                            )
                                            .selectable(false),
                                        );
                                    }
                                },
                            );
                        }
                        let key = app.cover_key_for_track(track);
                        cover_image(app, ui, key.as_deref(), 40.0, 6);
                        let text_w = cols.title.max(60.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(text_w, 56.0),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.set_width(text_w);
                                ui.add_space(8.0);
                                ui.spacing_mut().item_spacing.y = 1.0;
                                let title_color = if unavailable {
                                    theme::web::faint()
                                } else if current {
                                    theme::web::accent()
                                } else {
                                    theme::web::text()
                                };
                                ui.add(
                                    egui::Label::new(RichText::new(track.display_title()).size(14.0).strong().color(title_color))
                                        .truncate()
                                        .selectable(false),
                                );
                                let sub = track.display_artist();
                                // Loading, offline rows and local-only songs get a badge.
                                let accent_fg = theme::web::accent_hi();
                                let accent_bg = theme::web::alpha(theme::web::accent(), 28);
                                let warn_fg = theme::web::warning();
                                let warn_bg = theme::web::alpha(warn_fg, 26);
                                let downloading = app.is_local_downloading(&track.id);
                                let badge: Option<(&str, Color32, Color32)> = if searching {
                                    Some(("Searching…", accent_fg, accent_bg))
                                } else if downloading {
                                    Some(("Downloading…", accent_fg, accent_bg))
                                } else if server_pending {
                                    Some(("Queueing on server…", accent_fg, accent_bg))
                                } else if server_queued {
                                    Some(("Queued on server", accent_fg, accent_bg))
                                } else if remote_track && app.server_offline {
                                    if has_local {
                                        Some(("Local", theme::web::text2(), theme::web::surface2()))
                                    } else {
                                        Some(("On-demand", accent_fg, accent_bg))
                                    }
                                } else if remote_track {
                                    if has_local {
                                        Some(("Local · not on server", warn_fg, warn_bg))
                                    } else {
                                        Some(("Not on server", warn_fg, warn_bg))
                                    }
                                } else if local_only {
                                    Some(("Local only", theme::web::text2(), theme::web::raised()))
                                } else if has_local {
                                    Some(("Local", theme::web::text2(), theme::web::surface2()))
                                } else if unavailable {
                                    if app.track_search_failed(&track.id) {
                                        Some((
                                            "Unavailable",
                                            theme::web::danger(),
                                            theme::web::alpha(theme::web::danger(), 24),
                                        ))
                                    } else {
                                        Some(("Unknown", theme::web::muted(), theme::web::surface2()))
                                    }
                                } else if app.server_offline {
                                    if app.track_has_youtube_fallback(track) || track.id.starts_with("remote:") {
                                        Some(("On-demand", accent_fg, accent_bg))
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                };
                                let badge_font = crate::theme::semibold(10.5);
                                let badge_galley = badge.map(|(label, fg, _)| {
                                    ui.painter().layout_no_wrap(label.to_string(), badge_font.clone(), fg)
                                });
                                let badge_w = badge_galley.as_ref().map(|g| g.size().x + 12.0).unwrap_or(0.0);
                                let sub_max = (text_w - if badge.is_some() { badge_w + 6.0 } else { 0.0 }).max(10.0);
                                let sub_font = egui::FontId::proportional(12.0);
                                let sub_text = if sub.is_empty() {
                                    String::new()
                                } else {
                                    fit_text_width(ui, &sub, &sub_font, sub_max)
                                };
                                let sub_galley = ui.painter().layout_no_wrap(sub_text, sub_font, theme::web::muted());
                                let (sub_rect, _) = ui.allocate_exact_size(egui::vec2(text_w, 16.0), Sense::hover());
                                let sy = sub_rect.center().y - sub_galley.size().y / 2.0;
                                let sub_w = sub_galley.size().x;
                                ui.painter().galley(egui::pos2(sub_rect.left(), sy), sub_galley, theme::web::muted());
                                if let (Some((_, fg, bg)), Some(g)) = (badge, badge_galley) {
                                    let bw = g.size().x + 12.0;
                                    let gap = if sub_w > 0.0 { 6.0 } else { 0.0 };
                                    let bx = (sub_rect.left() + sub_w + gap)
                                        .min((sub_rect.right() - bw).max(sub_rect.left()));
                                    let rect = egui::Rect::from_min_size(
                                        egui::pos2(bx, sub_rect.center().y - 8.5),
                                        egui::vec2(bw, 17.0),
                                    );
                                    ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
                                    ui.painter().galley(
                                        egui::pos2(rect.center().x - g.size().x / 2.0, rect.center().y - g.size().y / 2.0),
                                        g,
                                        fg,
                                    );
                                }
                            },
                        );
                        if cols.show_album {
                            ui.allocate_ui_with_layout(
                                egui::vec2(cols.album, 56.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_width(cols.album);
                                    if !track.album.is_empty() {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(track.album.clone())
                                                    .size(13.0)
                                                    .color(theme::web::muted()),
                                            )
                                            .truncate()
                                            .selectable(false),
                                        );
                                    }
                                },
                            );
                        }
                        if cols.show_format {
                            let (cell, _) = ui.allocate_exact_size(egui::vec2(cols.format, 56.0), Sense::hover());
                            let fmt = track.display_format();
                            if !fmt.is_empty() {
                                let font = crate::theme::semibold(11.0);
                                let galley = ui.painter().layout_no_wrap(fmt, font, theme::web::muted());
                                let bw = (galley.size().x + 14.0).min(cell.width());
                                let bh = 22.0;
                                let badge = egui::Rect::from_min_size(
                                    egui::pos2(cell.left(), cell.center().y - bh / 2.0),
                                    egui::vec2(bw, bh),
                                );
                                ui.painter().rect_stroke(
                                    badge,
                                    CornerRadius::same(5),
                                    egui::Stroke::new(1.0, theme::web::line3()),
                                    egui::StrokeKind::Inside,
                                );
                                ui.painter().galley(
                                    egui::pos2(
                                        badge.center().x - galley.size().x / 2.0,
                                        badge.center().y - galley.size().y / 2.0,
                                    ),
                                    galley,
                                    theme::web::muted(),
                                );
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let more_resp = ui
                                .add(MaterialIconButton::standard("more_vert").label("More actions").icon_color(theme::web::muted()));
                            egui::Popup::menu(&more_resp).show(|ui| track_menu_ui(ui, track, liked, &mut action));
                            let heart_tip = if liked { "Remove from liked songs" } else { "Add to liked songs" };
                            let heart_color = if liked { theme::web::accent() } else { theme::web::muted() };
                            if ui
                                .add(MaterialIconButton::standard("favorite").label(heart_tip).icon_color(heart_color))
                                .clicked()
                            {
                                action = Some(TrackMenuAction::ToggleLike);
                            }
                            if !compact {
                                ui.add_space(4.0);
                                let (dur_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(42.0, 40.0),
                                    egui::Sense::hover(),
                                );
                                let mut dur_ui = ui.new_child(
                                    egui::UiBuilder::new()
                                        .max_rect(dur_rect)
                                        .layout(Layout::right_to_left(Align::Center)),
                                );
                                dur_ui.add(
                                    egui::Label::new(
                                        RichText::new(format_duration(track.duration))
                                            .size(12.0)
                                            .color(theme::web::muted()),
                                    )
                                    .selectable(false),
                                );
                                ui.add_space(2.0);
                            }
                            if show_server_download {
                                let tip = "Download to the Downtify server";
                                if ui
                                    .add(MaterialIconButton::standard("download").label(tip).icon_color(theme::web::accent()))
                                    .clicked()
                                {
                                    action = Some(TrackMenuAction::DownloadServer);
                                }
                            }
                        });
                    });
                },
            );
            if unavailable && !row_resp.hovered() && !searching {
                let dim = if theme::web::is_light() {
                    theme::web::alpha(theme::web::bg(), 150)
                } else {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 110)
                };
                ui.painter().rect_filled(row_rect, CornerRadius::same(10), dim);
            }
        });

    if row_clicked {
        if unavailable {
            app.search_unavailable_track(ui.ctx(), context, track);
        } else {
            app.play_context(ui.ctx(), context, Some(&track.id), false);
        }
    }
    match action {
        Some(TrackMenuAction::Play) => {
            if unavailable && searchable {
                app.search_unavailable_track(ui.ctx(), context, track);
            } else if unavailable {
                app.toast("This song is not saved on this computer and the server is offline.");
            } else {
                app.play_context(ui.ctx(), context, Some(&track.id), false);
            }
        }
        Some(TrackMenuAction::PlayNext) => {
            let title = track.display_title();
            app.play_next_track(track.clone());
            app.toast(format!("Playing {title} next"));
        }
        Some(TrackMenuAction::AddToQueue) => {
            let title = track.display_title();
            app.add_to_queue_track(track.clone());
            app.toast(format!("Added {title} to the queue"));
        }
        Some(TrackMenuAction::DownloadLocal) => app.queue_local_track_download(ui.ctx(), track.clone()),
        Some(TrackMenuAction::DownloadServer) => app.queue_track_on_server(ui.ctx(), context, track),
        Some(TrackMenuAction::ToggleLike) => app.toggle_like(ui.ctx(), &track.id),
        Some(TrackMenuAction::GoToAlbum) => app.push(Route::Album(track.album_id.clone())),
        Some(TrackMenuAction::GoToArtist) => {
            if !track.artist_id.is_empty() {
                app.push(Route::Artist(track.artist_id.clone()));
            } else {
                app.open_remote_artist(ui.ctx(), &track.display_artist());
            }
        }
        Some(TrackMenuAction::Similar) => app.open_similar(ui.ctx(), track.display_artist(), track.display_title()),
        None => {}
    }
}

/// Animated three-bar playing indicator, like the web EqBars.
pub fn eq_bars(ui: &mut Ui, size: f32, playing: bool) {
    let bar_w = (size * 0.24).max(2.0);
    let gap = (size - bar_w * 3.0).max(1.0) / 2.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size.max(bar_w * 3.0 + gap * 2.0), size), Sense::hover());
    let t = ui.ctx().input(|i| i.time) as f32;
    if playing {
        ui.ctx().request_repaint();
    }
    for n in 0..3 {
        let frac = if playing {
            let phase = t * 8.0 + n as f32 * 1.9;
            0.32 + 0.68 * (0.5 + 0.5 * phase.sin())
        } else {
            0.32
        };
        let h = (size * frac).max(bar_w);
        let x = rect.left() + n as f32 * (bar_w + gap);
        let bar = egui::Rect::from_min_max(
            egui::pos2(x, rect.bottom() - h),
            egui::pos2(x + bar_w, rect.bottom()),
        );
        ui.painter().rect_filled(bar, 1.0, theme::web::accent());
    }
}

/// Column widths for a song table row and its header, so they stay aligned.
pub struct TrackColumns {
    pub title: f32,
    pub album: f32,
    pub format: f32,
    pub right: f32,
    pub show_album: bool,
    pub show_format: bool,
}

fn track_columns(total_w: f32, compact: bool, want_album: bool, want_format: bool) -> TrackColumns {
    let right = if compact { 76.0 } else { 184.0 };
    let base_fixed = if compact { 0.0 } else { 28.0 + 40.0 };
    let mut show_album = want_album && !compact;
    let mut show_format = want_format && !compact;
    loop {
        let album = if show_album { (total_w * 0.22).clamp(110.0, 190.0) } else { 0.0 };
        let format = if show_format { 56.0 } else { 0.0 };
        let gaps = if compact {
            12.0
        } else {
            12.0 * (3.0 + f32::from(show_album) + f32::from(show_format))
        };
        let title = (total_w - base_fixed - right - album - format - gaps).max(0.0);
        if title < 150.0 && show_album {
            show_album = false;
            continue;
        }
        if title < 110.0 && show_format {
            show_format = false;
            continue;
        }
        return TrackColumns {
            title,
            album,
            format,
            right,
            show_album,
            show_format,
        };
    }
}

/// Column titles above a song table, matching the web TrackList.
pub fn track_table_header(ui: &mut Ui, show_album: bool, show_format: bool) {
    use crate::theme::web as t;
    egui::Frame::new()
        .inner_margin(Margin::symmetric(14, 0))
        .show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            let cols = track_columns(w, false, show_album, show_format);
            ui.allocate_ui_with_layout(
                egui::vec2(w, 34.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let font = egui::FontId::proportional(11.0);
                    let (num, _) = ui.allocate_exact_size(egui::vec2(28.0, 34.0), Sense::hover());
                    ui.painter().text(num.center(), egui::Align2::CENTER_CENTER, "#", font.clone(), t::faint());
                    ui.allocate_exact_size(egui::vec2(40.0, 34.0), Sense::hover());
                    let (title, _) = ui.allocate_exact_size(egui::vec2(cols.title, 34.0), Sense::hover());
                    ui.painter().text(
                        egui::pos2(title.left(), title.center().y),
                        egui::Align2::LEFT_CENTER,
                        "TITLE",
                        font.clone(),
                        t::faint(),
                    );
                    if cols.show_album {
                        let (album, _) = ui.allocate_exact_size(egui::vec2(cols.album, 34.0), Sense::hover());
                        ui.painter().text(
                            egui::pos2(album.left(), album.center().y),
                            egui::Align2::LEFT_CENTER,
                            "ALBUM",
                            font.clone(),
                            t::faint(),
                        );
                    }
                    if cols.show_format {
                        let (format, _) = ui.allocate_exact_size(egui::vec2(cols.format, 34.0), Sense::hover());
                        ui.painter().text(
                            egui::pos2(format.left(), format.center().y),
                            egui::Align2::LEFT_CENTER,
                            "FORMAT",
                            font.clone(),
                            t::faint(),
                        );
                    }
                    let (right, _) = ui.allocate_exact_size(egui::vec2(cols.right, 34.0), Sense::hover());
                    ui.painter().text(
                        egui::pos2((right.right() - 88.0).max(right.left()), right.center().y),
                        egui::Align2::RIGHT_CENTER,
                        "TIME",
                        font,
                        t::faint(),
                    );
                },
            );
            let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), Sense::hover());
            ui.painter().rect_filled(rect, 0, t::line());
        });
    ui.add_space(2.0);
}

/// Responsive grid of cards with equal columns and equal cell heights, like the web grid.
pub fn media_grid(
    ui: &mut Ui,
    count: usize,
    gap_x: f32,
    gap_y: f32,
    min_tile_w: f32,
    tile_extra_h: f32,
    mut add: impl FnMut(&mut Ui, usize, f32),
) {
    if count == 0 {
        return;
    }
    let avail = ui.available_width();
    let cols = (((avail + gap_x) / (min_tile_w + gap_x)).floor() as usize).max(1);
    let tile_w = ((avail - gap_x * (cols as f32 - 1.0)) / cols as f32).floor().max(80.0);
    let rows = (count + cols - 1) / cols;
    for r in 0..rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap_x;
            for c in 0..cols {
                let i = r * cols + c;
                let (cell, _) = ui.allocate_exact_size(egui::vec2(tile_w, tile_w + tile_extra_h), Sense::hover());
                if i < count {
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(cell)
                            .layout(Layout::top_down(Align::Min)),
                        |ui| {
                            ui.set_width(tile_w);
                            add(ui, i, tile_w);
                        },
                    );
                }
            }
        });
        if r + 1 < rows {
            ui.add_space(gap_y);
        }
    }
}

/// Draws only the visible rows of a long song list (like Android's `LazyColumn`).
pub fn virtual_tracks(
    app: &mut App,
    ui: &mut Ui,
    count: usize,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    mut get: impl FnMut(&App, usize) -> Option<Track>,
    context: &PlaybackContext,
    show_album: bool,
    compact: bool,
) {
    if count == 0 {
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, false])
        .show_rows(ui, TRACK_ROW_HEIGHT, count, |ui, range| {
            for i in range {
                if let Some(track) = get(app, i) {
                    track_row(app, ui, &track, context, show_album, compact, i);
                    ui.add_space(TRACK_ROW_HEIGHT - 56.0 - 8.0);
                }
            }
        });
}

/// Draws only the visible rows of a grid of cards (like Android's `LazyVerticalGrid`).
#[allow(clippy::too_many_arguments)]
pub fn virtual_grid(
    ui: &mut Ui,
    count: usize,
    cell_w: f32,
    cell_h: f32,
    gap: f32,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    mut cell: impl FnMut(&mut Ui, usize),
) {
    if count == 0 {
        return;
    }
    let avail = ui.available_width();
    let cols = (((avail + gap) / (cell_w + gap)).floor() as usize).max(1);
    let rows = (count + cols - 1) / cols;
    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, false])
        .show_rows(ui, cell_h + gap, rows, |ui, range| {
            for r in range {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for c in 0..cols {
                        let idx = r * cols + c;
                        if idx < count {
                            cell(ui, idx);
                        } else {
                            ui.allocate_exact_size(egui::vec2(cell_w, cell_h), Sense::hover());
                        }
                    }
                });
            }
        });
}

/// A section title with an optional trailing action ("See all"), like Android's `SectionHeader`.
pub fn section_header(ui: &mut Ui, text: &str, action: Option<&str>) -> bool {
    let mut clicked = false;
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(text)
                .font(theme::display_semibold(18.0))
                .color(theme::web::text()),
        );
        if let Some(label) = action {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(MaterialButton::text(label)).clicked() {
                    clicked = true;
                }
            });
        }
    });
    ui.add_space(2.0);
    clicked
}

pub fn section_title(ui: &mut Ui, text: &str) {
    section_header(ui, text, None);
}

pub fn page_title(ui: &mut Ui, text: &str, subtitle: Option<&str>) {
    ui.label(RichText::new(text).font(theme::display(32.0)).color(theme::web::text()));
    if let Some(s) = subtitle {
        ui.label(RichText::new(s).size(14.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
    }
}

/// The shell, like the web AppShell: a full-height sidebar with the logo, a top bar over the
/// content only, and a floating glass mini player over the page.
pub fn show(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    app.app_ctx = Some(ctx.clone());
    if app.session.is_none() {
        connect::show(app, ui);
        return;
    }
    shortcuts::handle_keys(app, &ctx);
    // Sorted lists and liked songs are rebuilt here only when the data changed.
    app.ensure_derived();

    // Now Playing is a full-window view, like the web app's overlay: it covers the header and sidebar.
    if app.route == Route::NowPlaying {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(m3(&ctx, ColorRole::SurfaceContainerLowest)))
            .show(ui, |ui| now_playing::show(app, ui));
        show_toast(app, &ctx, 0.0);
        shortcuts::show_dialog(app, &ctx);
        return;
    }

    // Full-height sidebar on the left: logo and name at the top, pages, playlists, footer.
    let rail_w = if app.store.settings.sidebar_collapsed { 72.0 } else { 248.0 };
    egui::Panel::left("nav_rail")
        .exact_size(rail_w)
        .resizable(false)
        .frame(egui::Frame::new().fill(theme::web::side()).inner_margin(Margin::ZERO))
        .show(ui, |ui| rail(app, ui));

    // Top bar over the content only: back, search bar and sync.
    egui::Panel::top("top_header")
        .exact_size(72.0)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(theme::web::bg())
                .inner_margin(Margin::symmetric(40, 0)),
        )
        .show(ui, |ui| header(app, ui));

    let playing = app.player.loaded;
    let bottom_pad = if playing { 108 } else { 14 };
    let page_max = route_max_width(&app.route);
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::web::bg())
                .inner_margin(Margin { left: 40, right: 40, top: 16, bottom: bottom_pad }),
        )
        .show(ui, |ui| {
            // Center the page and stop it from growing without a limit on wide windows.
            let avail = ui.available_size();
            let width = avail.x.min(page_max);
            let pad = ((avail.x - width) / 2.0).max(0.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if pad > 0.0 {
                    ui.add_space(pad);
                }
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.set_height(avail.y);
                    match app.route.clone() {
                        Route::Home => home::show(app, ui),
                        Route::Search => search::show(app, ui),
                        Route::Library => library::show(app, ui),
                        Route::Settings => settings::show(app, ui),
                        Route::Album(id) => library::album_page(app, ui, &id),
                        Route::Artist(id) => {
                            // Library artists lead to the same complete artist page
                            // as the rest of the app.
                            let name = app.artists.iter().find(|a| a.id == id).map(|a| a.name.clone());
                            match name {
                                Some(name) => {
                                    let key = format!("name:{}", name.trim());
                                    discover::artist_page(app, ui, &key);
                                }
                                None => {
                                    ui.label(
                                        RichText::new("Artist not found.")
                                            .color(crate::theme::web::muted()),
                                    );
                                }
                            }
                        }
                        Route::Playlist(name) => library::playlist_page(app, ui, &name),
                        Route::Liked => library::liked_page(app, ui),
                        Route::NowPlaying | Route::Queue | Route::Lyrics => now_playing::show(app, ui),
                        Route::Downloads => downloads::show(app, ui),
                        Route::Charts => charts::show(app, ui),
                        Route::Similar => similar::show(app, ui),
                        Route::Discover => discover::hub(app, ui),
                        Route::Stats => stats::show(app, ui),
                        Route::StatsYear(year) => stats::recap(app, ui, year),
                        Route::Podcasts => podcasts::show(app, ui),
                        Route::PodcastShow(id) => podcasts::show_page(app, ui, id),
                        Route::RemoteArtist(key) => discover::artist_page(app, ui, &key),
                        Route::RemoteAlbum(key) => discover::album_page(app, ui, &key),
                    }
                });
            });
        });
    playlist_dialogs(app, &ctx);
    shortcuts::show_dialog(app, &ctx);
    if playing {
        mini_player_float(app, &ctx);
        up_next_float(app, &ctx);
    }
    let gap = if playing { 156.0 } else { -32.0 };
    show_toast(app, &ctx, gap);
}

/// One username row in the Share dialog: a drawn checkbox and the name.
fn share_check_row(ui: &mut Ui, on: bool, label: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 30.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let box_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 2.0, rect.center().y - 8.0),
        egui::vec2(16.0, 16.0),
    );
    let accent = theme::web::accent();
    ui.painter().rect_filled(
        box_rect,
        CornerRadius::same(4),
        if on { accent } else { theme::web::surface2() },
    );
    ui.painter().rect_stroke(
        box_rect,
        CornerRadius::same(4),
        egui::Stroke::new(1.0, if on { accent } else { theme::web::line3() }),
        egui::StrokeKind::Inside,
    );
    if on {
        paint_icon(ui, box_rect.shrink(2.0), "check", theme::web::on_accent());
    }
    ui.painter().text(
        egui::pos2(box_rect.right() + 10.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        theme::medium(13.5),
        theme::web::text(),
    );
    resp.clicked()
}

/// The Share and Rename dialogs for a playlist, like the web modals.
fn playlist_dialogs(app: &mut App, ctx: &Context) {
    if app.share_dialog.is_some() {
        let mut close = false;
        let mut save = false;
        if let Some(dlg) = app.share_dialog.as_mut() {
            egui::Window::new(format!("Share \"{}\"", dlg.title))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .order(egui::Order::Foreground)
                .frame(
                    egui::Frame::new()
                        .fill(theme::web::surface())
                        .stroke(egui::Stroke::new(1.0, theme::web::line2()))
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::same(18)),
                )
                .show(ctx, |ui| {
                    ui.set_width(420.0);
                    ui.label(
                        RichText::new("People you share with can play it, follow it and save a copy. Only people you let edit it can add or remove songs.")
                            .size(13.0)
                            .color(theme::web::muted()),
                    );
                    ui.add_space(10.0);
                    for (val, label, hint, ic) in [
                        ("private", "Private", "Only you can see it.", "lock"),
                        ("shared", "Shared", "Choose who can see it.", "users"),
                        ("public", "Public", "Everyone on this server can see it.", "globe"),
                    ] {
                        let selected = dlg.visibility == val;
                        let accent = theme::web::accent();
                        let resp = egui::Frame::new()
                            .fill(if selected {
                                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26)
                            } else {
                                theme::web::surface2()
                            })
                            .stroke(egui::Stroke::new(1.0, if selected { accent } else { theme::web::line2() }))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(12, 9))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.add(icon(ic).size(18.0).color(if selected { accent } else { theme::web::text2() }));
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(label)
                                                .font(theme::semibold(14.0))
                                                .color(theme::web::text()),
                                        );
                                        ui.label(RichText::new(hint).size(12.5).color(theme::web::muted()));
                                    });
                                });
                            })
                            .response;
                        let r = ui.interact(resp.rect, ui.id().with(("share-option", val)), Sense::click());
                        if r.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if r.clicked() {
                            dlg.visibility = val.to_string();
                        }
                        ui.add_space(6.0);
                    }
                    if dlg.visibility == "shared" {
                        ui.add_space(4.0);
                        if dlg.loading {
                            ui.label(RichText::new("Loading people…").size(13.0).color(theme::web::muted()));
                        } else if dlg.usernames.is_empty() {
                            ui.label(
                                RichText::new("There are no other accounts to share with.")
                                    .size(13.0)
                                    .color(theme::web::muted()),
                            );
                        } else {
                            let names = dlg.usernames.clone();
                            egui::ScrollArea::vertical()
                                .id_salt("share-users")
                                .max_height(180.0)
                                .show(ui, |ui| {
                                    for name in names {
                                        let on = dlg.shared_with.iter().any(|u| u == &name);
                                        if share_check_row(ui, on, &name) {
                                            if on {
                                                dlg.shared_with.retain(|u| u != &name);
                                                dlg.editors.retain(|u| u != &name);
                                            } else {
                                                dlg.shared_with.push(name.clone());
                                            }
                                        }
                                        if dlg.manual && on {
                                            let can_edit = dlg.editors.iter().any(|u| u == &name);
                                            if share_check_row(ui, can_edit, "    Can add and remove songs") {
                                                if can_edit {
                                                    dlg.editors.retain(|u| u != &name);
                                                } else {
                                                    dlg.editors.push(name.clone());
                                                }
                                            }
                                        }
                                    }
                                });
                        }
                    }
                    if let Some(err) = &dlg.error {
                        ui.add_space(4.0);
                        ui.label(RichText::new(err).size(13.0).color(theme::web::danger()));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let can_save = !dlg.saving
                                && !(dlg.visibility == "shared" && dlg.shared_with.is_empty());
                            if ui
                                .add_enabled(can_save, MaterialButton::filled("Save").leading_icon("check"))
                                .clicked()
                            {
                                save = true;
                            }
                            if ui.add(MaterialButton::text("Cancel")).clicked() {
                                close = true;
                            }
                        });
                    });
                });
        }
        if close {
            app.share_dialog = None;
        }
        if save {
            app.save_share_dialog(ctx);
        }
    }

    if app.rename_dialog.is_some() {
        let mut close = false;
        let mut save = false;
        if let Some(dlg) = app.rename_dialog.as_mut() {
            egui::Window::new("Rename playlist")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .order(egui::Order::Foreground)
                .frame(
                    egui::Frame::new()
                        .fill(theme::web::surface())
                        .stroke(egui::Stroke::new(1.0, theme::web::line2()))
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::same(18)),
                )
                .show(ctx, |ui| {
                    ui.set_width(360.0);
                    ui.label(
                        RichText::new(format!("New name for \"{}\"", dlg.title))
                            .size(13.0)
                            .color(theme::web::muted()),
                    );
                    ui.add_space(6.0);
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut dlg.value)
                            .desired_width(f32::INFINITY)
                            .text_color(theme::web::text()),
                    );
                    if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        save = true;
                    }
                    if let Some(err) = &dlg.error {
                        ui.add_space(4.0);
                        ui.label(RichText::new(err).size(13.0).color(theme::web::danger()));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_enabled(!dlg.saving, MaterialButton::filled("Save").leading_icon("check"))
                                .clicked()
                            {
                                save = true;
                            }
                            if ui.add(MaterialButton::text("Cancel")).clicked() {
                                close = true;
                            }
                        });
                    });
                });
        }
        if close {
            app.rename_dialog = None;
        }
        if save {
            app.save_rename_dialog(ctx);
        }
    }
}

/// The floating mini player: a rounded glass card with a border and shadow, 20 px above the
/// bottom edge, 24 px in from both sides of the content area.
fn mini_player_float(app: &mut App, ctx: &Context) {
    let screen = ctx.content_rect();
    let side = if app.store.settings.sidebar_collapsed { 72.0 } else { 248.0 };
    let margin = 24.0;
    let height = 76.0;
    let width = (screen.width() - side - margin * 2.0).max(0.0);
    let pos = egui::pos2(screen.left() + side + margin, screen.bottom() - 20.0 - height);
    let mut shadow = egui::epaint::Shadow::NONE;
    shadow.offset = [0, 12];
    shadow.blur = 34;
    shadow.spread = 0;
    shadow.color = Color32::from_black_alpha(110);
    egui::Area::new(egui::Id::new("mini_player_float"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            ui.set_width(width);
            egui::Frame::new()
                .fill(theme::web::glass())
                .stroke(egui::Stroke::new(1.0, theme::web::line3()))
                .shadow(shadow)
                .corner_radius(CornerRadius::same(18))
                .inner_margin(Margin { left: 12, right: 16, top: 3, bottom: 2 })
                .show(ui, |ui| mini_player(app, ui));
        });
}

/// A slim "Up next" pill above the mini player, shown on every page while a
/// song plays and the queue has a next song. A click opens the Up next tab.
fn up_next_float(app: &mut App, ctx: &Context) {
    if !app.store.settings.show_up_next_float {
        return;
    }
    let Some((_, next)) = app.player.up_next().into_iter().next() else {
        return;
    };
    let next = next.clone();
    let title = next.track.display_title();
    let artist = next.track.display_artist();
    let text = format!("{title} · {artist}");
    let screen = ctx.content_rect();
    let side = if app.store.settings.sidebar_collapsed { 72.0 } else { 248.0 };
    let margin = 24.0;
    let height = 30.0;
    let max_total = (screen.width() - side - margin * 2.0).clamp(0.0, 620.0);
    let max_inner = (max_total - 26.0).max(0.0);
    let up_w = ctx.fonts_mut(|f| {
        f.layout_no_wrap("UP NEXT".into(), crate::theme::semibold(10.0), theme::web::accent())
            .size()
            .x
    });
    let text_w = ctx.fonts_mut(|f| {
        f.layout_no_wrap(text.clone(), egui::FontId::proportional(12.5), theme::web::text2())
            .size()
            .x
    });
    let text_w = text_w.min((max_inner - up_w - 8.0).max(0.0));
    let inner_w = (up_w + 8.0 + text_w).min(max_inner);
    let pos = egui::pos2(screen.left() + side + margin, screen.bottom() - 20.0 - 76.0 - 12.0 - height);
    egui::Area::new(egui::Id::unique("up_next_float"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let resp = egui::Frame::new()
                .fill(theme::web::surface2())
                .stroke(egui::Stroke::new(1.0, theme::web::line2()))
                .corner_radius(CornerRadius::same(15))
                .inner_margin(Margin::symmetric(12, 0))
                .show(ui, |ui| {
                    ui.set_width(inner_w);
                    ui.set_height(height - 2.0);
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(RichText::new("UP NEXT").size(10.0).strong().color(theme::web::accent()));
                        ui.add(
                            egui::Label::new(
                                RichText::new(text)
                                    .size(12.5)
                                    .color(theme::web::text2()),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    });
                })
                .response;
            let resp = resp.interact(egui::Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                app.now_playing_tab = crate::app::NowPlayingTab::Queue;
                app.push(Route::NowPlaying);
            }
        });
}

fn show_toast(app: &mut App, _ctx: &Context, _gap: f32) {
    // Popup notifications are disabled. Keep the message state only for the
    // inline text on the sign-in card, and expire it after four seconds.
    if let Some((_text, at)) = &app.toast {
        if at.elapsed().as_secs_f32() > 4.0 {
            app.toast = None;
        }
    }
}

/// Content max width per page, like the web views: 1280 px for settings and
/// stats, 1680 px for the rest. The shell padding sits outside this width.
fn route_max_width(route: &Route) -> f32 {
    match route {
        Route::Settings | Route::Stats | Route::StatsYear(_) | Route::Downloads => 1280.0,
        _ => 1680.0,
    }
}

/// The top bar: back arrow, the pill search bar and sync, over the content only.
fn header(app: &mut App, ui: &mut Ui) {
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let can_back = app.can_go_back();
        if flat_icon_button_sized(ui, "chevron_left", "Back", false, can_back, 32.0, 16.0) {
            app.back();
        }
        let _ = flat_icon_button_sized(ui, "chevron_right", "Forward", false, false, 32.0, 16.0);
        // Right side has three 40 px slots: sync (or spinner), theme and shortcuts.
        let right_w = 40.0 * 3.0 + 8.0 * 2.0 + 12.0;
        let search_w = (ui.available_width() - right_w).clamp(220.0, 576.0);
        let is_link = CatalogLinks::is_link(&app.search.query);
        let stroke = if is_link {
            theme::web::accent()
        } else {
            theme::web::line2()
        };
        egui::Frame::new()
            .fill(theme::web::surface())
            .stroke(egui::Stroke::new(1.0, stroke))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin { left: 14, right: 6, top: 0, bottom: 0 })
            .show(ui, |ui| {
                ui.set_width(search_w - 20.0);
                ui.set_height(44.0);
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.add(icon(if is_link { "link" } else { "search" }).size(18.0).color(if is_link {
                        theme::web::accent()
                    } else {
                        theme::web::faint()
                    }));
                    let empty = app.search.query.is_empty();
                    let reserve = if empty { 82.0 } else { 38.0 };
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut app.search.query)
                            .frame(egui::Frame::NONE)
                            .margin(Margin::symmetric(0, 0))
                            .vertical_align(Align::Center)
                            .hint_text(
                                RichText::new("Search, or paste a Spotify or YouTube Music link")
                                    .size(14.0)
                                    .color(theme::web::faint()),
                            )
                            .text_color(theme::web::text())
                            .font(egui::FontId::proportional(14.0))
                            .desired_width((ui.available_width() - reserve).max(60.0)),
                    );
                    if app.focus_search {
                        resp.request_focus();
                        app.focus_search = false;
                    }
                    if resp.changed() {
                        app.last_server_search_input = std::time::Instant::now();
                        app.search.server_query.clear();
                        app.search.server_pending = false;
                        app.search.link_result = None;
                        app.search.is_link = CatalogLinks::is_link(&app.search.query);
                        if app.route != Route::Search {
                            app.go_top(Route::Search);
                        }
                    }
                    if empty {
                        let badge_font = crate::theme::medium(11.0);
                        let galley = ui.painter().layout_no_wrap("Ctrl K".to_string(), badge_font.clone(), theme::web::faint());
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(galley.size().x + 12.0, 20.0),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(rect, CornerRadius::same(6), Color32::TRANSPARENT);
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(6),
                            egui::Stroke::new(1.0, theme::web::line3()),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Ctrl K", badge_font, theme::web::faint());
                    } else {
                        let (r, cr) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::click());
                        if cr.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.put(
                            egui::Rect::from_center_size(r.center(), egui::vec2(16.0, 16.0)),
                            icon("close").size(16.0).color(if cr.hovered() { theme::web::text() } else { theme::web::faint() }),
                        );
                        if cr.on_hover_text("Clear search").clicked() {
                            app.search.query.clear();
                            app.last_server_search_input = std::time::Instant::now();
                            app.search.server_query.clear();
                            app.search.server_pending = false;
                            app.search.link_result = None;
                            app.search.is_link = false;
                        }
                    }
                });
            });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // One fixed 40 px slot: the sync button, or the spinner that takes its place.
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::click());
            if app.syncing {
                paint_header_spinner(ui, rect);
                resp.on_hover_text("Syncing…");
            } else {
                crate::app_mcp::element(ui, "icon_button", "Refresh the library from the server", rect, true, false);
                if resp.hovered() {
                    ui.painter().rect_filled(rect, CornerRadius::same(10), theme::web::surface2());
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                shortcuts::paint_header_icon(
                    ui,
                    rect,
                    "sync",
                    if resp.hovered() { theme::web::text() } else { theme::web::muted() },
                );
                if resp.on_hover_text("Refresh the library from the server").clicked() {
                    app.start_sync(ui.ctx(), true);
                }
            }
            let ctx = ui.ctx().clone();
            let dark = app.is_dark(&ctx);
            let (theme_icon, theme_tip) = if dark {
                ("sun", "Switch to light theme")
            } else {
                ("moon", "Switch to dark theme")
            };
            if shortcuts::header_button(ui, theme_icon, theme_tip) {
                shortcuts::toggle_theme(app, &ctx);
            }
            if shortcuts::header_button(ui, "keyboard", "Keyboard shortcuts") {
                app.shortcuts_dialog = true;
            }
            if app.server_offline {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Server offline · saved library")
                        .size(12.0)
                        .color(theme::web::warning()),
                );
            }
        });
    });
}

/// A small indeterminate spinner drawn in the center of a header slot.
fn paint_header_spinner(ui: &Ui, rect: egui::Rect) {
    let center = rect.center();
    let radius = 8.0;
    let start = (ui.input(|i| i.time) as f32 * 5.0) % std::f32::consts::TAU;
    let points: Vec<egui::Pos2> = (0..=28)
        .map(|i| {
            let angle = start + (i as f32 / 28.0) * std::f32::consts::TAU * 0.72;
            center + egui::vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    ui.painter().add(egui::Shape::line(
        points,
        egui::Stroke::new(2.0, theme::web::accent()),
    ));
    ui.ctx().request_repaint();
}

/// A flat ghost icon button (web UiIconButton): default md is 40 px with an 18 px icon.
fn flat_icon_button(ui: &mut Ui, icon_name: &str, tip: &str, active: bool, enabled: bool) -> bool {
    flat_icon_button_sized(ui, icon_name, tip, active, enabled, 40.0, 18.0)
}

/// Like [`flat_icon_button`], with a chosen size (web sm is 32 px with a 16 px icon).
fn flat_icon_button_sized(
    ui: &mut Ui,
    icon_name: &str,
    tip: &str,
    active: bool,
    enabled: bool,
    size: f32,
    icon_size: f32,
) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), sense);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.painter().rect_filled(rect, CornerRadius::same(10), theme::web::surface2());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let color = if !enabled {
        theme::web::faint()
    } else if active {
        theme::web::accent()
    } else if hovered {
        theme::web::text()
    } else {
        theme::web::text2()
    };
    let ir = egui::Rect::from_center_size(rect.center(), egui::vec2(icon_size, icon_size));
    paint_icon(ui, ir, icon_name, color);
    let r = resp.on_hover_text(tip);
    enabled && r.clicked()
}

/// A sidebar row like the web SideNav: 40 px high, icon 18, soft active fill.
fn nav_row(ui: &mut Ui, active: bool, label: &str, icon_name: &str, badge: Option<usize>, collapsed: bool) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 40.0), Sense::click());
    crate::app_mcp::element(ui, "nav", label, rect, true, active);
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(10), theme::web::surface2());
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(10), theme::web::raised());
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let icon_color = if active { theme::web::accent() } else { theme::web::muted() };
    let text_color = if active { theme::web::text() } else { theme::web::muted() };
    if collapsed {
        paint_icon(
            ui,
            egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 18.0)),
            icon_name,
            icon_color,
        );
    } else {
        let icon_rect = egui::Rect::from_min_size(rect.min + egui::vec2(12.0, 11.0), egui::vec2(18.0, 18.0));
        paint_icon(ui, icon_rect, icon_name, icon_color);
        ui.painter().text(
            egui::pos2(rect.left() + 42.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            if active { theme::semibold(14.0) } else { theme::medium(14.0) },
            text_color,
        );
    }
    if let Some(n) = badge.filter(|n| *n > 0) {
        let text = if n > 99 { "99+".to_string() } else { n.to_string() };
        if collapsed {
            let pill = egui::Rect::from_min_size(
                egui::pos2(rect.right() - 19.0, rect.top() + 2.0),
                egui::vec2(17.0, 16.0),
            );
            ui.painter().rect_filled(pill, CornerRadius::same(8), theme::web::accent());
            ui.painter().text(
                pill.center(),
                egui::Align2::CENTER_CENTER,
                if n > 99 { "+".to_string() } else { n.to_string() },
                egui::FontId::proportional(10.0),
                theme::web::on_accent(),
            );
        } else {
            let pill = egui::Rect::from_min_size(
                egui::pos2(rect.right() - 10.0 - 26.0, rect.center().y - 10.0),
                egui::vec2(26.0, 20.0),
            );
            ui.painter().rect_filled(pill, CornerRadius::same(10), theme::web::accent());
            ui.painter().text(
                pill.center(),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(11.0),
                theme::web::on_accent(),
            );
        }
    }
    if collapsed {
        resp.on_hover_text(label).clicked()
    } else {
        resp.clicked()
    }
}

/// Underline tabs with count badges, like the web library header.
/// Returns the index of a clicked tab, if any.
pub fn tab_row(ui: &mut Ui, tabs: &[(&str, Option<usize>)], selected: usize) -> Option<usize> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 22.0;
        for (i, (label, count)) in tabs.iter().enumerate() {
            let active = i == selected;
            let color = if active {
                m3(ui.ctx(), ColorRole::OnSurface)
            } else {
                m3(ui.ctx(), ColorRole::OnSurfaceVariant)
            };
            let text = match count {
                Some(n) => format!("{label}  {n}"),
                None => (*label).to_string(),
            };
            let resp = ui.add(
                egui::Label::new(RichText::new(text).size(14.5).strong().color(color))
                    .sense(Sense::click()),
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let rect = resp.rect;
            if active {
                let underline = egui::Rect::from_min_size(
                    egui::pos2(rect.left(), rect.bottom() + 3.0),
                    egui::vec2(rect.width(), 2.5),
                );
                ui.painter().rect_filled(underline, CornerRadius::same(2), m3(ui.ctx(), ColorRole::Primary));
            }
            if resp.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// Sidebar, like the web SideNav: logo and name in a 73 px top block, the pages and playlists
/// in a scrolling middle, and the account block with a top border at the bottom.
fn rail(app: &mut App, ui: &mut Ui) {
    let collapsed = app.store.settings.sidebar_collapsed;
    let w = ui.available_width();
    // Brand block: the logo stays, the name hides when the sidebar is icons only.
    let (brand_rect, brand_resp) = ui.allocate_exact_size(egui::vec2(w, 73.0), Sense::click());
    if brand_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if brand_resp.on_hover_text("Home").clicked() {
        app.go_top(Route::Home);
    }
    {
        let logo_x = if collapsed {
            brand_rect.left() + (w - 28.0) / 2.0
        } else {
            brand_rect.left() + 26.0
        };
        let logo_rect = egui::Rect::from_min_size(
            egui::pos2(logo_x, brand_rect.center().y - 14.0),
            egui::vec2(28.0, 28.0),
        );
        paint_logo(ui, logo_rect);
    }
    if !collapsed {
        ui.painter().text(
            egui::pos2(brand_rect.left() + 64.0, brand_rect.center().y),
            egui::Align2::LEFT_CENTER,
            "Downtify",
            theme::display(19.0),
            theme::web::text(),
        );
    }
    ui.painter().hline(
        brand_rect.x_range(),
        brand_rect.bottom() - 0.5,
        egui::Stroke::new(1.0, theme::web::line()),
    );

    let pending_server = app
        .queue_jobs
        .iter()
        .filter(|j| j.status.is_active() || matches!(j.status, ServerJobStatus::Queued))
        .count();
    let pending_local = app
        .local_jobs
        .iter()
        .filter(|j| matches!(j.status, crate::app::LocalJobStatus::Queued | crate::app::LocalJobStatus::Downloading))
        .count();
    let pending = pending_server + pending_local;
    let footer_h = 184.0;
    let list_h = (ui.available_height() - footer_h).max(90.0);
    let side_margin = if collapsed { 12 } else { 16 };
    let rail_scroll = egui::ScrollArea::vertical()
        .id_salt("rail-scroll")
        .max_height(list_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(Margin { left: side_margin, right: side_margin, top: 12, bottom: 16 })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let items = [
                        (Route::Home, "Home", "home", None),
                        (Route::Search, "Search", "search", None),
                        (Route::Library, "Library", "library_music", None),
                        (Route::Downloads, "Queue", "download", Some(pending)),
                        (Route::Discover, "Discover", "sparkle", None),
                        (Route::Stats, "Stats", "chart-column", None),
                        (Route::Podcasts, "Podcasts", "mic", None),
                        (Route::Charts, "Charts", "trending_up", None),
                        (Route::Similar, "Similar", "auto_awesome", None),
                    ];
                    for (route, label, ic, badge) in items {
                        let active = app.route == route
                            || (route == Route::Stats && matches!(app.route, Route::StatsYear(_)));
                        if nav_row(ui, active, label, ic, badge, collapsed) {
                            app.go_top(route);
                        }
                    }

                    if !collapsed {
                    ui.add_space(20.0);
                    egui::Frame::new()
                        .inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 6 })
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("PLAYLISTS")
                                        .font(theme::semibold(11.0))
                                        .color(theme::web::faint()),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let see_all = ui.add(
                                        egui::Label::new(
                                            RichText::new("See all")
                                                .font(theme::semibold(12.0))
                                                .color(theme::web::faint()),
                                        )
                                        .sense(Sense::click()),
                                    );
                                    if see_all.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if see_all.clicked() {
                                        app.library_tab = crate::app::LibraryTab::Playlists;
                                        app.go_top(Route::Library);
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);

                    let mut playlists: Vec<Playlist> = app
                        .playlists
                        .iter()
                        .filter(|pl| {
                            !pl.liked && (app.playlist_is_own(pl) || app.playlist_is_shared(pl))
                        })
                        .cloned()
                        .collect();
                    // Own playlists come first, then playlists shared with me.
                    playlists.sort_by_key(|pl| !app.playlist_is_own(pl));
                    let cover_keys: Vec<Option<String>> =
                        playlists.iter().map(|pl| playlist_cover_key(app, pl)).collect();
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if rail_playlist_row(app, ui, Some("liked"), "favorite", "Liked songs", app.likes.len()) {
                        app.push(Route::Liked);
                    }
                    for (i, pl) in playlists.iter().enumerate() {
                        let title = pl.title();
                        let count = app.playlist_display_count(pl);
                        if rail_playlist_row(app, ui, cover_keys[i].as_deref(), "playlist_play", &title, count) {
                            app.push(Route::Playlist(pl.name.clone()));
                        }
                    }
                    }
                });
        });
    // Soft fade at the bottom of the scrolling list so a partly hidden row
    // does not look cut off or layered over the footer.
    if !collapsed {
        let bottom = rail_scroll.inner_rect.bottom();
        let top = bottom - 26.0;
        let left = ui.max_rect().left();
        let right = ui.max_rect().right();
        let side = theme::web::side();
        let clear = Color32::from_rgba_unmultiplied(side.r(), side.g(), side.b(), 0);
        let mut mesh = egui::Mesh::default();
        for (pos, color) in [
            (egui::pos2(left, top), clear),
            (egui::pos2(right, top), clear),
            (egui::pos2(left, bottom), side),
            (egui::pos2(right, bottom), side),
        ] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: egui::pos2(0.0, 0.0),
                color,
            });
        }
        mesh.indices.extend_from_slice(&[0, 1, 2, 2, 1, 3]);
        ui.painter().add(egui::Shape::mesh(mesh));
    }

    ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
        // Opaque fill keeps scrolling playlist rows from showing through the footer
        // when the window is short or a row is hovered.
        egui::Frame::new()
            .fill(theme::web::side())
            .inner_margin(Margin { left: side_margin, right: side_margin, top: 0, bottom: 12 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                if !collapsed {
                    if let Some(session) = &app.session {
                        let server = if session.server_name.is_empty() {
                            session.base_url.clone()
                        } else {
                            session.server_name.clone()
                        };
                        let label = if session.username.is_empty() {
                            server
                        } else {
                            format!("{} · {}", session.username, server)
                        };
                        ui.add(
                            egui::Label::new(RichText::new(label).size(11.0).color(theme::web::faint()))
                                .truncate()
                                .selectable(false),
                        );
                    }
                    if !app.audio.available {
                        ui.label(
                            RichText::new("ffplay not found: audio is off")
                                .size(11.0)
                                .color(theme::web::danger()),
                        );
                    }
                }
                if app.session.is_some() && nav_row(ui, false, "Sign out", "log-out", None, collapsed) {
                    app.sign_out(ui.ctx());
                }
                if nav_row(ui, app.route == Route::Settings, "Settings", "settings", None, collapsed) {
                    app.go_top(Route::Settings);
                }
                let collapse_label = if collapsed { "Expand sidebar" } else { "Collapse sidebar" };
                if nav_row(ui, false, collapse_label, "panel-left", None, collapsed) {
                    app.store.settings.sidebar_collapsed = !collapsed;
                    app.save();
                }
                ui.add_space(6.0);
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::ZERO, theme::web::line());
                ui.add_space(6.0);
            });
    });
}

/// Cover key of a playlist, used as the sidebar thumbnail: a linked YouTube
/// playlist cover first, then the server playlist cover, then a song cover.
fn playlist_cover_key(app: &App, pl: &Playlist) -> Option<String> {
    app.playlist_cover_key(pl)
}

/// One playlist in the sidebar list, like the web SideNav: 44 px row, 30 px cover, title
/// and a small song count under it.
fn rail_playlist_row(
    app: &mut App,
    ui: &mut Ui,
    cover_key: Option<&str>,
    placeholder: &str,
    title: &str,
    count: usize,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 48.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(12), theme::web::raised());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(12.0, 6.0))),
        |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                cover_image_icon(app, ui, cover_key, 32.0, 7, placeholder);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add(
                        egui::Label::new(
                            RichText::new(title)
                                .font(theme::medium(13.0))
                                .color(theme::web::text2()),
                        )
                        .truncate()
                        .selectable(false),
                    );
                    ui.label(
                        RichText::new(format!("{count} songs"))
                            .font(egui::FontId::proportional(11.0))
                            .color(theme::web::faint()),
                    );
                });
            });
        },
    );
    resp.clicked()
}

/// Shown only on pages opened from another page: a plain back arrow, no title bar.
fn back_row(app: &mut App, ui: &mut Ui) {
    let mut clicked = false;
    ui.horizontal(|ui| {
        if ui
            .add(MaterialIconButton::standard("arrow_back").label("Back"))
            .clicked()
        {
            clicked = true;
        }
    });
    if clicked {
        app.back();
    }
    ui.add_space(2.0);
}

/// A slim seek bar. Returns the new position as a 0..1 fraction while dragged or clicked.
pub fn seek_bar(ui: &mut Ui, value: f32, height: f32) -> Option<f32> {
    let ctx = ui.ctx().clone();
    seek_bar_style(
        ui,
        value,
        height,
        m3(&ctx, ColorRole::SurfaceContainerHighest),
        m3(&ctx, ColorRole::Primary),
        m3(&ctx, ColorRole::Primary),
        5.5,
    )
}

/// Like [`seek_bar`], with chosen colours and thumb radius (the web Now Playing uses white).
#[allow(clippy::too_many_arguments)]
pub fn seek_bar_style(
    ui: &mut Ui,
    value: f32,
    height: f32,
    track_color: Color32,
    fill_color: Color32,
    thumb_color: Color32,
    thumb_r: f32,
) -> Option<f32> {
    let ctx = ui.ctx().clone();
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, height), Sense::click_and_drag());
    let cy = rect.center().y;
    let track_h = 5.0;
    let track_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), cy - track_h / 2.0),
        egui::vec2(rect.width(), track_h),
    );
    ui.painter().rect_filled(track_rect, CornerRadius::same(4), track_color);
    let v = value.clamp(0.0, 1.0);
    let fill_rect = egui::Rect::from_min_size(track_rect.min, egui::vec2(track_rect.width() * v, track_h));
    ui.painter().rect_filled(fill_rect, CornerRadius::same(4), fill_color);
    let tx = track_rect.left() + track_rect.width() * v;
    ui.painter().circle_filled(egui::pos2(tx, cy), thumb_r, thumb_color);
    if resp.hovered() || resp.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() || resp.dragged() {
        if let Some(p) = resp.interact_pointer_pos() {
            if track_rect.width() > 0.0 {
                return Some(((p.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0));
            }
        }
    }
    None
}

/// Which controls fit in the floating mini player. The web player drops
/// controls in a fixed priority order as the bar narrows and moves hidden
/// actions into a "More controls" menu.
#[derive(Clone, Copy)]
struct MiniPlan {
    similar: bool,
    shuffle: bool,
    repeat: bool,
    clock: bool,
    like: bool,
    up_next: bool,
    expand: bool,
    lyrics: bool,
    close: bool,
    volume_inline: bool,
}

impl MiniPlan {
    fn hidden_any(&self) -> bool {
        !(self.close && self.similar && self.lyrics && self.up_next && self.expand && self.like && self.shuffle && self.repeat && self.clock)
    }
    fn center_width(&self) -> f32 {
        let extras = self.similar as i32 + self.shuffle as i32 + self.repeat as i32;
        40.0 + 44.0 + 40.0 + 2.0 * 8.0 + extras as f32 * 48.0
    }
    fn right_width(&self, inline: bool) -> f32 {
        let mut count: i32 = 0;
        if self.close { count += 1; }
        if self.expand { count += 1; }
        if self.up_next { count += 1; }
        if self.lyrics { count += 1; }
        if self.hidden_any() { count += 1; }
        let mut w = count as f32 * 40.0 + count.saturating_sub(1) as f32 * 4.0;
        if count > 0 { w += 4.0; }
        w += if inline { 96.0 } else { 40.0 };
        if self.clock { w += 4.0 + 80.0; }
        w
    }
    fn needed(&self, inline: bool) -> f32 {
        let left: f32 = 48.0 + 10.0 + 52.0 + if self.like { 10.0 + 40.0 } else { 0.0 };
        let right: f32 = self.right_width(inline);
        self.center_width() + 2.0 * left.max(right)
    }
}

fn plan_mini_player(avail: f32, has_similar: bool, has_like: bool, has_lyrics: bool) -> MiniPlan {
    let mut p = MiniPlan {
        similar: has_similar,
        shuffle: true,
        repeat: true,
        clock: true,
        like: has_like,
        up_next: true,
        expand: true,
        lyrics: has_lyrics,
        close: true,
        volume_inline: true,
    };
    while p.needed(true) > avail {
        let changed = if p.close {
            p.close = false;
            true
        } else if p.similar {
            p.similar = false;
            true
        } else if p.lyrics {
            p.lyrics = false;
            true
        } else if p.up_next || p.expand {
            p.up_next = false;
            p.expand = false;
            true
        } else if p.like {
            p.like = false;
            true
        } else if p.shuffle {
            p.shuffle = false;
            true
        } else if p.repeat {
            p.repeat = false;
            true
        } else if p.clock {
            p.clock = false;
            true
        } else {
            false
        };
        if !changed {
            break;
        }
    }
    if p.needed(true) > avail {
        p.volume_inline = false;
    }
    p
}

#[derive(Clone, Copy)]
enum MiniMenuAction {
    Similar,
    Repeat,
    Shuffle,
    Like,
    UpNext,
    NowPlaying,
    Lyrics,
    Close,
}

/// The mini player transport, like the web one: optional "Find similar" wand,
/// shuffle, previous, a white circular play button, next and repeat.
fn transport(app: &mut App, ui: &mut Ui, plan: MiniPlan) {
    if plan.similar {
        let (artist, title) = match app.player.current() {
            Some(it) => (it.track.display_artist(), it.track.display_title()),
            None => (String::new(), String::new()),
        };
        if flat_icon_button(ui, "auto_awesome", "Find similar tracks", false, !artist.is_empty() && !title.is_empty()) {
            app.open_similar(ui.ctx(), artist, title);
        }
    }
    if plan.shuffle && flat_icon_button(ui, "shuffle", "Shuffle", app.player.shuffle, true) {
        app.player.toggle_shuffle();
    }
    if flat_icon_button(ui, "skip_previous", "Previous", false, true) {
        app.player.previous();
    }
    let (play_icon, play_label) = if app.player.playing {
        ("pause", "Pause")
    } else {
        ("play_arrow", "Play")
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), Sense::click());
    if resp.hovered() || resp.is_pointer_button_down_on() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if resp.is_pointer_button_down_on() {
        theme::web::invert_pressed()
    } else if resp.hovered() {
        theme::web::invert_hover()
    } else {
        theme::web::invert()
    };
    ui.painter().add(egui::Shape::Rect(
        theme::web::shadow_cover().as_shape(rect, CornerRadius::same(255)),
    ));
    ui.painter().circle_filled(rect.center(), rect.width() / 2.0, bg);
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 18.0));
    if app.player.buffering && app.player.playing {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(icon_rect)
                .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
        );
        child.add(
            egui::Spinner::new()
                .size(16.0)
                .color(theme::web::on_invert()),
        );
    } else {
        paint_icon(ui, icon_rect, play_icon, theme::web::on_invert());
    }
    if resp.on_hover_text(play_label).clicked() {
        app.player.toggle();
    }
    if flat_icon_button(ui, "skip_next", "Next", false, true) {
        app.player.next(true);
    }
    if plan.repeat {
        let (repeat_icon, repeat_tip) = match app.player.repeat {
            crate::player::RepeatMode::Off => ("repeat", "Repeat: off"),
            crate::player::RepeatMode::All => ("repeat", "Repeat: all"),
            crate::player::RepeatMode::One => ("repeat_one", "Repeat: one"),
        };
        if flat_icon_button(ui, repeat_icon, repeat_tip, app.player.repeat != crate::player::RepeatMode::Off, true) {
            app.player.cycle_repeat();
        }
    }
}

/// Volume icon and slim slider, like the web player. A change restarts the stream at the new volume.
pub fn volume_control(app: &mut App, ui: &mut Ui, width: f32) {
    let ctx = ui.ctx().clone();
    volume_control_style(
        app,
        ui,
        width,
        m3(&ctx, ColorRole::OnSurfaceVariant),
        m3(&ctx, ColorRole::Primary),
        m3(&ctx, ColorRole::OnSurface),
    );
}

/// Like [`volume_control`], with chosen colours (the web Now Playing uses white).
pub fn volume_control_style(app: &mut App, ui: &mut Ui, width: f32, icon_color: Color32, fill_color: Color32, thumb_color: Color32) {
    let ctx = ui.ctx().clone();
    let (icon_rect, icon_resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::click());
    paint_icon(
        ui,
        egui::Rect::from_center_size(icon_rect.center(), egui::vec2(18.0, 18.0)),
        "volume_up",
        icon_color,
    );
    if icon_resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let mut save = false;
    if icon_resp.on_hover_text("Mute / unmute").clicked() {
        app.player.volume = if app.player.volume > 0.001 {
            let old = app.player.volume;
            app.unmuted_volume = old;
            0.0
        } else {
            app.unmuted_volume.clamp(0.05, 1.0)
        };
        app.audio.set_volume(app.player.volume);
        save = true;
    }
    ui.add_space(8.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width.max(40.0), 22.0), Sense::click_and_drag());
    let cy = rect.center().y;
    let track_h = 4.0;
    let inset = 5.5;
    let track_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + inset, cy - track_h / 2.0),
        egui::vec2((rect.width() - inset * 2.0).max(1.0), track_h),
    );
    ui.painter().rect_filled(
        track_rect,
        CornerRadius::same(4),
        theme::web::alpha(theme::web::text(), 75),
    );
    let v = app.player.volume.clamp(0.0, 1.0);
    let fill_rect = egui::Rect::from_min_size(track_rect.min, egui::vec2(track_rect.width() * v, track_h));
    ui.painter().rect_filled(fill_rect, CornerRadius::same(4), fill_color);
    let tx = track_rect.left() + track_rect.width() * v;
    ui.painter().circle_filled(egui::pos2(tx, cy), 5.5, thumb_color);
    if resp.hovered() || resp.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if (resp.clicked() || resp.dragged()) && track_rect.width() > 0.0 {
        if let Some(p) = resp.interact_pointer_pos() {
            app.player.volume = ((p.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
            app.audio.set_volume(app.player.volume);
            if app.player.volume > 0.001 {
                app.unmuted_volume = app.player.volume;
            }
            if resp.clicked() {
                save = true;
            }
        }
    }
    // Save when the drag ends, even when the pointer left the slider.
    if resp.drag_stopped() {
        save = true;
    }
    if save {
        app.save();
    }
}

/// The floating player bar content, port of the web MiniPlayer: three aligned sections
/// (track, transport, utilities) over a slim seek bar. The transport stays centred and
/// controls fold into the More menu in the same order as the web player.
fn mini_player(app: &mut App, ui: &mut Ui) {
    let Some(item) = app.player.current().cloned() else {
        return;
    };
    let ctx = ui.ctx().clone();
    let avail = ui.available_width();
    let title_full = item.track.display_title();
    let artist_full = item.track.display_artist();
    let has_similar = !artist_full.trim().is_empty() && !title_full.trim().is_empty();
    let plan = plan_mini_player(avail, has_similar, true, app.store.settings.show_lyrics);
    let center_w = plan.center_width();
    let remaining = (avail - center_w).max(0.0);
    let left_w = remaining * 0.5;
    let right_w = remaining - left_w;
    let mut seek_frac: Option<f32> = None;
    let mut menu_action: Option<MiniMenuAction> = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        // Left: cover, title and artist/album, heart. The playing bars sit
        // right after the title text, like the web player.
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, 58.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(left_w);
                ui.spacing_mut().item_spacing.x = 10.0;
                let actual_key = current_item_cover_key(app, &item);
                let ctx = ui.ctx().clone();
                let key = app.player_cover_key(&ctx, actual_key.as_deref());
                cover_image(app, ui, key.as_deref(), 48.0, 10);
                let like_space = if plan.like { 10.0 + 40.0 } else { 0.0 };
                let text_w = (left_w - 48.0 - 10.0 - like_space).max(20.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, 48.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(text_w);
                        ui.add_space(5.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        let show_bars = app.player.playing && !app.player.buffering && text_w >= 70.0;
                        let bars_space = if show_bars { 10.0 + 8.0 } else { 0.0 };
                        let title_w = (text_w - bars_space).max(12.0);
                        let title_font = theme::semibold(14.0);
                        let title_text = fit_text_width(ui, &title_full, &title_font, title_w);
                        let title_galley = ui.painter().layout_no_wrap(title_text, title_font, theme::web::text());
                        let (title_rect, title_resp) = ui.allocate_exact_size(
                            egui::vec2(text_w, 20.0),
                            Sense::click(),
                        );
                        ui.painter().galley(
                            egui::pos2(title_rect.left(), title_rect.center().y - title_galley.size().y / 2.0),
                            title_galley.clone(),
                            theme::web::text(),
                        );
                        if show_bars {
                            let bx = title_rect.left() + title_galley.size().x + 8.0;
                            let bars_rect = egui::Rect::from_min_size(
                                egui::pos2(bx, title_rect.center().y - 5.0),
                                egui::vec2(10.0, 10.0),
                            );
                            let mut child = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(bars_rect)
                                    .layout(Layout::left_to_right(Align::Center)),
                            );
                            eq_bars(&mut child, 10.0, true);
                        }
                        if title_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let sub = if item.track.album.is_empty() {
                            artist_full.clone()
                        } else {
                            format!("{} · {}", artist_full, item.track.album)
                        };
                        let sub_font = egui::FontId::proportional(12.0);
                        let sub_text = fit_text_width(ui, &sub, &sub_font, text_w);
                        let sub_galley = ui.painter().layout_no_wrap(sub_text, sub_font, theme::web::muted());
                        let (sub_rect, sub_resp) = ui.allocate_exact_size(
                            egui::vec2(text_w, 16.0),
                            Sense::click(),
                        );
                        ui.painter().galley(
                            egui::pos2(sub_rect.left(), sub_rect.center().y - sub_galley.size().y / 2.0),
                            sub_galley,
                            theme::web::muted(),
                        );
                        if sub_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if title_resp.clicked() || sub_resp.clicked() {
                            app.push(Route::NowPlaying);
                        }
                    },
                );
                if plan.like {
                    let liked = app.liked(&item.track.id);
                    let tip = if liked { "Remove from liked songs" } else { "Add to liked songs" };
                    if flat_icon_button(ui, "favorite", tip, liked, true) {
                        app.toggle_like(ui.ctx(), &item.track.id);
                    }
                }
            },
        );
        // Center: transport, centred because both side sections get equal width.
        ui.allocate_ui_with_layout(
            egui::vec2(center_w, 58.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                transport(app, ui, plan);
            },
        );
        // Right: utilities, packed from the right edge inward.
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, 58.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if plan.hidden_any() {
                    let more = ui.add(
                        MaterialIconButton::standard("more_vert")
                            .label("More controls")
                            .icon_color(theme::web::text2()),
                    );
                    egui::Popup::menu(&more).show(|ui| {
                        ui.set_min_width(196.0);
                        let item_color = theme::web::text2();
                        let mut entry = |ui: &mut Ui, label: &str, ic: &str| -> bool {
                            ui.add(MaterialButton::text(label).leading_icon(ic).text_color(item_color))
                                .clicked()
                        };
                        if !plan.clock {
                            ui.label(
                                RichText::new(format!(
                                    "{} / {}",
                                    format_position(app.player.position_ms),
                                    format_position(app.player.duration_ms)
                                ))
                                .size(12.0)
                                .color(theme::web::muted()),
                            );
                            ui.separator();
                        }
                        if !plan.repeat {
                            let (label, ic) = match app.player.repeat {
                                crate::player::RepeatMode::Off => ("Repeat: off", "repeat"),
                                crate::player::RepeatMode::All => ("Repeat: all", "repeat"),
                                crate::player::RepeatMode::One => ("Repeat: one", "repeat_one"),
                            };
                            if entry(ui, label, ic) {
                                menu_action = Some(MiniMenuAction::Repeat);
                                ui.close();
                            }
                        }
                        if !plan.shuffle && entry(ui, "Shuffle", "shuffle") {
                            menu_action = Some(MiniMenuAction::Shuffle);
                            ui.close();
                        }
                        if !plan.like {
                            let liked = app.liked(&item.track.id);
                            let (label, ic) = if liked {
                                ("Remove from liked songs", "favorite")
                            } else {
                                ("Add to liked songs", "favorite_border")
                            };
                            if entry(ui, label, ic) {
                                menu_action = Some(MiniMenuAction::Like);
                                ui.close();
                            }
                        }
                        if !plan.up_next && entry(ui, "Up next", "queue_music") {
                            menu_action = Some(MiniMenuAction::UpNext);
                            ui.close();
                        }
                        if !plan.expand && entry(ui, "Open Now Playing", "expand_less") {
                            menu_action = Some(MiniMenuAction::NowPlaying);
                            ui.close();
                        }
                        if !plan.lyrics && entry(ui, "Lyrics", "lyrics") {
                            menu_action = Some(MiniMenuAction::Lyrics);
                            ui.close();
                        }
                        if !plan.similar && entry(ui, "Find similar", "auto_awesome") {
                            menu_action = Some(MiniMenuAction::Similar);
                            ui.close();
                        }
                        if !plan.close {
                            if plan.hidden_any() {
                                ui.separator();
                            }
                            if entry(ui, "Close the player", "close") {
                                menu_action = Some(MiniMenuAction::Close);
                                ui.close();
                            }
                        }
                    });
                }
                if plan.close && flat_icon_button(ui, "close", "Close the player", false, true) {
                    menu_action = Some(MiniMenuAction::Close);
                }
                if plan.expand && flat_icon_button(ui, "expand_less", "Open Now Playing", false, true) {
                    menu_action = Some(MiniMenuAction::NowPlaying);
                }
                if plan.volume_inline {
                    ui.allocate_ui_with_layout(
                        egui::vec2(96.0, 58.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            volume_control_style(
                                app,
                                ui,
                                64.0,
                                theme::web::muted(),
                                theme::web::text(),
                                theme::web::text(),
                            );
                        },
                    );
                } else if flat_icon_button(ui, "volume_up", "Mute / unmute", app.player.volume <= 0.001, true) {
                    app.player.volume = if app.player.volume > 0.001 {
                        let old = app.player.volume;
                        app.unmuted_volume = old;
                        0.0
                    } else {
                        app.unmuted_volume.clamp(0.05, 1.0)
                    };
                    app.audio.set_volume(app.player.volume);
                    app.save();
                }
                if plan.up_next && flat_icon_button(ui, "queue_music", "Up next", false, true) {
                    menu_action = Some(MiniMenuAction::UpNext);
                }
                if plan.lyrics && flat_icon_button(ui, "lyrics", "Lyrics", false, true) {
                    menu_action = Some(MiniMenuAction::Lyrics);
                }
                if plan.clock {
                    let (crect, _) = ui.allocate_exact_size(egui::vec2(80.0, 20.0), Sense::hover());
                    let clock_font = egui::FontId::monospace(12.0);
                    let text = format!(
                        "{} / {}",
                        format_position(app.player.position_ms),
                        format_position(app.player.duration_ms)
                    );
                    let text = fit_text_width(ui, &text, &clock_font, 80.0);
                    let galley = ui.painter().layout_no_wrap(
                        text,
                        clock_font,
                        theme::web::muted(),
                    );
                    ui.painter().galley(
                        egui::pos2(
                            crect.right() - galley.size().x,
                            crect.center().y - galley.size().y / 2.0,
                        ),
                        galley,
                        theme::web::muted(),
                    );
                }
            },
        );
    });
    if let Some(f) = seek_bar_style(
        ui,
        app.player.progress(),
        13.0,
        theme::web::raised(),
        theme::web::text(),
        theme::web::text(),
        4.0,
    ) {
        seek_frac = Some(f);
    }
    if let Some(f) = seek_frac {
        let pos = (f as f64 * app.player.duration_ms as f64) as i64;
        app.player.seek(pos);
    }
    match menu_action {
        Some(MiniMenuAction::Similar) => app.open_similar(&ctx, artist_full.clone(), title_full.clone()),
        Some(MiniMenuAction::Repeat) => app.player.cycle_repeat(),
        Some(MiniMenuAction::Shuffle) => app.player.toggle_shuffle(),
        Some(MiniMenuAction::Like) => app.toggle_like(&ctx, &item.track.id),
        Some(MiniMenuAction::UpNext) => {
            app.now_playing_tab = crate::app::NowPlayingTab::Queue;
            app.push(Route::NowPlaying);
        }
        Some(MiniMenuAction::NowPlaying) => app.push(Route::NowPlaying),
        Some(MiniMenuAction::Lyrics) => {
            app.now_playing_tab = crate::app::NowPlayingTab::Lyrics;
            app.push(Route::NowPlaying);
        }
        Some(MiniMenuAction::Close) => app.close_player(),
        None => {}
    }
}

/// Active cover key for the player's current song.
pub fn current_item_cover_key(app: &App, item: &QueueItem) -> Option<String> {
    if let Some(key) = app.cover_key_for_track(&item.track) {
        return Some(key);
    }
    if let Some(url) = item.cover_url.as_ref() {
        if !url.trim().is_empty() {
            return Some(format!("url:{}", url.trim()));
        }
    }
    None
}

#[allow(dead_code)]
pub fn muted(ui: &Ui) -> Color32 {
    m3(ui.ctx(), ColorRole::OnSurfaceVariant)
}

#[allow(dead_code)]
pub fn is_ready(app: &App, key: &str) -> bool {
    matches!(app.covers.get(key), Some(CoverState::Ready(_)))
}
