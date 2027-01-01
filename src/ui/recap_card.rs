//! Draws the "Your year in music" share card as a PNG with egui's fonts,
//! like the web recap canvas (1080 x 1920 story or 1080 x 1080 square).

use eframe::egui::{self, Color32, ColorImage, Context};
use image::{Rgba, RgbaImage};
use serde_json::Value;
use std::sync::Arc;

const ACCENT: [u8; 3] = [0x1a, 0xd0, 0x5c];
const DARK: [u8; 3] = [0x0b, 0x0c, 0x0e];
const TEXT: [u8; 3] = [0xec, 0xed, 0xef];
const MUTED: [u8; 3] = [0x8b, 0x8f, 0x98];
const FAINT: [u8; 3] = [0x5d, 0x61, 0x6a];

fn num(v: Option<&Value>, key: &str) -> f64 {
    v.and_then(|x| x.get(key))
        .and_then(|x| x.as_f64().or_else(|| x.as_i64().map(|n| n as f64)))
        .unwrap_or(0.0)
}

fn text<'a>(v: Option<&'a Value>, key: &str) -> &'a str {
    v.and_then(|x| x.get(key)).and_then(|x| x.as_str()).unwrap_or("")
}

fn arr<'a>(v: Option<&'a Value>, key: &str) -> &'a [Value] {
    v.and_then(|x| x.get(key))
        .and_then(|x| x.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[])
}

fn format_count(n: f64) -> String {
    let n = n.max(0.0).round() as u64;
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn month_name(month: u32, short: bool) -> &'static str {
    const LONG: [&str; 12] = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December",
    ];
    const SHORT: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    if short {
        SHORT[(month.saturating_sub(1) as usize).min(11)]
    } else {
        LONG[(month.saturating_sub(1) as usize).min(11)]
    }
}

/// `2026-12-21` -> `December 21, 2026`, or `December 21` without the year.
pub fn long_date(raw: &str, with_year: bool) -> String {
    let raw = raw.get(..10).unwrap_or(raw);
    let mut parts = raw.split('-');
    let year: i32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let month: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let day: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    if with_year && year > 0 {
        format!("{} {}, {}", month_name(month, false), day, year)
    } else {
        format!("{} {}", month_name(month, false), day)
    }
}

struct TextOp {
    galley: Arc<egui::Galley>,
    x_px: f32,
    baseline_px: f32,
    color: [u8; 3],
}

struct Card {
    ppp: f32,
    ops: Vec<TextOp>,
}

