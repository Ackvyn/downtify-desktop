//! Queue — the server's download queue (`GET /api/queue`) and local jobs,
//! styled like the web Queue page: header actions, pause/resume, tabs and cards.

use crate::app::{App, LocalJob, LocalJobStatus};
use crate::model::*;
use crate::theme::web as t;
use crate::ui::cover_image;
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, Ui};
use crate::ui::icons::icon;
use crate::ui::web_widgets::{MaterialButton, MaterialIconButton};

fn mix(a: Color32, b: Color32, amount: f32) -> Color32 {
    let f = amount.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f).round() as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

/// A left-to-right row that does not reserve egui's default 18 px button height above its content.
fn hrow<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 0.0),
        Layout::left_to_right(Align::Center),
        add,
    )
    .inner
}

pub fn show(app: &mut App, ui: &mut Ui) {
    app.refresh_queue(ui.ctx(), false);

    egui::ScrollArea::vertical()
        .id_salt("queue-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            queue_content(app, ui);
            ui.add_space(18.0);
            show_local_jobs(app, ui);
        });
}

fn queue_content(app: &mut App, ui: &mut Ui) {
    let active_count = app.queue_jobs.iter().filter(|j| j.status == ServerJobStatus::Downloading).count();
    let queued_count = app.queue_jobs.iter().filter(|j| j.status == ServerJobStatus::Queued).count();
    let done_count = app.queue_jobs.iter().filter(|j| j.status == ServerJobStatus::Done).count();
    let failed_raws: Vec<String> = app
        .queue_jobs
        .iter()
        .filter(|j| j.status == ServerJobStatus::Error)
        .map(|j| j.raw.clone())
        .collect();
    let failed_count = failed_raws.len();
    let total = app.queue_jobs.len();

    let mut parts = Vec::new();
    if active_count > 0 {
        parts.push(format!("{active_count} downloading"));
    }
    if queued_count > 0 {
        parts.push(format!("{queued_count} waiting"));
    }
    if failed_count > 0 {
        parts.push(format!("{failed_count} failed"));
    }
    let subtitle = if parts.is_empty() {
        if done_count > 0 {
            format!("{done_count} finished · nothing waiting")
        } else {
            "Downloads on the server show up here.".to_string()
        }
    } else {
        parts.join(" · ")
    };

    let mut pause = false;
    let mut resume = false;
    let mut retry_failed = false;
    let mut clear_done = false;
    let mut clear_all = false;
    let mut refresh = false;

    let title_resp = ui.label(
        RichText::new("Queue")
            .font(crate::theme::display(32.0))
            .color(t::text()),
    );
    crate::app_mcp::text(ui, "heading", "Queue", title_resp.rect);
    ui.add_space(2.0);
    let sub_resp = ui.label(RichText::new(&subtitle).size(14.0).color(t::muted()));
    crate::app_mcp::text(ui, "text", &subtitle, sub_resp.rect);
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.spacing_mut().item_spacing.y = 8.0;
        if app.queue_is_admin() && !app.queue_focus {
            if app.queue_paused {
                if ui
                    .add_enabled(
                        !app.queue_state_busy,
                        MaterialButton::filled("Resume downloads").leading_icon("play"),
                    )
                    .clicked()
                {
                    resume = true;
                }
            } else if ui
                .add_enabled(
                    !app.queue_state_busy,
                    MaterialButton::filled_tonal("Pause downloads").leading_icon("pause"),
                )
                .clicked()
            {
                pause = true;
            }
        }
        if failed_count > 0
            && ui
                .add(
                    MaterialButton::text(format!("Retry failed ({failed_count})"))
                        .leading_icon("refresh")
                        .text_color(t::text2()),
                )
                .clicked()
        {
            retry_failed = true;
        }
        if done_count > 0
            && ui
                .add(
                    MaterialButton::text(format!("Clear done ({done_count})"))
                        .leading_icon("check")
                        .text_color(t::text2()),
                )
                .clicked()
        {
            clear_done = true;
        }
        if total > 0
            && ui
                .add(MaterialButton::danger("Clear queue").leading_icon("delete"))
                .clicked()
        {
            clear_all = true;
        }
        // The queue checks for updates on its own, so do not swap this icon
        // for a spinner during each poll. Keep the button the same size.
        if ui
            .add(MaterialIconButton::standard("refresh").label("Refresh the queue").icon_color(t::muted()).compact())
            .clicked()
        {
            refresh = true;
        }
    });
    ui.add_space(12.0);

    // Status banner: focus mode, pausing, or paused.
    if app.queue_focus {
        if banner(
            ui,
            "schedule",
            "Focus mode is on",
            "Downloads and watch checks wait until the maintenance queue is empty. Nothing is lost.",
            if app.queue_is_admin() { Some("Turn off Focus and resume") } else { None },
        ) {
            resume = true;
        }
        ui.add_space(12.0);
    } else if app.queue_paused {
        let pausing = app.queue_pausing;
        let active = app.queue_active.max(active_count as u32);
        let title = if pausing { "Pausing downloads…" } else { "Downloads paused" };
        let body = if pausing {
            if active == 1 {
                "Waiting for 1 download to finish. No new downloads will start.".to_string()
            } else {
                format!("Waiting for {active} downloads to finish. No new downloads will start.")
            }
        } else {
            "No new downloads will start until resumed. Waiting songs stay in the queue, even if Downtify restarts or is updated.".to_string()
        };
        if banner(
            ui,
            if pausing { "schedule" } else { "pause" },
            title,
            &body,
            if app.queue_is_admin() { Some("Resume downloads") } else { None },
        ) {
            resume = true;
        }
        ui.add_space(12.0);
    }

    if !app.queue_focus && !app.queue_paused && app.queue_memory == "hold" {
        banner(
            ui,
            "gauge",
            "Waiting for memory",
            "Memory is nearly full, so no new downloads start. Downloads already running finish, and the queue goes on by itself once memory drops.",
            None,
        );
        ui.add_space(12.0);
    } else if !app.queue_focus && !app.queue_paused && app.queue_memory == "careful" {
        banner(
            ui,
            "gauge",
            "Downloading more slowly",
            "Memory is getting full, so fewer downloads run at once and watches are checked one at a time. Back to normal by itself once memory drops.",
            None,
        );
        ui.add_space(12.0);
    }

    if pause {
        app.queue_pause(ui.ctx());
    }
    if resume {
        app.queue_resume(ui.ctx());
    }
    if retry_failed {
        app.queue_retry_failed(ui.ctx(), failed_raws.clone());
    }
    if clear_done {
        app.queue_clear_completed(ui.ctx());
    }
    if clear_all {
        app.queue_clear_all(ui.ctx());
    }
    if refresh {
        app.refresh_queue(ui.ctx(), true);
    }

    if total == 0 {
        if app.queue_loading && !app.queue_loaded {
            crate::ui::skeleton_track_rows(ui, 6);
        } else {
            empty_state(
                ui,
                "download",
                "Nothing in the queue",
                "Search for music or paste a link — downloads show up here.",
            );
        }
        ui.add_space(16.0);
        return;
    }

    // Tabs, in the same order as the web page.
    let tabs = [
        ("In progress", active_count),
        ("Waiting", queued_count),
        ("Done", done_count),
        ("Failed", failed_count),
        ("All", total),
    ];
    let mut selected = ui
        .memory(|m| m.data.get_temp::<usize>(egui::Id::new("queue-tab-v2")))
        .unwrap_or(0)
        .min(tabs.len() - 1);
    if let Some(new_tab) = web_tabs(ui, &tabs, selected) {
        selected = new_tab;
        ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("queue-tab-v2"), new_tab));
    }
    ui.add_space(12.0);

    let mut jobs: Vec<ServerJob> = app
        .queue_jobs
        .iter()
        .rev()
        .filter(|j| match selected {
            0 => j.status == ServerJobStatus::Downloading,
            1 => j.status == ServerJobStatus::Queued,
            2 => j.status == ServerJobStatus::Done,
            3 => j.status == ServerJobStatus::Error,
            _ => true,
        })
        .cloned()
        .collect();
    if selected == 4 {
        // All: active first, then failed, waiting, and finished last.
        jobs.sort_by_key(|j| match j.status {
            ServerJobStatus::Downloading => 0,
            ServerJobStatus::Error => 1,
            ServerJobStatus::Queued => 2,
            ServerJobStatus::Done => 3,
        });
    }

    if jobs.is_empty() {
        let (icon_name, title) = match selected {
            0 => ("schedule", "Nothing downloading right now"),
            1 => ("schedule", "Nothing waiting"),
            2 => ("check_circle", "Nothing finished yet"),
            3 => ("check_circle", "No failed downloads"),
            _ => ("download", "Nothing in the queue"),
        };
        empty_state(ui, icon_name, title, "");
        return;
    }

    for job in &jobs {
        job_row(app, ui, job);
        ui.add_space(8.0);
    }
}

