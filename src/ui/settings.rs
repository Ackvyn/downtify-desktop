//! Settings and About, in the web SettingsView style: a section nav on the left
//! and cards with web-style rows on the right. Client-only settings live on
//! their own Desktop page. Normal account and admin server endpoints from the
//! web UI are wired in here too.

use crate::app::{AccountState, App, ReleaseHistoryState, ServerSettingsState, SettingsSection, UpdateStatus};
use crate::model::*;
use crate::store::{LibrarySort, ThemeMode};
use crate::theme::web as t;
use crate::ui::icons::paint_icon;
use crate::ui::web_widgets::{MaterialButton, MaterialIconButton};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, Ui};
use serde_json::{json, Value};

// ---------- small web-style widgets ----------

fn divider(ui: &mut Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, t::line());
}

/// True when the cursor still sits at the top of the current group card.
fn at_group_top(ui: &Ui) -> bool {
    ui.ctx()
        .data(|d| d.get_temp::<f32>(egui::Id::new("settings-group-top")))
        .map(|top| (ui.cursor().top() - top).abs() < 1.5)
        .unwrap_or(true)
}

fn web_switch(ui: &mut Ui, on: &mut bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(36.0, 20.0), Sense::click());
    let row = crate::app_mcp::row_label(ui);
    crate::app_mcp::element(
        ui,
        "switch",
        if row.is_empty() { "Toggle" } else { &row },
        rect,
        ui.is_enabled(),
        *on,
    );
    if resp.clicked() {
        *on = !*on;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let track = if *on { t::accent() } else { t::raised() };
    ui.painter().rect_filled(rect, CornerRadius::same(10), track);
    let cx = if *on { rect.right() - 10.0 } else { rect.left() + 10.0 };
    ui.painter().circle_filled(
        egui::pos2(cx, rect.center().y + 1.0),
        8.0,
        t::alpha(Color32::BLACK, 45),
    );
    ui.painter().circle_filled(egui::pos2(cx, rect.center().y), 8.0, Color32::WHITE);
    resp.clicked()
}

/// Web UiSegmented: a rounded container with a raised pill behind the choice.
fn segmented_row<T: PartialEq + Copy>(ui: &mut Ui, current: T, options: &[(T, &str)]) -> Option<T> {
    segmented_row_inner(ui, current, options, false)
}

/// Web UiSegmented with optional 16 px icons before the labels (theme choices).
fn segmented_icon_row<T: PartialEq + Copy>(ui: &mut Ui, current: T, options: &[(T, &str, &str)]) -> Option<T> {
    let mut picked = None;
    ui.scope(|ui| {
        egui::Frame::new()
            .fill(t::surface())
            .stroke(Stroke::new(1.0, t::line2()))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (value, label, icon_name) in options {
                        let sel = current == *value;
                        let font = crate::theme::medium(13.0);
                        let galley = ui.painter().layout_no_wrap((*label).to_string(), font.clone(), Color32::WHITE);
                        let w = (16.0 + 6.0 + galley.size().x + 16.0).max(36.0);
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 32.0), Sense::click());
                        let row = crate::app_mcp::row_label(ui);
                        let el_label = if row.is_empty() { (*label).to_string() } else { format!("{row}: {label}") };
                        crate::app_mcp::element(ui, "segmented", &el_label, rect, ui.is_enabled(), sel);
                        if sel {
                            ui.painter().rect_filled(rect, CornerRadius::same(7), t::raised());
                        } else if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let color = if sel {
                            t::text()
                        } else if resp.hovered() {
                            t::text3()
                        } else {
                            t::faint()
                        };
                        let group_w = 16.0 + 6.0 + galley.size().x;
                        let start = rect.center().x - group_w / 2.0;
                        let ir = egui::Rect::from_min_size(
                            egui::pos2(start, rect.center().y - 8.0),
                            egui::vec2(16.0, 16.0),
                        );
                        paint_icon(ui, ir, icon_name, color);
                        ui.painter().text(
                            egui::pos2(start + 22.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            *label,
                            font,
                            color,
                        );
                        if resp.clicked() && !sel {
                            picked = Some(*value);
                        }
                    }
                });
            });
    });
    picked
}

fn segmented_row_inner<T: PartialEq + Copy>(ui: &mut Ui, current: T, options: &[(T, &str)], _icons: bool) -> Option<T> {
    let mut picked = None;
    ui.scope(|ui| {
        egui::Frame::new()
            .fill(t::surface())
            .stroke(Stroke::new(1.0, t::line2()))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (value, label) in options {
                        let sel = current == *value;
                        let font = crate::theme::medium(13.0);
                        let galley = ui.painter().layout_no_wrap((*label).to_string(), font.clone(), Color32::WHITE);
                        let w = (galley.size().x + 16.0).max(36.0);
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 32.0), Sense::click());
                        let row = crate::app_mcp::row_label(ui);
                        let el_label = if row.is_empty() { (*label).to_string() } else { format!("{row}: {label}") };
                        crate::app_mcp::element(ui, "segmented", &el_label, rect, ui.is_enabled(), sel);
                        if sel {
                            ui.painter().rect_filled(rect, CornerRadius::same(7), t::raised());
                        } else if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            *label,
                            font,
                            if sel {
                                t::text()
                            } else if resp.hovered() {
                                t::text3()
                            } else {
                                t::faint()
                            },
                        );
                        if resp.clicked() && !sel {
                            picked = Some(*value);
                        }
                    }
                });
            });
    });
    picked
}

/// Compact web-style toggle chip for multi-select settings.
fn web_toggle_chip(ui: &mut Ui, label: &str, selected: &mut bool) -> bool {
    let font = crate::theme::medium(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let w = (galley.size().x + 20.0).max(36.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 30.0), Sense::click());
    let row = crate::app_mcp::row_label(ui);
    let el_label = if row.is_empty() { label.to_string() } else { format!("{row}: {label}") };
    crate::app_mcp::element(ui, "chip", &el_label, rect, ui.is_enabled(), *selected);
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if *selected {
        ui.painter().rect_filled(rect, CornerRadius::same(8), t::alpha(t::accent(), 30));
        ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, t::accent()), egui::StrokeKind::Inside);
    } else {
        ui.painter().rect_filled(rect, CornerRadius::same(8), if hovered { t::raised() } else { t::surface2() });
        ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, t::line2()), egui::StrokeKind::Inside);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        if *selected { t::text() } else { t::text2() },
    );
    if resp.clicked() {
        *selected = !*selected;
        true
    } else {
        false
    }
}

fn group(ui: &mut Ui, title: &str, desc: &str, add: impl FnOnce(&mut Ui)) {
    let card_id = crate::app_mcp::begin_card();
    if !title.is_empty() {
        let resp = ui.label(RichText::new(title).font(crate::theme::display_semibold(16.0)).color(t::text()));
        crate::app_mcp::text(ui, "heading", title, resp.rect);
    }
    if !desc.is_empty() {
        let resp = ui.label(RichText::new(desc).size(13.0).color(t::muted()));
        crate::app_mcp::text(ui, "text", desc, resp.rect);
    }
    if !title.is_empty() || !desc.is_empty() {
        ui.add_space(12.0);
    }
    let w = ui.available_width();
    ui.set_width(w);
    let resp = egui::Frame::new()
        .fill(t::surface())
        .stroke(Stroke::new(1.0, t::line2()))
        .shadow(t::shadow_cover())
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::symmetric(0, 0))
        .show(ui, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new("settings-group-top"), ui.cursor().top()));
            add(ui);
        });
    crate::app_mcp::end_card(ui, card_id, title, resp.response.rect);
    ui.add_space(32.0);
}

fn setting_row(ui: &mut Ui, label: &str, desc: &str, add: impl FnOnce(&mut Ui)) {
    crate::app_mcp::set_row_label(ui, label);
    let mark = crate::app_mcp::row_begin();
    if !at_group_top(ui) {
        divider(ui);
    }
    let mut title_rect = None;
    let mut desc_rect = None;
    let resp = egui::Frame::new()
        .inner_margin(Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 0.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let total = ui.available_width();
                    let left_w = (total * 0.58).clamp(140.0, (total - 230.0).max(140.0));
                    // Centre the title/description block against the controls. The
                    // row keeps a 56 px content height so one-line rows and rows
                    // with inputs or switches share the same vertical centre.
                    let title_h = ui
                        .painter()
                        .layout_no_wrap(label.to_string(), crate::theme::semibold(14.0), t::text())
                        .size()
                        .y;
                    let desc_h = if desc.is_empty() {
                        0.0
                    } else {
                        2.0 + ui
                            .painter()
                            .layout(desc.to_string(), egui::FontId::proportional(13.0), t::muted(), left_w)
                            .size()
                            .y
                    };
                    let text_h = title_h + desc_h;
                    let row_h = text_h.max(56.0);
                    let pad_top = ((row_h - text_h) / 2.0).max(0.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_w, row_h),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.set_width(left_w);
                            ui.set_min_height(row_h);
                            ui.add_space(pad_top);
                            let r = ui.label(RichText::new(label).font(crate::theme::semibold(14.0)).color(t::text()));
                            title_rect = Some(r.rect);
                            if !desc.is_empty() {
                                ui.add_space(2.0);
                                let r = ui.add(egui::Label::new(RichText::new(desc).size(13.0).color(t::muted())).wrap());
                                desc_rect = Some(r.rect);
                            }
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| add(ui));
                },
            );
        });
    crate::app_mcp::register_row(ui, label, resp.response.rect, title_rect, desc_rect, mark, false);
}

fn stacked_row(ui: &mut Ui, label: &str, desc: &str, add: impl FnOnce(&mut Ui)) {
    crate::app_mcp::set_row_label(ui, label);
    let mark = crate::app_mcp::row_begin();
    if !at_group_top(ui) {
        divider(ui);
    }
    let mut title_rect = None;
    let mut desc_rect = None;
    let resp = egui::Frame::new()
        .inner_margin(Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let r = ui.label(RichText::new(label).font(crate::theme::semibold(14.0)).color(t::text()));
            title_rect = Some(r.rect);
            if !desc.is_empty() {
                ui.add_space(2.0);
                let r = ui.add(egui::Label::new(RichText::new(desc).size(13.0).color(t::muted())).wrap());
                desc_rect = Some(r.rect);
            }
            ui.add_space(16.0);
            add(ui);
        });
    crate::app_mcp::register_row(ui, label, resp.response.rect, title_rect, desc_rect, mark, true);
}

fn notice(ui: &mut Ui, msg: &str, ok: bool) {
    if msg.is_empty() {
        return;
    }
    let color = if ok { t::accent() } else { t::danger() };
    egui::Frame::new()
        .fill(t::surface2())
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width() - 28.0);
            ui.label(RichText::new(msg).size(13.0).color(color));
        });
    ui.add_space(10.0);
}

fn text_input(ui: &mut Ui, value: &mut String, hint: &str, password: bool, width: f32) -> bool {
    let width = width.min(ui.available_width()).max(80.0);
    let mut changed = false;
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(t::text());
        ui.spacing_mut().interact_size.y = 34.0;
        let row = crate::app_mcp::row_label(ui);
        let reveal_key = egui::Id::new(("text-input-reveal", row.clone()));
        let mut reveal = if password {
            ui.ctx().data(|d| d.get_temp::<bool>(reveal_key)).unwrap_or(false)
        } else {
            false
        };
        let mut focused = false;
        let mut reveal_changed = false;
        let frame = egui::Frame::new()
            .fill(t::bg())
            .stroke(Stroke::new(1.0, t::line3()))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 4))
            .show(ui, |ui| {
                let inner_w = (width - 24.0).max(40.0);
                ui.set_max_width(inner_w);
                let resp = ui
                    .allocate_ui_with_layout(
                        egui::vec2(inner_w, 34.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let btn_w = if password { 38.0 } else { 0.0 };
                            let field_w = if password {
                                (inner_w - btn_w - 4.0).max(30.0)
                            } else {
                                inner_w
                            };
                            let resp = ui.add_sized(
                                [field_w, 34.0],
                                egui::TextEdit::singleline(value)
                                    .hint_text(hint)
                                    .password(password && !reveal)
                                    .frame(egui::Frame::NONE)
                                    .margin(Margin::symmetric(0, 0))
                                    .align(egui::Align2::LEFT_CENTER)
                                    .text_color(t::text())
                                    .desired_width(field_w),
                            );
                            if password {
                                let (r2, btn) = ui.allocate_exact_size(egui::vec2(btn_w, 24.0), Sense::click());
                                let el_label = if row.is_empty() {
                                    "Show password".to_string()
                                } else {
                                    format!("{} visibility", row)
                                };
                                crate::app_mcp::element(ui, "button", &el_label, r2, ui.is_enabled(), reveal);
                                if btn.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                ui.painter().text(
                                    r2.center(),
                                    egui::Align2::CENTER_CENTER,
                                    if reveal { "Hide" } else { "Show" },
                                    crate::theme::semibold(12.0),
                                    if btn.hovered() { t::text2() } else { t::muted() },
                                );
                                if btn.clicked() {
                                    reveal = !reveal;
                                    reveal_changed = true;
                                }
                            }
                            resp
                        },
                    )
                    .inner;
                focused = resp.has_focus();
                let el_label = if !row.is_empty() { row.clone() } else { hint.to_string() };
                crate::app_mcp::element(ui, "input", &el_label, resp.rect, ui.is_enabled(), false);
                changed = resp.changed();
            });
        if reveal_changed {
            ui.ctx().data_mut(|d| d.insert_temp(reveal_key, reveal));
        }
        if focused {
            ui.painter().rect_stroke(
                frame.response.rect,
                CornerRadius::same(10),
                Stroke::new(1.0, t::accent()),
                egui::StrokeKind::Inside,
            );
        }
    });
    changed
}

/// A web UiInput: a small label above the field, with its own MCP label so the
/// fields can be compared and clicked one by one.
fn labeled_text_input(ui: &mut Ui, label: &str, value: &mut String, hint: &str, password: bool, width: f32) -> bool {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 0.0),
        Layout::top_down(Align::LEFT),
        |ui| {
            ui.set_width(width);
            // Paint the label in a fixed-size slot so a long label (like
            // "Repeat the new password") does not widen its column and push
            // the Save button past the row edge.
            let (slot, _) = ui.allocate_exact_size(egui::vec2(width, 18.0), Sense::hover());
            let font = crate::theme::semibold(13.0);
            let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t::text3());
            let lr = egui::Rect::from_min_size(
                egui::pos2(slot.left(), slot.center().y - galley.size().y / 2.0),
                galley.size(),
            );
            ui.painter().galley(lr.min, galley, t::text3());
            crate::app_mcp::text(ui, "field_label", label, lr);
            ui.add_space(6.0);
            crate::app_mcp::set_row_label(ui, label);
            text_input(ui, value, hint, password, width)
        },
    )
    .inner
}

/// Web UiInput for whole numbers: a compact field, no thick slider or arrows.
fn number_input(ui: &mut Ui, value: &mut i64, min: i64, max: i64, suffix: &str, width: f32) -> bool {
    let width = width.min(ui.available_width()).max(80.0);
    let mut changed = false;
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(t::text());
        ui.spacing_mut().interact_size.y = 34.0;
        let mut focused = false;
        let frame = egui::Frame::new()
            .fill(t::bg())
            .stroke(Stroke::new(1.0, t::line3()))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 4))
            .show(ui, |ui| {
                let inner_w = (width - 24.0).max(36.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let suffix_w = if suffix.is_empty() { 0.0 } else { 28.0 };
                    let field_w = (inner_w - suffix_w).max(36.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(field_w, 34.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            let resp = ui.add(
                                egui::DragValue::new(value)
                                    .range(min..=max)
                                    .speed(1)
                                    .update_while_editing(false),
                            );
                            focused = resp.has_focus();
                            changed = resp.changed();
                        },
                    );
                    if !suffix.is_empty() {
                        ui.label(RichText::new(suffix).size(12.0).color(t::faint()));
                    }
                });
            });
        let row = crate::app_mcp::row_label(ui);
        crate::app_mcp::element(
            ui,
            "input",
            if row.is_empty() { "Number" } else { &row },
            frame.response.rect,
            ui.is_enabled(),
            false,
        );
        if focused {
            ui.painter().rect_stroke(
                frame.response.rect,
                CornerRadius::same(10),
                Stroke::new(1.0, t::accent()),
                egui::StrokeKind::Inside,
            );
        }
    });
    changed
}

fn mem_string(ui: &Ui, id: &str, default: impl FnOnce() -> String) -> String {
    ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_insert_with(egui::Id::new(id), default).clone()
    })
}

fn set_mem_string(ui: &Ui, id: &str, value: &str) {
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(id), value.to_string()));
}

fn format_bytes(bytes: f64) -> String {
    let b = bytes.max(0.0);
    if b >= 1e9 {
        format!("{:.2} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.1} KB", b / 1e3)
    } else {
        format!("{:.0} B", b)
    }
}

fn avatar(ui: &mut Ui, name: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    crate::app_mcp::text(ui, "avatar", name, rect);
    ui.painter().circle_filled(rect.center(), size / 2.0, t::alpha(t::accent(), 36));
    let initial = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into());
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initial,
        crate::theme::semibold(size * 0.4),
        t::accent(),
    );
}

/// Profile header: a 44 px avatar, a two-line name/role block centred on the
/// avatar, and right-aligned actions. Text is placed with measured heights so
/// the name and subtitle centre on the avatar instead of starting at its top.
fn profile_header(ui: &mut Ui, username: &str, sub: &str, right: impl FnOnce(&mut Ui)) {
    let full_w = ui.available_width();
    let (row_rect, _) = ui.allocate_exact_size(egui::vec2(full_w, 44.0), Sense::hover());
    let name_text = if username.is_empty() { "Paired device" } else { username };
    let name_font = crate::theme::semibold(14.0);
    let sub_font = egui::FontId::proportional(12.0);
    let name_galley = ui.painter().layout_no_wrap(name_text.to_string(), name_font.clone(), t::text());
    let sub_galley = ui.painter().layout_no_wrap(sub.to_string(), sub_font, t::muted());
    let line_gap = 2.0;
    let text_h = name_galley.size().y + line_gap + sub_galley.size().y;
    let pad_top = ((44.0 - text_h) / 2.0).max(0.0);

    let av_rect = egui::Rect::from_min_size(row_rect.min, egui::vec2(44.0, 44.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(av_rect), |ui| {
        avatar(ui, if username.is_empty() { "?" } else { username }, 44.0);
    });

    let text_x = row_rect.left() + 44.0 + 14.0;
    let text_w = (full_w - 44.0 - 14.0 - 220.0).max(140.0);
    let text_rect = egui::Rect::from_min_size(egui::pos2(text_x, row_rect.top()), egui::vec2(text_w, 44.0));
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(text_rect).layout(Layout::top_down(Align::LEFT)),
        |ui| {
            ui.set_width(text_w);
            ui.add_space(pad_top);
            let r = ui.label(RichText::new(name_text).font(name_font).color(t::text()));
            crate::app_mcp::text(ui, "profile_name", name_text, r.rect);
            ui.add_space(line_gap);
            let r = ui.label(RichText::new(sub).size(12.0).color(t::muted()));
            crate::app_mcp::text(ui, "profile_sub", sub, r.rect);
        },
    );

    ui.scope_builder(
        egui::UiBuilder::new().max_rect(row_rect).layout(Layout::right_to_left(Align::Center)),
        right,
    );
}

fn role_label(role: &str) -> &'static str {
    if role == "admin" { "Admin" } else { "User" }
}

fn nav_item(ui: &mut Ui, active: bool, icon_name: &str, label: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), Sense::click());
    crate::app_mcp::element(ui, "nav", label, rect, true, active);
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(10), t::surface2());
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(10), t::alpha(t::surface2(), 153));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let icon_color = if active { t::accent() } else { t::muted() };
    let text_color = if active { t::text() } else { t::muted() };
    let icon_rect = egui::Rect::from_min_size(rect.min + egui::vec2(12.0, 11.0), egui::vec2(18.0, 18.0));
    paint_icon(ui, icon_rect, icon_name, icon_color);
    let label_font = if active { crate::theme::semibold(14.0) } else { crate::theme::medium(14.0) };
    let galley = ui.painter().layout_no_wrap(label.to_string(), label_font, text_color);
    let label_x = rect.left() + 40.0;
    ui.painter().galley(
        egui::pos2(label_x, rect.center().y - galley.size().y / 2.0),
        galley.clone(),
        text_color,
    );
    resp.clicked()
}

const SEARCH_SECTIONS: &[(SettingsSection, &str)] = &[
    (SettingsSection::General, "General"),
    (SettingsSection::Desktop, "Desktop"),
    (SettingsSection::Account, "Account"),
    (SettingsSection::Apps, "Apps"),
    (SettingsSection::Sources, "Audio sources"),
    (SettingsSection::Files, "Downloads & files"),
    (SettingsSection::Tags, "Tags & lyrics"),
    (SettingsSection::Navidrome, "Navidrome"),
    (SettingsSection::Library, "Library"),
    (SettingsSection::Users, "Users"),
    (SettingsSection::Server, "Server"),
    (SettingsSection::Developer, "Developer"),
    (SettingsSection::Updates, "Updates"),
    (SettingsSection::About, "About"),
];

