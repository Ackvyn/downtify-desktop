//! Keyboard shortcuts, the shortcuts help dialog, and the header buttons that
//! open it and switch between light and dark themes.
//!
//! The shortcut list and behavior match the web app. The equalizer shortcut is
//! not listed because the desktop player has no equalizer panel.

use crate::app::{App, Route};
use crate::theme::web as t;
use crate::ui::icons::paint_icon;
use eframe::egui::{self, Align, Align2, Color32, Context, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2};
use std::time::Instant;

const VOLUME_STEP: f32 = 0.05;
const G_SEQUENCE_MS: u128 = 1200;

pub struct ShortcutItem {
    pub keys: &'static [&'static str],
    pub label: &'static str,
}

const SHORTCUTS: &[ShortcutItem] = &[
    ShortcutItem { keys: &["Space"], label: "Play / pause" },
    ShortcutItem { keys: &["→", "←"], label: "Seek 5 seconds" },
    ShortcutItem { keys: &["Shift", "→"], label: "Next track" },
    ShortcutItem { keys: &["Shift", "←"], label: "Previous track" },
    ShortcutItem { keys: &["↑", "↓"], label: "Volume" },
    ShortcutItem { keys: &["M"], label: "Mute" },
    ShortcutItem { keys: &["S"], label: "Shuffle" },
    ShortcutItem { keys: &["R"], label: "Repeat" },
    ShortcutItem { keys: &["L"], label: "Lyrics" },
    ShortcutItem { keys: &["Q"], label: "Up next" },
    ShortcutItem { keys: &["Ctrl", "K"], label: "Search" },
    ShortcutItem { keys: &["Ctrl", "F"], label: "Search the playlist (on its page)" },
    ShortcutItem { keys: &["G", "L"], label: "Go to library" },
    ShortcutItem { keys: &["G", "D"], label: "Go to queue" },
    ShortcutItem { keys: &["Esc"], label: "Close now playing" },
    ShortcutItem { keys: &["?"], label: "Show shortcuts" },
];

/// The shortcuts worth listing: no lyrics shortcut when lyrics are hidden.
pub fn visible_shortcuts(lyrics: bool) -> Vec<&'static ShortcutItem> {
    SHORTCUTS
        .iter()
        .filter(|item| lyrics || item.label != "Lyrics")
        .collect()
}

/// Switch between light and the last dark theme (dark or grey).
pub fn toggle_theme(app: &mut App, ctx: &Context) {
    if app.is_dark(ctx) {
        app.store.settings.theme = crate::store::ThemeMode::Light;
    } else {
        let mode = app.last_dark_theme;
        app.store.settings.theme = if matches!(mode, crate::store::ThemeMode::Grey) {
            crate::store::ThemeMode::Grey
        } else {
            crate::store::ThemeMode::Dark
        };
    }
    app.applied_theme = None;
    app.save();
}

