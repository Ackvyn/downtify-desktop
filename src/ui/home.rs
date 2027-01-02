//! Home screen — port of `feature/home/HomeScreen.kt`: server status, "Jump back in",
//! "Favorite playlists" and "Recently added" shelves.

use crate::app::{App, LibraryTab, Route};
use crate::model::*;
use crate::ui::{cover_image_icon, m3, section_header};
use eframe::egui::{self, RichText, Sense, Ui};
use egui_material3::tokens::ColorRole;
use crate::ui::icons::icon;
use egui_material3::{MaterialCard2};

const ALBUM_CARD_H: f32 = 214.0;
const PLAYLIST_CARD_H: f32 = 214.0;
const RECENT_CARD_W: f32 = 140.0;

pub fn show(app: &mut App, ui: &mut Ui) {
    egui::ScrollArea::vertical()
        .id_salt("home-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Web HomeView hero: greeting, a big search / link box and the service hints.
            let mut go_search = false;
            egui::Frame::new()
                .fill(crate::theme::web::surface())
                .stroke(egui::Stroke::new(1.0, crate::theme::web::line2()))
                .corner_radius(egui::CornerRadius::same(18))
                .shadow(crate::theme::web::shadow_cover())
                .inner_margin(egui::Margin::same(28))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("What do you want to listen to?")
                            .font(crate::theme::display(30.0))
                            .color(crate::theme::web::text()),
                    );
                    ui.label(
                        RichText::new("Search for a song, or paste a link from Spotify, YouTube Music, Deezer or SoundCloud.")
                            .size(15.0)
                            .color(crate::theme::web::muted()),
                    );
                    ui.add_space(16.0);
                    let is_link = CatalogLinks::is_link(&app.search.query);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let btn_w = 126.0;
                        let box_w = (ui.available_width() - btn_w - 10.0).max(180.0);
                        let stroke = if is_link {
                            crate::theme::web::accent()
                        } else {
                            crate::theme::web::line3()
                        };
                        egui::Frame::new()
                            .fill(crate::theme::web::bg())
                            .stroke(egui::Stroke::new(1.0, stroke))
                            .corner_radius(egui::CornerRadius::same(14))
                            .inner_margin(egui::Margin { left: 16, right: 14, top: 0, bottom: 0 })
                            .show(ui, |ui| {
                                ui.set_width(box_w - 30.0);
                                ui.set_height(56.0);
                                ui.horizontal_centered(|ui| {
                                    ui.spacing_mut().item_spacing.x = 12.0;
                                    let ic = if is_link { "link" } else { "search" };
                                    let color = if is_link { crate::theme::web::accent() } else { crate::theme::web::faint() };
                                    ui.add(icon(ic).size(20.0).color(color));
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut app.search.query)
                                            .frame(egui::Frame::NONE)
                                            .margin(egui::Margin::symmetric(0, 0))
                                            .vertical_align(egui::Align::Center)
                                            .hint_text(
                                                RichText::new("Search, or paste a Spotify or YouTube Music link")
                                                    .size(15.0)
                                                    .color(crate::theme::web::faint()),
                                            )
                                            .text_color(crate::theme::web::text())
                                            .font(egui::FontId::proportional(15.0))
                                            .desired_width(ui.available_width()),
                                    );
                                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                        go_search = true;
                                    }
                                });
                            });
                        // Accent action button with an icon, 56 px tall like the web `!h-14`.
                        let label = if is_link { "Get it" } else { "Search" };
                        let btn_icon = if is_link { "download" } else { "search" };
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(btn_w, 56.0), Sense::click());
                        let bg = if resp.is_pointer_button_down_on() {
                            crate::theme::web::accent()
                        } else if resp.hovered() {
                            crate::theme::web::accent_hi()
                        } else {
                            crate::theme::web::accent()
                        };
                        ui.painter().add(egui::Shape::Rect(
                            crate::theme::web::shadow_accent().as_shape(rect, egui::CornerRadius::same(14)),
                        ));
                        ui.painter().rect_filled(rect, egui::CornerRadius::same(14), bg);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        crate::app_mcp::element(ui, "button", label, rect, true, false);
                        let fg = crate::theme::web::on_accent();
                        let galley = ui.painter().layout_no_wrap(
                            label.to_string(),
                            crate::theme::semibold(15.0),
                            fg,
                        );
                        let gap = 8.0;
                        let group_w = 16.0 + gap + galley.size().x;
                        let gx = rect.center().x - group_w / 2.0;
                        let ic_rect = egui::Rect::from_center_size(
                            egui::pos2(gx + 8.0, rect.center().y),
                            egui::vec2(16.0, 16.0),
                        );
                        ui.put(ic_rect, icon(btn_icon).size(16.0).color(fg));
                        let text_pos = egui::pos2(
                            gx + 16.0 + gap,
                            rect.center().y - galley.size().y / 2.0,
                        );
                        let text_rect = egui::Rect::from_min_size(text_pos, galley.size());
                        ui.painter().galley(text_pos, galley, fg);
                        crate::app_mcp::text(ui, "button_text", label, text_rect);
                        if resp.clicked() {
                            go_search = true;
                        }
                    });
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Spotify   ·   YouTube Music   ·   Deezer   ·   SoundCloud")
                            .size(12.0)
                            .color(crate::theme::web::faint()),
                    );
                });
            if go_search && !app.search.query.trim().is_empty() {
                app.search.is_link = CatalogLinks::is_link(&app.search.query);
                app.search.server_query.clear();
                app.search.server_pending = false;
                app.search.link_result = None;
                app.go_top(Route::Search);
            }
            ui.add_space(14.0);

            // Server status line, as on Android: icon + words in the status colour.
            let server_name = app
                .session
                .as_ref()
                .map(|s| {
                    if s.server_name.is_empty() {
                        s.base_url.clone()
                    } else {
                        s.server_name.clone()
                    }
                })
                .unwrap_or_default();
            let (status_icon, status_color, status_text) = if app.syncing {
                ("sync", m3(ui.ctx(), ColorRole::Primary), format!("Syncing {server_name}…"))
            } else {
                (
                    "cloud_done",
                    m3(ui.ctx(), ColorRole::Primary),
                    format!("Streaming from {server_name} · {} songs · {} albums", app.tracks.len(), app.albums.len()),
                )
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add(icon(status_icon).size(20.0).color(status_color));
                ui.label(RichText::new(status_text).size(14.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
            });
            ui.add_space(4.0);

            if app.tracks.is_empty() && app.syncing_initial {
                ui.add_space(18.0);
                let w = ui.available_width();
                crate::ui::skeleton_rect(ui, egui::vec2((w * 0.22).clamp(120.0, 240.0), 20.0), 6);
                ui.add_space(14.0);
                crate::ui::skeleton_card_grid(ui, 5, 150.0, 150.0, false, 2);
                crate::ui::skeleton_rect(ui, egui::vec2((w * 0.18).clamp(100.0, 200.0), 20.0), 6);
                ui.add_space(14.0);
                crate::ui::skeleton_card_grid(ui, 5, 150.0, 150.0, true, 2);
                return;
            }
            if app.tracks.is_empty() && !app.syncing {
                ui.add_space(24.0);
                ui.label(RichText::new("Your library is empty").size(20.0).strong());
                ui.label("Add music on the server, then press Sync.");
                return;
            }

            // "Jump back in": recent contexts, or liked songs + newest albums before anything was played.
            let recents: Vec<RecentContext> = if app.store.recents.is_empty() {
                let mut out = Vec::new();
                if !app.likes.is_empty() {
                    out.push(RecentContext {
                        kind: PlaybackContextType::Liked,
                        ref_id: String::new(),
                        title: "Liked songs".into(),
                        cover_track_id: app
                            .derived
                            .liked_tracks
                            .iter()
                            .find(|t| t.has_cover)
                            .map(|t| t.id.clone()),
                        played_at: 0,
                    });
                }
                for a in app.derived.newest_albums.iter().take(5) {
                    out.push(RecentContext {
                        kind: PlaybackContextType::Album,
                        ref_id: a.id.clone(),
                        title: a.title.clone(),
                        cover_track_id: a.cover_track_id(),
                        played_at: 0,
                    });
                }
                out
            } else {
                app.store.recents.clone()
            };

            if !recents.is_empty() {
                section_header(ui, "Jump back in", None);
                egui::ScrollArea::horizontal()
                    .id_salt("home-jump")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            for r in &recents {
                                let (title, placeholder, key) = recent_card(app, r);
                                let mut route = match r.kind {
                                    PlaybackContextType::Liked => Route::Liked,
                                    PlaybackContextType::Album => Route::Album(r.ref_id.clone()),
                                    PlaybackContextType::Playlist => Route::Playlist(r.ref_id.clone()),
                                    PlaybackContextType::Artist => Route::Artist(r.ref_id.clone()),
                                    PlaybackContextType::Songs => Route::Library,
                                };
                                if cover_shelf_card(app, ui, &title, None, key.as_deref(), RECENT_CARD_W, false, placeholder) {
                                    let go = std::mem::replace(&mut route, Route::Home);
                                    app.push(go);
                                }
                            }
                        });
                    });
            }

            // Favorite playlists.
            let mut faves: Vec<Playlist> = app
                .playlists
                .iter()
                .filter(|p| p.favorite && !p.liked)
                .cloned()
                .collect();
            faves.sort_by(|a, b| a.title().to_lowercase().cmp(&b.title().to_lowercase()));
            if !faves.is_empty() {
                section_header(ui, "Favorite playlists", None);
                egui::ScrollArea::horizontal()
                    .id_salt("home-faves")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            for p in &faves {
                                playlist_card(app, ui, p, 164.0);
                            }
                        });
                    });
            }

            // Recently added albums.
            let newest = app.derived.newest_albums.clone();
            if !newest.is_empty() {
                if section_header(ui, "Recently added", Some("See all")) {
                    app.library_tab = LibraryTab::Albums;
                    app.go_top(Route::Library);
                }
                egui::ScrollArea::horizontal()
                    .id_salt("home-recent")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            for album in newest.iter().take(12) {
                                album_card(app, ui, album, 172.0);
                            }
                        });
                    });
            }

            // Server download queue summary.
            if app.queue_jobs.iter().any(|j| j.status.is_active()) {
                section_header(ui, "Downloading on the server", None);
                let active: Vec<&ServerJob> = app.queue_jobs.iter().filter(|j| j.status.is_active()).collect();
                ui.add(
                    MaterialCard2::outlined().content(|ui| {
                        ui.label(format!("{} songs queued or downloading", active.len()));
                        for job in active.iter().take(6) {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{} — {}", job.title, job.artist)).size(13.0));
                                ui.label(RichText::new(format!("{:.0}%", job.progress)).size(12.0));
                            });
                        }
                    }),
                );
            }
            ui.add_space(16.0);
        });
}