const SEARCH_ROWS: &[(SettingsSection, &str, &str)] = &[
    (SettingsSection::General, "Theme", "Dark, grey, light, or follow the system."),
    (SettingsSection::General, "Pure black (OLED)", "Use true black backgrounds in dark mode."),
    (SettingsSection::General, "Font", "Choose the font for the whole app."),
    (SettingsSection::General, "Keyboard shortcuts", "Control playback and move around without the mouse."),
    (SettingsSection::General, "Library-only mode", "Turn off external downloads."),
    (SettingsSection::General, "Stream quality (Wi-Fi / unmetered)", "Quality for streams."),
    (SettingsSection::General, "Songs to preload", "Preload upcoming songs."),
    (SettingsSection::General, "Up next pill", "Show the Up next song pill."),
    (SettingsSection::General, "Default sort", "How songs, albums and artists are listed."),
    (SettingsSection::General, "Last sync", "When the library last came from the server."),
    (SettingsSection::General, "Auto sync", "Sync the library, playlists and likes every 5 minutes."),
    (SettingsSection::Desktop, "Local files", "Matched songs play from disk."),
    (SettingsSection::Desktop, "Cache limit", "Old covers and stream files are removed after this limit."),
    (SettingsSection::Desktop, "Streamed songs in cache", "How many streamed songs stay cached."),
    (SettingsSection::Desktop, "Cache use", "Counts cover art and stream audio only."),
    (SettingsSection::Desktop, "Show album column", "Show the album column in song tables."),
    (SettingsSection::Desktop, "Show format column", "Show the audio format column in song tables."),
    (SettingsSection::Desktop, "Auto-fetch artist info", "Fetch a bio, photo and banner when an artist page opens."),
    (SettingsSection::Desktop, "Enable app MCP server", "Starts a local MCP endpoint for this app."),
    (SettingsSection::Desktop, "Port", "Local port for the endpoint."),
    (SettingsSection::Desktop, "Endpoint", "Streamable HTTP address for your MCP client."),
    (SettingsSection::Account, "Username", "Change the name you sign in with."),
    (SettingsSection::Account, "Password", "Change your password."),
    (SettingsSection::Account, "Storage", "Storage used by your downloads."),
    (SettingsSection::Apps, "Paired apps", "Apps paired with your account."),
    (SettingsSection::Apps, "Pair a phone", "Pair a new app or phone."),
    (SettingsSection::Sources, "Audio sources", "Pick the sources downloads can come from."),
    (SettingsSection::Sources, "Subsonic API", "Let Subsonic apps use this server."),
    (SettingsSection::Sources, "Aurral", "Let Aurral use Downtify as a download source."),
    (SettingsSection::Sources, "Enable slskd", "Use slskd as an audio source."),
    (SettingsSection::Sources, "slskd URL", "For example http://slskd:5030"),
    (SettingsSection::Sources, "slskd API key", "API key for slskd."),
    (SettingsSection::Sources, "slskd folder", "Folder shared by slskd."),
    (SettingsSection::Sources, "slskd downloads folder", "Where slskd writes unfinished downloads."),
    (SettingsSection::Sources, "Outage pause", "Pause the queue after failed searches."),
    (SettingsSection::Sources, "Enable Deemix", "Use Deemix as an audio source."),
    (SettingsSection::Sources, "Deemix URL", "For example http://deemix:6595"),
    (SettingsSection::Sources, "Deemix downloads folder", "Where Deemix writes downloads."),
    (SettingsSection::Sources, "Deemix local folder", "Folder shared by Deemix."),
    (SettingsSection::Sources, "Deemix quality", "Quality for Deemix downloads."),
    (SettingsSection::Sources, "Deemix timeout", "Seconds to wait for one download."),
    (SettingsSection::Files, "Minimum free space (GB)", "Pause downloads when the disk is full."),
    (SettingsSection::Files, "Format", "Format for new downloads."),
    (SettingsSection::Files, "Bitrate", "Bitrate for lossy formats."),
    (SettingsSection::Files, "Keep YouTube original", "Copy YouTube's own audio stream."),
    (SettingsSection::Files, "Verify downloaded audio", "Decode each new download once."),
    (SettingsSection::Files, "Avoid formats", "Formats a download never brings into the library."),
    (SettingsSection::Files, "slskd quality", "Quality ladder for Soulseek files."),
    (SettingsSection::Files, "Starting point", "Quality ladder presets."),
    (SettingsSection::Files, "Quality bands", "Bands of quality for slskd files."),
    (SettingsSection::Files, "Formats", "Formats tried in this order."),
    (SettingsSection::Files, "Edit per format", "Lowest bitrate per format."),
    (SettingsSection::Files, "Search harder", "Search again before using last-resort bands."),
    (SettingsSection::Files, "Time limits", "Timeouts for slskd downloads."),
    (SettingsSection::Files, "File name template", "Template for saved file names."),
    (SettingsSection::Files, "Organize by artist", "Put songs in artist folders."),
    (SettingsSection::Files, "Organize by album", "Put songs in album folders."),
    (SettingsSection::Files, "Match folder case", "Match the case of existing folders."),
    (SettingsSection::Files, "Overwrite existing files", "Replace files that already exist."),
    (SettingsSection::Files, "Keep the better file", "Do not replace a file with lower quality."),
    (SettingsSection::Files, "Generate M3U playlists", "Write an M3U file for playlist downloads."),
    (SettingsSection::Files, "Playlist cover art", "Save cover art for playlists."),
    (SettingsSection::Files, "Artist images", "Save artist photos and banners."),
    (SettingsSection::Files, "Download music videos", "Save each song's music video next to it."),
    (SettingsSection::Files, "Music video name", "Template for the video file name."),
    (SettingsSection::Files, "Music video format", "Container for music videos."),
    (SettingsSection::Files, "Music video quality", "Largest height for music videos."),
    (SettingsSection::Files, "Parallel downloads", "How many downloads run at the same time."),
    (SettingsSection::Files, "Maintenance download slots", "Slots kept for maintenance downloads."),
    (SettingsSection::Files, "Delay between downloads", "Wait before each download."),
    (SettingsSection::Files, "Retry budget (minutes)", "Minutes to keep retrying failed downloads."),
    (SettingsSection::Files, "Longest track", "Skip tracks longer than this."),
    (SettingsSection::Files, "Sync delay", "Wait before an external sync."),
    (SettingsSection::Tags, "Download cover art", "Save and embed cover art."),
    (SettingsSection::Tags, "Largest cover", "Embed the largest cover."),
    (SettingsSection::Tags, "Cover size (px)", "Size of saved cover art."),
    (SettingsSection::Tags, "Smallest acceptable cover (px)", "Look for a larger cover below this size."),
    (SettingsSection::Tags, "Download lyrics", "Save lyrics with downloads."),
    (SettingsSection::Tags, "Synced lyrics only", "Plain lyrics count as not found."),
    (SettingsSection::Tags, "LRC beside the song", "Write the .lrc file next to the audio file."),
    (SettingsSection::Tags, "Lyrics folder", "Where .lrc files go."),
    (SettingsSection::Tags, "Lyrics sources", "Which lyric providers to try."),
    (SettingsSection::Tags, "Write ISRC", "Save each recording's ISRC code."),
    (SettingsSection::Tags, "AcoustID", "Identify songs by their sound."),
    (SettingsSection::Tags, "Write ReplayGain", "Measure each download and write gain tags."),
    (SettingsSection::Navidrome, "Enable Navidrome", "Send downloaded playlists and songs to Navidrome."),
    (SettingsSection::Navidrome, "Navidrome URL", "For example http://navidrome:4533"),
    (SettingsSection::Navidrome, "Navidrome user", "Navidrome username."),
    (SettingsSection::Navidrome, "Navidrome password", "Navidrome password."),
    (SettingsSection::Navidrome, "Navidrome admin user", "Navidrome admin username."),
    (SettingsSection::Navidrome, "Navidrome admin password", "Navidrome admin password."),
    (SettingsSection::Navidrome, "Sync Navidrome", "Send downloaded songs to Navidrome."),
    (SettingsSection::Navidrome, "Public playlists", "Make synced playlists public."),
    (SettingsSection::Navidrome, "Scan after download", "Ask Navidrome to scan after a download."),
    (SettingsSection::Navidrome, "Scan when idle", "Hold scans while a client is playing."),
    (SettingsSection::Navidrome, "Full scan", "Run a full Navidrome scan."),
    (SettingsSection::Navidrome, "Scan wait (seconds)", "Wait before scanning."),
    (SettingsSection::Navidrome, "Client name", "Name shown to Navidrome."),
    (SettingsSection::Navidrome, "API version", "Navidrome API version."),
    (SettingsSection::Navidrome, "Rating run repeat", "How often to rate Navidrome songs."),
    (SettingsSection::Navidrome, "Rating scale", "How ratings are chosen."),
    (SettingsSection::Library, "Allow playlist sharing", "Let users share public playlists."),
    (SettingsSection::Library, "Per-user library", "Give each account its own library view."),
    (SettingsSection::Library, "Per-user download folders", "Put each account's downloads in its own folder."),
    (SettingsSection::Library, "Cache cover art", "Keep cover art in a local cache."),
    (SettingsSection::Library, "Albums in search", "Let search include albums."),
    (SettingsSection::Library, "Mini player", "Show the floating player bar while music plays."),
    (SettingsSection::Library, "Primary library folder", "Folder for the shared library."),
    (SettingsSection::Library, "External library folders", "Already-tagged audio folders."),
    (SettingsSection::Library, "Artwork minimum (px)", "Smallest artwork for library upgrade."),
    (SettingsSection::Library, "Artwork source", "Source for library upgrade artwork."),
    (SettingsSection::Users, "Users", "All accounts on this server."),
    (SettingsSection::Users, "Reload users", "Reload the user list."),
    (SettingsSection::Server, "Server name", "The name apps and LAN discovery show."),
    (SettingsSection::Server, "Server ID", "Shown in the paired apps."),
    (SettingsSection::Server, "Backup interval (hours)", "Hours between automatic backups."),
    (SettingsSection::Server, "Memory budget (GB)", "Memory for heavy library jobs."),
    (SettingsSection::Developer, "Simulate server down", "Block sync and server requests."),
    (SettingsSection::Updates, "Check for updates", "Check GitHub Releases for a newer version."),
    (SettingsSection::About, "About", "About Downtify Desktop."),
];

fn section_title(section: SettingsSection) -> &'static str {
    SEARCH_SECTIONS
        .iter()
        .find(|(s, _)| *s == section)
        .map(|(_, l)| *l)
        .unwrap_or("Settings")
}

/// Web SettingsSearch: a header search box that finds a section or setting and
/// opens it. Results open the section and scroll it to the top.
fn settings_search(ui: &mut Ui, width: f32, admin: bool) -> Option<SettingsSection> {
    let ctx = ui.ctx().clone();
    let query_id = egui::Id::new("settings-search-query");
    let open_id = egui::Id::new("settings-search-open");
    let mut query = ctx.data(|d| d.get_temp::<String>(query_id)).unwrap_or_default();
    let mut open = ctx.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let mut picked: Option<SettingsSection> = None;
    let mut focused = false;
    let mut field_rect = egui::Rect::NOTHING;
    let mut frame_rect = egui::Rect::NOTHING;
    ui.allocate_ui_with_layout(
        egui::vec2(width, 44.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().interact_size.y = 34.0;
            let frame = egui::Frame::new()
                .fill(t::bg())
                .stroke(Stroke::new(1.0, t::line3()))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 4))
                .show(ui, |ui| {
                    let inner_w = (width - 24.0).max(60.0);
                    ui.set_max_width(inner_w);
                    ui.allocate_ui_with_layout(
                        egui::vec2(inner_w, 34.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let (ir, _) = ui.allocate_exact_size(egui::vec2(17.0, 17.0), Sense::hover());
                            paint_icon(ui, ir, "search", t::faint());
                            let clear_w = if query.is_empty() { 0.0 } else { 22.0 + 8.0 };
                            let field_w = (inner_w - 17.0 - 8.0 - clear_w - 8.0).max(60.0);
                            let resp = ui.add_sized(
                                [field_w, 34.0],
                                egui::TextEdit::singleline(&mut query)
                                    .hint_text("Search settings")
                                    .frame(egui::Frame::NONE)
                                    .margin(Margin::symmetric(0, 0))
                                    .align(egui::Align2::LEFT_CENTER)
                                    .text_color(t::text())
                                    .desired_width(field_w),
                            );
                            crate::app_mcp::element(ui, "input", "Search settings", resp.rect, true, false);
                            focused = resp.has_focus();
                            if resp.has_focus() || resp.changed() {
                                open = true;
                            }
                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                open = false;
                                query.clear();
                            }
                            if !query.is_empty() {
                                let (cr, cb) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::click());
                                crate::app_mcp::element(ui, "button", "Clear settings search", cr, true, false);
                                if cb.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                paint_icon(ui, egui::Rect::from_center_size(cr.center(), egui::vec2(14.0, 14.0)), "x", if cb.hovered() { t::text() } else { t::muted() });
                                if cb.clicked() {
                                    query.clear();
                                    open = false;
                                }
                            }
                        },
                    );
                });
            frame_rect = frame.response.rect;
            field_rect = frame.response.rect;
            if focused {
                ui.painter().rect_stroke(
                    frame_rect,
                    CornerRadius::same(10),
                    Stroke::new(1.0, t::accent()),
                    egui::StrokeKind::Inside,
                );
            }
        },
    );

    let q = query.trim().to_lowercase();
    if open && !q.is_empty() {
        let mut results: Vec<(SettingsSection, String, String)> = Vec::new();
        for (section, label) in SEARCH_SECTIONS {
            if section.is_admin() && !admin {
                continue;
            }
            if label.to_lowercase().contains(&q) {
                results.push((*section, (*label).to_string(), "Settings section".to_string()));
            }
        }
        for (section, title, hint) in SEARCH_ROWS {
            if section.is_admin() && !admin {
                continue;
            }
            if title.to_lowercase().contains(&q) || hint.to_lowercase().contains(&q) {
                results.push((*section, (*title).to_string(), (*hint).to_string()));
                if results.len() >= 12 {
                    break;
                }
            }
        }
        let mut over_popup = false;
        let popup_pos = egui::pos2(field_rect.left(), field_rect.bottom() + 8.0);
        egui::Area::new(egui::Id::new("settings-search-results"))
            .order(egui::Order::Foreground)
            .fixed_pos(popup_pos)
            .show(&ctx, |ui| {
                egui::Frame::new()
                    .fill(t::surface())
                    .stroke(Stroke::new(1.0, t::line3()))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        if results.is_empty() {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(width - 12.0, 40.0), Sense::hover());
                            ui.painter().text(
                                egui::pos2(r.left() + 12.0, r.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("Nothing in Settings matches \u{201c}{}\u{201d}", query.trim()),
                                crate::theme::medium(13.0),
                                t::muted(),
                            );
                        } else {
                            for (section, title, hint) in &results {
                                let row_h = if hint.is_empty() { 36.0 } else { 50.0 };
                                let (r, resp) = ui.allocate_exact_size(egui::vec2(width - 12.0, row_h), Sense::click());
                                if r.contains(ui.ctx().pointer_hover_pos().unwrap_or(egui::Pos2::ZERO)) {
                                    over_popup = true;
                                }
                                let label = format!("{} \u{2014} {}", title, section_title(*section));
                                crate::app_mcp::element(ui, "button", &label, r, true, false);
                                if resp.hovered() {
                                    ui.painter().rect_filled(r, CornerRadius::same(10), t::surface2());
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let clip = r.shrink2(egui::vec2(10.0, 0.0));
                                if hint.is_empty() {
                                    ui.painter().with_clip_rect(clip).text(
                                        egui::pos2(r.left() + 12.0, r.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        title,
                                        crate::theme::semibold(14.0),
                                        t::text(),
                                    );
                                } else {
                                    ui.painter().with_clip_rect(clip).text(
                                        egui::pos2(r.left() + 12.0, r.top() + 16.0),
                                        egui::Align2::LEFT_CENTER,
                                        title,
                                        crate::theme::semibold(14.0),
                                        t::text(),
                                    );
                                    ui.painter().with_clip_rect(clip).text(
                                        egui::pos2(r.left() + 12.0, r.top() + 34.0),
                                        egui::Align2::LEFT_CENTER,
                                        hint,
                                        egui::FontId::proportional(12.0),
                                        t::muted(),
                                    );
                                }
                                if resp.clicked() {
                                    picked = Some(*section);
                                }
                            }
                        }
                    });
            });
        if !focused && !over_popup && ctx.input(|i| i.pointer.any_click()) {
            open = false;
        }
    }
    if picked.is_some() {
        query.clear();
        open = false;
    }
    ctx.data_mut(|d| {
        d.insert_temp(query_id, query);
        d.insert_temp(open_id, open);
    });
    picked
}

fn prefs_json(app: &App) -> Value {
    json!({
        "show_lyrics": app.store.settings.show_lyrics,
        "play_videos": app.store.settings.play_videos,
        "normalize_volume": app.store.settings.normalize_volume,
        "search_albums": app.store.settings.search_albums,
        "show_public_playlists": app.store.settings.show_public_playlists,
    })
}

// ---------- entry points ----------

pub fn show(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    app.ensure_account(&ctx);
    let is_admin = app.queue_is_admin();
    let preview = is_admin && app.settings_preview_user;
    let admin = is_admin && !preview;
    if preview && app.settings_section.is_admin() {
        app.settings_section = SettingsSection::General;
    }
    if app.settings_section == SettingsSection::Apps
        && !app.account.devices_requested
        && !app.account.busy
    {
        app.load_account_devices(&ctx);
    }
    if admin
        && (app.settings_section.is_admin() || app.settings_section == SettingsSection::General)
    {
        app.ensure_server_settings(&ctx);
    }

    let mut search_jump: Option<SettingsSection> = None;
    let header_w = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(header_w, 0.0),
        Layout::left_to_right(Align::Min),
        |ui| {
            let search_w = 340.0_f32.min((header_w * 0.48).max(220.0));
            let left_w = (header_w - search_w - 16.0).max(200.0);
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.set_width(left_w);
                    ui.label(RichText::new("Settings").font(crate::theme::display(32.0)).color(t::text()));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Your account, the desktop client, and (for admins) the server.")
                            .size(14.0)
                            .color(t::muted()),
                    );
                },
            );
            ui.add_space(16.0);
            search_jump = settings_search(ui, search_w, admin);
        },
    );
    if let Some(section) = search_jump {
        app.settings_section = section;
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("settings-scroll-top"), true));
    }
    ui.add_space(18.0);

    let avail_h = ui.available_height();
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(220.0, avail_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.set_width(220.0);
                egui::ScrollArea::vertical()
                    .id_salt("settings-nav")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(220.0);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        let sections: Vec<(SettingsSection, &str, &str)> = vec![
                            (SettingsSection::General, "sliders", "General"),
                            (SettingsSection::Desktop, "monitor", "Desktop"),
                            (SettingsSection::Account, "user", "Account"),
                            (SettingsSection::Apps, "monitor", "Apps"),
                            (SettingsSection::Sources, "download", "Audio sources"),
                            (SettingsSection::Files, "folder", "Downloads & files"),
                            (SettingsSection::Tags, "tag", "Tags & lyrics"),
                            (SettingsSection::Navidrome, "server", "Navidrome"),
                            (SettingsSection::Library, "library", "Library"),
                            (SettingsSection::Users, "users", "Users"),
                            (SettingsSection::Server, "hard-drive", "Server"),
                            (SettingsSection::Developer, "settings", "Developer"),
                            (SettingsSection::Updates, "refresh", "Updates"),
                            (SettingsSection::About, "info", "About"),
                        ];
                        for (section, icon_name, label) in sections {
                            if section.is_admin() && !admin {
                                continue;
                            }
                            if nav_item(
                                ui,
                                app.settings_section == section,
                                icon_name,
                                label,
                            ) {
                                app.settings_section = section;
                            }
                        }
                        if is_admin {
                            ui.add_space(10.0);
                            divider(ui);
                            ui.add_space(10.0);
                            let mut preview_on = app.settings_preview_user;
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Preview as user")
                                        .size(13.0)
                                        .color(if preview_on { t::text() } else { t::muted() }),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    web_switch(ui, &mut preview_on);
                                });
                            });
                            ui.label(
                                RichText::new("Hide admin sections and controls.")
                                    .size(11.5)
                                    .color(t::faint()),
                            );
                            if preview_on != app.settings_preview_user {
                                app.settings_preview_user = preview_on;
                                app.settings_section = SettingsSection::General;
                            }
                        }
                    });
            },
        );
        ui.add_space(32.0);
        let content_w = ui.available_width().min(1000.0);
        ui.allocate_ui_with_layout(
            egui::vec2(content_w, avail_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.set_width(content_w);
                egui::ScrollArea::vertical()
                    .id_salt("settings-content")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(content_w);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        if ui
                            .ctx()
                            .data(|d| d.get_temp::<bool>(egui::Id::new("settings-scroll-top")))
                            .unwrap_or(false)
                        {
                            ui.ctx()
                                .data_mut(|d| d.insert_temp(egui::Id::new("settings-scroll-top"), false));
                            ui.scroll_to_cursor(Some(Align::TOP));
                        }
                        match app.settings_section {
                            SettingsSection::General => general(app, ui),
                            SettingsSection::Desktop => desktop(app, ui),
                            SettingsSection::Account => account(app, ui),
                            SettingsSection::Apps => apps_section(app, ui, admin),
                            section if section.is_admin() => admin_settings(app, ui),
                            SettingsSection::Developer => developer(app, ui),
                            SettingsSection::Updates => updates(app, ui),
                            SettingsSection::About => about_content(app, ui),
                            _ => {}
                        }
                    });
            },
        );
    });
    update_dialogs(app, &ctx);
}

// ---------- Updates ----------

fn updates(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();

    let status = app.update.status.clone();
    let mut check = false;
    let mut open_update = false;
    let mut restart = false;
    let mut open_history = false;

    group(
        ui,
        "App updates",
        &format!(
            "Current version: v{}. Updates come from GitHub Releases. {}",
            crate::update::CURRENT_VERSION,
            if crate::update::can_auto_update() {
                "Automatic install works in this build."
            } else {
                "Automatic install works in the Windows build and the Linux AppImage build."
            }
        ),
        |ui| {
            match &status {
                UpdateStatus::Idle => {
                    setting_row(ui, "Check for updates", "Check GitHub Releases for a newer version.", |ui| {
                        if ui.add(MaterialButton::filled("Check")).clicked() {
                            check = true;
                        }
                    });
                }
                UpdateStatus::Checking => {
                    setting_row(ui, "Checking GitHub releases…", "This takes a moment.", |ui| {
                        ui.add(egui_material3::MaterialProgress::linear().indeterminate(true));
                    });
                }
                UpdateStatus::UpToDate(version) => {
                    setting_row(ui, "Up to date", &format!("You have version v{version}."), |ui| {
                        if ui.add(MaterialButton::outlined("Check again")).clicked() {
                            check = true;
                        }
                    });
                }
                UpdateStatus::Available(release) => {
                    setting_row(
                        ui,
                        &format!("Update available (v{})", release.version),
                        "Open the release notes and install the new version.",
                        |ui| {
                            if ui.add(MaterialButton::filled("View update")).clicked() {
                                open_update = true;
                            }
                        },
                    );
                }
                UpdateStatus::Downloading { release, progress } => {
                    let pct = if *progress >= 0.0 {
                        format!("{:.0}%", (*progress * 100.0).clamp(0.0, 100.0))
                    } else {
                        String::new()
                    };
                    let title = if pct.is_empty() {
                        format!("Downloading v{}…", release.version)
                    } else {
                        format!("Downloading v{}… {pct}", release.version)
                    };
                    stacked_row(ui, &title, "The checksum is checked before the update is installed.", |ui| {
                        progress_bar(ui, if *progress >= 0.0 { *progress } else { 0.35 });
                    });
                }
                UpdateStatus::Installed(release) => {
                    setting_row(
                        ui,
                        &format!("Update ready (v{})", release.version),
                        "Restart Downtify to finish installing the new version.",
                        |ui| {
                            if ui.add(MaterialButton::filled("Restart")).clicked() {
                                restart = true;
                            }
                        },
                    );
                }
                UpdateStatus::Error(err) => {
                    setting_row(ui, "Could not check for updates", err, |ui| {
                        if ui.add(MaterialButton::outlined("Retry")).clicked() {
                            check = true;
                        }
                    });
                }
            }

            let mut auto_check = app.store.settings.auto_check_updates;
            let mut auto_changed = false;
            setting_row(
                ui,
                "Update notifications",
                "Check daily and notify when a new release is available.",
                |ui| {
                    if web_switch(ui, &mut auto_check) {
                        auto_changed = true;
                    }
                },
            );
            if auto_changed {
                app.store.settings.auto_check_updates = auto_check;
                if auto_check {
                    app.maybe_check_updates(&ctx);
                }
                app.save();
            }

            setting_row(
                ui,
                "Version history",
                "View release notes for past versions.",
                |ui| {
                    if ui.add(MaterialButton::outlined("View")).clicked() {
                        open_history = true;
                    }
                },
            );
        },
    );

    if check {
        app.check_updates(&ctx, true);
    }
    if open_update {
        app.update.update_dialog = true;
    }
    if restart {
        app.restart_for_update(&ctx);
    }
    if open_history {
        app.update.history_dialog = true;
        app.load_update_history(&ctx);
    }
}

fn progress_bar(ui: &mut Ui, frac: f32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), t::raised());
    let fill = egui::Rect::from_min_size(
        rect.min,
        egui::vec2(rect.width() * frac.clamp(0.0, 1.0), 6.0),
    );
    ui.painter().rect_filled(fill, CornerRadius::same(3), t::accent());
}