/// A 40 px ghost icon button in the header. Registers itself with the MCP
/// element list so app-native clicks can find it by label.
pub fn header_button(ui: &mut Ui, icon_name: &str, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
    crate::app_mcp::element(ui, "icon_button", tip, rect, true, false);
    let hovered = resp.hovered();
    if hovered {
        ui.painter().rect_filled(rect, CornerRadius::same(10), t::surface2());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let color = if hovered { t::text() } else { t::muted() };
    paint_header_icon(ui, rect, icon_name, color);
    let id = resp.id;
    let clicked = resp.on_hover_text(tip).clicked();
    if clicked {
        // Do not leave keyboard focus on the icon, so Space keeps controlling playback.
        ui.memory_mut(|m| m.surrender_focus(id));
    }
    clicked
}

/// Paint an 18 px icon in the center of a 40 px header slot.
pub fn paint_header_icon(ui: &Ui, slot: Rect, icon_name: &str, color: Color32) {
    paint_icon(ui, Rect::from_center_size(slot.center(), Vec2::splat(18.0)), icon_name, color);
}

fn app_is_modal(app: &App) -> bool {
    app.shortcuts_dialog
        || app.share_dialog.is_some()
        || app.rename_dialog.is_some()
        || app.update.update_dialog
        || app.update.history_dialog
}

fn close_modal(app: &mut App) {
    if app.shortcuts_dialog {
        app.shortcuts_dialog = false;
    } else if app.share_dialog.is_some() {
        app.share_dialog = None;
    } else if app.rename_dialog.is_some() {
        app.rename_dialog = None;
    } else if app.update.update_dialog {
        app.update.update_dialog = false;
    } else if app.update.history_dialog {
        app.update.history_dialog = false;
    }
}

fn set_volume(app: &mut App, volume: f32) {
    app.player.volume = volume.clamp(0.0, 1.0);
    if app.player.volume > 0.001 {
        app.unmuted_volume = app.player.volume;
    }
    app.save();
}

/// Handle global shortcuts once per frame, before the UI widgets read the keys.
pub fn handle_keys(app: &mut App, ctx: &Context) {
    use egui::{Key, Modifiers as M};

    if app_is_modal(app) {
        if ctx.input_mut(|i| i.consume_key(M::NONE, Key::Escape)) {
            close_modal(app);
        }
        return;
    }

    // Ctrl/⌘+K focuses the search box even while typing in another field.
    if ctx.input_mut(|i| i.consume_key(M::COMMAND, Key::K)) {
        app.focus_search = true;
        return;
    }

    // Escape clears a playlist search filter, even while the cursor is in the field.
    if matches!(app.route, Route::Playlist(_))
        && !app.playlist_search.is_empty()
        && ctx.input_mut(|i| i.consume_key(M::NONE, Key::Escape))
    {
        app.playlist_search.clear();
        ctx.memory_mut(|m| m.surrender_focus(egui::Id::new("playlist-search-input")));
        return;
    }

    // Every other shortcut is ignored while typing in a field (not after a button click).
    if ctx.text_edit_focused() {
        return;
    }

    if ctx.input_mut(|i| i.consume_key(M::COMMAND, Key::F)) {
        if matches!(app.route, Route::Playlist(_)) {
            app.playlist_search_focus = true;
        }
        return;
    }

    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::Escape)) {
        if app.route == Route::NowPlaying {
            app.back();
        }
        return;
    }

    // "G then a letter" navigation. The pending state expires after 1.2 s.
    if let Some(start) = app.pending_g {
        if start.elapsed().as_millis() >= G_SEQUENCE_MS {
            app.pending_g = None;
        } else {
            let go = if ctx.input_mut(|i| i.consume_key(M::NONE, Key::L)) {
                app.pending_g = None;
                Some(Route::Library)
            } else if ctx.input_mut(|i| i.consume_key(M::NONE, Key::D)) {
                app.pending_g = None;
                Some(Route::Downloads)
            } else if ctx.input_mut(|i| i.consume_key(M::NONE, Key::H)) {
                app.pending_g = None;
                Some(Route::Home)
            } else if ctx.input_mut(|i| i.consume_key(M::NONE, Key::S)) {
                app.pending_g = None;
                Some(Route::Settings)
            } else {
                None
            };
            if let Some(route) = go {
                app.go_top(route);
                return;
            }
        }
    }

    if ctx.input_mut(|i| i.consume_key(M::SHIFT, Key::ArrowRight)) {
        app.player.next(true);
        ctx.request_repaint();
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::ArrowRight)) {
        let target = (app.player.position_ms + 5_000).clamp(0, app.player.duration_ms.max(0));
        app.player.seek(target);
        ctx.request_repaint();
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::SHIFT, Key::ArrowLeft)) {
        if app.player.loaded {
            app.player.previous();
            ctx.request_repaint();
        }
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::ArrowLeft)) {
        let target = (app.player.position_ms - 5_000).clamp(0, app.player.duration_ms.max(0));
        app.player.seek(target);
        ctx.request_repaint();
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::SHIFT, Key::ArrowUp)) {
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::ArrowUp)) {
        if app.player.current().is_some() {
            set_volume(app, app.player.volume + VOLUME_STEP);
            ctx.request_repaint();
        }
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::SHIFT, Key::ArrowDown)) {
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::ArrowDown)) {
        if app.player.current().is_some() {
            set_volume(app, app.player.volume - VOLUME_STEP);
            ctx.request_repaint();
        }
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::Space)) {
        if app.player.loaded {
            app.player.toggle();
            ctx.request_repaint();
        }
        return;
    }

    // "?" opens the shortcuts help; "/" focuses search.
    let help = ctx.input_mut(|i| {
        i.consume_key(M::SHIFT, Key::Questionmark)
            || i.consume_key(M::NONE, Key::Questionmark)
            || i.consume_key(M::SHIFT, Key::Slash)
    });
    if help {
        app.shortcuts_dialog = true;
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::Slash)) {
        app.focus_search = true;
        return;
    }

    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::M)) {
        if app.player.volume > 0.001 {
            app.unmuted_volume = app.player.volume;
            set_volume(app, 0.0);
        } else {
            let restore = app.unmuted_volume.max(0.05);
            set_volume(app, restore);
        }
        ctx.request_repaint();
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::S)) {
        app.player.toggle_shuffle();
        ctx.request_repaint();
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::R)) {
        app.player.cycle_repeat();
        ctx.request_repaint();
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::L)) {
        if app.store.settings.show_lyrics && app.player.current().is_some() {
            app.now_playing_tab = crate::app::NowPlayingTab::Lyrics;
            app.push(Route::NowPlaying);
        }
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::Q)) {
        if app.player.current().is_some() {
            app.now_playing_tab = crate::app::NowPlayingTab::Queue;
            app.push(Route::NowPlaying);
        }
        return;
    }
    if ctx.input_mut(|i| i.consume_key(M::NONE, Key::G)) {
        app.pending_g = Some(Instant::now());
        return;
    }
}

