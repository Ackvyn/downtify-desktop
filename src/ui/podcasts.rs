//! Podcasts — subscriptions, show search and episode downloads, like the web
//! PodcastsView and PodcastShowView. The server stores shows and files.

use crate::app::{value_int, value_text, App, Route};
use crate::theme::web as t;
use crate::ui::web_widgets::{MaterialButton, MaterialIconButton};
use crate::ui::{cover_image_icon, media_grid};
use eframe::egui::{self, Align, Layout, RichText, Sense, Stroke, Ui};
use serde_json::Value;

fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).font(crate::theme::display(32.0)).color(t::text()));
    ui.add_space(2.0);
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).size(13.5).color(t::muted()));
    }
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(t::surface())
        .stroke(Stroke::new(1.0, t::line2()))
        .shadow(t::shadow_cover())
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn cover_key(url: &str) -> Option<String> {
    (!url.trim().is_empty()).then(|| format!("url:{url}"))
}

fn chip(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let font = if selected { crate::theme::semibold(13.0) } else { crate::theme::medium(13.0) };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t::text());
    let w = galley.size().x + 24.0;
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

fn empty_state(ui: &mut Ui, icon_name: &str, title: &str, body: &str) {
    card(ui, |ui| {
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 22.0, t::surface2());
            let ir = egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0));
            crate::ui::icons::paint_icon(ui, ir, icon_name, t::muted());
            ui.add_space(10.0);
            ui.label(RichText::new(title).font(crate::theme::semibold(16.0)).color(t::text()));
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(RichText::new(body).size(13.0).color(t::muted()))
                    .wrap()
                    .selectable(false),
            );
        });
    });
}

fn retention_label(n: i64) -> String {
    match n {
        0 => "Every new episode".into(),
        v => format!("Latest {v}"),
    }
}

fn interval_label(m: i64) -> String {
    match m {
        60 => "Every hour".into(),
        180 => "Every 3 hours".into(),
        360 => "Every 6 hours".into(),
        720 => "Every 12 hours".into(),
        1440 => "Every day".into(),
        v => format!("Every {v} min"),
    }
}

fn retention_options() -> [i64; 6] {
    [0, 1, 3, 5, 10, 25]
}

fn interval_options() -> [i64; 5] {
    [60, 180, 360, 720, 1440]
}

fn selector_row(ui: &mut Ui, label: &str, options: &[i64], value: i64, text_of: impl Fn(i64) -> String) -> Option<i64> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new(label).size(12.5).color(t::muted()));
        for opt in options {
            if chip(ui, &text_of(*opt), *opt == value) && *opt != value {
                picked = Some(*opt);
            }
        }
    });
    picked
}

fn episode_date(raw: &str) -> String {
    raw.get(..10).unwrap_or(raw).to_string()
}

fn fmt_duration(seconds: f64) -> String {
    let secs = seconds.max(0.0).round() as i64;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m} min")
    }
}