fn modal_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(t::surface())
        .stroke(Stroke::new(1.0, t::line2()))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(20))
}

fn clean_inline_markdown(text: &str) -> String {
    let mut out = text.replace("**", "").replace("__", "").replace('`', "");
    while let Some(start) = out.find("](") {
        let Some(open) = out[..start].rfind('[') else { break };
        let Some(close) = out[start + 2..].find(')') else { break };
        let label = out[open + 1..start].to_string();
        out.replace_range(open..=start + 2 + close, &label);
    }
    out
}

fn release_notes_ui(ui: &mut Ui, notes: &str) {
    egui::Frame::new()
        .fill(t::surface2())
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt("release-notes-scroll")
                .max_height(280.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if notes.trim().is_empty() {
                        ui.label(RichText::new("A new release is ready.").size(13.0).color(t::muted()));
                        return;
                    }
                    for line in notes.lines() {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            ui.add_space(6.0);
                            continue;
                        }
                        if let Some(h) = trimmed.strip_prefix("### ") {
                            ui.label(RichText::new(clean_inline_markdown(h)).font(crate::theme::semibold(14.0)).color(t::text()));
                        } else if let Some(h) = trimmed.strip_prefix("## ") {
                            ui.label(RichText::new(clean_inline_markdown(h)).font(crate::theme::semibold(15.0)).color(t::text()));
                        } else if let Some(h) = trimmed.strip_prefix("# ") {
                            ui.label(RichText::new(clean_inline_markdown(h)).font(crate::theme::semibold(16.0)).color(t::text()));
                        } else if let Some(item) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
                            ui.horizontal_top(|ui| {
                                ui.label(RichText::new("•").size(13.0).color(t::muted()));
                                ui.add(egui::Label::new(RichText::new(clean_inline_markdown(item)).size(13.0).color(t::text2())).wrap());
                            });
                        } else {
                            ui.add(egui::Label::new(RichText::new(clean_inline_markdown(trimmed)).size(13.0).color(t::text2())).wrap());
                        }
                    }
                });
        });
}

fn update_dialogs(app: &mut App, ctx: &egui::Context) {
    if app.update.update_dialog {
        update_dialog(app, ctx);
    }
    if app.update.history_dialog {
        history_dialog(app, ctx);
    }
}

fn update_dialog(app: &mut App, ctx: &egui::Context) {
    let status = app.update.status.clone();
    let mut close = false;
    let mut download = false;
    let mut retry = false;
    let mut restart = false;

    egui::Window::new("Downtify update")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .order(egui::Order::Foreground)
        .frame(modal_frame())
        .show(ctx, |ui| {
            ui.set_width(520.0);
            let heading = match &status {
                UpdateStatus::Available(r) => format!("Downtify (Ackvyn) v{}", r.version),
                UpdateStatus::Downloading { release, .. } => format!("Downtify (Ackvyn) v{}", release.version),
                UpdateStatus::Installed(r) => format!("Downtify (Ackvyn) v{}", r.version),
                UpdateStatus::Error(_) => "Update failed".to_string(),
                _ => "Downtify update".to_string(),
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(heading).font(crate::theme::display_semibold(20.0)).color(t::text()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(MaterialIconButton::standard("x").compact().label("Close")).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);

            match &status {
                UpdateStatus::Available(release) => {
                    if let Some(asset) = release.platform_asset() {
                        if asset.size > 0 {
                            ui.label(
                                RichText::new(format!("Download size: {}", format_bytes(asset.size as f64)))
                                    .size(12.5)
                                    .color(t::muted()),
                            );
                            ui.add_space(6.0);
                        }
                    }
                    release_notes_ui(ui, &release.notes);
                    ui.add_space(12.0);
                    if crate::update::can_auto_update() {
                        ui.label(
                            RichText::new(crate::update::auto_update_note())
                                .size(12.5)
                                .color(t::muted()),
                        );
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.add(MaterialButton::filled("Download & install").leading_icon("download")).clicked() {
                                download = true;
                            }
                            if ui.add(MaterialButton::outlined("Close")).clicked() {
                                close = true;
                            }
                        });
                    } else {
                        ui.label(
                            RichText::new(crate::update::auto_update_note())
                                .size(12.5)
                                .color(t::muted()),
                        );
                        ui.add_space(8.0);
                        if !release.html_url.is_empty() {
                            ui.hyperlink_to("Open the release page on GitHub", &release.html_url);
                            ui.add_space(6.0);
                        }
                        if ui.add(MaterialButton::outlined("Close")).clicked() {
                            close = true;
                        }
                    }
                }
                UpdateStatus::Downloading { release, progress } => {
                    let pct = if *progress >= 0.0 {
                        format!("{:.0}%", (*progress * 100.0).clamp(0.0, 100.0))
                    } else {
                        "…".to_string()
                    };
                    ui.label(
                        RichText::new(format!("Downloading v{}… {pct}", release.version))
                            .size(13.0)
                            .color(t::text2()),
                    );
                    ui.add_space(8.0);
                    progress_bar(ui, if *progress >= 0.0 { *progress } else { 0.35 });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("The checksum is checked before the update is installed.")
                            .size(12.5)
                            .color(t::muted()),
                    );
                }
                UpdateStatus::Installed(release) => {
                    ui.label(
                        RichText::new(format!("v{} is ready. Restart Downtify to finish installing it.", release.version))
                            .size(13.0)
                            .color(t::text2()),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.add(MaterialButton::filled("Restart now")).clicked() {
                            restart = true;
                        }
                        if ui.add(MaterialButton::outlined("Later")).clicked() {
                            close = true;
                        }
                    });
                }
                UpdateStatus::Error(err) => {
                    ui.label(RichText::new(err).size(13.0).color(t::danger()));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.add(MaterialButton::filled("Try again")).clicked() {
                            retry = true;
                        }
                        if ui.add(MaterialButton::outlined("Close")).clicked() {
                            close = true;
                        }
                    });
                }
                _ => {
                    ui.label(RichText::new("No update is ready right now.").size(13.0).color(t::muted()));
                    ui.add_space(10.0);
                    if ui.add(MaterialButton::outlined("Close")).clicked() {
                        close = true;
                    }
                }
            }
        });

    if download {
        app.start_update_download(ctx);
    }
    if restart {
        app.restart_for_update(ctx);
    }
    if retry {
        close = true;
        app.check_updates(ctx, true);
    }
    if close {
        app.update.update_dialog = false;
    }
}

fn history_dialog(app: &mut App, ctx: &egui::Context) {
    let history = app.update.history.clone();
    let mut close = false;
    let mut retry = false;

    egui::Window::new("Version history")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .order(egui::Order::Foreground)
        .frame(modal_frame())
        .show(ctx, |ui| {
            ui.set_width(520.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Version history").font(crate::theme::display_semibold(20.0)).color(t::text()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(MaterialIconButton::standard("x").compact().label("Close")).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(8.0);
            match &history {
                ReleaseHistoryState::Idle | ReleaseHistoryState::Loading => {
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        ui.add(egui_material3::MaterialProgress::circular().indeterminate(true).size(egui::vec2(16.0, 16.0)));
                        ui.label(RichText::new("Checking GitHub releases…").size(13.0).color(t::muted()));
                    });
                    ui.add_space(18.0);
                }
                ReleaseHistoryState::Error(err) => {
                    ui.label(RichText::new(err).size(13.0).color(t::danger()));
                    ui.add_space(10.0);
                    if ui.add(MaterialButton::filled("Retry")).clicked() {
                        retry = true;
                    }
                }
                ReleaseHistoryState::Loaded(releases) => {
                    if releases.is_empty() {
                        ui.label(RichText::new("No releases found on GitHub.").size(13.0).color(t::muted()));
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("version-history-scroll")
                            .max_height(430.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                for (index, release) in releases.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&release.tag_name)
                                                .font(crate::theme::semibold(15.0))
                                                .color(t::accent()),
                                        );
                                        if release.prerelease {
                                            ui.label(RichText::new("pre-release").size(11.5).color(t::muted()));
                                        }
                                        if !release.published_at.is_empty() {
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                ui.label(
                                                    RichText::new(release.published_at.get(..10).unwrap_or(&release.published_at))
                                                        .size(12.0)
                                                        .color(t::muted()),
                                                );
                                            });
                                        }
                                    });
                                    if !release.html_url.is_empty() {
                                        ui.hyperlink_to("Open on GitHub", &release.html_url);
                                        ui.add_space(4.0);
                                    }
                                    release_notes_ui(ui, &release.notes);
                                    if index < releases.len() - 1 {
                                        ui.add_space(8.0);
                                        divider(ui);
                                        ui.add_space(8.0);
                                    }
                                }
                            });
                    }
                }
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add(MaterialButton::outlined("Close")).clicked() {
                    close = true;
                }
            });
        });

    if retry {
        app.load_update_history(ctx);
    }
    if close {
        app.update.history_dialog = false;
    }
}

/// Preset accent swatches plus a custom colour picker.
fn accent_picker(app: &mut App, ui: &mut Ui) {
    let current = app.store.settings.accent_color.trim().to_ascii_lowercase();
    let mut chosen: Option<String> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        for (name, value) in crate::theme::web::ACCENT_PRESETS {
            let selected = if value.is_empty() {
                current.is_empty()
            } else {
                current.eq_ignore_ascii_case(value)
            };
            let color = if value.is_empty() {
                t::accent()
            } else {
                t::parse_hex(value).unwrap_or_else(t::accent)
            };
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::click());
            crate::app_mcp::element(ui, "button", &format!("Accent {name}"), rect, true, selected);
            ui.painter().circle_filled(rect.center(), 11.0, color);
            if selected {
                ui.painter().circle_stroke(
                    rect.center(),
                    12.5,
                    Stroke::new(2.0, t::text()),
                );
                paint_icon(
                    ui,
                    egui::Rect::from_center_size(rect.center(), egui::vec2(12.0, 12.0)),
                    "check",
                    t::contrast_color(color),
                );
            }
            if resp.clicked() {
                chosen = Some(value.to_string());
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            resp.on_hover_text(name);
        }
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let mut rgb = t::parse_hex(&current)
            .map(|c| [c.r(), c.g(), c.b()])
            .unwrap_or_else(|| {
                let c = t::accent();
                [c.r(), c.g(), c.b()]
            });
        let picker = ui.color_edit_button_srgb(&mut rgb);
        crate::app_mcp::element(
            ui,
            "button",
            "Custom accent color",
            picker.rect,
            true,
            !current.is_empty()
                && !crate::theme::web::ACCENT_PRESETS
                    .iter()
                    .any(|(_, v)| !v.is_empty() && current.eq_ignore_ascii_case(v)),
        );
        if picker.changed() {
            chosen = Some(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]));
        }
        ui.label(RichText::new("Custom").size(13.0).color(t::text2()));
        if !current.is_empty() && ui.add(MaterialButton::text("Reset")).clicked() {
            chosen = Some(String::new());
        }
        if !current.is_empty() {
            ui.label(RichText::new(current.clone()).size(12.0).color(t::faint()));
        }
    });
    if let Some(value) = chosen {
        if app.store.settings.accent_color != value {
            app.store.settings.accent_color = value;
            app.applied_theme = None;
            app.save();
        }
    }
}

// ---------- General (web account and preferences) ----------

fn general(app: &mut App, ui: &mut Ui) {
    if let Some((msg, ok)) = app.account.message.clone() {
        notice(ui, &msg, ok);
    }
    if let Some(err) = app.account.error.clone() {
        notice(ui, &err, false);
        if ui.add(MaterialButton::outlined("Try again")).clicked() {
            app.account.loaded = false;
            app.load_account(ui.ctx());
        }
        ui.add_space(4.0);
    }
    if !app.account.loaded {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new("Loading your account…").size(13.0).color(t::muted()));
        });
        ui.add_space(12.0);
    }

    let session = app.session.clone();
    let username = session.as_ref().map(|s| s.username.clone()).unwrap_or_default();
    let role = if app.account.role.is_empty() {
        session.as_ref().map(|s| s.role.clone()).unwrap_or_default()
    } else {
        app.account.role.clone()
    };
    let server_name = session.as_ref().map(|s| s.server_name.clone()).unwrap_or_default();
    let admin = app.queue_is_admin() && !app.settings_preview_user;

    group(ui, "Account", "Who is signed in on this computer.", |ui| {
        egui::Frame::new()
            .inner_margin(Margin::symmetric(20, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let sub = format!("{} · {}", role_label(&role), if server_name.is_empty() { "Server" } else { &server_name });
                profile_header(ui, &username, &sub, |ui| {
                    if ui.add(MaterialButton::text("Sign out").leading_icon("log-out")).clicked() {
                        app.sign_out(ui.ctx());
                    }
                });
                if app.account.default_password {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("You\u{2019}re still using the default password. Change it below so nobody else can sign in as you.")
                            .size(12.5)
                            .color(t::warning()),
                    );
                }
                ui.add_space(12.0);
                divider(ui);
                storage_row(app, ui);
            });
    });

    if admin {
        if app.server_settings.loaded {
            {
                let draft = &mut app.server_settings.draft;
                group(
                    ui,
                    "Library-only mode",
                    "Turn off external downloads from YouTube and SoundCloud. Only files already in the library play.",
                    |ui| {
                        toggle_field(ui, draft, "library_only", "Library-only mode", "Only files already in the library play. New downloads are turned off.");
                    },
                );
            }
            if app.server_settings.draft != app.server_settings.data {
                server_save_bar(app, ui);
            }
        } else if app.server_settings.loading {
            ui.label(RichText::new("Loading server settings…").size(13.0).color(t::muted()));
            ui.add_space(12.0);
        }
    }

    group(ui, "Appearance", "Only this computer. These apply at once and are saved to the app.", |ui| {
        stacked_row(ui, "Theme", "Dark, grey, light, or follow the system.", |ui| {
            if let Some(mode) = segmented_icon_row(
                ui,
                app.store.settings.theme,
                &[
                    (ThemeMode::Dark, "Dark", "moon"),
                    (ThemeMode::Grey, "Grey", "contrast"),
                    (ThemeMode::Light, "Light", "sun"),
                    (ThemeMode::System, "System", "monitor"),
                ],
            ) {
                app.store.settings.theme = mode;
                if matches!(mode, ThemeMode::Dark | ThemeMode::Grey) {
                    app.last_dark_theme = mode;
                }
                app.applied_theme = None;
                app.save();
            }
        });
        stacked_row(
            ui,
            "Accent color",
            "Pick a color for buttons, highlights and the app icon. Custom opens a color picker.",
            |ui| accent_picker(app, ui),
        );
        let mut amoled = app.store.settings.amoled;
        let mut changed = false;
        setting_row(ui, "Pure black (OLED)", "Use true black backgrounds in dark mode.", |ui| {
            if web_switch(ui, &mut amoled) {
                changed = true;
            }
        });
        if changed {
            app.store.settings.amoled = amoled;
            app.applied_theme = None;
            app.save();
        }
        stacked_row(ui, "Font", "Choose the font for the whole app.", |ui| {
            if let Some(font) = segmented_row(
                ui,
                app.store.settings.font,
                &[
                    (AppFont::GoogleSansFlex, "Google Sans Flex"),
                    (AppFont::Downtify, "Downtify classic"),
                    (AppFont::System, "System"),
                ],
            ) {
                app.store.settings.font = font;
                app.applied_theme = None;
                app.save();
            }
        });
    });

    group(ui, "Keyboard", "Control playback and move around without the mouse.", |ui| {
        setting_row(ui, "Keyboard shortcuts", "Control playback and move around without the mouse.", |ui| {
            if ui.add(MaterialButton::text("Show shortcuts").leading_icon("keyboard")).clicked() {
                app.shortcuts_dialog = true;
            }
        });
    });

    group(ui, "Player & library", "These apply on this computer at once and are saved to your account when the server allows it.", |ui| {
        pref_toggle(app, ui, "Show lyrics", "Show the lyrics tab in Now Playing.", Pref::ShowLyrics);
        pref_toggle(app, ui, "Albums in search", "Also search the server for albums.", Pref::SearchAlbums);
    });

    if !admin {
        ui.label(
            RichText::new("Server settings (downloads, sources, Navidrome) are for the server admin.")
                .size(12.0)
                .color(t::faint()),
        );
    }
}

#[derive(Clone, Copy)]
enum Pref {
    ShowLyrics,
    SearchAlbums,
}

fn pref_toggle(app: &mut App, ui: &mut Ui, label: &str, desc: &str, which: Pref) {
    let mut on = match which {
        Pref::ShowLyrics => app.store.settings.show_lyrics,
        Pref::SearchAlbums => app.store.settings.search_albums,
    };
    let mut changed = false;
    setting_row(ui, label, desc, |ui| {
        if web_switch(ui, &mut on) {
            changed = true;
        }
    });
    if changed {
        match which {
            Pref::ShowLyrics => app.store.settings.show_lyrics = on,
            Pref::SearchAlbums => app.store.settings.search_albums = on,
        }
        app.save();
        let prefs = prefs_json(app);
        app.account_save_preferences(ui.ctx(), prefs);
    }
}

fn storage_row(app: &mut App, ui: &mut Ui) {
    egui::Frame::new()
        .inner_margin(Margin::symmetric(20, 13))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if app.account.storage_loading && app.account.storage.is_none() {
                ui.label(RichText::new("Checking storage…").size(13.0).color(t::muted()));
            } else if let Some(st) = app.account.storage.clone() {
                let used = st.get("used").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let unlimited = st.get("unlimited").and_then(|v| v.as_bool()).unwrap_or(false);
                let limit = st.get("limit").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let exceeded = st.get("exceeded").and_then(|v| v.as_bool()).unwrap_or(false);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Storage").font(crate::theme::semibold(14.0)).color(t::text()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let text = if unlimited {
                            format!("{} used · No limit", format_bytes(used))
                        } else {
                            format!("{} used of {}", format_bytes(used), format_bytes(limit))
                        };
                        ui.label(RichText::new(text).size(13.0).color(t::muted()));
                    });
                });
                if !unlimited && limit > 0.0 {
                    let frac = (used / limit).clamp(0.0, 1.0) as f32;
                    let w = ui.available_width();
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 6.0), Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(3), t::raised());
                    let fill = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * frac, 6.0));
                    ui.painter().rect_filled(fill, CornerRadius::same(3), if exceeded { t::danger() } else { t::accent() });
                }
                if exceeded {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Your storage quota is full. Downloads stop until space is free.").size(12.5).color(t::danger()));
                }
            }
        });
}

// ---------- Desktop (client-only settings) ----------

