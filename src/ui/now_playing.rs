//! Now Playing — one full-window page, styled after the web app's Now Playing overlay:
//! a tinted gradient backdrop, a segmented tab bar, large synced lyrics, the "Up next"
//! glass card on the right, and the white transport row at the bottom.

use crate::app::{App, NowPlayingTab, Route};
use crate::model::*;
use crate::ui::{
    cover_image, current_item_cover_key, m3, seek_bar_style, track_cover_key, track_menu_ui,
    volume_control_style, TrackMenuAction,
};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2};
use egui_material3::tokens::ColorRole;
use crate::ui::icons::{icon, paint_icon};
use crate::ui::web_widgets::{MaterialButton, MaterialIconButton};
use egui_material3::{MaterialProgress};

/// Text colour at the chosen opacity on the Now Playing backdrop.
fn fg(a: u8) -> Color32 {
    crate::theme::web::alpha(crate::theme::web::text(), a)
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgba_unmultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), 255)
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let current_item = app.player.current().cloned();
    let actual_cover_key = current_item.as_ref().and_then(|it| current_item_cover_key(app, it));
    // Keep the last loaded cover while the new song's art loads.
    let cover_key = app.player_cover_key(&ctx, actual_cover_key.as_deref());
    let palette = cover_key
        .as_deref()
        .and_then(|k| app.cover_palettes.get(k).copied());
    // Backdrop: gradient tinted from the playing song's cover art, or the
    // theme's primary tint when there is no cover yet.
    let full = ui.max_rect();
    let bottom_base = m3(&ctx, ColorRole::SurfaceContainerLowest);
    let (top_left, top_right, bottom) = if let Some(p) = palette {
        (
            blend(p.background, p.primary, 0.30),
            blend(p.background, p.secondary, 0.30),
            blend(p.background, bottom_base, 0.72),
        )
    } else if let Some(item) = current_item.as_ref() {
        let seed = if item.track.album.trim().is_empty() {
            item.track.display_title()
        } else {
            item.track.album.clone()
        };
        let fallback = crate::ui::palette::fallback_background(&seed);
        let top = blend(m3(&ctx, ColorRole::SurfaceContainer), m3(&ctx, ColorRole::Primary), 0.08);
        (top, top, blend(fallback, bottom_base, 0.55))
    } else {
        let top = blend(m3(&ctx, ColorRole::SurfaceContainer), m3(&ctx, ColorRole::Primary), 0.08);
        (top, top, bottom_base)
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(full.left_top(), top_left);
    mesh.colored_vertex(full.right_top(), top_right);
    mesh.colored_vertex(full.right_bottom(), bottom);
    mesh.colored_vertex(full.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));

    let is_karaoke = app.now_playing_tab == NowPlayingTab::Karaoke;
    let wide_layout = full.width() >= 1000.0;
    let pad_x = if full.width() >= 1024.0 { 40.0 } else { 20.0 };
    let pad_top = if is_karaoke { 12.0 } else if wide_layout { 24.0 } else { 16.0 };
    let pad_bottom = if is_karaoke { 10.0 } else if wide_layout { 28.0 } else { 16.0 };
    let inner = full.shrink2(egui::vec2(pad_x, 0.0));
    let inner = Rect::from_min_max(
        egui::pos2(inner.left(), full.top() + pad_top),
        egui::pos2(inner.right(), full.bottom() - pad_bottom),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        let Some(item) = current_item else {
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), ui.available_height() - 40.0),
                Layout::top_down(Align::Center),
                |ui| {
                    ui.add_space(140.0);
                    ui.add(icon("music_note").size(64.0).color(fg(110)));
                    ui.add_space(12.0);
                    ui.label(RichText::new("Nothing is playing").font(crate::theme::semibold(24.0)).color(crate::theme::web::text()));
                    ui.label(
                        RichText::new("Pick a song from Home, Search or Library.")
                            .size(14.0)
                            .color(fg(165)),
                    );
                },
            );
            return;
        };

        // ---------- Header: close, context (or track info in karaoke), tabs ----------
        let total_w = ui.available_width();
        let compact_tabs = total_w < 880.0;
        let tab_widths = tab_bar_widths(ui, compact_tabs);
        let tabs_w = tab_bar_width_from(&tab_widths);
        let header_h = 48.0;
        let (header_rect, _) = ui.allocate_exact_size(egui::vec2(total_w, header_h), Sense::hover());
        let close_w = 52.0;
        let can_hide_up_next = !is_karaoke && app.now_playing_tab != NowPlayingTab::Queue && total_w >= 1180.0;
        let hide_slot = if can_hide_up_next { 40.0 + 12.0 } else { 0.0 };
        let left_w = (total_w - tabs_w - hide_slot - 12.0).max(0.0);
        let mut left_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(header_rect.min, egui::vec2(left_w, header_h)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        left_ui.spacing_mut().item_spacing.x = 12.0;
        if circle_icon_button(&mut left_ui, "expand_more", "Close Now Playing").clicked() {
            app.back();
        }
        let content_w = (left_w - close_w).max(0.0);
        if is_karaoke {
            karaoke_header(&mut left_ui, app, &item, content_w);
        } else {
            context_header(&mut left_ui, app, content_w);
        }
        drop(left_ui);
        let tabs_rect = Rect::from_min_size(
            egui::pos2(header_rect.right() - tabs_w, header_rect.top() + (header_h - tab_bar_height(compact_tabs)) * 0.5),
            egui::vec2(tabs_w, tab_bar_height(compact_tabs)),
        );
        if can_hide_up_next {
            let btn_rect = Rect::from_center_size(
                egui::pos2(tabs_rect.left() - 12.0 - 20.0, header_rect.center().y),
                egui::vec2(40.0, 40.0),
            );
            let resp = ui.interact(btn_rect, ui.id().with("np-hide-up-next"), Sense::click());
            let hovered = resp.hovered();
            ui.painter().circle_filled(
                btn_rect.center(),
                20.0,
                if hovered { fg(38) } else { fg(20) },
            );
            if hovered {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let show_up_next = app.store.settings.show_up_next;
            paint_icon(
                ui,
                Rect::from_center_size(btn_rect.center(), Vec2::splat(20.0)),
                if show_up_next { "panel-right-close" } else { "panel-right-open" },
                if hovered { crate::theme::web::text() } else { fg(200) },
            );
            if resp
                .on_hover_text(if show_up_next { "Hide up next" } else { "Show up next" })
                .clicked()
            {
                app.store.settings.show_up_next = !show_up_next;
                app.save();
            }
        }
        let mut tabs_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(tabs_rect).layout(Layout::left_to_right(Align::Center)),
        );
        tab_bar(app, &mut tabs_ui, compact_tabs, is_karaoke, &tab_widths);
        drop(tabs_ui);
        ui.add_space(8.0);

        // ---------- Layout metrics ----------
        let footer_h = if is_karaoke {
            if total_w >= 1040.0 { 64.0 } else { 112.0 }
        } else {
            112.0
        };
        let body_h = (ui.available_height() - footer_h).max(160.0);
        let show_art = !is_karaoke && total_w >= 820.0 && body_h >= 300.0;
        let side_up_next = !is_karaoke
            && total_w >= 1180.0
            && app.now_playing_tab != NowPlayingTab::Queue
            && app.store.settings.show_up_next;
        let side_w = if side_up_next { 300.0 } else { 0.0 };
        let gap = if side_up_next { 32.0 } else if show_art { 36.0 } else { 0.0 };
        let cover = if show_art {
            (total_w * 0.38).min(460.0).min((body_h - 150.0).max(140.0)).clamp(140.0, 460.0)
        } else {
            0.0
        };
        let mid_w = if show_art {
            (total_w - cover - side_w - gap * if side_up_next { 2.0 } else { 1.0 }).max(200.0)
        } else {
            (total_w - side_w - if side_up_next { gap } else { 0.0 }).max(200.0)
        };

        // ---------- Body ----------
        ui.allocate_ui_with_layout(egui::vec2(total_w, body_h), Layout::left_to_right(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if show_art {
                ui.allocate_ui_with_layout(egui::vec2(cover, body_h), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(cover);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let info_h = 132.0;
                    let top_gap = ((body_h - cover - info_h) * 0.5).max(0.0);
                    ui.add_space(top_gap);
                    cover_image(app, ui, cover_key.as_deref(), cover, 20);
                    ui.add_space(14.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(item.track.display_title())
                                .font(crate::theme::display(if cover >= 320.0 { 24.0 } else { 20.0 }))
                                .color(crate::theme::web::text()),
                        )
                        .truncate()
                        .selectable(false),
                    );
                    ui.add_space(3.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(item.track.display_artist()).size(14.0).color(fg(170)),
                        )
                        .truncate()
                        .selectable(false),
                    );
                    ui.add_space(4.0);
                    track_actions_row(app, ui, &item);
                    track_status_line(app, ui, &item);
                });
            }
            if is_karaoke {
                ui.allocate_ui_with_layout(egui::vec2(mid_w, body_h), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(mid_w);
                    ui.set_min_height(body_h);
                    karaoke_panel(app, ui, &item, body_h);
                });
            } else if show_art {
                ui.allocate_ui_with_layout(egui::vec2(mid_w, body_h), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(mid_w);
                    ui.set_min_height(body_h);
                    match app.now_playing_tab {
                        NowPlayingTab::Lyrics => lyrics_panel(app, ui, &item),
                        NowPlayingTab::Karaoke => karaoke_panel(app, ui, &item, body_h),
                        NowPlayingTab::Queue => up_next_panel(app, ui),
                        NowPlayingTab::Details => details_panel(app, ui, &item),
                        NowPlayingTab::Equalizer => equalizer_panel(app, ui, palette),
                    }
                });
            } else {
                // Narrow window: no artwork column. Keep the song info in a compact strip
                // above the panel so nothing is lost.
                ui.allocate_ui_with_layout(egui::vec2(mid_w, body_h), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(mid_w);
                    ui.set_min_height(body_h);
                    compact_track_strip(app, ui, &item, mid_w);
                    ui.add_space(10.0);
                    match app.now_playing_tab {
                        NowPlayingTab::Lyrics => lyrics_panel(app, ui, &item),
                        NowPlayingTab::Karaoke => karaoke_panel(app, ui, &item, body_h - 66.0),
                        NowPlayingTab::Queue => up_next_panel(app, ui),
                        NowPlayingTab::Details => details_panel(app, ui, &item),
                        NowPlayingTab::Equalizer => equalizer_panel(app, ui, palette),
                    }
                });
            }
            if side_up_next {
                ui.allocate_ui_with_layout(egui::vec2(side_w, body_h), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(side_w);
                    up_next_panel(app, ui);
                });
            }
        });

        // ---------- Footer ----------
        let footer_w = ui.available_width();
        ui.allocate_ui_with_layout(egui::vec2(footer_w, footer_h), Layout::top_down(Align::LEFT), |ui| {
            ui.set_width(footer_w);
            footer(app, ui, &item, is_karaoke, footer_w);
        });
    });
}

