//! Colours picked from album artwork, ported from the web palette helper.
//! They tint the Now Playing backdrop and the equalizer controls.

use eframe::egui::Color32;

#[derive(Clone, Copy, Debug)]
pub struct CoverPalette {
    pub primary: Color32,
    pub secondary: Color32,
    pub soft: Color32,
    pub background: Color32,
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let r = r as f32 / 255.0;
    let g = g as f32 / 255.0;
    let b = b as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let k = |n: f32| (n + h / 30.0) % 12.0;
    let a = s * l.min(1.0 - l);
    let f = |n: f32| {
        let k = k(n);
        l - a * (-1.0f32).max((k - 3.0).min(9.0 - k).min(1.0))
    };
    (
        (f(0.0) * 255.0).round().clamp(0.0, 255.0) as u8,
        (f(8.0) * 255.0).round().clamp(0.0, 255.0) as u8,
        (f(4.0) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

struct Bucket {
    count: u32,
    r: f32,
    g: f32,
    b: f32,
    h: f32,
    s: f32,
    l: f32,
}

fn is_extreme(l: f32) -> bool {
    !(0.1..=0.95).contains(&l)
}

fn score(b: &Bucket) -> f32 {
    let chroma = b.s * (1.0 - (2.0 * b.l - 1.0).abs());
    let tone = if is_extreme(b.l) { 0.05 } else { 1.0 - (b.l - 0.5).abs() };
    b.count as f32 * (0.15 + chroma * 2.0) * tone
}

fn hue_distance(a: f32, b: f32) -> f32 {
    let d = (a - b).abs() % 360.0;
    if d > 180.0 { 360.0 - d } else { d }
}

fn tune(h: f32, s: f32, l: f32, min_l: f32, max_l: f32, min_s: f32, max_s: f32) -> Color32 {
    let sat = if s < 0.08 { s } else { s.clamp(min_s, max_s) };
    let (r, g, b) = hsl_to_rgb(h, sat, l.clamp(min_l, max_l));
    Color32::from_rgb(r, g, b)
}

/// RGBA pixels -> palette, or `None` when the image has no opaque pixels.
pub fn extract_palette(rgba: &[u8]) -> Option<CoverPalette> {
    let mut map: std::collections::HashMap<u32, (u32, f32, f32, f32)> = std::collections::HashMap::new();
    for px in rgba.chunks_exact(4) {
        if px[3] < 125 {
            continue;
        }
        let (r, g, b) = (px[0] as f32, px[1] as f32, px[2] as f32);
        let key = ((px[0] >> 4) as u32) << 8 | ((px[1] >> 4) as u32) << 4 | (px[2] >> 4) as u32;
        let e = map.entry(key).or_insert((0, 0.0, 0.0, 0.0));
        e.0 += 1;
        e.1 += r;
        e.2 += g;
        e.3 += b;
    }
    if map.is_empty() {
        return None;
    }
    let mut ranked: Vec<Bucket> = map
        .into_values()
        .map(|(count, sr, sg, sb)| {
            let (r, g, b) = (sr / count as f32, sg / count as f32, sb / count as f32);
            let (h, s, l) = rgb_to_hsl(r.round() as u8, g.round() as u8, b.round() as u8);
            Bucket { count, r, g, b, h, s, l }
        })
        .collect();
    ranked.sort_by(|a, b| score(b).partial_cmp(&score(a)).unwrap_or(std::cmp::Ordering::Equal));
    let main = ranked.first()?;
    let other = ranked.iter().skip(1).find(|c| {
        !is_extreme(c.l)
            && c.count as f32 >= main.count as f32 * 0.08
            && (hue_distance(c.h, main.h) > 28.0 || (c.l - main.l).abs() > 0.25)
    });
    let (ah, as_, al) = other
        .map(|c| (c.h, c.s, c.l))
        .unwrap_or(((main.h + 24.0) % 360.0, main.s, main.l - 0.15));
    Some(CoverPalette {
        primary: tune(main.h, main.s, main.l, 0.6, 0.76, 0.45, 1.0),
        secondary: tune(ah, as_, al, 0.5, 0.7, 0.35, 1.0),
        soft: tune(main.h, main.s * 0.7, 0.86, 0.84, 0.9, 0.0, 0.7),
        background: tune(main.h, main.s, 0.2, 0.16, 0.22, 0.0, 0.45),
    })
}

/// Fallback deep colour when a cover has no readable palette, like the web hue.
pub fn fallback_background(text: &str) -> Color32 {
    let mut hash: u32 = 0;
    for ch in text.chars() {
        hash = hash.wrapping_mul(31).wrapping_add(ch as u32);
    }
    let hue = (hash % 360) as f32;
    let (r, g, b) = hsl_to_rgb(hue, 0.06, 0.3);
    Color32::from_rgb(r, g, b)
}