fn recent_card(app: &App, r: &RecentContext) -> (String, &'static str, Option<String>) {
    let title = match r.kind {
        PlaybackContextType::Liked => "Liked songs".to_string(),
        PlaybackContextType::Songs => "Songs".to_string(),
        _ => r.title.clone(),
    };
    let placeholder = match r.kind {
        PlaybackContextType::Liked => "favorite",
        PlaybackContextType::Songs => "music_note",
        PlaybackContextType::Playlist => "queue_music",
        PlaybackContextType::Artist => "person",
        PlaybackContextType::Album => "album",
    };
    let key = match r.kind {
        PlaybackContextType::Playlist => app
            .playlists
            .iter()
            .find(|p| p.name == r.ref_id)
            .and_then(|p| app.playlist_cover_key(p))
            .or_else(|| r.cover_track_id.clone().map(|id| format!("track:{id}"))),
        PlaybackContextType::Liked => Some("liked".to_string()),
        PlaybackContextType::Songs => r
            .cover_track_id
            .clone()
            .map(|id| format!("track:{id}"))
            .or_else(|| {
                app.derived
                    .sorted_tracks
                    .iter()
                    .find_map(|t| app.cover_key_for_track(t))
            }),
        PlaybackContextType::Album => app
            .albums
            .iter()
            .find(|a| a.id == r.ref_id)
            .and_then(|a| a.cover_track_id())
            .map(|id| format!("track:{id}"))
            .or_else(|| r.cover_track_id.as_ref().map(|id| format!("track:{id}"))),
        PlaybackContextType::Artist => app
            .artists
            .iter()
            .find(|a| a.id == r.ref_id || a.name.eq_ignore_ascii_case(&r.title))
            .and_then(|a| a.cover_track_id())
            .map(|id| format!("track:{id}"))
            .or_else(|| r.cover_track_id.as_ref().map(|id| format!("track:{id}"))),
    };
    (title, placeholder, key)
}

