//! Remote artist and album pages, like the web ArtistView and AlbumView.
//! Artist and album data comes from Deezer's public API on this computer.
//! Only the last opened page is kept in memory, for ten minutes.

use crate::app::{AlbumCheck, App, Route, SearchFilter};
use crate::model::*;
use crate::ui::search::remote_song_list;
use crate::ui::web_widgets::{MaterialButton, MaterialIconButton};
use crate::ui::{cover_image, cover_image_icon, m3, tab_row};
use crate::theme::web as theme;
use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Ui};
use egui_material3::tokens::ColorRole;

fn cover_key(url: &str) -> Option<String> {
    (!url.trim().is_empty()).then(|| format!("url:{url}"))
}

fn compact_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn minutes(seconds: u32) -> u32 {
    seconds / 60
}

/// Page key for an album row: Deezer id, album link, or a Deezer search.
pub fn album_open_key(album: &RemoteAlbum) -> String {
    album.page_key()
}

pub fn open_album(app: &mut App, ctx: &egui::Context, album: &RemoteAlbum) {
    app.open_remote_album(ctx, album_open_key(album));
}

/// Small green check badge drawn on a cover corner.
fn draw_check_badge(ui: &mut Ui, cover: egui::Rect) {
    let center = egui::pos2(cover.max.x - 14.0, cover.min.y + 14.0);
    ui.painter().add(egui::Shape::Rect(
        theme::shadow_accent().as_shape(
            egui::Rect::from_center_size(center, egui::vec2(20.0, 20.0)),
            egui::CornerRadius::same(255),
        ),
    ));
    ui.painter().circle_filled(center, 10.0, theme::accent());
    let badge = egui::Rect::from_center_size(center, egui::vec2(13.0, 13.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(badge)
            .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
    );
    child.add(crate::ui::icon("check").size(13.0).color(theme::on_accent()));
}

/// Album card in the web grid style. A click on the cover opens the album.
/// The round badge on the cover shows a green check when every song is in
/// the library, or a download button that queues only the missing songs.
pub fn album_card(app: &mut App, ui: &mut Ui, album: &RemoteAlbum, width: f32) {
    let check = app.album_card_status(ui.ctx(), album);
    let complete = check == AlbumCheck::Complete;
    let mut open = false;
    let mut download = false;
    let card_h = width + 50.0;
    let (card_rect, _) = ui.allocate_exact_size(egui::vec2(width, card_h), Sense::hover());
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(card_rect)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.set_width(width);
            let (cover_rect, cover_resp) = ui.allocate_exact_size(egui::vec2(width, width), Sense::click());
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(cover_rect)
                    .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
            );
            cover_image(app, &mut child, cover_key(&album.cover_url).as_deref(), width, 12);
            let badge_center = egui::pos2(cover_rect.max.x - 20.0, cover_rect.min.y + 20.0);
            let badge_rect = egui::Rect::from_center_size(badge_center, egui::vec2(28.0, 28.0));
            let badge_resp = ui.interact(badge_rect, ui.id().with(("album-badge", album.page_key())), Sense::click());
            let badge_hover = badge_resp.hovered();
            if complete {
                ui.painter().add(egui::Shape::Rect(
                    theme::shadow_accent().as_shape(
                        egui::Rect::from_center_size(badge_center, egui::vec2(28.0, 28.0)),
                        egui::CornerRadius::same(255),
                    ),
                ));
                ui.painter().circle_filled(badge_center, 14.0, theme::accent());
                let mut badge_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_center_size(badge_center, egui::vec2(16.0, 16.0)))
                        .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
                );
                badge_ui.add(crate::ui::icon("check").size(15.0).color(theme::on_accent()));
            } else if let AlbumCheck::Partial { .. } = check {
                // Some songs are in the library: a half-filled badge, distinct
                // from the complete check and the download arrow.
                ui.painter().circle_filled(badge_center, 14.0, egui::Color32::from_black_alpha(190));
                ui.painter().circle_stroke(badge_center, 14.0, egui::Stroke::new(1.0, theme::warning()));
                let mut badge_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_center_size(badge_center, egui::vec2(16.0, 16.0)))
                        .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
                );
                let color = if badge_hover { theme::text() } else { theme::warning() };
                badge_ui.add(crate::ui::icon("contrast").size(16.0).color(color));
            } else {
                ui.painter().circle_filled(badge_center, 14.0, egui::Color32::from_black_alpha(190));
                ui.painter().circle_stroke(badge_center, 14.0, egui::Stroke::new(1.0, theme::line3()));
                let mut badge_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_center_size(badge_center, egui::vec2(16.0, 16.0)))
                        .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
                );
                let color = if badge_hover { theme::accent() } else { theme::text() };
                badge_ui.add(crate::ui::icon("download").size(15.0).color(color));
            }
            if badge_hover {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                match check {
                    AlbumCheck::Complete => {
                        let _ = badge_resp.clone().on_hover_text("All songs are in your library");
                    }
                    AlbumCheck::Partial { have, total } => {
                        let _ = badge_resp.clone().on_hover_text(format!(
                            "{have} of {total} songs are in your library · Click to download the rest"
                        ));
                    }
                    AlbumCheck::Missing => {
                        let _ = badge_resp.clone().on_hover_text("Download missing songs");
                    }
                }
            } else if cover_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if badge_resp.clicked() {
                if complete {
                    open = true;
                } else {
                    download = true;
                }
            } else if cover_resp.clicked() {
                open = true;
            }
            ui.add_space(4.0);
            let (title_rect, _) = ui.allocate_exact_size(egui::vec2(width, 20.0), Sense::hover());
            let mut title_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(title_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let title = title_ui.add_sized(
                [width, 20.0],
                egui::Label::new(RichText::new(&album.title).size(14.0).strong().color(theme::text()))
                    .truncate()
                    .selectable(false)
                    .sense(Sense::click()),
            );
            if title.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if title.clicked() {
                open = true;
            }
            let sub = [album.artist.as_str(), album.year.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            let (sub_rect, _) = ui.allocate_exact_size(egui::vec2(width, 18.0), Sense::hover());
            let mut sub_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(sub_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            sub_ui.add_sized(
                [width, 18.0],
                egui::Label::new(RichText::new(sub).size(12.0).color(theme::muted()))
                    .truncate()
                    .selectable(false),
            );
        },
    );
    if open {
        open_album(app, ui.ctx(), album);
    }
    if download {
        crate::ui::search::download_album(app, ui, album.clone());
    }
}