fn tab_bar_height(compact: bool) -> f32 {
    if compact { 44.0 } else { 44.0 }
}

/// Width of each tab button. Wide tabs are content sized with 14 px
/// horizontal padding on both sides, like the web `h-9 px-3.5 gap-2` tabs.
fn tab_bar_widths(ui: &Ui, compact: bool) -> Vec<f32> {
    if compact {
        return NowPlayingTab::ALL.iter().map(|_| 36.0).collect();
    }
    let font = crate::theme::semibold(13.0);
    NowPlayingTab::ALL
        .iter()
        .map(|tab| {
            let galley = ui
                .painter()
                .layout_no_wrap(tab.label().to_string(), font.clone(), crate::theme::web::text());
            16.0 + 8.0 + galley.size().x + 28.0
        })
        .collect()
}

fn tab_bar_width_from(widths: &[f32]) -> f32 {
    let sum: f32 = widths.iter().sum();
    sum + widths.len().saturating_sub(1) as f32 * 4.0 + 8.0
}

fn close_gap() -> f32 {
    0.0
}

/// The "Playing from" block in the header, with ellipsis on long titles.
fn context_header(ui: &mut Ui, app: &mut App, width: f32) {
    let Some(pctx) = app.player.context.clone() else {
        return;
    };
    if width < 24.0 {
        return;
    }
    let (eyebrow, title, route) = context_text(&pctx);
    let ctx_cover = context_cover_key(app, &pctx);
    let block_w = width.min(360.0).max(8.0);
    let resp = ui
        .allocate_ui_with_layout(egui::vec2(block_w, 44.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(block_w);
            ui.spacing_mut().item_spacing.x = 10.0;
            cover_image(app, ui, ctx_cover.as_deref(), 32.0, 5);
            let text_w = (block_w - 42.0).max(20.0);
            ui.allocate_ui_with_layout(egui::vec2(text_w, 40.0), Layout::top_down(Align::LEFT), |ui| {
                ui.set_width(text_w);
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(
                    egui::Label::new(
                        RichText::new(eyebrow.to_uppercase()).size(10.5).strong().color(fg(150)),
                    )
                    .truncate()
                    .selectable(false),
                );
                ui.add(
                    egui::Label::new(RichText::new(title).size(14.0).strong().color(crate::theme::web::text()))
                        .truncate()
                        .selectable(false),
                );
            });
        })
        .response;
    if let Some(r) = route {
        let click = ui.interact(resp.rect, ui.id().with("np-context"), Sense::click());
        if click.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if click.clicked() {
            app.back();
            app.go_top(r);
        }
    }
}

/// Karaoke header: cover, song title and artist, like, and the next song on wide screens.
fn karaoke_header(ui: &mut Ui, app: &mut App, item: &crate::player::QueueItem, width: f32) {
    if width < 24.0 {
        return;
    }
    let block_w = width.max(8.0);
    let resp = ui
        .allocate_ui_with_layout(egui::vec2(block_w, 44.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(block_w);
            ui.spacing_mut().item_spacing.x = 12.0;
            let key = current_item_cover_key(app, item);
            cover_image(app, ui, key.as_deref(), 44.0, 9);
            let next = app.player.up_next().first().map(|(_, it)| (*it).clone());
            let extra_w = if next.is_some() && block_w >= 480.0 { 230.0 } else { 0.0 };
            let like_w = 44.0;
            let text_w = (block_w - 44.0 - like_w - 12.0 - extra_w).max(40.0);
            ui.allocate_ui_with_layout(egui::vec2(text_w, 42.0), Layout::top_down(Align::LEFT), |ui| {
                ui.set_width(text_w);
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(
                    egui::Label::new(
                        RichText::new(item.track.display_title())
                            .font(crate::theme::display(15.0))
                            .color(crate::theme::web::text()),
                    )
                    .truncate()
                    .selectable(false),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(item.track.display_artist()).size(13.0).color(fg(180)),
                    )
                    .truncate()
                    .selectable(false),
                );
            });
            track_like_button(app, ui, item);
            if let Some(next_item) = next {
                if extra_w > 0.0 {
                    ui.add_space(4.0);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(extra_w - 16.0, 40.0), Sense::hover());
                    let mut nui = ui.new_child(
                        egui::UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)),
                    );
                    nui.spacing_mut().item_spacing.x = 10.0;
                    let nkey = current_item_cover_key(app, &next_item);
                    cover_image(app, &mut nui, nkey.as_deref(), 30.0, 6);
                    let nw = (rect.width() - 42.0).max(20.0);
                    nui.allocate_ui_with_layout(egui::vec2(nw, 36.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(nw);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new("UP NEXT").size(9.5).strong().color(fg(140)));
                        let next_title = if next_item.track.display_artist().trim().is_empty() {
                            next_item.track.display_title()
                        } else {
                            format!("{} · {}", next_item.track.display_title(), next_item.track.display_artist())
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(next_title)
                                    .size(13.0)
                                    .strong()
                                    .color(fg(235)),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    });
                }
            }
        })
        .response;
    let _ = resp;
}

fn track_like_button(app: &mut App, ui: &mut Ui, item: &crate::player::QueueItem) {
    let is_remote = item.track.id.starts_with("remote:");
    let liked = app.liked(&item.track.id);
    let tip = if is_remote {
        "Stream songs cannot be liked"
    } else if liked {
        "Remove from liked songs"
    } else {
        "Add to liked songs"
    };
    let accent = m3(ui.ctx(), ColorRole::Primary);
    let color = if liked { accent } else { fg(175) };
    if round_icon_button(ui, "favorite", tip, 40.0, 20.0, color, !is_remote).clicked() && !is_remote {
        app.toggle_like(ui.ctx(), &item.track.id);
    }
}

fn track_actions_row(app: &mut App, ui: &mut Ui, item: &crate::player::QueueItem) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        track_like_button(app, ui, item);
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
        let hovered = resp.hovered();
        if hovered {
            ui.painter().circle_filled(rect.center(), 20.0, fg(26));
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        paint_icon(
            ui,
            Rect::from_center_size(rect.center(), Vec2::splat(20.0)),
            "more",
            if hovered { crate::theme::web::text() } else { fg(190) },
        );
        let more = resp.on_hover_text("More actions");
        let mut add_queue = false;
        let mut go_album = false;
        let mut go_artist = false;
        egui::Popup::menu(&more).show(|ui| {
            ui.set_min_width(190.0);
            let color = fg(235);
            if ui
                .add(MaterialButton::text("Add to queue").leading_icon("add_to_queue").text_color(color))
                .clicked()
            {
                add_queue = true;
                ui.close();
            }
            if !item.track.album_id.is_empty()
                && ui
                    .add(MaterialButton::text("Go to album").leading_icon("album").text_color(color))
                    .clicked()
            {
                go_album = true;
                ui.close();
            }
            if !item.track.display_artist().trim().is_empty()
                && ui
                    .add(MaterialButton::text("Go to artist").leading_icon("person").text_color(color))
                    .clicked()
            {
                go_artist = true;
                ui.close();
            }
        });
        if add_queue {
            let title = item.track.display_title();
            app.add_to_queue_track(item.track.clone());
            app.toast(format!("Added {title} to the queue"));
        }
        if go_album {
            app.back();
            app.push(Route::Album(item.track.album_id.clone()));
        }
        if go_artist {
            app.back();
            if !item.track.artist_id.is_empty() {
                app.push(Route::Artist(item.track.artist_id.clone()));
            } else {
                let ctx = ui.ctx().clone();
                app.open_remote_artist(&ctx, &item.track.display_artist());
            }
        }
    });
}

fn stream_status(app: &App, item: &crate::player::QueueItem) -> Option<String> {
    let _ = app;
    if item.track.id.starts_with("remote:") && item.video_id.is_none() {
        return Some("Looking up the song…".into());
    }
    None
}

/// Narrow window strip: cover, title, artist, like.
fn compact_track_strip(app: &mut App, ui: &mut Ui, item: &crate::player::QueueItem, width: f32) {
    ui.allocate_ui_with_layout(egui::vec2(width, 54.0), Layout::left_to_right(Align::Center), |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.x = 12.0;
        let key = current_item_cover_key(app, item);
        cover_image(app, ui, key.as_deref(), 48.0, 10);
        let text_w = (width - 48.0 - 44.0 - 24.0).max(40.0);
        ui.allocate_ui_with_layout(egui::vec2(text_w, 46.0), Layout::top_down(Align::LEFT), |ui| {
            ui.set_width(text_w);
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(
                egui::Label::new(
                    RichText::new(item.track.display_title())
                        .font(crate::theme::display(17.0))
                        .color(crate::theme::web::text()),
                )
                .truncate()
                .selectable(false),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(item.track.display_artist()).size(13.0).color(fg(175)),
                )
                .truncate()
                .selectable(false),
            );
        });
        track_like_button(app, ui, item);
    });
}

