//! Stats — the signed-in account's listening and download history, like the
//! web StatsView. Answers are cached on disk so they still show offline.

use crate::app::{App, Route};
use crate::theme::web as t;
use crate::ui::web_widgets::{MaterialButton, MaterialIconButton};
use eframe::egui::{self, Align, ColorImage, Layout, RichText, Sense, Stroke, TextureOptions, Ui};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

const PERIODS: [u32; 5] = [7, 30, 90, 365, 0];

fn num(v: Option<&Value>, key: &str) -> f64 {
    v.and_then(|x| x.get(key))
        .and_then(|x| x.as_f64().or_else(|| x.as_i64().map(|n| n as f64)))
        .unwrap_or(0.0)
}

fn text<'a>(v: Option<&'a Value>, key: &str) -> &'a str {
    v.and_then(|x| x.get(key)).and_then(|x| x.as_str()).unwrap_or("")
}

/// Like `Ui::columns`, with an explicit gap between the columns.
/// The parent's normal spacing stays in effect inside each column.
fn columns_gap<R>(
    ui: &mut Ui,
    num_columns: usize,
    gap: f32,
    add_contents: impl FnOnce(&mut [Ui]) -> R,
) -> R {
    let total_gap = gap * (num_columns.saturating_sub(1)) as f32;
    let column_width = ((ui.available_width() - total_gap) / num_columns.max(1) as f32).max(1.0);
    let top_left = ui.cursor().min;
    let mut columns: Vec<Ui> = (0..num_columns)
        .map(|idx| {
            let pos = top_left + egui::vec2(idx as f32 * (column_width + gap), 0.0);
            let child_rect = egui::Rect::from_min_max(
                pos,
                egui::pos2(pos.x + column_width, ui.max_rect().right_bottom().y),
            );
            let mut col = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(child_rect)
                    .layout(Layout::top_down_justified(Align::LEFT)),
            );
            col.set_width(column_width);
            col
        })
        .collect();
    let result = add_contents(&mut columns[..]);
    let mut max_width = column_width;
    let mut max_height = 0.0_f32;
    for column in &columns {
        max_width = max_width.max(column.min_rect().width());
        max_height = column.min_size().y.max(max_height);
    }
    let total_required_width = total_gap + max_width * num_columns as f32;
    let size = egui::vec2(ui.available_width().max(total_required_width), max_height);
    ui.advance_cursor_after_rect(egui::Rect::from_min_size(top_left, size));
    result
}

fn arr<'a>(v: Option<&'a Value>, key: &str) -> &'a [Value] {
    v.and_then(|x| x.get(key))
        .and_then(|x| x.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[])
}

fn fmt_count(n: f64) -> String {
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

fn fmt_time(seconds: f64) -> String {
    let mins = (seconds.max(0.0) / 60.0).round() as u64;
    let hours = mins / 60;
    let rem = mins % 60;
    if hours > 0 {
        format!("{hours}h {rem}m")
    } else {
        format!("{rem}m")
    }
}

fn fmt_bytes(bytes: f64) -> String {
    let b = bytes.max(0.0);
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = b;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", value.round() as u64, UNITS[unit])
    } else if value >= 100.0 {
        format!("{:.0} {}", value, UNITS[unit])
    } else if value >= 10.0 {
        format!("{:.1} {}", value, UNITS[unit])
    } else {
        format!("{:.2} {}", value, UNITS[unit])
    }
}

fn period_label(days: u32) -> &'static str {
    match days {
        0 => "All time",
        7 => "7 days",
        30 => "30 days",
        90 => "90 days",
        365 => "365 days",
        _ => "30 days",
    }
}

fn chip(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let font = if selected { crate::theme::semibold(13.5) } else { crate::theme::medium(13.5) };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t::text());
    let w = galley.size().x + 28.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w.ceil(), 36.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if selected { t::raised() } else if hovered { t::surface() } else { t::surface2() };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(10), bg);
    if selected {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(10),
            Stroke::new(1.0, t::line3()),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        if selected { t::text() } else { t::text2() },
    );
    resp.clicked()
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> egui::InnerResponse<()> {
    egui::Frame::new()
        .fill(t::surface())
        .stroke(Stroke::new(1.0, t::line2()))
        .shadow(t::shadow_cover())
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        })
}

fn paint_tile(ui: &mut Ui, rect: egui::Rect, label: &str, value: &str, hint: Option<&str>) {
    let p = ui.painter();
    p.add(egui::Shape::Rect(
        t::shadow_cover().as_shape(rect, egui::CornerRadius::same(14)),
    ));
    p.rect_filled(rect, egui::CornerRadius::same(14), t::surface());
    p.rect_stroke(
        rect,
        egui::CornerRadius::same(14),
        Stroke::new(1.0, t::line2()),
        egui::StrokeKind::Inside,
    );
    let x = rect.left() + 14.0;
    p.text(
        egui::pos2(x, rect.top() + 16.0),
        egui::Align2::LEFT_CENTER,
        label.to_uppercase(),
        crate::theme::semibold(10.5),
        t::faint(),
    );
    p.text(
        egui::pos2(x, rect.top() + 39.0),
        egui::Align2::LEFT_CENTER,
        value,
        crate::theme::semibold(21.0),
        t::text(),
    );
    if let Some(hint) = hint {
        p.text(
            egui::pos2(x, rect.top() + 62.0),
            egui::Align2::LEFT_CENTER,
            hint,
            crate::theme::medium(11.0),
            t::muted(),
        );
    }
}

fn bar(ui: &mut Ui, share: f64) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, egui::CornerRadius::same(3), t::surface2());
    let fill_w = (w * share.clamp(0.02, 1.0) as f32).max(3.0);
    let fill = egui::Rect::from_min_size(rect.min, egui::vec2(fill_w, 6.0));
    ui.painter().rect_filled(fill, egui::CornerRadius::same(3), t::accent());
}

fn rank_row(ui: &mut Ui, rank: usize, name: &str, detail: &str, figure: &str, share: f64) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.allocate_ui_with_layout(
            egui::vec2(20.0, 20.0),
            Layout::left_to_right(Align::Min),
            |ui| {
                ui.label(RichText::new(rank.to_string()).size(12.5).color(t::faint()));
            },
        );
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 4.0).max(60.0));
            ui.horizontal(|ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(name).size(14.0).strong().color(t::text()))
                            .truncate()
                            .selectable(false),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(figure).size(12.5).color(t::muted()));
                    });
                });
            });
            if !detail.is_empty() {
                ui.add(
                    egui::Label::new(RichText::new(detail).size(12.0).color(t::muted()))
                        .truncate()
                        .selectable(false),
                );
            }
            ui.add_space(4.0);
            bar(ui, share);
        });
    });
    ui.add_space(10.0);
}

