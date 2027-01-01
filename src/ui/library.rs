//! Library — port of `feature/library/LibraryScreen.kt`: Songs, Albums, Artists, Playlists tabs
//! and the album, artist, playlist and liked-songs pages.
//!
//! Long lists are virtualised: only the rows on screen are built and drawn.

use crate::app::{App, LibraryTab, PlaylistLocalState, Route};
use crate::model::*;
use crate::store::LibrarySort;
use crate::ui::{cover_image, cover_image_icon, m3, section_header, track_table_header, virtual_grid, virtual_tracks};
use eframe::egui::{self, RichText, Sense, Ui};
use egui_material3::tokens::ColorRole;
use crate::ui::icons::icon;
use crate::ui::web_widgets::{MaterialButton, MaterialIconButton};

const ALBUM_CARD_W: f32 = 164.0;
const ALBUM_CARD_H: f32 = 214.0;
const ARTIST_CARD_W: f32 = 136.0;
const ARTIST_CARD_H: f32 = 164.0;
const PLAYLIST_CARD_W: f32 = 164.0;
const PLAYLIST_CARD_H: f32 = 214.0;
const GRID_GAP: f32 = 16.0;

pub fn show(app: &mut App, ui: &mut Ui) {
    ui.label(
        RichText::new("Library")
            .font(crate::theme::display(32.0))
            .color(crate::theme::web::text()),
    );
    ui.add_space(2.0);
    ui.label(
        RichText::new(format!(
            "{} songs · {} albums · {} artists · {} playlists",
            app.tracks.len(),
            app.albums.len(),
            app.artists.len(),
            app.playlists.iter().filter(|p| !p.liked).count()
        ))
        .size(13.5)
        .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
    );
    ui.add_space(10.0);
    library_tabs(app, ui);
    ui.add_space(12.0);

    match app.library_tab {
        LibraryTab::Songs => {
            let count = app.derived.sorted_tracks.len();
            if count == 0 {
                ui.label(
                    RichText::new("No songs yet. Press Sync to load the library.")
                        .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                );
                return;
            }
            let context = PlaybackContext { kind: PlaybackContextType::Songs, ref_id: String::new(), title: String::new() };
            ui.horizontal(|ui| {
                if ui.add(MaterialButton::filled("Play all").leading_icon("play_arrow")).clicked() {
                    app.play_context(ui.ctx(), &context, None, false);
                }
                if ui.add(MaterialButton::filled_tonal("Shuffle").leading_icon("shuffle")).clicked() {
                    app.play_context(ui.ctx(), &context, None, true);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let desc = app.store.settings.library_sort_descending;
                    if ui
                        .add(
                            MaterialIconButton::standard(if desc { "arrow_downward" } else { "arrow_upward" })
                                .label("Sort direction"),
                        )
                        .on_hover_text(if desc { "Newest first" } else { "Oldest first" })
                        .clicked()
                    {
                        app.store.settings.library_sort_descending = !desc;
                        app.ensure_derived();
                        app.save();
                    }
                    let sort = app.store.settings.library_sort;
                    let resp = ui.add(
                        MaterialButton::text(sort.label())
                            .leading_icon("sort")
                            .text_color(m3(ui.ctx(), ColorRole::OnSurface)),
                    );
                    egui::Popup::menu(&resp).show(|ui| {
                        ui.set_min_width(180.0);
                        let color = m3(ui.ctx(), ColorRole::OnSurface);
                        for option in [
                            LibrarySort::RecentlyAdded,
                            LibrarySort::Alphabetical,
                            LibrarySort::Artist,
                            LibrarySort::LocalOnly,
                        ] {
                            let selected = app.store.settings.library_sort == option;
                            let icon = if selected { "check" } else { "radio_button_unchecked" };
                            if ui
                                .add(MaterialButton::text(option.label()).leading_icon(icon).text_color(color))
                                .clicked()
                            {
                                if app.store.settings.library_sort != option {
                                    app.store.settings.library_sort = option;
                                    app.store.settings.library_sort_descending = option.descending_by_default();
                                    app.ensure_derived();
                                    app.save();
                                }
                                ui.close();
                            }
                        }
                    });
                });
            });
            ui.add_space(6.0);
            track_table_header(ui);
            virtual_tracks(
                app,
                ui,
                count,
                "lib-songs",
                |app, i| app.derived.sorted_tracks.get(i).cloned(),
                &context,
                true,
                false,
            );
        }
        LibraryTab::Albums => {
            let count = app.derived.sorted_albums.len();
            if count == 0 {
                ui.label(RichText::new("No albums yet.").color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
                return;
            }
            virtual_grid(ui, count, ALBUM_CARD_W, ALBUM_CARD_H, GRID_GAP, "lib-albums", |ui, idx| {
                let album = app.derived.sorted_albums[idx].clone();
                crate::ui::home::album_card(app, ui, &album, ALBUM_CARD_W);
            });
        }
        LibraryTab::Artists => {
            let count = app.derived.sorted_artists.len();
            if count == 0 {
                ui.label(RichText::new("No artists yet.").color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
                return;
            }
            virtual_grid(ui, count, ARTIST_CARD_W, ARTIST_CARD_H, GRID_GAP, "lib-artists", |ui, idx| {
                let artist = app.derived.sorted_artists[idx].clone();
                artist_card(app, ui, &artist, ARTIST_CARD_W);
            });
        }
        LibraryTab::Playlists => {
            ui.add_space(4.0);
            let (own, shared_public, private_other) = app.playlist_sections();
            let admin = app.is_admin();
            let liked = app.derived.liked_tracks.len();
            egui::ScrollArea::vertical()
                .id_salt("lib-playlists")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    playlist_section(
                        app,
                        ui,
                        "My playlists",
                        "",
                        &own,
                        Some((liked, Some("liked"))),
                    );
                    playlist_section(
                        app,
                        ui,
                        "Shared playlists",
                        if admin {
                            "Shared and public playlists from other people."
                        } else {
                            "Playlists shared with you and public playlists from other people."
                        },
                        &shared_public,
                        None,
                    );
                    if admin {
                        playlist_section(
                            app,
                            ui,
                            "Private playlists",
                            "Other people's private playlists (admin only).",
                            &private_other,
                            None,
                        );
                    }
                });
        }
    }
}