/// Right-side playback status for the artwork column / error line.
fn track_status_line(app: &mut App, ui: &mut Ui, item: &crate::player::QueueItem) {
    if let Some(text) = stream_status(app, item) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(MaterialProgress::circular().indeterminate(true).size(egui::vec2(14.0, 14.0)));
            ui.label(RichText::new(text).size(12.0).color(fg(175)));
        });
    }
    if let Some(err) = app.player.error.clone() {
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(RichText::new(err).size(12.0).color(m3(ui.ctx(), ColorRole::Error)))
                .truncate(),
        );
    }
}

fn round_icon_button(
    ui: &mut Ui,
    name: &str,
    tip: &str,
    size: f32,
    icon_size: f32,
    color: Color32,
    enabled: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.painter().circle_filled(rect.center(), size * 0.5, fg(26));
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let c = if !enabled {
        color.gamma_multiply(0.4)
    } else if hovered {
        crate::theme::web::text()
    } else {
        color
    };
    paint_icon(ui, Rect::from_center_size(rect.center(), Vec2::splat(icon_size)), name, c);
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

fn file_info(ui: &mut Ui, item: &crate::player::QueueItem, width: f32) {
    if width < 40.0 || item.video_id.is_some() || item.track.id.starts_with("remote:") {
        return;
    }
    let t = &item.track;
    ui.allocate_ui_with_layout(egui::vec2(width, 24.0), Layout::left_to_right(Align::Center), |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.x = 8.0;
        if !t.codec.is_empty() {
            let label = codec_label(&t.codec);
            let font = crate::theme::semibold(11.0);
            let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), fg(205));
            let bw = galley.size().x + 12.0;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(bw.ceil(), 19.0), Sense::hover());
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(5),
                Stroke::new(1.0, fg(50)),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, font, fg(205));
        }
        let mut details = Vec::new();
        if t.size > 0 {
            details.push(format!("{:.1} MB", t.size as f64 / (1024.0 * 1024.0)));
        }
        if t.bitrate > 0 {
            details.push(format!("{} kbps", kilobits(t.bitrate)));
        }
        if !details.is_empty() {
            ui.add(
                egui::Label::new(
                    RichText::new(details.join(" · ")).size(11.5).color(fg(140)),
                )
                .truncate()
                .selectable(false),
            );
        }
    });
}

fn seek_row(app: &mut App, ui: &mut Ui, row_h: f32) {
    let total = ui.available_width();
    let time_w = 44.0;
    let gap = 12.0;
    let bar_w = (total - time_w * 2.0 - gap * 2.0).max(60.0);
    let mut seek_frac = None;
    ui.allocate_ui_with_layout(egui::vec2(total, row_h), Layout::left_to_right(Align::Center), |ui| {
        ui.set_width(total);
        ui.spacing_mut().item_spacing.x = gap;
        // Fixed-width time cells and monospaced digits keep the seek bar still.
        let time_font = egui::FontId::monospace(12.0);
        let (left_rect, _) = ui.allocate_exact_size(egui::vec2(time_w, row_h), Sense::hover());
        ui.painter().text(
            left_rect.left_center(),
            egui::Align2::LEFT_CENTER,
            format_position(app.player.position_ms),
            time_font.clone(),
            fg(165),
        );
        ui.allocate_ui_with_layout(egui::vec2(bar_w, row_h), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(bar_w);
            seek_frac = seek_bar_style(
                ui,
                app.player.progress(),
                row_h.min(24.0),
                fg(45),
                m3(ui.ctx(), ColorRole::Primary),
                crate::theme::web::text(),
                7.5,
            );
        });
        let (right_rect, _) = ui.allocate_exact_size(egui::vec2(time_w, row_h), Sense::hover());
        ui.painter().text(
            right_rect.right_center(),
            egui::Align2::RIGHT_CENTER,
            format_position(app.player.duration_ms),
            time_font,
            fg(165),
        );
    });
    if let Some(f) = seek_frac {
        let pos = (f as f64 * app.player.duration_ms as f64) as i64;
        app.player.seek(pos);
    }
}

fn transport_geometry(compact: bool, with_wand: bool, with_extra: bool) -> (f32, f32, f32, f32) {
    // (button size, play size, icon size, gap)
    if compact {
        let btn = 36.0;
        let play = 44.0;
        let gap = 4.0;
        let n = 4 + usize::from(with_wand) + usize::from(with_extra);
        (btn, play, 22.0, gap)
    } else {
        let btn = 44.0;
        let play = 56.0;
        let gap = 12.0;
        let n = 4 + usize::from(with_wand) + usize::from(with_extra);
        (btn, play, 26.0, gap)
    }
}

fn transport_width(compact: bool, with_wand: bool, with_extra: bool) -> f32 {
    let (btn, play, _, gap) = transport_geometry(compact, with_wand, with_extra);
    let n = 4 + usize::from(with_wand) + usize::from(with_extra);
    btn * n as f32 + play + gap * (n as f32)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DownloadButtonState {
    LocalDone,
    LocalDownloading,
    ServerPending,
    ServerActive,
    ServerDone,
    ServerReady,
    LocalReady,
}

fn download_button_state(app: &mut App, item: &crate::player::QueueItem) -> DownloadButtonState {
    let track = &item.track;
    if App::is_local_only(track) || app.has_local(track) {
        return DownloadButtonState::LocalDone;
    }
    let library_match = if track.id.starts_with("remote:") {
        app.library_match_for_track(track)
    } else {
        None
    };
    if let Some(lib) = &library_match {
        if app.has_local(lib) {
            return DownloadButtonState::LocalDone;
        }
        if app.is_local_downloading(&lib.id) {
            return DownloadButtonState::LocalDownloading;
        }
    }
    if app.is_local_downloading(&track.id) {
        return DownloadButtonState::LocalDownloading;
    }
    if track.id.starts_with("remote:") && app.session.is_some() && !app.server_offline {
        // Songs already on Downtify only need a local download.
        if library_match.is_some() {
            return DownloadButtonState::LocalReady;
        }
        if app.server_track_pending.contains(&track.id) {
            return DownloadButtonState::ServerPending;
        }
        if let Some(status) = app.server_download_status(track, item.video_id.as_deref()) {
            return match status {
                ServerJobStatus::Downloading | ServerJobStatus::Queued => DownloadButtonState::ServerActive,
                ServerJobStatus::Done => DownloadButtonState::ServerDone,
                ServerJobStatus::Error => DownloadButtonState::ServerReady,
            };
        }
        if app.server_track_queued.contains(&track.id) {
            return DownloadButtonState::ServerActive;
        }
        return DownloadButtonState::ServerReady;
    }
    DownloadButtonState::LocalReady
}

fn round_progress_button(ui: &mut Ui, size: f32, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let spinner = (size * 0.45).clamp(12.0, 20.0);
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(spinner));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(icon_rect)
            .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
    );
    child.add(
        MaterialProgress::circular()
            .indeterminate(true)
            .size(Vec2::splat(spinner)),
    );
    resp.on_hover_text(tip)
}

fn transport_buttons(
    app: &mut App,
    ui: &mut Ui,
    compact: bool,
    with_wand: bool,
    with_extra: bool,
) {
    let (btn, play, icon, gap) = transport_geometry(compact, with_wand, with_extra);
    let accent = m3(ui.ctx(), ColorRole::Primary);
    ui.spacing_mut().item_spacing.x = gap;
    if with_wand {
        let (artist, title) = app
            .player
            .current()
            .map(|it| (it.track.display_artist(), it.track.display_title()))
            .unwrap_or_default();
        if round_icon_button(ui, "wand", "Find similar songs", btn, icon - 2.0, fg(205), true).clicked() {
            app.open_similar(ui.ctx(), artist, title);
        }
    }
    let shuffle_color = if app.player.shuffle { accent } else { fg(210) };
    if round_icon_button(ui, "shuffle", "Shuffle", btn, icon - 2.0, shuffle_color, true).clicked() {
        app.player.toggle_shuffle();
    }
    if round_icon_button(ui, "prev", "Previous", btn, icon + 2.0, fg(220), true).clicked() {
        app.player.previous();
    }
    // Big white circle with a dark play/pause icon.
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(play), Sense::click());
    let r = if resp.hovered() { play * 0.5 } else { play * 0.48 };
    ui.painter().add(egui::Shape::Rect(
        crate::theme::web::shadow_float().as_shape(
            Rect::from_center_size(rect.center(), Vec2::splat(r * 2.0)),
            egui::CornerRadius::same(255),
        ),
    ));
    ui.painter().circle_filled(rect.center(), r, crate::theme::web::text());
    let name = if app.player.playing { "pause" } else { "play" };
    let p_icon = (play * 0.47).round();
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(p_icon));
    if app.player.buffering && app.player.playing {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(icon_rect)
                .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
        );
        child.add(
            egui::Spinner::new()
                .size(p_icon.max(18.0))
                .color(crate::theme::web::on_invert()),
        );
    } else {
        paint_icon(ui, icon_rect, name, crate::theme::web::on_invert());
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.on_hover_text(if app.player.playing { "Pause" } else { "Play" }).clicked() {
        app.player.toggle();
    }
    if round_icon_button(ui, "next", "Next", btn, icon + 2.0, fg(220), true).clicked() {
        app.player.next(true);
    }
    let (repeat_icon, repeat_tip) = match app.player.repeat {
        crate::player::RepeatMode::Off => ("repeat", "Repeat: off"),
        crate::player::RepeatMode::All => ("repeat", "Repeat: all"),
        crate::player::RepeatMode::One => ("repeat-one", "Repeat: one"),
    };
    let repeat_color = if app.player.repeat != crate::player::RepeatMode::Off {
        accent
    } else {
        fg(210)
    };
    if round_icon_button(ui, repeat_icon, repeat_tip, btn, icon - 2.0, repeat_color, true).clicked() {
        app.player.cycle_repeat();
    }
    if with_extra {
        if let Some(item) = app.player.current().cloned() {
            let state = download_button_state(app, &item);
            let track = item.track.clone();
            match state {
                DownloadButtonState::LocalDone => {
                    let _ = round_icon_button(ui, "check-circle", "On this computer", btn, icon - 2.0, accent, false);
                }
                DownloadButtonState::LocalDownloading => {
                    let _ = round_progress_button(ui, btn, "Downloading locally…");
                }
                DownloadButtonState::ServerPending => {
                    let _ = round_progress_button(ui, btn, "Queueing on Downtify…");
                }
                DownloadButtonState::ServerActive => {
                    let _ = round_progress_button(ui, btn, "Downloading on Downtify…");
                }
                DownloadButtonState::ServerReady => {
                    if round_icon_button(
                        ui,
                        "download",
                        "Download to Downtify",
                        btn,
                        icon - 2.0,
                        fg(210),
                        true,
                    )
                    .clicked()
                    {
                        let mut server_track = track.clone();
                        if server_track.video_id.trim().is_empty() {
                            if let Some(v) = item
                                .video_id
                                .as_deref()
                                .filter(|v| StreamVideo::is_video_id(v))
                            {
                                server_track.video_id = v.to_string();
                            } else if let Some(v) = app.youtube_links.get(&track.id) {
                                server_track.video_id = v.clone();
                            }
                        }
                        let context = app.player.context.clone().unwrap_or_default();
                        app.queue_track_on_server(ui.ctx(), &context, &server_track);
                    }
                }
                DownloadButtonState::ServerDone | DownloadButtonState::LocalReady => {
                    if round_icon_button(
                        ui,
                        "save_alt",
                        "Download locally",
                        btn,
                        icon - 2.0,
                        fg(210),
                        true,
                    )
                    .clicked()
                    {
                        let target = if track.id.starts_with("remote:") {
                            app.library_match_for_track(&track).unwrap_or(track)
                        } else {
                            track
                        };
                        app.queue_local_track_download(ui.ctx(), target);
                    }
                }
            }
        }
    }
}