/// A web-style status card with an optional primary action.
fn banner(ui: &mut Ui, icon_name: &str, title: &str, body: &str, action: Option<&str>) -> bool {
    let mut clicked = false;
    let card_id = crate::app_mcp::begin_card();
    let frame_resp = egui::Frame::new()
        .fill(t::surface())
        .stroke(Stroke::new(1.0, t::line2()))
        .shadow(t::shadow_cover())
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            hrow(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.add(icon(icon_name).size(20.0).color(if title.starts_with("Downloads paused") { t::muted() } else { t::accent() }));
                let button_w = if action.is_some() { 210.0 } else { 0.0 };
                let text_w = (ui.available_width() - button_w).max(140.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(text_w);
                        ui.label(RichText::new(title).font(crate::theme::semibold(14.0)).color(t::text()));
                        if !body.is_empty() {
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(RichText::new(body).size(13.0).color(t::muted()))
                                    .wrap(),
                            );
                        }
                    },
                );
                if let Some(label) = action {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(MaterialButton::filled(label).leading_icon("play")).clicked() {
                            clicked = true;
                        }
                    });
                }
            });
        });
    crate::app_mcp::end_card(ui, card_id, title, frame_resp.response.rect);
    clicked
}

/// Underlined tabs with count badges, like the web UiTabs.
fn web_tabs(ui: &mut Ui, items: &[(&str, usize)], selected: usize) -> Option<usize> {
    let mut picked = None;
    let full_w = ui.available_width();
    hrow(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 26.0;
        ui.set_height(38.0);
        for (i, (label, count)) in items.iter().enumerate() {
            let active = i == selected;
            let text = label.to_uppercase();
            let font = crate::theme::semibold(11.5);
            let galley = ui.painter().layout_no_wrap(text.clone(), font.clone(), Color32::WHITE);
            let count_text = count.to_string();
            let cfont = crate::theme::semibold(10.5);
            let cgalley = ui.painter().layout_no_wrap(count_text.clone(), cfont.clone(), Color32::WHITE);
            let badge_w = (cgalley.size().x + 12.0).max(22.0);
            let w = galley.size().x + 6.0 + badge_w;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 38.0), Sense::click());
            crate::app_mcp::element(ui, "tab", &format!("{text} {count_text}"), rect, true, active);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let fg = if active {
                t::text()
            } else if resp.hovered() {
                t::text2()
            } else {
                t::muted()
            };
            ui.painter().text(
                egui::pos2(rect.left(), rect.center().y - 2.0),
                egui::Align2::LEFT_CENTER,
                &text,
                font,
                fg,
            );
            let badge = egui::Rect::from_min_size(
                egui::pos2(rect.left() + galley.size().x + 6.0, rect.center().y - 11.0),
                egui::vec2(badge_w, 18.0),
            );
            ui.painter().rect_filled(
                badge,
                CornerRadius::same(9),
                if active { t::alpha(t::accent(), 38) } else { t::surface2() },
            );
            ui.painter().text(
                badge.center(),
                egui::Align2::CENTER_CENTER,
                &count_text,
                cfont,
                if active { t::accent() } else { t::muted() },
            );
            if active {
                let bar = egui::Rect::from_min_size(
                    egui::pos2(rect.left(), rect.bottom() - 2.0),
                    egui::vec2(rect.width(), 2.0),
                );
                ui.painter().rect_filled(bar, CornerRadius::same(1), t::accent());
            }
            if resp.clicked() && !active {
                picked = Some(i);
            }
        }
    });
    let (line, _) = ui.allocate_exact_size(egui::vec2(full_w, 1.0), Sense::hover());
    ui.painter().rect_filled(line, 0, t::line());
    picked
}

