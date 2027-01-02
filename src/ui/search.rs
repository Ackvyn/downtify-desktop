//! Search — web-style Search page: header, tips, recent searches and
//! YouTube Music results, with the local library and pasted links still supported.

use crate::app::{App, Route, SearchFilter, ServerCatalog};
use crate::model::*;
use crate::theme::web as t;
use crate::ui::icons::paint_icon;
use crate::ui::web_widgets::{MaterialButton, MaterialChip, MaterialIconButton};
use eframe::egui::{self, Align, Layout, RichText, Sense, Stroke, Ui};

const ALL_SONGS: usize = 8;
const ALL_ALBUMS: usize = 6;
const ALL_ARTISTS: usize = 6;

fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .font(crate::theme::display(32.0))
            .color(t::text()),
    );
    ui.add_space(2.0);
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).size(13.5).color(t::muted()));
    }
}

fn tip_card(ui: &mut Ui, icon_name: &str, accent: egui::Color32, title: &str, body: &str) {
    let width = ui.available_width();
    let height = 158.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    ui.painter().rect_filled(rect, egui::CornerRadius::same(14), t::surface());
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(14),
        Stroke::new(1.0, t::line2()),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink(20.0);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::LEFT)),
    );
    child.set_width(inner.width());
    let (icon_rect, _) = child.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::hover());
    let bg = egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 30);
    child.painter().rect_filled(icon_rect, egui::CornerRadius::same(10), bg);
    let ir = egui::Rect::from_center_size(icon_rect.center(), egui::vec2(20.0, 20.0));
    paint_icon(&child, ir, icon_name, accent);
    child.add_space(8.0);
    child.label(RichText::new(title).font(crate::theme::semibold(15.0)).color(t::text()));
    child.add_space(2.0);
    child.add(
        egui::Label::new(RichText::new(body).size(13.0).color(t::muted()))
            .wrap()
            .selectable(false),
    );
}

fn empty_state(ui: &mut Ui, icon_name: &str, title: &str, body: &str, retry: bool) -> bool {
    let mut clicked = false;
    egui::Frame::new()
        .fill(t::surface())
        .stroke(Stroke::new(1.0, t::line2()))
        .shadow(t::shadow_cover())
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(24, 28))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 22.0, t::surface2());
                let ir = egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0));
                paint_icon(ui, ir, icon_name, t::muted());
                ui.add_space(10.0);
                ui.label(
                    RichText::new(title)
                        .font(crate::theme::semibold(16.0))
                        .color(t::text()),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(RichText::new(body).size(13.0).color(t::muted()))
                        .wrap()
                        .selectable(false),
                );
                if retry {
                    ui.add_space(12.0);
                    if ui
                        .add(MaterialButton::filled_tonal("Try again").leading_icon("refresh"))
                        .clicked()
                    {
                        clicked = true;
                    }
                }
            });
        });
    clicked
}

fn skeleton_rows(ui: &mut Ui) {
    for _ in 0..6 {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(200.0), 56.0),
            Sense::hover(),
        );
        let cover = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 10.0, rect.center().y - 20.0),
            egui::vec2(40.0, 40.0),
        );
        ui.painter().rect_filled(cover, egui::CornerRadius::same(6), t::surface2());
        let line1 = egui::Rect::from_min_size(
            egui::pos2(cover.right() + 12.0, rect.center().y - 13.0),
            egui::vec2((rect.width() * 0.28).clamp(80.0, 260.0), 11.0),
        );
        let line2 = egui::Rect::from_min_size(
            egui::pos2(line1.left(), rect.center().y + 3.0),
            egui::vec2((rect.width() * 0.18).clamp(60.0, 180.0), 9.0),
        );
        ui.painter().rect_filled(line1, egui::CornerRadius::same(4), t::surface2());
        ui.painter().rect_filled(line2, egui::CornerRadius::same(4), t::surface2());
        ui.add_space(8.0);
    }
}