/// Round artist card. A click opens the remote artist page.
pub fn artist_card(app: &mut App, ui: &mut Ui, artist: &ChartArtist, width: f32) {
    let in_library = app.in_library_artist(&artist.name);
    let mut open = false;
    let card_h = width + 46.0;
    let (card_rect, _) = ui.allocate_exact_size(egui::vec2(width, card_h), Sense::hover());
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(card_rect)
            .layout(Layout::top_down(Align::Center)),
        |ui| {
            ui.set_width(width);
            let size = width - 16.0;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, size), Sense::click());
            let img_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(size, size));
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(img_rect)
                    .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
            );
            cover_image_icon(app, &mut child, cover_key(&artist.cover_url).as_deref(), size, 255, "person");
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                open = true;
            }
            ui.add_space(4.0);
            let (name_rect, _) = ui.allocate_exact_size(egui::vec2(width, 20.0), Sense::hover());
            let mut name_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(name_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let name_w = if in_library { (width - 22.0).max(40.0) } else { width };
            let name = name_ui.add_sized(
                [name_w, 20.0],
                egui::Label::new(RichText::new(&artist.name).size(13.5).strong().color(theme::text()))
                    .truncate()
                    .selectable(false)
                    .sense(Sense::click()),
            );
            if name.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if name.clicked() {
                open = true;
            }
            if in_library {
                name_ui.add_space(4.0);
                name_ui
                    .add(crate::ui::icon("check").size(14.0).color(theme::accent()))
                    .on_hover_text("Already in your library");
            }
        },
    );
    if open {
        app.open_remote_artist(ui.ctx(), &artist.id);
    }
}

fn hub_chip(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let font = if selected { crate::theme::semibold(13.0) } else { crate::theme::medium(13.0) };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), theme::text());
    let w = galley.size().x + 24.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w.ceil(), 34.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if selected { theme::raised() } else if hovered { theme::surface() } else { theme::surface2() };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(9), bg);
    if selected {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(9),
            egui::Stroke::new(1.0, theme::line3()),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        if selected { theme::text() } else { theme::text2() },
    );
    resp.clicked()
}

fn hub_panel(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(theme::surface())
        .stroke(egui::Stroke::new(1.0, theme::line2()))
        .shadow(theme::shadow_cover())
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn hub_empty(ui: &mut Ui, icon_name: &str, title: &str, body: &str) {
    hub_panel(ui, |ui| {
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 22.0, theme::surface2());
            let ir = egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0));
            crate::ui::icons::paint_icon(ui, ir, icon_name, theme::muted());
            ui.add_space(10.0);
            ui.label(RichText::new(title).font(crate::theme::semibold(16.0)).color(theme::text()));
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(RichText::new(body).size(13.0).color(theme::muted()))
                    .wrap()
                    .selectable(false),
            );
        });
    });
}

/// The Discover hub, like the web DiscoverHubView: Finder search plus
/// client-side suggestions picked from the library's artists.
/// All searches and suggestions use Deezer's public API on this computer.
pub fn hub(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    if app.discover.active.is_empty() {
        app.ensure_discover_suggestions(&ctx);
    }
    egui::ScrollArea::vertical()
        .id_salt("discover-hub")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Discover").font(crate::theme::display(32.0)).color(theme::text()));
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Artists you don’t have yet, picked from your library and what you play.")
                            .size(13.5)
                            .color(theme::muted()),
                    );
                });
                if app.discover.active.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !app.discover.suggestions_loading
                            && ui
                                .add(MaterialIconButton::standard("refresh").label("Find new suggestions"))
                                .clicked()
                        {
                            app.load_discover_suggestions(&ctx);
                        }
                        if app.discover.suggestions_loading {
                            ui.label(RichText::new("Finding music…").size(12.5).color(theme::muted()));
                        }
                    });
                }
            });
            ui.add_space(16.0);

            // Finder search bar.
            let mut submit = false;
            let mut clear = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let field_w = (ui.available_width() - 112.0).max(180.0);
                egui::Frame::new()
                    .fill(theme::surface())
                    .stroke(egui::Stroke::new(1.0, theme::line2()))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(12, 0))
                    .show(ui, |ui| {
                        ui.set_width(field_w - 26.0);
                        ui.set_height(42.0);
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 9.0;
                            ui.add(crate::ui::icon("search").size(18.0).color(theme::faint()));
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut app.discover.input)
                                    .frame(egui::Frame::NONE)
                                    .margin(egui::Margin::symmetric(0, 0))
                                    .vertical_align(Align::Center)
                                    .hint_text(
                                        RichText::new("Search for an artist, album or song")
                                            .size(14.0)
                                            .color(theme::faint()),
                                    )
                                    .text_color(theme::text())
                                    .font(egui::FontId::proportional(14.0))
                                    .desired_width(field_w - 78.0),
                            );
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                submit = true;
                            }
                            if !app.discover.input.is_empty() {
                                let (r, cr) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::click());
                                if cr.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                crate::ui::icons::paint_icon(
                                    ui,
                                    egui::Rect::from_center_size(r.center(), egui::vec2(15.0, 15.0)),
                                    "x",
                                    if cr.hovered() { theme::text() } else { theme::faint() },
                                );
                                if cr.clicked() {
                                    clear = true;
                                }
                            }
                        });
                    });
                let can = !app.discover.input.trim().is_empty() && !app.discover.loading;
                if ui
                    .add_enabled(can, MaterialButton::filled("Find").leading_icon("search"))
                    .clicked()
                {
                    submit = true;
                }
            });
            if submit {
                let q = app.discover.input.trim().to_string();
                if !q.is_empty() {
                    app.discover_search(&ctx, q);
                }
            }
            if clear {
                app.clear_discover_search(&ctx);
            }

            // Recent searches.
            if !app.store.discover_searches.is_empty() {
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("RECENT")
                            .font(crate::theme::semibold(10.5))
                            .color(theme::faint()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(MaterialButton::text("Clear")).clicked() {
                            app.clear_discover_searches();
                        }
                    });
                });
                ui.add_space(4.0);
                let terms = app.store.discover_searches.clone();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for term in terms {
                        let active = term == app.discover.active;
                        let font = crate::theme::medium(13.0);
                        let galley = ui.painter().layout_no_wrap(term.clone(), font.clone(), theme::text2());
                        let w = galley.size().x + 40.0;
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w.ceil(), 32.0), Sense::click());
                        let hovered = resp.hovered();
                        if hovered {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::same(255),
                            if hovered { theme::raised() } else { theme::surface2() },
                        );
                        if active {
                            ui.painter().rect_stroke(
                                rect,
                                egui::CornerRadius::same(255),
                                egui::Stroke::new(1.0, theme::accent()),
                                egui::StrokeKind::Inside,
                            );
                        }
                        crate::ui::icons::paint_icon(
                            ui,
                            egui::Rect::from_center_size(egui::pos2(rect.left() + 18.0, rect.center().y), egui::vec2(13.0, 13.0)),
                            "clock",
                            theme::faint(),
                        );
                        ui.painter().text(
                            egui::pos2(rect.left() + 31.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            term.clone(),
                            font,
                            if active { theme::text() } else { theme::text2() },
                        );
                        if resp.clicked() {
                            app.discover_search(&ctx, term.clone());
                        }
                    }
                });
            }
            ui.add_space(18.0);

            if !app.discover.active.is_empty() {
                finder_results(app, ui);
                return;
            }

            // Suggestions below need a library.
            if app.artists.is_empty() {
                hub_empty(
                    ui,
                    "sparkle",
                    "Your library is empty",
                    "Search for music and add songs to your library first. Then Discover suggests artists you don't have yet.",
                );
                ui.add_space(10.0);
                if ui.add(MaterialButton::filled("Find music").leading_icon("search")).clicked() {
                    app.go_top(Route::Search);
                }
                return;
            }

            let loading = app.discover.suggestions_loading;
            let error = app.discover.suggestions_error.clone();
            let artists = app.discover.suggested_artists.clone();
            let albums = app.discover.suggested_albums.clone();
            let partial = app.discover.suggestions_partial;
            if loading && artists.is_empty() && albums.is_empty() {
                crate::ui::skeleton_card_grid(ui, 15, 132.0, 132.0, true, 1);
                return;
            }
            if let Some(err) = error {
                if artists.is_empty() && albums.is_empty() {
                    hub_empty(ui, "sparkle", "Could not load suggestions", &err);
                    ui.add_space(10.0);
                    if ui.add(MaterialButton::filled_tonal("Try again").leading_icon("refresh")).clicked() {
                        app.load_discover_suggestions(&ctx);
                    }
                    return;
                }
            }
            if artists.is_empty() && albums.is_empty() {
                hub_empty(
                    ui,
                    "sparkle",
                    "Nothing new right now",
                    "Try Refresh later, or search for an artist, album or song above.",
                );
                return;
            }

            if !artists.is_empty() {
                ui.label(
                    RichText::new("Artists for you")
                        .font(crate::theme::display_semibold(20.0))
                        .color(theme::text()),
                );
                ui.add_space(8.0);
                crate::ui::media_grid(ui, artists.len(), 20.0, 28.0, 132.0, 46.0, |ui, i, w| {
                    artist_card(app, ui, &artists[i], w);
                });
                ui.add_space(20.0);
            }
            if !albums.is_empty() {
                ui.label(
                    RichText::new("Albums for you")
                        .font(crate::theme::display_semibold(20.0))
                        .color(theme::text()),
                );
                ui.add_space(8.0);
                crate::ui::media_grid(ui, albums.len(), 20.0, 28.0, 150.0, 50.0, |ui, i, w| {
                    album_card(app, ui, &albums[i], w);
                });
                ui.add_space(16.0);
            }
            if partial {
                ui.label(
                    RichText::new("Some library artists could not be checked. Refresh to try again.")
                        .size(12.5)
                        .color(theme::muted()),
                );
                ui.add_space(6.0);
            }
            ui.label(
                RichText::new("Artists come from Deezer's similar artists; albums from Deezer and Spotify.")
                    .size(12.0)
                    .color(theme::faint()),
            );
        });
}