/// One titled row of playlist cards (My playlists, Shared, Public/Other).
fn playlist_section(
    app: &mut App,
    ui: &mut Ui,
    title: &str,
    hint: &str,
    items: &[usize],
    liked: Option<(usize, Option<&str>)>,
) {
    let total = items.len() + usize::from(liked.is_some());
    if total == 0 {
        return;
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .font(crate::theme::display_semibold(18.0))
                .color(crate::theme::web::text()),
        );
        ui.label(RichText::new(total.to_string()).size(13.0).color(crate::theme::web::muted()));
    });
    if !hint.is_empty() {
        ui.label(RichText::new(hint).size(12.5).color(crate::theme::web::muted()));
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if let Some((count, cover)) = liked {
            liked_card(app, ui, count, cover, PLAYLIST_CARD_W);
        }
        for &i in items {
            if let Some(p) = app.playlists.get(i).cloned() {
                crate::ui::home::playlist_card(app, ui, &p, PLAYLIST_CARD_W);
            }
        }
    });
    ui.add_space(12.0);
}

/// Underline tabs with song counts, like the web Library page.
fn library_tabs(app: &mut App, ui: &mut Ui) {
    let (own, _, _) = app.playlist_sections();
    let counts = [
        app.derived.sorted_tracks.len(),
        app.derived.sorted_albums.len(),
        app.derived.sorted_artists.len(),
        own.len() + 1,
    ];
    let muted = m3(ui.ctx(), ColorRole::OnSurfaceVariant);
    let on = m3(ui.ctx(), ColorRole::OnSurface);
    let accent = m3(ui.ctx(), ColorRole::Primary);
    let mut clicked: Option<LibraryTab> = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 26.0;
        for (tab, count) in LibraryTab::ALL.iter().zip(counts) {
            let active = app.library_tab == *tab;
            let resp = ui
                .scope(|ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(
                            RichText::new(tab.label().to_uppercase())
                                .size(12.0)
                                .strong()
                                .color(if active { on } else { muted }),
                        );
                        let count_color = if active {
                            m3(ui.ctx(), ColorRole::OnPrimaryContainer)
                        } else {
                            muted
                        };
                        let font = crate::theme::semibold(10.5);
                        let galley = ui
                            .painter()
                            .layout_no_wrap(count.to_string(), font, count_color);
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(galley.size().x + 10.0, 18.0),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::same(7),
                            if active {
                                m3(ui.ctx(), ColorRole::PrimaryContainer)
                            } else {
                                m3(ui.ctx(), ColorRole::SurfaceContainerHigh)
                            },
                        );
                        ui.painter().galley(
                            egui::pos2(
                                rect.center().x - galley.size().x / 2.0,
                                rect.center().y - galley.size().y / 2.0,
                            ),
                            galley,
                            count_color,
                        );
                    })
                })
                .response;
            let rect = resp.rect;
            let r = ui.interact(
                egui::Rect::from_min_max(
                    egui::pos2(rect.left() - 2.0, rect.top() - 4.0),
                    egui::pos2(rect.right() + 2.0, rect.bottom() + 8.0),
                ),
                ui.id().with(("lib-tab", tab.label())),
                Sense::click(),
            );
            if r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if active {
                ui.painter().rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(rect.left(), rect.bottom() + 5.0),
                        egui::pos2(rect.right(), rect.bottom() + 7.5),
                    ),
                    2,
                    accent,
                );
            }
            if r.clicked() {
                clicked = Some(*tab);
            }
        }
    });
    if let Some(tab) = clicked {
        app.library_tab = tab;
    }
    ui.add_space(8.0);
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0, m3(ui.ctx(), ColorRole::OutlineVariant));
}