fn recent_chip(ui: &mut Ui, text: &str) -> bool {
    let font = crate::theme::medium(13.5);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), t::text2());
    let w = galley.size().x + 46.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w.ceil(), 36.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(255),
        if hovered { t::raised() } else { t::surface2() },
    );
    let ir = egui::Rect::from_center_size(egui::pos2(rect.left() + 21.0, rect.center().y), egui::vec2(14.0, 14.0));
    paint_icon(ui, ir, "schedule", t::faint());
    ui.painter().text(
        egui::pos2(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        if hovered { t::text() } else { t::text2() },
    );
    resp.clicked()
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let query = app.search.query.trim().to_string();
    if query.is_empty() {
        page_header(ui, "Search", "Find songs, albums and artists on YouTube Music.");
        ui.add_space(20.0);
        let tips = [
            (
                "search",
                t::accent(),
                "Search by name",
                "Type an artist, album or song — results come from YouTube Music.",
            ),
            (
                "library_music",
                if t::is_light() { egui::Color32::from_rgb(0x0b, 0x7a, 0x3a) } else { egui::Color32::from_rgb(0x1e, 0xd7, 0x60) },
                "Paste a Spotify link",
                "Tracks, albums and whole playlists, with Spotify’s tags and artwork.",
            ),
            (
                "smart_display",
                if t::is_light() { egui::Color32::from_rgb(0xb3, 0x26, 0x1e) } else { egui::Color32::from_rgb(0xff, 0x4d, 0x4d) },
                "Paste a YouTube Music link",
                "Songs, albums, playlists — or an artist’s page to see every release.",
            ),
        ];
        let gap = 16.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let w = ((ui.available_width() - gap * 2.0) / 3.0).max(140.0);
            for (icon_name, accent, title, body) in tips {
                ui.allocate_ui_with_layout(
                    egui::vec2(w, 158.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(w);
                        tip_card(ui, icon_name, accent, title, body);
                    },
                );
            }
        });
        let recent = app.store.recent_searches.clone();
        if !recent.is_empty() {
            ui.add_space(28.0);
            let mut clear = false;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Recent searches")
                        .font(crate::theme::display_semibold(18.0))
                        .color(t::text()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(MaterialButton::text("Clear")).clicked() {
                        clear = true;
                    }
                });
            });
            ui.add_space(8.0);
            let mut picked = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                for term in &recent {
                    if recent_chip(ui, term) {
                        picked = Some(term.clone());
                    }
                }
            });
            if clear {
                app.clear_recent_searches();
            } else if let Some(term) = picked {
                app.search_recent(term);
            }
        }
        return;
    }

    let is_link = CatalogLinks::is_link(&query);
    schedule_server_search(app, ui, &query, is_link);
    let searching = app.search.server_pending && app.search.server_query == query;
    page_header(
        ui,
        &format!("Results for “{query}”"),
        if searching { "Searching…" } else { "" },
    );
    ui.add_space(12.0);

    let counts = match &app.search.server_result {
        Some(Ok(cat)) => (cat.songs.len(), cat.albums.len(), cat.artists.len()),
        _ => (0, 0, 0),
    };
    let labels: Vec<(SearchFilter, String)> = SearchFilter::ALL
        .iter()
        .map(|f| {
            let label = match f {
                SearchFilter::All => "All".to_string(),
                SearchFilter::Songs if counts.0 > 0 => format!("Songs {}", counts.0),
                SearchFilter::Songs => "Songs".to_string(),
                SearchFilter::Albums if counts.1 > 0 => format!("Albums {}", counts.1),
                SearchFilter::Albums => "Albums".to_string(),
                SearchFilter::Artists if counts.2 > 0 => format!("Artists {}", counts.2),
                SearchFilter::Artists => "Artists".to_string(),
                SearchFilter::Playlists => "Playlists".to_string(),
            };
            (*f, label)
        })
        .collect();
    let mut next_filter = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (filter, label) in &labels {
            let mut sel = app.search.filter == *filter;
            if MaterialChip::filter(label.clone(), &mut sel).show(ui).clicked() {
                next_filter = Some(*filter);
            }
        }
    });
    if let Some(f) = next_filter {
        app.search.filter = f;
    }
    ui.add_space(12.0);

    egui::ScrollArea::vertical()
        .id_salt("search-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if is_link {
                link_results(app, ui, &query);
            } else {
                search_results(app, ui, &query);
            }
        });
}