fn activity_chart(ui: &mut Ui, series: &[Value]) {
    if series.is_empty() {
        ui.label(RichText::new("No activity in this period.").size(14.0).color(t::muted()));
        return;
    }
    let max_plays = series
        .iter()
        .map(|v| num(Some(v), "plays"))
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let max_songs = series
        .iter()
        .map(|v| num(Some(v), "songs"))
        .fold(0.0_f64, f64::max)
        .max(1.0);

    let draw_bars = |ui: &mut Ui, key: &str, max: f64, height: f32, color: egui::Color32| {
        let w = ui.available_width().max(40.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, height), Sense::hover());
        let n = series.len();
        if n == 0 {
            return;
        }
        let slot = rect.width() / n as f32;
        let bw = (slot * 0.72).max(1.5);
        for (i, row) in series.iter().enumerate() {
            let value = num(Some(row), key);
            let frac = (value / max).clamp(0.0, 1.0) as f32;
            let h = (rect.height() * frac).max(if value > 0.0 { 3.0 } else { 2.0 });
            let x = rect.left() + i as f32 * slot + (slot - bw) / 2.0;
            let bar = egui::Rect::from_min_size(egui::pos2(x, rect.bottom() - h), egui::vec2(bw, h));
            let alpha = if value > 0.0 { 255 } else { 40 };
            let c = egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
            ui.painter().rect_filled(bar, egui::CornerRadius::same(2), c);
        }
    };

    ui.label(
        RichText::new("PLAYS")
            .font(crate::theme::semibold(10.5))
            .color(t::faint()),
    );
    ui.add_space(4.0);
    draw_bars(ui, "plays", max_plays, 96.0, t::accent());
    ui.add_space(14.0);
    ui.label(
        RichText::new("SONGS DOWNLOADED")
            .font(crate::theme::semibold(10.5))
            .color(t::faint()),
    );
    ui.add_space(4.0);
    draw_bars(ui, "songs", max_songs, 50.0, t::muted());
    ui.add_space(8.0);
    let first = text(series.first(), "start");
    let last = text(series.last(), "end");
    ui.horizontal(|ui| {
        ui.label(RichText::new(first).size(11.0).color(t::faint()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(last).size(11.0).color(t::faint()));
        });
    });
}

fn today_year_month() -> (i32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let local_secs = secs + crate::network::utc_offset_minutes() as i64 * 60;
    let z = local_secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let mut y = yoe as i32 + era as i32 * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    if m <= 2 {
        y += 1;
    }
    (y, m)
}

fn summary_years(data: &Value) -> Vec<i32> {
    let list: Vec<i32> = arr(Some(data), "years")
        .iter()
        .filter_map(|v| v.as_i64().map(|n| n as i32))
        .collect();
    let (current, month) = today_year_month();
    let prev = current - 1;
    let mut out = Vec::new();
    if list.contains(&prev) && (month == 1 || !list.contains(&current)) {
        out.push(prev);
    }
    if list.contains(&current) {
        out.push(current);
    }
    out
}

fn year_options(data: &Value, selected: i32) -> Vec<i32> {
    let mut years: Vec<i32> = arr(Some(data), "years")
        .iter()
        .filter_map(|v| v.as_i64().map(|n| n as i32))
        .collect();
    years.push(selected);
    years.sort_unstable_by(|a, b| b.cmp(a));
    years.dedup();
    years
}

fn short_date(raw: &str) -> String {
    let raw = raw.get(..10).unwrap_or(raw);
    let mut parts = raw.split('-');
    let _year: i32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let month: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let day: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    const SHORT: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!("{} {}", SHORT[(month.saturating_sub(1) as usize).min(11)], day)
}

fn plays_label(n: f64) -> String {
    let n = n.max(0.0).round() as u64;
    if n == 1 {
        "1 play".to_string()
    } else {
        format!("{} plays", fmt_count(n as f64))
    }
}

fn songs_label(n: f64) -> String {
    let n = n.max(0.0).round() as u64;
    if n == 1 {
        "1 song".to_string()
    } else {
        format!("{} songs", fmt_count(n as f64))
    }
}

fn year_card(ui: &mut Ui, year: i32, width: f32) -> bool {
    let tx = 76.0;
    let text_w = (width - tx - 46.0).max(80.0);
    let title_text = format!("Your {year} in music");
    let title_galley = ui.painter().layout(
        title_text,
        crate::theme::display_semibold(16.0),
        t::text(),
        text_w,
    );
    let body_galley = ui.painter().layout(
        "Your top artists, songs and genres, and how much you listened.".to_string(),
        crate::theme::medium(13.0),
        t::muted(),
        text_w,
    );
    let text_h = title_galley.size().y + 2.0 + body_galley.size().y;
    let height = (text_h + 32.0).max(86.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let p = ui.painter();
    p.add(egui::Shape::Rect(
        t::shadow_cover().as_shape(rect, egui::CornerRadius::same(16)),
    ));
    p.rect_filled(rect, egui::CornerRadius::same(16), t::surface());
    crate::ui::paint_card_glow(ui, rect, 16.0, false);
    p.rect_stroke(
        rect,
        egui::CornerRadius::same(16),
        Stroke::new(1.0, if hovered { t::line3() } else { t::line2() }),
        egui::StrokeKind::Inside,
    );
    crate::app_mcp::element(ui, "card", &format!("Your {year} in music"), rect, true, false);
    let ic_center = egui::pos2(rect.left() + 40.0, rect.center().y);
    p.add(egui::Shape::Rect(
        t::shadow_accent_large().as_shape(
            egui::Rect::from_center_size(ic_center, egui::vec2(44.0, 44.0)),
            egui::CornerRadius::same(255),
        ),
    ));
    p.circle_filled(ic_center, 22.0, t::accent());
    crate::ui::icons::paint_icon(
        ui,
        egui::Rect::from_center_size(ic_center, egui::vec2(20.0, 20.0)),
        "sparkle",
        t::on_accent(),
    );
    let top = rect.center().y - text_h / 2.0;
    let title_h = title_galley.size().y;
    p.galley(egui::pos2(rect.left() + tx, top), title_galley, t::text());
    p.galley(
        egui::pos2(rect.left() + tx, top + title_h + 2.0),
        body_galley,
        t::muted(),
    );
    crate::ui::icons::paint_icon(
        ui,
        egui::Rect::from_center_size(egui::pos2(rect.right() - 22.0, rect.center().y), egui::vec2(18.0, 18.0)),
        "chevron-right",
        t::muted(),
    );
    resp.clicked()
}

fn back_link(ui: &mut Ui) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(72.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    crate::ui::icons::paint_icon(
        ui,
        egui::Rect::from_center_size(egui::pos2(rect.left() + 7.5, rect.center().y), egui::vec2(15.0, 15.0)),
        "chevron-left",
        if resp.hovered() { t::text2() } else { t::muted() },
    );
    ui.painter().text(
        egui::pos2(rect.left() + 20.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Stats",
        crate::theme::medium(13.0),
        if resp.hovered() { t::text2() } else { t::muted() },
    );
    resp.clicked()
}

fn year_select(ui: &mut Ui, year: i32, options: &[i32]) -> Option<i32> {
    let mut picked = None;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(150.0, 40.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let p = ui.painter();
    p.rect_filled(rect, egui::CornerRadius::same(10), if hovered { t::surface2() } else { t::surface() });
    p.rect_stroke(
        rect,
        egui::CornerRadius::same(10),
        Stroke::new(1.0, if hovered { t::line3() } else { t::line2() }),
        egui::StrokeKind::Inside,
    );
    crate::ui::icons::paint_icon(
        ui,
        egui::Rect::from_center_size(egui::pos2(rect.left() + 22.0, rect.center().y), egui::vec2(16.0, 16.0)),
        "calendar",
        t::muted(),
    );
    p.text(
        egui::pos2(rect.left() + 42.0, rect.center().y - 8.0),
        egui::Align2::LEFT_CENTER,
        "Year",
        crate::theme::semibold(9.5),
        t::faint(),
    );
    p.text(
        egui::pos2(rect.left() + 42.0, rect.center().y + 8.0),
        egui::Align2::LEFT_CENTER,
        year.to_string(),
        crate::theme::semibold(14.0),
        t::text(),
    );
    crate::ui::icons::paint_icon(
        ui,
        egui::Rect::from_center_size(egui::pos2(rect.right() - 18.0, rect.center().y), egui::vec2(16.0, 16.0)),
        "chevron-down",
        t::muted(),
    );
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(110.0);
        for y in options {
            let selected = *y == year;
            let resp = ui.add(
                MaterialButton::text(y.to_string())
                    .leading_icon(if selected { "check" } else { "calendar" })
                    .text_color(if selected { t::text() } else { t::text2() }),
            );
            if resp.clicked() {
                picked = Some(*y);
                ui.close();
            }
        }
    });
    picked
}

fn recap_list_card(app: &mut App, ui: &mut Ui, title: &str, rows: &[Value], kind: usize) {
    card(ui, |ui| {
        ui.label(
            RichText::new(title)
                .font(crate::theme::semibold(15.0))
                .color(t::text()),
        );
        ui.add_space(10.0);
        let (ic, corner, round) = match kind {
            0 => ("user", if rows.is_empty() { 8 } else { 24 }, true),
            1 => ("music", 8, false),
            _ => ("disc", 8, false),
        };
        if rows.is_empty() {
            ui.label(RichText::new("No plays in this period.").size(13.5).color(t::muted()));
        }
        for (i, row) in rows.iter().take(10).enumerate() {
            let name = match kind {
                1 => text(Some(row), "title").to_string(),
                _ => text(Some(row), "name").to_string(),
            };
            let detail = match kind {
                0 => String::new(),
                1 => text(Some(row), "artist").to_string(),
                _ => text(Some(row), "artist").to_string(),
            };
            let cover = text(Some(row), "cover_file");
            let key = (!cover.is_empty()).then(|| format!("coverfile:{cover}"));
            let plays = num(Some(row), "plays");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(18.0, 48.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        ui.label(RichText::new((i + 1).to_string()).size(13.0).color(t::faint()));
                    },
                );
                crate::ui::cover_image_icon(app, ui, key.as_deref(), 48.0, corner, ic);
                let text_w = (ui.available_width() - 68.0).max(60.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, 48.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(text_w);
                        ui.add_space(7.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add(
                            egui::Label::new(
                                RichText::new(&name)
                                    .font(crate::theme::medium(14.0))
                                    .color(t::text()),
                            )
                            .truncate()
                            .selectable(false),
                        );
                        if !detail.is_empty() {
                            ui.add(
                                egui::Label::new(RichText::new(&detail).size(12.5).color(t::muted()))
                                    .truncate()
                                    .selectable(false),
                            );
                        }
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(plays_label(plays)).size(13.0).color(t::muted()));
                });
            });
            ui.add_space(10.0);
            let _ = round;
        }
    });
}

