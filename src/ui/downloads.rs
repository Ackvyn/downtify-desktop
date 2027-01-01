//! Queue — the server's download queue (`GET /api/queue`), like the web Queue page.

use crate::app::{App, LocalJob, LocalJobStatus};
use crate::model::*;
use crate::theme;
use crate::ui::{cover_image, m3, tab_row};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Ui};
use egui_material3::tokens::ColorRole;
use crate::ui::icons::icon;
use crate::ui::web_widgets::{MaterialButton, MaterialIconButton};
use egui_material3::{MaterialProgress};

pub fn show(app: &mut App, ui: &mut Ui) {
    app.refresh_queue(ui.ctx(), false);
    let active_count = app.queue_jobs.iter().filter(|j| j.status.is_active() || matches!(j.status, ServerJobStatus::Queued)).count();
    let done_count = app.queue_jobs.iter().filter(|j| j.status == ServerJobStatus::Done).count();
    let failed_raws: Vec<String> = app
        .queue_jobs
        .iter()
        .filter(|j| j.status == ServerJobStatus::Error)
        .map(|j| j.raw.clone())
        .collect();
    let failed_count = failed_raws.len();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Queue")
                .font(crate::theme::display(32.0))
                .color(theme::web::text()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if app.queue_loading {
                ui.add(MaterialProgress::circular().indeterminate(true));
            } else if ui
                .add(MaterialIconButton::standard("refresh").label("Refresh").icon_color(theme::web::muted()))
                .on_hover_text("Refresh the queue")
                .clicked()
            {
                app.refresh_queue(ui.ctx(), true);
            }
            if !app.queue_jobs.is_empty()
                && ui
                    .add(MaterialButton::text("Clear all").leading_icon("delete_sweep").text_color(theme::web::danger()))
                    .clicked()
            {
                app.queue_clear_all(ui.ctx());
            }
            if done_count > 0
                && ui
                    .add(
                        MaterialButton::text(format!("Clear done ({done_count})"))
                            .leading_icon("done_all")
                            .text_color(theme::web::text2()),
                    )
                    .clicked()
            {
                app.queue_clear_completed(ui.ctx());
            }
            if failed_count > 0
                && ui
                    .add(
                        MaterialButton::text(format!("Retry failed ({failed_count})"))
                            .leading_icon("refresh")
                            .text_color(theme::web::text2()),
                    )
                    .clicked()
            {
                app.queue_retry_failed(ui.ctx(), failed_raws.clone());
            }
        });
    });
    let _ = active_count;
    ui.add_space(2.0);
    ui.label(
        RichText::new("Downloads on this computer and on the server.")
            .size(13.5)
            .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
    );
    ui.add_space(10.0);
    show_local_jobs(app, ui);

    ui.label(
        RichText::new("Downloads on the server")
            .font(crate::theme::semibold(16.0))
            .color(theme::web::text()),
    );
    ui.add_space(6.0);

    if app.queue_jobs.is_empty() {
        if app.queue_loading {
            ui.add_space(12.0);
            ui.add(MaterialProgress::linear().indeterminate(true));
            ui.label(
                RichText::new("Loading the queue…")
                    .size(13.0)
                    .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
            );
        } else {
            ui.label(
                RichText::new("The queue is empty.")
                    .size(14.0)
                    .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
            );
        }
        return;
    }

    let mut active = 0usize;
    let mut done = 0usize;
    let mut failed = 0usize;
    for job in &app.queue_jobs {
        match job.status {
            ServerJobStatus::Done => done += 1,
            ServerJobStatus::Error => failed += 1,
            _ => active += 1,
        }
    }
    let tabs = [
        ("All", Some(app.queue_jobs.len())),
        ("Active", Some(active)),
        ("Done", Some(done)),
        ("Failed", Some(failed)),
    ];
    let selected = ui
        .memory(|m| m.data.get_temp::<usize>(egui::Id::new("queue-tab")))
        .unwrap_or(0)
        .min(tabs.len() - 1);
    if let Some(new_tab) = tab_row(ui, &tabs, selected) {
        ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("queue-tab"), new_tab));
    }
    ui.add_space(10.0);

    // Newest first: the server lists jobs in the order they were added.
    let jobs: Vec<ServerJob> = app
        .queue_jobs
        .iter()
        .rev()
        .filter(|j| match selected {
            1 => j.status.is_active() || matches!(j.status, ServerJobStatus::Queued),
            2 => j.status == ServerJobStatus::Done,
            3 => j.status == ServerJobStatus::Error,
            _ => true,
        })
        .cloned()
        .collect();
    if jobs.is_empty() {
        ui.label(
            RichText::new("Nothing here.")
                .size(14.0)
                .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
        );
        return;
    }

    let row_h = 64.0;
    egui::ScrollArea::vertical()
        .id_salt("queue-list")
        .auto_shrink([false, false])
        .show_rows(ui, row_h, jobs.len(), |ui, range| {
            for i in range {
                let job = jobs[i].clone();
                job_row(app, ui, &job);
                ui.add_space(6.0);
            }
        });
}