fn schedule_server_search(app: &mut App, ui: &Ui, query: &str, is_link: bool) {
    if app.search.server_query == query {
        return;
    }
    if !is_link && query.chars().count() < 2 {
        return;
    }
    let elapsed = app.last_server_search_input.elapsed().as_secs_f32();
    if elapsed < 0.6 {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(600));
        return;
    }
    // One request at a time: a newer query waits for the running one, instead
    // of piling up slow server calls while the user keeps typing.
    if app.search.server_pending {
        return;
    }
    if !is_link {
        app.record_search(query);
    }
    app.search.server_generation = app.search.server_generation.wrapping_add(1);
    let generation = app.search.server_generation;
    app.search.server_query = query.to_string();
    app.search.server_pending = true;
    app.search.server_result = None;
    app.search.link_result = None;
    app.search.is_link = is_link;
    let http = app.http.clone();
    let api = app.session.clone().map(|session| {
        crate::network::Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie)
    });
    let tx = app.tx.clone();
    let ctx = ui.ctx().clone();
    let q = query.to_string();
    let want_albums = app.store.settings.search_albums;
    let offline = app.server_offline;
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        let label = q.clone();
        let cache_key = q.trim().to_lowercase();
        if is_link {
            let cached_link = crate::app::read_page_cache::<crate::model::ResolvedLink>("link", &cache_key);
            if let Some(link) = cached_link.clone() {
                let _ = tx.send(crate::app::Msg::LinkResolved { url: q.clone(), generation, result: Ok(link) });
                ctx.request_repaint();
            }
            let fetched = if offline {
                Err("The server is offline. Open links after it comes back.".to_string())
            } else if let Some(api) = api.as_ref() {
                api.resolve(&q).map_err(|e| e.message())
            } else {
                Err("Connect to the server to open links.".to_string())
            };
            let result = match fetched {
                Ok(link) => {
                    crate::app::write_page_cache("link", &cache_key, &link);
                    Ok(link)
                }
                Err(e) => match cached_link {
                    Some(link) => Ok(link),
                    None => Err(e),
                },
            };
            let _ = tx.send(crate::app::Msg::LinkResolved { url: q, generation, result });
        } else {
            let cached_catalog = crate::app::read_page_cache::<ServerCatalog>("search", &cache_key);
            if let Some(cat) = cached_catalog.clone() {
                let _ = tx.send(crate::app::Msg::ServerSearchPartial {
                    query: q.clone(),
                    generation,
                    result: cat,
                });
                ctx.request_repaint();
            }
            let direct_fallback = move |query: &str| -> Result<(Vec<crate::model::RemoteSong>, Vec<crate::model::RemoteAlbum>), String> {
                crate::network::direct::search_direct(query, want_albums)
            };
            let fetched = if offline || api.is_none() {
                let artists = crate::network::direct::deezer_search_artists(&q, 8).unwrap_or_default();
                direct_fallback(&q).map(|(songs, albums)| ServerCatalog { songs, albums, artists })
            } else {
                let api = api.as_ref().unwrap();
                // Run the song and album searches at the same time.
                let albums_api = crate::network::Api::new(
                    api.http.clone(),
                    api.base_url.clone(),
                    api.token.clone(),
                );
                let q_albums = q.clone();
                let q_artists = q.clone();
                let songs_and_albums = std::thread::scope(|scope| {
                    let albums = scope.spawn(move || {
                        if want_albums {
                            albums_api.search_albums(&q_albums, 10).unwrap_or_default()
                        } else {
                            vec![]
                        }
                    });
                    let artists = scope.spawn(move || {
                        crate::network::direct::deezer_search_artists(&q_artists, 8).unwrap_or_default()
                    });
                    let songs = api.search_songs(&q);
                    // Show the songs as soon as they arrive; albums and artists
                    // follow in the final result.
                    if let Ok(ref songs) = songs {
                        let partial = ServerCatalog {
                            songs: songs.clone(),
                            albums: cached_catalog.as_ref().map(|c| c.albums.clone()).unwrap_or_default(),
                            artists: cached_catalog.as_ref().map(|c| c.artists.clone()).unwrap_or_default(),
                        };
                        let _ = tx.send(crate::app::Msg::ServerSearchPartial {
                            query: q.clone(),
                            generation,
                            result: partial,
                        });
                        ctx.request_repaint();
                    }
                    let albums = albums.join().unwrap_or_default();
                    let artists = artists.join().unwrap_or_default();
                    (songs, albums, artists)
                });
                match songs_and_albums {
                    (Ok(songs), albums, artists) => Ok(ServerCatalog { songs, albums, artists }),
                    (Err(e), albums, artists) => match direct_fallback(&q) {
                        Ok((songs, direct_albums)) => {
                            let albums = if albums.is_empty() { direct_albums } else { albums };
                            Ok(ServerCatalog { songs, albums, artists })
                        }
                        Err(_) => Err(e.message()),
                    },
                }
            };
            let result = match fetched {
                Ok(cat) => {
                    crate::app::write_page_cache("search", &cache_key, &cat);
                    Ok(std::sync::Arc::new(cat))
                }
                Err(e) => match cached_catalog {
                    Some(cat) => Ok(std::sync::Arc::new(cat)),
                    None => Err(e),
                },
            };
            let _ = tx.send(crate::app::Msg::ServerSearch { query: q, generation, result });
        }
        if crate::perf_enabled() {
            eprintln!("[perf] server lookup {:?} took {:.0} ms", label, started.elapsed().as_secs_f64() * 1000.0);
        }
        ctx.request_repaint();
    });
}

fn retry_search(app: &mut App, ctx: &egui::Context) {
    app.search.server_generation = app.search.server_generation.wrapping_add(1);
    app.search.server_query.clear();
    app.search.server_pending = false;
    app.search.server_result = None;
    app.search.link_result = None;
    app.last_server_search_input = std::time::Instant::now() - std::time::Duration::from_secs(1);
    ctx.request_repaint();
}

fn section_heading(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(crate::theme::display_semibold(20.0))
            .color(t::text()),
    );
    ui.add_space(4.0);
}