fn footer(app: &mut App, ui: &mut Ui, item: &crate::player::QueueItem, is_karaoke: bool, total_w: f32) {
    let download_state = download_button_state(app, item);
    let show_download = !matches!(download_state, DownloadButtonState::LocalDone);
    if is_karaoke && total_w >= 1040.0 {
        // Karaoke on wide screens keeps one compact row, so the words get the room.
        let with_wand = true;
        let with_extra = show_download || !item_is_stream(app);
        let controls_w = transport_width(true, with_wand, with_extra);
        let mut show_file = total_w >= 980.0;
        let mut show_vol = total_w >= 760.0;
        let file_w = 190.0;
        let vol_w = 132.0;
        let gap = 16.0;
        let fixed = |f: bool, v: bool| controls_w + if f { file_w + gap } else { 0.0 } + if v { vol_w + gap } else { 0.0 };
        let mut seek_w = total_w - fixed(show_file, show_vol) - gap;
        if seek_w < 180.0 && show_file {
            show_file = false;
            seek_w = total_w - fixed(show_file, show_vol) - gap;
        }
        if seek_w < 180.0 && show_vol {
            show_vol = false;
            seek_w = total_w - fixed(show_file, show_vol) - gap;
        }
        seek_w = seek_w.max(80.0);
        ui.allocate_ui_with_layout(egui::vec2(total_w, 56.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(total_w);
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(egui::vec2(controls_w, 56.0), Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(controls_w);
                transport_buttons(app, ui, true, with_wand, with_extra);
            });
            ui.allocate_ui_with_layout(egui::vec2(seek_w, 56.0), Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(seek_w);
                seek_row(app, ui, 24.0);
            });
            if show_file {
                ui.allocate_ui_with_layout(egui::vec2(file_w, 56.0), Layout::left_to_right(Align::Center), |ui| {
                    file_info(ui, item, file_w);
                });
            }
            if show_vol {
                ui.allocate_ui_with_layout(egui::vec2(vol_w, 56.0), Layout::right_to_left(Align::Center), |ui| {
                    volume_control_style(app, ui, (vol_w - 40.0).max(60.0), fg(180), crate::theme::web::text(), crate::theme::web::text());
                });
            }
        });
        return;
    }
    // Two rows: seek bar, then file info | transport | volume.
    seek_row(app, ui, 22.0);
    ui.add_space(if is_karaoke { 4.0 } else { 8.0 });
    let compact = is_karaoke || total_w < 720.0;
    let mut with_wand = total_w >= 640.0;
    let mut with_extra = (show_download && total_w >= 560.0)
        || (!item_is_stream(app) && total_w >= 820.0);
    let mut center_w = transport_width(compact, with_wand, with_extra);
    if center_w > total_w && with_wand {
        with_wand = false;
        center_w = transport_width(compact, with_wand, with_extra);
    }
    if center_w > total_w && with_extra {
        with_extra = false;
        center_w = transport_width(compact, with_wand, with_extra);
    }
    let side_w = ((total_w - center_w) * 0.5).floor().max(0.0);
    let show_file = !is_karaoke && side_w >= 150.0;
    let show_vol = side_w >= 130.0;
    let row_h = if compact { 44.0 } else { 56.0 };
    ui.allocate_ui_with_layout(egui::vec2(total_w, row_h), Layout::left_to_right(Align::Center), |ui| {
        ui.set_width(total_w);
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(egui::vec2(side_w, row_h), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(side_w);
            if show_file {
                file_info(ui, item, (side_w - 8.0).min(230.0));
            }
        });
        ui.allocate_ui_with_layout(egui::vec2(center_w, row_h), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(center_w);
            transport_buttons(app, ui, compact, with_wand, with_extra);
        });
        ui.allocate_ui_with_layout(egui::vec2(side_w, row_h), Layout::right_to_left(Align::Center), |ui| {
            ui.set_width(side_w);
            if show_vol {
                volume_control_style(app, ui, (side_w - 56.0).clamp(56.0, 112.0), fg(180), crate::theme::web::text(), crate::theme::web::text());
            }
        });
    });
}

/// Small round icon button with a translucent white background, like the web header.
fn circle_icon_button(ui: &mut Ui, icon_name: &str, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::click());
    let bg = if resp.hovered() {
        fg(51)
    } else {
        fg(26)
    };
    ui.painter().circle_filled(rect.center(), 20.0, bg);
    let inner = egui::Rect::from_center_size(rect.center(), egui::vec2(22.0, 22.0));
    paint_icon(ui, inner, icon_name, crate::theme::web::text());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tip)
}

/// Segmented tab bar: rounded container, active tab lighter, web sizes (36 px rows,
/// 16 px icons). Compact mode shows icons only with tooltips.
fn tab_bar(app: &mut App, ui: &mut Ui, compact: bool, karaoke: bool, widths: &[f32]) {
    let mut clicked: Option<NowPlayingTab> = None;
    let h = tab_bar_height(compact);
    egui::Frame::new()
        .fill(if karaoke {
            if crate::theme::web::is_light() {
                fg(18)
            } else {
                Color32::from_black_alpha(110)
            }
        } else {
            fg(16)
        })
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.set_height(h - 8.0);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (tab_i, tab) in NowPlayingTab::ALL.iter().enumerate() {
                    let active = app.now_playing_tab == *tab;
                    let color = if active { crate::theme::web::text() } else { fg(165) };
                    let (w, ih) = (widths.get(tab_i).copied().unwrap_or(36.0), 36.0);
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, ih), Sense::click());
                    if active {
                        ui.painter().rect_filled(rect, CornerRadius::same(9), fg(32));
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, CornerRadius::same(9), fg(14));
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if compact {
                        paint_icon(ui, Rect::from_center_size(rect.center(), Vec2::splat(16.0)), tab.icon(), color);
                    } else {
                        let font = if active {
                            crate::theme::semibold(13.0)
                        } else {
                            crate::theme::medium(13.0)
                        };
                        let galley = ui.painter().layout_no_wrap(tab.label().to_string(), font.clone(), color);
                        let content_w = 16.0 + 8.0 + galley.size().x;
                        let start_x = rect.center().x - content_w * 0.5;
                        paint_icon(
                            ui,
                            Rect::from_center_size(egui::pos2(start_x + 8.0, rect.center().y), Vec2::splat(16.0)),
                            tab.icon(),
                            color,
                        );
                        ui.painter().text(
                            egui::pos2(start_x + 24.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            tab.label(),
                            font,
                            color,
                        );
                    }
                    let r = resp.on_hover_text(tab.label());
                    if r.clicked() {
                        clicked = Some(*tab);
                    }
                }
            });
        });
    if let Some(tab) = clicked {
        app.now_playing_tab = tab;
    }
}

fn context_cover_key(app: &App, ctx: &PlaybackContext) -> Option<String> {
    match ctx.kind {
        PlaybackContextType::Playlist => {
            let name = ctx.ref_id.clone();
            app.playlists
                .iter()
                .find(|p| p.name == name)
                .and_then(|p| app.playlist_cover_key(p))
        }
        PlaybackContextType::Album => {
            let id = ctx.ref_id.clone();
            app.albums
                .iter()
                .find(|a| a.id == id)
                .and_then(|a| a.cover_track_id())
                .map(|id| format!("track:{id}"))
        }
        PlaybackContextType::Liked | PlaybackContextType::Songs => app
            .player
            .current()
            .and_then(|it| current_item_cover_key(app, it))
            .or_else(|| {
                let tracks = if ctx.kind == PlaybackContextType::Liked {
                    &app.derived.liked_tracks
                } else {
                    &app.derived.sorted_tracks
                };
                tracks.iter().find_map(|t| app.cover_key_for_track(t))
            }),
        PlaybackContextType::Artist => app
            .artists
            .iter()
            .find(|a| a.id == ctx.ref_id || a.name.eq_ignore_ascii_case(&ctx.title))
            .and_then(|a| a.cover_track_id())
            .map(|id| format!("track:{id}")),
    }
}