fn liked_card(app: &mut App, ui: &mut Ui, count: usize, cover_key: Option<&str>, width: f32) {
    let _ = PLAYLIST_CARD_H;
    ui.allocate_ui_with_layout(
        egui::vec2(width, width + 52.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_width(width);
            if cover_card_shell(app, ui, cover_key, width, false, "favorite", true) {
                app.push(Route::Liked);
            }
            ui.add_space(2.0);
            let t = ui.add(egui::Label::new(RichText::new("Liked songs").size(14.0).strong()).truncate().sense(Sense::click()));
            let s = ui.add(
                egui::Label::new(
                    RichText::new(format!("{count} songs")).size(12.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                )
                .truncate()
                .sense(Sense::click()),
            );
            if t.clicked() || s.clicked() {
                app.push(Route::Liked);
            }
        },
    );
}

/// Shared card cover: artwork with an optional favorite pin, returns true when clicked.
pub fn cover_card_shell(
    app: &mut App,
    ui: &mut Ui,
    key: Option<&str>,
    width: f32,
    pinned: bool,
    placeholder: &str,
    clickable: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, width), if clickable { Sense::click() } else { Sense::hover() });
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)),
    );
    cover_image_icon(app, &mut child, key, width, 20, placeholder);
    if pinned {
        let pin = egui::Rect::from_min_size(
            egui::pos2(rect.max.x - 32.0, rect.min.y + 8.0),
            egui::vec2(24.0, 24.0),
        );
        ui.painter().circle_filled(pin.center(), 13.0, m3(ui.ctx(), ColorRole::PrimaryContainer));
        let mut pui = ui.new_child(egui::UiBuilder::new().max_rect(pin));
        pui.put(pin.shrink(3.0), icon("favorite").size(16.0).color(m3(ui.ctx(), ColorRole::OnPrimaryContainer)));
    }
    resp.clicked()
}