fn render_catalog(app: &mut App, ui: &mut Ui, cat: &ServerCatalog, filter: SearchFilter) -> bool {
    let mut shown = false;
    let show_all = filter == SearchFilter::All;
    if matches!(filter, SearchFilter::All | SearchFilter::Songs) && !cat.songs.is_empty() {
        let limit = if show_all { cat.songs.len().min(ALL_SONGS) } else { cat.songs.len() };
        let songs = &cat.songs[..limit];
        if show_all {
            section_heading(ui, "Songs");
        }
        remote_song_list(app, ui, songs, true);
        if show_all && cat.songs.len() > limit {
            ui.add_space(2.0);
            if ui
                .add(MaterialButton::text(format!("Show all {} songs", cat.songs.len())))
                .clicked()
            {
                app.search.filter = SearchFilter::Songs;
            }
        }
        ui.add_space(24.0);
        shown = true;
    }
    if matches!(filter, SearchFilter::All | SearchFilter::Albums) && !cat.albums.is_empty() {
        let limit = if show_all { cat.albums.len().min(ALL_ALBUMS) } else { cat.albums.len() };
        let albums = &cat.albums[..limit];
        if show_all {
            section_heading(ui, "Albums");
        }
        crate::ui::media_grid(ui, albums.len(), 20.0, 28.0, 150.0, 50.0, |ui, i, w| {
            crate::ui::discover::album_card(app, ui, &albums[i], w);
        });
        ui.add_space(24.0);
        shown = true;
    }
    if matches!(filter, SearchFilter::All | SearchFilter::Artists) && !cat.artists.is_empty() {
        let limit = if show_all { cat.artists.len().min(ALL_ARTISTS) } else { cat.artists.len() };
        let artists = &cat.artists[..limit];
        if show_all {
            section_heading(ui, "Artists");
        }
        crate::ui::media_grid(ui, artists.len(), 20.0, 28.0, 132.0, 46.0, |ui, i, w| {
            crate::ui::discover::artist_card(app, ui, &artists[i], w);
        });
        ui.add_space(24.0);
        shown = true;
    }
    shown
}

fn searching_more(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().size(16.0).color(crate::theme::web::accent()));
        ui.label(
            RichText::new("Searching online…")
                .size(13.0)
                .color(t::muted()),
        );
    });
}

fn search_results(app: &mut App, ui: &mut Ui, query: &str) {
    let filter = app.search.filter;
    // Local songs are ready at once; never wait for the network to show them.
    let has_local = local_results(app, ui, query, filter);
    if has_local {
        ui.add_space(18.0);
    }
    if app.search.server_query != query {
        if query.chars().count() >= 2 {
            if has_local {
                searching_more(ui);
            } else {
                skeleton_rows(ui);
            }
        }
        return;
    }
    let pending = app.search.server_pending;
    match app.search.server_result.clone() {
        Some(Ok(cat)) => {
            let shown = render_catalog(app, ui, &cat, filter);
            if pending {
                if has_local || shown {
                    ui.add_space(6.0);
                    searching_more(ui);
                } else {
                    skeleton_rows(ui);
                }
            } else if !shown && !has_local {
                let _ = empty_state(
                    ui,
                    "search",
                    "Nothing found",
                    "Try other words — an artist and a song title usually works best.",
                    false,
                );
            }
        }
        Some(Err(e)) => {
            let retry = empty_state(ui, "alert", "Search didn't work", &e, true);
            if retry {
                retry_search(app, ui.ctx());
            }
        }
        None => {
            if pending && has_local {
                searching_more(ui);
            } else {
                skeleton_rows(ui);
            }
        }
    }
}

fn link_results(app: &mut App, ui: &mut Ui, query: &str) {
    if app.search.server_query != query || (app.search.server_pending && app.search.link_result.is_none()) {
        skeleton_rows(ui);
        return;
    }
    match app.search.link_result.clone() {
        Some(Ok(link)) => link_card(app, ui, link),
        Some(Err(e)) => {
            let retry = empty_state(ui, "alert", "Couldn't open this link", &e, true);
            if retry {
                retry_search(app, ui.ctx());
            }
        }
        None => {}
    }
}