fn job_row(app: &mut App, ui: &mut Ui, job: &ServerJob) {
    let key = if job.cover_url.trim().is_empty() {
        None
    } else {
        Some(format!("url:{}", job.cover_url))
    };
    let mut remove = false;
    let mut retry = false;
    let frame = egui::Frame::new()
        .fill(theme::web::surface())
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(12, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                cover_image(app, ui, key.as_deref(), 40.0, 6);
                let text_w = (ui.available_width() - 200.0).max(120.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, 44.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(&job.title).size(14.0).strong().color(theme::web::text()))
                                .truncate()
                                .selectable(false),
                        );
                        let mut sub = job.artist.clone();
                        if !job.album.is_empty() {
                            sub.push_str(" · ");
                            sub.push_str(&job.album);
                        }
                        if !job.provider.is_empty() {
                            sub.push_str(" · ");
                            sub.push_str(&job.provider);
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(sub)
                                    .size(12.0)
                                    .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    match job.status {
                        ServerJobStatus::Done => {
                            ui.add(icon("check_circle").size(20.0).color(m3(ui.ctx(), ColorRole::Primary)));
                            ui.label(
                                RichText::new("Done")
                                    .size(12.0)
                                    .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                            );
                        }
                        ServerJobStatus::Error => {
                            ui.add(icon("error").size(20.0).color(m3(ui.ctx(), ColorRole::Error)));
                            let resp = ui.add(
                                egui::Label::new(
                                    RichText::new("Failed")
                                        .size(12.0)
                                        .strong()
                                        .color(m3(ui.ctx(), ColorRole::Error)),
                                )
                                .sense(egui::Sense::hover()),
                            );
                            if !job.message.is_empty() {
                                resp.on_hover_text(&job.message);
                            }
                        }
                        ServerJobStatus::Downloading => {
                            progress_bar(ui, job.progress);
                            ui.label(
                                RichText::new(format!("{:.0}%", job.progress))
                                    .size(12.0)
                                    .strong()
                                    .color(m3(ui.ctx(), ColorRole::Primary)),
                            );
                        }
                        ServerJobStatus::Queued => {
                            let label = match job.position {
                                Some(p) if p > 0 => format!("Queued · #{p}"),
                                _ => "Queued".to_string(),
                            };
                            ui.add(icon("schedule").size(18.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)));
                            ui.label(
                                RichText::new(label)
                                    .size(12.0)
                                    .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                            );
                        }
                    }
                });
            });
        });
    let resp = frame.response.interact(egui::Sense::click());
    resp.context_menu(|ui| {
        ui.set_min_width(220.0);
        if job.status == ServerJobStatus::Error
            && ui
                .add(MaterialButton::text("Retry download").leading_icon("refresh").text_color(theme::web::text2()))
                .clicked()
        {
            retry = true;
            ui.close();
        }
        if ui
            .add(MaterialButton::text("Remove from queue").leading_icon("delete").text_color(theme::web::danger()))
            .clicked()
        {
            remove = true;
            ui.close();
        }
    });
    if retry {
        app.queue_retry_failed(ui.ctx(), vec![job.raw.clone()]);
    }
    if remove {
        app.queue_remove(ui.ctx(), job.song_id.clone());
    }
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
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Downloads on this computer")
                .font(crate::theme::semibold(16.0))
                .color(theme::web::text()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let finished = done + failed;
            if finished > 0
                && ui
                    .add(
                        MaterialButton::text(format!("Clear finished ({finished})"))
                            .leading_icon("done_all")
                            .text_color(theme::web::text2()),
                    )
                    .clicked()
            {
                app.local_jobs
                    .retain(|j| !matches!(j.status, LocalJobStatus::Done | LocalJobStatus::Error));
            }
            if active > 0 {
                ui.add(egui::Spinner::new().size(15.0).color(m3(ui.ctx(), ColorRole::Primary)));
                ui.label(
                    RichText::new(format!("{active} downloading"))
                        .size(12.5)
                        .strong()
                        .color(m3(ui.ctx(), ColorRole::Primary)),
                );
            }
        });
    });
    if !app.local_folder_ready() {
        ui.label(
            RichText::new("The local music folder is off. Set it in Settings > Desktop to download to this computer.")
                .size(12.5)
                .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
        );
    } else if app.local_jobs.is_empty() {
        ui.label(
            RichText::new("No local downloads yet. Songs and playlists you download to this computer show here.")
                .size(12.5)
                .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
        );
    }
    ui.add_space(6.0);
    if !app.local_jobs.is_empty() {
        let tabs = [
            ("All", Some(total)),
            ("Active", Some(active)),
            ("Done", Some(done)),
            ("Failed", Some(failed)),
        ];
        let selected = ui
            .memory(|m| m.data.get_temp::<usize>(egui::Id::new("local-queue-tab")))
            .unwrap_or(0)
            .min(tabs.len() - 1);
        if let Some(new_tab) = tab_row(ui, &tabs, selected) {
            ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("local-queue-tab"), new_tab));
        }
        ui.add_space(8.0);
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
            ui.label(
                RichText::new("Nothing here.")
                    .size(14.0)
                    .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
            );
        } else {
            for job in &jobs {
                local_job_row(ui, job);
                ui.add_space(6.0);
            }
        }
    }
    ui.add_space(14.0);
}

