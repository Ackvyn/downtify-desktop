//! In-app browser helper for OIDC/SSO sign-in.
//!
//! On Linux, GTK must own its own main loop, so the sign-in window runs as a
//! small child process of this app (`downtify-desktop --oidc-browser <url>`).
//! The child opens the server's OIDC start page in a native webview, waits
//! for the server's session cookie, prints it as one JSON line, and exits.
//! The parent exchanges that cookie for a pairing code and device token.

use std::io::Write;
use std::time::{Duration, Instant};

fn emit(value: serde_json::Value) -> ! {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "DT_OIDC\t{value}");
    let _ = out.flush();
    std::process::exit(if value.get("error").is_some() { 1 } else { 0 });
}

fn finish_ok(cookie: &str) -> ! {
    emit(serde_json::json!({ "cookie": cookie }))
}

fn finish_err(message: &str) -> ! {
    emit(serde_json::json!({ "error": message }))
}

/// Child entry point. Opens the server's OIDC flow in a webview window.
pub fn run_browser(base_url: &str) -> ! {
    let start = format!("{}/api/auth/oidc", base_url.trim().trim_end_matches('/'));
    let event_loop = tao::event_loop::EventLoop::new();
    let window = match tao::window::WindowBuilder::new()
        .with_title("Sign in to Downtify")
        .with_inner_size(tao::dpi::LogicalSize::new(540.0, 720.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(380.0, 480.0))
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => finish_err(&format!("Could not open the sign-in window: {e}")),
    };
    let builder = wry::WebViewBuilder::new()
        .with_url(&start)
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Allow);
    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window.default_vbox().cloned();
        match vbox {
            Some(vbox) => match builder.build_gtk(&vbox) {
                Ok(w) => w,
                Err(e) => finish_err(&format!("Could not open the sign-in browser: {e}")),
            },
            None => finish_err("Could not open the sign-in browser window."),
        }
    };
    #[cfg(not(target_os = "linux"))]
    let webview = match builder.build(&window) {
        Ok(w) => w,
        Err(e) => finish_err(&format!("Could not open the sign-in browser: {e}")),
    };

    let deadline = Instant::now() + Duration::from_secs(300);
    let mut last_check = Instant::now() - Duration::from_secs(2);
    event_loop.run(move |event, _, control_flow| {
        *control_flow = tao::event_loop::ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(250));
        if let tao::event::Event::WindowEvent {
            event: tao::event::WindowEvent::CloseRequested,
            ..
        } = event
        {
            finish_err("Sign-in was closed before it finished.");
        }
        if last_check.elapsed() < Duration::from_millis(200) {
            return;
        }
        last_check = Instant::now();
        if Instant::now() >= deadline {
            finish_err("Sign-in timed out. Try again.");
        }
        if let Ok(url) = webview.url() {
            if url.contains("auth_error=oidc") {
                finish_err("The identity provider sign-in failed. Try again.");
            }
        }
        if let Ok(cookies) = webview.cookies() {
            let cookie = cookies.iter().find_map(|c| {
                (c.name() == "downtify_session" && !c.value().is_empty())
                    .then(|| format!("{}={}", c.name(), c.value()))
            });
            if let Some(cookie) = cookie {
                finish_ok(&cookie);
            }
        }
    });
}

/// Parent entry point: run the helper process and wait for its cookie result.
pub fn start_web_sign_in(base_url: &str) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Could not find this app: {e}"))?;
    let output = std::process::Command::new(exe)
        .arg("--oidc-browser")
        .arg(base_url)
        .env("WEBKIT_DISABLE_COMPOSITING_MODE", "1")
        .env("WEBKIT_DISABLE_DMABUF_RENDERER", "1")
        .output()
        .map_err(|e| format!("Could not open the sign-in window: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines().rev() {
        let Some(raw) = line.strip_prefix("DT_OIDC\t") else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else {
            continue;
        };
        if let Some(cookie) = value.get("cookie").and_then(|v| v.as_str()) {
            if !cookie.is_empty() {
                return Ok(cookie.to_string());
            }
        }
        if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
            return Err(error.to_string());
        }
    }
    Err("Sign-in was closed before it finished.".to_string())
}