fn desktop(app: &mut App, ui: &mut Ui) {
    group(ui, "Playback", "Streaming and background preload on this computer.", |ui| {
        let wifi = StreamQuality::decode(&app.store.settings.wifi_quality).unwrap_or(StreamQuality::ORIGINAL);
        stacked_row(ui, "Stream quality (Wi-Fi / unmetered)", "The server falls back to the original file when it cannot transcode.", |ui| {
            if let Some(format) = segmented_row(
                ui,
                wifi.format,
                &[
                    (StreamFormat::Original, "Original"),
                    (StreamFormat::Opus, "Opus"),
                    (StreamFormat::Aac, "AAC"),
                    (StreamFormat::Mp3, "MP3"),
                ],
            ) {
                let next = if format == StreamFormat::Original {
                    StreamQuality::ORIGINAL
                } else {
                    StreamQuality { format, bitrate: if wifi.bitrate > 0 { wifi.bitrate } else { 160 } }
                };
                app.store.settings.wifi_quality = next.encode();
                app.save();
            }
            if !wifi.is_original() {
                ui.add_space(6.0);
                if let Some(b) = segmented_row(
                    ui,
                    wifi.bitrate,
                    &[(96, "96"), (128, "128"), (160, "160"), (192, "192"), (256, "256"), (320, "320")],
                ) {
                    app.store.settings.wifi_quality = format!("{}/{}", wifi.format.wire_name(), b);
                    app.save();
                }
            }
        });
        stacked_row(ui, "Songs to preload", "Upcoming songs are fetched in the background so they start quickly, including YouTube streams.", |ui| {
            if let Some(n) = segmented_row(
                ui,
                app.store.settings.preload_songs,
                &[(0u32, "Off"), (1, "1"), (2, "2"), (3, "3"), (5, "5"), (10, "10")],
            ) {
                app.store.settings.preload_songs = n.clamp(0, 20);
                app.save();
            }
        });
        let mut auto_fill = app.store.settings.auto_fill_queue;
        setting_row(ui, "Auto-fill queue", "Add suggested songs to the end of the queue automatically when you play a playlist or the queue runs low.", |ui| {
            if web_switch(ui, &mut auto_fill) {
                app.store.settings.auto_fill_queue = auto_fill;
                app.save();
                if !auto_fill {
                    app.stop_auto_queue_fill();
                }
            }
        });
        let mut up_next_float = app.store.settings.show_up_next_float;
        setting_row(ui, "Up next pill", "Show the small Up next song pill above the player on every page.", |ui| {
            if web_switch(ui, &mut up_next_float) {
                app.store.settings.show_up_next_float = up_next_float;
                app.save();
            }
        });
    });

    group(ui, "Library", "Sort order and sync on this computer.", |ui| {
        stacked_row(ui, "Default sort", "How songs, albums and artists are listed.", |ui| {
            if let Some(sort) = segmented_row(
                ui,
                app.store.settings.library_sort,
                &[
                    (LibrarySort::RecentlyAdded, "Recently added"),
                    (LibrarySort::Alphabetical, "Alphabetical"),
                    (LibrarySort::Artist, "Artist"),
                    (LibrarySort::LocalOnly, "Local only"),
                ],
            ) {
                app.store.settings.library_sort = sort;
                app.store.settings.library_sort_descending = sort.descending_by_default();
                app.save();
            }
        });
        setting_row(ui, "Last sync", "When the library last came from the server.", |ui| {
            let text = match app.last_synced_at {
                Some(tm) => format!("{} s ago", tm.elapsed().as_secs()),
                None => "Not this session".to_string(),
            };
            ui.label(RichText::new(text).size(12.5).color(t::muted()));
        });
        let mut auto_sync = app.store.settings.auto_sync;
        setting_row(ui, "Auto sync", "Sync the library, playlists and likes every 5 minutes. When the server is offline, retry every 30 seconds until it answers again.", |ui| {
            if web_switch(ui, &mut auto_sync) {
                app.store.settings.auto_sync = auto_sync;
                app.save();
                if auto_sync {
                    app.start_sync(ui.ctx(), false);
                }
            }
        });
        let mut show_album_column = app.store.settings.show_album_column;
        setting_row(ui, "Show album column", "Show the album column in song tables.", |ui| {
            if web_switch(ui, &mut show_album_column) {
                app.store.settings.show_album_column = show_album_column;
                app.save();
            }
        });
        let mut show_format_column = app.store.settings.show_format_column;
        setting_row(ui, "Show format column", "Show the audio format column in song tables.", |ui| {
            if web_switch(ui, &mut show_format_column) {
                app.store.settings.show_format_column = show_format_column;
                app.save();
            }
        });
        let mut auto_fetch_artist_profile = app.store.settings.auto_fetch_artist_profile;
        setting_row(ui, "Auto-fetch artist info", "Fetch a bio, photo and banner when an artist page opens. You can still edit them by hand.", |ui| {
            if web_switch(ui, &mut auto_fetch_artist_profile) {
                app.store.settings.auto_fetch_artist_profile = auto_fetch_artist_profile;
                app.save();
            }
        });
    });

    // Local music folder: downloaded files and local-only songs.
    if app.cache_stats.is_none() && !app.cache_busy {
        app.refresh_cache_stats(ui.ctx());
    }
    let current_folder = app.store.settings.local_music_folder.clone();
    let detected = crate::local::default_music_folder();
    let mut folder_text = mem_string(ui, "settings-local-folder", || current_folder.clone());
    let folder_before = folder_text.clone();
    let mut apply_folder = false;
    let mut use_default = false;
    let mut clear_folder = false;
    let mut rescan = false;
    let mut organize = false;
    let matched = app.local_tracks.iter().filter(|l| !l.matched_id.is_empty()).count();
    let local_only = app.local_tracks.iter().filter(|l| l.matched_id.is_empty()).count();
    let folder_desc = if current_folder.is_empty() {
        match &detected {
            Some(p) => format!("Not set. Default folder found: {}", p.display()),
            None => "Not set. No default Music folder was found. Set one by hand.".to_string(),
        }
    } else {
        format!("Using: {current_folder}")
    };
    group(
        ui,
        "Local music folder",
        "Songs downloaded locally and local-only songs. If the folder is empty or missing, local downloads stay off.",
        |ui| {
            stacked_row(
                ui,
                "Folder",
                &folder_desc,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.spacing_mut().item_spacing.y = 6.0;
                        text_input(ui, &mut folder_text, "Music folder path", false, 235.0);
                        if ui
                            .add_enabled(folder_text.trim() != current_folder.trim() && !folder_text.trim().is_empty(), MaterialButton::filled("Set folder"))
                            .clicked()
                        {
                            apply_folder = true;
                        }
                        if detected.is_some()
                            && ui.add(MaterialButton::outlined("Use default")).clicked()
                        {
                            use_default = true;
                        }
                        if !current_folder.is_empty() && ui.add(MaterialButton::text("Clear")).clicked() {
                            clear_folder = true;
                        }
                    });
                },
            );
            stacked_row(ui, "Local files", "Matched songs play from disk instead of streaming. Unmatched files show as Local only.", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.spacing_mut().item_spacing.y = 6.0;
                    if app.local_scanning {
                        ui.label(RichText::new("Scanning folder…").size(12.5).color(t::muted()));
                    } else {
                        ui.label(
                            RichText::new(format!(
                                "{} local · {} matched · {} local only",
                                app.local_tracks.len(),
                                matched,
                                local_only
                            ))
                            .size(12.5)
                            .color(t::muted()),
                        );
                    }
                    if !current_folder.is_empty()
                        && ui.add_enabled(!app.local_scanning, MaterialButton::text("Rescan")).clicked()
                    {
                        rescan = true;
                    }
                });
            });
            setting_row(
                ui,
                "Organize music folder",
                "Read the song tags in the local music folder. Move every song into Artist/Album folders, update playlist files, and remove empty folders.",
                |ui| {
                    if app.local_organizing {
                        ui.label(RichText::new("Organizing…").size(12.5).color(t::muted()));
                    } else if !current_folder.is_empty()
                        && ui
                            .add_enabled(
                                !app.local_scanning,
                                MaterialButton::outlined("Organize music").leading_icon("folder_open"),
                            )
                            .clicked()
                    {
                        organize = true;
                    }
                },
            );
            if let Some((msg, ok)) = app.local_organize_message.clone() {
                egui::Frame::new().inner_margin(Margin::symmetric(20, 13)).show(ui, |ui| {
                    ui.label(RichText::new(msg).size(12.5).color(if ok { t::muted() } else { t::danger() }));
                });
            }
            if let Some(err) = app.local_scan_error.clone() {
                egui::Frame::new().inner_margin(Margin::symmetric(20, 13)).show(ui, |ui| {
                    ui.label(RichText::new(err).size(12.5).color(t::danger()));
                });
            }
        },
    );
    if folder_text != folder_before {
        set_mem_string(ui, "settings-local-folder", &folder_text);
    }
    if apply_folder {
        app.set_local_folder(ui.ctx(), folder_text.trim().to_string());
    } else if use_default {
        app.use_default_local_folder(ui.ctx());
    } else if clear_folder {
        set_mem_string(ui, "settings-local-folder", "");
        app.set_local_folder(ui.ctx(), String::new());
    } else if rescan {
        app.scan_local(ui.ctx());
    } else if organize {
        app.organize_local_folder(ui.ctx());
    }

    let mut limit = app.store.settings.cache_limit_mb;
    let mut limit_changed = false;
    let mut stream_songs = app.store.settings.stream_cache_songs;
    let mut stream_songs_changed = false;
    group(
        ui,
        "Local cache",
        "Cover art and on-demand stream audio use the cache folder. Song details, library lists, playlists and liked songs are saved in the config file and are not removed by cache cleanup.",
        |ui| {
            setting_row(ui, "Cache limit", "Old covers and stream files are removed after this limit. The library list always stays.", |ui| {
                let mut v = limit as i64;
                if number_input(ui, &mut v, 64, 65536, "MB", 120.0) {
                    limit = v as u32;
                    limit_changed = true;
                }
            });
            setting_row(ui, "Streamed songs in cache", "How many streamed YouTube songs and their details stay cached. The oldest songs are removed after this number.", |ui| {
                let mut v = stream_songs as i64;
                if number_input(ui, &mut v, 1, 2000, "songs", 120.0) {
                    stream_songs = v as u32;
                    stream_songs_changed = true;
                }
            });
            setting_row(ui, "Cache use", "Counts cover art and stream audio only.", |ui| {
                if app.cache_busy {
                    ui.label(RichText::new("Checking cache…").size(12.5).color(t::muted()));
                } else if let Some(st) = app.cache_stats.clone() {
                    ui.label(
                        RichText::new(format!(
                            "{} (covers {} · stream {} · {} songs)",
                            format_bytes(st.total_bytes() as f64),
                            format_bytes(st.covers_bytes as f64),
                            format_bytes(st.stream_bytes as f64),
                            st.stream_files,
                        ))
                        .size(12.5)
                        .color(t::muted()),
                    );
                } else {
                    ui.label(RichText::new("Not checked yet.").size(12.5).color(t::muted()));
                }
            });
            egui::Frame::new().inner_margin(Margin::symmetric(20, 12)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if ui.add_enabled(!app.cache_busy, MaterialButton::outlined("Clear cover cache")).clicked() {
                        app.clear_cache(ui.ctx(), true, false);
                    }
                    if ui.add_enabled(!app.cache_busy, MaterialButton::outlined("Clear stream cache")).clicked() {
                        app.clear_cache(ui.ctx(), false, true);
                    }
                    if ui.add_enabled(!app.cache_busy, MaterialButton::text("Clear all cache")).clicked() {
                        app.clear_cache(ui.ctx(), true, true);
                    }
                    if ui.add(MaterialButton::text("Refresh")).clicked() {
                        app.refresh_cache_stats(ui.ctx());
                    }
                });
                if let Some(msg) = app.cache_message.clone() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(msg).size(12.5).color(t::muted()));
                }
            });
        },
    );
    if limit_changed {
        app.set_cache_limit(ui.ctx(), limit);
    }
    if stream_songs_changed {
        app.set_stream_cache_songs(ui.ctx(), stream_songs);
    }

    // Local MCP server: lets an assistant inspect and control this app.
    let mut mcp_enabled = app.store.settings.mcp_server_enabled;
    let mut mcp_changed = false;
    let mut mcp_port = app.store.settings.mcp_server_port;
    let mut mcp_port_changed = false;
    let (mcp_running, mcp_error) = crate::app_mcp::server_status();
    group(
        ui,
        "MCP server",
        "Let an AI assistant control this app on this computer: read the page, list and click elements, open pages and take screenshots. It listens only on 127.0.0.1.",
        |ui| {
            setting_row(ui, "Enable app MCP server", "Starts a local MCP endpoint for this app.", |ui| {
                if web_switch(ui, &mut mcp_enabled) {
                    mcp_changed = true;
                }
            });
            if mcp_enabled {
                setting_row(ui, "Port", "Local port for the endpoint.", |ui| {
                    let mut v = mcp_port as i64;
                    if number_input(ui, &mut v, 1024, 65535, "", 100.0) {
                        mcp_port = v as u16;
                        mcp_port_changed = true;
                    }
                });
                setting_row(ui, "Endpoint", "Add this Streamable HTTP address to your MCP client.", |ui| {
                    ui.label(
                        RichText::new(format!("http://127.0.0.1:{mcp_port}/mcp"))
                            .size(12.5)
                            .color(t::text2()),
                    );
                });
                setting_row(ui, "Status", "Whether the local endpoint is accepting connections.", |ui| {
                    if mcp_running {
                        ui.label(
                            RichText::new(format!("Running on 127.0.0.1:{mcp_port}"))
                                .size(12.5)
                                .color(t::accent()),
                        );
                    } else if let Some(err) = mcp_error.clone() {
                        ui.label(RichText::new(err).size(12.5).color(t::danger()));
                    } else {
                        ui.label(RichText::new("Stopped").size(12.5).color(t::muted()));
                    }
                });
            }
        },
    );
    if mcp_changed {
        app.store.settings.mcp_server_enabled = mcp_enabled;
        app.save();
    }
    if mcp_port_changed {
        app.store.settings.mcp_server_port = mcp_port;
        app.save();
    }
}

// ---------- Developer (client test switches) ----------

fn developer(app: &mut App, ui: &mut Ui) {
    ui.label(RichText::new("Developer").font(crate::theme::display_semibold(16.0)).color(t::text()));
    ui.label(
        RichText::new("Test switches for the desktop client. These are saved on this computer.")
            .size(13.0)
            .color(t::muted()),
    );
    ui.add_space(8.0);
    let simulated = app.store.settings.simulate_server_down;
    if simulated {
        notice(ui, "Server down mode is on. Sync and server cover requests are blocked until you turn this off.", false);
        ui.add_space(8.0);
    }
    group(ui, "", "", |ui| {
        egui::Frame::new()
            .inner_margin(Margin::symmetric(20, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let total = ui.available_width();
                    let left_w = (total - 70.0).max(120.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_w, 44.0),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.set_width(left_w);
                            ui.label(
                                RichText::new("Simulate server down")
                                    .font(crate::theme::semibold(14.0))
                                    .color(t::text()),
                            );
                            ui.add_space(1.0);
                            ui.label(
                                RichText::new("Block sync and server requests, and show saved data in local-only mode. Offline YouTube playback still works.")
                                    .size(13.0)
                                    .color(t::muted()),
                            );
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut simulate = app.store.settings.simulate_server_down;
                        if web_switch(ui, &mut simulate) {
                            app.store.settings.simulate_server_down = simulate;
                            if simulate {
                                app.server_offline = true;
                                app.syncing = false;
                                app.handle_server_offline(ui.ctx());
                            } else {
                                app.server_offline = false;
                                app.account.loaded = false;
                                app.account.error = None;
                                app.start_sync(ui.ctx(), false);
                            }
                            app.save();
                        }
                    });
                });
            });
    });
}

// ---------- Account (normal user endpoints) ----------

fn account(app: &mut App, ui: &mut Ui) {
    if let Some((msg, ok)) = app.account.message.clone() {
        notice(ui, &msg, ok);
    }
    if let Some(err) = app.account.error.clone() {
        notice(ui, &err, false);
    }
    web_login_box(app, ui);

    let session = app.session.clone();
    let username = session.as_ref().map(|s| s.username.clone()).unwrap_or_default();
    let server = session.as_ref().map(|s| s.server_name.clone()).unwrap_or_default();
    let address = session.as_ref().map(|s| s.base_url.clone()).unwrap_or_default();
    let role = if app.account.role.is_empty() {
        session.as_ref().map(|s| s.role.clone()).unwrap_or_default()
    } else {
        app.account.role.clone()
    };

    group(ui, "Profile", "Your account on the paired server.", |ui| {
        egui::Frame::new()
            .inner_margin(Margin::symmetric(20, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let sub = format!("{} · {}", role_label(&role), if server.is_empty() { "Server" } else { &server });
                profile_header(ui, &username, &sub, |ui| {
                    if ui.add(MaterialButton::outlined("Sync now")).clicked() {
                        app.start_sync(ui.ctx(), true);
                    }
                    if ui.add(MaterialButton::filled("Sign out")).clicked() {
                        app.sign_out(ui.ctx());
                    }
                });
            });
        setting_row(ui, "Server", "The paired Downtify server.", |ui| {
            ui.label(RichText::new(if server.is_empty() { "-" } else { &server }).size(12.5).color(t::text2()));
        });
        setting_row(ui, "Address", "Base URL of the server.", |ui| {
            ui.label(RichText::new(address).size(12.0).color(t::muted()));
        });
        setting_row(ui, "User", "Your account name.", |ui| {
            ui.label(RichText::new(if username.is_empty() { "Paired device" } else { &username }).size(12.5).color(t::text2()));
        });
        if let Some(info) = app.server_info.clone() {
            setting_row(ui, "Server version", &info.product, |ui| {
                ui.label(RichText::new(&info.version).size(12.5).color(t::text2()));
            });
        }
        divider(ui);
        storage_row(app, ui);
    });

    // Username
    let mut name = mem_string(ui, "settings-username", || username.clone());
    let before = name.clone();
    let mut save_name = false;
    stacked_row(ui, "Username", "3 to 32 letters, digits, dots, dashes or underscores.", |ui| {
        let total = ui.available_width();
        let save_w = 64.0;
        let gap = 8.0;
        let input_w = (total - save_w - gap).max(140.0);
        ui.allocate_ui_with_layout(egui::vec2(total, 0.0), Layout::left_to_right(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            labeled_text_input(ui, "Username", &mut name, "", false, input_w);
            crate::app_mcp::set_row_label(ui, "Username");
            ui.allocate_ui_with_layout(egui::vec2(save_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                ui.set_width(save_w);
                ui.add_space(31.0);
                if ui.add_enabled(!app.account.busy && !name.trim().is_empty() && name.trim() != username, MaterialButton::filled("Save")).clicked() {
                    save_name = true;
                }
            });
        });
    });
    if name != before {
        set_mem_string(ui, "settings-username", &name);
    }
    if save_name {
        app.account_update_username(ui.ctx(), name.trim().to_string());
    }

    // Password
    let mut current = mem_string(ui, "settings-password-current", String::new);
    let mut new_pw = mem_string(ui, "settings-password-new", String::new);
    let mut confirm = mem_string(ui, "settings-password-confirm", String::new);
    let (cur_before, new_before, conf_before) = (current.clone(), new_pw.clone(), confirm.clone());
    let mut save_pw = false;
    let min_len = app.account.min_password_length.max(8);
    stacked_row(ui, "Password", &format!("At least {} characters.", min_len), |ui| {
        let total = ui.available_width();
        let save_w = 64.0;
        let gap = 8.0;
        let input_w = ((total - save_w - gap * 3.0) / 3.0 - 2.0).max(100.0);
        ui.allocate_ui_with_layout(egui::vec2(total, 0.0), Layout::left_to_right(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            labeled_text_input(ui, "Current password", &mut current, "", true, input_w);
            labeled_text_input(ui, "New password", &mut new_pw, "", true, input_w);
            labeled_text_input(ui, "Repeat the new password", &mut confirm, "", true, input_w);
            crate::app_mcp::set_row_label(ui, "Password");
            ui.allocate_ui_with_layout(egui::vec2(save_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                ui.set_width(save_w);
                ui.add_space(31.0);
                if ui.add_enabled(!app.account.busy && !current.is_empty() && !new_pw.is_empty() && !confirm.is_empty(), MaterialButton::filled("Save")).clicked() {
                    save_pw = true;
                }
            });
        });
    });
    if current != cur_before {
        set_mem_string(ui, "settings-password-current", &current);
    }
    if new_pw != new_before {
        set_mem_string(ui, "settings-password-new", &new_pw);
    }
    if confirm != conf_before {
        set_mem_string(ui, "settings-password-confirm", &confirm);
    }
    if save_pw {
        if new_pw != confirm {
            app.account.message = Some(("The new passwords do not match".into(), false));
        } else if new_pw.chars().count() < min_len {
            app.account.message = Some((format!("Use at least {min_len} characters for the new password"), false));
        } else {
            app.account_change_password(ui.ctx(), current.clone(), new_pw.clone());
        }
    }

}

// ---------- Server (admin settings endpoints) ----------

fn jbool(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

fn jnum(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}

fn jstr(v: &Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn set_key(draft: &mut Value, key: &str, value: Value) {
    if let Some(obj) = draft.as_object_mut() {
        obj.insert(key.to_string(), value);
    }
}

fn toggle_field(ui: &mut Ui, draft: &mut Value, key: &str, label: &str, desc: &str) {
    let mut val = jbool(draft, key);
    let mut changed = false;
    setting_row(ui, label, desc, |ui| {
        if web_switch(ui, &mut val) {
            changed = true;
        }
    });
    if changed {
        set_key(draft, key, json!(val));
    }
}

fn number_field(ui: &mut Ui, draft: &mut Value, key: &str, label: &str, desc: &str, min: i64, max: i64) {
    let mut val = jnum(draft, key);
    let mut changed = false;
    setting_row(ui, label, desc, |ui| {
        if number_input(ui, &mut val, min, max, "", 88.0) {
            changed = true;
        }
    });
    if changed {
        set_key(draft, key, json!(val));
    }
}

fn text_field(ui: &mut Ui, draft: &mut Value, key: &str, label: &str, desc: &str, width: f32) {
    let mut val = jstr(draft, key);
    let mut changed = false;
    setting_row(ui, label, desc, |ui| {
        if text_input(ui, &mut val, "", false, width) {
            changed = true;
        }
    });
    if changed {
        set_key(draft, key, json!(val));
    }
}

fn option_field(ui: &mut Ui, draft: &mut Value, key: &str, label: &str, desc: &str, options: &[&str]) {
    let current = jstr(draft, key);
    let current_idx = options.iter().position(|o| *o == current).unwrap_or(0);
    let opts: Vec<(usize, &str)> = options.iter().enumerate().map(|(i, o)| (i, *o)).collect();
    let mut picked: Option<String> = None;
    stacked_row(ui, label, desc, |ui| {
        if let Some(i) = segmented_row(ui, current_idx, &opts) {
            picked = Some(options[i].to_string());
        }
    });
    if let Some(p) = picked {
        set_key(draft, key, json!(p));
    }
}

fn multi_field(ui: &mut Ui, draft: &mut Value, key: &str, label: &str, desc: &str, options: &[&str]) {
    let current: Vec<String> = draft
        .get(key)
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let mut next = current.clone();
    stacked_row(ui, label, desc, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.spacing_mut().item_spacing.y = 6.0;
            for opt in options {
                let mut sel = next.iter().any(|x| x == opt);
                if web_toggle_chip(ui, opt, &mut sel) {
                    if let Some(pos) = next.iter().position(|x| x == opt) {
                        next.remove(pos);
                    } else {
                        next.push((*opt).to_string());
                    }
                }
            }
        });
    });
    if next != current {
        set_key(draft, key, json!(next));
    }
}

// ---------- nested server settings helpers ----------

fn path_value<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut cur = v;
    for key in path {
        cur = cur.get(*key)?;
    }
    Some(cur)
}

fn path_bool(v: &Value, path: &[&str], default: bool) -> bool {
    path_value(v, path).and_then(|x| x.as_bool()).unwrap_or(default)
}

fn path_num(v: &Value, path: &[&str], default: i64) -> i64 {
    path_value(v, path).and_then(|x| x.as_i64()).unwrap_or(default)
}

fn path_str(v: &Value, path: &[&str], default: &str) -> String {
    path_value(v, path)
        .and_then(|x| x.as_str())
        .map(String::from)
        .unwrap_or_else(|| default.to_string())
}

fn ensure_object(v: &mut Value) -> &mut serde_json::Map<String, Value> {
    if !v.is_object() {
        *v = json!({});
    }
    v.as_object_mut().unwrap()
}

fn set_path_value(v: &mut Value, path: &[&str], val: Value) {
    if let Some((first, rest)) = path.split_first() {
        let obj = ensure_object(v);
        if rest.is_empty() {
            obj.insert((*first).to_string(), val);
        } else {
            let child = obj.entry((*first).to_string()).or_insert_with(|| json!({}));
            set_path_value(child, rest, val);
        }
    }
}

// ---------- web two-column labeled input grids (admin settings) ----------

fn field_grid(ui: &mut Ui, add: impl FnOnce(&mut Ui, f32)) {
    if !at_group_top(ui) {
        divider(ui);
    }
    egui::Frame::new()
        .inner_margin(Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let total = ui.available_width();
            let col_w = ((total - 16.0) / 2.0).max(120.0);
            add(ui, col_w);
        });
}

fn grid_row(ui: &mut Ui, col_w: f32, add: impl FnOnce(&mut Ui, f32)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 0.0),
        Layout::left_to_right(Align::Min),
        |ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            add(ui, col_w);
        },
    );
}

fn grid_cell(ui: &mut Ui, width: f32, label: &str, hint: &str, add: impl FnOnce(&mut Ui, f32)) {
    crate::app_mcp::set_row_label(ui, label);
    let mark = crate::app_mcp::row_begin();
    let mut title_rect = None;
    let mut hint_rect = None;
    let resp = ui.allocate_ui_with_layout(
        egui::vec2(width, 0.0),
        Layout::top_down(Align::LEFT),
        |ui| {
            ui.set_width(width);
            let r = ui.label(
                RichText::new(label)
                    .font(crate::theme::semibold(13.0))
                    .color(t::text3()),
            );
            title_rect = Some(r.rect);
            crate::app_mcp::text(ui, "field_label", label, r.rect);
            ui.add_space(6.0);
            add(ui, width);
            if !hint.is_empty() {
                ui.add_space(5.0);
                let r = ui.add(egui::Label::new(RichText::new(hint).size(12.0).color(t::muted())).wrap());
                hint_rect = Some(r.rect);
                crate::app_mcp::text(ui, "text", hint, r.rect);
            }
        },
    );
    crate::app_mcp::register_row(ui, label, resp.response.rect, title_rect, hint_rect, mark, true);
}

fn grid_path_text(
    ui: &mut Ui,
    draft: &mut Value,
    path: &[&str],
    default: &str,
    label: &str,
    hint: &str,
    secret: bool,
    width: f32,
) {
    let mut val = path_str(draft, path, default);
    let mut changed = false;
    grid_cell(ui, width, label, hint, |ui, w| {
        changed = text_input(ui, &mut val, "", secret, w);
    });
    if changed {
        set_path_value(draft, path, json!(val));
    }
}

fn grid_path_number(
    ui: &mut Ui,
    draft: &mut Value,
    path: &[&str],
    default: i64,
    label: &str,
    hint: &str,
    min: i64,
    max: i64,
    width: f32,
) {
    let mut val = path_num(draft, path, default);
    let mut changed = false;
    grid_cell(ui, width, label, hint, |ui, w| {
        changed = number_input(ui, &mut val, min, max, "", w);
    });
    if changed {
        set_path_value(draft, path, json!(val));
    }
}

fn grid_number_field(
    ui: &mut Ui,
    draft: &mut Value,
    key: &str,
    label: &str,
    hint: &str,
    min: i64,
    max: i64,
    width: f32,
) {
    let mut val = jnum(draft, key);
    let mut changed = false;
    grid_cell(ui, width, label, hint, |ui, w| {
        changed = number_input(ui, &mut val, min, max, "", w);
    });
    if changed {
        set_key(draft, key, json!(val));
    }
}

