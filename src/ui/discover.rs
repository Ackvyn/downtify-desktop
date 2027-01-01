//! Remote artist and album pages, like the web ArtistView and AlbumView.
//! Artist and album data comes from Deezer's public API on this computer.
//! Only the last opened page is kept in memory, for ten minutes.

use crate::app::{App, Route, SearchFilter};
use crate::model::*;
use crate::ui::search::remote_song_list;
use crate::ui::web_widgets::{MaterialButton, MaterialIconButton};
use crate::ui::{cover_image, cover_image_icon, m3, tab_row};
use crate::theme::web as theme;
use eframe::egui::{self, Align, Layout, RichText, Sense, Ui};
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
    let complete = app.album_card_complete(ui.ctx(), album);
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
                ui.painter().circle_filled(badge_center, 14.0, theme::accent());
                let mut badge_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_center_size(badge_center, egui::vec2(16.0, 16.0)))
                        .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
                );
                badge_ui.add(crate::ui::icon("check").size(15.0).color(theme::on_accent()));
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
                if complete {
                    let _ = badge_resp.clone().on_hover_text("All songs are in your library");
                } else {
                    let _ = badge_resp.clone().on_hover_text("Download missing songs");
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
                                .add(MaterialIconButton::standard("refresh").label("Refresh"))
                                .on_hover_text("Find new suggestions")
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
                ui.label(RichText::new("Finding new music…").size(14.0).color(theme::muted()));
                ui.add_space(10.0);
                for _ in 0..2 {
                    ui.horizontal(|ui| {
                        for _ in 0..5 {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(132.0, 132.0), Sense::hover());
                            ui.painter().rect_filled(r, egui::CornerRadius::same(14), theme::surface());
                            ui.add_space(8.0);
                        }
                    });
                    ui.add_space(12.0);
                }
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
                RichText::new("Suggestions use Deezer's public API on this computer.")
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

    if app.discover.loading {
        ui.label(RichText::new("Searching…").size(14.0).color(theme::muted()));
        return;
    }
    if let Some(err) = app.discover.error.clone() {
        hub_empty(ui, "alert", "Could not search", &err);
        ui.add_space(10.0);
        if ui.add(MaterialButton::filled_tonal("Try again").leading_icon("refresh")).clicked() {
            app.discover_search(&ctx, query);
        }
        return;
    }
    let songs = app.discover.songs.clone();
    let albums = app.discover.albums.clone();
    let artists = app.discover.artists.clone();
    if songs.is_empty() && albums.is_empty() && artists.is_empty() {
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
    ui.label(RichText::new(title).font(crate::theme::display(30.0)).color(theme::text()));
    ui.add_space(6.0);
    if let Some(err) = error {
        ui.label(RichText::new(format!("Could not load this page: {err}")).color(m3(ui.ctx(), ColorRole::Error)));
        ui.add_space(6.0);
        return ui.add(MaterialButton::outlined("Retry").leading_icon("refresh")).clicked();
    }
    ui.label(RichText::new("Loading…").size(14.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
    false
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
        let title = key.strip_prefix("name:").unwrap_or(if loading { "Artist" } else { key });
        let ctx = ui.ctx().clone();
        if loading_or_error(ui, title, &error) {
            app.retry_remote_artist(&ctx, key);
        }
        return;
    };
    egui::ScrollArea::vertical()
        .id_salt(("remote-artist-page", key))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                cover_image_icon(app, ui, cover_key(&page.info.cover_url).as_deref(), 168.0, 255, "person");
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 8.0).max(260.0));
                    ui.label(RichText::new("ARTIST").size(11.0).strong().color(theme::muted()));
                    let artist_in_library = app.in_library_artist(&page.info.name);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(
                            RichText::new(&page.info.name)
                                .font(crate::theme::display(32.0))
                                .color(theme::text()),
                        );
                        if artist_in_library {
                            ui.add(crate::ui::icon("check").size(18.0).color(theme::accent()))
                                .on_hover_text("Already in your library");
                        }
                    });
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
                    ui.label(RichText::new(facts.join(" · ")).size(13.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let has_songs = !page.top_songs.is_empty();
                        if ui.add_enabled(has_songs, MaterialButton::filled("Play").leading_icon("play_arrow")).clicked() {
                            app.play_remote(ui.ctx(), page.top_songs.clone(), 0);
                        }
                        if ui.add_enabled(has_songs, MaterialButton::filled_tonal("Shuffle").leading_icon("shuffle")).clicked() {
                            let mut list = page.top_songs.clone();
                            // A simple fixed shuffle keeps the same songs, new order.
                            let n = list.len();
                            if n > 1 {
                                list.rotate_left(n / 3);
                            }
                            app.play_remote(ui.ctx(), list, 0);
                        }
                        if ui.add_enabled(has_songs, MaterialButton::outlined("Add to queue").leading_icon("add_to_queue")).clicked() {
                            app.enqueue_remote(&page.top_songs);
                        }
                        if ui.add(MaterialButton::text("Search").leading_icon("search")).clicked() {
                            app.search.query = page.info.name.clone();
                            app.search.filter = SearchFilter::All;
                            app.search.server_query.clear();
                            app.last_server_search_input = std::time::Instant::now() - std::time::Duration::from_secs(2);
                            app.search_cache = None;
                            app.go_top(Route::Search);
                        }
                    });
                });
            });
            ui.add_space(14.0);
            let tabs = [
                ("Top songs", Some(page.top_songs.len())),
                ("Albums", Some(page.albums.len())),
                ("Related", Some(page.related.len())),
                ("Bio", None),
            ];
            if let Some(t) = tab_row(ui, &tabs, tab.min(tabs.len() - 1)) {
                if let Some(v) = app.remote_artist.as_mut() {
                    v.tab = t;
                }
            }
            ui.add_space(10.0);
            match tab.min(tabs.len() - 1) {
                0 => {
                    if page.top_songs.is_empty() {
                        empty(ui, "No top songs for this artist right now.");
                    } else {
                        remote_song_list(app, ui, &page.top_songs, true);
                    }
                }
                1 => {
                    if page.albums.is_empty() {
                        empty(ui, "No albums for this artist right now.");
                    } else {
                        let albums = &page.albums;
                        crate::ui::media_grid(ui, albums.len(), 20.0, 28.0, 150.0, 50.0, |ui, i, w| {
                            album_card(app, ui, &albums[i], w);
                        });
                    }
                }
                2 => {
                    if page.related.is_empty() {
                        empty(ui, "No related artists right now.");
                    } else {
                        let related = &page.related;
                        crate::ui::media_grid(ui, related.len(), 20.0, 28.0, 132.0, 46.0, |ui, i, w| {
                            artist_card(app, ui, &related[i], w);
                        });
                    }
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
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Deezer's public API does not provide a biography. Open the artist on Deezer for more.")
                            .size(14.0)
                            .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                    );
                }
            }
        });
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