fn context_text(ctx: &PlaybackContext) -> (&'static str, String, Option<Route>) {
    match ctx.kind {
        PlaybackContextType::Album => ("Playing from album", ctx.title.clone(), Some(Route::Album(ctx.ref_id.clone()))),
        PlaybackContextType::Artist => ("Playing from artist", ctx.title.clone(), Some(Route::Artist(ctx.ref_id.clone()))),
        PlaybackContextType::Playlist => {
            ("Playing from playlist", ctx.title.clone(), Some(Route::Playlist(ctx.ref_id.clone())))
        }
        PlaybackContextType::Liked => ("Playing from playlist", "Liked songs".to_string(), Some(Route::Liked)),
        PlaybackContextType::Songs => ("Playing from", "Songs".to_string(), Some(Route::Library)),
    }
}

fn item_is_stream(app: &App) -> bool {
    app.player
        .current()
        .map(|it| it.track.id.starts_with("remote:") || it.video_id.is_some())
        .unwrap_or(false)
}

/// Synced or plain lyrics: large white active line, dimmed other lines, click to seek.
fn lyrics_panel(app: &mut App, ui: &mut Ui, item: &crate::player::QueueItem) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), Sense::click());
            let bg = if app.lyrics_adjust {
                fg(40)
            } else if resp.hovered() {
                fg(30)
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().circle_filled(rect.center(), 17.0, bg);
            let color = if app.lyrics_adjust { crate::theme::web::text() } else { fg(150) };
            let inner = egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 18.0));
            ui.put(inner, icon("timer").size(18.0).color(color));
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.on_hover_text("Adjust lyrics timing").clicked() {
                app.lyrics_adjust = !app.lyrics_adjust;
            }
        });
    });
    if app.lyrics_adjust {
        offset_controls(app, ui, &item.track.id);
    }

    let track_id = item.track.id.clone();
    app.load_lyrics(ui.ctx(), &track_id);
    let (lyrics_id, loaded) = match app.lyrics.clone() {
        Some((id, lyrics)) if id == track_id => (id, Some(lyrics)),
        Some((id, lyrics)) if app.lyrics_loading => (id, Some(lyrics)),
        _ => (track_id.clone(), None),
    };
    let Some(lyrics) = loaded else {
        if app.lyrics_loading {
            ui.add_space(16.0);
            ui.add(MaterialProgress::linear().indeterminate(true));
        }
        return;
    };
    if lyrics.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(34.0);
            ui.add(icon("lyrics").size(32.0).color(fg(90)));
            ui.add_space(8.0);
            ui.label(RichText::new("No lyrics for this track").size(15.0).color(fg(160)));
            ui.add_space(2.0);
            ui.label(
                RichText::new("Instrumentals and some songs do not have lyrics.")
                    .size(12.5)
                    .color(fg(110)),
            );
        });
        return;
    }

    let offset_ms = app.store.lyrics_offsets.get(&lyrics_id).copied().unwrap_or(0);
    let normal = fg(130);
    let mut seek_to: Option<i64> = None;

    if !lyrics.is_synced() {
        egui::ScrollArea::vertical()
            .id_salt("np-lyrics-plain")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(24.0);
                for line in lyrics.text().lines() {
                    ui.label(RichText::new(line).size(21.0).color(fg(200)));
                    ui.add_space(12.0);
                }
            });
        return;
    }

    let shifted = LyricsTiming::shift(&lyrics.synced, offset_ms);
    let active = LrcParser::active_index(&shifted, app.player.position_ms);
    egui::ScrollArea::vertical()
        .id_salt("np-lyrics")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(40.0);
            for (i, line) in shifted.iter().enumerate() {
                let is_active = i as i32 == active;
                if line.text.trim().is_empty() {
                    ui.add(icon("music_note").size(18.0).color(fg(120)));
                    ui.add_space(14.0);
                    continue;
                }
                let label = ui.add(
                    egui::Label::new(
                        RichText::new(line.text.as_str())
                            .font(if is_active {
                                crate::theme::semibold(26.0)
                            } else {
                                crate::theme::medium(21.0)
                            })
                            .color(if is_active { crate::theme::web::text() } else { normal }),
                    )
                    .sense(Sense::click())
                    .selectable(false),
                );
                if label.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if label.clicked() {
                    seek_to = Some(line.time_ms - offset_ms);
                }
                if is_active {
                    label.scroll_to_me(Some(egui::Align::Center));
                }
                ui.add_space(12.0);
            }
            ui.add_space(60.0);
        });
    if let Some(target) = seek_to {
        app.player.seek(target.max(0));
    }
}

/// Word-wraps one lyric line into rows that each fit `max_w`. Each row is then
/// drawn centered on its own, so wrapped lines stay centered like the web view.
fn wrap_lyric_rows(
    ui: &Ui,
    text: &str,
    font: &egui::FontId,
    color: Color32,
    max_w: f32,
) -> Vec<std::sync::Arc<egui::Galley>> {
    let full = ui.painter().layout_no_wrap(text.to_string(), font.clone(), color);
    if full.size().x <= max_w {
        return vec![full];
    }
    let mut rows = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        let galley = ui.painter().layout_no_wrap(candidate.clone(), font.clone(), color);
        if galley.size().x <= max_w || current.is_empty() {
            current = candidate;
        } else {
            // Very long single words are split by the normal layout path.
            let done = ui.painter().layout(current.clone(), font.clone(), color, max_w);
            rows.push(done);
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        rows.push(ui.painter().layout(current, font.clone(), color, max_w));
    }
    rows
}

/// Karaoke view: the synced lyrics, large and centered, with a left-to-right fill
/// on the active line that follows the song position, like the web karaoke panel.
/// Past lines shrink and dim; the next line sits a little larger than the rest.
fn karaoke_panel(app: &mut App, ui: &mut Ui, item: &crate::player::QueueItem, body_h: f32) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), Sense::click());
            let bg = if app.lyrics_adjust {
                fg(40)
            } else if resp.hovered() {
                fg(30)
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().circle_filled(rect.center(), 17.0, bg);
            let color = if app.lyrics_adjust { crate::theme::web::text() } else { fg(150) };
            let inner = egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 18.0));
            ui.put(inner, icon("timer").size(18.0).color(color));
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.on_hover_text("Adjust lyrics timing").clicked() {
                app.lyrics_adjust = !app.lyrics_adjust;
            }
        });
    });
    if app.lyrics_adjust {
        offset_controls(app, ui, &item.track.id);
    }
    let track_id = item.track.id.clone();
    app.load_lyrics(ui.ctx(), &track_id);
    let (lyrics_id, loaded) = match app.lyrics.clone() {
        Some((id, lyrics)) if id == track_id => (id, Some(lyrics)),
        Some((id, lyrics)) if app.lyrics_loading => (id, Some(lyrics)),
        _ => (track_id.clone(), None),
    };
    let Some(lyrics) = loaded else {
        if app.lyrics_loading {
            ui.add_space(body_h * 0.30);
            ui.vertical_centered(|ui| {
                ui.add(egui::Spinner::new().size(34.0).color(fg(190)));
            });
        }
        return;
    };
    if lyrics.is_empty() {
        ui.add_space(body_h * 0.28);
        ui.vertical_centered(|ui| {
            ui.add(icon("lyrics").size(36.0).color(fg(90)));
            ui.add_space(10.0);
            ui.label(RichText::new("No lyrics for this track").size(18.0).color(fg(165)));
            ui.add_space(4.0);
            ui.label(
                RichText::new("Instrumentals and some songs do not have lyrics.")
                    .size(13.0)
                    .color(fg(115)),
            );
        });
        return;
    }

    let offset_ms = app.store.lyrics_offsets.get(&lyrics_id).copied().unwrap_or(0);
    let total_w = ui.available_width();
    let view_h = (ui.available_height() - 8.0).max(120.0);
    let avail_w = total_w.min(1160.0);
    let left_pad = ((total_w - avail_w) / 2.0).max(0.0);
    let base = (avail_w * 0.026 + view_h * 0.032 + 14.0).clamp(26.0, 76.0);

    if !lyrics.is_synced() {
        egui::ScrollArea::vertical()
            .id_salt("np-karaoke-plain")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.add_space((view_h * 0.24).max(30.0));
                for line in lyrics.text().lines() {
                    for row in wrap_lyric_rows(ui, line, &crate::theme::semibold(base * 0.82), fg(220), avail_w) {
                        ui.horizontal(|ui| {
                            ui.add_space(left_pad);
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(avail_w, row.size().y), Sense::hover());
                            ui.painter().galley(
                                egui::pos2(rect.center().x - row.size().x / 2.0, rect.top()),
                                row,
                                fg(220),
                            );
                        });
                    }
                    ui.add_space(12.0);
                }
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.add_space(left_pad);
                    ui.allocate_ui_with_layout(egui::vec2(avail_w, 0.0), Layout::top_down(Align::Center), |ui| {
                        ui.set_width(avail_w);
                        ui.label(RichText::new("Lyrics are not synced").size(12.0).color(fg(110)));
                    });
                });
                ui.add_space(view_h * 0.30);
            });
        return;
    }

    let shifted = LyricsTiming::shift(&lyrics.synced, offset_ms);
    let active = LrcParser::active_index(&shifted, app.player.position_ms);
    let now = app.player.position_ms;
    let mut seek_to: Option<i64> = None;
    egui::ScrollArea::vertical()
        .id_salt("np-karaoke")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.add_space(view_h * 0.42);
            for (i, line) in shifted.iter().enumerate() {
                if line.text.trim().is_empty() {
                    ui.add_space(base * 0.8);
                    continue;
                }
                let idx = i as i32;
                let is_active = idx == active;
                let is_past = idx < active;
                let is_next = idx == active + 1;
                let scale = if is_active {
                    1.0
                } else if is_next {
                    0.86
                } else {
                    0.8
                };
                let font = crate::theme::semibold((base * scale).round());
                let dim = if is_active {
                    fg(140) // unfilled part: 55% white, like the web gradient
                } else if is_past {
                    fg(64)
                } else if is_next {
                    fg(255)
                } else {
                    fg(178)
                };
                let rows = wrap_lyric_rows(ui, &line.text, &font, dim, avail_w);
                let line_h = rows.iter().map(|r| r.size().y).sum::<f32>() + 2.0 * (rows.len().saturating_sub(1)) as f32;
                ui.horizontal(|ui| {
                    ui.add_space(left_pad);
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(avail_w, line_h), Sense::click());
                    let mut y = rect.top();
                    let hovered_color = if is_past {
                        Some(fg(140))
                    } else if !is_active {
                        Some(crate::theme::web::text())
                    } else {
                        None
                    };
                    let hovered_galley = hovered_color.map(|c| wrap_lyric_rows(ui, &line.text, &font, c, avail_w));
                    for (ri, galley) in rows.iter().enumerate() {
                        let sz = galley.size();
                        let pos = egui::pos2(rect.center().x - sz.x / 2.0, y);
                        if let Some(hg) = &hovered_galley {
                            if resp.hovered() {
                                ui.painter().galley(pos, hg[ri].clone(), hovered_color.unwrap_or(crate::theme::web::text()));
                            } else {
                                ui.painter().galley(pos, galley.clone(), dim);
                            }
                        } else {
                            ui.painter().galley(pos, galley.clone(), dim);
                        }
                        y += sz.y + 2.0;
                    }
                    if is_active && !rows.is_empty() {
                        let next_time = shifted
                            .get(i + 1)
                            .map(|l| l.time_ms)
                            .unwrap_or(line.time_ms + 5000);
                        let span = (next_time - line.time_ms).max(1) as f32;
                        let p = ((now - line.time_ms) as f32 / span).clamp(0.0, 1.0);
                        if p > 0.0 {
                            let bright_rows = wrap_lyric_rows(ui, &line.text, &font, crate::theme::web::text(), avail_w);
                            let total: f32 = bright_rows.iter().map(|g| g.size().x).sum();
                            let mut left = total * p;
                            let mut by = rect.top();
                            for (ri, galley) in bright_rows.iter().enumerate() {
                                if left <= 0.0 {
                                    break;
                                }
                                let sz = galley.size();
                                let take = left.min(sz.x);
                                let pos = egui::pos2(rect.center().x - sz.x / 2.0, by);
                                let clip = egui::Rect::from_min_size(pos, egui::vec2(take, sz.y));
                                ui.painter()
                                    .with_clip_rect(clip)
                                    .galley(pos, galley.clone(), crate::theme::web::text());
                                left -= sz.x;
                                by += sz.y + 2.0;
                                let _ = ri;
                            }
                        }
                        ui.scroll_to_rect(rect, Some(Align::Center));
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        seek_to = Some(line.time_ms - offset_ms);
                    }
                });
                ui.add_space(base * 0.22);
            }
            ui.add_space(view_h * 0.42);
        });
    if let Some(target) = seek_to {
        app.player.seek(target.max(0));
    }
}