fn path_toggle(ui: &mut Ui, draft: &mut Value, path: &[&str], default: bool, label: &str, desc: &str) {
    let mut val = path_bool(draft, path, default);
    let mut changed = false;
    setting_row(ui, label, desc, |ui| {
        if web_switch(ui, &mut val) {
            changed = true;
        }
    });
    if changed {
        set_path_value(draft, path, json!(val));
    }
}

fn path_number(ui: &mut Ui, draft: &mut Value, path: &[&str], default: i64, label: &str, desc: &str, min: i64, max: i64) {
    let mut val = path_num(draft, path, default);
    let mut changed = false;
    setting_row(ui, label, desc, |ui| {
        if number_input(ui, &mut val, min, max, "", 88.0) {
            changed = true;
        }
    });
    if changed {
        set_path_value(draft, path, json!(val));
    }
}

fn path_text(ui: &mut Ui, draft: &mut Value, path: &[&str], default: &str, label: &str, desc: &str, secret: bool, width: f32) {
    let mut val = path_str(draft, path, default);
    let mut changed = false;
    setting_row(ui, label, desc, |ui| {
        if text_input(ui, &mut val, "", secret, width) {
            changed = true;
        }
    });
    if changed {
        set_path_value(draft, path, json!(val));
    }
}

fn path_option(ui: &mut Ui, draft: &mut Value, path: &[&str], default: &str, label: &str, desc: &str, options: &[&str]) {
    let current = path_str(draft, path, default);
    let current_idx = options.iter().position(|o| *o == current).unwrap_or(0);
    let opts: Vec<(usize, &str)> = options.iter().enumerate().map(|(i, o)| (i, *o)).collect();
    let mut picked: Option<String> = None;
    stacked_row(ui, label, desc, |ui| {
        if let Some(i) = segmented_row(ui, current_idx, &opts) {
            picked = Some(options[i].to_string());
        }
    });
    if let Some(p) = picked {
        set_path_value(draft, path, json!(p));
    }
}

fn path_multi(ui: &mut Ui, draft: &mut Value, path: &[&str], label: &str, desc: &str, options: &[&str]) {
    let current: Vec<String> = path_value(draft, path)
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let mut next = current.clone();
    stacked_row(ui, label, desc, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.spacing_mut().item_spacing.y = 6.0;
            for opt in options {
                let mut sel = next.iter().any(|x| x == opt);
                if web_toggle_chip(ui, opt, &mut sel) {
                    if let Some(pos) = next.iter().position(|x| x == opt) {
                        next.remove(pos);
                    } else {
                        next.push((*opt).to_string());
                    }
                }
            }
        });
    });
    if next != current {
        set_path_value(draft, path, json!(next));
    }
}

/// Comma-separated list stored as an array of strings.
fn path_list(ui: &mut Ui, draft: &mut Value, path: &[&str], label: &str, desc: &str) {
    let current: Vec<String> = path_value(draft, path)
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let mut text = current.join(", ");
    let mut changed = false;
    setting_row(ui, label, desc, |ui| {
        if text_input(ui, &mut text, "Comma-separated", false, 200.0) {
            changed = true;
        }
    });
    if changed {
        let list: Vec<String> = text
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        set_path_value(draft, path, json!(list));
    }
}

fn web_login_box(app: &mut App, ui: &mut Ui) {
    let Some(session) = app.session.clone() else { return };
    if !session.web_cookie.trim().is_empty() {
        return;
    }
    let mut username = mem_string(ui, "settings-web-user", || session.username.clone());
    let mut password = mem_string(ui, "settings-web-pass", String::new);
    let (user_before, pass_before) = (username.clone(), password.clone());
    let mut submit = false;
    group(
        ui,
        "Server sign-in",
        "Some settings need a server sign-in. Use your server username and password. The session stays on this computer until you sign out.",
        |ui| {
            if let Some(err) = app.server_settings.login_error.clone() {
                egui::Frame::new().inner_margin(Margin::symmetric(20, 13)).show(ui, |ui| {
                    ui.label(RichText::new(err).size(13.0).color(t::danger()));
                });
            }
            stacked_row(ui, "Server account", "", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.spacing_mut().item_spacing.y = 6.0;
                    text_input(ui, &mut username, "Username", false, 190.0);
                    text_input(ui, &mut password, "Password", true, 190.0);
                    if ui
                        .add_enabled(
                            !app.server_settings.login_busy && !username.trim().is_empty() && !password.is_empty(),
                            MaterialButton::filled("Sign in"),
                        )
                        .clicked()
                    {
                        submit = true;
                    }
                });
            });
        },
    );
    if username != user_before {
        set_mem_string(ui, "settings-web-user", &username);
    }
    if password != pass_before {
        set_mem_string(ui, "settings-web-pass", &password);
    }
    if submit {
        set_mem_string(ui, "settings-web-pass", "");
        app.web_sign_in(ui.ctx(), username.trim().to_string(), password);
    }
}

fn server_save_bar(app: &mut App, ui: &mut Ui) {
    if !app.server_settings.loaded || !app.server_settings.draft.is_object() {
        return;
    }
    let dirty = app.server_settings.draft != app.server_settings.data;
    if !dirty {
        return;
    }
    let mut save = false;
    let mut discard = false;
    egui::Frame::new()
        .fill(t::surface2())
        .stroke(Stroke::new(1.0, t::line3()))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("You have unsaved server changes.")
                        .size(13.0)
                        .color(t::text2()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if ui
                        .add_enabled(
                            !app.server_settings.save_busy,
                            MaterialButton::filled("Save changes").leading_icon("check"),
                        )
                        .clicked()
                    {
                        save = true;
                    }
                    if ui
                        .add_enabled(
                            !app.server_settings.save_busy,
                            MaterialButton::text("Discard").text_color(t::muted()),
                        )
                        .clicked()
                    {
                        discard = true;
                    }
                });
            });
        });
    ui.add_space(14.0);
    if save {
        app.save_server_settings(ui.ctx());
    }
    if discard {
        app.server_settings.draft = app.server_settings.data.clone();
    }
}

fn admin_settings(app: &mut App, ui: &mut Ui) {
    if !app.queue_is_admin() {
        notice(
            ui,
            "Only a server admin can open these settings. Sign in with a server admin account to change them.",
            false,
        );
        return;
    }
    if let Some((msg, ok)) = app.server_settings.message.clone() {
        notice(ui, &msg, ok);
    }
    web_login_box(app, ui);

    if !app.server_settings.loaded && app.server_settings.loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new("Loading server settings…").size(13.0).color(t::muted()));
        });
        return;
    }
    if let Some(err) = app.server_settings.error.clone() {
        notice(ui, &err, false);
        ui.label(
            RichText::new(
                "The server refused this request. Sign in with your server account above.",
            )
            .size(13.0)
            .color(t::muted()),
        );
        ui.add_space(10.0);
        if ui.add(MaterialButton::outlined("Try again")).clicked() {
            app.server_settings.loaded = false;
            app.load_server_settings(ui.ctx());
        }
        return;
    }
    if !app.server_settings.loaded {
        return;
    }

    match app.settings_section {
        SettingsSection::Sources => admin_sources(app, ui),
        SettingsSection::Files => admin_files(app, ui),
        SettingsSection::Tags => admin_tags(app, ui),
        SettingsSection::Navidrome => admin_navidrome(app, ui),
        SettingsSection::Library => admin_library(app, ui),
        SettingsSection::Users => admin_users(app, ui),
        SettingsSection::Server => admin_server(app, ui),
        _ => {}
    }
    server_save_bar(app, ui);
}

fn admin_sources(app: &mut App, ui: &mut Ui) {
    let draft = &mut app.server_settings.draft;
    group(ui, "Audio sources", "Pick the sources downloads can come from.", |ui| {
        multi_field(
            ui,
            draft,
            "audio_providers",
            "Audio sources",
            "Checked sources are used for new downloads.",
            &["youtube", "youtube-music", "soundcloud", "slskd", "deemix"],
        );
        toggle_field(ui, draft, "subsonic_enabled", "Subsonic API", "Let Subsonic apps use this server.");
        toggle_field(ui, draft, "subsonic_online_search", "Subsonic online search", "Also list songs not downloaded yet.");
        toggle_field(ui, draft, "aurral_enabled", "Aurral", "Let Aurral use Downtify as a download source.");
    });
    group(ui, "slskd", "Soulseek through slskd. Leave it off to skip Soulseek.", |ui| {
        path_toggle(ui, draft, &["slskd", "enabled"], false, "Enable slskd", "Use slskd as an audio source.");
        field_grid(ui, |ui, col_w| {
            grid_row(ui, col_w, |ui, w| {
                grid_path_text(ui, draft, &["slskd", "base_url"], "", "slskd URL", "For example http://slskd:5030", false, w);
                grid_path_text(ui, draft, &["slskd", "api_key"], "", "slskd API key", "", true, w);
            });
            ui.add_space(16.0);
            grid_row(ui, col_w, |ui, w| {
                grid_path_text(ui, draft, &["slskd", "source_dir"], "/slskd", "slskd folder", "Folder shard by slskd, as the server sees it.", false, w);
                grid_path_text(ui, draft, &["slskd", "download_dir"], "/downloads", "slskd downloads folder", "Where slskd writes unfinished downloads.", false, w);
            });
        });
        field_grid(ui, |ui, col_w| {
            grid_row(ui, col_w, |ui, w| {
                grid_path_number(ui, draft, &["slskd", "outage_pause_after"], 25, "Outage pause", "Pause the queue after this many failed searches. 0 is never.", 0, 1000, w);
            });
        });
        path_toggle(ui, draft, &["slskd", "leave_in_place"], true, "Leave files in place", "Read files from slskd's folder without moving them.");
        path_toggle(ui, draft, &["slskd", "keep_file_cover"], false, "Keep the file's cover", "Keep the cover an slskd file came with when it is larger.");
    });
    group(ui, "Deemix", "Deezer downloads through Deemix.", |ui| {
        path_toggle(ui, draft, &["deemix", "enabled"], false, "Enable Deemix", "Use Deemix as an audio source.");
        field_grid(ui, |ui, col_w| {
            grid_row(ui, col_w, |ui, w| {
                grid_path_text(ui, draft, &["deemix", "base_url"], "", "Deemix URL", "For example http://deemix:6595", false, w);
                grid_path_text(ui, draft, &["deemix", "remote_dir"], "/downloads", "Deemix downloads folder", "", false, w);
            });
            ui.add_space(16.0);
            grid_row(ui, col_w, |ui, w| {
                grid_path_text(ui, draft, &["deemix", "source_dir"], "/deemix", "Deemix local folder", "", false, w);
            });
        });
        path_option(ui, draft, &["deemix", "bitrate"], "3", "Deemix quality", "", &["1", "3", "9"]);
        path_number(ui, draft, &["deemix", "download_timeout_seconds"], 600, "Deemix timeout", "Seconds to wait for one download.", 30, 3600);
    });
}

// ---------- slskd quality ladder (web SlskdQualityLadder.vue) ----------

const LADDER_BANDS: [&str; 7] = ["lossless", "high", "mid", "low", "poor", "trash", "unknown"];
const LADDER_FLOOR_BANDS: [&str; 5] = ["high", "mid", "low", "poor", "trash"];
const LADDER_EDITABLE_FLOORS: [&str; 4] = ["high", "mid", "low", "poor"];
const LADDER_FORMATS: [&str; 9] = ["mp3", "flac", "wav", "aiff", "ape", "wv", "m4a", "ogg", "opus"];
const LADDER_LOSSY_FORMATS: [&str; 4] = ["mp3", "m4a", "ogg", "opus"];
const LADDER_OWN_KEYS: [&str; 4] = ["prefer_bitrate", "search_harder", "harder_timeout_seconds", "backup_timeout_seconds"];

fn ladder_band_name(band: &str) -> &'static str {
    match band {
        "lossless" => "Lossless",
        "high" => "High",
        "mid" => "Mid",
        "low" => "Low",
        "poor" => "Poor",
        "trash" => "Trash",
        _ => "Unknown",
    }
}

fn ladder_step_name(step: &str) -> &'static str {
    match step {
        "normal" => "Normal search",
        "lastResort" => "Last resort",
        _ => "Backup",
    }
}

fn ladder_format_name(format: &str) -> String {
    match format {
        "mp3" => "MP3".to_string(),
        "m4a" => "M4A / AAC".to_string(),
        "ogg" => "OGG (Vorbis)".to_string(),
        "opus" => "Opus".to_string(),
        "flac" => "FLAC".to_string(),
        "wav" => "WAV".to_string(),
        "aiff" => "AIFF".to_string(),
        "ape" => "APE".to_string(),
        "wv" => "WavPack".to_string(),
        other => other.to_uppercase(),
    }
}

fn ladder_default() -> Value {
    json!({
        "bands": {"lossless": false, "high": true, "mid": true, "low": true, "poor": true, "trash": false, "unknown": false},
        "harder_after": "mid",
        "youtube_after": "low",
        "formats": ["mp3", "m4a", "ogg", "opus"],
        "band_floors": {"high": 300, "mid": 240, "low": 180, "poor": 96, "trash": 0},
        "format_overrides": {},
        "order": "quality",
        "prefer_bitrate": false,
        "search_harder": true,
        "harder_timeout_seconds": 300,
        "backup_timeout_seconds": 180
    })
}

fn ladder_merge(base: &mut Value, over: &Value) {
    if let (Some(b), Some(o)) = (base.as_object_mut(), over.as_object()) {
        for (k, v) in o {
            match b.get_mut(k) {
                Some(bv) if bv.is_object() && v.is_object() => ladder_merge(bv, v),
                _ => {
                    b.insert(k.clone(), v.clone());
                }
            }
        }
    }
}

fn ladder_load(draft: &Value) -> Value {
    let mut l = ladder_default();
    if let Some(over) = path_value(draft, &["slskd", "ladder"]) {
        if over.is_object() {
            ladder_merge(&mut l, over);
        }
    }
    l
}

fn ladder_band_on(l: &Value, band: &str) -> bool {
    l.pointer(&format!("/bands/{band}")).and_then(|v| v.as_bool()).unwrap_or(false)
}

fn ladder_set_band(l: &mut Value, band: &str, on: bool) {
    if let Some(bands) = l.get_mut("bands").and_then(|v| v.as_object_mut()) {
        bands.insert(band.to_string(), json!(on));
    }
}

fn ladder_floor(l: &Value, band: &str) -> i64 {
    l.pointer(&format!("/band_floors/{band}")).and_then(|v| v.as_i64()).unwrap_or(0)
}

fn ladder_set_floor(l: &mut Value, band: &str, value: i64) {
    let clamped = value.clamp(0, 10000);
    let mut floors: Vec<i64> = LADDER_FLOOR_BANDS.iter().map(|b| ladder_floor(l, b)).collect();
    if let Some(idx) = LADDER_FLOOR_BANDS.iter().position(|b| *b == band) {
        floors[idx] = clamped;
        for i in 1..LADDER_FLOOR_BANDS.len() {
            floors[i] = floors[i].min(floors[i - 1]);
        }
        if let Some(obj) = l.get_mut("band_floors").and_then(|v| v.as_object_mut()) {
            for (b, v) in LADDER_FLOOR_BANDS.iter().zip(floors.iter()) {
                obj.insert((*b).to_string(), json!(v));
            }
        }
    }
}

fn ladder_formats(l: &Value) -> Vec<String> {
    l.get("formats")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

fn ladder_str(l: &Value, key: &str, default: &str) -> String {
    l.get(key).and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| default.to_string())
}

fn ladder_step_of(l: &Value, band: &str) -> &'static str {
    let idx = LADDER_BANDS.iter().position(|b| *b == band).unwrap_or(0) as i64;
    let harder = LADDER_BANDS.iter().position(|b| *b == ladder_str(l, "harder_after", "mid")).unwrap_or(2) as i64;
    let youtube = LADDER_BANDS.iter().position(|b| *b == ladder_str(l, "youtube_after", "low")).unwrap_or(3) as i64;
    if idx <= harder {
        "normal"
    } else if idx <= youtube {
        "lastResort"
    } else {
        "backup"
    }
}

fn ladder_canonical(l: &Value) -> Value {
    let mut v = l.clone();
    if let Some(o) = v.as_object_mut() {
        for k in LADDER_OWN_KEYS {
            o.remove(k);
        }
    }
    v
}

fn ladder_preset_value(id: &str) -> Value {
    let mut v = ladder_default();
    if id == "lossless" {
        ladder_set_band(&mut v, "lossless", true);
        let mut formats = vec!["flac".to_string()];
        for f in ladder_formats(&v) {
            if f != "flac" {
                formats.push(f);
            }
        }
        if let Some(o) = v.as_object_mut() {
            o.insert("formats".to_string(), json!(formats));
        }
    }
    v
}

fn ladder_current_preset(l: &Value) -> &'static str {
    let mine = ladder_canonical(l);
    for id in ["lossy", "lossless"] {
        if ladder_canonical(&ladder_preset_value(id)) == mine {
            return id;
        }
    }
    "custom"
}

fn ladder_apply_preset(l: &mut Value, id: &str) {
    let own: Vec<(String, Value)> = LADDER_OWN_KEYS
        .iter()
        .filter_map(|k| l.get(*k).map(|v| ((*k).to_string(), v.clone())))
        .collect();
    let mut next = ladder_preset_value(id);
    if let Some(o) = next.as_object_mut() {
        for (k, v) in own {
            o.insert(k, v);
        }
    }
    *l = next;
}

fn ladder_move_line(l: &mut Value, line: &str, delta: i64) {
    let key = if line == "youtube" { "youtube_after" } else { "harder_after" };
    let cur = ladder_str(l, key, if line == "youtube" { "low" } else { "mid" });
    let at = LADDER_BANDS.iter().position(|b| *b == cur).unwrap_or(0) as i64;
    let to = (at + delta).clamp(0, (LADDER_BANDS.len() - 1) as i64) as usize;
    if let Some(o) = l.as_object_mut() {
        o.insert(key.to_string(), json!(LADDER_BANDS[to]));
    }
    let h = LADDER_BANDS.iter().position(|b| *b == ladder_str(l, "harder_after", "mid")).unwrap_or(2);
    let y = LADDER_BANDS.iter().position(|b| *b == ladder_str(l, "youtube_after", "low")).unwrap_or(3);
    if y < h {
        let o = l.as_object_mut().unwrap();
        if line == "youtube" {
            o.insert("harder_after".to_string(), json!(LADDER_BANDS[y]));
        } else {
            o.insert("youtube_after".to_string(), json!(LADDER_BANDS[h]));
        }
    }
}

fn ladder_toggle_format(l: &mut Value, format: &str, on: bool) {
    let mut formats = ladder_formats(l);
    if on {
        if !formats.iter().any(|f| f == format) {
            formats.push(format.to_string());
        }
    } else {
        formats.retain(|f| f != format);
    }
    if formats.is_empty() {
        return;
    }
    if let Some(o) = l.as_object_mut() {
        o.insert("formats".to_string(), json!(formats));
    }
}

fn ladder_move_format(l: &mut Value, format: &str, delta: i64) {
    let mut formats = ladder_formats(l);
    let Some(at) = formats.iter().position(|f| f == format) else { return };
    let to = at as i64 + delta;
    if to < 0 || to >= formats.len() as i64 {
        return;
    }
    let item = formats.remove(at);
    formats.insert(to as usize, item);
    if let Some(o) = l.as_object_mut() {
        o.insert("formats".to_string(), json!(formats));
    }
}

fn ladder_override(l: &Value, format: &str, band: &str) -> Option<i64> {
    l.pointer(&format!("/format_overrides/{format}/{band}")).and_then(|v| v.as_i64())
}

fn ladder_set_override(l: &mut Value, format: &str, band: &str, value: Option<i64>) {
    if !l.get("format_overrides").map(|v| v.is_object()).unwrap_or(false) {
        if let Some(o) = l.as_object_mut() {
            o.insert("format_overrides".to_string(), json!({}));
        }
    }
    let overrides = l.get_mut("format_overrides").and_then(|v| v.as_object_mut()).unwrap();
    if let Some(v) = value {
        let entry = overrides.entry(format.to_string()).or_insert_with(|| json!({}));
        if let Some(cells) = entry.as_object_mut() {
            cells.insert(band.to_string(), json!(v.clamp(0, 10000)));
        }
    } else if let Some(cells) = overrides.get_mut(format).and_then(|v| v.as_object_mut()) {
        cells.remove(band);
        if cells.is_empty() {
            overrides.remove(format);
        }
    }
}

fn ladder_natural_floor(l: &Value, format: &str, band: &str) -> i64 {
    let factor = if format == "opus" { 1.6 } else { 1.0 };
    (ladder_floor(l, band) as f64 / factor).round() as i64
}

fn ladder_avoid(draft: &Value) -> Vec<String> {
    path_value(draft, &["avoid_formats"])
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

fn ladder_flat_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 0.0),
        Layout::left_to_right(Align::Center),
        add,
    )
    .inner
}

fn ladder_checkbox(ui: &mut Ui, label: &str, on: &mut bool, enabled: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), sense);
    crate::app_mcp::element(ui, "checkbox", label, rect, enabled, *on);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let accent = t::accent();
    let fill = if *on {
        if enabled { accent } else { accent.gamma_multiply(0.45) }
    } else if hovered {
        t::raised()
    } else {
        t::surface2()
    };
    ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, if *on { accent } else { t::line3() }),
        egui::StrokeKind::Inside,
    );
    if *on {
        let check_color = if enabled { t::on_accent() } else { t::alpha(t::on_accent(), 150) };
        paint_icon(ui, rect.shrink(2.5), "check", check_color);
    }
    if hovered && resp.clicked() {
        *on = !*on;
        true
    } else {
        false
    }
}

fn ladder_arrow(ui: &mut Ui, icon_name: &str, label: &str, enabled: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), sense);
    crate::app_mcp::element(ui, "icon_button", label, rect, enabled, false);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.painter().rect_filled(rect, CornerRadius::same(8), t::surface2());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let color = if enabled {
        if hovered { t::text() } else { t::muted() }
    } else {
        t::faint().gamma_multiply(0.4)
    };
    let ir = egui::Rect::from_center_size(rect.center(), egui::vec2(16.0, 16.0));
    paint_icon(ui, ir, icon_name, color);
    hovered && resp.clicked()
}

fn ladder_preset_button(ui: &mut Ui, label: &str, selected: bool, enabled: bool) -> bool {
    let font = crate::theme::semibold(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let w = galley.size().x + 24.0;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 36.0), sense);
    crate::app_mcp::element(ui, "button", label, rect, enabled, selected);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if selected {
        ui.painter().rect_filled(rect, CornerRadius::same(10), t::alpha(t::accent(), 30));
        ui.painter().rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, t::alpha(t::accent(), 140)), egui::StrokeKind::Inside);
    } else {
        if hovered {
            ui.painter().rect_filled(rect, CornerRadius::same(10), t::surface2());
        }
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0, if hovered { t::line3() } else { t::line2() }),
            egui::StrokeKind::Inside,
        );
    }
    let color = if selected {
        t::accent()
    } else if !enabled {
        t::faint()
    } else if hovered {
        t::text()
    } else {
        t::text2()
    };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, font, color);
    enabled && !selected && resp.clicked()
}

fn ladder_badge(ui: &mut Ui, text: &str) {
    let font = crate::theme::medium(11.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(galley.size().x + 16.0, 18.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(9), t::surface2());
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, font, t::muted());
}