fn month_chart(ui: &mut Ui, months: &[Value]) {
    let count = months.len().min(12).max(1);
    let values: Vec<f64> = (0..count).map(|i| num(months.get(i), "plays")).collect();
    let max_plays = values.iter().cloned().fold(0.0_f64, f64::max).max(1.0);
    let top_idx = (0..count).max_by(|&a, &b| {
        values[a]
            .partial_cmp(&values[b])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| num(months.get(a), "seconds").partial_cmp(&num(months.get(b), "seconds")).unwrap_or(std::cmp::Ordering::Equal))
    }).filter(|&i| values[i] > 0.0);
    let w = ui.available_width().max(40.0);
    let h = 160.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
    let slot = rect.width() / count as f32;
    let bw = (slot * 0.8).max(2.0);
    for i in 0..count {
        let frac = (values[i] / max_plays).clamp(0.0, 1.0) as f32;
        let bh = (h * frac).max(if frac > 0.0 { h * 0.02 } else { 2.0 });
        let x = rect.left() + i as f32 * slot + (slot - bw) / 2.0;
        let bar = egui::Rect::from_min_size(egui::pos2(x, rect.bottom() - bh), egui::vec2(bw, bh));
        let alpha = if Some(i) == top_idx {
            255
        } else if values[i] > 0.0 {
            115
        } else {
            38
        };
        let c = egui::Color32::from_rgba_unmultiplied(t::accent().r(), t::accent().g(), t::accent().b(), alpha);
        ui.painter().rect_filled(bar, egui::CornerRadius::same(2), c);
    }
    let (lrect, _) = ui.allocate_exact_size(egui::vec2(w, 20.0), Sense::hover());
    const INITIALS: [&str; 12] = ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"];
    for (i, initial) in INITIALS.iter().take(count).enumerate() {
        let cx = lrect.left() + (i as f32 + 0.5) * (lrect.width() / count as f32);
        let top = top_idx == Some(i);
        ui.painter().text(
            egui::pos2(cx, lrect.center().y),
            egui::Align2::CENTER_CENTER,
            *initial,
            if top { crate::theme::semibold(11.0) } else { crate::theme::medium(11.0) },
            if top { t::accent() } else { t::faint() },
        );
    }
}