fn offset_controls(app: &mut App, ui: &mut Ui, track_id: &str) {
    let offset_ms = app.store.lyrics_offsets.get(track_id).copied().unwrap_or(0);
    egui::Frame::new()
        .fill(fg(16))
        .stroke(Stroke::new(1.0, fg(28)))
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let minus = MaterialIconButton::standard("remove").label("Lyrics sooner").icon_color(crate::theme::web::text());
                if ui.add(minus).clicked() {
                    let next = LyricsTiming::clamp(offset_ms - LyricsTiming::STEP_MS);
                    if next == 0 {
                        app.store.lyrics_offsets.remove(track_id);
                    } else {
                        app.store.lyrics_offsets.insert(track_id.to_string(), next);
                    }
                    app.store.save();
                }
                ui.label(
                    RichText::new(format!("{:+.1} s", LyricsTiming::seconds(offset_ms)))
                        .size(13.0)
                        .strong()
                        .color(crate::theme::web::text()),
                );
                let plus = MaterialIconButton::standard("add").label("Lyrics later").icon_color(crate::theme::web::text());
                if ui.add(plus).clicked() {
                    let next = LyricsTiming::clamp(offset_ms + LyricsTiming::STEP_MS);
                    if next == 0 {
                        app.store.lyrics_offsets.remove(track_id);
                    } else {
                        app.store.lyrics_offsets.insert(track_id.to_string(), next);
                    }
                    app.store.save();
                }
                if offset_ms != 0
                    && ui
                        .add(MaterialButton::text("Reset").text_color(fg(200)))
                        .clicked()
                {
                    app.store.lyrics_offsets.remove(track_id);
                    app.store.save();
                }
            });
        });
    ui.add_space(6.0);
}

/// The "Up next" glass card: header with summary and Clear, then the current song and queue.
fn up_next_panel(app: &mut App, ui: &mut Ui) {
    if !app.player.loaded {
        ui.label(RichText::new("Nothing is playing").color(fg(170)));
        return;
    }
    let card_h = ui.available_height();
    egui::Frame::new()
        .fill(fg(14))
        .stroke(Stroke::new(1.0, fg(24)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height((card_h - 24.0).max(120.0));
            let slots = app.player.queue_slots();
            let upcoming_idx: Vec<usize> = slots
                .iter()
                .filter(|(_, slot)| *slot == crate::player::QueueSlot::Upcoming)
                .map(|(i, _)| *i)
                .collect();
            let total_secs: f64 = upcoming_idx
                .iter()
                .filter_map(|&i| app.player.items.get(i))
                .map(|it| it.track.duration)
                .sum();
            let has_queued = upcoming_idx
                .iter()
                .any(|&i| app.player.items.get(i).map(|it| it.queued).unwrap_or(false));

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Up next").size(14.0).strong().color(crate::theme::web::text()));
                    let mut summary = format!("{} tracks", upcoming_idx.len());
                    if total_secs > 0.0 {
                        let mins = (total_secs / 60.0).round() as i64;
                        if mins >= 60 {
                            summary.push_str(&format!(" · {} h {} min", mins / 60, mins % 60));
                        } else {
                            summary.push_str(&format!(" · {mins} min"));
                        }
                    }
                    ui.label(RichText::new(summary).size(11.0).color(fg(150)));
                });
                if has_queued {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Line up with the right edge of the song cards below.
                        ui.add_space(8.0);
                        let clear = ui.add(
                            egui::Label::new(
                                RichText::new("Clear")
                                    .size(11.5)
                                    .strong()
                                    .color(fg(190)),
                            )
                            .sense(Sense::click()),
                        );
                        if clear.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if clear.on_hover_text("Clear queued songs").clicked() {
                            app.player.clear_queued();
                        }
                    });
                }
            });
            ui.add_space(6.0);

            let rows = slots.len();
            let row_h = 56.0;
            let mut clicked_item: Option<usize> = None;
            egui::ScrollArea::vertical()
                .id_salt("np-up-next")
                .auto_shrink([false, false])
                .show_rows(ui, row_h, rows, |ui, range| {
                    for r in range {
                        let Some(&(item_idx, slot)) = slots.get(r) else {
                            continue;
                        };
                        let Some(item) = app.player.items.get(item_idx).cloned() else {
                            continue;
                        };
                        if np_queue_row(app, ui, &item, item_idx, slot, item.queued) {
                            clicked_item = Some(item_idx);
                        }
                    }
                });
            if let Some(idx) = clicked_item {
                app.player.skip_to(idx);
            }
        });
}

/// One row in the Up next card. Played rows stay above the current song and
/// can be clicked to play again without changing the rest of the queue.
fn np_queue_row(
    app: &mut App,
    ui: &mut Ui,
    item: &crate::player::QueueItem,
    item_idx: usize,
    slot: crate::player::QueueSlot,
    queued: bool,
) -> bool {
    let mut clicked = false;
    let mut action: Option<TrackMenuAction> = None;
    let liked = app.liked(&item.track.id);
    let is_current = slot == crate::player::QueueSlot::Current;
    let is_played = slot == crate::player::QueueSlot::Played;
    let ready = queue_item_ready(app, item);
    let queued_label = queued && !ready && !is_current;
    let bg = if is_current {
        fg(18)
    } else {
        Color32::TRANSPARENT
    };
    let title_color = if is_current {
        m3(ui.ctx(), ColorRole::Primary)
    } else if is_played {
        fg(170)
    } else {
        crate::theme::web::text()
    };
    let artist_color = if is_played { fg(110) } else { fg(155) };
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin { left: 6, right: 12, top: 4, bottom: 4 })
        .show(ui, |ui| {
            // Leave a small gap before the scroll bar on the right.
            ui.set_width((ui.available_width() - 8.0).max(0.0));
            // The row content is 40 px high. With the 4 px frame margins the
            // card is 48 px high, and one row slot in the list is 56 px.
            let content = egui::Rect::from_min_size(
                ui.cursor().min,
                egui::vec2(ui.available_width(), 40.0),
            );
            let card = egui::Rect::from_min_max(
                egui::pos2(content.left() - 6.0, content.top() - 4.0),
                egui::pos2(content.right() + 12.0, content.bottom() + 4.0),
            );
            crate::app_mcp::element(
                ui,
                "queue_row",
                &format!(
                    "{}: {}",
                    match slot {
                        crate::player::QueueSlot::Played => "Played",
                        crate::player::QueueSlot::Current => "Current",
                        crate::player::QueueSlot::Upcoming => if queued { "Queued" } else { "Up next" },
                    },
                    item.track.display_title()
                ),
                card,
                true,
                is_current,
            );
            let resp = ui.interact(card, ui.id().with(("np-q-row", &item.track.id)), Sense::click());
            let resp = if is_played {
                resp.on_hover_text("Play again")
            } else {
                resp
            };
            resp.context_menu(|ui| track_menu_ui(ui, &item.track, liked, &mut action));
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if !is_current {
                    ui.painter().rect_filled(card, CornerRadius::same(10), fg(12));
                }
            }
            let row_w = ui.available_width();
            let right_w = if is_current {
                16.0
            } else if queued_label {
                76.0
            } else if queued {
                64.0
            } else {
                52.0
            };
            let text_w = (row_w - 40.0 - 20.0 - right_w - 8.0).max(40.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let key = current_item_cover_key(app, item);
                cover_image(app, ui, key.as_deref(), 40.0, 8);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, 40.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(text_w);
                        ui.add(
                            egui::Label::new(RichText::new(item.track.display_title()).size(13.5).strong().color(title_color))
                                .truncate()
                                .selectable(false),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(item.track.display_artist())
                                    .size(11.5)
                                    .color(artist_color),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if is_current {
                        // The animated bars are wider than the grip icon. Shift
                        // them left so their right edge lines up with the grips.
                        ui.add_space(4.0);
                        crate::ui::eq_bars(ui, 16.0, app.player.playing && !app.player.buffering);
                    } else {
                        ui.add(icon("drag_handle").size(16.0).color(if is_played { fg(55) } else { fg(80) }));
                        if queued_label {
                            ui.label(
                                RichText::new("Queued")
                                    .size(10.0)
                                    .color(m3(ui.ctx(), ColorRole::Primary)),
                            );
                        } else if item.track.duration > 0.0 {
                            ui.label(
                                RichText::new(format_duration(item.track.duration))
                                    .size(11.5)
                                    .color(if is_played { fg(110) } else { fg(150) }),
                            );
                        }
                        if queued {
                            queue_dot(ui, m3(ui.ctx(), ColorRole::Primary));
                        }
                    }
                });
            });
            if resp.clicked() {
                clicked = true;
            }
        });
    if let Some(action) = action {
        if matches!(action, TrackMenuAction::Play) {
            app.player.skip_to(item_idx);
        } else {
            apply_queue_track_menu_action(app, ui.ctx(), &item.track, action);
        }
        return false;
    }
    clicked
}

