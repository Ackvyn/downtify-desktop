//! Settings and About, in the web SettingsView style: a section nav on the left
//! and cards with web-style rows on the right. Client-only settings live on
//! their own Desktop page. Normal account and admin server endpoints from the
//! web UI are wired in here too.

use crate::app::{AccountState, App, ReleaseHistoryState, ServerSettingsState, SettingsSection, UpdateStatus};
use crate::model::*;
use crate::store::{LibrarySort, ThemeMode};
use crate::theme::web as t;
use crate::ui::icons::{icon, paint_icon};
use crate::ui::m3;
use crate::ui::web_widgets::{MaterialButton, MaterialChip, MaterialIconButton};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, Ui};
use egui_material3::tokens::ColorRole;
use serde_json::{json, Value};

// ---------- small web-style widgets ----------

fn divider(ui: &mut Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, t::line());
}

fn web_switch(ui: &mut Ui, on: &mut bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(38.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let track = if *on { t::accent() } else { t::raised() };
    ui.painter().rect_filled(rect, CornerRadius::same(11), track);
    if !*on {
        ui.painter().rect_stroke(rect, CornerRadius::same(11), Stroke::new(1.0, t::line3()), egui::StrokeKind::Inside);
    }
    let cx = if *on { rect.right() - 11.0 } else { rect.left() + 11.0 };
    ui.painter().circle_filled(egui::pos2(cx, rect.center().y), 8.0, Color32::WHITE);
    resp.clicked()
}

fn group(ui: &mut Ui, title: &str, desc: &str, add: impl FnOnce(&mut Ui)) {
    if !title.is_empty() {
        ui.label(RichText::new(title).font(crate::theme::display_semibold(16.0)).color(t::text()));
    }
    if !desc.is_empty() {
        ui.label(RichText::new(desc).size(13.0).color(t::muted()));
    }
    if !title.is_empty() || !desc.is_empty() {
        ui.add_space(6.0);
    }
    let w = ui.available_width();
    ui.set_width(w);
    egui::Frame::new()
        .fill(t::surface())
        .stroke(Stroke::new(1.0, t::line2()))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(0, 0))
        .show(ui, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
    ui.add_space(18.0);
}

fn setting_row(ui: &mut Ui, label: &str, desc: &str, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .inner_margin(Margin::symmetric(20, 13))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let total = ui.available_width();
                let left_w = (total - 250.0).max(110.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(left_w);
                        ui.label(RichText::new(label).font(crate::theme::semibold(14.0)).color(t::text()));
                        if !desc.is_empty() {
                            ui.add_space(1.0);
                            ui.label(RichText::new(desc).size(13.0).color(t::muted()));
                        }
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| add(ui));
            });
            divider(ui);
        });
}

fn stacked_row(ui: &mut Ui, label: &str, desc: &str, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .inner_margin(Margin::symmetric(20, 13))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(label).font(crate::theme::semibold(14.0)).color(t::text()));
            if !desc.is_empty() {
                ui.add_space(1.0);
                ui.label(RichText::new(desc).size(13.0).color(t::muted()));
            }
            ui.add_space(8.0);
            add(ui);
            ui.add_space(2.0);
            divider(ui);
        });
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

fn chip_row<T: PartialEq + Copy>(ui: &mut Ui, current: T, options: &[(T, &str)]) -> Option<T> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().item_spacing.y = 6.0;
        for (value, label) in options {
            let mut sel = current == *value;
            if MaterialChip::filter(*label, &mut sel).show(ui).clicked() && current != *value {
                picked = Some(*value);
            }
        }
    });
    picked
}

fn text_input(ui: &mut Ui, value: &mut String, hint: &str, password: bool, width: f32) -> bool {
    let resp = ui.add_sized(
        [width, 38.0],
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .password(password)
            .margin(Margin::symmetric(10, 8))
            .text_color(t::text())
            .desired_width(width),
    );
    resp.changed()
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
    ui.painter().circle_filled(rect.center(), size / 2.0, Color32::from_rgba_unmultiplied(26, 208, 92, 36));
    let initial = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into());
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initial,
        crate::theme::semibold(size * 0.4),
        t::accent(),
    );
}