pub fn show(app: &mut App, ui: &mut Ui) {
    if app.stats.data.is_none() && !app.stats.loading && !app.stats.cache_loading && app.stats.error.is_none() {
        let days = app.stats.days;
        app.load_stats(ui.ctx(), days, false);
    }
    let ctx = ui.ctx().clone();
    egui::ScrollArea::vertical()
        .id_salt("stats-page")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Stats").font(crate::theme::display(32.0)).color(t::text()));
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("What you listen to and what you download.")
                            .size(13.5)
                            .color(t::muted()),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if app.stats.data.as_ref().and_then(|d| d.get("tracked_since")).is_some() {
                        if !app.stats.clearing
                            && ui
                                .add(MaterialButton::text("Clear").leading_icon("trash"))
                                .clicked()
                        {
                            app.stats.confirm_clear = true;
                        }
                    }
                    if !app.stats.loading
                        && ui
                            .add(MaterialIconButton::standard("refresh").label("Refresh"))
                            .clicked()
                    {
                        app.load_stats_force(&ctx);
                    }
                    if app.stats.loading {
                        ui.label(RichText::new("Refreshing…").size(12.5).color(t::muted()));
                    }
                });
            });
            ui.add_space(12.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for d in PERIODS {
                    let selected = app.stats.days == d;
                    if chip(ui, period_label(d), selected) && !selected && !app.stats.loading {
                        app.load_stats(&ctx, d, false);
                    }
                }
            });
            ui.add_space(12.0);

            if app.stats.data.is_some() && !app.stats.loading && (app.stats.error.is_some() || app.stats.from_cache) {
                egui::Frame::new()
                    .fill(t::surface())
                    .stroke(Stroke::new(1.0, t::line2()))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Showing saved stats. Refresh when the server is back.")
                                .size(12.5)
                                .color(t::warning()),
                        );
                    });
                ui.add_space(10.0);
            }

            let Some(data) = app.stats.data.clone() else {
                if app.stats.loading {
                    ui.add_space(8.0);
                    let w = ui.available_width();
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        let cw = ((w - 42.0) / 4.0).max(120.0);
                        for _ in 0..4 {
                            crate::ui::skeleton_rect(ui, egui::vec2(cw, 86.0), 14);
                        }
                    });
                    ui.add_space(14.0);
                    crate::ui::skeleton_rect(ui, egui::vec2(w, 220.0), 14);
                    ui.add_space(16.0);
                    crate::ui::skeleton_track_rows(ui, 5);
                } else if let Some(err) = &app.stats.error {
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("Could not load stats: {err}")).size(14.0).color(t::muted()));
                    ui.add_space(8.0);
                    if ui.add(MaterialButton::filled_tonal("Try again")).clicked() {
                        app.load_stats_force(&ctx);
                    }
                }
                return;
            };

            let listening = data.get("listening");
            let downloads = data.get("downloads");
            let series = arr(Some(&data), "series");
            if data.get("tracked_since").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
                egui::Frame::new()
                    .fill(t::surface())
                    .stroke(Stroke::new(1.0, t::line2()))
                    .corner_radius(egui::CornerRadius::same(14))
                    .inner_margin(egui::Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Stats start now")
                                .font(crate::theme::semibold(14.0))
                                .color(t::text()),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new("Play songs or stream them on this account and the numbers appear here.")
                                .size(13.0)
                                .color(t::muted()),
                        );
                    });
                ui.add_space(12.0);
            }

            // "Your year in music" cards, like the web StatsView.
            let years = summary_years(&data);
            if !years.is_empty() {
                let w = ui.available_width();
                let gap = 12.0;
                let cols = if years.len() > 1 && w >= 760.0 { 2 } else { 1 };
                let cw = ((w - gap * (cols as f32 - 1.0)) / cols as f32).max(200.0);
                let mut open_year = None;
                for row in years.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for year in row {
                            if year_card(ui, *year, cw) {
                                open_year = Some(*year);
                            }
                        }
                    });
                    ui.add_space(12.0);
                }
                // One more 12 px step turns the last row gap into the web section gap of 24 px.
                ui.add_space(12.0);
                if let Some(year) = open_year {
                    app.push(Route::StatsYear(year));
                }
            }

            // Six tiles: plays, time, songs, artists, downloaded, disk space.
            let w = ui.available_width();
            let cols = if w >= 920.0 { 6 } else if w >= 620.0 { 3 } else { 2 };
            let gap = 12.0;
            let cw = ((w - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
            let tiles: Vec<(&str, String, Option<String>)> = vec![
                ("Plays", fmt_count(num(listening, "plays")), None),
                ("Listening time", fmt_time(num(listening, "seconds")), None),
                ("Songs", fmt_count(num(listening, "tracks")), None),
                ("Artists", fmt_count(num(listening, "artists")), None),
                (
                    "Downloaded",
                    fmt_count(num(downloads, "songs")),
                    Some("songs on disk".to_string()),
                ),
                (
                    "Disk space",
                    fmt_bytes(num(downloads, "bytes")),
                    Some("used by downloads".to_string()),
                ),
            ];
            let row_h = 86.0;
            for row in tiles.chunks(cols) {
                let (row_rect, _) = ui.allocate_exact_size(egui::vec2(w, row_h), Sense::hover());
                for (i, (label, value, hint)) in row.iter().enumerate() {
                    let x = row_rect.left() + i as f32 * (cw + gap);
                    let rect = egui::Rect::from_min_size(
                        egui::pos2(x, row_rect.top()),
                        egui::vec2(cw, row_h),
                    );
                    paint_tile(ui, rect, label, value, hint.as_deref());
                }
                ui.add_space(gap);
            }
            // The last tile row already added 12 px; add 12 more for the web 24 px section gap.
            ui.add_space(12.0);

            card(ui, |ui| {
                ui.label(
                    RichText::new("Over time")
                        .font(crate::theme::semibold(15.0))
                        .color(t::text()),
                );
                ui.add_space(2.0);
                let unit = data.get("unit").and_then(|v| v.as_str()).unwrap_or("day");
                let per = match unit {
                    "month" => "per month",
                    "week" => "per week",
                    _ => "per day",
                };
                ui.label(RichText::new(per).size(12.5).color(t::muted()));
                ui.add_space(10.0);
                activity_chart(ui, series);
            });
            ui.add_space(24.0);

            // Top artists, top songs, top albums.
            let top_artists = arr(listening, "top_artists");
            let top_tracks = arr(listening, "top_tracks");
            let top_albums = arr(listening, "top_albums");
            let max_artist_plays = top_artists
                .iter()
                .map(|v| num(Some(v), "plays"))
                .fold(0.0_f64, f64::max)
                .max(1.0);
            let max_track_plays = top_tracks
                .iter()
                .map(|v| num(Some(v), "plays"))
                .fold(0.0_f64, f64::max)
                .max(1.0);
            let max_album_plays = top_albums
                .iter()
                .map(|v| num(Some(v), "plays"))
                .fold(0.0_f64, f64::max)
                .max(1.0);
            let col_count = if w >= 1100.0 { 3 } else if w >= 720.0 { 2 } else { 1 };
            let panels: [(&str, &[Value], f64, usize); 3] = [
                ("Top artists", top_artists, max_artist_plays, 0),
                ("Top songs", top_tracks, max_track_plays, 1),
                ("Top albums", top_albums, max_album_plays, 2),
            ];
            let top_card = |ui: &mut Ui, title: &str, rows: &[Value], max: f64, kind: usize| {
                card(ui, |ui| {
                    ui.label(
                        RichText::new(title)
                            .font(crate::theme::semibold(15.0))
                            .color(t::text()),
                    );
                    ui.add_space(10.0);
                    if rows.is_empty() {
                        ui.label(RichText::new("No plays in this period.").size(13.5).color(t::muted()));
                    }
                    for (i, row) in rows.iter().take(10).enumerate() {
                        let plays = num(Some(row), "plays");
                        let figure = format!("{} plays · {}", fmt_count(plays), fmt_time(num(Some(row), "seconds")));
                        let name = match kind {
                            0 => text(Some(row), "name").to_string(),
                            1 => text(Some(row), "title").to_string(),
                            _ => text(Some(row), "name").to_string(),
                        };
                        let detail = match kind {
                            0 => String::new(),
                            1 => [text(Some(row), "artist"), text(Some(row), "album")]
                                .into_iter()
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · "),
                            _ => text(Some(row), "artist").to_string(),
                        };
                        rank_row(ui, i + 1, &name, &detail, &figure, plays / max);
                    }
                });
            };
            match col_count {
                3 => {
                    columns_gap(ui, 3, 24.0, |cols| {
                        for (idx, (title, rows, max, kind)) in panels.iter().enumerate() {
                            top_card(&mut cols[idx], title, rows, *max, *kind);
                        }
                    });
                }
                2 => {
                    columns_gap(ui, 2, 24.0, |cols| {
                        top_card(&mut cols[0], panels[0].0, panels[0].1, panels[0].2, panels[0].3);
                        top_card(&mut cols[1], panels[1].0, panels[1].1, panels[1].2, panels[1].3);
                    });
                    // The third card takes a full row while there are two columns.
                    ui.add_space(24.0);
                    top_card(ui, panels[2].0, panels[2].1, panels[2].2, panels[2].3);
                }
                _ => {
                    for (idx, (title, rows, max, kind)) in panels.iter().enumerate() {
                        top_card(ui, title, rows, *max, *kind);
                        if idx < panels.len() - 1 {
                            ui.add_space(24.0);
                        }
                    }
                }
            }
            ui.add_space(24.0);

            // Genres and download top artists.
            let genres = arr(listening, "genres");
            let other = listening.and_then(|l| l.get("other_genres"));
            let none = listening.and_then(|l| l.get("no_genre"));
            let total_plays = num(listening, "plays").max(1.0);
            let dl_rows = arr(downloads, "top_artists");
            let max_bytes = dl_rows
                .iter()
                .map(|v| num(Some(v), "bytes"))
                .fold(0.0_f64, f64::max)
                .max(1.0);

            let draw_genres = |ui: &mut Ui| {
                ui.label(
                    RichText::new("Genres")
                        .font(crate::theme::semibold(15.0))
                        .color(t::text()),
                );
                ui.label(RichText::new("What you played, by genre.").size(12.5).color(t::muted()));
                ui.add_space(10.0);
                if genres.is_empty() {
                    ui.label(RichText::new("No genres in this period.").size(13.5).color(t::muted()));
                }
                for row in genres.iter().take(10) {
                    let plays = num(Some(row), "plays");
                    let share = plays / total_plays;
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(text(Some(row), "name")).size(14.0).strong().color(t::text()),
                                )
                                .truncate()
                                .selectable(false),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{}% · {} plays",
                                        (share * 100.0).round() as i64,
                                        fmt_count(plays)
                                    ))
                                    .size(12.5)
                                    .color(t::muted()),
                                );
                            });
                        });
                    });
                    ui.add_space(3.0);
                    bar(ui, share);
                    ui.add_space(9.0);
                }
                let other_plays = num(other, "plays");
                if other_plays > 0.0 {
                    ui.label(
                        RichText::new(format!(
                            "Other genres · {} plays · {}%",
                            fmt_count(other_plays),
                            ((other_plays / total_plays) * 100.0).round() as i64
                        ))
                        .size(12.5)
                        .color(t::muted()),
                    );
                }
                let none_plays = num(none, "plays");
                if none_plays > 0.0 {
                    ui.label(
                        RichText::new(format!("No genre · {} plays", fmt_count(none_plays)))
                            .size(12.5)
                            .color(t::muted()),
                    );
                }
            };
            let draw_downloads = |ui: &mut Ui| {
                ui.label(
                    RichText::new("Your downloads")
                        .font(crate::theme::semibold(15.0))
                        .color(t::text()),
                );
                ui.label(
                    RichText::new("Artists with the most songs downloaded.")
                        .size(12.5)
                        .color(t::muted()),
                );
                ui.add_space(10.0);
                if dl_rows.is_empty() {
                    ui.label(RichText::new("No downloads yet.").size(13.5).color(t::muted()));
                }
                for (i, row) in dl_rows.iter().take(10).enumerate() {
                    let bytes = num(Some(row), "bytes");
                    let songs = num(Some(row), "songs");
                    let figure = format!("{} songs · {}", fmt_count(songs), fmt_bytes(bytes));
                    rank_row(
                        ui,
                        i + 1,
                        text(Some(row), "name"),
                        "",
                        &figure,
                        bytes / max_bytes,
                    );
                }
            };
            if w >= 760.0 {
                columns_gap(ui, 2, 24.0, |cols| {
                    card(&mut cols[0], draw_genres);
                    card(&mut cols[1], draw_downloads);
                });
            } else {
                card(ui, draw_genres);
                ui.add_space(12.0);
                card(ui, draw_downloads);
            }

            if let Some(since) = data.get("tracked_since").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                ui.add_space(18.0);
                let date = since.get(..10).unwrap_or(since);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.add(crate::ui::icon("info").size(15.0).color(t::faint()));
                    ui.label(
                        RichText::new(format!("Stats are tracked since {date}."))
                            .size(12.5)
                            .color(t::muted()),
                    );
                });
            }
        });

    // Confirmation dialog for Clear play history.
    if app.stats.confirm_clear {
        let mut close = false;
        let mut clear = false;
        egui::Window::new("Clear play history?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .order(egui::Order::Foreground)
            .frame(
                egui::Frame::new()
                    .fill(t::surface())
                    .stroke(Stroke::new(1.0, t::line2()))
                    .corner_radius(egui::CornerRadius::same(16))
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(&ctx, |ui| {
                ui.set_width(360.0);
                ui.label(
                    RichText::new("This forgets every counted play on your account. Your library and likes are not changed.")
                        .size(13.0)
                        .color(t::muted()),
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.add(MaterialButton::filled_tonal("Cancel")).clicked() {
                        close = true;
                    }
                    if ui
                        .add(crate::ui::web_widgets::MaterialButton::filled("Clear"))
                        .clicked()
                    {
                        clear = true;
                    }
                });
            });
        if close {
            app.stats.confirm_clear = false;
        }
        if clear && !app.stats.clearing {
            app.stats.clearing = true;
            app.clear_stats(&ctx);
        }
    }
}