fn apply_queue_track_menu_action(
    app: &mut App,
    ctx: &egui::Context,
    track: &Track,
    action: TrackMenuAction,
) {
    match action {
        TrackMenuAction::Play => {}
        TrackMenuAction::PlayNext => {
            let title = track.display_title();
            app.play_next_track(track.clone());
            app.toast(format!("Playing {title} next"));
        }
        TrackMenuAction::AddToQueue => {
            let title = track.display_title();
            app.add_to_queue_track(track.clone());
            app.toast(format!("Added {title} to the queue"));
        }
        TrackMenuAction::DownloadLocal => app.queue_local_track_download(ctx, track.clone()),
        TrackMenuAction::DownloadServer => {
            let context = app.player.context.clone().unwrap_or_default();
            app.queue_track_on_server(ctx, &context, track);
        }
        TrackMenuAction::ToggleLike => app.toggle_like(ctx, &track.id),
        TrackMenuAction::GoToAlbum => {
            app.back();
            app.push(Route::Album(track.album_id.clone()));
        }
        TrackMenuAction::GoToArtist => {
            app.back();
            if !track.artist_id.is_empty() {
                app.push(Route::Artist(track.artist_id.clone()));
            } else {
                app.open_remote_artist(ctx, &track.display_artist());
            }
        }
        TrackMenuAction::Similar => app.open_similar(ctx, track.display_artist(), track.display_title()),
    }
}

/// A small accent dot marks a song that was added to the queue by the user.
fn queue_dot(ui: &mut Ui, color: Color32) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(7.0, 14.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.0, color);
    let _ = resp.on_hover_text("Added to queue");
}

/// A queued row shows its duration once its audio is ready (a local file or a
/// cached/preloaded stream), instead of the "Queued" label.
fn queue_item_ready(app: &App, item: &crate::player::QueueItem) -> bool {
    if app.local_path_for_track(&item.track.id).is_some() {
        return true;
    }
    if let Some(video) = item
        .video_id
        .as_deref()
        .filter(|v| crate::model::StreamVideo::is_video_id(v))
    {
        if crate::player::remote::cached_file(video).is_some() {
            return true;
        }
    }
    !app.server_offline
        && app.session.is_some()
        && !item.track.id.starts_with("remote:")
}

/// The Details tab: library metadata for the playing song.
fn details_panel(app: &mut App, ui: &mut Ui, item: &crate::player::QueueItem) {
    ui.label(RichText::new("Details").size(14.0).strong().color(crate::theme::web::text()));
    ui.add_space(8.0);
    let t = &item.track;
    let mut rows: Vec<(&str, String)> = vec![("Title", t.display_title()), ("Artist", t.display_artist())];
    if !t.album.is_empty() {
        rows.push(("Album", t.album.clone()));
    }
    if !t.album_artist.is_empty() {
        rows.push(("Album artist", t.album_artist.clone()));
    }
    if t.duration > 0.0 {
        rows.push(("Duration", format_duration(t.duration)));
    }
    if !t.year.is_empty() {
        rows.push(("Year", t.year.clone()));
    }
    if t.track_number > 0 {
        rows.push(("Track number", t.track_number.to_string()));
    }
    if !t.genre.is_empty() {
        rows.push(("Genre", t.genre.clone()));
    }
    if !t.isrc.is_empty() {
        rows.push(("ISRC", t.isrc.clone()));
    }
    let quality = app.current_quality().label();
    if t.id.starts_with("remote:") {
        rows.push(("Source", "Streamed directly from YouTube".to_string()));
    } else if item.video_id.is_some() {
        rows.push(("Source", "Streamed from YouTube".to_string()));
    } else {
        if !t.codec.is_empty() {
            rows.push(("Format", codec_label(&t.codec)));
        }
        if t.bitrate > 0 {
            rows.push(("Bitrate", format!("{} kbps", kilobits(t.bitrate))));
        }
        if t.sample_rate > 0 {
            rows.push(("Sample rate", format!("{} kHz", kilohertz(t.sample_rate))));
        }
        if t.channels > 0 {
            rows.push(("Channels", t.channels.to_string()));
        }
        if t.size > 0 {
            rows.push(("Size", format!("{:.1} MB", t.size as f64 / (1024.0 * 1024.0))));
        }
        rows.push(("Quality", quality));
    }
    egui::ScrollArea::vertical()
        .id_salt("np-details")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (k, v) in rows {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(k.to_uppercase())
                        .size(10.5)
                        .color(fg(140)),
                );
                ui.add_space(2.0);
                ui.add(egui::Label::new(RichText::new(v).size(15.0).color(crate::theme::web::text())).wrap().selectable(false));
                ui.add_space(6.0);
            }
        });
}

#[allow(dead_code)]
pub fn cover_key_for_track(track: &Track) -> Option<String> {
    track_cover_key(track)
}

/// Vertical equalizer band slider: white thumb, accent fill from 0 dB.
fn eq_slider(
    ui: &mut Ui,
    value: &mut f32,
    limit: f32,
    caption: &str,
    color: Color32,
    height: f32,
    width: f32,
) -> (bool, bool) {
    use egui::Align2;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height + 38.0), Sense::click_and_drag());
    let cx = rect.center().x;
    let track_top = rect.top() + 22.0;
    let track_bot = track_top + height;
    let cy = (track_top + track_bot) * 0.5;
    let track_rect = egui::Rect::from_center_size(egui::pos2(cx, cy), egui::vec2(6.0, height));
    let painter = ui.painter();
    painter.rect_filled(track_rect, CornerRadius::same(4), fg(42));
    painter.line_segment(
        [egui::pos2(cx - 9.0, cy), egui::pos2(cx + 9.0, cy)],
        Stroke::new(1.0, fg(95)),
    );
    let norm = (*value / limit).clamp(-1.0, 1.0);
    let vy = cy - norm * (height * 0.5);
    let fill = egui::Rect::from_min_max(
        egui::pos2(cx - 3.0, vy.min(cy)),
        egui::pos2(cx + 3.0, vy.max(cy)),
    );
    let fill_color = if color == fg(235) { fg(225) } else { color };
    painter.rect_filled(fill, CornerRadius::same(4), fill_color);
    let thumb_scale = if resp.dragged() || resp.hovered() { 7.5 } else { 6.5 };
    painter.circle_filled(egui::pos2(cx, vy), thumb_scale, Color32::WHITE);
    let show_value = resp.dragged() || resp.hovered() || value.abs() > 1e-6;
    painter.text(
        egui::pos2(cx, rect.top() + 6.0),
        Align2::CENTER_CENTER,
        crate::player::equalizer::short_gain(*value),
        crate::theme::semibold(10.5),
        if show_value { fg(235) } else { fg(110) },
    );
    painter.text(
        egui::pos2(cx, rect.bottom() - 8.0),
        Align2::CENTER_CENTER,
        caption,
        crate::theme::semibold(10.5),
        fg(160),
    );
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    if resp.double_clicked() {
        *value = 0.0;
        return (true, true);
    }
    let mut changed = false;
    if (resp.clicked() || resp.dragged()) && height > 1.0 {
        if let Some(p) = resp.interact_pointer_pos() {
            let n = ((cy - p.y) / (height * 0.5)).clamp(-1.0, 1.0);
            *value = crate::player::equalizer::snap_value(n * limit, limit);
            changed = true;
        }
    }
    let commit = resp.drag_stopped() || resp.clicked();
    (changed, commit)
}