fn keys_width(ui: &Ui, keys: &[&str]) -> f32 {
    let font = crate::theme::semibold(11.0);
    let mut w = 0.0;
    for (i, key) in keys.iter().enumerate() {
        let tw = ui
            .painter()
            .layout_no_wrap((*key).to_string(), font.clone(), t::text2())
            .size()
            .x;
        w += (tw + 12.0).max(24.0);
        if i + 1 < keys.len() {
            w += 4.0;
        }
    }
    w
}

fn shortcut_cell(ui: &mut Ui, item: &ShortcutItem, width: f32) {
    let kw = keys_width(ui, item.keys);
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(width);
            ui.allocate_ui_with_layout(
                Vec2::new((width - kw - 10.0).max(60.0), 0.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_width((width - kw - 10.0).max(60.0));
                    ui.add(
                        egui::Label::new(RichText::new(item.label).size(13.5).color(t::text3()))
                            .wrap()
                            .selectable(false),
                    );
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Right-to-left lays out the first added key at the right edge,
                // so add them in reverse to keep the written order.
                for key in item.keys.iter().rev() {
                    let font = crate::theme::semibold(11.0);
                    let tw = ui
                        .painter()
                        .layout_no_wrap((*key).to_string(), font, t::text2())
                        .size()
                        .x;
                    let w = (tw + 12.0).max(24.0);
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(6), t::surface2());
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(6),
                        Stroke::new(1.0, t::line3()),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        *key,
                        crate::theme::semibold(11.0),
                        t::text2(),
                    );
                }
            });
        },
    );
}

/// The web ShortcutsDialog: a centered panel with the shortcut list in two columns.
pub fn show_dialog(app: &mut App, ctx: &Context) {
    if !app.shortcuts_dialog {
        return;
    }
    let mut close = false;
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::new("shortcuts-backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(120));
            if resp.clicked() {
                close = true;
            }
        });
    egui::Window::new("shortcuts-dialog")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .order(egui::Order::Foreground)
        .frame(
            egui::Frame::new()
                .fill(t::surface())
                .stroke(Stroke::new(1.0, t::line3()))
                .corner_radius(CornerRadius::same(18))
                .inner_margin(Margin::same(24)),
        )
        .show(ctx, |ui| {
            ui.set_width(540.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Keyboard shortcuts")
                        .font(crate::theme::semibold(18.0))
                        .color(t::text()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                    crate::app_mcp::element(ui, "button", "Close shortcuts", rect, true, false);
                    if resp.hovered() {
                        ui.painter().rect_filled(rect, CornerRadius::same(8), t::surface2());
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    paint_icon(
                        ui,
                        Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
                        "x",
                        if resp.hovered() { t::text() } else { t::muted() },
                    );
                    if resp.clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(16.0);
            let items = visible_shortcuts(app.store.settings.show_lyrics);
            let col_w: f32 = ((540.0_f32 - 24.0) / 2.0).floor();
            let rows = (items.len() + 1) / 2;
            for row in 0..rows {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 24.0;
                    if let Some(item) = items.get(row * 2) {
                        shortcut_cell(ui, item, col_w);
                    }
                    if let Some(item) = items.get(row * 2 + 1) {
                        shortcut_cell(ui, item, col_w);
                    }
                });
                if row + 1 < rows {
                    ui.add_space(8.0);
                }
            }
        });
    if close {
        app.shortcuts_dialog = false;
    }
}