fn local_job_row(ui: &mut Ui, job: &LocalJob) {
    egui::Frame::new()
        .fill(theme::web::surface())
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (icon_name, color) = match job.status {
                    LocalJobStatus::Queued => ("schedule", m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                    LocalJobStatus::Downloading => ("download", m3(ui.ctx(), ColorRole::Primary)),
                    LocalJobStatus::Done => ("check_circle", m3(ui.ctx(), ColorRole::Primary)),
                    LocalJobStatus::Error => ("error", m3(ui.ctx(), ColorRole::Error)),
                };
                ui.add(icon(icon_name).size(20.0).color(color));
                let text_w = (ui.available_width() - 150.0).max(120.0);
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
                ui.allocate_ui_with_layout(
                    egui::vec2(text_w, 40.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(text_w);
                        ui.add(
                            egui::Label::new(RichText::new(&job.title).size(14.0).strong().color(theme::web::text()))
                                .truncate()
                                .selectable(false),
                        );
                        let resp = ui.add(
                            egui::Label::new(RichText::new(sub).size(12.0).color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)))
                                .truncate()
                                .selectable(false),
                        );
                        if matches!(job.status, LocalJobStatus::Error | LocalJobStatus::Done) && !job.message.is_empty() {
                            resp.on_hover_text(&job.message);
                        }
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = match job.status {
                        LocalJobStatus::Queued => "Queued",
                        LocalJobStatus::Downloading => "Downloading",
                        LocalJobStatus::Done => "Saved",
                        LocalJobStatus::Error => "Failed",
                    };
                    if job.status == LocalJobStatus::Downloading {
                        ui.add(egui::Spinner::new().size(15.0).color(color));
                    }
                    ui.label(RichText::new(label).size(12.0).strong().color(color));
                });
            });
            if job.status == LocalJobStatus::Downloading {
                if let Some((done, total)) = job.progress.filter(|(_, t)| *t > 0) {
                    let percent = (done as f32 / total as f32 * 100.0).clamp(0.0, 100.0);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        progress_bar(ui, percent);
                        ui.label(
                            RichText::new(format!("{done} / {total} songs"))
                                .size(11.5)
                                .color(m3(ui.ctx(), ColorRole::OnSurfaceVariant)),
                        );
                    });
                } else {
                    ui.add_space(4.0);
                    ui.add(MaterialProgress::linear().indeterminate(true));
                }
            }
        });
}

fn progress_bar(ui: &mut Ui, percent: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(110.0, 6.0), egui::Sense::hover());
    let track = m3(ui.ctx(), ColorRole::SurfaceContainerHighest);
    let fill = m3(ui.ctx(), ColorRole::Primary);
    ui.painter().rect_filled(rect, CornerRadius::same(4), track);
    let w = rect.width() * (percent / 100.0).clamp(0.0, 1.0);
    let filled = egui::Rect::from_min_size(rect.min, egui::vec2(w, rect.height()));
    ui.painter().rect_filled(filled, CornerRadius::same(4), fill);
    let _ = Color32::TRANSPARENT;
}
