//! Artist edit dialog: photo and banner picker, bio editor and social links.
//! It uses the same server endpoints as the web UI, so everything saved here
//! lives on the server and shows on every client. The layout follows the web
//! ArtistArtModal: current photo and vertical tabs on the left, editor on the right.

use crate::app::{App, ArtistEditState};
use crate::model::ArtistArtCandidate;
use crate::theme;
use crate::ui::web_widgets::{MaterialButton, MaterialIconButton};
use eframe::egui::{self, Align, Color32, Context, Layout, RichText, Sense};

fn origin_path(value: &str) -> String {
    let raw = value.trim();
    if raw.is_empty() {
        return String::new();
    }
    let path = if raw.starts_with("http://") || raw.starts_with("https://") {
        url::Url::parse(raw).map(|u| u.path().to_string()).unwrap_or_default()
    } else {
        raw.split('?').next().unwrap_or("").to_string()
    };
    path
}

fn source_label(source: &str) -> &str {
    match source {
        "spotify" => "Spotify",
        "youtube" => "YouTube Music",
        "deezer" => "Deezer",
        "link" => "Image link",
        "upload" => "Upload",
        other => other,
    }
}

fn modal_tab(ui: &mut egui::Ui, icon_name: &str, label: &str, selected: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(176.0, 40.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if selected {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(10), theme::web::surface2());
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(10), theme::web::raised());
    }
    let icon_color = if selected { theme::web::accent() } else { theme::web::muted() };
    let ir = egui::Rect::from_center_size(egui::pos2(rect.left() + 25.0, rect.center().y), egui::vec2(17.0, 17.0));
    crate::ui::icons::paint_icon(ui, ir, icon_name, icon_color);
    let font = if selected { theme::semibold(14.0) } else { theme::medium(14.0) };
    ui.painter().text(
        egui::pos2(rect.left() + 44.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        if selected { theme::web::text() } else { theme::web::muted() },
    );
    resp.clicked()
}

fn field_frame(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme::web::bg())
        .stroke(egui::Stroke::new(1.0, theme::web::line3()))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(12, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(height);
            ui.horizontal_centered(add);
        });
}

