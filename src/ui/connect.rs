//! Connect screen: server address, then sign-in with a password, a pairing code,
//! or the server's SSO/identity provider in an in-app browser window.

use crate::app::{App, ConnectStep};
use crate::theme::{self, web};
use crate::ui::icons::icon;
use crate::ui::web_widgets::WebButton;
use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Margin, Response, RichText, Sense, Stroke, Ui};

pub fn show(app: &mut App, ui: &mut Ui) {
    egui::ScrollArea::vertical()
        .id_salt("connect-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(web::bg())
                .inner_margin(Margin::symmetric(24, 24))
                .show(ui, |ui| {
                    let full = ui.available_size();
                    ui.set_min_size(full);
                    ui.vertical_centered(|ui| {
                        // Soft accent glow behind the card, like the web sign-in page.
                        let center = egui::pos2(ui.max_rect().center().x, ui.max_rect().top() + 90.0);
                        for i in 0..8 {
                            let radius = 240.0 - i as f32 * 26.0;
                            ui.painter().circle_filled(center, radius, Color32::from_rgba_unmultiplied(0x1a, 0xd0, 0x5c, 3));
                        }
                        ui.add_space((ui.available_height() * 0.09).clamp(8.0, 76.0));
                    });

                    let width = 384.0_f32.min(ui.available_width());
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 0.0),
                        egui::Layout::top_down(Align::Center),
                        |ui| {
                            ui.set_max_width(width);
                            egui::Frame::new()
                                .fill(web::surface())
                                .stroke(Stroke::new(1.0, web::line2()))
                                .corner_radius(CornerRadius::same(18))
                                .inner_margin(Margin::same(28))
                                .show(ui, |ui| {
                                    ui.set_width(width - 56.0);
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    match app.connect.step {
                                        ConnectStep::Address => address_step(app, ui),
                                        ConnectStep::SignIn => sign_in_step(app, ui),
                                        ConnectStep::Pair => pair_step(app, ui),
                                    }
                                });
                            ui.add_space(14.0);
                            if let Some((text, _)) = &app.toast {
                                ui.label(RichText::new(text).size(12.0).color(web::muted()));
                                ui.add_space(4.0);
                            }
                            ui.label(
                                RichText::new(
                                    "Self-hosted servers are usually plain http on your home network. \
                                     Use https for anything beyond it.",
                                )
                                .size(11.5)
                                .color(web::faint()),
                            );
                        },
                    );
                });
        });
}

fn brand_header(app: &App, ui: &mut Ui, title: &str, body: &str) {
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), Sense::hover());
        if let Some(logo) = app.logo.as_ref() {
            ui.painter().image(
                logo.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            ui.painter().circle_filled(rect.center(), 24.0, web::accent());
            crate::ui::icons::paint_icon(ui, rect.shrink(12.0), "music", web::on_accent());
        }
        ui.add_space(10.0);
        ui.label(RichText::new(title).font(theme::display(24.0)).color(web::text()));
        ui.add_space(4.0);
        ui.label(RichText::new(body).size(13.5).color(web::muted()));
    });
    ui.add_space(20.0);
}

fn error_label(ui: &mut Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(text).size(12.5).color(web::danger()));
}

/// A web-style outlined input: label above, icon inside a 44 px dark field.
fn web_field(ui: &mut Ui, label: &str, value: &mut String, hint: &str, icon_name: &str, password: bool) -> Response {
    ui.label(RichText::new(label).size(12.5).color(web::muted()));
    ui.add_space(5.0);
    let mut edit_resp: Option<Response> = None;
    let frame = egui::Frame::new()
        .fill(web::surface2())
        .stroke(Stroke::new(1.0, web::line3()))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(44.0);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.add(icon(icon_name).size(18.0).color(web::faint()));
                let edit = egui::TextEdit::singleline(value)
                    .frame(egui::Frame::NONE)
                    .margin(Margin::symmetric(0, 0))
                    .vertical_align(Align::Center)
                    .password(password)
                    .hint_text(RichText::new(hint).size(14.0).color(web::faint()))
                    .text_color(web::text())
                    .font(FontId::proportional(14.0))
                    .desired_width(ui.available_width());
                edit_resp = Some(ui.add(edit));
            });
        });
    let resp = edit_resp.unwrap_or_else(|| frame.response.clone());
    // Non-focusable click target: a focusable frame interaction would take a
    // Tab stop between the username and password fields.
    if frame.response.interact(Sense::CLICK).clicked() && !resp.has_focus() {
        resp.request_focus();
    }
    resp
}