fn local_results(app: &mut App, ui: &mut Ui, query: &str, filter: SearchFilter) -> bool {
    let cache_ok = matches!(
        &app.search_cache,
        Some((q, f, v, _)) if q == query && *f == filter && *v == app.data_version
    );
    if !cache_ok {
        let index_ok = matches!(&app.search_index, Some((v, _)) if *v == app.data_version);
        if !index_ok {
            let started = std::time::Instant::now();
            let songs = app.tracks.iter().enumerate().map(|(i, t)| {
                (i, TextSearch::normalize(&format!("{} {} {}", t.display_title(), t.display_artist(), t.album)))
            }).collect();
            let albums = app.albums.iter().enumerate().map(|(i, a)| {
                (i, TextSearch::normalize(&format!("{} {}", a.title, a.artist)))
            }).collect();
            let artists = app.artists.iter().enumerate().map(|(i, a)| {
                (i, TextSearch::normalize(&a.name))
            }).collect();
            let playlists = app.playlists.iter().enumerate().map(|(i, p)| {
                (i, TextSearch::normalize(&p.name))
            }).collect();
            app.search_index = Some((app.data_version, crate::app::SearchIndex { songs, albums, artists, playlists }));
            if crate::perf_enabled() {
                eprintln!("[perf] search index built in {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
            }
        }
        let started = std::time::Instant::now();
        let words: Vec<String> = TextSearch::normalize(query)
            .split(' ')
            .filter(|w| !w.is_empty())
            .map(String::from)
            .collect();
        let hit = |hay: &str| !words.is_empty() && words.iter().all(|w| hay.contains(w.as_str()));
        let n_albums = match filter { SearchFilter::All => 3, SearchFilter::Albums => 200, _ => 0 };
        let n_artists = match filter { SearchFilter::All => 3, SearchFilter::Artists => 200, _ => 0 };
        let n_playlists = match filter { SearchFilter::All => 3, SearchFilter::Playlists => 200, _ => 0 };
        let n_songs = match filter { SearchFilter::All => ALL_SONGS, SearchFilter::Songs => 200, _ => 0 };
        let (song_i, album_i, artist_i, playlist_i) = {
            let Some((_, idx)) = app.search_index.as_ref() else {
                return false;
            };
            let songs: Vec<usize> = idx.songs.iter().filter(|(_, h)| hit(h)).map(|(i, _)| *i).take(n_songs).collect();
            let albums: Vec<usize> = idx.albums.iter().filter(|(_, h)| hit(h)).map(|(i, _)| *i).take(n_albums).collect();
            let artists: Vec<usize> = idx.artists.iter().filter(|(_, h)| hit(h)).map(|(i, _)| *i).take(n_artists).collect();
            let playlists: Vec<usize> = idx.playlists.iter()
                .filter(|(i, h)| { let p = &app.playlists[*i]; !p.liked && hit(h) })
                .map(|(i, _)| *i).take(n_playlists).collect();
            (songs, albums, artists, playlists)
        };
        let songs: Vec<Track> = song_i.into_iter().filter_map(|i| app.tracks.get(i).cloned()).collect();
        let albums: Vec<Album> = album_i.into_iter().filter_map(|i| app.albums.get(i).cloned()).collect();
        let artists: Vec<Artist> = artist_i.into_iter().filter_map(|i| app.artists.get(i).cloned()).collect();
        let playlists: Vec<Playlist> = playlist_i.into_iter().filter_map(|i| app.playlists.get(i).cloned()).collect();
        if crate::perf_enabled() && started.elapsed().as_secs_f64() > 0.005 {
            eprintln!("[perf] local filter {:?} took {:.1} ms", query, started.elapsed().as_secs_f64() * 1000.0);
        }
        app.search_cache = Some((
            query.to_string(),
            filter,
            app.data_version,
            std::sync::Arc::new(crate::app::LocalSearchResults { songs, albums, artists, playlists }),
        ));
    }
    let data = app.search_cache.as_ref().map(|(_, _, _, d)| d.clone()).unwrap();
    if data.albums.is_empty() && data.artists.is_empty() && data.playlists.is_empty() && data.songs.is_empty() {
        return false;
    }
    section_heading(ui, "In your library");
    if !data.songs.is_empty() {
        if filter != SearchFilter::Songs {
            ui.label(RichText::new("Songs").font(crate::theme::semibold(16.0)).color(t::text()));
            ui.add_space(2.0);
        }
        let context = PlaybackContext { kind: PlaybackContextType::Songs, ref_id: String::new(), title: String::new() };
        for (i, track) in data.songs.iter().enumerate() {
            crate::ui::track_row(app, ui, track, &context, true, false, i);
        }
        ui.add_space(16.0);
    }
    if !data.artists.is_empty() {
        ui.label(RichText::new("Artists").font(crate::theme::semibold(16.0)).color(t::text()));
        ui.add_space(2.0);
        for artist in &data.artists {
            let sel = ui.add(
                egui::Label::new(RichText::new(&artist.name).size(15.0).strong().color(t::text()))
                    .sense(Sense::click()),
            );
            if sel.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if sel.clicked() {
                app.push(Route::Artist(artist.id.clone()));
            }
        }
        ui.add_space(16.0);
    }
    if !data.albums.is_empty() {
        ui.label(RichText::new("Albums").font(crate::theme::semibold(16.0)).color(t::text()));
        ui.add_space(2.0);
        let albums = &data.albums;
        crate::ui::media_grid(ui, albums.len(), 20.0, 28.0, 150.0, 50.0, |ui, i, w| {
            crate::ui::home::album_card(app, ui, &albums[i], w);
        });
        ui.add_space(16.0);
    }
    if !data.playlists.is_empty() {
        ui.label(RichText::new("Playlists").font(crate::theme::semibold(16.0)).color(t::text()));
        ui.add_space(2.0);
        let playlists = &data.playlists;
        crate::ui::media_grid(ui, playlists.len(), 20.0, 28.0, 150.0, 50.0, |ui, i, w| {
            crate::ui::home::playlist_card(app, ui, &playlists[i], w);
        });
        ui.add_space(16.0);
    }
    true
}

fn link_card(app: &mut App, ui: &mut Ui, link: ResolvedLink) {
    let kind = match link.kind {
        LinkKind::Track => "Track",
        LinkKind::Album => "Album",
        LinkKind::Playlist => "Playlist",
        LinkKind::Artist => "Artist",
    };
    ui.label(RichText::new(&link.name).font(crate::theme::display_semibold(20.0)).color(t::text()));
    ui.label(
        RichText::new(format!("{} · {} · {} tracks", kind, link.subtitle, link.tracks.len()))
            .size(13.0)
            .color(t::muted()),
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if !link.tracks.is_empty() && ui.add(MaterialButton::filled("Play all").leading_icon("play_arrow")).clicked() {
            app.play_remote(ui.ctx(), link.tracks.clone(), 0);
        }
        if ui.add(MaterialButton::filled_tonal("Download").leading_icon("download")).clicked() {
            let playlist_url = CatalogLinks::is_playlist(&link.url).then(|| link.url.clone());
            let title = link.name.clone();
            app.queue_remote_download(ui.ctx(), link.tracks.clone(), playlist_url, title);
        }
    });
    if !link.tracks.is_empty() {
        ui.add_space(8.0);
        remote_song_list(app, ui, &link.tracks, true);
    }
    if !link.albums.is_empty() {
        ui.add_space(8.0);
        for album in &link.albums {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} — {}", album.title, album.artist)).size(14.0));
                if ui.add(MaterialButton::text("Download album")).clicked() {
                    download_album(app, ui, album.clone());
                }
            });
        }
    }
}