/// Finder results for a Discover query, like the web FinderResults.
fn finder_results(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let query = app.discover.active.clone();
    ui.label(
        RichText::new(format!("Results for “{query}”"))
            .font(crate::theme::display_semibold(22.0))
            .color(theme::text()),
    );
    ui.add_space(6.0);
    let tabs = [
        ("All".to_string(), None),
        ("Songs".to_string(), Some(app.discover.songs.len())),
        ("Albums".to_string(), Some(app.discover.albums.len())),
        ("Artists".to_string(), Some(app.discover.artists.len())),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (i, (label, count)) in tabs.iter().enumerate() {
            let selected = app.discover.filter == i;
            let text = match count {
                Some(n) if *n > 0 => format!("{label}  {n}"),
                _ => label.clone(),
            };
            if hub_chip(ui, &text, selected) && !selected {
                app.discover.filter = i;
            }
        }
    });
    ui.add_space(12.0);

    let songs = app.discover.songs.clone();
    let albums = app.discover.albums.clone();
    let artists = app.discover.artists.clone();
    let has_results = !songs.is_empty() || !albums.is_empty() || !artists.is_empty();
    if app.discover.loading && !has_results {
        ui.label(RichText::new("Searching…").size(13.5).color(theme::muted()));
        ui.add_space(6.0);
        crate::ui::skeleton_track_rows(ui, 6);
        ui.add_space(10.0);
        crate::ui::skeleton_card_grid(ui, 5, 132.0, 132.0, true, 1);
        return;
    }
    if let Some(err) = app.discover.error.clone() {
        if !has_results {
            hub_empty(ui, "alert", "Could not search", &err);
            ui.add_space(10.0);
            if ui.add(MaterialButton::filled_tonal("Try again").leading_icon("refresh")).clicked() {
                app.discover_search(&ctx, query);
            }
            return;
        }
        ui.label(RichText::new(format!("Showing saved results. Refresh failed: {err}")).size(12.5).color(theme::warning()));
        ui.add_space(6.0);
    }
    if app.discover.loading && has_results {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add(egui::Spinner::new().size(14.0).color(theme::accent()));
            ui.label(RichText::new("Updating results…").size(12.5).color(theme::muted()));
        });
        ui.add_space(6.0);
    }
    if !has_results {
        hub_empty(
            ui,
            "search",
            &format!("No results for “{query}”"),
            "Try a different artist, album or song.",
        );
        return;
    }
    let filter = app.discover.filter;
    let show_all = filter == 1;
    if (filter == 0 || filter == 1) && !songs.is_empty() {
        if filter == 0 {
            ui.label(
                RichText::new("Songs")
                    .font(crate::theme::display_semibold(20.0))
                    .color(theme::text()),
            );
            ui.add_space(4.0);
        }
        let shown = if show_all { songs.len() } else { songs.len().min(8) };
        remote_song_list(app, ui, &songs[..shown], true);
        if !show_all && songs.len() > shown {
            if ui.add(MaterialButton::text(format!("Show all {} songs", songs.len()))).clicked() {
                app.discover.filter = 1;
            }
        }
        ui.add_space(14.0);
    }
    if (filter == 0 || filter == 2) && !albums.is_empty() {
        if filter == 0 {
            ui.label(
                RichText::new("Albums")
                    .font(crate::theme::display_semibold(20.0))
                    .color(theme::text()),
            );
            ui.add_space(6.0);
        }
        let shown = if filter == 0 { albums.len().min(6) } else { albums.len() };
        crate::ui::media_grid(ui, shown, 20.0, 28.0, 150.0, 50.0, |ui, i, w| {
            album_card(app, ui, &albums[i], w);
        });
        ui.add_space(16.0);
    }
    if (filter == 0 || filter == 3) && !artists.is_empty() {
        if filter == 0 {
            ui.label(
                RichText::new("Artists")
                    .font(crate::theme::display_semibold(20.0))
                    .color(theme::text()),
            );
            ui.add_space(6.0);
        }
        let shown = if filter == 0 { artists.len().min(6) } else { artists.len() };
        crate::ui::media_grid(ui, shown, 20.0, 28.0, 132.0, 46.0, |ui, i, w| {
            artist_card(app, ui, &artists[i], w);
        });
    }
}