fn role_label(role: &str) -> &'static str {
    if role == "admin" { "Admin" } else { "User" }
}

fn nav_item(ui: &mut Ui, active: bool, icon_name: &str, label: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(10), t::surface2());
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(10), Color32::from_rgba_unmultiplied(255, 255, 255, 8));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let icon_color = if active { t::accent() } else { t::muted() };
    let text_color = if active { t::text() } else { t::muted() };
    let icon_rect = egui::Rect::from_min_size(rect.min + egui::vec2(12.0, 11.0), egui::vec2(18.0, 18.0));
    paint_icon(ui, icon_rect, icon_name, icon_color);
    ui.painter().text(
        egui::pos2(rect.left() + 40.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        if active { crate::theme::semibold(14.0) } else { crate::theme::medium(14.0) },
        text_color,
    );
    resp.clicked()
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
    if app.account.role == "admin" && app.settings_section == SettingsSection::Server {
        app.ensure_server_settings(&ctx);
    }

    ui.label(RichText::new("Settings").font(crate::theme::display(32.0)).color(t::text()));
    ui.label(
        RichText::new("Your account, the desktop client, and (for admins) the server.")
            .size(13.0)
            .color(m3(&ctx, ColorRole::OnSurfaceVariant)),
    );
    ui.add_space(14.0);

    let avail_h = ui.available_height();
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(210.0, avail_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.set_width(210.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                let sections: Vec<(SettingsSection, &str, &str)> = vec![
                    (SettingsSection::General, "sliders", "General"),
                    (SettingsSection::Desktop, "monitor", "Desktop"),
                    (SettingsSection::Account, "devices", "Account"),
                    (SettingsSection::Server, "shield", "Server"),
                    (SettingsSection::Developer, "server", "Developer"),
                    (SettingsSection::Updates, "download", "Updates"),
                    (SettingsSection::About, "info", "About"),
                ];
                for (section, icon_name, label) in sections {
                    if section == SettingsSection::Server && app.account.role != "admin" {
                        continue;
                    }
                    if nav_item(ui, app.settings_section == section, icon_name, label) {
                        app.settings_section = section;
                    }
                }
            },
        );
        ui.add_space(26.0);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), avail_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .id_salt("settings-content")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 4.0;
                        match app.settings_section {
                            SettingsSection::General => general(app, ui),
                            SettingsSection::Desktop => desktop(app, ui),
                            SettingsSection::Account => account(app, ui),
                            SettingsSection::Server => server(app, ui),
                            SettingsSection::Developer => developer(app, ui),
                            SettingsSection::Updates => updates(app, ui),
                            SettingsSection::About => about_content(app, ui),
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
    ui.label(RichText::new("UPDATES").size(10.5).strong().color(t::faint()));
    ui.add_space(6.0);

    let status = app.update.status.clone();
    let mut check = false;
    let mut open_update = false;
    let mut restart = false;
    let mut open_history = false;

    group(
        ui,
        "App updates",
        &format!(
            "Current version: v{}. Updates come from GitHub Releases. Automatic install works in the Linux AppImage build.",
            crate::update::CURRENT_VERSION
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
                    stacked_row(ui, &title, "The checksum is checked before the AppImage is replaced.", |ui| {
                        progress_bar(ui, if *progress >= 0.0 { *progress } else { 0.35 });
                    });
                }
                UpdateStatus::Installed(release) => {
                    setting_row(
                        ui,
                        &format!("Update installed (v{})", release.version),
                        "Restart Downtify to use the new version.",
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
                    if let Some(asset) = release.appimage_asset() {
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
                    if crate::update::running_appimage().is_some() {
                        ui.label(
                            RichText::new("The AppImage downloads, checks its checksum, and replaces itself. Restart after it finishes.")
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
                            RichText::new("Automatic install works in the Linux AppImage build. Use the release page for other builds.")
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
                        RichText::new("The checksum is checked before the AppImage is replaced.")
                            .size(12.5)
                            .color(t::muted()),
                    );
                }
                UpdateStatus::Installed(release) => {
                    ui.label(
                        RichText::new(format!("v{} is installed. Restart Downtify to use the new version.", release.version))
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

    group(ui, "Account", "Who is signed in on this computer.", |ui| {
        egui::Frame::new()
            .inner_margin(Margin::symmetric(20, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    avatar(ui, if username.is_empty() { "?" } else { &username }, 44.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(if username.is_empty() { "Paired device" } else { &username })
                                .font(crate::theme::semibold(14.0))
                                .color(t::text()),
                        );
                        ui.label(
                            RichText::new(format!("{} · {}", role_label(&role), if server_name.is_empty() { "Server" } else { &server_name }))
                                .size(12.0)
                                .color(t::muted()),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(MaterialButton::text("Sign out").leading_icon("log-out")).clicked() {
                            app.sign_out(ui.ctx());
                        }
                    });
                });
                if app.account.default_password {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("This account still uses the default password. Change it on the web page.")
                            .size(12.5)
                            .color(Color32::from_rgb(0xE8, 0xB9, 0x5A)),
                    );
                }
                divider(ui);
                storage_row(app, ui);
            });
    });

    ui.label(RichText::new("PLAYER & LIBRARY").size(10.5).strong().color(t::faint()));
    ui.add_space(6.0);
    group(ui, "Your preferences", "These apply on this computer at once and are saved to your account when the server allows it.", |ui| {
        pref_toggle(app, ui, "Show lyrics", "Show the lyrics tab in Now Playing.", Pref::ShowLyrics);
        pref_toggle(app, ui, "Play videos", "Play a music video when the server has one.", Pref::PlayVideos);
        pref_toggle(app, ui, "Normalize playback volume", "Play every song at a steady loudness.", Pref::Normalize);
        pref_toggle(app, ui, "Albums in search", "Also search the server for albums.", Pref::SearchAlbums);
        pref_toggle(app, ui, "Public playlists", "Show other people's public playlists in lists.", Pref::PublicPlaylists);
    });

    if app.account.role == "admin" {
        notice(
            ui,
            "Server settings are on the Server page. Only a signed-in web browser can change them.",
            true,
        );
    } else {
        ui.label(
            RichText::new("Server settings (downloads, sources, Navidrome) are for the server admin on the web page.")
                .size(12.0)
                .color(t::faint()),
        );
    }
}

#[derive(Clone, Copy)]
enum Pref {
    ShowLyrics,
    PlayVideos,
    Normalize,
    SearchAlbums,
    PublicPlaylists,
}

fn pref_toggle(app: &mut App, ui: &mut Ui, label: &str, desc: &str, which: Pref) {
    let mut on = match which {
        Pref::ShowLyrics => app.store.settings.show_lyrics,
        Pref::PlayVideos => app.store.settings.play_videos,
        Pref::Normalize => app.store.settings.normalize_volume,
        Pref::SearchAlbums => app.store.settings.search_albums,
        Pref::PublicPlaylists => app.store.settings.show_public_playlists,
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
            Pref::PlayVideos => app.store.settings.play_videos = on,
            Pref::Normalize => app.store.settings.normalize_volume = on,
            Pref::SearchAlbums => app.store.settings.search_albums = on,
            Pref::PublicPlaylists => app.store.settings.show_public_playlists = on,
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
    ui.label(RichText::new("DESKTOP CLIENT").size(10.5).strong().color(t::faint()));
    ui.add_space(6.0);

    group(ui, "Appearance", "Only this computer. The shared file keeps the choice for the app.", |ui| {
        stacked_row(ui, "Theme", "Dark, light, or follow the system.", |ui| {
            if let Some(mode) = chip_row(
                ui,
                app.store.settings.theme,
                &[(ThemeMode::System, "System"), (ThemeMode::Dark, "Dark"), (ThemeMode::Light, "Light")],
            ) {
                app.store.settings.theme = mode;
                app.applied_theme = None;
                app.save();
            }
        });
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
            if let Some(font) = chip_row(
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

    group(ui, "Playback", "Streaming, volume and background preload on this computer.", |ui| {
        let wifi = StreamQuality::decode(&app.store.settings.wifi_quality).unwrap_or(StreamQuality::ORIGINAL);
        stacked_row(ui, "Stream quality (Wi-Fi / unmetered)", "The server falls back to the original file when it cannot transcode.", |ui| {
            if let Some(format) = chip_row(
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
                if let Some(b) = chip_row(
                    ui,
                    wifi.bitrate,
                    &[(96, "96"), (128, "128"), (160, "160"), (192, "192"), (256, "256"), (320, "320")],
                ) {
                    app.store.settings.wifi_quality = format!("{}/{}", wifi.format.wire_name(), b);
                    app.save();
                }
            }
        });
        let mobile = StreamQuality::decode(&app.store.settings.mobile_quality).unwrap_or(StreamQuality::MOBILE_DEFAULT);
        setting_row(ui, "Mobile-data quality", "Used by phones; kept in sync in the settings file.", |ui| {
            ui.label(RichText::new(mobile.label()).size(13.0).color(t::muted()));
        });
        let mut volume = app.player.volume;
        let mut volume_changed = false;
        let mut volume_committed = false;
        stacked_row(ui, "Volume", &format!("{:.0}%", volume * 100.0), |ui| {
            let resp = ui.add(egui_material3::MaterialSlider::new(&mut volume, 0.0..=1.0).width(260.0));
            if resp.changed() {
                volume_changed = true;
                if resp.drag_stopped() || !resp.dragged() {
                    volume_committed = true;
                }
            } else if resp.drag_stopped() {
                volume_committed = true;
            }
        });
        if volume_changed || volume_committed {
            app.player.volume = volume;
            app.save();
            if volume_committed {
                // Apply the new level to the stream that is playing now.
                app.audio.stop();
                if app.player.playing {
                    app.player.audio_token = app.player.audio_token.wrapping_add(1);
                }
            }
        }
        stacked_row(ui, "Songs to preload", "Upcoming songs are fetched in the background so they start quickly, including YouTube streams.", |ui| {
            if let Some(n) = chip_row(
                ui,
                app.store.settings.preload_songs,
                &[(0u32, "Off"), (1, "1"), (2, "2"), (3, "3"), (5, "5"), (10, "10")],
            ) {
                app.store.settings.preload_songs = n.clamp(0, 20);
                app.save();
            }
        });
        let mut normalize = app.store.settings.normalize_volume;
        let mut norm_changed = false;
        setting_row(ui, "Loudness normalization", "Play every song at a steady loudness. The level is shared with the phone apps.", |ui| {
            if web_switch(ui, &mut normalize) {
                norm_changed = true;
            }
        });
        if norm_changed {
            app.store.settings.normalize_volume = normalize;
            app.save();
        }
        if app.store.settings.normalize_volume {
            stacked_row(ui, "Normalization level", "Desktop audio currently plays at unity gain.", |ui| {
                if let Some(level) = chip_row(
                    ui,
                    app.store.settings.normalization_level,
                    &[
                        (NormalizationLevel::Normal, "Normal"),
                        (NormalizationLevel::Louder, "Louder"),
                        (NormalizationLevel::Maximum, "Maximum"),
                    ],
                ) {
                    app.store.settings.normalization_level = level;
                    app.save();
                }
            });
        }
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
            if let Some(sort) = chip_row(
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
        "Songs downloaded to this computer and local-only songs. If the folder is empty or missing, local downloads stay off.",
        |ui| {
            stacked_row(
                ui,
                "Folder",
                &folder_desc,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.spacing_mut().item_spacing.y = 6.0;
                        text_input(ui, &mut folder_text, "Music folder path", false, 300.0);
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
            setting_row(ui, "Local files", "Matched songs play from disk instead of streaming. Unmatched files show as Local only.", |ui| {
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
            setting_row(ui, "Cache limit (MB)", "Old covers and stream files are removed after this limit. The library list always stays.", |ui| {
                if ui.add(egui::DragValue::new(&mut limit).range(64..=65536).speed(128)).changed() {
                    limit_changed = true;
                }
                ui.label(RichText::new("MB").size(12.0).color(t::muted()));
            });
            setting_row(ui, "Streamed songs in cache", "How many streamed YouTube songs and their details stay cached. The oldest songs are removed after this number.", |ui| {
                if ui.add(egui::DragValue::new(&mut stream_songs).range(1..=2000).speed(1)).changed() {
                    stream_songs_changed = true;
                }
                ui.label(RichText::new("songs").size(12.0).color(t::muted()));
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
}

// ---------- Developer (client test switches) ----------

fn developer(app: &mut App, ui: &mut Ui) {
    ui.label(RichText::new("Developer").font(crate::theme::display(20.0)).color(t::text()));
    ui.label(
        RichText::new("Test switches for the desktop client. These are saved on this computer.")
            .size(13.0)
            .color(t::muted()),
    );
    ui.add_space(10.0);
    let simulated = app.store.settings.simulate_server_down;
    if simulated {
        notice(ui, "Server down mode is on. Sync and server cover requests are blocked until you turn this off.", false);
        ui.add_space(8.0);
    }
    group(
        ui,
        "Server test",
        "Pretend the server cannot be reached without changing the saved library.",
        |ui| {
            let mut simulate = app.store.settings.simulate_server_down;
            setting_row(ui, "Simulate server down", "Block sync and server requests, and show saved data in local-only mode. Offline YouTube playback still works.", |ui| {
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
        },
    );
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
                ui.horizontal(|ui| {
                    avatar(ui, if username.is_empty() { "?" } else { &username }, 44.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(if username.is_empty() { "Paired device" } else { &username }).font(crate::theme::semibold(14.0)).color(t::text()));
                        ui.label(RichText::new(format!("{} · {}", role_label(&role), if server.is_empty() { "Server" } else { &server })).size(12.0).color(t::muted()));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(MaterialButton::outlined("Sync now")).clicked() {
                            app.start_sync(ui.ctx(), true);
                        }
                        if ui.add(MaterialButton::filled("Sign out")).clicked() {
                            app.sign_out(ui.ctx());
                        }
                    });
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
        storage_row(app, ui);
        divider(ui);
    });

    // Username
    let mut name = mem_string(ui, "settings-username", || username.clone());
    let before = name.clone();
    let mut save_name = false;
    stacked_row(ui, "Username", "Change the name you sign in with. The server only allows this from a signed-in web browser.", |ui| {
        ui.horizontal(|ui| {
            text_input(ui, &mut name, "Username", false, 240.0);
            if ui.add_enabled(!app.account.busy && !name.trim().is_empty() && name.trim() != username, MaterialButton::filled("Save")).clicked() {
                save_name = true;
            }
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
    stacked_row(ui, "Password", &format!("Use at least {} characters. Other browsers and apps stay signed in.", min_len), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.spacing_mut().item_spacing.y = 6.0;
            text_input(ui, &mut current, "Current password", true, 170.0);
            text_input(ui, &mut new_pw, "New password", true, 170.0);
            text_input(ui, &mut confirm, "Confirm new password", true, 170.0);
            if ui.add_enabled(!app.account.busy && !current.is_empty() && !new_pw.is_empty() && !confirm.is_empty(), MaterialButton::filled("Save")).clicked() {
                save_pw = true;
            }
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

    // Devices
    let devices = app.account.devices.clone();
    group(ui, "Paired apps", "Apps signed in to your account. The server only lists these from a signed-in web browser.", |ui| {
        if let Some(arr) = devices.as_array() {
            if arr.is_empty() {
                egui::Frame::new().inner_margin(Margin::symmetric(20, 13)).show(ui, |ui| {
                    ui.label(RichText::new("No paired apps.").size(13.0).color(t::muted()));
                });
            } else {
                for d in arr {
                    let name = d.get("name").and_then(|v| v.as_str()).unwrap_or("App");
                    let platform = d.get("platform").and_then(|v| v.as_str()).unwrap_or("");
                    let last = d.get("last_seen_at").and_then(|v| v.as_str()).unwrap_or("");
                    let revoked = d.get("revoked_at").map(|v| !v.is_null()).unwrap_or(false);
                    setting_row(ui, name, &[platform, if revoked { "Revoked" } else { last }].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · "), |ui| {
                        let _ = ui;
                    });
                }
            }
        } else if let Some(err) = app.account.devices_error.clone() {
            egui::Frame::new().inner_margin(Margin::symmetric(20, 13)).show(ui, |ui| {
                ui.label(RichText::new(err).size(13.0).color(t::danger()));
                ui.label(RichText::new("The server only lists paired apps for a signed-in web browser.").size(12.5).color(t::muted()));
            });
        } else if app.account.busy && app.account.devices_requested {
            egui::Frame::new().inner_margin(Margin::symmetric(20, 13)).show(ui, |ui| {
                ui.label(RichText::new("Loading paired apps…").size(13.0).color(t::muted()));
            });
        } else {
            egui::Frame::new().inner_margin(Margin::symmetric(20, 13)).show(ui, |ui| {
                ui.label(RichText::new("Select Reload to ask the server for paired apps.").size(13.0).color(t::muted()));
            });
        }
        egui::Frame::new().inner_margin(Margin::symmetric(20, 12)).show(ui, |ui| {
            if ui.add(MaterialButton::outlined("Reload paired apps")).clicked() {
                app.load_account_devices(ui.ctx());
            }
        });
    });

    group(ui, "Sign out everywhere", "Unpair every app and end every browser session of your account, including this computer.", |ui| {
        egui::Frame::new().inner_margin(Margin::symmetric(20, 13)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("This asks the server to revoke all sessions.").size(13.0).color(t::muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add_enabled(!app.account.busy, MaterialButton::outlined("Sign out everywhere")).clicked() {
                        app.account_sign_out_everywhere(ui.ctx());
                    }
                });
            });
        });
    });

    // Capabilities
    if let Some(info) = app.server_info.clone() {
        group(ui, "Server capabilities", &format!("{} {}", info.product, info.version), |ui| {
            egui::Frame::new().inner_margin(Margin::symmetric(20, 13)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let caps = &info.capabilities;
                    let mut items: Vec<(&str, bool)> = vec![
                        ("library sync", caps.library_sync),
                        ("pairing", caps.pairing),
                        ("password sign-in", caps.password_sign_in),
                        ("lyrics", caps.lyrics),
                        ("transcoding", caps.transcoding.available),
                        ("discover", caps.discover),
                        ("podcasts", caps.podcasts),
                        ("charts", caps.charts),
                        ("stats", caps.stats),
                        ("monitor", caps.monitor),
                    ];
                    items.sort_by_key(|(_, on)| !*on);
                    for (name, on) in items {
                        let mut sel = on;
                        let _ = MaterialChip::filter(name, &mut sel).enabled(on).show(ui);
                    }
                });
            });
        });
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
        if ui.add(egui::DragValue::new(&mut val).range(min..=max).speed(1)).changed() {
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
    let mut picked: Option<String> = None;
    stacked_row(ui, label, desc, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for opt in options {
                let mut sel = current == *opt;
                if MaterialChip::filter(*opt, &mut sel).show(ui).clicked() && current != *opt {
                    picked = Some((*opt).to_string());
                }
            }
        });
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
            for opt in options {
                let mut sel = next.iter().any(|x| x == opt);
                if MaterialChip::filter(*opt, &mut sel).show(ui).clicked() {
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
        if ui.add(egui::DragValue::new(&mut val).range(min..=max).speed(1)).changed() {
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
    let mut picked: Option<String> = None;
    stacked_row(ui, label, desc, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for opt in options {
                let mut sel = current == *opt;
                if MaterialChip::filter(*opt, &mut sel).show(ui).clicked() && current != *opt {
                    picked = Some((*opt).to_string());
                }
            }
        });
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
            for opt in options {
                let mut sel = next.iter().any(|x| x == opt);
                if MaterialChip::filter(*opt, &mut sel).show(ui).clicked() {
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
        if text_input(ui, &mut text, "Comma-separated", false, 240.0) {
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
        "Some settings need a signed-in web session. Use your server username and password. The session stays on this computer until you sign out.",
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

fn server(app: &mut App, ui: &mut Ui) {
    if app.account.role != "admin" {
        notice(
            ui,
            "Only a server admin can open these settings. Sign in on the web as an admin to change them.",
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
                "The server refused this request. Sign in with your server account above, or use the web page as an admin.",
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
                toggle_field(ui, draft, "mini_player_enabled", "Mini player", "Show the floating player bar on the web page.");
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
                toggle_field(ui, draft, "acoustid_enabled", "AcoustID", "Identify songs by their sound (set the key on the web page).");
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
                    ui.label(RichText::new("The server only lists users for a signed-in web browser.").size(12.5).color(t::muted()));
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

pub fn about(app: &mut App, ui: &mut Ui) {
    egui::ScrollArea::vertical()
        .id_salt("about-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| about_content(app, ui));
}

fn about_content(app: &mut App, ui: &mut Ui) {
    ui.label(RichText::new("About Downtify").font(crate::theme::display(28.0)).color(t::text()));
    ui.label(RichText::new(format!("Desktop edition · version {}", crate::update::CURRENT_VERSION)).size(13.0).color(t::muted()));
    ui.add_space(10.0);

    group(ui, "This app", "A Rust desktop port of Downtify for your self-hosted Downtify music server.", |ui| {
        egui::Frame::new().inner_margin(Margin::symmetric(20, 14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("It uses the egui-material3 crate for the Material Design 3 theme and components, with Downtify's brand colours.").size(13.0).color(t::text2()));
            ui.label(RichText::new("Streams play through ffplay (FFmpeg). The server sends original files or transcodes on request.").size(13.0).color(t::text2()));
            ui.add_space(6.0);
            ui.label(RichText::new("License: GPL-3.0").size(13.0).strong().color(t::text()));
            ui.label(RichText::new("Original app: Kory111111111111111111/downtify-android-ackvyn and henriquesebastiao/downtify-android.").size(13.0).color(t::muted()));
            ui.label(RichText::new("Design inspiration: PixelPlayer by theovilardo and contributors.").size(13.0).color(t::muted()));
            ui.add_space(8.0);
            ui.hyperlink_to("Source on GitHub", format!("https://github.com/{}", crate::update::REPO));
            ui.hyperlink_to("Documentation", "https://downtify.henriquesebastiao.com/");
            divider(ui);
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

    group(ui, "Playback level", "How loudness normalization changes the gain.", |ui| {
        egui::Frame::new().inner_margin(Margin::symmetric(20, 14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let level = app.store.settings.normalization_level;
            ui.label(
                RichText::new(format!(
                    "Normalization: {} ({} dB offset). The measured peak stays the upper bound.",
                    level.label(),
                    level.offset_db()
                ))
                .size(13.0)
                .color(t::text2()),
            );
        });
    });
}

// Keep the state types used so future edits can find them here.
#[allow(dead_code)]
fn _state_types(_: &AccountState, _: &ServerSettingsState) {}