fn ladder_floor_input(ui: &mut Ui, value: &mut i64, label: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(64.0, 30.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    ui.painter().rect_filled(rect, CornerRadius::same(8), t::bg());
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, t::line3()),
        egui::StrokeKind::Inside,
    );
    let inner = egui::Rect::from_min_size(
        rect.min + egui::vec2(8.0, 4.0),
        egui::vec2(rect.width() - 16.0, rect.height() - 8.0),
    );
    let resp = ui
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().interact_size.y = inner.height();
                ui.add(
                    egui::DragValue::new(value)
                        .range(0..=10000)
                        .speed(1)
                        .update_while_editing(false),
                )
            },
        )
        .inner;
    crate::app_mcp::element(ui, "input", label, rect, true, false);
    resp.changed()
}

fn override_input(ui: &mut Ui, value: &mut String, placeholder: &str, label: &str) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(t::bg())
        .stroke(Stroke::new(1.0, t::line3()))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(7, 5))
        .show(ui, |ui| {
            let resp = ui.add_sized(
                [54.0, 20.0],
                egui::TextEdit::singleline(value)
                    .hint_text(RichText::new(placeholder).color(t::faint()))
                    .frame(egui::Frame::NONE)
                    .margin(Margin::symmetric(0, 0))
                    .align(egui::Align2::LEFT_CENTER)
                    .text_color(t::text())
                    .font(egui::FontId::proportional(13.0))
                    .desired_width(54.0),
            );
            crate::app_mcp::element(ui, "input", label, resp.rect, ui.is_enabled(), false);
            changed = resp.changed();
        });
    changed
}

fn ladder_alert_row(ui: &mut Ui, msg: &str, color: Color32) {
    egui::Frame::new().inner_margin(Margin::symmetric(20, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ladder_flat_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (ir, _) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), Sense::hover());
            paint_icon(ui, ir, "error", color);
            let r = ui.add(egui::Label::new(RichText::new(msg).size(13.0).color(color)).wrap());
            crate::app_mcp::text(ui, "text", msg, r.rect);
        });
    });
}

fn ladder_hint_row(ui: &mut Ui, msg: &str) {
    egui::Frame::new().inner_margin(Margin::symmetric(20, 14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let r = ui.add(egui::Label::new(RichText::new(msg).size(13.0).color(t::muted())).wrap());
        crate::app_mcp::text(ui, "text", msg, r.rect);
    });
}

fn ladder_line_row(ui: &mut Ui, ladder: &mut Value, line: &str) {
    let key = if line == "youtube" { "youtube_after" } else { "harder_after" };
    let anchor = ladder_str(ladder, key, if line == "youtube" { "low" } else { "mid" });
    let at = LADDER_BANDS.iter().position(|b| *b == anchor).unwrap_or(0) as i64;
    let (label, color, icon_name) = if line == "youtube" {
        ("YouTube (next source)", t::danger(), Some("play_circle"))
    } else {
        ("Search harder before going below this line", t::accent(), None)
    };
    let total = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(total, 28.0),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let up_label = format!("Move \"{label}\" up");
            let down_label = format!("Move \"{label}\" down");
            if ladder_arrow(ui, "expand_more", &down_label, at < (LADDER_BANDS.len() - 1) as i64) {
                ladder_move_line(ladder, line, 1);
            }
            if ladder_arrow(ui, "expand_less", &up_label, at > 0) {
                ladder_move_line(ladder, line, -1);
            }
            let rem = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(egui::vec2(rem.max(20.0), 24.0), Sense::hover());
            let font = crate::theme::semibold(12.0);
            let galley = ui.painter().layout_no_wrap(label.to_string(), font, color);
            let icon_w = if icon_name.is_some() { 19.0 } else { 0.0 };
            let group_w = icon_w + galley.size().x;
            let start = rect.center().x - group_w / 2.0;
            let ly = rect.center().y;
            let line_color = t::alpha(color, 70);
            let left_end = (start - 8.0).max(rect.left() + 2.0);
            ui.painter().line_segment(
                [egui::pos2(rect.left() + 2.0, ly), egui::pos2(left_end, ly)],
                Stroke::new(1.0, line_color),
            );
            if let Some(ic) = icon_name {
                let ir = egui::Rect::from_center_size(egui::pos2(start + 7.0, ly), egui::vec2(14.0, 14.0));
                paint_icon(ui, ir, ic, color);
            }
            ui.painter().galley(
                egui::pos2(start + icon_w, ly - galley.size().y / 2.0),
                galley,
                color,
            );
            let end = start + group_w;
            let right_start = (end + 8.0).min(rect.right() - 2.0);
            ui.painter().line_segment(
                [egui::pos2(right_start, ly), egui::pos2(rect.right() - 2.0, ly)],
                Stroke::new(1.0, line_color),
            );
        },
    );
}

fn ladder_timer(
    ui: &mut Ui,
    draft: &mut Value,
    path: &[&str],
    default: i64,
    label: &str,
    hint: &str,
    min: i64,
    max: i64,
    suffix: &str,
) {
    ui.vertical(|ui| {
        ui.set_width(ui.available_width());
        let r = ui.label(RichText::new(label).font(crate::theme::semibold(13.0)).color(t::text()));
        crate::app_mcp::text(ui, "field_label", label, r.rect);
        ui.add_space(2.0);
        let r = ui.add(egui::Label::new(RichText::new(hint).size(12.0).color(t::muted())).wrap());
        crate::app_mcp::text(ui, "text", hint, r.rect);
        ui.add_space(5.0);
        let mut val = path_num(draft, path, default);
        crate::app_mcp::set_row_label(ui, label);
        let w = (ui.available_width() - 4.0).max(110.0);
        if number_input(ui, &mut val, min, max, suffix, w) {
            set_path_value(draft, path, json!(val));
        }
    });
}

fn slskd_quality_group(ui: &mut Ui, draft: &mut Value) {
    let mut ladder = ladder_load(draft);
    let ladder_before = ladder.clone();
    let sk_enabled = path_bool(draft, &["slskd", "enabled"], false);
    let avoid = ladder_avoid(draft);
    let preset_key = egui::Id::new("slskd-ladder-per-format");

    group(
        ui,
        "slskd quality",
        "Which Soulseek files slskd may pick, best first. Every number means \u{201c}sounds like MP3 at this bitrate\u{201d}; other formats are converted with a built-in table.",
        |ui| {
            if !sk_enabled {
                ladder_hint_row(ui, "slskd is off. These settings apply once it is switched on in Audio sources.");
            }
            let formats_now = ladder_formats(&ladder);
            let avoided: Vec<String> = formats_now.iter().filter(|f| avoid.contains(f)).cloned().collect();
            if !formats_now.is_empty() && avoided.len() == formats_now.len() {
                ladder_alert_row(
                    ui,
                    "Every ticked format is in Formats to avoid, so slskd will never pick a file. Tick another format or change Formats to avoid.",
                    t::warning(),
                );
            }

            // Starting point (preset buttons).
            stacked_row(ui, "Starting point", "Pick one, then change anything below to make it your own.", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let current = ladder_current_preset(&ladder);
                    for (id, label) in [("lossy", "Lossy (recommended)"), ("lossless", "Lossless first"), ("custom", "Custom")] {
                        let selected = current == id;
                        let enabled = id != "custom";
                        if ladder_preset_button(ui, label, selected, enabled) {
                            ladder_apply_preset(&mut ladder, id);
                        }
                    }
                });
            });

            // Quality bands with the search-harder and YouTube lines between them.
            stacked_row(
                ui,
                "Quality bands",
                "Ticked = acceptable, unticked = never used. Above the first line: the normal search. Between the lines: last resort, tried only after searching harder. At the YouTube line the song goes to the next source; bands below it are a backup, used only if the later sources can\u{2019}t find the song.",
                |ui| {
                    let ticked = LADDER_BANDS.iter().filter(|b| ladder_band_on(&ladder, b)).count();
                    for band in LADDER_BANDS {
                        let on = ladder_band_on(&ladder, band);
                        let name = ladder_band_name(band);
                        let step = ladder_step_of(&ladder, band);
                        let border = if on { t::line3() } else { t::line2().gamma_multiply(0.7) };
                        egui::Frame::new()
                            .fill(t::bg())
                            .stroke(Stroke::new(1.0, border))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.allocate_ui_with_layout(
                                    egui::vec2(ui.available_width(), 30.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    let mut on_local = on;
                                    let can_uncheck = !(on && ticked == 1);
                                    let cb_label = format!("{name}: acceptable");
                                    if ladder_checkbox(ui, &cb_label, &mut on_local, can_uncheck) {
                                        ladder_set_band(&mut ladder, band, on_local);
                                    }
                                    let txt_col = if on { t::text() } else { t::muted() };
                                    let r = ui.label(RichText::new(name).font(crate::theme::semibold(14.0)).color(txt_col));
                                    crate::app_mcp::text(ui, "band", name, r.rect);
                                    if on {
                                        ladder_badge(ui, ladder_step_name(step));
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        match band {
                                            "lossless" => {
                                                ui.label(RichText::new("FLAC, ALAC and other lossless files").size(13.0).color(t::muted()));
                                            }
                                            "unknown" => {
                                                ui.label(RichText::new("No bitrate reported").size(13.0).color(t::muted()));
                                            }
                                            "trash" => {
                                                let poor = ladder_floor(&ladder, "poor");
                                                ui.label(RichText::new(format!("MP3 below {poor} kbps")).size(13.0).color(t::muted()));
                                            }
                                            _ => {
                                                let cur = ladder_floor(&ladder, band);
                                                let idx = LADDER_FLOOR_BANDS.iter().position(|b| *b == band).unwrap_or(0);
                                                let range_txt = if idx == 0 {
                                                    "kbps and up".to_string()
                                                } else {
                                                    let above = ladder_floor(&ladder, LADDER_FLOOR_BANDS[idx - 1]);
                                                    format!("to {} kbps", (above - 1).max(cur))
                                                };
                                                ui.label(RichText::new(range_txt).size(13.0).color(t::muted()));
                                                let mut val = cur;
                                                let el_label = format!("{name}: lowest MP3 bitrate (kbps)");
                                                if ladder_floor_input(ui, &mut val, &el_label) {
                                                    ladder_set_floor(&mut ladder, band, val);
                                                }
                                                ui.label(RichText::new("MP3").size(13.0).color(t::muted()));
                                            }
                                        }
                                    });
                                });
                            });
                        ui.add_space(6.0);
                        for line in ["harder", "youtube"] {
                            let key = if line == "youtube" { "youtube_after" } else { "harder_after" };
                            let anchor = ladder_str(&ladder, key, if line == "youtube" { "low" } else { "mid" });
                            if anchor == band {
                                ladder_line_row(ui, &mut ladder, line);
                                ui.add_space(6.0);
                            }
                        }
                        if band == "mid" {
                            let marker_key = egui::Id::new("slskd-youtube-marker-open");
                            let mut open = ui.memory(|m| m.data.get_temp::<bool>(marker_key)).unwrap_or(false);
                            egui::Frame::new()
                                .stroke(Stroke::new(1.0, t::line2()))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), Sense::click());
                                    crate::app_mcp::element(ui, "button", "YouTube's best \u{2248} here", rect, true, open);
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let ir = egui::Rect::from_center_size(egui::pos2(rect.left() + 7.0, rect.center().y), egui::vec2(14.0, 14.0));
                                    paint_icon(ui, ir, "info", t::faint());
                                    ui.painter().text(
                                        egui::pos2(rect.left() + 22.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        "YouTube\u{2019}s best \u{2248} here",
                                        crate::theme::semibold(13.0),
                                        if resp.hovered() { t::text() } else { t::text2() },
                                    );
                                    let cr = egui::Rect::from_center_size(egui::pos2(rect.right() - 7.0, rect.center().y), egui::vec2(14.0, 14.0));
                                    paint_icon(ui, cr, if open { "expand_less" } else { "expand_more" }, t::faint());
                                    if resp.clicked() {
                                        open = !open;
                                    }
                                    if open {
                                        ui.add_space(4.0);
                                        for line in [
                                            "What YouTube downloads: Opus at about 130\u{2013}160 kbps, which sounds roughly between Mid and Low.",
                                            "After converting to \u{201c}MP3 320\u{201d}: still sounds Mid/Low or slightly worse, and takes more space.",
                                            "So: a Soulseek file at Low or below sounds no better than YouTube\u{2019}s. The reason to accept one is that it is far more likely to be the right song. Put the YouTube line where that trade stops being worth it for you.",
                                        ] {
                                            ui.label(RichText::new(format!("\u{2022} {line}")).size(12.5).color(t::muted()));
                                        }
                                    }
                                });
                            ui.memory_mut(|m| m.data.insert_temp(marker_key, open));
                            ui.add_space(6.0);
                        }
                    }
                    if ladder_str(&ladder, "order", "quality") == "format" {
                        ui.add(egui::Label::new(RichText::new("Kept from your old \u{201c}Strict format priority\u{201d}: every band of the first format is tried before the next format. Pick a starting point above to try the best band first instead.").size(13.0).color(t::muted())).wrap());
                    }
                },
            );

            // Formats in trial order.
            stacked_row(
                ui,
                "Formats",
                "Within each band, ticked formats are tried in this order. Unticked formats are never picked.",
                |ui| {
                    let formats = ladder_formats(&ladder);
                    let mut rows: Vec<(String, bool)> = formats.iter().map(|f| (f.clone(), true)).collect();
                    for f in LADDER_FORMATS {
                        if !formats.iter().any(|x| x == f) {
                            rows.push((f.to_string(), false));
                        }
                    }
                    let ticked_count = formats.len();
                    for (idx, (format, on)) in rows.iter().enumerate() {
                        let format = format.as_str();
                        let on = *on;
                        let fmt_name = ladder_format_name(format);
                        let border = if on { t::line3() } else { t::line2().gamma_multiply(0.7) };
                        egui::Frame::new()
                            .fill(t::bg())
                            .stroke(Stroke::new(1.0, border))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.allocate_ui_with_layout(
                                    egui::vec2(ui.available_width(), 30.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    let mut on_local = on;
                                    let can_uncheck = !(on && ticked_count <= 1);
                                    let cb_label = format!("{fmt_name}: format");
                                    if ladder_checkbox(ui, &cb_label, &mut on_local, can_uncheck) {
                                        ladder_toggle_format(&mut ladder, format, on_local);
                                    }
                                    let (crect, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::hover());
                                    ui.painter().circle_filled(
                                        crect.center(),
                                        12.0,
                                        if on { t::alpha(t::accent(), 30) } else { t::surface2() },
                                    );
                                    let circle_txt = if on { (idx + 1).to_string() } else { "\u{2013}".to_string() };
                                    ui.painter().text(
                                        crect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        circle_txt,
                                        crate::theme::semibold(11.5),
                                        if on { t::accent() } else { t::faint() },
                                    );
                                    let r = ui.label(RichText::new(&fmt_name).font(crate::theme::semibold(14.0)).color(if on { t::text() } else { t::muted() }));
                                    crate::app_mcp::text(ui, "format", &fmt_name, r.rect);
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        let is_last = idx + 1 == ticked_count;
                                        if ladder_arrow(ui, "expand_more", &format!("Move {fmt_name} down"), on && !is_last) {
                                            ladder_move_format(&mut ladder, format, 1);
                                        }
                                        if ladder_arrow(ui, "expand_less", &format!("Move {fmt_name} up"), on && idx > 0) {
                                            ladder_move_format(&mut ladder, format, -1);
                                        }
                                    });
                                });
                                if on && avoid.iter().any(|a| a == format) {
                                    ui.add_space(4.0);
                                    ladder_flat_row(ui, |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let (ir, _) = ui.allocate_exact_size(egui::vec2(13.0, 13.0), Sense::hover());
                                        paint_icon(ui, ir, "error", t::warning());
                                        ui.label(RichText::new("Avoided in Formats to avoid \u{2014} slskd will skip it").size(12.0).color(t::warning()));
                                    });
                                }
                                if format == "opus" {
                                    ui.add_space(2.0);
                                    ui.label(RichText::new("Sonos speakers can\u{2019}t play Opus files at all.").size(12.0).color(t::muted()));
                                }
                            });
                        ui.add_space(6.0);
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new("\u{201c}Formats to avoid\u{201d} applies to every download, slskd included, on top of this list. A format ticked here but listed there is never picked.")
                                .size(13.0)
                                .color(t::muted()),
                        )
                        .wrap(),
                    );
                },
            );

            // Per-format floor table.
            let per_format = ui.memory(|m| m.data.get_temp::<bool>(preset_key)).unwrap_or(false);
            stacked_row(
                ui,
                "Edit per format",
                "The lowest bitrate of each band in each format\u{2019}s own kbps. Blank cells follow the band list (Opus 160 \u{2248} MP3 256).",
                |ui| {
                    let label = if per_format { "Hide the per-format table" } else { "Edit per format" };
                    let btn = MaterialButton::outlined(label).leading_icon(if per_format { "expand_less" } else { "expand_more" });
                    if ui.add(btn).clicked() {
                        ui.memory_mut(|m| m.data.insert_temp(preset_key, !per_format));
                    }
                    if per_format {
                        ui.add_space(8.0);
                        let snapshot = ladder.clone();
                        egui::Grid::new("slskd-ladder-per-format-grid")
                            .num_columns(5)
                            .spacing([8.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new("Format").font(crate::theme::semibold(12.0)).color(t::muted()));
                                for band in LADDER_EDITABLE_FLOORS {
                                    let name = ladder_band_name(band);
                                    ui.label(RichText::new(name).font(crate::theme::semibold(12.0)).color(t::muted()));
                                }
                                ui.end_row();
                                for format in LADDER_LOSSY_FORMATS {
                                    let fmt = ladder_format_name(format);
                                    ui.label(RichText::new(&fmt).font(crate::theme::semibold(13.0)).color(t::text()));
                                    for band in LADDER_EDITABLE_FLOORS {
                                        let cur = ladder_override(&ladder, format, band);
                                        let mut txt = cur.map(|v| v.to_string()).unwrap_or_default();
                                        let ph = ladder_natural_floor(&snapshot, format, band).to_string();
                                        let el_label = format!("{fmt}, {}: lowest bitrate (kbps)", ladder_band_name(band));
                                        if override_input(ui, &mut txt, &ph, &el_label) {
                                            let trimmed = txt.trim();
                                            let val = if trimmed.is_empty() {
                                                None
                                            } else {
                                                trimmed.parse::<i64>().ok().map(|v| v.clamp(0, 10000))
                                            };
                                            ladder_set_override(&mut ladder, format, band, val);
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    }
                },
            );

            // Write back only when a ladder control changed, so opening the page
            // does not mark the server settings as unsaved.
            if ladder != ladder_before {
                set_path_value(draft, &["slskd", "ladder"], ladder.clone());
            }
            path_toggle(
                ui,
                draft,
                &["slskd", "ladder", "prefer_bitrate"],
                false,
                "Try the highest bitrate first",
                "Among files that match well enough, start with the best quality instead of the closest file name.",
            );
            path_toggle(
                ui,
                draft,
                &["slskd", "ladder", "search_harder"],
                true,
                "Search harder",
                "When the normal search finds nothing acceptable above the first line, search again with more wordings, each search running longer and accepting more answers, before using the last-resort bands.",
            );
            stacked_row(
                ui,
                "Time limits",
                "Each step has its own time limit, so a slow normal search never uses up the time for the last-resort bands.",
                |ui| {
                    ui.columns(2, |cols| {
                        ladder_timer(
                            &mut cols[0],
                            draft,
                            &["slskd", "download_timeout_seconds"],
                            600,
                            "Normal search",
                            "Bands above the first line. This is the slskd download time limit (default 10 minutes); it starts when the song gets a download slot.",
                            30,
                            3600,
                            "s",
                        );
                        ladder_timer(
                            &mut cols[0],
                            draft,
                            &["slskd", "ladder", "backup_timeout_seconds"],
                            180,
                            "Backup bands",
                            "After the later sources can\u{2019}t find the song. Uses the results already found, no new search. Default 3 minutes.",
                            1,
                            3600,
                            "s",
                        );
                        ladder_timer(
                            &mut cols[0],
                            draft,
                            &["slskd", "download_attempts"],
                            5,
                            "Candidate attempts",
                            "How many files to try in each step (normal, last resort, backup).",
                            1,
                            10,
                            "",
                        );
                        ladder_timer(
                            &mut cols[1],
                            draft,
                            &["slskd", "ladder", "harder_timeout_seconds"],
                            300,
                            "Search harder + last resort",
                            "Default 5 minutes.",
                            1,
                            3600,
                            "s",
                        );
                        ladder_timer(
                            &mut cols[1],
                            draft,
                            &["slskd", "queued_timeout_seconds"],
                            180,
                            "Queued timeout",
                            "How long to wait in another user\u{2019}s upload queue before moving on.",
                            15,
                            3600,
                            "s",
                        );
                    });
                },
            );
        },
    );
}

fn admin_files(app: &mut App, ui: &mut Ui) {
    let draft = &mut app.server_settings.draft;
    group(ui, "Disk space", "Stop new downloads before the disk fills up.", |ui| {
        field_grid(ui, |ui, col_w| {
            grid_row(ui, col_w, |ui, w| {
                grid_number_field(ui, draft, "min_free_space_gb", "Minimum free space (GB)", "Pause downloads when the disk has less space than this. 0 never pauses.", 0, 10000, w);
            });
        });
    });
    group(ui, "Audio", "Format, bitrate and checks for new downloads.", |ui| {
        option_field(ui, draft, "format", "Format", "Format for new downloads.", &["mp3", "flac", "ogg", "opus", "m4a", "original"]);
        option_field(ui, draft, "bitrate", "Bitrate", "Bitrate for lossy formats.", &["128", "192", "256", "320"]);
        toggle_field(ui, draft, "keep_youtube_original", "Keep YouTube original", "Copy YouTube's own audio stream without converting.");
        toggle_field(ui, draft, "verify_downloaded_audio", "Verify downloaded audio", "Decode each new download once and replace a damaged source.");
        multi_field(ui, draft, "avoid_formats", "Avoid formats", "Formats a download never brings into the library.", &["mp3", "flac", "ogg", "opus", "m4a", "wav"]);
    });
    slskd_quality_group(ui, draft);
    group(ui, "Files & folders", "How downloaded files are named and placed in the library.", |ui| {
        text_field(ui, draft, "output", "File name template", "Template for saved file names.", 260.0);
        toggle_field(ui, draft, "organize_by_artist", "Organize by artist", "Put songs in artist folders.");
        toggle_field(ui, draft, "organize_by_album", "Organize by album", "Put songs in album folders.");
        toggle_field(ui, draft, "match_folder_case", "Match folder case", "Match the case of existing artist and album folders.");
        toggle_field(ui, draft, "overwrite_existing_files", "Overwrite existing files", "Replace files that already exist.");
        toggle_field(ui, draft, "overwrite_keep_better", "Keep the better file", "Do not replace a file with a lower quality one.");
        toggle_field(ui, draft, "generate_m3u", "Generate M3U playlists", "Write an M3U file for playlist downloads.");
        toggle_field(ui, draft, "download_cover_art_playlists", "Playlist cover art", "Save cover art for playlists.");
        toggle_field(ui, draft, "download_cover_art_artist", "Artist images", "Save artist photos and banners.");
        toggle_field(ui, draft, "download_cover_art_artist_banner", "Artist banners", "Save artist banner images too.");
        toggle_field(ui, draft, "artist_watch_deezer", "Artist Watch: Deezer", "Read Deezer's artist discography for watched artists.");
        toggle_field(ui, draft, "artist_watch_musicbrainz", "Artist Watch: MusicBrainz", "Read MusicBrainz release groups for watched artists.");
        multi_field(ui, draft, "artist_watch_musicbrainz_kinds", "MusicBrainz release kinds", "Extra release types to include.", &["mixtape", "soundtrack", "album", "single", "ep"]);
        toggle_field(ui, draft, "artist_watch_complete_albums", "Complete albums", "Give every release its own copy of shared songs.");
    });
    group(ui, "Music videos", "Save a music video next to a song.", |ui| {
        toggle_field(ui, draft, "download_music_videos", "Download music videos", "Save each downloaded song's music video next to it.");
        text_field(ui, draft, "music_video_name", "Music video name", "Template for the video file name.", 240.0);
        option_field(ui, draft, "music_video_format", "Music video format", "Container for music videos.", &["mp4", "mkv", "webm"]);
        option_field(ui, draft, "music_video_quality", "Music video quality", "Largest height for music videos.", &["720", "1080", "1440", "2160", "best"]);
        option_field(ui, draft, "music_video_shared", "Shared video", "Same video for several songs: link one file or download each.", &["link", "download"]);
        toggle_field(ui, draft, "music_video_lyric_videos", "Lyric videos", "Let a lyric video stand in for a missing music video.");
        path_list(ui, draft, &["music_video_artists"], "Music video artists", "Comma-separated artist names. Empty means every artist.");
    });
    group(ui, "Download pacing", "Parallel jobs, waits, retries and track length limits.", |ui| {
        number_field(ui, draft, "max_parallel_downloads", "Parallel downloads", "How many downloads run at the same time (1 to 30).", 1, 30);
        number_field(ui, draft, "maintenance_download_slots", "Maintenance download slots", "Slots kept for maintenance downloads. 0 shares the normal slots.", 0, 30);
        number_field(ui, draft, "download_delay_seconds", "Delay between downloads", "Wait this many seconds before each download (0 to 300).", 0, 300);
        number_field(ui, draft, "download_retry_budget_minutes", "Retry budget (minutes)", "Minutes to keep retrying failed downloads. 0 is unlimited.", 0, 1440);
        number_field(ui, draft, "max_track_duration_seconds", "Longest track", "Skip tracks longer than this many seconds. 0 takes everything.", 0, 21600);
        number_field(ui, draft, "external_sync_delay_seconds", "Sync delay", "Wait this many seconds before an external sync (0 to 300).", 0, 300);
    });
}

fn admin_tags(app: &mut App, ui: &mut Ui) {
    let draft = &mut app.server_settings.draft;
    group(ui, "Cover art", "Embedded covers and saved cover images.", |ui| {
        toggle_field(ui, draft, "download_cover_art", "Download cover art", "Save and embed cover art with downloads.");
        toggle_field(ui, draft, "cover_largest", "Largest cover", "Ask each source for covers and embed the largest.");
        number_field(ui, draft, "cover_resolution", "Cover size (px)", "Size of saved cover art (300 to 3000).", 300, 3000);
        number_field(ui, draft, "cover_min_resolution", "Smallest acceptable cover (px)", "Look for a larger cover below this size. 0 is off.", 0, 3000);
    });
    group(ui, "Lyrics", "Lyrics files saved with downloads.", |ui| {
        toggle_field(ui, draft, "download_lyrics", "Download lyrics", "Save lyrics with downloads.");
        toggle_field(ui, draft, "lyrics_synced_only", "Synced lyrics only", "Plain lyrics count as not found.");
        toggle_field(ui, draft, "lyrics_lrc_beside", "LRC beside the song", "Write the .lrc file next to the audio file.");
        text_field(ui, draft, "lyrics_lrc_dir", "Lyrics folder", "Where .lrc files go when not beside the song.", 240.0);
        multi_field(ui, draft, "lyrics_providers", "Lyrics sources", "Which lyric providers to try.", &["lrclib", "genius", "musixmatch", "azlyrics"]);
    });
    group(ui, "Identifiers", "Recording IDs and audio fingerprinting.", |ui| {
        toggle_field(ui, draft, "write_isrc", "Write ISRC", "Save each recording's ISRC code.");
        toggle_field(ui, draft, "acoustid_enabled", "AcoustID", "Identify songs by their sound (set the key in the server settings).");
    });
    group(ui, "Loudness", "ReplayGain tags written to downloaded songs.", |ui| {
        toggle_field(ui, draft, "write_replaygain", "Write ReplayGain", "Measure each download and write track gain tags.");
    });
}

fn admin_navidrome(app: &mut App, ui: &mut Ui) {
    let draft = &mut app.server_settings.draft;
    group(ui, "Navidrome", "Navidrome (Subsonic API) playlist sync.", |ui| {
        path_toggle(ui, draft, &["navidrome", "enabled"], false, "Enable Navidrome", "Send downloaded playlists and songs to Navidrome.");
        field_grid(ui, |ui, col_w| {
            let full_w = col_w * 2.0 + 16.0;
            grid_row(ui, full_w, |ui, w| {
                grid_path_text(ui, draft, &["navidrome", "url"], "", "Navidrome URL", "For example http://navidrome:4533", false, w);
            });
            ui.add_space(16.0);
            grid_row(ui, col_w, |ui, w| {
                grid_path_text(ui, draft, &["navidrome", "username"], "", "Navidrome user", "", false, w);
                grid_path_text(ui, draft, &["navidrome", "password"], "", "Navidrome password", "", true, w);
            });
            ui.add_space(16.0);
            grid_row(ui, col_w, |ui, w| {
                grid_path_text(ui, draft, &["navidrome", "admin_username"], "", "Navidrome admin user", "", false, w);
                grid_path_text(ui, draft, &["navidrome", "admin_password"], "", "Navidrome admin password", "", true, w);
            });
        });
        toggle_field(ui, draft, "sync_navidrome", "Sync Navidrome", "Send downloaded songs to Navidrome.");
        path_toggle(ui, draft, &["navidrome", "public_playlist"], false, "Public playlists", "Make synced Navidrome playlists public.");
        path_toggle(ui, draft, &["navidrome", "m3u_import"], false, "M3U import", "Let Navidrome build playlists from M3U files.");
        path_toggle(ui, draft, &["navidrome", "scan_after_download"], true, "Scan after download", "Ask Navidrome to scan after a download.");
        path_toggle(ui, draft, &["navidrome", "scan_when_idle"], false, "Scan when idle", "Hold scans while a Navidrome client is playing.");
        path_toggle(ui, draft, &["navidrome", "scan_full"], false, "Full scan", "Run a full Navidrome scan.");
        path_number(ui, draft, &["navidrome", "scan_wait_seconds"], 120, "Scan wait (seconds)", "", 0, 3600);
        path_number(ui, draft, &["navidrome", "scan_poll_seconds"], 5, "Scan poll (seconds)", "", 1, 3600);
        path_number(ui, draft, &["navidrome", "scan_retry_seconds"], 15, "Scan retry (seconds)", "", 1, 3600);
        path_text(ui, draft, &["navidrome", "client_name"], "Downtify", "Client name", "", false, 180.0);
        path_text(ui, draft, &["navidrome", "api_version"], "1.16.1", "API version", "", false, 140.0);
        toggle_field(ui, draft, "discover_navidrome_plays", "Discover Navidrome plays", "Use Navidrome play counts for Discover.");
    });
    group(ui, "Ratings", "Rate Navidrome songs from Deezer popularity.", |ui| {
        path_option(ui, draft, &["navidrome_ratings", "repeat"], "off", "Rating run repeat", "How often to rate Navidrome songs.", &["off", "daily", "weekly", "monthly"]);
        path_option(ui, draft, &["navidrome_ratings", "grading"], "absolute", "Rating scale", "", &["absolute", "artist", "album"]);
        path_toggle(ui, draft, &["navidrome_ratings", "skip_rated"], true, "Skip rated songs", "Do not rate songs that already have stars.");
        path_toggle(ui, draft, &["navidrome_ratings", "skip_starred"], false, "Skip starred songs", "Keep songs you starred yourself.");
    });
}

fn admin_library(app: &mut App, ui: &mut Ui) {
    let draft = &mut app.server_settings.draft;
    group(ui, "Library", "How the shared library behaves for users.", |ui| {
        toggle_field(ui, draft, "allow_playlist_sharing", "Allow playlist sharing", "Let users share public playlists.");
        toggle_field(ui, draft, "per_user_library", "Per-user library", "Give each account its own library view.");
        toggle_field(ui, draft, "user_folders", "Per-user download folders", "Put each account's downloads in its own folder.");
        toggle_field(ui, draft, "cache_cover_art", "Cache cover art", "Keep extracted cover art in a local cache for faster loading.");
        toggle_field(ui, draft, "search_albums", "Albums in search", "Let search include albums.");
        toggle_field(ui, draft, "mini_player_enabled", "Mini player", "Show the floating player bar while music plays.");
    });
    group(ui, "External library", "Already-tagged audio folders added to the library in place.", |ui| {
        path_text(ui, draft, &["external_library", "primary_folder"], "", "Primary library folder", "Leave empty to use the Downtify library.", false, 260.0);
        path_list(ui, draft, &["external_library", "folders"], "External library folders", "Comma-separated list of folders.");
    });
    group(ui, "Library upgrade", "Defaults for the Library upgrade scan.", |ui| {
        path_number(ui, draft, &["library_upgrade", "artwork_min_px"], 1000, "Artwork minimum (px)", "", 0, 4000);
        path_text(ui, draft, &["library_upgrade", "artwork_source"], "", "Artwork source", "", false, 200.0);
        path_number(ui, draft, &["library_upgrade", "recheck_days"], 30, "Recheck days", "", 0, 3650);
    });
}

fn admin_users(app: &mut App, ui: &mut Ui) {
    let users = app.server_settings.users.clone();
    let loading = app.server_settings.users_loading;
    let error = app.server_settings.users_error.clone();
    let mut reload = false;
    group(ui, "Users", "All accounts on this server.", |ui| {
        if loading && users.is_null() {
            egui::Frame::new().inner_margin(Margin::symmetric(20, 14)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Loading users…").size(13.0).color(t::muted()));
                });
            });
        } else if let Some(err) = error.clone() {
            egui::Frame::new().inner_margin(Margin::symmetric(20, 14)).show(ui, |ui| {
                ui.label(RichText::new(err).size(13.0).color(t::danger()));
                ui.label(RichText::new("Sign in with your server account to list users.").size(12.5).color(t::muted()));
            });
        } else if let Some(arr) = users.as_array() {
            if arr.is_empty() {
                egui::Frame::new().inner_margin(Margin::symmetric(20, 14)).show(ui, |ui| {
                    ui.label(RichText::new("No users yet.").size(13.0).color(t::muted()));
                });
            }
            for u in arr {
                let name = u.get("username").and_then(|v| v.as_str()).unwrap_or("User");
                let role = u.get("role").and_then(|v| v.as_str()).unwrap_or("user");
                let devices = u.get("devices").and_then(|v| v.as_i64()).unwrap_or(0);
                setting_row(ui, &format!("{name} · {}", role_label(role)), &format!("{devices} paired app(s)"), |ui| {
                    let _ = ui;
                });
            }
        }
        egui::Frame::new().inner_margin(Margin::symmetric(20, 12)).show(ui, |ui| {
            if ui.add(MaterialButton::outlined("Reload users").leading_icon("refresh")).clicked() {
                reload = true;
            }
        });
    });
    if reload {
        app.load_users(ui.ctx());
    }
}

