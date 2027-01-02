//! Similar tracks — songs like one track, from YouTube Music's radio mix,
//! in the same layout and wording as the web Similar page.

use crate::app::App;
use crate::theme::web as t;
use crate::ui::icons::paint_icon;
use crate::ui::web_widgets::MaterialButton;
use eframe::egui::{self, Align, Layout, Margin, RichText, Sense, Stroke, Ui};

fn labeled_input(
    ui: &mut Ui,
    value: &mut String,
    label: &str,
    placeholder: &str,
    width: f32,
) -> egui::Response {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 66.0),
        Layout::top_down(Align::LEFT),
        |ui| {
            ui.set_width(width);
            ui.label(RichText::new(label).size(12.5).color(t::muted()));
            ui.add_space(2.0);
            egui::Frame::new()
                .fill(t::surface())
                .stroke(Stroke::new(1.0, t::line2()))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 0))
                .show(ui, |ui| {
                    ui.set_width(width - 24.0);
                    ui.set_height(42.0);
                    ui.horizontal_centered(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(value)
                                .frame(egui::Frame::NONE)
                                .margin(Margin::symmetric(0, 0))
                                .vertical_align(Align::Center)
                                .hint_text(RichText::new(placeholder).size(14.0).color(t::faint()))
                                .text_color(t::text())
                                .font(egui::FontId::proportional(14.0))
                                .desired_width(width - 24.0),
                        )
                    })
                    .inner
                })
                .inner
        },
    )
    .inner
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
        .inner_margin(Margin::symmetric(24, 28))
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

pub fn show(app: &mut App, ui: &mut Ui) {
    ui.label(
        RichText::new("Similar")
            .font(crate::theme::display(32.0))
            .color(t::text()),
    );
    ui.add_space(2.0);
    ui.label(
        RichText::new("Tracks that sound like one you name, from YouTube Music.")
            .size(13.5)
            .color(t::muted()),
    );
    ui.add_space(16.0);

    let total_w = ui.available_width();
    let button_w = 132.0;
    let gap = 12.0;
    let field_w = ((total_w - button_w - gap * 2.0) / 2.0).clamp(140.0, 600.0);
    let mut search = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let artist = labeled_input(ui, &mut app.similar_artist, "Artist", "Cher", field_w);
        let track = labeled_input(ui, &mut app.similar_title, "Track", "Believe", field_w);
        if (artist.lost_focus() || track.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            search = true;
        }
        ui.allocate_ui_with_layout(
            egui::vec2(button_w, 66.0),
            Layout::bottom_up(Align::LEFT),
            |ui| {
                if ui
                    .add(MaterialButton::filled("Find similar").leading_icon("auto_awesome"))
                    .clicked()
                {
                    search = true;
                }
            },
        );
    });

    let (artist, title) = (
        app.similar_artist.trim().to_string(),
        app.similar_title.trim().to_string(),
    );
    if search && !app.similar_loading && (!artist.is_empty() || !title.is_empty()) {
        app.similar_result = None;
        app.similar_error = None;
        app.similar_for.clear();
        app.load_similar(ui.ctx(), artist.clone(), title.clone());
    }
    ui.add_space(20.0);

    if app.similar_loading && app.similar_result.is_none() {
        skeleton_rows(ui);
        return;
    }

    if let Some(err) = app.similar_error.clone() {
        let retry = empty_state(ui, "alert", "Couldn't find similar tracks", &err, true);
        if retry && !app.similar_loading {
            let (a, b) = (app.similar_artist.trim().to_string(), app.similar_title.trim().to_string());
            if !a.is_empty() || !b.is_empty() {
                app.similar_error = None;
                app.load_similar(ui.ctx(), a, b);
            }
        }
        return;
    }

    if let Some(tracks) = app.similar_result.clone() {
        if tracks.is_empty() {
            let _ = empty_state(
                ui,
                "search",
                "Nothing similar found",
                "Check the spelling — YouTube is picky about titles.",
                false,
            );
            return;
        }
        let heading = if !artist.is_empty() && !title.is_empty() {
            format!("Like “{title}” by {artist}")
        } else if !artist.is_empty() {
            format!("Like {artist}")
        } else {
            format!("Like “{title}”")
        };
        egui::ScrollArea::vertical()
            .id_salt("similar-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    RichText::new(heading)
                        .font(crate::theme::display_semibold(20.0))
                        .color(t::text()),
                );
                ui.add_space(6.0);
                crate::ui::search::remote_song_list(app, ui, &tracks, true);
            });
        return;
    }

    // Empty page: two hint cards, like the web app.
    let tips = [
        (
            "auto_awesome",
            t::accent(),
            "Start from one track",
            "Type the artist or the track — YouTube answers with what plays next after it.",
        ),
        (
            "download",
            if t::is_light() { egui::Color32::from_rgb(0x0b, 0x5c, 0x8a) } else { egui::Color32::from_rgb(0x7c, 0xd3, 0xff) },
            "Hear it all",
            "Every row plays in full in the player; download the ones you like.",
        ),
    ];
    let gap = 16.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let w = ((ui.available_width() - gap) / 2.0).max(140.0);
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
}