fn text_action(ui: &mut egui::Ui, icon_name: &str, label: &str, danger: bool, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.ctx().fonts_mut(|f| f.layout_no_wrap(label.into(), theme::medium(13.0), theme::web::text()).size().x) + 28.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let color = if !enabled {
        theme::web::faint()
    } else if danger {
        theme::web::danger()
    } else if resp.hovered() {
        theme::web::text()
    } else {
        theme::web::muted()
    };
    let ir = egui::Rect::from_center_size(egui::pos2(rect.left() + 12.0, rect.center().y), egui::vec2(14.0, 14.0));
    crate::ui::icons::paint_icon(ui, ir, icon_name, color);
    ui.painter().text(
        egui::pos2(rect.left() + 23.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        theme::medium(13.0),
        color,
    );
    enabled && resp.clicked()
}

pub fn artist_edit_modal(app: &mut App, ctx: &Context) {
    let Some(mut dlg) = app.artist_edit.take() else {
        return;
    };
    // Fill the replacement grid right away, like the web dialog does.
    if dlg.auto_search && dlg.tab <= 1 && !dlg.searching && !dlg.busy {
        dlg.auto_search = false;
        app.artist_edit = Some(dlg);
        app.artist_edit_search(ctx);
        let Some(d) = app.artist_edit.take() else {
            return;
        };
        dlg = d;
    }
    let base_url = app.session.as_ref().map(|s| s.base_url.clone()).unwrap_or_default();
    let mut close = false;
    let mut start_search = false;
    let mut choose: Option<ArtistArtCandidate> = None;
    let mut upload = false;
    let mut remove = false;
    let mut fetch_bio: Option<&'static str> = None;
    let mut save_bio = false;
    let mut save_social = false;
    let mut switch_to: Option<usize> = None;
    let mut toggle_upload = false;

    let title = match dlg.tab {
        1 => format!("{}’s banner", dlg.name),
        2 => format!("{}’s bio", dlg.name),
        3 => format!("{}’s social links", dlg.name),
        _ => format!("{}’s photo", dlg.name),
    };
    let description = match dlg.tab {
        2 => "Write or edit this artist’s biography yourself",
        3 => "Add links to this artist’s social profiles and website.",
        _ => "Use images from the main streaming platforms, paste a web image link, or upload one from your device.",
    };

    egui::Window::new("artist-edit-window")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .order(egui::Order::Foreground)
        .frame(
            egui::Frame::new()
                .fill(theme::web::surface())
                .stroke(egui::Stroke::new(1.0, theme::web::line2()))
                .shadow(theme::web::shadow_cover())
                .corner_radius(egui::CornerRadius::same(18))
                .inner_margin(egui::Margin::same(24)),
        )
        .show(ctx, |ui| {
            ui.set_width(780.0);
            // Header: dynamic title, description, X close.
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(&title).size(20.0).strong().color(theme::web::text()));
                    ui.add_space(2.0);
                    ui.label(RichText::new(description).size(13.0).color(theme::web::muted()));
                });
                ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                    if ui
                        .add(MaterialIconButton::standard("x").label("Close"))
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
            ui.add_space(16.0);
            ui.horizontal_top(|ui| {
                // Left column: current photo and vertical tabs.
                ui.vertical(|ui| {
                    ui.set_width(176.0);
                    let photo_key = crate::ui::artist_asset_key(
                        if base_url.is_empty() { None } else { Some(base_url.as_str()) },
                        &dlg.art.photo_url,
                        dlg.art.photo_version,
                    );
                    let rect = crate::ui::cover_image_icon(app, ui, photo_key.as_deref(), 128.0, 255, "person");
                    if photo_key.is_some() {
                        ui.painter().circle_stroke(
                            rect.center(),
                            rect.width() * 0.5 - 0.5,
                            egui::Stroke::new(1.0, theme::web::line2()),
                        );
                    }
                    let resp = ui.interact(rect, ui.id().with("artist-edit-current-photo"), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() && dlg.tab != 0 && !dlg.busy {
                        switch_to = Some(0);
                    }
                    ui.add_space(8.0);
                    for (i, (icon_name, label)) in
                        [("user", "Profile"), ("image", "Banner"), ("pencil", "Bio"), ("link", "Social")]
                            .iter()
                            .enumerate()
                    {
                        if modal_tab(ui, icon_name, label, dlg.tab == i) && dlg.tab != i && !dlg.busy {
                            switch_to = Some(i);
                        }
                    }
                });
                ui.add_space(24.0);
                // Right column: active editor.
                ui.vertical(|ui| {
                    ui.set_width(532.0);
                    match dlg.tab {
                        0 | 1 => {
                            let is_banner = dlg.tab == 1;
                            let (path, current) = if is_banner {
                                (dlg.art.banner_url.clone(), dlg.profile.current_cover_banner.clone())
                            } else {
                                (dlg.art.photo_url.clone(), dlg.profile.current_cover.clone())
                            };
                            // Search form: icon input + primary Search button.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let btn_w = 104.0;
                                let field_w = (ui.available_width() - btn_w - 8.0).max(120.0);
                                let is_url = dlg.search.trim().starts_with("http://") || dlg.search.trim().starts_with("https://");
                                egui::Frame::new()
                                    .fill(theme::web::bg())
                                    .stroke(egui::Stroke::new(1.0, theme::web::line3()))
                                    .corner_radius(egui::CornerRadius::same(10))
                                    .inner_margin(egui::Margin::symmetric(12, 0))
                                    .show(ui, |ui| {
                                        ui.set_width(field_w - 26.0);
                                        ui.set_height(44.0);
                                        ui.horizontal_centered(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            ui.add(crate::ui::icon(if is_url { "link" } else { "search" }).size(16.0).color(theme::web::faint()));
                                            let edit = ui.add(
                                                egui::TextEdit::singleline(&mut dlg.search)
                                                    .frame(egui::Frame::NONE)
                                                    .margin(egui::Margin::symmetric(0, 0))
                                                    .hint_text(RichText::new("Search or paste an image link").color(theme::web::faint()))
                                                    .desired_width(field_w - 66.0)
                                                    .vertical_align(Align::Center),
                                            );
                                            if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                                start_search = true;
                                            }
                                        });
                                    });
                                if ui
                                    .add_enabled(
                                        !dlg.busy && !dlg.searching,
                                        MaterialButton::filled("Search").leading_icon("search"),
                                    )
                                    .clicked()
                                {
                                    start_search = true;
                                }
                            });
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 16.0;
                                if text_action(ui, "upload", "Upload from your device", false, !dlg.busy) {
                                    toggle_upload = true;
                                }
                                if !path.is_empty()
                                    && text_action(
                                        ui,
                                        "trash",
                                        if is_banner { "Remove banner" } else { "Remove photo" },
                                        true,
                                        !dlg.busy,
                                    )
                                {
                                    remove = true;
                                }
                                if dlg.searching {
                                    ui.add(egui::Spinner::new().size(15.0).color(theme::web::accent()));
                                }
                            });
                            if dlg.show_upload {
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let field_w = (ui.available_width() - 100.0).max(120.0);
                                    egui::Frame::new()
                                        .fill(theme::web::bg())
                                        .stroke(egui::Stroke::new(1.0, theme::web::line3()))
                                        .corner_radius(egui::CornerRadius::same(10))
                                        .inner_margin(egui::Margin::symmetric(12, 0))
                                        .show(ui, |ui| {
                                            ui.set_width(field_w - 26.0);
                                            ui.set_height(40.0);
                                            ui.horizontal_centered(|ui| {
                                                ui.add(
                                                    egui::TextEdit::singleline(&mut dlg.upload_path)
                                                        .frame(egui::Frame::NONE)
                                                        .margin(egui::Margin::symmetric(0, 0))
                                                        .hint_text(RichText::new("Path to an image file").color(theme::web::faint()))
                                                        .desired_width(field_w - 26.0)
                                                        .vertical_align(Align::Center),
                                                );
                                            });
                                        });
                                    if ui
                                        .add_enabled(!dlg.busy, MaterialButton::filled("Upload").leading_icon("upload"))
                                        .clicked()
                                    {
                                        upload = true;
                                    }
                                });
                            }
                            if let Some(err) = &dlg.error {
                                ui.add_space(8.0);
                                ui.label(RichText::new(err).size(13.0).color(theme::web::danger()));
                            }
                            if let Some(msg) = &dlg.message {
                                ui.add_space(8.0);
                                ui.label(RichText::new(msg).size(13.0).color(theme::web::accent()));
                            }
                            ui.add_space(10.0);
                            // Candidate grid; skeleton cards while searching.
                            let avail = ui.available_width();
                            let cols = if is_banner { 2 } else { 3 };
                            let gap = 12.0;
                            let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(60.0);
                            let card_h = if is_banner { card_w * 9.0 / 16.0 } else { card_w };
                            if dlg.searching && dlg.candidates.is_empty() {
                                for row in 0..2 {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = gap;
                                        for col in 0..cols {
                                            if row * cols + col >= 6 {
                                                break;
                                            }
                                            ui.vertical(|ui| {
                                                ui.set_width(card_w);
                                                crate::ui::skeleton_rect(ui, egui::vec2(card_w, card_h), if is_banner { 10 } else { 255 });
                                                ui.add_space(6.0);
                                                crate::ui::skeleton_rect(ui, egui::vec2(card_w * 0.66, 12.0), 4);
                                            });
                                        }
                                    });
                                    ui.add_space(10.0);
                                }
                            } else if !dlg.candidates.is_empty() {
                                let current_origin = origin_path(&current);
                                let total = dlg.candidates.len();
                                egui::ScrollArea::vertical()
                                    .id_salt(("artist-art-candidates", dlg.tab))
                                    .max_height(360.0)
                                    .max_width(avail)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        ui.set_width(avail);
                                        let mut row_start = 0;
                                        while row_start < total {
                                            let row_end = (row_start + cols).min(total);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = gap;
                                                for i in row_start..row_end {
                                                    let cand = &dlg.candidates[i];
                                    let cand_key = crate::ui::artist_asset_key(None, &cand.image_url, None);
                                    let in_use = !current_origin.is_empty()
                                        && origin_path(&cand.image_url) == current_origin;
                                    ui.vertical(|ui| {
                                        ui.set_width(card_w);
                                        let rect = crate::ui::cover_rect(
                                            app,
                                            ui,
                                            cand_key.as_deref(),
                                            egui::vec2(card_w, card_h),
                                            if is_banner { 10 } else { 255 },
                                        );
                                        // Source badge over the lower edge of the image.
                                        let badge_text = source_label(&cand.source);
                                        let font = theme::semibold(11.0);
                                        let g = ui.painter().layout_no_wrap(badge_text.into(), font, theme::web::text());
                                        let bw = g.size().x + 16.0;
                                        let bh = 20.0;
                                        let badge = egui::Rect::from_center_size(
                                            egui::pos2(rect.center().x, rect.bottom() - bh / 2.0 + 2.0),
                                            egui::vec2(bw, bh),
                                        );
                                        ui.painter().rect_filled(badge, egui::CornerRadius::same(255), theme::web::raised());
                                        ui.painter().galley(
                                            egui::pos2(badge.center().x - g.size().x / 2.0, badge.center().y - g.size().y / 2.0),
                                            g,
                                            theme::web::text(),
                                        );
                                        if in_use {
                                            ui.painter().circle_stroke(
                                                rect.center(),
                                                rect.width() * 0.5 - 0.5,
                                                egui::Stroke::new(2.0, theme::web::accent()),
                                            );
                                            let badge_c = egui::pos2(rect.right() - 15.0, rect.top() + 15.0);
                                            ui.painter().circle_filled(badge_c, 12.0, theme::web::accent());
                                            let check = egui::Rect::from_center_size(badge_c, egui::vec2(14.0, 14.0));
                                            crate::ui::icons::paint_icon(ui, check, "check", Color32::WHITE);
                                        }
                                        let resp = ui.interact(rect, ui.id().with(("artist-cand", dlg.tab, i)), Sense::click());
                                        if resp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if resp.clicked() && !dlg.busy {
                                            choose = Some(cand.clone());
                                        }
                                        ui.add_space(5.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(if cand.name.is_empty() { "Image" } else { &cand.name })
                                                    .size(12.5)
                                                    .color(theme::web::muted()),
                                            )
                                            .truncate()
                                            .selectable(false),
                                        );
                                    });
                                                }
                                            });
                                            ui.add_space(10.0);
                                            row_start = row_end;
                                        }
                                    });
                            }
                        }
                        2 => {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 18.0;
                                if text_action(ui, "sparkle", "Fetch from Apple Music", false, !dlg.busy) {
                                    fetch_bio = Some("applemusic");
                                }
                                if text_action(ui, "sparkle", "Fetch from Deezer", false, !dlg.busy) {
                                    fetch_bio = Some("deezer");
                                }
                                if dlg.busy {
                                    ui.add(egui::Spinner::new().size(15.0).color(theme::web::accent()));
                                }
                            });
                            ui.add_space(10.0);
                            egui::Frame::new()
                                .fill(theme::web::bg())
                                .stroke(egui::Stroke::new(1.0, theme::web::line3()))
                                .corner_radius(egui::CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(14, 12))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.add(
                                        egui::TextEdit::multiline(&mut dlg.bio_draft)
                                            .frame(egui::Frame::NONE)
                                            .margin(egui::Margin::same(0))
                                            .hint_text(RichText::new("No biography yet — write one here").color(theme::web::faint()))
                                            .desired_rows(10)
                                            .desired_width(f32::INFINITY),
                                    );
                                });
                            ui.add_space(8.0);
                            if let Some(err) = &dlg.error {
                                ui.label(RichText::new(err).size(13.0).color(theme::web::danger()));
                                ui.add_space(4.0);
                            }
                            if let Some(msg) = &dlg.message {
                                ui.label(RichText::new(msg).size(13.0).color(theme::web::accent()));
                                ui.add_space(4.0);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add_enabled(!dlg.busy, MaterialButton::filled("Save"))
                                    .clicked()
                                {
                                    save_bio = true;
                                }
                            });
                        }
                        _ => {
                            egui::ScrollArea::vertical()
                                .id_salt("artist-social-scroll")
                                .max_height(430.0)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 10.0;
                                    for (key, value) in dlg.social.iter_mut() {
                                        let (label, hint) = match key.as_str() {
                                            "twitter" => ("Twitter / X", "https://twitter.com/…"),
                                            "facebook" => ("Facebook", "https://facebook.com/…"),
                                            "youtube" => ("YouTube", "https://youtube.com/…"),
                                            "instagram" => ("Instagram", "https://instagram.com/…"),
                                            "website" => ("Website", "https://example.com"),
                                            other => (other, "https://…"),
                                        };
                                        ui.label(RichText::new(label).size(13.0).color(theme::web::muted()));
                                        field_frame(ui, 42.0, |ui| {
                                            ui.add(
                                                egui::TextEdit::singleline(value)
                                                    .frame(egui::Frame::NONE)
                                                    .margin(egui::Margin::symmetric(0, 0))
                                                    .hint_text(RichText::new(hint).color(theme::web::faint()))
                                                    .desired_width(f32::INFINITY)
                                                    .vertical_align(Align::Center),
                                            );
                                        });
                                    }
                                });
                            ui.add_space(10.0);
                            if let Some(err) = &dlg.error {
                                ui.label(RichText::new(err).size(13.0).color(theme::web::danger()));
                                ui.add_space(4.0);
                            }
                            if let Some(msg) = &dlg.message {
                                ui.label(RichText::new(msg).size(13.0).color(theme::web::accent()));
                                ui.add_space(4.0);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add_enabled(!dlg.busy, MaterialButton::filled("Save"))
                                    .clicked()
                                {
                                    save_social = true;
                                }
                            });
                        }
                    }
                });
            });
            if toggle_upload {
                dlg.show_upload = !dlg.show_upload;
            }
        });

    // Restore the dialog state, then run commands through App methods.
    app.artist_edit = Some(dlg);
    if close {
        app.artist_edit = None;
        return;
    }
    if let Some(tab) = switch_to {
        let mut d = app.artist_edit.take().unwrap();
        let old_tab = d.tab;
        if old_tab <= 1 {
            d.queries[old_tab] = d.search.clone();
            if !d.requesting[old_tab] {
                d.cached_results[old_tab] = Some(d.candidates.clone());
            }
        }
        d.tab = tab;
        d.upload_path.clear();
        d.show_upload = false;
        d.message = None;
        d.error = None;
        if tab <= 1 {
            // Photo and banner use the same online image search. If this
            // tab has not searched yet, reuse the other tab's results while
            // the modal is open instead of searching again.
            let other = 1 - tab;
            if d.cached_results[tab].is_none()
                && !d.requesting[tab]
                && d.cached_results[other].is_some()
            {
                d.cached_results[tab] = d.cached_results[other].clone();
                d.queries[tab] = d.queries[other].clone();
            }
            d.search = d.queries[tab].clone();
            let cached = d.cached_results[tab].clone();
            d.candidates = cached.unwrap_or_default();
            d.searching = d.requesting[tab];
            d.auto_search = d.cached_results[tab].is_none() && !d.requesting[tab];
        } else {
            d.search.clear();
            d.candidates.clear();
            d.searching = false;
            d.auto_search = false;
        }
        app.artist_edit = Some(d);
        return;
    }
    if start_search {
        app.artist_edit_search(ctx);
    }
    if let Some(c) = choose {
        app.artist_edit_choose(ctx, c);
    }
    if upload {
        app.artist_edit_upload(ctx);
    }
    if remove {
        app.artist_edit_remove(ctx);
    }
    if let Some(src) = fetch_bio {
        app.artist_edit_fetch_bio(ctx, src);
    }
    if save_bio {
        app.artist_edit_save_bio(ctx);
    }
    if save_social {
        app.artist_edit_save_social(ctx);
    }
}
