#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_mcp;
mod cache;
mod local;
mod media_controls;
mod model;
mod network;
mod oidc;
mod player;
mod store;
mod theme;
mod ui;
mod update;

use eframe::egui;
use std::time::{Duration, Instant};

/// Set DOWNTIFY_PERF=1 to log UI frame times and lookup timings to stderr.
pub fn perf_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("DOWNTIFY_PERF").is_some())
}

struct FrameStats {
    on: bool,
    frames: u64,
    total_ms: f64,
    max_ms: f64,
    slow: u64,
    window_start: Instant,
}

struct DowntifyApp {
    app: app::App,
    stats: FrameStats,
}

impl eframe::App for DowntifyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let dt_ms = (now - self.app.last_frame).as_secs_f64() * 1000.0;
        self.app.last_frame = now;
        let frame_start = Instant::now();

        app_mcp::sync_server(
            self.app.store.settings.mcp_server_enabled,
            self.app.store.settings.mcp_server_port,
        );
        self.app.handle_messages(&ctx);
        self.app.apply_theme_if_needed(&ctx);
        self.app.tick_playback(&ctx, dt_ms.clamp(0.0, 500.0));
        self.app.tick_sync(&ctx);
        self.app.tick_queue(&ctx);
        app_mcp::begin_frame(&mut self.app, &ctx);
        ui::show(&mut self.app, ui);
        app_mcp::end_frame(&self.app, &ctx);

        if self.stats.on {
            let ms = frame_start.elapsed().as_secs_f64() * 1000.0;
            self.stats.frames += 1;
            self.stats.total_ms += ms;
            self.stats.max_ms = self.stats.max_ms.max(ms);
            if ms > 25.0 {
                self.stats.slow += 1;
                eprintln!("[perf] slow ui frame {ms:.1} ms");
            }
            if self.stats.window_start.elapsed().as_secs_f32() >= 5.0 {
                let f = self.stats.frames.max(1) as f64;
                eprintln!(
                    "[perf] ui frames={} avg_ms={:.2} max_ms={:.2} slow_over_25ms={}",
                    self.stats.frames,
                    self.stats.total_ms / f,
                    self.stats.max_ms,
                    self.stats.slow
                );
                self.stats.frames = 0;
                self.stats.total_ms = 0.0;
                self.stats.max_ms = 0.0;
                self.stats.slow = 0;
                self.stats.window_start = Instant::now();
            }
        }

        if self.app.player.playing || self.app.syncing || self.app.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(wait) = self.app.next_sync_wait() {
            ctx.request_repaint_after(wait.max(Duration::from_millis(250)));
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        app_mcp::raw_input_hook(ctx, raw_input);
    }
}

/// Window and taskbar icon, decoded from the packaged 512 px app icon.
fn app_icon() -> Option<std::sync::Arc<egui::IconData>> {
    let img = image::load_from_memory(include_bytes!("../packaging/linux/downtify-desktop.png"))
        .ok()?
        .to_rgba8();
    let (width, height) = img.dimensions();
    Some(std::sync::Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = update::run_helper_from_args(&args) {
        std::process::exit(code);
    }
    update::cleanup_update_temp();
    if args.get(1).map(|s| s.as_str()) == Some("--oidc-browser") {
        let base_url = args.get(2).map(|s| s.as_str()).unwrap_or("");
        oidc::run_browser(base_url);
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 780.0])
        .with_min_inner_size([860.0, 600.0])
        .with_title("Downtify")
        .with_app_id("downtify-desktop");
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Downtify",
        options,
        Box::new(|cc| {
            let app = app::App::new(cc);
            let on = perf_enabled();
            Ok(Box::new(DowntifyApp {
                app,
                stats: FrameStats {
                    on,
                    frames: 0,
                    total_ms: 0.0,
                    max_ms: 0.0,
                    slow: 0,
                    window_start: Instant::now(),
                },
            }))
        }),
    )
}