pub(crate) fn download_album(app: &mut App, ui: &Ui, album: RemoteAlbum) {
    let Some(session) = app.session.clone() else {
        return;
    };
    let api = crate::network::Api::new(app.http.clone(), session.base_url.clone(), Some(session.token.clone()));
    let tx = app.tx.clone();
    let ctx = ui.ctx().clone();
    let title = album.title.clone();
    let keys = app.library_snapshot();
    std::thread::spawn(move || {
        let result = api
            .resolve(&album.url)
            .map_err(|e| e.message())
            .and_then(|link| {
                if link.tracks.is_empty() {
                    return Err("The server found no tracks in that album".to_string());
                }
                // Do not download songs that are already in the library.
                let missing: Vec<RemoteSong> = link.tracks.into_iter().filter(|s| !keys.has_song(s)).collect();
                if missing.is_empty() {
                    return Err(format!("All songs in {title} are already in your library"));
                }
                api.download_batch(&missing, None).map_err(|e| e.message())
            });
        let _ = tx.send(crate::app::Msg::DownloadQueued(result));
        ctx.request_repaint();
    });
}

#[derive(Clone, Copy)]
enum RemoteAction {
    Play,
    Queue,
    Download,
    DownloadLocal,
    Similar,
    GoArtist,
    GoAlbum,
}

fn remote_menu_ui(ui: &mut Ui, song: &RemoteSong, action: &mut Option<RemoteAction>) {
    use crate::theme::web as theme;
    ui.set_min_width(196.0);
    let mut item = |ui: &mut Ui, label: &str, ic: &str| -> bool {
        ui.add(MaterialButton::text(label).leading_icon(ic).text_color(theme::text2())).clicked()
    };
    if item(ui, "Play", "play_arrow") {
        *action = Some(RemoteAction::Play);
        ui.close();
    }
    if item(ui, "Add to queue", "add_to_queue") {
        *action = Some(RemoteAction::Queue);
        ui.close();
    }
    if item(ui, "Download", "download") {
        *action = Some(RemoteAction::Download);
        ui.close();
    }
    if item(ui, "Download locally", "save_alt") {
        *action = Some(RemoteAction::DownloadLocal);
        ui.close();
    }
    ui.separator();
    if (!song.artist_id.is_empty() || !song.artist().is_empty()) && item(ui, "Go to artist", "person") {
        *action = Some(RemoteAction::GoArtist);
        ui.close();
    }
    if (!song.album_id.is_empty() || !song.album.is_empty()) && item(ui, "Go to album", "album") {
        *action = Some(RemoteAction::GoAlbum);
        ui.close();
    }
    if !song.artist().is_empty() && !song.title.is_empty() && item(ui, "Find similar", "auto_awesome") {
        *action = Some(RemoteAction::Similar);
        ui.close();
    }
}

/// Remote song rows in the same flat style as library rows: a number column,
/// a cover with a play/pause/loading overlay on hover or while current, click
/// to play, a download or check control, and a three-dot menu (also on right-click).
pub(crate) fn remote_song_list(app: &mut App, ui: &mut Ui, songs: &[RemoteSong], show_cover: bool) {
    remote_song_list_with_source(app, ui, songs, show_cover, None);
}