fn fmt_time(seconds: f64) -> String {
    let secs = seconds.max(0.0).round() as i64;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn show(app: &mut App, ui: &mut Ui) {
    if !app.podcasts.loaded && !app.podcasts.loading && app.podcasts.error.is_none() {
        app.load_podcasts(ui.ctx(), false);
    }
    let ctx = ui.ctx().clone();
    egui::ScrollArea::vertical()
        .id_salt("podcasts-page")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            page_header(
                ui,
                "Podcasts",
                "Subscribe to a show and its new episodes download on their own.",
            );
            ui.add_space(16.0);

            card(ui, |ui| {
                ui.label(
                    RichText::new("Add a podcast")
                        .font(crate::theme::semibold(15.0))
                        .color(t::text()),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new("Paste an RSS feed URL, a Spotify show or episode link, or type a name to search.")
                        .size(13.0)
                        .color(t::muted()),
                );
                ui.add_space(12.0);
                let mut submit = false;
                let is_link = app.podcasts.query.trim().starts_with("http://")
                    || app.podcasts.query.trim().starts_with("https://");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let field_w = (ui.available_width() - 110.0).max(160.0);
                    egui::Frame::new()
                        .fill(t::bg())
                        .stroke(Stroke::new(1.0, t::line2()))
                        .corner_radius(egui::CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(12, 0))
                        .show(ui, |ui| {
                            ui.set_width(field_w - 26.0);
                            ui.set_height(40.0);
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.add(crate::ui::icon("search").size(17.0).color(t::faint()));
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut app.podcasts.query)
                                        .frame(egui::Frame::NONE)
                                        .margin(egui::Margin::symmetric(0, 0))
                                        .vertical_align(Align::Center)
                                        .hint_text(
                                            RichText::new("RSS feed, Spotify link, or a show name")
                                                .size(13.5)
                                                .color(t::faint()),
                                        )
                                        .text_color(t::text())
                                        .font(egui::FontId::proportional(13.5))
                                        .desired_width(field_w - 70.0),
                                );
                                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    submit = true;
                                }
                            });
                        });
                    let can = !app.podcasts.query.trim().is_empty()
                        && !app.podcasts.searching
                        && !app.podcasts.resolving;
                    if ui
                        .add_enabled(
                            can,
                            MaterialButton::filled("Find").leading_icon("search"),
                        )
                        .clicked()
                    {
                        submit = true;
                    }
                });
                if submit {
                    let query = app.podcasts.query.trim().to_string();
                    if is_link {
                        app.podcast_resolve(&ctx, query);
                    } else {
                        app.podcast_search(&ctx);
                    }
                }
                if app.podcasts.searching {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Searching…").size(12.5).color(t::muted()));
                }
                if app.podcasts.resolving {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Reading the feed…").size(12.5).color(t::muted()));
                }
                if let Some(err) = app.podcasts.search_error.clone().or_else(|| app.podcasts.resolve_error.clone()) {
                    ui.add_space(8.0);
                    ui.label(RichText::new(err).size(13.0).color(t::danger()));
                }

                if !app.podcasts.results.is_empty() {
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);
                    let mut pick: Option<String> = None;
                    for row in app.podcasts.results.clone() {
                        if preview_row(app, ui, &row) {
                            pick = Some(value_text(&row, "feed_url"));
                        }
                    }
                    if let Some(url) = pick {
                        if !url.is_empty() {
                            app.podcast_resolve(&ctx, url);
                        }
                    }
                }

                if let Some(resolved) = app.podcasts.resolved.clone() {
                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(12.0);
                    let show = resolved.get("show").cloned().unwrap_or(Value::Null);
                    let episodes = resolved.get("episodes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    let already = resolved
                        .get("already_subscribed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        cover_image_icon(
                            app,
                            ui,
                            cover_key(&value_text(&show, "artwork_url")).as_deref(),
                            56.0,
                            10,
                            "mic",
                        );
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() - 8.0).max(120.0));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(value_text(&show, "name"))
                                        .font(crate::theme::semibold(16.0))
                                        .color(t::text()),
                                )
                                .truncate(),
                            );
                            let author = value_text(&show, "author");
                            let sub = if !author.is_empty() && !episodes.is_empty() {
                                format!("{} · {} episodes", author, episodes.len())
                            } else if !episodes.is_empty() {
                                format!("{} episodes", episodes.len())
                            } else {
                                author
                            };
                            ui.add(
                                egui::Label::new(RichText::new(sub).size(13.0).color(t::muted())).truncate(),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    if already {
                        ui.horizontal(|ui| {
                            ui.add(crate::ui::icon("check-circle").size(16.0).color(t::accent()));
                            ui.label(
                                RichText::new("You already subscribe to this show.")
                                    .size(13.0)
                                    .color(t::muted()),
                            );
                        });
                    } else {
                        if let Some(v) = selector_row(
                            ui,
                            "Keep",
                            &retention_options(),
                            app.podcasts.retention,
                            retention_label,
                        ) {
                            app.podcasts.retention = v;
                        }
                        ui.add_space(6.0);
                        if let Some(v) = selector_row(
                            ui,
                            "Check for new episodes",
                            &interval_options(),
                            app.podcasts.interval,
                            interval_label,
                        ) {
                            app.podcasts.interval = v;
                        }
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let can = !app.podcasts.subscribing;
                            if ui
                                .add_enabled(
                                    can,
                                    MaterialButton::filled("Subscribe").leading_icon("mic"),
                                )
                                .clicked()
                            {
                                app.podcast_subscribe(&ctx);
                            }
                            if app.podcasts.subscribing {
                                ui.label(RichText::new("Subscribing…").size(12.5).color(t::muted()));
                            }
                            if ui.add(MaterialButton::text("Cancel")).clicked() {
                                app.podcasts.resolved = None;
                                app.podcasts.resolve_error = None;
                            }
                        });
                    }
                }
            });
            ui.add_space(18.0);

            if app.podcasts.loading && app.podcasts.shows.is_empty() {
                crate::ui::skeleton_card_grid(ui, 8, 150.0, 150.0, false, 2);
            } else if let Some(err) = &app.podcasts.error {
                if app.podcasts.shows.is_empty() {
                    ui.label(RichText::new(format!("Could not load podcasts: {err}")).size(13.5).color(t::muted()));
                    ui.add_space(8.0);
                    if ui.add(MaterialButton::filled_tonal("Try again")).clicked() {
                        app.load_podcasts(&ctx, true);
                    }
                }
            }
            if !app.podcasts.shows.is_empty() {
                let shows = app.podcasts.shows.clone();
                let ctx = ui.ctx().clone();
                media_grid(ui, shows.len(), 20.0, 28.0, 150.0, 56.0, |ui, i, w| {
                    let show = &shows[i];
                    let id = value_int(show, "id");
                    let title = value_text(show, "name");
                    let author = value_text(show, "author");
                    let eps = value_int(show, "episode_count");
                    let downloaded = value_int(show, "downloaded_count");
                    let sub = if !author.is_empty() {
                        author
                    } else {
                        format!("{eps} episodes")
                    };
                    let mut open = false;
                    ui.allocate_ui_with_layout(
                        egui::vec2(w, w + 56.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(w);
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, w), Sense::click());
                            if resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let mut child = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(rect)
                                    .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
                            );
                            cover_image_icon(
                                app,
                                &mut child,
                                cover_key(&value_text(show, "artwork_url")).as_deref(),
                                w,
                                12,
                                "mic",
                            );
                            if resp.clicked() {
                                open = true;
                            }
                            ui.add_space(4.0);
                            let title_resp = ui.add(
                                egui::Label::new(
                                    RichText::new(&title).size(14.0).strong().color(t::text()),
                                )
                                .truncate()
                                .selectable(false)
                                .sense(Sense::click()),
                            );
                            if title_resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if title_resp.clicked() {
                                open = true;
                            }
                            ui.add(
                                egui::Label::new(RichText::new(sub).size(12.0).color(t::muted()))
                                    .truncate()
                                    .selectable(false),
                            );
                            if downloaded > 0 {
                                ui.label(
                                    RichText::new(format!("{downloaded} downloaded"))
                                        .size(11.0)
                                        .color(t::accent()),
                                );
                            }
                        },
                    );
                    if open && id > 0 {
                        app.push(Route::PodcastShow(id));
                        app.load_podcast_show(&ctx, id, false);
                    }
                });
            } else if !app.podcasts.loading && app.podcasts.error.is_none() {
                empty_state(
                    ui,
                    "mic",
                    "No podcasts yet",
                    "Subscribe to a show above and its episodes show up here.",
                );
            }
        });
}