fn metric_shell(ui: &mut Ui, icon_name: &str, label: &str, add: impl FnOnce(&mut Ui)) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add(crate::ui::icon(icon_name).size(14.0).color(t::accent()));
            ui.label(
                RichText::new(label)
                    .font(crate::theme::semibold(10.5))
                    .color(t::faint()),
            );
        });
        ui.add_space(6.0);
        add(ui);
    });
}

pub fn recap(app: &mut App, ui: &mut Ui, year: i32) {
    let ctx = ui.ctx().clone();
    if app.recap.year != Some(year)
        || (app.recap.data.is_none() && !app.recap.loading && !app.recap.cache_loading && app.recap.error.is_none())
    {
        app.load_year_stats(&ctx, year, false);
    }
    let mut goto_stats = false;
    let mut goto_year: Option<i32> = None;
    let mut open_share = false;

    egui::ScrollArea::vertical()
        .id_salt(("recap-page", year))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if back_link(ui) {
                goto_stats = true;
            }
            ui.add_space(8.0);

            let data_opt = app.recap.data.clone();
            let has_plays = data_opt
                .as_ref()
                .map(|d| num(d.get("totals"), "plays") > 0.0)
                .unwrap_or(false);
            let options = data_opt
                .as_ref()
                .map(|d| year_options(d, year))
                .unwrap_or_else(|| vec![year]);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Your year in music")
                            .font(crate::theme::display(32.0))
                            .color(t::text()),
                    );
                    let subtitle = data_opt
                        .as_ref()
                        .map(|d| {
                            let from = crate::ui::recap_card::long_date(text(Some(d), "from"), true);
                            let to = crate::ui::recap_card::long_date(text(Some(d), "to"), true);
                            format!("Your plays from {from} to {to}.")
                        })
                        .unwrap_or_default();
                    if !subtitle.is_empty() {
                        ui.add_space(2.0);
                        ui.label(RichText::new(subtitle).size(13.5).color(t::muted()));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if has_plays
                        && ui
                            .add(MaterialButton::filled("Share").leading_icon("share"))
                            .clicked()
                    {
                        open_share = true;
                    }
                    if let Some(y) = year_select(ui, year, &options) {
                        goto_year = Some(y);
                    }
                });
            });
            ui.add_space(12.0);

            if data_opt.is_some() && !app.recap.loading && (app.recap.error.is_some() || app.recap.from_cache) {
                egui::Frame::new()
                    .fill(t::surface())
                    .stroke(Stroke::new(1.0, t::line2()))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Showing saved year recap. Refresh when the server is back.")
                                .size(12.5)
                                .color(t::warning()),
                        );
                    });
                ui.add_space(10.0);
            }

            let Some(data) = data_opt else {
                if app.recap.loading {
                    ui.add_space(8.0);
                    let w = ui.available_width();
                    crate::ui::skeleton_rect(ui, egui::vec2(w, 260.0), 16);
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 16.0;
                        for _ in 0..3 {
                            crate::ui::skeleton_rect(ui, egui::vec2(((w - 32.0) / 3.0).max(120.0), 150.0), 14);
                        }
                    });
                } else if let Some(err) = &app.recap.error {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("Couldn't load your year in music: {err}"))
                            .size(14.0)
                            .color(t::muted()),
                    );
                    ui.add_space(8.0);
                    if ui.add(MaterialButton::filled_tonal("Try again")).clicked() {
                        app.load_year_stats_force(&ctx);
                    }
                }
                return;
            };

            let plays = num(data.get("totals"), "plays");
            let all_years = year_options(&data, year);
            if plays <= 0.0 {
                card(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), Sense::hover());
                        ui.painter().circle_filled(rect.center(), 22.0, t::surface2());
                        crate::ui::icons::paint_icon(
                            ui,
                            egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0)),
                            "chart-column",
                            t::muted(),
                        );
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!("No plays in {year}"))
                                .font(crate::theme::semibold(16.0))
                                .color(t::text()),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("A song counts once half of it (or four minutes) has played.")
                                .size(13.0)
                                .color(t::muted()),
                        );
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.set_width(0.0);
                            for y in all_years.iter().filter(|y| **y != year) {
                                if ui.add(MaterialButton::filled_tonal(y.to_string())).clicked() {
                                    goto_year = Some(*y);
                                }
                            }
                        });
                    });
                });
                return;
            }

            if let Some(since) = data
                .get("since")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
            {
                let date = crate::ui::recap_card::long_date(since, true);
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        ui.add(crate::ui::icon("info").size(18.0).color(t::accent()));
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!("Since {date}"))
                                    .font(crate::theme::semibold(14.0))
                                    .color(t::text()),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Downtify started counting the songs you play on {date}, so your year starts there."
                                ))
                                .size(13.0)
                                .color(t::muted()),
                            );
                        });
                    });
                });
                ui.add_space(14.0);
            }

            // Hero: minutes listened and four totals.
            let totals = data.get("totals");
            let seconds = num(totals, "seconds");
            let minutes = (seconds.max(0.0) / 60.0).floor();
            let tiles: [(&str, String); 4] = [
                ("Plays", fmt_count(num(totals, "plays"))),
                ("Songs", fmt_count(num(totals, "songs"))),
                ("Artists", fmt_count(num(totals, "artists"))),
                ("Albums", fmt_count(num(totals, "albums"))),
            ];
            let left = |ui: &mut Ui| {
                ui.label(
                    RichText::new("MINUTES LISTENED")
                        .font(crate::theme::semibold(10.5))
                        .color(t::accent()),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(fmt_count(minutes))
                        .font(crate::theme::display(46.0))
                        .color(t::text()),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!("{} of music", fmt_time(seconds)))
                        .size(13.5)
                        .color(t::muted()),
                );
            };
            let tiles_ui = |ui: &mut Ui| {
                let w = ui.available_width().max(200.0);
                let cw = w / 4.0;
                let (row, _) = ui.allocate_exact_size(egui::vec2(w, 68.0), Sense::hover());
                for (i, (label, value)) in tiles.iter().enumerate() {
                    let x = row.left() + i as f32 * cw;
                    ui.painter().text(
                        egui::pos2(x, row.top() + 16.0),
                        egui::Align2::LEFT_CENTER,
                        label.to_uppercase(),
                        crate::theme::semibold(10.5),
                        t::faint(),
                    );
                    ui.painter().text(
                        egui::pos2(x, row.top() + 44.0),
                        egui::Align2::LEFT_CENTER,
                        value,
                        crate::theme::display_semibold(24.0),
                        t::text(),
                    );
                }
            };
            let summary = card(ui, |ui| {
                let avail = ui.available_width();
                if avail >= 720.0 {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(270.0);
                            left(ui);
                        });
                        ui.add_space(20.0);
                        let rest = ui.available_width();
                        ui.allocate_ui_with_layout(
                            egui::vec2(rest, 68.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_width(rest);
                                tiles_ui(ui);
                            },
                        );
                    });
                } else {
                    left(ui);
                    ui.add_space(16.0);
                    tiles_ui(ui);
                }
            });
            // Accent glow in the top-right corner, like the web recap hero.
            crate::ui::paint_card_glow(ui, summary.response.rect, 14.0, true);
            ui.painter().rect_stroke(
                summary.response.rect,
                egui::CornerRadius::same(14),
                Stroke::new(1.0, t::line2()),
                egui::StrokeKind::Inside,
            );
            ui.add_space(24.0);

            // Top artists, songs and albums.
            let w = ui.available_width();
            let top_artists = arr(Some(&data), "top_artists");
            let top_songs = arr(Some(&data), "top_songs");
            let top_albums = arr(Some(&data), "top_albums");
            if w >= 1060.0 {
                columns_gap(ui, 3, 24.0, |cols| {
                    recap_list_card(app, &mut cols[0], "Top artists", top_artists, 0);
                    recap_list_card(app, &mut cols[1], "Top songs", top_songs, 1);
                    recap_list_card(app, &mut cols[2], "Top albums", top_albums, 2);
                });
            } else if w >= 720.0 {
                columns_gap(ui, 2, 24.0, |cols| {
                    recap_list_card(app, &mut cols[0], "Top artists", top_artists, 0);
                    recap_list_card(app, &mut cols[1], "Top songs", top_songs, 1);
                });
                ui.add_space(24.0);
                recap_list_card(app, ui, "Top albums", top_albums, 2);
            } else {
                for (idx, (title, rows, kind)) in [
                    ("Top artists", top_artists, 0usize),
                    ("Top songs", top_songs, 1usize),
                    ("Top albums", top_albums, 2usize),
                ]
                .into_iter()
                .enumerate()
                {
                    recap_list_card(app, ui, title, rows, kind);
                    if idx < 2 {
                        ui.add_space(24.0);
                    }
                }
            }
            ui.add_space(24.0);

            // Genres and month by month.
            let genres = arr(Some(&data), "genres");
            let other_genres = data.get("other_genres");
            let total_genre_plays = genres
                .iter()
                .map(|g| num(Some(g), "plays"))
                .sum::<f64>()
                + num(other_genres, "plays");
            let months = arr(Some(&data), "months");
            let top_month = months
                .iter()
                .filter(|m| num(Some(m), "plays") > 0.0)
                .max_by(|a, b| {
                    num(Some(a), "plays")
                        .partial_cmp(&num(Some(b), "plays"))
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| {
                            num(Some(a), "seconds")
                                .partial_cmp(&num(Some(b), "seconds"))
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                });
            let month_desc = top_month
                .map(|m| {
                    let month = m.get("month").and_then(|v| v.as_i64()).unwrap_or(1) as u32;
                    const NAMES: [&str; 12] = [
                        "January", "February", "March", "April", "May", "June", "July", "August",
                        "September", "October", "November", "December",
                    ];
                    format!(
                        "Biggest month: {} · {}",
                        NAMES[(month.saturating_sub(1) as usize).min(11)],
                        plays_label(num(Some(m), "plays"))
                    )
                })
                .unwrap_or_default();
            let draw_genres = |ui: &mut Ui| {
                ui.label(
                    RichText::new("Top genres")
                        .font(crate::theme::semibold(15.0))
                        .color(t::text()),
                );
                ui.label(
                    RichText::new("Your plays by each song's genre tag.")
                        .size(12.5)
                        .color(t::muted()),
                );
                ui.add_space(10.0);
                if genres.is_empty() {
                    ui.label(
                        RichText::new("None of the songs played has a genre tag.")
                            .size(13.5)
                            .color(t::muted()),
                    );
                }
                for row in genres.iter().take(5) {
                    let p = num(Some(row), "plays");
                    let share = if total_genre_plays > 0.0 { p / total_genre_plays } else { 0.0 };
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(text(Some(row), "name"))
                                        .font(crate::theme::medium(14.0))
                                        .color(t::text()),
                                )
                                .truncate()
                                .selectable(false),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{}% · {}",
                                        (share * 100.0).round() as i64,
                                        plays_label(p)
                                    ))
                                    .size(13.0)
                                    .color(t::muted()),
                                );
                            });
                        });
                    });
                    ui.add_space(3.0);
                    bar(ui, share);
                    ui.add_space(9.0);
                }
            };
            let draw_months = |ui: &mut Ui| {
                ui.label(
                    RichText::new("Month by month")
                        .font(crate::theme::semibold(15.0))
                        .color(t::text()),
                );
                ui.label(RichText::new(month_desc.clone()).size(12.5).color(t::muted()));
                ui.add_space(10.0);
                month_chart(ui, months);
            };
            if w >= 760.0 {
                columns_gap(ui, 2, 24.0, |cols| {
                    card(&mut cols[0], draw_genres);
                    card(&mut cols[1], draw_months);
                });
            } else {
                card(ui, draw_genres);
                ui.add_space(24.0);
                card(ui, draw_months);
            }
            ui.add_space(24.0);

            // Busiest day, streak, first song and new artists.
            let busiest = data.get("busiest_day").filter(|v| !v.is_null());
            let streak = data.get("streak").filter(|v| !v.is_null());
            let first_song = data.get("first_song").filter(|v| !v.is_null());
            let new_artists = data.get("new_artists");
            let mut kinds: Vec<usize> = Vec::new();
            if busiest.is_some() {
                kinds.push(0);
            }
            if streak.is_some() {
                kinds.push(1);
            }
            if first_song.is_some() {
                kinds.push(2);
            }
            kinds.push(3);
            let metric_cols = if w >= 1000.0 { 4 } else if w >= 600.0 { 2 } else { 1 };
            for chunk in kinds.chunks(metric_cols) {
                columns_gap(ui, metric_cols, 16.0, |cols| {
                    for (j, kind) in chunk.iter().enumerate() {
                        let col = &mut cols[j];
                        match kind {
                            0 => {
                                if let Some(b) = busiest {
                                    metric_shell(col, "calendar", "BUSIEST DAY", |ui| {
                                        ui.label(
                                            RichText::new(crate::ui::recap_card::long_date(
                                                text(Some(b), "date"),
                                                false,
                                            ))
                                            .font(crate::theme::display_semibold(18.0))
                                            .color(t::text()),
                                        );
                                        ui.add_space(2.0);
                                        ui.label(
                                            RichText::new(format!(
                                                "{} · {}",
                                                plays_label(num(Some(b), "plays")),
                                                fmt_time(num(Some(b), "seconds"))
                                            ))
                                            .size(13.0)
                                            .color(t::muted()),
                                        );
                                    });
                                }
                            }
                            1 => {
                                if let Some(s) = streak {
                                    metric_shell(col, "flame", "LONGEST STREAK", |ui| {
                                        let days = num(Some(s), "days").round() as u64;
                                        let label = if days == 1 {
                                            "1 day in a row".to_string()
                                        } else {
                                            format!("{} days in a row", fmt_count(days as f64))
                                        };
                                        ui.label(
                                            RichText::new(label)
                                                .font(crate::theme::display_semibold(18.0))
                                                .color(t::text()),
                                        );
                                        ui.add_space(2.0);
                                        let first = text(Some(s), "first");
                                        let last = text(Some(s), "last");
                                        let range = if first == last {
                                            short_date(first)
                                        } else {
                                            format!("{} – {}", short_date(first), short_date(last))
                                        };
                                        ui.label(RichText::new(range).size(13.0).color(t::muted()));
                                    });
                                }
                            }
                            2 => {
                                if let Some(f) = first_song {
                                    metric_shell(col, "music", "FIRST SONG OF THE YEAR", |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 10.0;
                                            let cover = text(Some(f), "cover_file");
                                            let key = (!cover.is_empty()).then(|| format!("coverfile:{cover}"));
                                            crate::ui::cover_image(app, ui, key.as_deref(), 44.0, 8);
                                            ui.vertical(|ui| {
                                                ui.set_width((ui.available_width() - 4.0).max(60.0));
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(text(Some(f), "title"))
                                                            .font(crate::theme::semibold(14.0))
                                                            .color(t::text()),
                                                    )
                                                    .truncate()
                                                    .selectable(false),
                                                );
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(text(Some(f), "artist"))
                                                            .size(12.5)
                                                            .color(t::muted()),
                                                    )
                                                    .truncate()
                                                    .selectable(false),
                                                );
                                            });
                                        });
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(crate::ui::recap_card::long_date(
                                                text(Some(f), "date"),
                                                false,
                                            ))
                                            .size(12.5)
                                            .color(t::muted()),
                                        );
                                    });
                                }
                            }
                            _ => {
                                metric_shell(col, "sparkle", "NEW TO YOU", |ui| {
                                    let count = num(new_artists, "count");
                                    if count > 0.0 {
                                        ui.label(
                                            RichText::new(fmt_count(count))
                                                .font(crate::theme::display_semibold(18.0))
                                                .color(t::text()),
                                        );
                                        ui.label(
                                            RichText::new(if count.round() as u64 == 1 {
                                                "artist you played for the first time".to_string()
                                            } else {
                                                "artists you played for the first time".to_string()
                                            })
                                            .size(13.0)
                                            .color(t::muted()),
                                        );
                                        let top = arr(new_artists, "top");
                                        ui.add_space(6.0);
                                        let avail = ui.available_width().max(120.0);
                                        let font = crate::theme::medium(12.5);
                                        let mut rows: Vec<Vec<&Value>> = vec![Vec::new()];
                                        let mut row_w = 0.0_f32;
                                        for artist in top.iter().take(10) {
                                            let name = text(Some(artist), "name");
                                            let tw = ui.painter().layout_no_wrap(name.to_string(), font.clone(), t::text2()).size().x;
                                            let cw = (tw + 24.0 + 6.0 + 12.0 + 2.0).ceil();
                                            if !rows.last().unwrap().is_empty() && row_w + 6.0 + cw > avail {
                                                rows.push(Vec::new());
                                                row_w = 0.0;
                                            }
                                            if !rows.last().unwrap().is_empty() {
                                                row_w += 6.0;
                                            }
                                            row_w += cw;
                                            rows.last_mut().unwrap().push(artist);
                                        }
                                        for row in rows {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                for artist in row {
                                                    let name = text(Some(artist), "name");
                                                    let cover = text(Some(artist), "cover_file");
                                                    let key = (!cover.is_empty()).then(|| format!("coverfile:{cover}"));
                                                    egui::Frame::new()
                                                        .fill(t::surface2())
                                                        .corner_radius(egui::CornerRadius::same(255))
                                                        .inner_margin(egui::Margin::symmetric(6, 2))
                                                        .show(ui, |ui| {
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                                crate::ui::cover_image_icon(
                                                                    app,
                                                                    ui,
                                                                    key.as_deref(),
                                                                    24.0,
                                                                    12,
                                                                    "user",
                                                                );
                                                                ui.label(RichText::new(name).size(12.5).color(t::text2()));
                                                            });
                                                        });
                                                }
                                            });
                                        }
                                    } else {
                                        ui.label(
                                            RichText::new("No artist was new to you this year.")
                                                .size(13.0)
                                                .color(t::muted()),
                                        );
                                    }
                                });
                            }
                        }
                    }
                });
                ui.add_space(16.0);
            }

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add(crate::ui::icon("info").size(15.0).color(t::muted()));
                ui.label(
                    RichText::new("Only you see this page. The share image is made on this computer.")
                        .size(13.0)
                        .color(t::muted()),
                );
            });
        });

    if goto_stats {
        app.go_top(Route::Stats);
    }
    if let Some(y) = goto_year {
        if y != year {
            app.load_year_stats(&ctx, y, false);
            app.push(Route::StatsYear(y));
        }
    }
    if open_share {
        app.recap.share_open = true;
    }
    if app.recap.share_open {
        share_dialog(app, &ctx, year);
    }
}