fn loading_or_error(ui: &mut Ui, title: &str, error: &Option<String>) -> bool {
    if let Some(err) = error {
        ui.label(RichText::new(title).font(crate::theme::display(30.0)).color(theme::text()));
        ui.add_space(6.0);
        ui.label(RichText::new(format!("Could not load this page: {err}")).color(m3(ui.ctx(), ColorRole::Error)));
        ui.add_space(6.0);
        return ui.add(MaterialButton::outlined("Retry").leading_icon("refresh")).clicked();
    }
    // Skeleton hero: banner, round cover bottom-left, title and buttons on
    // the same row, then tabs and song rows like the real artist page.
    let width = ui.available_width();
    let hero_h = 340.0;
    let (hero_rect, _) = ui.allocate_exact_size(egui::vec2(width, hero_h), Sense::hover());
    crate::ui::paint_skeleton(ui, hero_rect, 20);
    let content_rect = hero_rect.shrink2(egui::vec2(22.0, 18.0));
    let row_rect = egui::Rect::from_min_size(
        egui::pos2(content_rect.left(), content_rect.bottom() - 176.0),
        egui::vec2(content_rect.width(), 176.0),
    );
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(row_rect)
            .layout(Layout::left_to_right(Align::Min)),
    );
    row.spacing_mut().item_spacing.x = 18.0;
    let info_w = (content_rect.width() - 176.0 - 18.0).max(260.0);
    crate::ui::skeleton_rect(&mut row, egui::vec2(176.0, 176.0), 255);
    row.allocate_ui_with_layout(
        egui::vec2(info_w, 176.0),
        Layout::top_down(Align::LEFT),
        |ui| {
            ui.set_width(info_w);
            ui.add_space(24.0);
            crate::ui::skeleton_rect(ui, egui::vec2(70.0, 11.0), 4);
            ui.add_space(10.0);
            crate::ui::skeleton_rect(ui, egui::vec2((info_w * 0.45).clamp(180.0, 360.0), 34.0), 6);
            ui.add_space(10.0);
            crate::ui::skeleton_rect(ui, egui::vec2((info_w * 0.32).clamp(140.0, 280.0), 12.0), 4);
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for w in [86.0, 42.0, 128.0, 110.0, 128.0, 42.0] {
                    crate::ui::skeleton_rect(ui, egui::vec2(w, 42.0), 21);
                }
            });
        },
    );
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for w in [78.0, 58.0, 78.0, 84.0] {
            crate::ui::skeleton_rect(ui, egui::vec2(w, 14.0), 4);
        }
    });
    ui.add_space(14.0);
    crate::ui::skeleton_track_rows(ui, 6);
    false
}

fn hero_button_width(ui: &Ui, label: &str, icon_name: &str) -> f32 {
    if label.is_empty() {
        42.0
    } else {
        let text_w = ui
            .painter()
            .layout_no_wrap(label.to_string(), crate::theme::semibold(14.0), Color32::WHITE)
            .size()
            .x;
        if icon_name.is_empty() {
            text_w + 28.0
        } else {
            text_w + 34.0 + 22.0
        }
    }
}

fn hero_button(
    ui: &mut Ui,
    label: &str,
    icon_name: &str,
    kind: u8,
    on_photo: bool,
    enabled: bool,
    tooltip: Option<&str>,
) -> egui::Response {
    let font = crate::theme::semibold(14.0);
    let text_w = if label.is_empty() {
        0.0
    } else {
        ui.painter()
            .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    let w = if label.is_empty() {
        42.0
    } else if icon_name.is_empty() {
        text_w + 28.0
    } else {
        text_w + 34.0 + 22.0
    };
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 42.0), sense);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let (bg, fg, stroke) = if !enabled {
        if kind == 0 {
            (
                Color32::from_rgba_unmultiplied(theme::accent().r(), theme::accent().g(), theme::accent().b(), 90),
                Color32::from_rgba_unmultiplied(8, 20, 12, 160),
                egui::Stroke::NONE,
            )
        } else if on_photo {
            (
                Color32::from_black_alpha(70),
                Color32::from_white_alpha(130),
                egui::Stroke::new(1.0, Color32::from_white_alpha(25)),
            )
        } else {
            (theme::surface2(), theme::faint(), egui::Stroke::new(1.0, theme::line2()))
        }
    } else if kind == 0 {
        (
            if hovered { theme::accent() } else { theme::accent() },
            Color32::from_rgb(8, 20, 12),
            egui::Stroke::NONE,
        )
    } else if on_photo {
        (
            Color32::from_black_alpha(if hovered { 165 } else { 110 }),
            Color32::WHITE,
            egui::Stroke::new(1.0, Color32::from_white_alpha(if hovered { 80 } else { 45 })),
        )
    } else {
        (
            if hovered { theme::raised() } else { theme::surface2() },
            theme::text(),
            egui::Stroke::new(1.0, if hovered { theme::line3() } else { theme::line2() }),
        )
    };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(21), bg);
    if stroke != egui::Stroke::NONE {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(21),
            stroke,
            egui::StrokeKind::Inside,
        );
    }
    if label.is_empty() {
        let ir = egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0));
        crate::ui::icons::paint_icon(ui, ir, icon_name, fg);
    } else {
        let mut x = if icon_name.is_empty() {
            rect.left() + 14.0
        } else {
            let ir = egui::Rect::from_center_size(
                egui::pos2(rect.left() + 16.0 + 8.0, rect.center().y),
                egui::vec2(18.0, 18.0),
            );
            crate::ui::icons::paint_icon(ui, ir, icon_name, fg);
            rect.left() + 34.0
        };
        if icon_name.is_empty() {
            x = rect.center().x - text_w * 0.5;
        }
        ui.painter().text(
            egui::pos2(x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            font,
            fg,
        );
    }
    if let Some(tip) = tooltip {
        resp.on_hover_text(tip)
    } else {
        resp
    }
}

fn merge_client_profile(
    server: Option<ArtistProfile>,
    client: Option<ArtistProfile>,
) -> Option<ArtistProfile> {
    let Some(c) = client else {
        return server;
    };
    let Some(mut p) = server else {
        return Some(c);
    };
    if p.name.trim().is_empty() {
        p.name = c.name;
    }
    if p.bio.trim().is_empty() {
        p.bio = c.bio;
    }
    if p.origin.trim().is_empty() {
        p.origin = c.origin;
    }
    if p.born_or_formed.trim().is_empty() {
        p.born_or_formed = c.born_or_formed;
    }
    if p.genre.trim().is_empty() {
        p.genre = c.genre;
    }
    if p.is_group.is_none() {
        p.is_group = c.is_group;
    }
    if p.banner_bg_color.trim().is_empty() {
        p.banner_bg_color = c.banner_bg_color;
    }
    for (k, v) in c.platforms_id {
        if p.platforms_id.get(&k).map(|x| x.trim().is_empty()).unwrap_or(true) {
            p.platforms_id.insert(k, v);
        }
    }
    for (k, v) in c.social {
        if p.social.get(&k).map(|x| x.trim().is_empty()).unwrap_or(true) {
            p.social.insert(k, v);
        }
    }
    if p.related_artists.is_empty() {
        p.related_artists = c.related_artists;
    }
    if p.current_cover.trim().is_empty() {
        p.current_cover = c.current_cover;
    }
    if p.current_cover_banner.trim().is_empty() {
        p.current_cover_banner = c.current_cover_banner;
    }
    Some(p)
}

struct ArtistLink {
    icon: &'static str,
    label: &'static str,
    url: String,
}

fn safe_link_url(raw: &str) -> String {
    let text = raw.trim();
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return text.to_string();
    }
    let head = text.split(['/', '?', '#']).next().unwrap_or("");
    if head.contains(':') {
        return String::new();
    }
    format!("https://{text}")
}

fn link_host(url: &str) -> String {
    let rest = url
        .trim()
        .split_once("://")
        .map(|(_, r)| r)
        .unwrap_or(url.trim());
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host).to_string()
}