pub(crate) fn remote_song_list_with_source(
    app: &mut App,
    ui: &mut Ui,
    songs: &[RemoteSong],
    show_cover: bool,
    suggestion_source: Option<&str>,
) {
    use crate::theme::web as theme;
    app.ensure_library_lookup(ui.ctx(), songs);
    for (i, song) in songs.iter().enumerate() {
        let library_track = app.library_match_for_song(song);
        let in_library = library_track.is_some() || app.in_library_song(song);
        let is_local = library_track
            .as_ref()
            .map(|t| app.has_local(t))
            .unwrap_or(false)
            || {
                let probe = library_track.clone().unwrap_or_else(|| Track {
                    id: format!("remote:{}", song.id),
                    title: song.title.clone(),
                    artist: song.artist(),
                    artists: song.artists.clone(),
                    album: song.album.clone(),
                    duration: song.duration_seconds as f64,
                    ..Default::default()
                });
                crate::local::find_local_for_track(&app.local_tracks, &probe).is_some()
            };
        let key = match &library_track {
            Some(t) if !t.id.is_empty() => app.cover_key_for_track(t).or_else(|| {
                if song.cover_url.trim().is_empty() {
                    None
                } else {
                    Some(format!("url:{}", song.cover_url))
                }
            }),
            _ if song.cover_url.trim().is_empty() => None,
            _ => Some(format!("url:{}", song.cover_url)),
        };
        let current = app
            .player
            .current()
            .map(|it| {
                it.track.id == format!("remote:{}", song.id)
                    || library_track.as_ref().map(|t| t.id == it.track.id).unwrap_or(false)
            })
            .unwrap_or(false);
        let display_title = library_track
            .as_ref()
            .map(|t| t.display_title())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| song.title.clone());
        let display_artist = library_track
            .as_ref()
            .map(|t| t.display_artist())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| song.artist());
        let display_album = library_track
            .as_ref()
            .map(|t| t.album.clone())
            .unwrap_or_else(|| song.album.clone());
        let display_duration = library_track
            .as_ref()
            .map(|t| t.duration)
            .filter(|d| *d > 0.0)
            .unwrap_or(song.duration_seconds as f64);
        let playing = current && app.player.playing;
        let loading = current && app.player.playing && app.player.buffering;
        let mut action: Option<RemoteAction> = None;
        let mut row_clicked = false;
        let mut cover_clicked = false;
        ui.push_id(("remote-song", i, &song.id), |ui| {
            egui::Frame::new()
                .fill(egui::Color32::TRANSPARENT)
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(14, 0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let content_rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), 56.0));
                    let row_rect = egui::Rect::from_min_size(
                        egui::pos2(content_rect.left() - 14.0, content_rect.top()),
                        egui::vec2(content_rect.width() + 28.0, 56.0),
                    );
                    let row_resp = ui.interact(row_rect, ui.id().with("row"), egui::Sense::click());
                    if current {
                        ui.ctx().request_repaint();
                    }
                    if current || row_resp.hovered() {
                        ui.painter().rect_filled(row_rect, egui::CornerRadius::same(10), theme::surface());
                    }
                    if row_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if row_resp.clicked() {
                        row_clicked = true;
                    }
                    row_resp.context_menu(|ui| remote_menu_ui(ui, song, &mut action));
                    ui.scope_builder(
                        egui::UiBuilder::new().max_rect(content_rect),
                        |ui| {
                            ui.set_width(content_rect.width());
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                ui.allocate_ui_with_layout(
                                    egui::vec2(28.0, 56.0),
                                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                                    |ui| {
                                        ui.label(
                                            RichText::new((i + 1).to_string())
                                                .size(12.5)
                                                .color(theme::faint()),
                                        );
                                    },
                                );
                                if show_cover {
                                    let (cover_rect, cover_resp) = ui.allocate_exact_size(
                                        egui::vec2(40.0, 40.0),
                                        egui::Sense::click(),
                                    );
                                    let mut child = ui.new_child(
                                        egui::UiBuilder::new()
                                            .max_rect(cover_rect)
                                            .layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)),
                                    );
                                    crate::ui::cover_image(app, &mut child, key.as_deref(), 40.0, 6);
                                    let overlay = current || row_resp.hovered() || cover_resp.hovered();
                                    if overlay {
                                        ui.painter().rect_filled(
                                            cover_rect,
                                            egui::CornerRadius::same(6),
                                            egui::Color32::from_black_alpha(120),
                                        );
                                        let icon_rect = egui::Rect::from_center_size(
                                            cover_rect.center(),
                                            egui::vec2(18.0, 18.0),
                                        );
                                        // Draw the overlay in a child UI so the row layout
                                        // cursor does not move back over the cover.
                                        let mut overlay_ui = ui.new_child(
                                            egui::UiBuilder::new()
                                                .max_rect(icon_rect)
                                                .layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)),
                                        );
                                        if loading {
                                            overlay_ui.add(
                                                egui::Spinner::new()
                                                    .size(16.0)
                                                    .color(egui::Color32::WHITE),
                                            );
                                        } else {
                                            let name = if playing { "pause" } else { "play_arrow" };
                                            overlay_ui.add(
                                                crate::ui::icon(name)
                                                    .size(17.0)
                                                    .color(egui::Color32::WHITE),
                                            );
                                        }
                                    }
                                    if cover_resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if cover_resp.clicked() {
                                        cover_clicked = true;
                                    }
                                }
                                let right_w = 184.0;
                                let text_w = (ui.available_width() - right_w).max(60.0);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(text_w, 56.0),
                                    egui::Layout::top_down(egui::Align::LEFT),
                                    |ui| {
                                        ui.set_width(text_w);
                                        ui.add_space(8.0);
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        let title_color = if current { theme::accent() } else { theme::text() };
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&display_title).size(14.0).strong().color(title_color),
                                            )
                                            .truncate()
                                            .selectable(false),
                                        );
                                        let subtitle = if !display_album.trim().is_empty() {
                                            format!("{} · {}", display_artist, display_album)
                                        } else if library_track.is_some() {
                                            display_artist.clone()
                                        } else {
                                            format!("{} · {}", display_artist, song.source.label())
                                        };
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            let badge_galley = is_local.then(|| {
                                                ui.painter().layout_no_wrap(
                                                    "Local".to_string(),
                                                    crate::theme::semibold(10.5),
                                                    theme::text2(),
                                                )
                                            });
                                            let badge_w = badge_galley
                                                .as_ref()
                                                .map(|g| g.size().x + 12.0)
                                                .unwrap_or(0.0);
                                            let sub_w = (text_w
                                                - if is_local { badge_w + 6.0 } else { 0.0 })
                                                .max(10.0);
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(sub_w, 17.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.set_width(sub_w);
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(subtitle)
                                                                .size(12.0)
                                                                .color(theme::muted()),
                                                        )
                                                        .truncate()
                                                        .selectable(false),
                                                    );
                                                },
                                            );
                                            if let Some(g) = badge_galley {
                                                let (rect, resp) = ui.allocate_exact_size(
                                                    egui::vec2(badge_w, 17.0),
                                                    egui::Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    rect,
                                                    egui::CornerRadius::same(6),
                                                    theme::surface2(),
                                                );
                                                ui.painter().galley(
                                                    egui::pos2(
                                                        rect.center().x - g.size().x / 2.0,
                                                        rect.center().y - g.size().y / 2.0,
                                                    ),
                                                    g,
                                                    theme::text2(),
                                                );
                                                let _ = resp.on_hover_text("Available locally");
                                            }
                                        });
                                    },
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    let more_resp = ui
                                        .add(
                                            MaterialIconButton::standard("more_vert")
                                                .label("More actions")
                                                .icon_color(theme::muted()),
                                        );
                                    egui::Popup::menu(&more_resp).show(|ui| remote_menu_ui(ui, song, &mut action));
                                    // Remote rows have no heart button. Put Find similar in that
                                    // column so the time lines up with library rows.
                                    if !song.artist().trim().is_empty() && !song.title.trim().is_empty() {
                                        let sim_resp = ui
                                            .add(
                                                MaterialIconButton::standard("auto_awesome")
                                                    .label("Find similar")
                                                    .icon_color(theme::muted()),
                                            );
                                        if sim_resp.clicked() {
                                            action = Some(RemoteAction::Similar);
                                        }
                                    }
                                    ui.add_space(4.0);
                                    // Fixed width keeps the download/check column in
                                    // the same place for short and long durations.
                                    let (dur_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(42.0, 40.0),
                                        egui::Sense::hover(),
                                    );
                                    let mut dur_ui = ui.new_child(
                                        egui::UiBuilder::new()
                                            .max_rect(dur_rect)
                                            .layout(egui::Layout::right_to_left(egui::Align::Center)),
                                    );
                                    dur_ui.add(
                                        egui::Label::new(
                                            RichText::new(format_duration(display_duration))
                                                .size(12.0)
                                                .color(theme::muted()),
                                        )
                                        .selectable(false),
                                    );
                                    ui.add_space(2.0);
                                    if in_library {
                                        let (rect, resp) = ui.allocate_exact_size(
                                            egui::vec2(40.0, 40.0),
                                            egui::Sense::hover(),
                                        );
                                        let ir = egui::Rect::from_center_size(
                                            rect.center(),
                                            egui::vec2(18.0, 18.0),
                                        );
                                        crate::ui::icons::paint_icon(ui, ir, "check", theme::accent());
                                        resp.on_hover_text("Already in your library");
                                    } else {
                                        let dl = ui
                                            .add(
                                                MaterialIconButton::standard("download")
                                                    .label("Download")
                                                    .icon_color(theme::muted()),
                                            );
                                        if dl.clicked() {
                                            action = Some(RemoteAction::Download);
                                        }
                                    }
                                });
                            });
                        },
                    );
                });
        });
        if cover_clicked && show_cover {
            if current {
                app.player.toggle();
            } else {
                action = Some(RemoteAction::Play);
            }
        } else if row_clicked {
            action = Some(RemoteAction::Play);
        }
        let ctx = ui.ctx().clone();
        match action {
            Some(RemoteAction::Play) => match suggestion_source {
                Some(name) => app.play_remote_suggestions(&ctx, songs.to_vec(), i, name),
                None => app.play_remote(&ctx, songs.to_vec(), i),
            },
            Some(RemoteAction::Queue) => app.enqueue_remote(std::slice::from_ref(song)),
            Some(RemoteAction::Download) => {
                if app.server_offline {
                    app.queue_local_download(&ctx, song.clone());
                } else {
                    let title = song.title.clone();
                    app.queue_remote_download(&ctx, vec![song.clone()], None, title);
                }
            }
            Some(RemoteAction::DownloadLocal) => app.queue_local_download(&ctx, song.clone()),
            Some(RemoteAction::Similar) => app.open_similar(&ctx, song.artist(), song.title.clone()),
            Some(RemoteAction::GoArtist) => {
                let target = if !song.artist_id.is_empty() { song.artist_id.clone() } else { song.artist() };
                app.open_remote_artist(&ctx, &target);
            }
            Some(RemoteAction::GoAlbum) => {
                let target = if !song.album_id.is_empty() && song.album_id.chars().all(|c| c.is_ascii_digit()) {
                    song.album_id.clone()
                } else {
                    format!("search:{}\t{}", song.artist(), song.album)
                };
                app.open_remote_album(&ctx, target);
            }
            None => {}
        }
    }
}