fn or_divider(ui: &mut Ui) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let text_w = 18.0;
        let line_w = ((ui.available_width() - text_w) / 2.0).max(0.0);
        let (r, _) = ui.allocate_exact_size(egui::vec2(line_w, 1.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::ZERO, web::line2());
        ui.label(RichText::new("or").size(12.0).color(web::faint()));
        let rest = ui.available_width().max(0.0);
        let (r, _) = ui.allocate_exact_size(egui::vec2(rest, 1.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::ZERO, web::line2());
    });
    ui.add_space(14.0);
}

fn busy_line(ui: &mut Ui, text: Option<&str>) {
    ui.add_space(10.0);
    ui.add(egui_material3::MaterialProgress::linear().indeterminate(true));
    if let Some(text) = text {
        ui.add_space(4.0);
        ui.label(RichText::new(text).size(12.0).color(web::muted()));
    }
}

fn server_caption(app: &App, ui: &mut Ui) {
    if let Some(info) = &app.connect.info {
        let name = if info.name.is_empty() { "Downtify" } else { &info.name };
        ui.label(RichText::new(name).size(15.0).strong().color(web::text()));
        ui.label(
            RichText::new(format!("{} · {} at {}", info.product, info.version, app.connect.base_url))
                .size(12.0)
                .color(web::muted()),
        );
        ui.add_space(16.0);
    }
}

fn address_step(app: &mut App, ui: &mut Ui) {
    brand_header(
        app,
        ui,
        "Connect to your server",
        "Type the address you open Downtify at, or paste a pairing link.",
    );
    let resp = web_field(
        ui,
        "Server address",
        &mut app.connect.address,
        "192.168.1.20:8000",
        "server",
        false,
    );
    if resp.changed() {
        app.connect.error = None;
        let normalized = crate::model::server_address::normalize(&app.connect.address);
        app.connect.warning = normalized
            .map(|u| crate::model::server_address::is_cleartext_beyond_lan(&u))
            .unwrap_or(false);
    }
    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && app.connect.can_connect() {
        app.connect_clicked(ui.ctx());
    }
    if app.connect.warning {
        ui.add_space(8.0);
        ui.label(
            RichText::new("Plain http to a public address: the password and token travel unencrypted.")
                .size(12.0)
                .color(web::danger()),
        );
    }
    if let Some(err) = app.connect.error.clone() {
        error_label(ui, &err);
    }
    ui.add_space(16.0);
    if ui
        .add_enabled(
            app.connect.can_connect(),
            WebButton::filled("Connect").leading_icon("log-in").full_width(),
        )
        .clicked()
    {
        app.connect_clicked(ui.ctx());
    }
    if app.connect.busy {
        busy_line(ui, Some("Looking for the server…"));
    }
}