fn job_row(app: &mut App, ui: &mut Ui, job: &ServerJob) {
    let key = if job.cover_url.trim().is_empty() {
        None
    } else {
        Some(format!("url:{}", job.cover_url))
    };
    let compact = matches!(job.status, ServerJobStatus::Queued | ServerJobStatus::Done);
    let failed = job.status == ServerJobStatus::Error;
    let active = job.status == ServerJobStatus::Downloading;
    let cover = if compact { 40.0 } else { 56.0 };
    let (pad_x, pad_y) = if compact { (12, 8) } else { (14, 14) };
    let (fill, border) = if failed {
        (mix(t::surface(), t::danger(), 0.06), mix(t::surface(), t::danger(), 0.25))
    } else if active {
        (t::surface(), t::line2())
    } else {
        (t::surface(), t::line2().gamma_multiply(0.45))
    };

    let mut remove = false;
    let mut retry = false;

    let card_id = crate::app_mcp::begin_card();
    let frame_resp = egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(pad_x, pad_y))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Top-align the cover, text block and actions so the song name starts
            // on the same line as the cover art, like the web card.
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 0.0),
                Layout::left_to_right(Align::Min),
                |ui| {
                ui.spacing_mut().item_spacing.x = if compact { 10.0 } else { 14.0 };
                let cover_rect = cover_image(app, ui, key.as_deref(), cover, if compact { 6 } else { 8 });
                crate::app_mcp::text(ui, "cover", &job.title, cover_rect);

                let actions_w = if failed { 126.0 } else { 36.0 };
                let text_w = (ui.available_width() - actions_w).max(120.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(text_w);
                        // Title + source badge.
                        let title_resp = if !job.provider.is_empty() {
                            let mut title_resp = None;
                            hrow(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let title_w = (ui.available_width() - 78.0).max(50.0);
                                title_resp = Some(
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(title_w, 20.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&job.title)
                                                        .font(crate::theme::semibold(if compact { 14.0 } else { 15.0 }))
                                                        .color(t::text()),
                                                )
                                                .truncate()
                                                .selectable(false),
                                            )
                                        },
                                    )
                                    .inner,
                                );
                                source_badge(ui, &job.provider, compact);
                            });
                            title_resp.unwrap_or_else(|| ui.label(""))
                        } else {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&job.title)
                                        .font(crate::theme::semibold(if compact { 14.0 } else { 15.0 }))
                                        .color(t::text()),
                                )
                                .truncate()
                                .selectable(false),
                            )
                        };
                        crate::app_mcp::text(ui, "job_title", &job.title, title_resp.rect);
                        let mut sub = job.artist.clone();
                        if !job.album.is_empty() {
                            if !sub.is_empty() {
                                sub.push_str(" · ");
                            }
                            sub.push_str(&job.album);
                        }
                        if sub.is_empty() {
                            sub = "Unknown artist".to_string();
                        }
                        let sub_resp = ui.add(
                            egui::Label::new(RichText::new(&sub).size(13.0).color(t::muted()))
                                .truncate()
                                .selectable(false),
                        );
                        crate::app_mcp::text(ui, "job_artists", &sub, sub_resp.rect);

                        if active {
                            ui.add_space(7.0);
                            let pct = job.progress.clamp(0.0, 100.0);
                            hrow(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                let bar_w = (ui.available_width() - 46.0).max(70.0);
                                progress_bar(ui, bar_w, pct);
                                if pct > 0.0 {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("{pct:.0}%"))
                                                .size(12.0)
                                                .color(t::text2()),
                                        )
                                        .selectable(false),
                                    );
                                }
                            });
                            if !job.message.is_empty() {
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&job.message).size(12.0).color(t::muted()),
                                    )
                                    .truncate()
                                    .selectable(false),
                                )
                                .on_hover_text(&job.message);
                            }
                        } else if failed {
                            ui.add_space(4.0);
                            let message = if job.message.trim().is_empty() {
                                "The download failed.".to_string()
                            } else {
                                job.message.clone()
                            };
                            let mut err_rect = None;
                            hrow(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.add(icon("error").size(14.0).color(t::danger()));
                                let resp = ui.add(
                                    egui::Label::new(
                                        RichText::new(&message).size(12.0).color(t::danger()),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
                                err_rect = Some(resp.rect);
                                resp.on_hover_text(&message);
                            });
                            if let Some(rect) = err_rect {
                                crate::app_mcp::text(ui, "error", &message, rect);
                            }
                        }
                    },
                );

                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), cover),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add(
                            MaterialIconButton::standard("close")
                                .compact()
                                .label("Remove from queue")
                                .icon_color(t::muted()),
                        )
                        .clicked()
                    {
                        remove = true;
                    }
                    if failed {
                        if ui.add(MaterialButton::outlined("Retry").leading_icon("refresh")).clicked() {
                            retry = true;
                        }
                    } else if job.status == ServerJobStatus::Queued {
                        let paused_here = app.queue_paused && !app.queue_focus;
                        ui.label(
                            RichText::new(if paused_here { "Paused" } else { "Waiting" })
                                .size(12.0)
                                .color(if paused_here { t::text2() } else { t::faint() }),
                        );
                        if let Some(pos) = job.position {
                            if pos > 0 {
                                position_pill(ui, pos);
                            }
                        }
                    } else if job.status == ServerJobStatus::Done {
                        ui.label(RichText::new("Downloaded").size(12.0).color(t::faint()));
                    }
                },
                );
            },
            );
        });
    crate::app_mcp::end_card(ui, card_id, &job.title, frame_resp.response.rect);

    if retry {
        app.queue_retry_failed(ui.ctx(), vec![job.raw.clone()]);
    }
    if remove {
        app.queue_remove(ui.ctx(), job.song_id.clone());
    }
}