fn artist_card(app: &mut App, ui: &mut Ui, artist: &Artist, width: f32) {
    let key = artist.cover_track_id().map(|id| format!("track:{id}"));
    let _ = ARTIST_CARD_H;
    ui.allocate_ui_with_layout(egui::vec2(width, 164.0), egui::Layout::top_down(egui::Align::Center), |ui| {
        ui.set_width(width);
        let img_size = 104.0;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, img_size), Sense::click());
        let img_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(img_size, img_size));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(img_rect)
                .layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)),
        );
        cover_image_icon(app, &mut child, key.as_deref(), img_size, 255, "person");
        let name = ui.add(
            egui::Label::new(RichText::new(&artist.name).size(13.0).strong())
                .truncate()
                .sense(Sense::click()),
        );
        if resp.clicked() || name.clicked() {
            app.push(Route::Artist(artist.id.clone()));
        }
    });
}

fn collection_header(
    app: &mut App,
    ui: &mut Ui,
    cover_key: Option<&str>,
    title: &str,
    subtitle: &str,
    track_count: usize,
    context: &PlaybackContext,
) {
    ui.horizontal(|ui| {
        cover_image(app, ui, cover_key, 168.0, 24);
        ui.add_space(16.0);
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 8.0).max(260.0));
            ui.label(RichText::new(title).font(crate::theme::display(30.0)).color(crate::theme::web::text()));
            ui.label(RichText::new(subtitle).size(13.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
            ui.add_space(10.0);
            let enabled = track_count > 0;
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(enabled, MaterialButton::filled("Play").leading_icon("play_arrow"))
                    .clicked()
                {
                    app.play_context(ui.ctx(), context, None, false);
                }
                if ui
                    .add_enabled(enabled, MaterialButton::filled_tonal("Shuffle").leading_icon("shuffle"))
                    .clicked()
                {
                    app.play_context(ui.ctx(), context, None, true);
                }
                if ui
                    .add_enabled(enabled, MaterialButton::outlined("Add to queue").leading_icon("add_to_queue"))
                    .clicked()
                {
                    let tracks = app.context_tracks(context);
                    let n = tracks.len();
                    for t in tracks {
                        app.add_to_queue_track(t);
                    }
                    app.toast(format!("Added {n} songs to the queue"));
                }
            });
        });
    });
    ui.add_space(10.0);
}

fn not_found(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
}

pub fn album_page(app: &mut App, ui: &mut Ui, album_id: &str) {
    let Some(album) = app.albums.iter().find(|a| a.id == album_id).cloned() else {
        not_found(ui, "Album not found.");
        return;
    };
    let key = album.cover_track_id().map(|id| format!("track:{id}"));
    let subtitle = format!(
        "{} · {} · {} · {} songs, {} min",
        album.artist,
        album.year,
        if album.tracks.iter().all(|t| t.is_lossless()) { "Lossless" } else { "Mixed formats" },
        album.track_count(),
        total_minutes(album.duration())
    );
    let context = PlaybackContext { kind: PlaybackContextType::Album, ref_id: album.id.clone(), title: album.title.clone() };
    collection_header(app, ui, key.as_deref(), &album.title, &subtitle, album.tracks.len(), &context);
    if !album.artist_id.is_empty() {
        if ui
            .add(MaterialButton::text(format!("More by {}", album.artist)).leading_icon("person"))
            .clicked()
        {
            app.push(Route::Artist(album.artist_id.clone()));
        }
        ui.add_space(4.0);
    }
    let count = album.tracks.len();
    track_table_header(ui);
    virtual_tracks(
        app,
        ui,
        count,
        ("album", album.id.clone()),
        |app, i| {
            app.albums
                .iter()
                .find(|a| a.id == context.ref_id)
                .and_then(|a| a.tracks.get(i).cloned())
        },
        &context,
        false,
        false,
    );
}