/// One search result row. Returns true when clicked.
fn preview_row(app: &mut App, ui: &mut Ui, row: &Value) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 60.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().rect_filled(rect, egui::CornerRadius::same(10), t::surface2());
    }
    let cover = egui::Rect::from_min_size(egui::pos2(rect.left() + 8.0, rect.center().y - 22.0), egui::vec2(44.0, 44.0));
    let key = cover_key(&value_text(row, "artwork_url"));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(cover)
            .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
    );
    cover_image_icon(app, &mut child, key.as_deref(), 44.0, 8, "mic");
    let name = value_text(row, "name");
    ui.painter().text(
        egui::pos2(cover.right() + 12.0, rect.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        name,
        crate::theme::semibold(14.0),
        t::text(),
    );
    ui.painter().text(
        egui::pos2(cover.right() + 12.0, rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        value_text(row, "author"),
        crate::theme::medium(12.5),
        t::muted(),
    );
    crate::ui::icons::paint_icon(
        ui,
        egui::Rect::from_center_size(egui::pos2(rect.right() - 20.0, rect.center().y), egui::vec2(18.0, 18.0)),
        "chevron-right",
        t::faint(),
    );
    resp.clicked()
}

pub fn show_page(app: &mut App, ui: &mut Ui, id: i64) {
    app.load_podcast_show(ui.ctx(), id, false);
    let ctx = ui.ctx().clone();
    egui::ScrollArea::vertical()
        .id_salt(("podcast-show", id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if app.podcasts.detail_id != Some(id) {
                return;
            }
            let Some(show) = app.podcasts.show_detail.clone() else {
                if app.podcasts.detail_loading {
                    ui.label(RichText::new("Loading podcast…").size(14.0).color(t::muted()));
                } else if let Some(err) = &app.podcasts.detail_error {
                    ui.label(RichText::new(format!("Could not load this podcast: {err}")).size(14.0).color(t::muted()));
                    ui.add_space(8.0);
                    if ui.add(MaterialButton::filled_tonal("Try again")).clicked() {
                        app.load_podcast_show(&ctx, id, true);
                    }
                }
                return;
            };
            let name = value_text(&show, "name");
            let author = value_text(&show, "author");
            let description = value_text(&show, "description");
            let artwork = value_text(&show, "artwork_url");
            let episodes = app.podcasts.episodes.clone();
            let downloaded: Vec<Value> = episodes
                .iter()
                .filter(|e| !value_text(e, "filename").is_empty())
                .cloned()
                .collect();

            // Hero.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                cover_image_icon(app, ui, cover_key(&artwork).as_deref(), 160.0, 18, "mic");
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 8.0).max(240.0));
                    ui.label(
                        RichText::new("PODCAST")
                            .font(crate::theme::semibold(11.0))
                            .color(t::faint()),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(&name)
                            .font(crate::theme::display(30.0))
                            .color(t::text()),
                    );
                    let sub = if author.is_empty() {
                        format!("{} episodes", episodes.len())
                    } else {
                        format!("{} · {} episodes", author, episodes.len())
                    };
                    ui.label(RichText::new(sub).size(13.0).color(t::muted()));
                    ui.add_space(12.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let is_playing = app
                            .podcasts
                            .playing_episode
                            .map(|ep| downloaded.iter().any(|e| value_int(e, "id") == ep))
                            .unwrap_or(false);
                        let has_eps = !downloaded.is_empty();
                        let play_label = if is_playing { "Pause" } else { "Play" };
                        let play_icon = if is_playing { "pause" } else { "play_arrow" };
                        if ui
                            .add_enabled(
                                has_eps,
                                MaterialButton::filled(play_label).leading_icon(play_icon),
                            )
                            .clicked()
                        {
                            if is_playing {
                                if let Some(playing_id) = app.podcasts.playing_episode {
                                    if let Some(ep) = episodes
                                        .iter()
                                        .find(|e| value_int(e, "id") == playing_id)
                                        .cloned()
                                    {
                                        app.play_podcast_episode(&ctx, id, &ep);
                                    }
                                }
                            } else if let Some(first) = downloaded.first().cloned() {
                                app.play_podcast_episode(&ctx, id, &first);
                            }
                        }
                        if app.podcasts.show_busy {
                            ui.label(RichText::new("Saving…").size(12.5).color(t::muted()));
                        }
                        if ui
                            .add(MaterialButton::text("Unsubscribe").leading_icon("trash"))
                            .clicked()
                        {
                            app.podcasts.confirm_unsubscribe = true;
                        }
                    });
                    ui.add_space(10.0);
                    let retention = app.podcasts.retention;
                    if let Some(v) = selector_row(
                        ui,
                        "Keep",
                        &retention_options(),
                        retention,
                        retention_label,
                    ) {
                        app.podcasts.retention = v;
                        let enabled = show.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
                        app.podcast_update_show(
                            &ctx,
                            id,
                            serde_json::json!({ "retention": v, "enabled": enabled }),
                        );
                    }
                    ui.add_space(6.0);
                    let enabled = show.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
                    if ui
                        .add(
                            MaterialButton::outlined(if enabled {
                                "Checking for episodes: On"
                            } else {
                                "Checking for episodes: Off"
                            })
                            .leading_icon("refresh"),
                        )
                        .clicked()
                    {
                        app.podcast_update_show(
                            &ctx,
                            id,
                            serde_json::json!({ "enabled": !enabled }),
                        );
                    }
                });
            });
            if !description.is_empty() {
                ui.add_space(14.0);
                ui.add(
                    egui::Label::new(RichText::new(description).size(13.5).color(t::muted()))
                        .wrap()
                        .selectable(false),
                );
            }
            ui.add_space(18.0);

            if app.podcasts.detail_loading && episodes.is_empty() {
                crate::ui::skeleton_track_rows(ui, 6);
                return;
            }
            if episodes.is_empty() {
                empty_state(
                    ui,
                    "mic",
                    "No episodes yet",
                    "New episodes appear here after the server checks the feed.",
                );
                return;
            }
            let mut action_play: Option<Value> = None;
            let mut action_download: Option<i64> = None;
            let mut action_played: Option<(i64, bool)> = None;
            let mut action_remove: Option<i64> = None;
            let playing_id = app.podcasts.playing_episode;
            for ep in &episodes {
                let ep_id = value_int(ep, "id");
                let title = value_text(ep, "title");
                let filename = value_text(ep, "filename");
                let downloaded = !filename.is_empty();
                let busy = app.podcasts.episode_busy.contains(&ep_id);
                let is_playing = playing_id == Some(ep_id);
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 68.0),
                    Sense::hover(),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(egui::vec2(8.0, 4.0)))
                        .layout(Layout::left_to_right(Align::Center)),
                );
                child.spacing_mut().item_spacing.x = 10.0;
                // Left play or download button.
                let (btn_rect, btn_resp) = child.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::click());
                if btn_resp.hovered() {
                    child.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if downloaded {
                    child.painter().add(egui::Shape::Rect(
                        t::shadow_accent().as_shape(btn_rect, egui::CornerRadius::same(255)),
                    ));
                    child.painter().circle_filled(btn_rect.center(), 20.0, t::accent());
                    let ic = if is_playing { "pause" } else { "play_arrow" };
                    crate::ui::icons::paint_icon(
                        &child,
                        egui::Rect::from_center_size(btn_rect.center(), egui::vec2(17.0, 17.0)),
                        ic,
                        t::on_accent(),
                    );
                    if btn_resp.clicked() {
                        action_play = Some(ep.clone());
                    }
                } else {
                    if btn_resp.hovered() {
                        child.painter().rect_filled(btn_rect, egui::CornerRadius::same(10), t::surface2());
                    }
                    crate::ui::icons::paint_icon(
                        &child,
                        egui::Rect::from_center_size(btn_rect.center(), egui::vec2(18.0, 18.0)),
                        "download",
                        t::muted(),
                    );
                    if btn_resp.clicked() && !busy {
                        action_download = Some(ep_id);
                    }
                }
                let text_w = (child.available_width() - 240.0).max(120.0);
                let mut info = child.new_child(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_min_size(
                            child.cursor().min,
                            egui::vec2(text_w, 60.0),
                        ))
                        .layout(Layout::top_down(Align::LEFT)),
                );
                info.set_width(text_w);
                info.add_space(8.0);
                info.add(
                    egui::Label::new(
                        RichText::new(&title).size(14.0).strong().color(t::text()),
                    )
                    .truncate()
                    .selectable(false),
                );
                let mut meta = Vec::new();
                let published = value_text(ep, "published_at");
                if !published.is_empty() {
                    meta.push(episode_date(&published));
                }
                let dur = ep.get("duration_seconds").and_then(|v| v.as_f64()).unwrap_or(0.0);
                if dur > 0.0 {
                    meta.push(fmt_duration(dur));
                }
                let played = ep.get("played").and_then(|v| v.as_bool()).unwrap_or(false);
                if played {
                    meta.push("Played".to_string());
                } else {
                    let pos = ep.get("position_seconds").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    if pos >= 5.0 && (dur <= 0.0 || pos < dur - 5.0) {
                        meta.push(format!("Resume at {}", fmt_time(pos)));
                    }
                }
                info.add(
                    egui::Label::new(
                        RichText::new(meta.join(" · ")).size(12.0).color(t::muted()),
                    )
                    .truncate()
                    .selectable(false),
                );
                child.add_space(10.0);
                if busy {
                    child.add(egui::Spinner::new().size(16.0).color(t::muted()));
                }
                // Right-side actions.
                child.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if downloaded {
                        if ui
                            .add(
                                MaterialIconButton::standard("trash")
                                    .label("Remove download")
                                    .icon_color(t::muted()),
                            )
                            .clicked()
                        {
                            action_remove = Some(ep_id);
                        }
                    }
                    if ui
                        .add(
                            MaterialIconButton::standard(if played { "check-circle" } else { "check" })
                                .label(if played { "Mark unplayed" } else { "Mark played" })
                                .icon_color(if played { t::accent() } else { t::muted() }),
                        )
                        .clicked()
                    {
                        action_played = Some((ep_id, !played));
                    }
                    if downloaded {
                        ui.label(RichText::new("Downloaded").size(11.5).color(t::accent()));
                    }
                });
                ui.add_space(2.0);
            }

            if let Some(ep) = action_play {
                app.play_podcast_episode(&ctx, id, &ep);
            }
            if let Some(ep_id) = action_download {
                app.podcast_download_episode(&ctx, id, ep_id);
            }
            if let Some((ep_id, played)) = action_played {
                app.podcast_set_played(&ctx, id, ep_id, played);
            }
            if let Some(ep_id) = action_remove {
                app.podcasts.confirm_episode = Some(ep_id);
            }
        });

    // Remove-download confirmation.
    if let Some(ep_id) = app.podcasts.confirm_episode {
        let ep_title = app
            .podcasts
            .episodes
            .iter()
            .find(|e| value_int(e, "id") == ep_id)
            .map(|e| value_text(e, "title"))
            .unwrap_or_else(|| "this episode".into());
        let mut close = false;
        let mut remove = false;
        egui::Window::new("Remove download?")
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
                    RichText::new(format!(
                        "Remove “{ep_title}” from this computer? It stays in the episode list and is not downloaded again."
                    ))
                    .size(13.0)
                    .color(t::muted()),
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui.add(MaterialButton::filled_tonal("Cancel")).clicked() {
                        close = true;
                    }
                    if ui
                        .add(MaterialButton::filled("Remove download").leading_icon("trash"))
                        .clicked()
                    {
                        remove = true;
                    }
                });
            });
        if close {
            app.podcasts.confirm_episode = None;
        }
        if remove {
            app.podcasts.confirm_episode = None;
            app.podcast_delete_episode(&ctx, id, ep_id);
        }
    }

    // Unsubscribe confirmation.
    if app.podcasts.confirm_unsubscribe {
        let mut close = false;
        let mut keep = false;
        let mut remove = false;
        egui::Window::new("Unsubscribe?")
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
                ui.set_width(380.0);
                ui.label(
                    RichText::new("Stop downloading new episodes? You can keep the episodes already on disk or remove them too.")
                        .size(13.0)
                        .color(t::muted()),
                );
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.add(MaterialButton::filled_tonal("Cancel")).clicked() {
                        close = true;
                    }
                    if ui.add(MaterialButton::filled("Unsubscribe & keep files")).clicked() {
                        keep = true;
                    }
                    if ui.add(MaterialButton::text("Unsubscribe & delete files")).clicked() {
                        remove = true;
                    }
                });
            });
        if close {
            app.podcasts.confirm_unsubscribe = false;
        }
        if keep || remove {
            app.podcasts.confirm_unsubscribe = false;
            app.podcast_unsubscribe(&ctx, id, keep);
        }
    }
}