/// A cover over text, like Android's `CoverCard`: no card background, just artwork and words.
pub fn cover_shelf_card(
    app: &mut App,
    ui: &mut Ui,
    title: &str,
    subtitle: Option<&str>,
    key: Option<&str>,
    width: f32,
    pinned: bool,
    placeholder: &str,
) -> bool {
    let mut clicked = false;
    ui.allocate_ui_with_layout(
        egui::vec2(width, width + 52.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
        ui.set_width(width);
        if crate::ui::library::cover_card_shell(app, ui, key, width, pinned, placeholder, true) {
            clicked = true;
        }
        ui.add_space(2.0);
        let t = ui.add(
            egui::Label::new(RichText::new(title).size(14.0).strong())
                .truncate()
                .sense(Sense::click()),
        );
        if t.clicked() {
            clicked = true;
        }
        if let Some(sub) = subtitle {
            let s = ui.add(
                egui::Label::new(RichText::new(sub).size(12.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)))
                    .truncate()
                    .sense(Sense::click()),
            );
            if s.clicked() {
                clicked = true;
            }
        }
    });
    clicked
}

pub fn album_card(app: &mut App, ui: &mut Ui, album: &Album, size: f32) {
    let key = album.cover_track_id().map(|id| format!("track:{id}"));
    let sub = if album.year.is_empty() {
        album.artist.clone()
    } else {
        format!("{} · {}", album.artist, album.year)
    };
    let _ = ALBUM_CARD_H;
    if cover_shelf_card(app, ui, &album.title, Some(&sub), key.as_deref(), size, false, "album") {
        app.push(Route::Album(album.id.clone()));
    }
}