fn artist_links(profile: Option<&ArtistProfile>) -> Vec<ArtistLink> {
    let Some(profile) = profile else {
        return Vec::new();
    };
    let mut links = Vec::new();
    let platforms: [(&str, &str, &str, &str); 4] = [
        ("spotify", "spotify", "Spotify", "https://open.spotify.com/artist/"),
        ("youtubemusic", "youtube-music", "YouTube Music", "https://music.youtube.com/channel/"),
        ("deezer", "deezer", "Deezer", "https://www.deezer.com/artist/"),
        ("applemusic", "apple-music", "Apple Music", "https://music.apple.com/us/artist/"),
    ];
    for (key, icon, label, prefix) in platforms {
        let id = profile.platforms_id.get(key).map(|v| v.trim()).unwrap_or("");
        if !id.is_empty() {
            links.push(ArtistLink { icon, label, url: format!("{prefix}{id}") });
        }
    }
    let socials: [(&str, &str, &str); 5] = [
        ("twitter", "twitter", "Twitter/X"),
        ("instagram", "instagram", "Instagram"),
        ("facebook", "facebook", "Facebook"),
        ("youtube", "youtube", "YouTube"),
        ("website", "globe", "Website"),
    ];
    for (key, icon, label) in socials {
        let raw = profile.social.get(key).map(|v| v.as_str()).unwrap_or("");
        let url = safe_link_url(raw);
        if !url.is_empty() {
            links.push(ArtistLink { icon, label, url });
        }
    }
    links
}

fn open_external_link(url: &str) {
    if url.trim().is_empty() {
        return;
    }
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
}

fn render_artist_links(ui: &mut Ui, links: &[ArtistLink]) {
    let platform_count = links.iter().filter(|l| l.icon != "twitter" && l.icon != "instagram" && l.icon != "facebook" && l.icon != "youtube" && l.icon != "globe").count();
    let groups: [(&str, &[ArtistLink]); 2] = [
        ("Streaming platforms", &links[..platform_count.min(links.len())]),
        ("Social networks", &links[platform_count.min(links.len())..]),
    ];
    for (title, group) in groups {
        if group.is_empty() {
            continue;
        }
        ui.label(RichText::new(title.to_uppercase()).size(11.0).strong().color(crate::theme::web::muted()));
        ui.add_space(8.0);
        let card_w = ((ui.available_width() - 12.0) / 2.0).max(240.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 10.0);
            for link in group {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(card_w, 62.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let bg = if resp.hovered() { crate::theme::web::raised() } else { crate::theme::web::surface() };
                ui.painter().rect_filled(rect, egui::CornerRadius::same(12), bg);
                ui.painter().rect_stroke(
                    rect,
                    egui::CornerRadius::same(12),
                    egui::Stroke::new(1.0, crate::theme::web::line2()),
                    egui::StrokeKind::Inside,
                );
                let icon_center = egui::pos2(rect.left() + 32.0, rect.center().y);
                ui.painter().circle_filled(icon_center, 20.0, crate::theme::web::surface2());
                crate::ui::icons::paint_icon(
                    ui,
                    egui::Rect::from_center_size(icon_center, egui::vec2(18.0, 18.0)),
                    link.icon,
                    crate::theme::web::text(),
                );
                ui.painter().text(
                    egui::pos2(rect.left() + 64.0, rect.center().y - 9.0),
                    egui::Align2::LEFT_CENTER,
                    link.label,
                    egui::FontId::proportional(13.5),
                    crate::theme::web::text(),
                );
                ui.painter().text(
                    egui::pos2(rect.left() + 64.0, rect.center().y + 9.0),
                    egui::Align2::LEFT_CENTER,
                    link_host(&link.url),
                    egui::FontId::proportional(11.5),
                    crate::theme::web::muted(),
                );
                crate::ui::icons::paint_icon(
                    ui,
                    egui::Rect::from_center_size(egui::pos2(rect.right() - 24.0, rect.center().y), egui::vec2(16.0, 16.0)),
                    "arrow-up-right",
                    crate::theme::web::faint(),
                );
                if resp.clicked() {
                    open_external_link(&link.url);
                }
            }
        });
        ui.add_space(16.0);
    }
}