fn source_badge(ui: &mut Ui, provider: &str, compact: bool) {
    let label = provider.trim();
    if label.is_empty() {
        return;
    }
    let font = crate::theme::semibold(if compact { 9.5 } else { 10.0 });
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let w = (galley.size().x + 12.0).max(24.0);
    let h = if compact { 16.0 } else { 18.0 };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(5), t::surface2());
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        t::text2(),
    );
}

fn position_pill(ui: &mut Ui, pos: i32) {
    let text = format!("#{pos}");
    let font = crate::theme::semibold(11.0);
    let galley = ui.painter().layout_no_wrap(text.clone(), font.clone(), Color32::WHITE);
    let w = (galley.size().x + 14.0).max(26.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 18.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(9), t::surface2());
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, font, t::muted());
}

fn progress_bar(ui: &mut Ui, width: f32, percent: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 4.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(2), t::raised());
    if percent > 0.0 {
        let w = rect.width() * (percent / 100.0).clamp(0.0, 1.0);
        let filled = egui::Rect::from_min_size(rect.min, egui::vec2(w.max(1.0), rect.height()));
        ui.painter().rect_filled(filled, CornerRadius::same(2), t::accent());
    } else {
        // Indeterminate: a soft segment slides along the track.
        let time = ui.input(|i| i.time) as f32;
        let seg = rect.width() * 0.3;
        let start = (time * 0.55).fract() * (rect.width() + seg) - seg;
        let left = start.max(0.0);
        let right = (start + seg).min(rect.width());
        if right > left {
            let filled = egui::Rect::from_min_size(
                egui::pos2(rect.left() + left, rect.top()),
                egui::vec2(right - left, rect.height()),
            );
            ui.painter().rect_filled(filled, CornerRadius::same(2), t::accent().gamma_multiply(0.75));
        }
        ui.ctx().request_repaint();
    }
}