impl Card {
    fn layout(&self, ctx: &Context, text: &str, family: &'static str, size_px: f32) -> Arc<egui::Galley> {
        let font = egui::FontId::new((size_px / self.ppp).max(1.0), crate::theme::family(family));
        ctx.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font, Color32::WHITE))
    }

    fn measure(&self, ctx: &Context, text: &str, family: &'static str, size_px: f32) -> f32 {
        self.layout(ctx, text, family, size_px).size().x * self.ppp
    }

    fn fit_text(&self, ctx: &Context, text: &str, family: &'static str, size_px: f32, max_w: f32) -> String {
        if max_w <= 0.0 || self.measure(ctx, text, family, size_px) <= max_w {
            return text.to_string();
        }
        let chars: Vec<char> = text.chars().collect();
        let mut lo = 0usize;
        let mut hi = chars.len();
        while lo < hi {
            let mid = (lo + hi + 1) / 2;
            let candidate: String = chars[..mid].iter().collect::<String>().trim_end().to_string() + "…";
            if self.measure(ctx, &candidate, family, size_px) <= max_w {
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

    fn fit_size(&self, ctx: &Context, text: &str, family: &'static str, max_w: f32, max_size: f32, min_size: f32) -> f32 {
        let mut size = max_size;
        while size > min_size {
            if self.measure(ctx, text, family, size) <= max_w {
                return size;
            }
            size -= 2.0;
        }
        min_size
    }

    #[allow(clippy::too_many_arguments)]
    fn add_text(
        &mut self,
        ctx: &Context,
        text: &str,
        family: &'static str,
        size_px: f32,
        x: f32,
        baseline_y: f32,
        align: &str,
        color: [u8; 3],
        max_w: f32,
    ) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let fitted = self.fit_text(ctx, text, family, size_px, max_w);
        let galley = self.layout(ctx, &fitted, family, size_px);
        let width_px = galley.size().x * self.ppp;
        let left = match align {
            "center" => x - width_px / 2.0,
            "right" => x - width_px,
            _ => x,
        };
        self.ops.push(TextOp {
            galley,
            x_px: left,
            baseline_px: baseline_y,
            color,
        });
        width_px
    }
}

fn blend_px(img: &mut RgbaImage, x: i32, y: i32, c: [u8; 3], a: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 || a <= 0.0 {
        return;
    }
    let a = a.clamp(0.0, 1.0);
    let p = img.get_pixel_mut(x as u32, y as u32);
    let inv = 1.0 - a;
    p[0] = (c[0] as f32 * a + p[0] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    p[1] = (c[1] as f32 * a + p[1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    p[2] = (c[2] as f32 * a + p[2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    p[3] = 255;
}

fn corner_alpha(dx: f32, dy: f32, size: f32, radius: f32) -> f32 {
    if dx < 0.0 || dy < 0.0 || dx > size || dy > size {
        return 0.0;
    }
    let r = radius;
    let cx = if dx < r { r } else if dx > size - r { size - r } else { dx };
    let cy = if dy < r { r } else if dy > size - r { size - r } else { dy };
    let dist = ((dx - cx).powi(2) + (dy - cy).powi(2)).sqrt();
    (r - dist + 0.5).clamp(0.0, 1.0)
}

fn draw_rounded_art(canvas: &mut RgbaImage, x: f32, y: f32, size: f32, radius: f32, art: Option<&RgbaImage>) {
    let size_i = size.round() as i32;
    let x0 = x.round() as i32;
    let y0 = y.round() as i32;
    let base = canvas.get_pixel(x0.max(0) as u32, y0.max(0) as u32);
    let _ = base;
    match art {
        Some(img) => {
            let src_n = img.width().min(img.height()).max(1);
            let sx = (img.width() - src_n) / 2;
            let sy = (img.height() - src_n) / 2;
            for dy in 0..size_i {
                for dx in 0..size_i {
                    let cov = corner_alpha(dx as f32 + 0.5, dy as f32 + 0.5, size, radius);
                    if cov <= 0.0 {
                        continue;
                    }
                    let u = ((dx as f32 + 0.5) / size * src_n as f32).floor() as u32;
                    let v = ((dy as f32 + 0.5) / size * src_n as f32).floor() as u32;
                    let p = img.get_pixel(sx + u.min(src_n - 1), sy + v.min(src_n - 1));
                    blend_px(canvas, x0 + dx, y0 + dy, [p[0], p[1], p[2]], cov * (p[3] as f32 / 255.0));
                }
            }
        }
        None => {
            for dy in 0..size_i {
                for dx in 0..size_i {
                    let cov = corner_alpha(dx as f32 + 0.5, dy as f32 + 0.5, size, radius);
                    if cov <= 0.0 {
                        continue;
                    }
                    let t = (dx as f32 + dy as f32) / (2.0 * size);
                    let a = (1.0 - 0.65 * t) * cov;
                    blend_px(canvas, x0 + dx, y0 + dy, ACCENT, a);
                }
            }
        }
    }
}

fn draw_text_op(canvas: &mut RgbaImage, atlas: &ColorImage, ppp: f32, op: &TextOp) {
    let Some(first_row) = op.galley.rows.first() else {
        return;
    };
    let Some(first_glyph) = first_row.row.glyphs.first() else {
        return;
    };
    let galley_baseline = first_row.pos.y + first_glyph.pos.y;
    let row_origin_y = (op.baseline_px / ppp) - galley_baseline;
    for row in &op.galley.rows {
        for glyph in &row.row.glyphs {
            let uv = glyph.uv_rect;
            if uv.is_nothing() {
                continue;
            }
            let left_logical = (op.x_px / ppp) + row.pos.x + glyph.pos.x + uv.offset.x;
            let top_logical = row_origin_y + row.pos.y + glyph.pos.y + uv.offset.y;
            let x0 = (left_logical * ppp).round() as i32;
            let y0 = (top_logical * ppp).round() as i32;
            let w_px = (uv.size.x * ppp).round().max(1.0) as i32;
            let h_px = (uv.size.y * ppp).round().max(1.0) as i32;
            let sw = (uv.max[0] - uv.min[0]) as i32;
            let sh = (uv.max[1] - uv.min[1]) as i32;
            if sw <= 0 || sh <= 0 {
                continue;
            }
            let aw = atlas.width() as i32;
            let ah = atlas.height() as i32;
            for dy in 0..h_px {
                for dx in 0..w_px {
                    let sx = uv.min[0] as i32 + ((dx as f32 + 0.5) / w_px as f32 * sw as f32) as i32;
                    let sy = uv.min[1] as i32 + ((dy as f32 + 0.5) / h_px as f32 * sh as f32) as i32;
                    if sx < 0 || sy < 0 || sx >= aw || sy >= ah {
                        continue;
                    }
                    let p = atlas.pixels[(sy * aw + sx) as usize];
                    let a = p.a() as f32 / 255.0;
                    if a > 0.0 {
                        blend_px(canvas, x0 + dx, y0 + dy, op.color, a);
                    }
                }
            }
        }
    }
}

/// Render one share card PNG. `format` is 0 for story and 1 for square.
pub fn render(
    ctx: &Context,
    data: &Value,
    year: i32,
    format: usize,
    art: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    let ppp = ctx.pixels_per_point().max(0.5);
    let mut card = Card { ppp, ops: Vec::new() };

    let (w, h, margin, brand_y, heading_y, heading_size, heading_min, since_y, since_size) = if format == 1 {
        (1080.0f32, 1080.0f32, 72.0f32, 112.0f32, 214.0f32, 80.0f32, 48.0f32, 266.0f32, 30.0f32)
    } else {
        (1080.0f32, 1920.0f32, 88.0f32, 150.0f32, 290.0f32, 100.0f32, 56.0f32, 350.0f32, 36.0f32)
    };
    let (art_x, art_y, art_size, art_radius) = if format == 1 {
        (72.0f32, 306.0f32, 360.0f32, 32.0f32)
    } else {
        (280.0f32, 392.0f32, 520.0f32, 44.0f32)
    };
    let (top_x, top_align, top_label_y, top_name_y, top_size, top_width) = if format == 1 {
        (72.0f32, "left", 720.0f32, 772.0f32, 46.0f32, 360.0f32)
    } else {
        (540.0f32, "center", 992.0f32, 1068.0f32, 64.0f32, 904.0f32)
    };
    let (min_x, min_y, min_size, min_label_y, min_width) = if format == 1 {
        (72.0f32, 868.0f32, 60.0f32, 906.0f32, 360.0f32)
    } else {
        (88.0f32, 1192.0f32, 84.0f32, 1242.0f32, 432.0f32)
    };
    let (gen_x, gen_y, gen_size, gen_label_y, gen_width) = if format == 1 {
        (72.0f32, 968.0f32, 40.0f32, 1004.0f32, 360.0f32)
    } else {
        (560.0f32, 1192.0f32, 54.0f32, 1242.0f32, 432.0f32)
    };
    let (artists_x, artists_y, artists_first, artists_step, artists_size, artists_width) = if format == 1 {
        (488.0f32, 330.0f32, 56.0f32, 50.0f32, 32.0f32, 520.0f32)
    } else {
        (88.0f32, 1340.0f32, 70.0f32, 88.0f32, 38.0f32, 432.0f32)
    };
    let (songs_x, songs_y, songs_first, songs_step, songs_size, songs_sub, songs_width) = if format == 1 {
        (488.0f32, 650.0f32, 56.0f32, 66.0f32, 32.0f32, 24.0f32, 520.0f32)
    } else {
        (560.0f32, 1340.0f32, 70.0f32, 88.0f32, 38.0f32, 28.0f32, 432.0f32)
    };

    let totals = data.get("totals");
    let seconds = num(totals, "seconds");
    let minutes = (seconds.max(0.0) / 60.0).floor();
    let year_num = data.get("year").and_then(|v| v.as_i64()).unwrap_or(year as i64);
    let heading = format!("My {year_num} in music");
    let since = data.get("since").and_then(|v| v.as_str()).unwrap_or("").trim();
    let since_line = if since.is_empty() {
        String::new()
    } else {
        format!("Since {}", long_date(since, true))
    };
    let top_artists = arr(Some(data), "top_artists");
    let top_artist = text(top_artists.first(), "name");
    let genres = arr(Some(data), "genres");
    let mut genre = text(genres.first(), "name").to_string();
    if genre.is_empty() {
        genre = "—".to_string();
    }
    let artists: Vec<String> = top_artists.iter().take(5).map(|v| text(Some(v), "name").to_string()).collect();
    let songs: Vec<(String, String)> = arr(Some(data), "top_songs")
        .iter()
        .take(5)
        .map(|v| (text(Some(v), "title").to_string(), text(Some(v), "artist").to_string()))
        .collect();
    let content_w = w - margin * 2.0;

    // Brand row.
    card.add_text(ctx, "Downtify", "sora-bold", 40.0, margin + 42.0, brand_y, "left", TEXT, content_w / 2.0);
    card.add_text(ctx, &year_num.to_string(), "sora-bold", 40.0, w - margin, brand_y, "right", MUTED, content_w / 2.0 - 60.0);
    let heading_fit = card.fit_size(ctx, &heading, "sora-bold", content_w, heading_size, heading_min);
    card.add_text(ctx, &heading, "sora-bold", heading_fit, margin, heading_y, "left", TEXT, content_w);
    if !since_line.is_empty() {
        card.add_text(ctx, &since_line, "dm-medium", since_size, margin, since_y, "left", MUTED, content_w);
    }

    // Top artist block.
    card.add_text(
        ctx,
        "Top artist",
        "dm-semibold",
        (top_size * 0.5).round(),
        top_x,
        top_label_y,
        top_align,
        ACCENT,
        top_width,
    );
    let artist_fit = card.fit_size(
        ctx,
        top_artist,
        "sora-bold",
        top_width,
        top_size,
        (top_size * 0.6).round(),
    );
    card.add_text(ctx, top_artist, "sora-bold", artist_fit, top_x, top_name_y, top_align, ACCENT, top_width);

    // Minutes and top genre.
    card.add_text(ctx, &format_count(minutes), "sora-bold", min_size, min_x, min_y, "left", ACCENT, min_width);
    card.add_text(ctx, "minutes listened", "dm-medium", 30.0, min_x, min_label_y, "left", MUTED, min_width);
    let genre_fit = card.fit_size(ctx, &genre, "sora-bold", gen_width, gen_size, (gen_size * 0.6).round());
    card.add_text(ctx, &genre, "sora-bold", genre_fit, gen_x, gen_y, "left", ACCENT, gen_width);
    card.add_text(ctx, "Top genre", "dm-medium", 30.0, gen_x, gen_label_y, "left", MUTED, gen_width);

    // Top lists.
    let draw_list_header = |card: &mut Card, title: &str, x: f32, y: f32, size: f32, width: f32| {
        card.add_text(
            ctx,
            title,
            "dm-semibold",
            (size * 0.8).round(),
            x,
            y,
            "left",
            ACCENT,
            width,
        );
    };
    draw_list_header(&mut card, "Top artists", artists_x, artists_y, artists_size, artists_width);
    for (i, name) in artists.iter().enumerate() {
        let row_y = artists_y + artists_first + i as f32 * artists_step;
        let num_w = (artists_size * 1.35).round();
        card.add_text(
            ctx,
            &(i + 1).to_string(),
            "sora-bold",
            artists_size,
            artists_x,
            row_y,
            "left",
            FAINT,
            num_w,
        );
        card.add_text(
            ctx,
            name,
            "dm-semibold",
            artists_size,
            artists_x + num_w,
            row_y,
            "left",
            TEXT,
            artists_width - num_w,
        );
    }
    draw_list_header(&mut card, "Top songs", songs_x, songs_y, songs_size, songs_width);
    for (i, (title, artist)) in songs.iter().enumerate() {
        let row_y = songs_y + songs_first + i as f32 * songs_step;
        let num_w = (songs_size * 1.35).round();
        card.add_text(
            ctx,
            &(i + 1).to_string(),
            "sora-bold",
            songs_size,
            songs_x,
            row_y,
            "left",
            FAINT,
            num_w,
        );
        card.add_text(
            ctx,
            title,
            "dm-semibold",
            songs_size,
            songs_x + num_w,
            row_y,
            "left",
            TEXT,
            songs_width - num_w,
        );
        if !artist.is_empty() {
            card.add_text(
                ctx,
                artist,
                "dm-medium",
                songs_sub,
                songs_x + num_w,
                row_y + (songs_sub * 1.25).round(),
                "left",
                MUTED,
                songs_width - num_w,
            );
        }
    }

    // Fallback music note when there is no top artist art.
    let art_img = art.and_then(|bytes| image::load_from_memory(bytes).ok().map(|img| img.to_rgba8()));
    if art_img.is_none() {
        card.add_text(
            ctx,
            "♪",
            "sora-bold",
            (art_size * 0.34).round(),
            art_x + art_size / 2.0,
            art_y + art_size * 0.62,
            "center",
            DARK,
            art_size * 0.8,
        );
    }

    // Background with the two accent glows.
    let mut canvas = RgbaImage::from_pixel(w as u32, h as u32, Rgba([DARK[0], DARK[1], DARK[2], 255]));
    for y in 0..h as u32 {
        for x in 0..w as u32 {
            let px = x as f32;
            let py = y as f32;
            let d1 = ((px - w * 0.85).powi(2) + py.powi(2)).sqrt();
            let a1 = 0.42 * (1.0 - d1 / w).clamp(0.0, 1.0);
            let d2 = ((px - 0.0).powi(2) + (py - h).powi(2)).sqrt();
            let a2 = 0.16 * (1.0 - d2 / (w * 0.8)).clamp(0.0, 1.0);
            let mut c = DARK;
            for (base, target) in c.iter_mut().zip(ACCENT.iter()) {
                let v = *base as f32;
                let v = v * (1.0 - a1) + *target as f32 * a1;
                let v = v * (1.0 - a2) + *target as f32 * a2;
                *base = v.clamp(0.0, 255.0) as u8;
            }
            canvas.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]));
        }
    }

    // Brand dot.
    let dot_cx = (margin + 14.0).round() as i32;
    let dot_cy = (brand_y - 13.0).round() as i32;
    for dy in -14..=14 {
        for dx in -14..=14 {
            let d = ((dx * dx + dy * dy) as f32).sqrt();
            let a = (14.0 - d + 0.5).clamp(0.0, 1.0);
            if a > 0.0 {
                blend_px(&mut canvas, dot_cx + dx, dot_cy + dy, ACCENT, a);
            }
        }
    }

    draw_rounded_art(&mut canvas, art_x, art_y, art_size, art_radius, art_img.as_ref());

    // Draw all text with the final font atlas.
    let atlas = ctx.fonts(|f| f.image());
    for op in &card.ops {
        draw_text_op(&mut canvas, &atlas, ppp, op);
    }

    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(canvas)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out)
}