pub fn artist_page(app: &mut App, ui: &mut Ui, key: &str) {
    app.ensure_remote_artist(ui.ctx(), key);
    let Some(view) = app.remote_artist.as_ref().filter(|v| v.key == key) else {
        return;
    };
    let loading = view.loading;
    let error = view.error.clone();
    let data = view.data.clone();
    let tab = view.tab;
    let Some(page) = data else {
        // Offline with no saved artist page: still show the songs and albums
        // from the local library.
        if !loading && error.is_some() {
            let name = key.strip_prefix("name:").unwrap_or("");
            let local_id = app
                .artists
                .iter()
                .find(|a| !name.is_empty() && a.name.trim().eq_ignore_ascii_case(name.trim()))
                .map(|a| a.id.clone());
            if let Some(id) = local_id {
                crate::ui::library::artist_page(app, ui, &id);
                return;
            }
        }
        let title = key.strip_prefix("name:").unwrap_or(if loading { "Artist" } else { key });
        let ctx = ui.ctx().clone();
        if loading_or_error(ui, title, &error) {
            app.retry_remote_artist(&ctx, key);
        }
        return;
    };
    app.ensure_artist_profile(ui.ctx(), key, &page.info.name);
    app.ensure_artist_watch(ui.ctx(), key, &page.info.name);
    let (watch_id, watch_busy) = app
        .remote_artist
        .as_ref()
        .filter(|v| v.key == key)
        .map(|v| (v.watch_id, v.watch_busy))
        .unwrap_or((None, false));
    let (profile, art, profile_loading, client_profile, client_photo, client_banner) = app
        .remote_artist
        .as_ref()
        .filter(|v| v.key == key)
        .map(|v| {
            (
                v.profile.clone(),
                v.art.clone(),
                v.profile_loading,
                v.client_profile.clone(),
                v.client_photo.clone(),
                v.client_banner.clone(),
            )
        })
        .unwrap_or((None, None, false, None, None, None));
    let profile = merge_client_profile(profile, client_profile);
    egui::ScrollArea::vertical()
        .id_salt(("remote-artist-page", key))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let base_url = app.session.as_ref().map(|s| s.base_url.clone()).unwrap_or_default();
            let base_ref = if base_url.is_empty() { None } else { Some(base_url.as_str()) };
            let banner_key = art
                .as_ref()
                .and_then(|a| crate::ui::artist_asset_key(base_ref, &a.banner_url, a.banner_version))
                .or_else(|| {
                    client_banner
                        .as_deref()
                        .filter(|u| !u.trim().is_empty())
                        .and_then(cover_key)
                });
            let saved_photo = art
                .as_ref()
                .and_then(|a| crate::ui::artist_asset_key(base_ref, &a.photo_url, a.photo_version))
                .or_else(|| {
                    client_photo
                        .as_deref()
                        .filter(|u| !u.trim().is_empty())
                        .and_then(cover_key)
                });
            let photo_key = saved_photo.or_else(|| cover_key(&page.info.cover_url));
            let on_photo = banner_key.is_some();
            let artist_in_library = app.in_library_artist(&page.info.name);
            let mut facts = Vec::new();
            if page.info.album_count > 0 || !page.albums.is_empty() {
                let count = page.albums.len().max(page.info.album_count as usize);
                facts.push(format!("{count} albums"));
            }
            if !page.top_songs.is_empty() {
                facts.push(format!("{} songs", page.top_songs.len()));
            }
            if page.info.fans > 0 {
                facts.push(format!("{} fans", compact_count(page.info.fans)));
            }
            let facts = facts.join(" · ");
            let has_songs = !page.top_songs.is_empty();
            let mut open_edit: Option<usize> = None;
            let mut menu_action: Option<u8> = None;
            let mut press_shuffle = false;
            let mut press_queue = false;
            let mut press_search = false;
            let mut press_watch = false;
            let (wlabel, wicon) = if watch_busy {
                (if watch_id.is_some() { "Stopping…" } else { "Watching…" }, "radar")
            } else if watch_id.is_some() {
                ("Watching", "check")
            } else {
                ("Watch artist", "radar")
            };
            let w = ui.available_width();
            let info_w = (w - 44.0 - 176.0 - 18.0).max(120.0);
            // Count how many button rows fit, and grow the banner so wrapped
            // buttons are never cut off.
            let button_widths = [
                hero_button_width(ui, "Play", "play_arrow"),
                hero_button_width(ui, "", "shuffle"),
                hero_button_width(ui, "Add to queue", "add_to_queue"),
                hero_button_width(ui, "Find more", "search"),
                hero_button_width(ui, wlabel, wicon),
                hero_button_width(ui, "", "more"),
            ];
            let mut button_rows = 1usize;
            let mut line_w = 0.0f32;
            for bw in button_widths {
                if line_w > 0.0 && line_w + 8.0 + bw > info_w {
                    button_rows += 1;
                    line_w = bw;
                } else {
                    if line_w > 0.0 {
                        line_w += 8.0;
                    }
                    line_w += bw;
                }
            }
            let extra_buttons = button_rows.saturating_sub(1) as f32 * 50.0;
            let row_h = 176.0 + extra_buttons;
            let hero_h = if on_photo { 340.0 } else { 260.0 } + extra_buttons;
            let (hero_rect, _) = ui.allocate_exact_size(egui::vec2(w, hero_h), Sense::hover());
            // Background: banner photo behind the cover and content, or a soft tint.
            ui.painter().rect_filled(hero_rect, egui::CornerRadius::same(20), theme::surface2());
            if let Some(bk) = banner_key.as_deref() {
                crate::ui::paint_cover_fill(app, ui, bk, hero_rect, 20, 0.2);
            }
            let bg = theme::bg();
            let strips = 32;
            for i in 0..strips {
                let t = i as f32 / (strips - 1) as f32;
                let y0 = hero_rect.top() + hero_rect.height() * i as f32 / strips as f32;
                let y1 = hero_rect.top() + hero_rect.height() * (i + 1) as f32 / strips as f32;
                let strip = egui::Rect::from_min_max(egui::pos2(hero_rect.left(), y0), egui::pos2(hero_rect.right(), y1.clone()));
                let _ = y1;
                if on_photo {
                    let alpha = (0.05 + 0.88 * t.powf(1.5)) * 255.0;
                    ui.painter().rect_filled(
                        strip,
                        egui::CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), alpha.round().clamp(0.0, 255.0) as u8),
                    );
                } else {
                    let accent = theme::accent();
                    let tint_a = ((1.0 - t / 0.7).max(0.0) * 0.22 * 255.0).round() as u8;
                    if tint_a > 0 {
                        ui.painter().rect_filled(
                            strip,
                            egui::CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), tint_a),
                        );
                    }
                    let bg_a = ((t - 0.35).max(0.0) / 0.65 * 235.0).round() as u8;
                    if bg_a > 0 {
                        ui.painter().rect_filled(
                            strip,
                            egui::CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), bg_a),
                        );
                    }
                }
            }
            // Edit icon only, in the top corner, like the web hero.
            let edit_rect = egui::Rect::from_min_size(
                egui::pos2(hero_rect.right() - 16.0 - 40.0, hero_rect.top() + 16.0),
                egui::vec2(40.0, 40.0),
            );
            let edit_resp = ui
                .interact(edit_rect, ui.id().with(("artist-hero-edit", key)), Sense::click())
                .on_hover_text("Edit artist");
            if edit_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            ui.painter().circle_filled(
                edit_rect.center(),
                20.0,
                Color32::from_black_alpha(if edit_resp.hovered() { 185 } else { 145 }),
            );
            ui.painter().circle_stroke(
                edit_rect.center(),
                20.0,
                egui::Stroke::new(1.0, Color32::from_white_alpha(50)),
            );
            crate::ui::icons::paint_icon(
                ui,
                egui::Rect::from_center_size(edit_rect.center(), egui::vec2(16.0, 16.0)),
                "pencil",
                Color32::WHITE,
            );
            if edit_resp.clicked() {
                open_edit = Some(if on_photo { 1 } else { 0 });
            }
            // Bottom content row: round cover and info block share the same
            // height, so the name and buttons line up with the photo.
            let content_rect = hero_rect.shrink2(egui::vec2(22.0, 18.0));
            let row_rect = egui::Rect::from_min_size(
                egui::pos2(content_rect.left(), content_rect.bottom() - row_h),
                egui::vec2(content_rect.width(), row_h),
            );
            let mut row = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(row_rect)
                    .layout(Layout::left_to_right(Align::Min)),
            );
            row.spacing_mut().item_spacing.x = 18.0;
            let photo_rect = cover_image_icon(app, &mut row, photo_key.as_deref(), 176.0, 255, "person");
            let photo_resp = row.interact(
                photo_rect,
                row.id().with(("artist-hero-photo", key)),
                Sense::click(),
            );
            if photo_resp.hovered() {
                row.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if photo_resp.clicked() {
                open_edit = Some(0);
            }
            let kicker_color = if on_photo { Color32::from_white_alpha(185) } else { theme::muted() };
            let name_color = if on_photo { Color32::WHITE } else { theme::text() };
            let facts_color = if on_photo { Color32::from_white_alpha(205) } else { theme::muted() };
            row.allocate_ui_with_layout(
                egui::vec2(info_w, row_h),
                Layout::top_down(Align::LEFT),
                |ui| {
                    ui.set_width(info_w);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.add_space(24.0);
                    ui.label(RichText::new("ARTIST").size(11.5).strong().color(kicker_color));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(
                            RichText::new(&page.info.name)
                                .font(crate::theme::display(44.0))
                                .color(name_color),
                        );
                        if artist_in_library {
                            ui.add(crate::ui::icon("check").size(18.0).color(theme::accent()))
                                .on_hover_text("Already in your library");
                        }
                    });
                    if !facts.is_empty() {
                        ui.label(RichText::new(&facts).size(13.5).color(facts_color));
                    }
                    ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                                if hero_button(ui, "Play", "play_arrow", 0, on_photo, has_songs, Some("Play top songs")).clicked() {
                                    app.play_remote(ui.ctx(), page.top_songs.clone(), 0);
                                }
                                if hero_button(ui, "", "shuffle", 1, on_photo, has_songs, Some("Shuffle top songs")).clicked() {
                                    press_shuffle = true;
                                }
                                if hero_button(ui, "Add to queue", "add_to_queue", 1, on_photo, has_songs, None).clicked() {
                                    press_queue = true;
                                }
                                if hero_button(ui, "Find more", "search", 1, on_photo, true, None).clicked() {
                                    press_search = true;
                                }
                                if hero_button(
                                    ui,
                                    wlabel,
                                    wicon,
                                    1,
                                    on_photo,
                                    !watch_busy,
                                    Some(if watch_id.is_some() { "Stop watching for new releases" } else { "Watch for new releases" }),
                                )
                                .clicked()
                                {
                                    press_watch = true;
                                }
                                let more_resp = hero_button(ui, "", "more", 1, on_photo, true, Some("More actions"));
                                egui::Popup::menu(&more_resp).show(|ui| {
                                    ui.set_min_width(200.0);
                                    if ui
                                        .add(MaterialButton::text("Find more").leading_icon("search").text_color(theme::text()))
                                        .clicked()
                                    {
                                        menu_action = Some(0);
                                        ui.close();
                                    }
                                    if ui
                                        .add_enabled(
                                            has_songs,
                                            MaterialButton::text("Add top songs to queue")
                                                .leading_icon("add_to_queue")
                                                .text_color(theme::text()),
                                        )
                                        .clicked()
                                    {
                                        menu_action = Some(1);
                                        ui.close();
                                    }
                                    if ui
                                        .add(MaterialButton::text("Copy artist name").leading_icon("copy").text_color(theme::text()))
                                        .clicked()
                                    {
                                        menu_action = Some(2);
                                        ui.close();
                                    }
                                    if ui
                                        .add(MaterialButton::text("Edit artist").leading_icon("pencil").text_color(theme::text()))
                                        .clicked()
                                    {
                                        menu_action = Some(3);
                                        ui.close();
                                    }
                                });
                            });
                },
            );
            if let Some(tab) = open_edit {
                app.open_artist_edit();
                if let Some(dlg) = app.artist_edit.as_mut() {
                    dlg.tab = tab;
                }
            }
            if press_shuffle {
                let mut list = page.top_songs.clone();
                let n = list.len();
                if n > 1 {
                    list.rotate_left(n / 3);
                }
                app.play_remote(ui.ctx(), list, 0);
            }
            if press_queue {
                app.enqueue_remote(&page.top_songs);
            }
            if press_search {
                app.search.query = page.info.name.clone();
                app.search.filter = SearchFilter::All;
                app.search.server_query.clear();
                app.last_server_search_input = std::time::Instant::now() - std::time::Duration::from_secs(2);
                app.search_cache = None;
                app.go_top(Route::Search);
            }
            if press_watch {
                app.toggle_artist_watch(ui.ctx(), key);
            }
            if let Some(action) = menu_action {
                match action {
                    0 => {
                        app.search.query = page.info.name.clone();
                        app.search.filter = SearchFilter::All;
                        app.search.server_query.clear();
                        app.last_server_search_input = std::time::Instant::now() - std::time::Duration::from_secs(2);
                        app.search_cache = None;
                        app.go_top(Route::Search);
                    }
                    1 => app.enqueue_remote(&page.top_songs),
                    2 => ui.ctx().copy_text(page.info.name.clone()),
                    3 => app.open_artist_edit(),
                    _ => {}
                }
            }
            ui.add_space(14.0);
            let library_artist = app
                .artists
                .iter()
                .find(|a| a.name.trim().eq_ignore_ascii_case(page.info.name.trim()))
                .cloned();
            let library_tracks: Vec<Track> = library_artist
                .as_ref()
                .map(|a| a.tracks.clone())
                .unwrap_or_default();
            let top_flags: Vec<bool> = page.top_songs.iter().map(|s| app.in_library_song(s)).collect();
            let mut top_order: Vec<usize> = (0..page.top_songs.len()).collect();
            top_order.sort_by_key(|&i| !top_flags[i]);
            let top_songs_ordered: Vec<RemoteSong> = top_order.iter().map(|&i| page.top_songs[i].clone()).collect();
            let remote_tracks_missing: Vec<RemoteSong> = if library_artist.is_some() {
                top_order
                    .iter()
                    .filter(|&&i| !top_flags[i])
                    .map(|&i| page.top_songs[i].clone())
                    .collect()
            } else {
                top_songs_ordered.clone()
            };
            let track_count = library_tracks.len() + remote_tracks_missing.len();
            let album_flags: Vec<bool> = page.albums.iter().map(|a| app.in_library_album(a)).collect();
            let mut album_order: Vec<usize> = (0..page.albums.len()).collect();
            album_order.sort_by_key(|&i| !album_flags[i]);
            let albums_ordered: Vec<RemoteAlbum> = album_order.iter().map(|&i| page.albums[i].clone()).collect();
            let links = artist_links(profile.as_ref());
            let has_links = !links.is_empty();
            let mut tabs: Vec<(&str, Option<usize>)> = vec![
                ("Top Songs", Some(top_songs_ordered.len())),
                ("Tracks", Some(track_count)),
                ("Albums", Some(page.albums.len())),
                ("Fans also like", Some(page.related.len())),
            ];
            if has_links {
                tabs.push(("Links", Some(links.len())));
            }
            tabs.push(("Bio", None));
            let selected = tab.min(tabs.len() - 1);
            if let Some(t) = tab_row(ui, &tabs, selected) {
                if let Some(v) = app.remote_artist.as_mut() {
                    v.tab = t;
                }
            }
            ui.add_space(10.0);
            match selected {
                0 => {
                    if top_songs_ordered.is_empty() {
                        empty(ui, "No top songs for this artist right now.");
                    } else {
                        remote_song_list(app, ui, &top_songs_ordered, true);
                    }
                }
                1 => {
                    if track_count == 0 {
                        empty(ui, "No tracks for this artist right now.");
                    } else {
                        let context = PlaybackContext {
                            kind: PlaybackContextType::Artist,
                            ref_id: library_artist
                                .as_ref()
                                .map(|a| a.id.clone())
                                .unwrap_or_else(|| page.info.id.clone()),
                            title: page.info.name.clone(),
                        };
                        if !library_tracks.is_empty() {
                            ui.label(
                                RichText::new("In your library")
                                    .size(14.0)
                                    .strong()
                                    .color(theme::muted()),
                            );
                            ui.add_space(4.0);
                            for (i, track) in library_tracks.iter().enumerate() {
                                crate::ui::track_row(app, ui, track, &context, true, false, i);
                            }
                        }
                        if !remote_tracks_missing.is_empty() {
                            if !library_tracks.is_empty() {
                                ui.add_space(14.0);
                                ui.label(
                                    RichText::new("More tracks")
                                        .size(14.0)
                                        .strong()
                                        .color(theme::muted()),
                                );
                                ui.add_space(4.0);
                            }
                            remote_song_list(app, ui, &remote_tracks_missing, true);
                        }
                    }
                }
                2 => {
                    if albums_ordered.is_empty() {
                        empty(ui, "No albums for this artist right now.");
                    } else {
                        let albums = &albums_ordered;
                        crate::ui::media_grid(ui, albums.len(), 20.0, 28.0, 150.0, 50.0, |ui, i, w| {
                            album_card(app, ui, &albums[i], w);
                        });
                    }
                }
                3 => {
                    if page.related.is_empty() {
                        empty(ui, "No related artists right now.");
                    } else {
                        let related = &page.related;
                        crate::ui::media_grid(ui, related.len(), 20.0, 28.0, 132.0, 46.0, |ui, i, w| {
                            artist_card(app, ui, &related[i], w);
                        });
                    }
                }
                4 if has_links => {
                    render_artist_links(ui, &links);
                }
                _ => {
                    ui.label(RichText::new(&page.info.name).size(18.0).strong().color(theme::text()));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "{} albums · {} fans",
                            page.albums.len().max(page.info.album_count as usize),
                            compact_count(page.info.fans)
                        ))
                        .size(13.0)
                        .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                    );
                    if let Some(profile) = profile.as_ref() {
                        let mut facts = Vec::new();
                        if !profile.genre.trim().is_empty() {
                            facts.push(format!("Genre: {}", profile.genre.trim()));
                        }
                        if !profile.born_or_formed.trim().is_empty() {
                            let label = if profile.is_group == Some(false) { "Born" } else { "Formed in" };
                            facts.push(format!("{label} {}", profile.born_or_formed.trim()));
                        }
                        if !profile.origin.trim().is_empty() {
                            facts.push(profile.origin.trim().to_string());
                        }
                        if !facts.is_empty() {
                            ui.label(
                                RichText::new(facts.join(" · "))
                                    .size(13.0)
                                    .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                            );
                        }
                        ui.add_space(8.0);
                        if profile.bio.trim().is_empty() {
                            let text = if profile_loading {
                                "Loading artist profile…"
                            } else {
                                "No biography yet. Click Edit to fetch one from Apple Music or Deezer, or write your own."
                            };
                            ui.label(
                                RichText::new(text)
                                    .size(14.0)
                                    .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                            );
                        } else {
                            let paragraphs: Vec<&str> = profile
                                .bio
                                .split("\n\n")
                                .map(|p| p.trim())
                                .filter(|p| !p.is_empty())
                                .collect();
                            for para in paragraphs {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(para)
                                            .size(14.5)
                                            .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(8.0);
                            }
                        }
                    } else if profile_loading {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Loading artist profile…")
                                .size(14.0)
                                .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                        );
                    } else {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("No biography yet. Click Edit to fetch one from Apple Music or Deezer, or write your own.")
                                .size(14.0)
                                .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                        );
                    }
                }
            }
        });
    if app.artist_edit.is_some() {
        let ctx = ui.ctx().clone();
        crate::ui::artist_edit::artist_edit_modal(app, &ctx);
    }
}