fn share_dialog(app: &mut App, ctx: &egui::Context, year: i32) {
    let Some(data) = app.recap.data.clone() else { return };
    let mut close = false;
    let mut pick_format: Option<usize> = None;
    let mut save: Option<Vec<u8>> = None;
    let mut share_copy: Option<Vec<u8>> = None;
    egui::Window::new("Share your year")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .order(egui::Order::Foreground)
        .frame(
            egui::Frame::new()
                .fill(t::surface())
                .stroke(Stroke::new(1.0, t::line2()))
                .corner_radius(egui::CornerRadius::same(16))
                .inner_margin(egui::Margin::same(20)),
        )
        .show(ctx, |ui| {
            ui.set_width(460.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Share your year")
                        .font(crate::theme::display_semibold(20.0))
                        .color(t::text()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(MaterialIconButton::standard("x").compact().label("Close"))
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new("The image is made here, on this computer: nothing is sent anywhere unless you share it.")
                    .size(13.0)
                    .color(t::muted()),
            );
            ui.add_space(12.0);
            let current = app.recap.share_format;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if segmented(ui, "Story", current == 0) {
                    pick_format = Some(0);
                }
                if segmented(ui, "Square", current == 1) {
                    pick_format = Some(1);
                }
            });
            ui.add_space(12.0);

            let cover_file = arr(Some(&data), "top_artists")
                .first()
                .map(|v| text(Some(v), "cover_file").to_string())
                .unwrap_or_default();
            app.request_recap_art(ctx, year, &cover_file);
            let has_art = app.recap.share_art.is_some();
            let key = (year, current, has_art);
            if app.recap.share_key != Some(key) && app.recap.share_failed_key != Some(key) {
                let art = app.recap.share_art.clone();
                match crate::ui::recap_card::render(ctx, &data, year, current, art.as_deref()) {
                    Ok(png) => {
                        if let Ok(img) = image::load_from_memory(&png) {
                            let rgba = img.to_rgba8();
                            let (w, h) = rgba.dimensions();
                            let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
                            let tex = ctx.load_texture(
                                format!("recap-share-{year}-{current}-{has_art}"),
                                image,
                                TextureOptions::LINEAR,
                            );
                            app.recap.share_tex = Some(tex);
                            app.recap.share_png = Some(png);
                            app.recap.share_key = Some(key);
                            app.recap.share_failed_key = None;
                        } else {
                            app.recap.share_failed_key = Some(key);
                        }
                    }
                    Err(_) => {
                        app.recap.share_failed_key = Some(key);
                    }
                }
            }
            let preview_tex = app.recap.share_tex.clone();
            let preview_png = app.recap.share_png.clone();
            let viewport_h = ctx.content_rect().height();
            let max_h = (viewport_h * 0.56).clamp(220.0, 520.0);
            let aspect = if app.recap.share_format == 1 { 1.0 } else { 9.0 / 16.0 };
            let max_w = ui.available_width().min(440.0);
            let mut ph = max_h;
            let mut pw = ph * aspect;
            if pw > max_w {
                pw = max_w;
                ph = pw / aspect;
            }
            if let Some(tex) = &preview_tex {
                ui.vertical_centered(|ui| {
                    ui.add(
                        egui::Image::new(egui::load::SizedTexture::new(tex.id(), egui::vec2(pw, ph)))
                            .corner_radius(10),
                    );
                });
            } else if app.recap.share_failed_key == Some(key) {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Couldn't make the image.").size(13.0).color(t::danger()));
                });
            } else {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Making your image…").size(13.0).color(t::muted()));
                });
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.add(MaterialButton::text("Close")).clicked() {
                    close = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let ready = preview_png.is_some();
                    ui.add_enabled_ui(ready, |ui| {
                        if ui
                            .add(MaterialButton::filled("Save image").leading_icon("download"))
                            .clicked()
                        {
                            save = preview_png.clone();
                        }
                        if ui
                            .add(MaterialButton::filled_tonal("Share").leading_icon("share"))
                            .clicked()
                        {
                            share_copy = preview_png.clone();
                        }
                    });
                });
            });
        });
    if close {
        app.recap.share_open = false;
    }
    if let Some(f) = pick_format {
        app.recap.share_format = f;
        app.recap.share_key = None;
        app.recap.share_failed_key = None;
    }
    if let Some(png) = save {
        app.save_recap_image(year, &png);
    }
    if let Some(png) = share_copy {
        app.copy_recap_image(&png);
    }
}

fn segmented(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let font = if selected { crate::theme::semibold(13.0) } else { crate::theme::medium(13.0) };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t::text());
    let w = galley.size().x + 28.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w.ceil(), 34.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if selected { t::raised() } else if hovered { t::surface() } else { t::surface2() };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(9), bg);
    if selected {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(9),
            Stroke::new(1.0, t::line3()),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        if selected { t::text() } else { t::text2() },
    );
    resp.clicked()
}