fn admin_server(app: &mut App, ui: &mut Ui) {
    let draft = &mut app.server_settings.draft;
    group(ui, "Maintenance & backups", "Server maintenance and automatic backups.", |ui| {
        number_field(ui, draft, "backup_interval_hours", "Backup interval (hours)", "Hours between automatic backups. 0 is off.", 0, 720);
        number_field(ui, draft, "memory_budget_gb", "Memory budget (GB)", "Memory for heavy library jobs. 0 works it out automatically.", 0, 128);
    });
}

// ---------- Apps (web Settings › Apps) ----------

fn server_identity_row(ui: &mut Ui, info: &crate::model::ServerInfo) {
    if info.server_id.is_empty() && info.version.is_empty() {
        return;
    }
    let mut parts: Vec<String> = Vec::new();
    if !info.server_id.is_empty() {
        parts.push(format!("Server ID {}", info.server_id));
    }
    if !info.version.is_empty() {
        parts.push(format!("Downtify {}", info.version));
    }
    setting_row(ui, "Server ID", "Shown in the paired apps.", |ui| {
        ui.label(RichText::new(parts.join(" · ")).size(12.5).color(t::muted()));
    });
}

fn apps_device_rows(
    ui: &mut Ui,
    devices: &[&Value],
    show_owner: bool,
    busy: bool,
    revoke_id: &mut Option<String>,
) {
    for (index, d) in devices.iter().enumerate() {
        let id = d.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let name = d.get("name").and_then(|v| v.as_str()).unwrap_or("App");
        let username = d.get("username").and_then(|v| v.as_str()).unwrap_or("");
        let platform = d.get("platform").and_then(|v| v.as_str()).unwrap_or("");
        let last = d.get("last_seen_at").and_then(|v| v.as_str()).unwrap_or("");
        let ip = d.get("last_ip").and_then(|v| v.as_str()).unwrap_or("");
        let revoked = d.get("revoked_at").map(|v| !v.is_null()).unwrap_or(false);
        let mut parts: Vec<String> = Vec::new();
        if show_owner && !username.is_empty() {
            parts.push(username.to_string());
        }
        if !platform.is_empty() {
            parts.push(platform.to_string());
        }
        if revoked {
            parts.push("Revoked".to_string());
        } else if !last.is_empty() {
            parts.push(format!("seen {}", last.get(..10).unwrap_or(last)));
        }
        if !ip.is_empty() {
            parts.push(ip.to_string());
        }
        egui::Frame::new()
            .inner_margin(Margin::symmetric(20, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 18.0, t::surface2());
                    let ir = egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 18.0));
                    paint_icon(ui, ir, "monitor", t::muted());
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(name)
                                .font(crate::theme::semibold(14.0))
                                .color(t::text()),
                        );
                        if !parts.is_empty() {
                            ui.label(
                                RichText::new(parts.join(" · "))
                                    .size(12.0)
                                    .color(t::muted()),
                            );
                        }
                    });
                    if !revoked && !id.is_empty() {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !busy,
                                    MaterialButton::text("Unpair")
                                        .leading_icon("trash")
                                        .text_color(t::danger()),
                                )
                                .clicked()
                            {
                                *revoke_id = Some(id.clone());
                            }
                        });
                    }
                });
            });
        if index + 1 < devices.len() {
            divider(ui);
        }
    }
}

fn apps_section(app: &mut App, ui: &mut Ui, admin: bool) {
    if let Some((msg, ok)) = app.account.message.clone() {
        notice(ui, &msg, ok);
    }
    if let Some((msg, ok)) = app.server_settings.message.clone() {
        notice(ui, &msg, ok);
    }

    let info = app.server_info.clone().unwrap_or_default();
    let session_name = app
        .session
        .as_ref()
        .map(|s| s.server_name.clone())
        .unwrap_or_default();
    let current_name = if !info.name.is_empty() {
        info.name.clone()
    } else if !app.server_settings.server_name.is_empty() {
        app.server_settings.server_name.clone()
    } else {
        session_name
    };

    if admin {
        let mut name = mem_string(ui, "settings-server-name", || current_name.clone());
        let before = name.clone();
        let mut save_name = false;
        group(ui, "This server", "How the Downtify apps see this server.", |ui| {
            stacked_row(
                ui,
                "Server name",
                "Shown in the apps and when they look for servers on your network.",
                |ui| {
                    ui.horizontal(|ui| {
                        text_input(ui, &mut name, "Server name", false, 260.0);
                        if ui
                            .add_enabled(
                                !app.server_settings.name_busy
                                    && !name.trim().is_empty()
                                    && name.trim() != current_name,
                                MaterialButton::filled("Save"),
                            )
                            .clicked()
                        {
                            save_name = true;
                        }
                    });
                },
            );
            server_identity_row(ui, &info);
        });
        if name != before {
            set_mem_string(ui, "settings-server-name", &name);
        }
        if save_name {
            app.save_server_name(ui.ctx(), name.trim().to_string());
        }
    } else {
        group(ui, "This server", "How the Downtify apps see this server.", |ui| {
            setting_row(ui, "Server name", "Shown in the apps.", |ui| {
                ui.label(
                    RichText::new(if current_name.is_empty() { "Server" } else { &current_name })
                        .size(13.0)
                        .color(t::text2()),
                );
            });
            server_identity_row(ui, &info);
        });
    }

    let devices = app.account.devices.clone();
    let busy = app.account.busy;
    let requested = app.account.devices_requested;
    let me = app
        .session
        .as_ref()
        .map(|s| s.username.clone())
        .unwrap_or_default();
    let mut reload = false;
    let mut revoke_id: Option<String> = None;
    let devices_hint = if admin {
        "Phones and other devices paired to any account on this server."
    } else {
        "Phones and other devices that can play your library."
    };
    group(ui, "Paired apps", devices_hint, |ui| {
        egui::Frame::new()
            .inner_margin(Margin::symmetric(20, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if let Some(arr) = devices.as_array() {
                        let count = if admin {
                            arr.iter()
                                .filter(|d| {
                                    let u = d.get("username").and_then(|v| v.as_str()).unwrap_or("");
                                    u.is_empty() || u == me
                                })
                                .count()
                        } else {
                            arr.len()
                        };
                        let text = if count == 1 {
                            "1 app paired".to_string()
                        } else {
                            format!("{count} apps paired")
                        };
                        ui.label(RichText::new(text).size(13.0).color(t::muted()));
                    } else if requested && busy {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new("Loading paired apps…").size(13.0).color(t::muted()));
                        });
                    } else {
                        ui.label(
                            RichText::new("Paired apps")
                                .font(crate::theme::semibold(14.0))
                                .color(t::text()),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(!busy, MaterialButton::outlined("Reload").leading_icon("refresh"))
                            .clicked()
                        {
                            reload = true;
                        }
                    });
                });
            });
        divider(ui);
        if let Some(arr) = devices.as_array() {
            let mine: Vec<&Value> = arr
                .iter()
                .filter(|d| {
                    if !admin {
                        return true;
                    }
                    let u = d.get("username").and_then(|v| v.as_str()).unwrap_or("");
                    u.is_empty() || u == me
                })
                .collect();
            let others: Vec<&Value> = if admin {
                arr.iter()
                    .filter(|d| {
                        let u = d.get("username").and_then(|v| v.as_str()).unwrap_or("");
                        !u.is_empty() && u != me
                    })
                    .collect()
            } else {
                Vec::new()
            };
            if mine.is_empty() {
                egui::Frame::new()
                    .inner_margin(Margin::symmetric(20, 14))
                    .show(ui, |ui| {
                        ui.label(RichText::new("No paired apps.").size(13.0).color(t::muted()));
                    });
            } else {
                apps_device_rows(ui, &mine, false, busy, &mut revoke_id);
            }
            if admin && !others.is_empty() {
                divider(ui);
                let open_id = egui::Id::new("settings-apps-others-open");
                let mut open = ui.ctx().data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
                egui::Frame::new()
                    .inner_margin(Margin::symmetric(20, 12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let (rect, resp) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 28.0),
                            Sense::click(),
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let chevron = if open { "chevron-down" } else { "chevron-right" };
                        let ir = egui::Rect::from_min_size(
                            rect.min + egui::vec2(0.0, 6.0),
                            egui::vec2(16.0, 16.0),
                        );
                        paint_icon(ui, ir, chevron, t::muted());
                        ui.painter().text(
                            egui::pos2(rect.left() + 24.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "Other users' paired apps",
                            crate::theme::semibold(13.5),
                            t::text(),
                        );
                        ui.painter().text(
                            egui::pos2(rect.right(), rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            format!("{}", others.len()),
                            crate::theme::medium(12.5),
                            t::muted(),
                        );
                        if resp.clicked() {
                            open = !open;
                        }
                    });
                ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
                if open {
                    divider(ui);
                    apps_device_rows(ui, &others, true, busy, &mut revoke_id);
                }
            }
        } else if let Some(err) = app.account.devices_error.clone() {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(20, 14))
                .show(ui, |ui| {
                    ui.label(RichText::new(err).size(13.0).color(t::danger()));
                    ui.label(
                        RichText::new("Sign in under Account first to list paired apps.")
                            .size(12.5)
                            .color(t::muted()),
                    );
                });
        } else {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(20, 14))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Select Reload to ask the server for paired apps.")
                            .size(13.0)
                            .color(t::muted()),
                    );
                });
        }
    });
    if reload {
        app.load_account_devices(ui.ctx());
    }
    if let Some(id) = revoke_id {
        app.account_revoke_device(ui.ctx(), id);
    }

    group(
        ui,
        "Sign out everywhere",
        "Unpair every app and end every signed-in session of your account, including this computer.",
        |ui| {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(20, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("This asks the server to revoke all sessions.")
                                .size(13.0)
                                .color(t::muted()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !app.account.busy,
                                    MaterialButton::danger("Sign out everywhere").leading_icon("lock"),
                                )
                                .clicked()
                            {
                                app.account_sign_out_everywhere(ui.ctx());
                            }
                        });
                    });
                });
        },
    );
}