pub fn playlist_card(app: &mut App, ui: &mut Ui, playlist: &Playlist, size: f32) {
    if playlist.liked {
        let count = playlist.track_ids.len();
        let sub = format!("{count} songs");
        if cover_shelf_card(
            app,
            ui,
            "Liked songs",
            Some(&sub),
            Some("liked"),
            size,
            false,
            "favorite",
        ) {
            app.push(crate::app::Route::Liked);
        }
        return;
    }
    let key = app.playlist_cover_key(playlist);
    let owner = playlist.owner.trim();
    let mut sub = if !app.playlist_is_own(playlist) && !owner.is_empty() {
        format!("by {} · {} songs", owner, app.playlist_display_count(playlist))
    } else {
        format!("{} songs", app.playlist_display_count(playlist))
    };
    if let Some(w) = app.playlist_monitor_watch(playlist) {
        let enabled = w.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
        sub.push_str(if enabled { " · Monitored" } else { " · Monitoring paused" });
    }
    let _ = PLAYLIST_CARD_H;
    if cover_shelf_card(
        app,
        ui,
        &playlist.title(),
        Some(&sub),
        key.as_deref(),
        size,
        playlist.favorite,
        "queue_music",
    ) {
        app.push(Route::Playlist(playlist.name.clone()));
    }
}

#[allow(dead_code)]
pub fn cover_placeholder(app: &mut App, ui: &mut Ui, key: Option<&str>, size: f32, placeholder: &str) {
    cover_image_icon(app, ui, key, size, 18, placeholder);
}