pub fn artist_page(app: &mut App, ui: &mut Ui, artist_id: &str) {
    let Some(artist) = app.artists.iter().find(|a| a.id == artist_id).cloned() else {
        not_found(ui, "Artist not found.");
        return;
    };
    let key = artist.cover_track_id().map(|id| format!("track:{id}"));
    let subtitle = format!("{} albums · {} songs", artist.albums.len(), artist.tracks.len());
    let context = PlaybackContext { kind: PlaybackContextType::Artist, ref_id: artist.id.clone(), title: artist.name.clone() };
    collection_header(app, ui, key.as_deref(), &artist.name, &subtitle, artist.tracks.len(), &context);
    if !artist.albums.is_empty() {
        ui.label(RichText::new("Albums").size(16.0).strong());
        egui::ScrollArea::horizontal()
            .id_salt("artist-albums")
            .max_height(ALBUM_CARD_H + 12.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GRID_GAP;
                    for album in &artist.albums {
                        let album = album.clone();
                        crate::ui::home::album_card(app, ui, &album, 148.0);
                    }
                });
            });
    }
    section_header(ui, "Songs", None);
    track_table_header(ui);
    let count = artist.tracks.len();
    virtual_tracks(
        app,
        ui,
        count,
        ("artist", artist.id.clone()),
        |app, i| {
            app.artists
                .iter()
                .find(|a| a.id == context.ref_id)
                .and_then(|a| a.tracks.get(i).cloned())
        },
        &context,
        true,
        false,
    );
}