/// Kept for reference while the split admin pages replace the old single page.
#[allow(dead_code)]
fn server_legacy(app: &mut App, ui: &mut Ui) {
    if app.account.role != "admin" {
        notice(
            ui,
            "Only a server admin can open these settings. Sign in with a server admin account to change them.",
            false,
        );
        return;
    }

    if let Some((msg, ok)) = app.server_settings.message.clone() {
        notice(ui, &msg, ok);
    }
    web_login_box(app, ui);

    let mut name = mem_string(ui, "settings-server-name", || app.server_settings.server_name.clone());
    let before = name.clone();
    let mut save_name = false;
    group(ui, "Server name", "The name that apps and LAN discovery show for this server.", |ui| {
        stacked_row(ui, "Name", "PATCH /api/server", |ui| {
            ui.horizontal(|ui| {
                text_input(ui, &mut name, "Server name", false, 240.0);
                if ui.add_enabled(!app.server_settings.name_busy && !name.trim().is_empty() && name.trim() != app.server_settings.server_name, MaterialButton::filled("Save")).clicked() {
                    save_name = true;
                }
            });
        });
    });
    if name != before {
        set_mem_string(ui, "settings-server-name", &name);
    }
    if save_name {
        app.save_server_name(ui.ctx(), name.trim().to_string());
    }

    if !app.server_settings.loaded && app.server_settings.loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new("Loading server settings…").size(13.0).color(t::muted()));
        });
        return;
    }

    if let Some(err) = app.server_settings.error.clone() {
        notice(ui, &err, false);
        ui.label(
            RichText::new(
                "The server refused this request. Sign in with your server account above.",
            )
            .size(13.0)
            .color(t::muted()),
        );
        ui.add_space(10.0);
        if ui.add(MaterialButton::outlined("Try again")).clicked() {
            app.server_settings.loaded = false;
            app.load_server_settings(ui.ctx());
        }
        ui.add_space(12.0);
    } else if app.server_settings.loaded {
        // Save bar
        let dirty = app.server_settings.draft.is_object()
            && app.server_settings.draft != app.server_settings.data;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if dirty { "You have unsaved server changes." } else { "Server settings match the saved file." })
                    .size(13.0)
                    .color(if dirty { t::accent() } else { t::muted() }),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(!app.server_settings.save_busy && dirty, MaterialButton::filled("Save changes")).clicked() {
                    app.save_server_settings(ui.ctx());
                }
                if ui.add_enabled(dirty && !app.server_settings.save_busy, MaterialButton::text("Discard")).clicked() {
                    app.server_settings.draft = app.server_settings.data.clone();
                }
            });
        });
        ui.add_space(8.0);

        let mut save_clicked = false;
        let mut discard_clicked = false;
        {
            let draft = &mut app.server_settings.draft;
            group(ui, "Library", "How downloads enter the library.", |ui| {
                toggle_field(ui, draft, "library_only", "Library-only mode", "Turn off external downloads from YouTube and SoundCloud. Only files already in the library play.");
                toggle_field(ui, draft, "allow_playlist_sharing", "Allow playlist sharing", "Let users share public playlists.");
                toggle_field(ui, draft, "per_user_library", "Per-user library", "Give each account its own library view.");
                toggle_field(ui, draft, "user_folders", "Per-user download folders", "Put each account's downloads in its own folder.");
                toggle_field(ui, draft, "cache_cover_art", "Cache cover art", "Keep extracted cover art in a local cache for faster loading.");
                path_text(ui, draft, &["external_library", "primary_folder"], "", "External library folder", "Folder of already-tagged audio to add to the library in place.", false, 240.0);
                path_list(ui, draft, &["external_library", "folders"], "External library folders", "Comma-separated list of folders.");
                toggle_field(ui, draft, "search_albums", "Albums in search", "Let search include albums.");
                toggle_field(ui, draft, "mini_player_enabled", "Mini player", "Show the floating player bar while music plays.");
            });
            group(ui, "Downloads, files & pacing", "Parallel jobs, waits, folders, format and cover art.", |ui| {
                number_field(ui, draft, "max_parallel_downloads", "Parallel downloads", "How many downloads run at the same time (1 to 30).", 1, 30);
                number_field(ui, draft, "maintenance_download_slots", "Maintenance download slots", "Slots kept for maintenance downloads. 0 shares the normal slots.", 0, 30);
                number_field(ui, draft, "download_delay_seconds", "Delay between downloads", "Wait this many seconds before each download (0 to 300).", 0, 300);
                number_field(ui, draft, "download_retry_budget_minutes", "Retry budget (minutes)", "Minutes to keep retrying failed downloads. 0 is unlimited.", 0, 1440);
                number_field(ui, draft, "max_track_duration_seconds", "Longest track", "Skip tracks longer than this many seconds. 0 takes everything.", 0, 21600);
                number_field(ui, draft, "external_sync_delay_seconds", "Sync delay", "Wait this many seconds before an external sync (0 to 300).", 0, 300);
                number_field(ui, draft, "min_free_space_gb", "Minimum free space (GB)", "Pause downloads when the disk has less space than this. 0 never pauses.", 0, 10000);
                number_field(ui, draft, "memory_budget_gb", "Memory budget (GB)", "Memory for heavy library jobs. 0 works it out automatically.", 0, 128);
                number_field(ui, draft, "backup_interval_hours", "Backup interval (hours)", "Hours between automatic backups. 0 is off.", 0, 720);
                text_field(ui, draft, "output", "File name template", "Template for saved file names.", 260.0);
                toggle_field(ui, draft, "organize_by_artist", "Organize by artist", "Put songs in artist folders.");
                toggle_field(ui, draft, "organize_by_album", "Organize by album", "Put songs in album folders.");
                toggle_field(ui, draft, "match_folder_case", "Match folder case", "Match the case of existing artist and album folders.");
                toggle_field(ui, draft, "overwrite_existing_files", "Overwrite existing files", "Replace files that already exist.");
                toggle_field(ui, draft, "overwrite_keep_better", "Keep the better file", "Do not replace a file with a lower quality one.");
                option_field(ui, draft, "format", "Audio format", "Format for new downloads.", &["mp3", "flac", "ogg", "opus", "m4a", "original"]);
                option_field(ui, draft, "bitrate", "Bitrate", "Bitrate for lossy formats.", &["128", "192", "256", "320"]);
                multi_field(ui, draft, "avoid_formats", "Avoid formats", "Formats a download never brings into the library.", &["mp3", "flac", "ogg", "opus", "m4a", "wav"]);
                toggle_field(ui, draft, "keep_youtube_original", "Keep YouTube original", "Copy YouTube's own audio stream without converting.");
                toggle_field(ui, draft, "verify_downloaded_audio", "Verify downloaded audio", "Decode each new download once and replace a damaged source.");
                toggle_field(ui, draft, "cover_largest", "Largest cover", "Ask each source for covers and embed the largest.");
                number_field(ui, draft, "cover_resolution", "Cover resolution (px)", "Size of saved cover art (300 to 3000).", 300, 3000);
                number_field(ui, draft, "cover_min_resolution", "Smallest acceptable cover (px)", "Look for a larger cover below this size. 0 is off.", 0, 3000);
                toggle_field(ui, draft, "download_cover_art", "Download cover art", "Save cover art with downloads.");
                toggle_field(ui, draft, "generate_m3u", "Generate M3U playlists", "Write an M3U file for playlist downloads.");
                toggle_field(ui, draft, "download_cover_art_playlists", "Playlist cover art", "Save cover art for playlists.");
                toggle_field(ui, draft, "download_cover_art_artist", "Artist images", "Save artist photos and banners.");
                toggle_field(ui, draft, "download_cover_art_artist_banner", "Artist banners", "Save artist banner images too.");
                toggle_field(ui, draft, "artist_watch_deezer", "Artist Watch: Deezer", "Read Deezer's artist discography for watched artists.");
                toggle_field(ui, draft, "artist_watch_musicbrainz", "Artist Watch: MusicBrainz", "Read MusicBrainz release groups for watched artists.");
                multi_field(ui, draft, "artist_watch_musicbrainz_kinds", "MusicBrainz release kinds", "Extra release types to include.", &["mixtape", "soundtrack", "album", "single", "ep"]);
                toggle_field(ui, draft, "artist_watch_complete_albums", "Complete albums", "Give every release its own copy of shared songs.");
            });
            group(ui, "Music videos", "Save a music video next to a song.", |ui| {
                toggle_field(ui, draft, "download_music_videos", "Download music videos", "Save each downloaded song's music video next to it.");
                text_field(ui, draft, "music_video_name", "Music video name", "Template for the video file name.", 240.0);
                option_field(ui, draft, "music_video_format", "Music video format", "Container for music videos.", &["mp4", "mkv", "webm"]);
                option_field(ui, draft, "music_video_quality", "Music video quality", "Largest height for music videos.", &["720", "1080", "1440", "2160", "best"]);
                option_field(ui, draft, "music_video_shared", "Shared video", "Same video for several songs: link one file or download each.", &["link", "download"]);
                toggle_field(ui, draft, "music_video_lyric_videos", "Lyric videos", "Let a lyric video stand in for a missing music video.");
                path_list(ui, draft, &["music_video_artists"], "Music video artists", "Comma-separated artist names. Empty means every artist.");
            });
            group(ui, "Lyrics & tags", "Lyrics files, identifiers and audio checks.", |ui| {
                toggle_field(ui, draft, "download_lyrics", "Download lyrics", "Save lyrics with downloads.");
                toggle_field(ui, draft, "lyrics_synced_only", "Synced lyrics only", "Plain lyrics count as not found.");
                toggle_field(ui, draft, "lyrics_lrc_beside", "LRC beside the song", "Write the .lrc file next to the audio file.");
                text_field(ui, draft, "lyrics_lrc_dir", "Lyrics folder", "Where .lrc files go when not beside the song.", 240.0);
                multi_field(ui, draft, "lyrics_providers", "Lyrics sources", "Which lyric providers to try.", &["lrclib", "genius", "musixmatch", "azlyrics"]);
                toggle_field(ui, draft, "write_isrc", "Write ISRC", "Save each recording's ISRC code.");
                toggle_field(ui, draft, "write_replaygain", "Write ReplayGain", "Measure each download and write track gain tags.");
                toggle_field(ui, draft, "acoustid_enabled", "AcoustID", "Identify songs by their sound (set the key in the server settings).");
            });
            group(ui, "Audio sources", "Providers and optional integrations.", |ui| {
                multi_field(ui, draft, "audio_providers", "Audio sources", "Pick the sources to use.", &["youtube", "youtube-music", "soundcloud", "slskd", "deemix"]);
                toggle_field(ui, draft, "subsonic_enabled", "Subsonic API", "Let Subsonic apps use this server.");
                toggle_field(ui, draft, "subsonic_online_search", "Subsonic online search", "Also list songs not downloaded yet.");
                toggle_field(ui, draft, "aurral_enabled", "Aurral", "Let Aurral use Downtify as a download source.");
            });
            group(ui, "slskd", "Soulseek through slskd.", |ui| {
                path_toggle(ui, draft, &["slskd", "enabled"], false, "Enable slskd", "Use slskd as an audio source.");
                path_text(ui, draft, &["slskd", "base_url"], "", "slskd URL", "For example http://slskd:5030", false, 240.0);
                path_text(ui, draft, &["slskd", "api_key"], "", "slskd API key", "", true, 240.0);
                path_text(ui, draft, &["slskd", "download_dir"], "/downloads", "slskd downloads folder", "", false, 220.0);
                path_text(ui, draft, &["slskd", "source_dir"], "/slskd", "slskd source folder", "", false, 220.0);
                path_toggle(ui, draft, &["slskd", "leave_in_place"], true, "Leave files in place", "Read files from slskd's folder without moving them.");
                path_toggle(ui, draft, &["slskd", "keep_file_cover"], false, "Keep the file's cover", "Keep the cover an slskd file came with when it is larger.");
                path_number(ui, draft, &["slskd", "timeout_seconds"], 20, "Timeout", "Seconds for one slskd call.", 1, 3600);
                path_number(ui, draft, &["slskd", "search_retries"], 5, "Search retries", "", 0, 100);
                path_number(ui, draft, &["slskd", "search_poll_seconds"], 15, "Search poll", "Seconds between search checks.", 1, 3600);
                path_number(ui, draft, &["slskd", "download_attempts"], 5, "Download attempts", "", 1, 100);
                path_number(ui, draft, &["slskd", "outage_pause_after"], 25, "Outage pause", "Pause the queue after this many failed searches. 0 is never.", 0, 1000);
                path_number(ui, draft, &["slskd", "poll_interval_seconds"], 5, "Download poll", "Seconds between download checks.", 1, 3600);
                path_number(ui, draft, &["slskd", "poll_max_attempts"], 60, "Poll attempts", "", 1, 1000);
                path_number(ui, draft, &["slskd", "download_timeout_seconds"], 600, "Download timeout", "", 30, 7200);
                path_number(ui, draft, &["slskd", "queued_timeout_seconds"], 180, "Queued timeout", "", 10, 7200);
                path_number(ui, draft, &["slskd", "duration_tolerance_seconds"], 10, "Duration tolerance (seconds)", "", 0, 600);
                path_number(ui, draft, &["slskd", "duration_tolerance_percent"], 15, "Duration tolerance (%)", "", 0, 100);
                path_number(ui, draft, &["slskd", "mix_duration_tolerance_percent"], 50, "Mix tolerance (%)", "", 0, 100);
                path_multi(ui, draft, &["slskd", "extensions"], "File extensions", "Extensions to accept from slskd.", &["mp3", "flac", "m4a", "ogg", "opus", "wav"]);
                path_toggle(ui, draft, &["slskd", "strict_format_priority"], false, "Strict format priority", "Keep the format order strict.");
                path_toggle(ui, draft, &["slskd", "extensions_whitelist"], false, "Only these extensions", "Accept only the listed extensions.");
                path_number(ui, draft, &["slskd", "min_bitrate"], 256, "Minimum bitrate", "", 0, 2000);
                path_toggle(ui, draft, &["slskd", "advanced"], false, "Advanced quality options", "Use the fine-tuned quality settings below.");
                path_text(ui, draft, &["slskd", "unknown_bitrate"], "auto", "Unknown bitrate", "How to treat files with no usable bitrate.", false, 160.0);
                path_number(ui, draft, &["slskd", "max_bitrate"], 0, "Maximum bitrate", "0 is no limit.", 0, 2000);
                path_toggle(ui, draft, &["slskd", "prefer_bitrate"], false, "Prefer bitrate", "Prefer a higher bitrate over a better format.");
                path_toggle(ui, draft, &["slskd", "ladder", "prefer_bitrate"], false, "Ladder: prefer bitrate", "");
                path_toggle(ui, draft, &["slskd", "ladder", "search_harder"], true, "Ladder: search harder", "Keep looking after the harder line.");
                path_number(ui, draft, &["slskd", "ladder", "harder_timeout_seconds"], 300, "Ladder: harder timeout", "", 30, 3600);
                path_number(ui, draft, &["slskd", "ladder", "backup_timeout_seconds"], 180, "Ladder: backup timeout", "", 30, 3600);
                path_option(ui, draft, &["slskd", "ladder", "order"], "quality", "Ladder: order", "Walk the bands by quality or the formats in order.", &["quality", "format"]);
                path_option(ui, draft, &["slskd", "ladder", "harder_after"], "mid", "Ladder: harder after", "Start the last-resort step after this band.", &["lossless", "high", "mid", "low", "poor", "trash", "unknown"]);
                path_option(ui, draft, &["slskd", "ladder", "youtube_after"], "low", "Ladder: YouTube after", "Try YouTube after this band.", &["lossless", "high", "mid", "low", "poor", "trash", "unknown"]);
                path_multi(ui, draft, &["slskd", "ladder", "formats"], "Ladder: formats", "", &["mp3", "flac", "wav", "aiff", "ape", "wv", "m4a", "ogg", "opus"]);
                path_toggle(ui, draft, &["slskd", "ladder", "bands", "lossless"], false, "Band: lossless", "");
                path_toggle(ui, draft, &["slskd", "ladder", "bands", "high"], true, "Band: high", "");
                path_toggle(ui, draft, &["slskd", "ladder", "bands", "mid"], true, "Band: mid", "");
                path_toggle(ui, draft, &["slskd", "ladder", "bands", "low"], true, "Band: low", "");
                path_toggle(ui, draft, &["slskd", "ladder", "bands", "poor"], true, "Band: poor", "");
                path_toggle(ui, draft, &["slskd", "ladder", "bands", "trash"], false, "Band: trash", "");
                path_toggle(ui, draft, &["slskd", "ladder", "bands", "unknown"], false, "Band: unknown", "");
            });
            group(ui, "Deemix", "Deezer downloads through Deemix.", |ui| {
                path_toggle(ui, draft, &["deemix", "enabled"], false, "Enable Deemix", "Use Deemix as an audio source.");
                path_text(ui, draft, &["deemix", "base_url"], "", "Deemix URL", "For example http://deemix:6595", false, 240.0);
                path_text(ui, draft, &["deemix", "remote_dir"], "/downloads", "Deemix downloads folder", "", false, 220.0);
                path_text(ui, draft, &["deemix", "source_dir"], "/deemix", "Deemix local folder", "", false, 220.0);
                path_option(ui, draft, &["deemix", "bitrate"], "3", "Deemix quality", "", &["1", "3", "9"]);
                path_number(ui, draft, &["deemix", "download_timeout_seconds"], 600, "Deemix timeout", "", 30, 3600);
            });
            group(ui, "Navidrome", "Navidrome (Subsonic API) playlist sync.", |ui| {
                path_toggle(ui, draft, &["navidrome", "enabled"], false, "Enable Navidrome", "Send downloaded playlists and songs to Navidrome.");
                path_text(ui, draft, &["navidrome", "url"], "", "Navidrome URL", "For example http://navidrome:4533", false, 240.0);
                path_text(ui, draft, &["navidrome", "username"], "", "Navidrome user", "", false, 200.0);
                path_text(ui, draft, &["navidrome", "password"], "", "Navidrome password", "", true, 200.0);
                path_text(ui, draft, &["navidrome", "admin_username"], "", "Navidrome admin user", "", false, 200.0);
                path_text(ui, draft, &["navidrome", "admin_password"], "", "Navidrome admin password", "", true, 200.0);
                toggle_field(ui, draft, "sync_navidrome", "Sync Navidrome", "Send downloaded songs to Navidrome.");
                path_toggle(ui, draft, &["navidrome", "public_playlist"], false, "Public playlists", "Make synced Navidrome playlists public.");
                path_toggle(ui, draft, &["navidrome", "m3u_import"], false, "M3U import", "Let Navidrome build playlists from M3U files.");
                path_toggle(ui, draft, &["navidrome", "scan_after_download"], true, "Scan after download", "Ask Navidrome to scan after a download.");
                path_toggle(ui, draft, &["navidrome", "scan_full"], false, "Full scan", "Run a full Navidrome scan.");
                path_toggle(ui, draft, &["navidrome", "scan_when_idle"], false, "Scan when idle", "Hold scans while a Navidrome client is playing.");
                path_number(ui, draft, &["navidrome", "scan_wait_seconds"], 120, "Scan wait (seconds)", "", 0, 3600);
                path_number(ui, draft, &["navidrome", "scan_poll_seconds"], 5, "Scan poll (seconds)", "", 1, 3600);
                path_number(ui, draft, &["navidrome", "scan_retry_seconds"], 15, "Scan retry (seconds)", "", 1, 3600);
                path_text(ui, draft, &["navidrome", "client_name"], "Downtify", "Client name", "", false, 180.0);
                path_text(ui, draft, &["navidrome", "api_version"], "1.16.1", "API version", "", false, 140.0);
                toggle_field(ui, draft, "discover_navidrome_plays", "Discover Navidrome plays", "Use Navidrome play counts for Discover.");
                path_option(ui, draft, &["navidrome_ratings", "repeat"], "off", "Rating run repeat", "How often to rate Navidrome songs from Deezer popularity.", &["off", "daily", "weekly", "monthly"]);
                path_option(ui, draft, &["navidrome_ratings", "grading"], "absolute", "Rating scale", "", &["absolute", "artist", "album"]);
                path_toggle(ui, draft, &["navidrome_ratings", "skip_rated"], true, "Skip rated songs", "Do not rate songs that already have stars.");
                path_toggle(ui, draft, &["navidrome_ratings", "skip_starred"], false, "Skip starred songs", "Keep songs you starred yourself.");
            });
            group(ui, "Library upgrade", "Defaults for the Library upgrade scan.", |ui| {
                path_number(ui, draft, &["library_upgrade", "artwork_min_px"], 1000, "Artwork minimum (px)", "", 0, 4000);
                path_text(ui, draft, &["library_upgrade", "artwork_source"], "", "Artwork source", "", false, 200.0);
                path_number(ui, draft, &["library_upgrade", "recheck_days"], 30, "Recheck days", "", 0, 3650);
            });
        }

        // users (admin endpoint)
        let users = app.server_settings.users.clone();
        group(ui, "Users", "All accounts on this server (GET /api/users).", |ui| {
            if app.server_settings.users_loading && users.is_null() {
                egui::Frame::new().inner_margin(Margin::symmetric(20, 13)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Loading users…").size(13.0).color(t::muted()));
                    });
                });
            } else if let Some(err) = app.server_settings.users_error.clone() {
                egui::Frame::new().inner_margin(Margin::symmetric(20, 13)).show(ui, |ui| {
                    ui.label(RichText::new(err).size(13.0).color(t::danger()));
                    ui.label(RichText::new("Sign in with your server account to list users.").size(12.5).color(t::muted()));
                });
            } else if let Some(arr) = users.as_array() {
                for u in arr {
                    let name = u.get("username").and_then(|v| v.as_str()).unwrap_or("User");
                    let role = u.get("role").and_then(|v| v.as_str()).unwrap_or("user");
                    let devices = u.get("devices").and_then(|v| v.as_i64()).unwrap_or(0);
                    setting_row(ui, &format!("{name} · {}", role_label(role)), &format!("{devices} paired app(s)"), |ui| {
                        let _ = ui;
                    });
                }
            }
            egui::Frame::new().inner_margin(Margin::symmetric(20, 12)).show(ui, |ui| {
                if ui.add(MaterialButton::outlined("Reload users")).clicked() {
                    app.load_users(ui.ctx());
                }
            });
        });

        // Save bar at the bottom too
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if dirty { "You have unsaved server changes." } else { "All changes saved." })
                    .size(13.0)
                    .color(if dirty { t::accent() } else { t::muted() }),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(!app.server_settings.save_busy && dirty, MaterialButton::filled("Save changes")).clicked() {
                    save_clicked = true;
                }
                if ui.add_enabled(dirty && !app.server_settings.save_busy, MaterialButton::text("Discard")).clicked() {
                    discard_clicked = true;
                }
            });
        });
        if save_clicked {
            app.save_server_settings(ui.ctx());
        }
        if discard_clicked {
            app.server_settings.draft = app.server_settings.data.clone();
        }
        let _ = (save_clicked, discard_clicked);
    }
}

// ---------- About ----------

fn about_content(app: &mut App, ui: &mut Ui) {
    ui.label(RichText::new("About Downtify").font(crate::theme::display(28.0)).color(t::text()));
    ui.label(RichText::new(format!("Desktop edition · version {}", crate::update::CURRENT_VERSION)).size(13.0).color(t::muted()));
    ui.add_space(10.0);

    group(ui, "This app", "A native desktop client for your self-hosted Downtify music server.", |ui| {
        egui::Frame::new().inner_margin(Margin::symmetric(20, 14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("It uses the egui-material3 crate for the Material Design 3 theme and components, with Downtify's brand colours.").size(13.0).color(t::text2()));
            ui.label(RichText::new("Streams play through the built-in player with ffplay (FFmpeg). The server sends original files or transcodes on request.").size(13.0).color(t::text2()));
            ui.add_space(6.0);
            ui.label(RichText::new("License: GPL-3.0").size(13.0).strong().color(t::text()));
            ui.label(RichText::new("Follows the Downtify look, with inspiration from the Downtify Android app and PixelPlayer.").size(13.0).color(t::muted()));
            ui.add_space(8.0);
            ui.hyperlink_to("Source on GitHub", format!("https://github.com/{}", crate::update::REPO));
            ui.hyperlink_to("Documentation", "https://downtify.henriquesebastiao.com/");
        });
    });

    if let Some(info) = app.server_info.clone() {
        group(ui, "Paired server", "From GET /api/server/info.", |ui| {
            setting_row(ui, "Name", "", |ui| {
                ui.label(RichText::new(if info.name.is_empty() { "Downtify" } else { &info.name }).strong());
            });
            setting_row(ui, "Product", "", |ui| {
                ui.label(RichText::new(&info.product).size(13.0).color(t::text2()));
            });
            setting_row(ui, "Version", "", |ui| {
                ui.label(RichText::new(&info.version).size(13.0).color(t::text2()));
            });
            setting_row(ui, "API version", "", |ui| {
                ui.label(RichText::new(format!("{}", info.api_version)).size(13.0).color(t::text2()));
            });
            setting_row(ui, "Server ID", "", |ui| {
                ui.label(RichText::new(&info.server_id).size(13.0).color(t::text2()));
            });
        });
    }

}

// Keep the state types used so future edits can find them here.
#[allow(dead_code)]
fn _state_types(_: &AccountState, _: &ServerSettingsState) {}