fn empty_state(ui: &mut Ui, icon_name: &str, title: &str, body: &str) {
    egui::Frame::new()
        .fill(t::surface())
        .stroke(Stroke::new(1.0, t::line2()))
        .shadow(t::shadow_cover())
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(24, 30))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add(icon(icon_name).size(26.0).color(t::muted()));
                ui.add_space(8.0);
                ui.label(RichText::new(title).font(crate::theme::semibold(15.0)).color(t::text()));
                if !body.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(body).size(13.0).color(t::muted()));
                }
                ui.add_space(2.0);
            });
        });
}

fn show_local_jobs(app: &mut App, ui: &mut Ui) {
    let active = app
        .local_jobs
        .iter()
        .filter(|j| matches!(j.status, LocalJobStatus::Queued | LocalJobStatus::Downloading))
        .count();
    let done = app.local_jobs.iter().filter(|j| j.status == LocalJobStatus::Done).count();
    let failed = app.local_jobs.iter().filter(|j| j.status == LocalJobStatus::Error).count();
    let total = app.local_jobs.len();

    let mut clear_finished = false;
    let heading = ui.label(
        RichText::new("Downloads on this computer")
            .font(crate::theme::semibold(16.0))
            .color(t::text()),
    );
    crate::app_mcp::text(ui, "heading", "Downloads on this computer", heading.rect);
    ui.add_space(2.0);
    let local_desc = "Songs and playlists downloaded to your local music folder.";
    let desc_resp = ui.label(RichText::new(local_desc).size(13.0).color(t::muted()));
    crate::app_mcp::text(ui, "text", local_desc, desc_resp.rect);
    if done + failed > 0 || active > 0 {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let finished = done + failed;
            if finished > 0
                && ui
                    .add(
                        MaterialButton::text(format!("Clear finished ({finished})"))
                            .leading_icon("check")
                            .text_color(t::text2()),
                    )
                    .clicked()
            {
                clear_finished = true;
            }
            if active > 0 {
                ui.add(egui::Spinner::new().size(15.0).color(t::accent()));
                ui.label(
                    RichText::new(format!("{active} downloading"))
                        .size(12.5)
                        .color(t::text2()),
                );
            }
        });
    }
    if clear_finished {
        app.local_jobs
            .retain(|j| !matches!(j.status, LocalJobStatus::Done | LocalJobStatus::Error));
    }
    ui.add_space(10.0);

    if !app.local_folder_ready() {
        empty_state(
            ui,
            "folder",
            "Local downloads are off",
            "Set the local music folder in Settings > Desktop to download songs locally.",
        );
        return;
    }
    if app.local_jobs.is_empty() {
        empty_state(
            ui,
            "folder",
            "No local downloads yet",
            "Songs and playlists you download locally show here.",
        );
        return;
    }

    let tabs = [
        ("All", total),
        ("In progress", active),
        ("Done", done),
        ("Failed", failed),
    ];
    let mut selected = ui
        .memory(|m| m.data.get_temp::<usize>(egui::Id::new("local-queue-tab-v2")))
        .unwrap_or(0)
        .min(tabs.len() - 1);
    if let Some(new_tab) = web_tabs(ui, &tabs, selected) {
        selected = new_tab;
        ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("local-queue-tab-v2"), new_tab));
    }
    ui.add_space(12.0);
    let jobs: Vec<LocalJob> = app
        .local_jobs
        .iter()
        .rev()
        .filter(|j| match selected {
            1 => matches!(j.status, LocalJobStatus::Queued | LocalJobStatus::Downloading),
            2 => j.status == LocalJobStatus::Done,
            3 => j.status == LocalJobStatus::Error,
            _ => true,
        })
        .cloned()
        .collect();
    if jobs.is_empty() {
        empty_state(ui, "folder", "Nothing here", "");
        return;
    }
    for job in &jobs {
        local_job_row(ui, job);
        ui.add_space(8.0);
    }
}