fn sign_in_step(app: &mut App, ui: &mut Ui) {
    let local = app.connect.local_login_enabled;
    let oidc = app.connect.oidc_enabled;
    let body = if local {
        "Sign in with your username and password."
    } else {
        "Sign in with your identity provider."
    };
    brand_header(app, ui, "Sign in to Downtify", body);
    server_caption(app, ui);

    if local {
        let u = web_field(ui, "Username", &mut app.connect.username, "Username", "user", false);
        if u.changed() {
            app.connect.error = None;
        }
        ui.add_space(12.0);
        let p = web_field(ui, "Password", &mut app.connect.password, "Password", "lock", true);
        if p.changed() {
            app.connect.error = None;
        }
        if p.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && app.connect.can_sign_in() {
            app.sign_in_clicked(ui.ctx());
        }
        if let Some(err) = app.connect.error.clone() {
            error_label(ui, &err);
        }
        ui.add_space(16.0);
        if ui
            .add_enabled(
                app.connect.can_sign_in(),
                WebButton::filled("Sign in").leading_icon("log-in").full_width(),
            )
            .clicked()
        {
            app.sign_in_clicked(ui.ctx());
        }
        if app.connect.busy {
            busy_line(ui, None);
        }
        if app.connect.retry_after.is_some() {
            busy_line(ui, None);
        }
    } else if let Some(err) = app.connect.error.clone() {
        error_label(ui, &err);
    }

    if local && oidc {
        or_divider(ui);
    } else if oidc {
        ui.add_space(4.0);
    }

    if oidc {
        let label = if app.connect.oidc_busy {
            "Finish sign-in in the window…"
        } else {
            "Continue with identity provider"
        };
        if ui
            .add_enabled(
                !app.connect.oidc_busy && !app.connect.busy,
                WebButton::outlined(label).leading_icon("key").full_width(),
            )
            .clicked()
        {
            app.oidc_clicked(ui.ctx());
        }
        if app.connect.oidc_busy {
            busy_line(ui, Some("Complete sign-in in the window that opened. This screen updates when it finishes."));
        }
    }

    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if ui.add(WebButton::text("Use a pairing code")).clicked() {
            app.use_pairing_code();
        }
        if ui.add(WebButton::text("Back")).clicked() {
            app.back_to_address();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_moves_from_username_to_password() {
        let ctx = egui::Context::default();
        let mut user = String::new();
        let mut pass = String::new();
        let mut run = |events: Vec<egui::Event>| -> (egui::Id, egui::Id, Option<egui::Id>) {
            let input = egui::RawInput { events, ..Default::default() };
            let mut ids = (egui::Id::NULL, egui::Id::NULL);
            let mut out = ctx.run_ui(input, |ui| {
                let u = web_field(ui, "Username", &mut user, "Username", "user", false);
                let p = web_field(ui, "Password", &mut pass, "Password", "lock", true);
                ids = (u.id, p.id);
            });
            out.textures_delta.clear();
            (ids.0, ids.1, ctx.memory(|m| m.focused()))
        };
        let (user_id, pass_id, _) = run(vec![]);
        assert_ne!(user_id, pass_id);
        ctx.memory_mut(|m| m.request_focus(user_id));
        run(vec![]);
        let (_, _, focused) = run(vec![egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert_eq!(focused, Some(pass_id));
    }
}

fn pair_step(app: &mut App, ui: &mut Ui) {
    brand_header(
        app,
        ui,
        "Pair this computer",
        "On the server's web page, signed in, open Settings → Apps → Pair a phone. \
         Type the 8-character code here, or paste the whole pairing link into the address field.",
    );
    server_caption(app, ui);
    let c = web_field(ui, "Pairing code", &mut app.connect.code, "8-character code", "keyboard", false);
    if c.changed() {
        app.connect.error = None;
    }
    if c.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && app.connect.can_pair() {
        app.pair_clicked(ui.ctx());
    }
    if let Some(err) = app.connect.error.clone() {
        error_label(ui, &err);
    }
    ui.add_space(16.0);
    if ui
        .add_enabled(
            app.connect.can_pair(),
            WebButton::filled("Pair").leading_icon("link").full_width(),
        )
        .clicked()
    {
        app.pair_clicked(ui.ctx());
    }
    if app.connect.busy {
        busy_line(ui, None);
    }
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if app.connect.local_login_enabled && ui.add(WebButton::text("Use password instead")).clicked() {
            app.use_password();
        }
        if app.connect.oidc_enabled && ui.add(WebButton::text("Use identity provider")).clicked() {
            app.connect.step = ConnectStep::SignIn;
        }
        if ui.add(WebButton::text("Back")).clicked() {
            app.back_to_address();
        }
    });
}