/// Equalizer tab: on/off, presets, preamp, ten vertical bands and a response curve,
/// tinted with the playing song's cover palette like the web panel.
fn equalizer_panel(app: &mut App, ui: &mut Ui, palette: Option<crate::ui::palette::CoverPalette>) {
    use crate::player::equalizer::*;
    let accent = palette
        .map(|p| p.primary)
        .unwrap_or_else(|| crate::theme::web::text());
    let mut eq = app.store.settings.equalizer.clone();
    let mut changed = false;
    let mut commit = false;

    egui::ScrollArea::vertical()
        .id_salt("np-equalizer")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space(2.0);
            // Header row: title, experimental badge and enable switch.
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Equalizer")
                        .font(crate::theme::display_semibold(21.0))
                        .color(crate::theme::web::text()),
                );
                ui.add_space(6.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (trect, tresp) = ui.allocate_exact_size(egui::vec2(108.0, 36.0), Sense::click());
                    let bg = if tresp.hovered() { fg(30) } else { fg(20) };
                    ui.painter().rect_filled(trect, CornerRadius::same(18), bg);
                    let sw_rect = egui::Rect::from_min_size(egui::pos2(trect.left() + 6.0, trect.center().y - 13.0), egui::vec2(46.0, 26.0));
                    let sw_bg = if eq.enabled { accent } else { fg(70) };
                    ui.painter().rect_filled(sw_rect, CornerRadius::same(13), sw_bg);
                    let knob_x = if eq.enabled { sw_rect.right() - 13.0 } else { sw_rect.left() + 13.0 };
                    ui.painter().circle_filled(egui::pos2(knob_x, sw_rect.center().y), 9.0, Color32::WHITE);
                    ui.painter().text(
                        egui::pos2(trect.left() + 60.0, trect.center().y),
                        egui::Align2::LEFT_CENTER,
                        if eq.enabled { "On" } else { "Off" },
                        crate::theme::semibold(13.0),
                        fg(235),
                    );
                    if tresp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if tresp.on_hover_text("Turn the equalizer on or off").clicked() {
                        eq.enabled = !eq.enabled;
                        changed = true;
                        commit = true;
                    }
                });
            });
            ui.add_space(10.0);
            // Preset row: preset menu and reset.
            ui.horizontal(|ui| {
                let (prect, presp) = ui.allocate_exact_size(egui::vec2(190.0, 34.0), Sense::click());
                ui.painter().rect_filled(prect, CornerRadius::same(17), if presp.hovered() { fg(34) } else { fg(22) });
                ui.painter().text(
                    egui::pos2(prect.left() + 14.0, prect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Preset",
                    crate::theme::semibold(13.0),
                    fg(150),
                );
                ui.painter().text(
                    egui::pos2(prect.left() + 72.0, prect.center().y),
                    egui::Align2::LEFT_CENTER,
                    eq.preset_label(),
                    crate::theme::semibold(13.0),
                    fg(240),
                );
                paint_icon(
                    ui,
                    egui::Rect::from_center_size(egui::pos2(prect.right() - 18.0, prect.center().y), Vec2::splat(16.0)),
                    "chevron-down",
                    fg(170),
                );
                if presp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let presp = presp.on_hover_text("Choose an equalizer preset");
                egui::Popup::menu(&presp).show(|ui| {
                    ui.set_min_width(208.0);
                    ui.set_max_width(208.0);
                    for (id, label, gains) in PRESETS {
                        let active = eq.preset == id;
                        let mut button = MaterialButton::text(label)
                            .full_width()
                            .text_color(if active { accent } else { fg(235) });
                        if active {
                            button = button.trailing_icon("check").trailing_color(accent);
                        }
                        if ui.add(button).clicked() {
                            eq.gains = gains;
                            eq.preset = id.to_string();
                            changed = true;
                            commit = true;
                            ui.close();
                        }
                    }
                    if eq.preset == "custom" {
                        let mut button = MaterialButton::text("Custom")
                            .full_width()
                            .text_color(accent)
                            .trailing_icon("check")
                            .trailing_color(accent);
                        if ui.add(button).clicked() {
                            ui.close();
                        }
                    }
                });
                ui.add_space(4.0);
                let reset = ui.add_enabled(
                    !eq.is_default(),
                    MaterialButton::text("Reset").leading_icon("refresh").text_color(fg(200)),
                );
                if reset.clicked() {
                    eq.reset();
                    changed = true;
                    commit = true;
                }
            });
            ui.add_space(12.0);

            let band_h = if ui.available_height() < 470.0 { 132.0 } else { 168.0 };
            let inner_w = ui.available_width().max(300.0);
            let card_h = band_h + 38.0 + 28.0;
            let (card, _) = ui.allocate_exact_size(egui::vec2(inner_w, card_h), Sense::hover());
            ui.painter().rect_filled(card, CornerRadius::same(18), fg(14));
            ui.painter().rect_stroke(card, CornerRadius::same(18), Stroke::new(1.0, fg(30)), egui::StrokeKind::Inside);
            let inner = card.shrink2(egui::vec2(12.0, 14.0));
            let mut content = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            content.spacing_mut().item_spacing.x = 8.0;
            let pre_w = 40.0;
            let pre = eq_slider(&mut content, &mut eq.preamp, PREAMP_LIMIT, "Pre", if eq.enabled { accent } else { fg(150) }, band_h, pre_w);
            changed |= pre.0;
            commit |= pre.1;
            let (sep_rect, _) = content.allocate_exact_size(egui::vec2(1.0, band_h + 26.0), Sense::hover());
            content.painter().rect_filled(sep_rect, CornerRadius::ZERO, fg(32));
            let bands_w = (inner.width() - pre_w - 1.0 - 16.0).max(180.0);
            let (bands_rect, _) = content.allocate_exact_size(egui::vec2(bands_w, band_h + 38.0), Sense::hover());
            // Response curve behind the band sliders.
            let curve_color = if eq.enabled { accent } else { fg(150) };
            if bands_rect.width() > 20.0 {
                let col_w = bands_rect.width() / BANDS.len() as f32;
                let plot_top = bands_rect.top() + 22.0;
                let plot_h = band_h;
                let cy = plot_top + plot_h * 0.5;
                // Smooth curve through each band value, so the line meets every knob.
                let band_pts: Vec<egui::Pos2> = BANDS
                    .iter()
                    .enumerate()
                    .map(|(i, _)| {
                        let x = bands_rect.left() + col_w * (i as f32 + 0.5);
                        let db = eq.gains[i].clamp(-GAIN_LIMIT, GAIN_LIMIT);
                        let y = cy - (db / GAIN_LIMIT) * (plot_h * 0.5);
                        egui::pos2(x, y)
                    })
                    .collect();
                let mut points: Vec<egui::Pos2> = Vec::new();
                for i in 0..band_pts.len() - 1 {
                    let p0 = band_pts[i];
                    let p1 = band_pts[i + 1];
                    let prev = if i > 0 { band_pts[i - 1] } else { p0 };
                    let next = if i + 2 < band_pts.len() { band_pts[i + 2] } else { p1 };
                    let m0 = (p1.y - prev.y) / (p1.x - prev.x).max(0.001);
                    let m1 = (next.y - p0.y) / (next.x - p0.x).max(0.001);
                    let dx = p1.x - p0.x;
                    let steps = 16;
                    for s in 0..=steps {
                        if i > 0 && s == 0 {
                            continue;
                        }
                        let t = s as f32 / steps as f32;
                        let t2 = t * t;
                        let t3 = t2 * t;
                        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
                        let h10 = t3 - 2.0 * t2 + t;
                        let h01 = -2.0 * t3 + 3.0 * t2;
                        let h11 = t3 - t2;
                        let y = h00 * p0.y + h10 * dx * m0 + h01 * p1.y + h11 * dx * m1;
                        points.push(egui::pos2(p0.x + t * dx, y.clamp(plot_top, plot_top + plot_h)));
                    }
                }
                let fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if eq.enabled { 34 } else { 14 });
                let mut mesh = egui::Mesh::default();
                for pair in points.windows(2) {
                    let idx = mesh.vertices.len() as u32;
                    mesh.colored_vertex(pair[0], fill);
                    mesh.colored_vertex(pair[1], fill);
                    mesh.colored_vertex(egui::pos2(pair[1].x, cy), fill);
                    mesh.colored_vertex(egui::pos2(pair[0].x, cy), fill);
                    mesh.add_triangle(idx, idx + 1, idx + 2);
                    mesh.add_triangle(idx, idx + 2, idx + 3);
                }
                ui.painter().add(egui::Shape::mesh(mesh));
                let line = Stroke::new(2.0, Color32::from_rgba_unmultiplied(curve_color.r(), curve_color.g(), curve_color.b(), if eq.enabled { 225 } else { 110 }));
                ui.painter().add(egui::Shape::line(points, line));
            }
            let mut bui = content.new_child(
                egui::UiBuilder::new()
                    .max_rect(bands_rect)
                    .layout(Layout::left_to_right(Align::Min)),
            );
            bui.spacing_mut().item_spacing.x = 0.0;
            let band_w = (bands_rect.width() / BANDS.len() as f32).max(18.0);
            for i in 0..BANDS.len() {
                let fill = if eq.enabled { accent } else { fg(150) };
                let (c, m) = bui.allocate_ui_with_layout(
                    egui::vec2(band_w, band_h + 38.0),
                    Layout::top_down(Align::Center),
                    |ui| {
                        eq_slider(
                            ui,
                            &mut eq.gains[i],
                            GAIN_LIMIT,
                            &format_frequency(BANDS[i].frequency),
                            fill,
                            band_h,
                            band_w,
                        )
                    },
                ).inner;
                changed |= c;
                commit |= m;
            }
            ui.add_space(8.0);
            let hint = if eq.enabled && eq.preamp > 0.0 {
                "Preamp is boosted. Lower it if the sound clips.".to_string()
            } else if eq.enabled {
                "Adjust the bands or choose a preset.".to_string()
            } else {
                "Turn the equalizer on to shape the sound.".to_string()
            };
            ui.label(RichText::new(hint).size(12.5).color(fg(150)));
        });

    eq.snap_gain();
    if changed {
        app.store.settings.equalizer = eq;
        app.audio.set_equalizer(&app.store.settings.equalizer);
    }
    if commit {
        app.save();
    }
}
