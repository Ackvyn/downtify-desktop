//! Charts — the global trending chart (`GET /api/discover/chart`), like the web Charts page.

use crate::app::App;
use crate::model::*;
use crate::ui::{cover_image, m3, tab_row};
use eframe::egui::{self, Align, Layout, RichText, Sense, Ui};
use egui_material3::tokens::ColorRole;
use crate::ui::web_widgets::{MaterialIconButton};
use egui_material3::MaterialProgress;

pub fn show(app: &mut App, ui: &mut Ui) {
    if app.chart.is_none() && !app.chart_loading && app.chart_error.is_none() {
        app.load_chart(ui.ctx());
    }
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Charts")
                .font(crate::theme::display(32.0))
                .color(crate::theme::web::text()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if app.chart_loading {
                ui.label(
                    RichText::new("Refreshing…")
                        .size(13.0)
                        .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                );
            }
            if !app.chart_loading
                && ui
                    .add(MaterialIconButton::standard("refresh").label("Refresh the charts"))
                    .clicked()
            {
                app.load_chart_force(ui.ctx());
            }
        });
    });
    ui.add_space(2.0);
    ui.label(
        RichText::new("Trending right now")
            .size(13.5)
            .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
    );
    ui.add_space(10.0);

    let Some(chart) = app.chart.clone() else {
        if app.chart_loading {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for w in [72.0, 82.0, 78.0, 86.0] {
                    crate::ui::skeleton_rect(ui, egui::vec2(w, 34.0), 9);
                }
            });
            ui.add_space(14.0);
            crate::ui::skeleton_track_rows(ui, 9);
        } else if let Some(err) = &app.chart_error {
            ui.add_space(12.0);
            ui.label(
                RichText::new(format!("Could not load the charts: {err}"))
                    .size(14.0)
                    .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
            );
            ui.add_space(8.0);
            if ui.add(crate::ui::web_widgets::MaterialButton::filled_tonal("Try again")).clicked() {
                app.load_chart_force(ui.ctx());
            }
        }
        return;
    };
    let tabs = [
        ("Tracks", Some(chart.tracks.len())),
        ("Albums", Some(chart.albums.len())),
        ("Artists", Some(chart.artists.len())),
        ("Playlists", Some(chart.playlists.len())),
    ];
    let selected = app.chart_tab.min(tabs.len() - 1);
    if let Some(t) = tab_row(ui, &tabs, selected) {
        app.chart_tab = t;
    }
    ui.add_space(10.0);

    match app.chart_tab.min(tabs.len() - 1) {
        0 => {
            egui::ScrollArea::vertical()
                .id_salt("charts-tracks")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if chart.tracks.is_empty() {
                        empty(ui, "No chart tracks right now.");
                    } else {
                        crate::ui::search::remote_song_list(app, ui, &chart.tracks, true);
                    }
                });
        }
        1 => {
            egui::ScrollArea::vertical()
                .id_salt("charts-albums")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if chart.albums.is_empty() {
                        empty(ui, "No chart albums right now.");
                        return;
                    }
                    let albums = &chart.albums;
                    crate::ui::media_grid(ui, albums.len(), 20.0, 28.0, 150.0, 50.0, |ui, i, w| {
                        crate::ui::discover::album_card(app, ui, &albums[i], w);
                    });
                });
        }
        2 => {
            egui::ScrollArea::vertical()
                .id_salt("charts-artists")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if chart.artists.is_empty() {
                        empty(ui, "No chart artists right now.");
                        return;
                    }
                    let artists = &chart.artists;
                    crate::ui::media_grid(ui, artists.len(), 20.0, 28.0, 132.0, 46.0, |ui, i, w| {
                        crate::ui::discover::artist_card(app, ui, &artists[i], w);
                    });
                });
        }
        _ => {
            egui::ScrollArea::vertical()
                .id_salt("charts-playlists")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if chart.playlists.is_empty() {
                        empty(ui, "No chart playlists right now.");
                        return;
                    }
                    let playlists = &chart.playlists;
                    crate::ui::media_grid(ui, playlists.len(), 20.0, 28.0, 150.0, 52.0, |ui, i, w| {
                        playlist_card(app, ui, &playlists[i], w);
                    });
                });
        }
    }
}

fn empty(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(14.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
}

fn cover_key(url: &str) -> Option<String> {
    (!url.trim().is_empty()).then(|| format!("url:{url}"))
}

fn playlist_card(app: &mut App, ui: &mut Ui, pl: &ChartPlaylist, width: f32) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, width + 52.0),
        Layout::top_down(Align::Min),
        |ui| {
            ui.set_width(width);
            cover_image(app, ui, cover_key(&pl.cover_url).as_deref(), width, 12);
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(RichText::new(&pl.name).size(14.0).strong())
                    .truncate()
                    .selectable(false),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(&pl.owner)
                        .size(12.0)
                        .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                )
                .truncate()
                .selectable(false),
            );
        },
    );
}