fn local_job_row(ui: &mut Ui, job: &LocalJob) {
    let compact = !matches!(job.status, LocalJobStatus::Downloading);
    let failed = job.status == LocalJobStatus::Error;
    let (pad_x, pad_y) = if compact { (12, 8) } else { (14, 12) };
    let (fill, border) = if failed {
        (mix(t::surface(), t::danger(), 0.06), mix(t::surface(), t::danger(), 0.25))
    } else {
        (t::surface(), t::line2().gamma_multiply(0.6))
    };
    let (icon_name, color) = match job.status {
        LocalJobStatus::Queued => ("schedule", t::muted()),
        LocalJobStatus::Downloading => ("download", t::accent()),
        LocalJobStatus::Done => ("check_circle", t::accent()),
        LocalJobStatus::Error => ("error", t::danger()),
    };
    let card_id = crate::app_mcp::begin_card();
    let frame_resp = egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(pad_x, pad_y))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            hrow(ui, |ui| {
                ui.spacing_mut().item_spacing.x = if compact { 10.0 } else { 14.0 };
                let size = if compact { 40.0 } else { 48.0 };
                let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::same(8), t::surface2());
                let glyph = egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(glyph)
                        .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
                );
                child.add(icon(icon_name).size(20.0).color(color));

                let sub = match job.status {
                    LocalJobStatus::Queued => "Waiting to start".to_string(),
                    LocalJobStatus::Downloading => {
                        if let Some((done, total)) = job.progress.filter(|(_, t)| *t > 0) {
                            if done >= total {
                                "Writing the playlist file…".to_string()
                            } else if job.current.is_empty() {
                                format!("Song {} of {total}", done + 1)
                            } else {
                                format!("Song {} of {total} · {}", done + 1, job.current)
                            }
                        } else if !job.current.is_empty() {
                            job.current.clone()
                        } else if !job.artist.is_empty() {
                            job.artist.clone()
                        } else {
                            "Downloading…".to_string()
                        }
                    }
                    LocalJobStatus::Done => {
                        if job.message.is_empty() {
                            if job.artist.is_empty() { "Saved in the local music folder".to_string() } else { job.artist.clone() }
                        } else {
                            job.message.clone()
                        }
                    }
                    LocalJobStatus::Error => {
                        if job.message.is_empty() { "Download failed".to_string() } else { job.message.clone() }
                    }
                };
                let text_w = (ui.available_width() - 110.0).max(120.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(text_w);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&job.title)
                                    .font(crate::theme::semibold(if compact { 14.0 } else { 15.0 }))
                                    .color(t::text()),
                            )
                            .truncate()
                            .selectable(false),
                        );
                        let resp = ui.add(
                            egui::Label::new(
                                RichText::new(&sub)
                                    .size(13.0)
                                    .color(if failed { t::danger() } else { t::muted() }),
                            )
                            .truncate()
                            .selectable(false),
                        );
                        if matches!(job.status, LocalJobStatus::Error | LocalJobStatus::Done) && !job.message.is_empty() {
                            resp.on_hover_text(&job.message);
                        }
                        if job.status == LocalJobStatus::Downloading {
                            ui.add_space(6.0);
                            if let Some((done, total)) = job.progress.filter(|(_, t)| *t > 0) {
                                let percent = (done as f32 / total as f32 * 100.0).clamp(0.0, 100.0);
                                hrow(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    let bar_w = (ui.available_width() - 82.0).max(70.0);
                                    progress_bar(ui, bar_w, percent);
                                    ui.label(
                                        RichText::new(format!("{done} / {total} songs"))
                                            .size(12.0)
                                            .color(t::text2()),
                                    );
                                });
                            } else {
                                progress_bar(ui, (ui.available_width() - 4.0).max(70.0), 0.0);
                            }
                        }
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = match job.status {
                        LocalJobStatus::Queued => "Waiting",
                        LocalJobStatus::Downloading => "Downloading",
                        LocalJobStatus::Done => "Saved",
                        LocalJobStatus::Error => "Failed",
                    };
                    if job.status == LocalJobStatus::Downloading {
                        ui.add(egui::Spinner::new().size(14.0).color(t::accent()));
                    }
                    ui.label(
                        RichText::new(label)
                            .size(12.0)
                            .color(if failed { t::danger() } else if job.status == LocalJobStatus::Queued || job.status == LocalJobStatus::Done { t::faint() } else { t::text2() }),
                    );
                });
            });
        });
    crate::app_mcp::end_card(ui, card_id, &job.title, frame_resp.response.rect);
}