pub fn liked_page(app: &mut App, ui: &mut Ui) {
    let count = app.derived.liked_tracks.len();
    let subtitle = format!("{count} songs");
    let context = PlaybackContext { kind: PlaybackContextType::Liked, ref_id: String::new(), title: "Liked songs".into() };
    collection_header(app, ui, Some("liked"), "Liked songs", &subtitle, count, &context);
    if count == 0 {
        ui.label(RichText::new("Songs you like appear here.").color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
        return;
    }
    track_table_header(ui);
    virtual_tracks(
        app,
        ui,
        count,
        "liked-tracks",
        |app, i| app.derived.liked_tracks.get(i).cloned(),
        &context,
        true,
        false,
    );
}

pub fn playlist_page(app: &mut App, ui: &mut Ui, name: &str) {
    let Some(index) = app.playlists.iter().position(|p| p.name == name) else {
        not_found(ui, "Playlist not found.");
        return;
    };
    let playlist = app.playlists[index].clone();
    if playlist.liked {
        liked_page(app, ui);
        return;
    }
    let (count, total_secs) = app.ensure_playlist_tracks(name);
    let playlist_tracks: Vec<Track> = app
        .playlist_view
        .as_ref()
        .and_then(|(n, _, tracks)| if n == name { Some(tracks.clone()) } else { None })
        .unwrap_or_default();
    let local_state = app.playlist_local_state(&playlist, &playlist_tracks);
    let key = app.playlist_cover_key(&playlist);
    let linked = playlist.youtube_url().is_some();
    let missing_server = playlist_tracks.iter().filter(|t| t.id.starts_with("remote:")).count();
    let missing_server_tag = match missing_server {
        0 => String::new(),
        1 => " · 1 song not on server".to_string(),
        n => format!(" · {n} songs not on server"),
    };
    let owner = playlist.owner.trim();
    let owner_tag = if !app.playlist_is_own(&playlist) && !owner.is_empty() {
        format!("by {owner} · ")
    } else {
        String::new()
    };
    let share_tag = if app.playlist_is_own(&playlist) || app.is_admin() {
        match playlist.visibility.as_str() {
            "public" => " · Public".to_string(),
            "shared" => match playlist.shared_with.len() {
                1 => " · Shared with 1 person".to_string(),
                n if n > 1 => format!(" · Shared with {n} people"),
                _ => " · Shared".to_string(),
            },
            _ => String::new(),
        }
    } else {
        String::new()
    };
    let subtitle = format!(
        "{}{} · {} songs · {} min{}{}{}{}",
        owner_tag,
        if playlist.favorite {
            "Favorite"
        } else if linked {
            "Playlist · YouTube"
        } else {
            "Playlist"
        },
        count,
        total_minutes(total_secs),
        share_tag,
        if linked { " · refreshed from YouTube" } else { "" },
        missing_server_tag,
        if count < playlist.track_ids.len() { " · some songs are not in the library yet" } else { "" }
    );
    let context = PlaybackContext { kind: PlaybackContextType::Playlist, ref_id: playlist.name.clone(), title: playlist.title() };
    collection_header(app, ui, key.as_deref(), &playlist.title(), &subtitle, count, &context);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if playlist.favorite_supported {
            let (icon, label) = if playlist.favorite {
                ("favorite", "Unfavorite")
            } else {
                ("favorite_border", "Favorite")
            };
            if ui.add(MaterialButton::text(label).leading_icon(icon)).clicked() {
                app.toggle_playlist_favorite(ui.ctx(), index);
            }
        }
        if count > 0 {
            match local_state {
                PlaylistLocalState::Downloading => {
                    ui.add_enabled(
                        false,
                        MaterialButton::text("Downloading…").leading_icon("download"),
                    );
                    ui.add(egui::Spinner::new().size(16.0).color(m3(ui.ctx(), ColorRole::Primary)));
                }
                PlaylistLocalState::Downloaded => {
                    egui::Frame::new()
                        .fill(crate::theme::web::surface2())
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                ui.add(icon("check_circle").size(16.0).color(m3(ui.ctx(), ColorRole::Primary)));
                                ui.label(
                                    RichText::new("Downloaded")
                                        .size(13.0)
                                        .strong()
                                        .color(crate::theme::web::text()),
                                );
                            });
                        })
                        .response
                        .on_hover_text("All songs of this playlist are in the local music folder and the local playlist file is up to date");
                }
                PlaylistLocalState::NeedsUpdate { missing } => {
                    let label = if missing > 0 {
                        format!("Update playlist ({missing} new)")
                    } else {
                        "Update playlist".to_string()
                    };
                    let resp = ui
                        .add(MaterialButton::text(label).leading_icon("sync"))
                        .on_hover_text("Download missing songs to the local music folder and update the local playlist file");
                    if resp.clicked() {
                        app.download_playlist(ui.ctx(), &playlist.name);
                    }
                }
                PlaylistLocalState::NotDownloaded => {
                    if ui
                        .add(MaterialButton::text("Download playlist").leading_icon("download"))
                        .on_hover_text("Download all songs to the local music folder as Artist/Album folders and a playlist file")
                        .clicked()
                    {
                        app.download_playlist(ui.ctx(), &playlist.name);
                    }
                }
            }
        }
        if app.can_share_playlist(&playlist) {
            let (share_icon, share_label) = match playlist.visibility.as_str() {
                "public" => ("globe", "Share…"),
                "shared" => ("users", "Share…"),
                _ => ("share", "Share…"),
            };
            if ui.add(MaterialButton::text(share_label).leading_icon(share_icon)).clicked() {
                app.open_share_dialog(ui.ctx(), &playlist.name);
            }
        }
        if app.can_follow_playlist(&playlist) {
            let (icon, label) = if playlist.followed {
                ("favorite", "Following")
            } else {
                ("favorite_border", "Follow")
            };
            if ui.add(MaterialButton::text(label).leading_icon(icon)).clicked() {
                app.follow_playlist(ui.ctx(), &playlist.name, &playlist.title(), !playlist.followed);
            }
        }
        if app.can_copy_playlist(&playlist) {
            if ui.add(MaterialButton::text("Save a copy").leading_icon("copy")).clicked() {
                app.copy_playlist(ui.ctx(), &playlist.name);
            }
        }
        if app.can_rename_playlist(&playlist) {
            if ui.add(MaterialButton::text("Rename").leading_icon("pencil")).clicked() {
                app.open_rename_dialog(&playlist.name);
            }
        }
        if app.can_detach_playlist(&playlist) {
            if ui.add(MaterialButton::text("Detach from source").leading_icon("link")).clicked() {
                app.detach_playlist(ui.ctx(), &playlist.name, &playlist.title());
            }
        }
    });
    ui.add_space(4.0);
    track_table_header(ui);
    virtual_tracks(
        app,
        ui,
        count,
        ("playlist", playlist.name.clone()),
        |app, i| {
            app.playlist_view.as_ref().and_then(|(n, _, tracks)| {
                if n == &context.ref_id {
                    tracks.get(i).cloned()
                } else {
                    None
                }
            })
        },
        &context,
        true,
        false,
    );
}