pub fn album_page(app: &mut App, ui: &mut Ui, key: &str) {
    app.ensure_remote_album(ui.ctx(), key);
    let Some(view) = app.remote_album.as_ref().filter(|v| v.key == key) else {
        return;
    };
    let loading = view.loading;
    let error = view.error.clone();
    let data = view.data.clone();
    let Some(page) = data else {
        let title = "Album";
        let ctx = ui.ctx().clone();
        if loading_or_error(ui, title, &error) {
            app.retry_remote_album(&ctx, key);
        }
        return;
    };
    let detail = &page.detail;
    let album = &detail.album;
    egui::ScrollArea::vertical()
        .id_salt(("remote-album-page", key))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                cover_image(app, ui, cover_key(&album.cover_url).as_deref(), 168.0, 24);
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 8.0).max(260.0));
                    let kicker = [album.release_type.as_str(), album.year.as_str()]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    ui.label(
                        RichText::new(if kicker.is_empty() { "ALBUM".to_string() } else { kicker.to_uppercase() })
                            .size(11.0)
                            .strong()
                            .color(theme::muted()),
                    );
                    let album_complete = app.album_tracks_complete(&page.tracks);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(RichText::new(&album.title).font(crate::theme::display(32.0)).color(theme::text()));
                        if album_complete {
                            ui.add(crate::ui::icon("check").size(18.0).color(theme::accent()))
                                .on_hover_text("All songs are in your library");
                        }
                    });
                    if !album.artist.is_empty() {
                        let artist_click = ui.add(
                            egui::Label::new(RichText::new(&album.artist).size(14.0).strong().color(theme::text()).underline())
                                .sense(Sense::click()),
                        );
                        if artist_click.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if artist_click.clicked() {
                            let target = if !detail.artist_id.is_empty() { detail.artist_id.clone() } else { album.artist.clone() };
                            app.open_remote_artist(ui.ctx(), &target);
                        }
                    }
                    let mut facts = Vec::new();
                    let count = if page.tracks.len() > 0 { page.tracks.len() } else { detail.track_count as usize };
                    if count > 0 {
                        facts.push(format!("{count} songs"));
                    }
                    let secs: u32 = if detail.duration > 0 {
                        detail.duration
                    } else {
                        page.tracks.iter().map(|t| t.duration_seconds.max(0) as u32).sum()
                    };
                    if secs > 0 {
                        facts.push(format!("{} min", minutes(secs)));
                    }
                    if !detail.label.is_empty() {
                        facts.push(detail.label.clone());
                    }
                    if !detail.genres.is_empty() {
                        facts.push(detail.genres.join(", "));
                    }
                    if !facts.is_empty() {
                        ui.label(RichText::new(facts.join(" · ")).size(13.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let has_tracks = !page.tracks.is_empty();
                        if ui.add_enabled(has_tracks, MaterialButton::filled("Play").leading_icon("play_arrow")).clicked() {
                            app.play_remote(ui.ctx(), page.tracks.clone(), 0);
                        }
                        if ui.add_enabled(has_tracks, MaterialButton::filled_tonal("Shuffle").leading_icon("shuffle")).clicked() {
                            let mut list = page.tracks.clone();
                            let n = list.len();
                            if n > 1 {
                                list.rotate_left(n / 3);
                            }
                            app.play_remote(ui.ctx(), list, 0);
                        }
                        if ui.add_enabled(has_tracks, MaterialButton::outlined("Add to queue").leading_icon("add_to_queue")).clicked() {
                            app.enqueue_remote(&page.tracks);
                        }
                        if album_complete {
                            ui.add(crate::ui::icon("check").size(18.0).color(theme::accent()))
                                .on_hover_text("All songs are in your library");
                        } else if ui.add_enabled(has_tracks, MaterialButton::text("Download").leading_icon("download")).clicked() {
                            let title = album.title.clone();
                            app.queue_missing_download(ui.ctx(), page.tracks.clone(), None, title);
                        }
                    });
                });
            });
            ui.add_space(14.0);
            if page.tracks.is_empty() {
                empty(ui, "No tracks on this album right now.");
            } else {
                remote_song_list(app, ui, &page.tracks, false);
            }
            if !page.more_by.is_empty() {
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("More by {}", album.artist))
                            .font(crate::theme::display_semibold(18.0))
                            .color(theme::text()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(MaterialButton::text("See all")).clicked() {
                            let target = if !detail.artist_id.is_empty() { detail.artist_id.clone() } else { album.artist.clone() };
                            app.open_remote_artist(ui.ctx(), &target);
                        }
                    });
                });
                ui.add_space(8.0);
                let more = &page.more_by;
                crate::ui::media_grid(ui, more.len(), 20.0, 28.0, 150.0, 50.0, |ui, i, w| {
                    album_card(app, ui, &more[i], w);
                });
            }
        });
}

fn empty(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(14.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
}
