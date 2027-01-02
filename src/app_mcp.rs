//! Optional local MCP server for the desktop app.
//!
//! When turned on in Desktop settings, the app listens on 127.0.0.1 and speaks
//! MCP (Streamable HTTP, JSON-RPC 2.0) at `/mcp`. An assistant can then read the
//! current page, list registered interactive elements with their positions,
//! click them, open pages and take screenshots of the app.
//!
//! Everything that touches egui or the `App` state runs on the UI thread. The
//! server threads send `Command`s into a shared queue and wait for the reply.

use crate::app::{App, Route, SettingsSection};
use eframe::egui::{self, Color32, ColorImage, Context, Pos2, RawInput, Rect};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 8765;

#[derive(Clone, Debug)]
struct ElementDraft {
    role: String,
    label: String,
    rect: [f32; 4],
    enabled: bool,
    selected: bool,
}

#[derive(Clone, Debug)]
struct Element {
    id: String,
    role: String,
    label: String,
    rect: [f32; 4],
    enabled: bool,
    selected: bool,
}

#[derive(Clone, Debug)]
struct TextDraft {
    role: String,
    label: String,
    rect: [f32; 4],
}

#[derive(Clone, Debug)]
struct RowDraft {
    card: u64,
    label: String,
    rect: [f32; 4],
    title: Option<[f32; 4]>,
    desc: Option<[f32; 4]>,
    controls: Vec<Element>,
    stacked: bool,
}

#[derive(Clone, Debug)]
struct CardDraft {
    id: u64,
    title: String,
    rect: [f32; 4],
}

struct SynthClick {
    pos: Pos2,
    reply: mpsc::Sender<Value>,
}

struct SynthScroll {
    x: Option<f32>,
    y: Option<f32>,
    delta_y: f32,
    reply: mpsc::Sender<Value>,
}

struct SynthType {
    text: String,
    submit: bool,
    reply: mpsc::Sender<Value>,
}

struct SynthKey {
    key: egui::Key,
    modifiers: egui::Modifiers,
    reply: mpsc::Sender<Value>,
}

struct Command {
    name: String,
    args: Value,
    reply: mpsc::Sender<Value>,
}

struct ServerHandle {
    stop: Arc<AtomicBool>,
    port: u16,
}

struct Bridge {
    commands: VecDeque<Command>,
    elements: Vec<Element>,
    texts: Vec<Element>,
    rows: Vec<RowDraft>,
    cards: Vec<CardDraft>,
    state: Value,
    synth: VecDeque<SynthClick>,
    scrolls: VecDeque<SynthScroll>,
    types: VecDeque<SynthType>,
    keys: VecDeque<SynthKey>,
    await_reply: Vec<mpsc::Sender<Value>>,
    ctx: Option<Context>,
    server: Option<ServerHandle>,
    last_error: Option<String>,
}

fn bridge() -> &'static Mutex<Bridge> {
    static BRIDGE: OnceLock<Mutex<Bridge>> = OnceLock::new();
    BRIDGE.get_or_init(|| {
        Mutex::new(Bridge {
            commands: VecDeque::new(),
            elements: Vec::new(),
            texts: Vec::new(),
            rows: Vec::new(),
            cards: Vec::new(),
            state: Value::Null,
            synth: VecDeque::new(),
            scrolls: VecDeque::new(),
            types: VecDeque::new(),
            keys: VecDeque::new(),
            await_reply: Vec::new(),
            ctx: None,
            server: None,
            last_error: None,
        })
    })
}

thread_local! {
    static FRAME_ELEMENTS: RefCell<Vec<ElementDraft>> = const { RefCell::new(Vec::new()) };
    static FRAME_TEXTS: RefCell<Vec<TextDraft>> = const { RefCell::new(Vec::new()) };
    static FRAME_ROWS: RefCell<Vec<RowDraft>> = const { RefCell::new(Vec::new()) };
    static FRAME_CARDS: RefCell<Vec<CardDraft>> = const { RefCell::new(Vec::new()) };
    static CARD_STACK: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static NEXT_CARD: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

// ---------- element registry (called from the UI) ----------

/// Records an interactive element for the current frame so MCP clients can
/// list it and click it. Elements outside the visible area are skipped.
pub fn element(ui: &egui::Ui, role: &str, label: &str, rect: Rect, enabled: bool, selected: bool) {
    if !ui.is_rect_visible(rect) || rect.width() < 1.0 || rect.height() < 1.0 {
        return;
    }
    let label = label.trim().to_string();
    FRAME_ELEMENTS.with(|f| {
        f.borrow_mut().push(ElementDraft {
            role: role.to_string(),
            label,
            rect: [rect.left(), rect.top(), rect.width(), rect.height()],
            enabled,
            selected,
        });
    });
}

/// Records a visible text node (heading, description, profile text, card text).
pub fn text(ui: &egui::Ui, role: &str, label: &str, rect: Rect) {
    if !ui.is_rect_visible(rect) || rect.width() < 0.5 || rect.height() < 0.5 {
        return;
    }
    let label = label.trim().to_string();
    if label.is_empty() && role != "avatar" {
        return;
    }
    FRAME_TEXTS.with(|f| {
        f.borrow_mut().push(TextDraft {
            role: role.to_string(),
            label,
            rect: [rect.left(), rect.top(), rect.width(), rect.height()],
        });
    });
}

/// Starts a card (settings group) so rows drawn inside it can be tied to it.
pub fn begin_card() -> u64 {
    let id = NEXT_CARD.with(|c| {
        let v = c.get();
        c.set(v + 1);
        v
    });
    CARD_STACK.with(|s| s.borrow_mut().push(id));
    id
}

/// Ends a card and records its title and bounds.
pub fn end_card(ui: &egui::Ui, id: u64, title: &str, rect: Rect) {
    CARD_STACK.with(|s| {
        let mut s = s.borrow_mut();
        if let Some(pos) = s.iter().rposition(|x| *x == id) {
            s.remove(pos);
        }
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    FRAME_CARDS.with(|f| {
        f.borrow_mut().push(CardDraft {
            id,
            title: title.to_string(),
            rect: [rect.left(), rect.top(), rect.width(), rect.height()],
        });
    });
}

/// Marks the start of a row's controls.
pub fn row_begin() -> usize {
    FRAME_ELEMENTS.with(|f| f.borrow().len())
}

/// Ends a row and records its label, title/description boxes and controls.
pub fn register_row(
    ui: &egui::Ui,
    label: &str,
    rect: Rect,
    title: Option<Rect>,
    desc: Option<Rect>,
    mark: usize,
    stacked: bool,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let card = CARD_STACK.with(|s| s.borrow().last().copied().unwrap_or(0));
    let controls: Vec<Element> = FRAME_ELEMENTS.with(|f| {
        f.borrow()
            .iter()
            .skip(mark)
            .enumerate()
            .map(|(i, d)| Element {
                id: format!("c{}", i + 1),
                role: d.role.clone(),
                label: d.label.clone(),
                rect: d.rect,
                enabled: d.enabled,
                selected: d.selected,
            })
            .collect()
    });
    FRAME_ROWS.with(|f| {
        f.borrow_mut().push(RowDraft {
            card,
            label: label.to_string(),
            rect: [rect.left(), rect.top(), rect.width(), rect.height()],
            title: title.map(|r| [r.left(), r.top(), r.width(), r.height()]),
            desc: desc.map(|r| [r.left(), r.top(), r.width(), r.height()]),
            controls,
            stacked,
        });
    });
}

/// The label of the settings row currently being drawn, used to name switches
/// and inputs that have no visible text of their own.
pub fn row_label(ui: &egui::Ui) -> String {
    ui.ctx()
        .data(|d| d.get_temp::<String>(egui::Id::new("mcp-row-label")))
        .unwrap_or_default()
}

pub fn set_row_label(ui: &egui::Ui, label: &str) {
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new("mcp-row-label"), label.to_string()));
}

// ---------- lifecycle (called from main.rs) ----------

/// Starts or stops the listener to match the setting. Cheap to call every frame.
pub fn sync_server(enabled: bool, port: u16) {
    let mut b = bridge().lock().unwrap();
    let same = b.server.as_ref().map(|s| s.port) == Some(port);
    if !enabled {
        if let Some(h) = b.server.take() {
            h.stop.store(true, Ordering::SeqCst);
        }
        b.last_error = None;
        return;
    }
    if same {
        return;
    }
    if let Some(h) = b.server.take() {
        h.stop.store(true, Ordering::SeqCst);
    }
    match start_listener(port) {
        Ok(handle) => {
            b.server = Some(handle);
            b.last_error = None;
        }
        Err(e) => {
            b.last_error = Some(e);
        }
    }
}

/// `(running, last error)` for the settings page.
pub fn server_status() -> (bool, Option<String>) {
    let b = bridge().lock().unwrap();
    (b.server.is_some(), b.last_error.clone())
}

fn start_listener(port: u16) -> Result<ServerHandle, String> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| format!("Cannot listen on 127.0.0.1:{port}: {e}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Cannot configure listener: {e}"))?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    std::thread::spawn(move || {
        while !stop_thread.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    std::thread::spawn(move || handle_connection(stream));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    });
    Ok(ServerHandle { stop, port })
}

// ---------- per-frame hooks (called on the UI thread) ----------

/// Applies queued MCP commands before the UI is drawn.
pub fn begin_frame(app: &mut App, ctx: &Context) {
    {
        let mut b = bridge().lock().unwrap();
        b.ctx = Some(ctx.clone());
    }
    loop {
        let cmd = {
            let mut b = bridge().lock().unwrap();
            b.commands.pop_front()
        };
        let Some(cmd) = cmd else { break };
        handle_command(app, ctx, cmd);
    }
}

fn handle_command(app: &mut App, ctx: &Context, cmd: Command) {
    match cmd.name.as_str() {
        "app_get_state" => {
            let state = bridge().lock().unwrap().state.clone();
            let _ = cmd.reply.send(tool_ok(serde_json::to_string_pretty(&state).unwrap_or_default()));
        }
        "app_list_elements" => {
            let elements: Vec<Element> = bridge().lock().unwrap().elements.clone();
            let role = cmd.args.get("role").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let query = cmd.args.get("query").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let list: Vec<Value> = elements
                .iter()
                .filter(|e| role.is_empty() || e.role == role)
                .filter(|e| query.is_empty() || e.label.to_lowercase().contains(&query))
                .map(|e| {
                    json!({
                        "id": e.id,
                        "role": e.role,
                        "label": e.label,
                        "x": e.rect[0].round(),
                        "y": e.rect[1].round(),
                        "width": e.rect[2].round(),
                        "height": e.rect[3].round(),
                        "enabled": e.enabled,
                        "selected": e.selected,
                    })
                })
                .collect();
            let _ = cmd.reply.send(tool_ok(
                serde_json::to_string_pretty(&json!({ "count": list.len(), "elements": list }))
                    .unwrap_or_default(),
            ));
        }
        "app_click_element" => {
            let id = cmd.args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let label = cmd.args.get("label").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let role = cmd.args.get("role").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let found = {
                let b = bridge().lock().unwrap();
                b.elements
                    .iter()
                    .find(|e| {
                        if !id.is_empty() {
                            return e.id == id;
                        }
                        (label.is_empty() || e.label.to_lowercase().contains(&label))
                            && (role.is_empty() || e.role == role)
                    })
                    .cloned()
            };
            match found {
                Some(e) => {
                    if !e.enabled {
                        let _ = cmd.reply.send(tool_err(format!(
                            "Element {} (\"{}\") is disabled.",
                            e.id, e.label
                        )));
                        return;
                    }
                    let pos = egui::pos2(e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0);
                    queue_click(pos, cmd.reply);
                }
                None => {
                    let _ = cmd.reply.send(tool_err(
                        "No matching element. Call app_list_elements to see the current ids and labels.",
                    ));
                }
            }
        }
        "app_click_at" => {
            let x = cmd.args.get("x").and_then(|v| v.as_f64());
            let y = cmd.args.get("y").and_then(|v| v.as_f64());
            match (x, y) {
                (Some(x), Some(y)) => queue_click(egui::pos2(x as f32, y as f32), cmd.reply),
                _ => {
                    let _ = cmd.reply.send(tool_err("app_click_at needs numeric x and y."));
                }
            }
        }
        "app_search" => {
            let query = cmd.args.get("query").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let focus = cmd.args.get("focus").and_then(|v| v.as_bool()).unwrap_or(true);
            app.search_recent(query.clone());
            app.focus_search = focus;
            ctx.request_repaint();
            let msg = if query.trim().is_empty() {
                "Opened Search with an empty query.".to_string()
            } else {
                format!("Opened Search for \"{}\".", query.trim())
            };
            let _ = cmd.reply.send(tool_ok(msg));
        }
        "app_scroll" => {
            let delta_y = if let Some(v) = cmd.args.get("delta_y").and_then(|v| v.as_f64()) {
                v as f32
            } else {
                let amount = cmd.args.get("amount").and_then(|v| v.as_f64()).unwrap_or(400.0) as f32;
                match cmd.args.get("direction").and_then(|v| v.as_str()).unwrap_or("down") {
                    "up" => -amount.abs(),
                    "down" => amount.abs(),
                    _ => {
                        let _ = cmd.reply.send(tool_err("app_scroll direction must be up or down."));
                        return;
                    }
                }
            };
            let x = cmd.args.get("x").and_then(|v| v.as_f64()).map(|v| v as f32);
            let y = cmd.args.get("y").and_then(|v| v.as_f64()).map(|v| v as f32);
            let mut b = bridge().lock().unwrap();
            b.scrolls.push_back(SynthScroll { x, y, delta_y, reply: cmd.reply });
            if let Some(ctx) = b.ctx.clone() {
                ctx.request_repaint();
            }
        }
        "app_type" => {
            let text = cmd.args.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let submit = cmd.args.get("submit").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut b = bridge().lock().unwrap();
            b.types.push_back(SynthType { text, submit, reply: cmd.reply });
            if let Some(ctx) = b.ctx.clone() {
                ctx.request_repaint();
            }
        }
        "app_key" => {
            let raw = cmd.args.get("key").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let key = match raw.as_str() {
                "space" | " " => Some(egui::Key::Space),
                "enter" | "return" => Some(egui::Key::Enter),
                "escape" | "esc" => Some(egui::Key::Escape),
                "tab" => Some(egui::Key::Tab),
                "arrowup" | "up" => Some(egui::Key::ArrowUp),
                "arrowdown" | "down" => Some(egui::Key::ArrowDown),
                "arrowleft" | "left" => Some(egui::Key::ArrowLeft),
                "arrowright" | "right" => Some(egui::Key::ArrowRight),
                "a" => Some(egui::Key::A),
                "d" => Some(egui::Key::D),
                "f" => Some(egui::Key::F),
                "g" => Some(egui::Key::G),
                "h" => Some(egui::Key::H),
                "k" => Some(egui::Key::K),
                "l" => Some(egui::Key::L),
                "m" => Some(egui::Key::M),
                "q" => Some(egui::Key::Q),
                "r" => Some(egui::Key::R),
                "s" => Some(egui::Key::S),
                "/" | "slash" => Some(egui::Key::Slash),
                "?" | "questionmark" => Some(egui::Key::Questionmark),
                _ => None,
            };
            let Some(key) = key else {
                let _ = cmd.reply.send(tool_err(format!("Unknown key \"{raw}\".")));
                return;
            };
            let mut modifiers = egui::Modifiers::NONE;
            if let Some(list) = cmd.args.get("modifiers").and_then(|v| v.as_array()) {
                for item in list {
                    match item.as_str().unwrap_or("").to_lowercase().as_str() {
                        "shift" => modifiers.shift = true,
                        "ctrl" | "control" | "command" | "cmd" => modifiers.command = true,
                        "alt" | "option" => modifiers.alt = true,
                        _ => {}
                    }
                }
            }
            if key == egui::Key::Questionmark && !modifiers.shift {
                modifiers.shift = true;
            }
            let mut b = bridge().lock().unwrap();
            b.keys.push_back(SynthKey { key, modifiers, reply: cmd.reply });
            if let Some(ctx) = b.ctx.clone() {
                ctx.request_repaint();
            }
        }
        "app_navigate" => {
            let page = cmd
                .args
                .get("page")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();
            let section = cmd.args.get("section").and_then(|v| v.as_str());
            let preview = cmd.args.get("preview_as_user").and_then(|v| v.as_bool());
            if let Some(p) = preview {
                app.settings_preview_user = p;
            }
            let handled = navigate(app, &page, section);
            if handled {
                ctx.request_repaint();
                let state = bridge().lock().unwrap().state.clone();
                let _ = cmd.reply.send(tool_ok(format!(
                    "Opened. Current state:\n{}",
                    serde_json::to_string_pretty(&state).unwrap_or_default()
                )));
            } else {
                let _ = cmd.reply.send(tool_err(format!(
                    "Unknown page \"{page}\". Use home, search, library, queue, discover, stats, charts, similar, podcasts, downloads, settings (with section), about, liked or now_playing."
                )));
            }
        }
        "app_list_text" => {
            let query = cmd.args.get("query").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let role = cmd.args.get("role").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let mut items: Vec<(String, String, [f32; 4])> = Vec::new();
            {
                let b = bridge().lock().unwrap();
                for e in &b.elements {
                    items.push((e.role.clone(), e.label.clone(), e.rect));
                }
                for t in &b.texts {
                    items.push((t.role.clone(), t.label.clone(), t.rect));
                }
                for c in &b.cards {
                    items.push(("card".into(), c.title.clone(), c.rect));
                }
                for r in &b.rows {
                    items.push(("row".into(), r.label.clone(), r.rect));
                }
            }
            items.retain(|(r, l, _)| {
                (role.is_empty() || *r == role)
                    && (query.is_empty() || l.to_lowercase().contains(&query))
                    && !(r == "card" && l.is_empty())
            });
            items.sort_by(|a, b| {
                a.2[1]
                    .partial_cmp(&b.2[1])
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.2[0].partial_cmp(&b.2[0]).unwrap_or(std::cmp::Ordering::Equal))
            });
            let list: Vec<Value> = items
                .iter()
                .map(|(r, l, rect)| {
                    json!({
                        "role": r,
                        "label": l,
                        "x": rect[0].round(),
                        "y": rect[1].round(),
                        "width": rect[2].round(),
                        "height": rect[3].round(),
                    })
                })
                .collect();
            let _ = cmd.reply.send(tool_ok(
                serde_json::to_string_pretty(&json!({ "count": list.len(), "text": list }))
                    .unwrap_or_default(),
            ));
        }
        "app_get_layout" => {
            let b = bridge().lock().unwrap();
            let cards: Vec<Value> = b
                .cards
                .iter()
                .map(|c| {
                    json!({
                        "id": c.id,
                        "title": c.title,
                        "x": c.rect[0].round(),
                        "y": c.rect[1].round(),
                        "width": c.rect[2].round(),
                        "height": c.rect[3].round(),
                    })
                })
                .collect();
            let rows: Vec<Value> = b
                .rows
                .iter()
                .map(|r| {
                    let controls: Vec<Value> = r
                        .controls
                        .iter()
                        .map(|c| {
                            json!({
                                "role": c.role,
                                "label": c.label,
                                "x": c.rect[0].round(),
                                "y": c.rect[1].round(),
                                "width": c.rect[2].round(),
                                "height": c.rect[3].round(),
                                "enabled": c.enabled,
                                "selected": c.selected,
                            })
                        })
                        .collect();
                    let box_json = |r: Option<[f32; 4]>| match r {
                        Some(r) => json!({ "x": r[0].round(), "y": r[1].round(), "width": r[2].round(), "height": r[3].round() }),
                        None => Value::Null,
                    };
                    json!({
                        "card": r.card,
                        "label": r.label,
                        "stacked": r.stacked,
                        "x": r.rect[0].round(),
                        "y": r.rect[1].round(),
                        "width": r.rect[2].round(),
                        "height": r.rect[3].round(),
                        "title": box_json(r.title),
                        "description": box_json(r.desc),
                        "controls": controls,
                    })
                })
                .collect();
            let state = b.state.clone();
            let payload = json!({ "state": state, "cards": cards, "rows": rows });
            let _ = cmd.reply.send(tool_ok(
                serde_json::to_string_pretty(&payload).unwrap_or_default(),
            ));
        }
        "app_compare_elements" => {
            let role = cmd.args.get("role").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let a_val = cmd.args.get("a").cloned().unwrap_or(Value::Null);
            let b_val = cmd.args.get("b").cloned().unwrap_or(Value::Null);
            let (found_a, found_b) = {
                let br = bridge().lock().unwrap();
                (
                    lookup_value(&br, &a_val, &role),
                    lookup_value(&br, &b_val, &role),
                )
            };
            let found_a_ok = found_a.is_some();
            let found_b_ok = found_b.is_some();
            match (found_a, found_b) {
                (Some(na), Some(nb)) => {
                    let (ax, ay, aw, ah) = (na.2[0], na.2[1], na.2[2], na.2[3]);
                    let (bx, by, bw, bh) = (nb.2[0], nb.2[1], nb.2[2], nb.2[3]);
                    let (acx, acy) = (ax + aw / 2.0, ay + ah / 2.0);
                    let (bcx, bcy) = (bx + bw / 2.0, by + bh / 2.0);
                    let v_overlap = (ay < by + bh) && (by < ay + ah);
                    let h_overlap = (ax < bx + bw) && (bx < ax + aw);
                    let gap_x = if h_overlap {
                        0.0
                    } else if bx >= ax + aw {
                        bx - (ax + aw)
                    } else {
                        ax - (bx + bw)
                    };
                    let gap_y = if v_overlap {
                        0.0
                    } else if by >= ay + ah {
                        by - (ay + ah)
                    } else {
                        ay - (by + bh)
                    };
                    let payload = json!({
                        "a": { "role": na.0, "label": na.1, "x": ax, "y": ay, "width": aw, "height": ah, "center_x": acx, "center_y": acy },
                        "b": { "role": nb.0, "label": nb.1, "x": bx, "y": by, "width": bw, "height": bh, "center_x": bcx, "center_y": bcy },
                        "center_dx": bcx - acx,
                        "center_dy": bcy - acy,
                        "left_dx": bx - ax,
                        "top_dy": by - ay,
                        "right_dx": (bx + bw) - (ax + aw),
                        "bottom_dy": (by + bh) - (ay + ah),
                        "width_diff": bw - aw,
                        "height_diff": bh - ah,
                        "same_row": v_overlap,
                        "same_column": h_overlap,
                        "gap_x": gap_x,
                        "gap_y": gap_y,
                        "vertically_centered": (bcy - acy).abs() <= 2.0,
                        "left_aligned": (bx - ax).abs() <= 2.0,
                        "right_aligned": ((bx + bw) - (ax + aw)).abs() <= 2.0,
                        "top_aligned": (by - ay).abs() <= 2.0,
                    });
                    let _ = cmd.reply.send(tool_ok(serde_json::to_string_pretty(&payload).unwrap_or_default()));
                }
                _ => {
                    let _ = cmd.reply.send(tool_err(format!(
                        "Could not find both elements (a={a_val} found={found_a_ok}, b={b_val} found={found_b_ok}). Use ids, labels or objects like {{\"role\":\"avatar\"}} or {{\"role\":\"profile_name\"}} from app_list_elements / app_list_text.",
                    )));
                }
            }
        }
        "app_layout_audit" => {
            let b = bridge().lock().unwrap();
            let payload = layout_audit(&b, ctx);
            let _ = cmd.reply.send(tool_ok(serde_json::to_string_pretty(&payload).unwrap_or_default()));
        }
        "app_screenshot" => {
            let reply = cmd.reply;
            ctx.request_screenshot(move |image| {
                let result = match encode_png_base64(&image) {
                    Some((b64, w, h)) => json!({
                        "content": [
                            { "type": "image", "data": b64, "mimeType": "image/png" },
                            { "type": "text", "text": format!("Screenshot {w}x{h} pixels, PNG.") }
                        ]
                    }),
                    None => tool_err("Could not encode the screenshot."),
                };
                let _ = reply.send(result);
            });
            ctx.request_repaint();
        }
        other => {
            let _ = cmd.reply.send(tool_err(format!("Unknown tool \"{other}\".")));
        }
    }
}

fn queue_click(pos: Pos2, reply: mpsc::Sender<Value>) {
    let mut b = bridge().lock().unwrap();
    b.synth.push_back(SynthClick { pos, reply });
    if let Some(ctx) = b.ctx.clone() {
        ctx.request_repaint();
    }
}

fn navigate(app: &mut App, page: &str, section: Option<&str>) -> bool {
    let section = section.map(|s| s.to_lowercase());
    match page {
        "home" => app.go_top(Route::Home),
        "search" => app.go_top(Route::Search),
        "library" => app.go_top(Route::Library),
        "queue" => app.go_top(Route::Downloads),
        "discover" => app.go_top(Route::Discover),
        "stats" => app.go_top(Route::Stats),
        "charts" => app.go_top(Route::Charts),
        "similar" => app.go_top(Route::Similar),
        "podcasts" => app.go_top(Route::Podcasts),
        "downloads" => app.go_top(Route::Downloads),
        "liked" => app.go_top(Route::Liked),
        "lyrics" => app.go_top(Route::Lyrics),
        "now_playing" | "nowplaying" => app.go_top(Route::NowPlaying),
        "settings" | "account" | "apps" => {
            app.go_top(Route::Settings);
            let requested = if page == "settings" {
                section.as_deref().unwrap_or("general")
            } else {
                page
            };
            let picked = match requested {
                "general" => Some(SettingsSection::General),
                "desktop" => Some(SettingsSection::Desktop),
                "account" => Some(SettingsSection::Account),
                "apps" => Some(SettingsSection::Apps),
                "sources" => Some(SettingsSection::Sources),
                "files" => Some(SettingsSection::Files),
                "tags" => Some(SettingsSection::Tags),
                "navidrome" => Some(SettingsSection::Navidrome),
                "library" => Some(SettingsSection::Library),
                "users" => Some(SettingsSection::Users),
                "server" => Some(SettingsSection::Server),
                "developer" => Some(SettingsSection::Developer),
                "updates" => Some(SettingsSection::Updates),
                "about" => Some(SettingsSection::About),
                _ => None,
            };
            if let Some(s) = picked {
                if s.is_admin() && (!app.queue_is_admin() || app.settings_preview_user) {
                    return false;
                }
                app.settings_section = s;
            } else if section.is_some() && page == "settings" {
                return false;
            }
        }
        _ => return false,
    }
    true
}

/// Delivers queued MCP actions directly into egui's raw input for the next frame.
/// This stays inside the app process: it never moves the OS mouse or sends OS keys.
pub fn raw_input_hook(_ctx: &Context, raw_input: &mut RawInput) {
    let mut b = bridge().lock().unwrap();
    let mut any = false;
    if let Some(click) = b.synth.pop_front() {
        let pos = click.pos;
        raw_input.events.push(egui::Event::PointerMoved(pos));
        raw_input.events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        raw_input.events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        b.await_reply.push(click.reply);
        any = true;
    }
    if let Some(scroll) = b.scrolls.pop_front() {
        let screen = _ctx.content_rect();
        let pos = egui::pos2(
            scroll.x.unwrap_or(screen.center().x + 60.0),
            scroll.y.unwrap_or(screen.center().y),
        );
        raw_input.events.push(egui::Event::PointerMoved(pos));
        raw_input.events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -scroll.delta_y),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Unknown,
        });
        b.await_reply.push(scroll.reply);
        any = true;
    }
    if let Some(press) = b.keys.pop_front() {
        for pressed in [true, false] {
            raw_input.events.push(egui::Event::Key {
                key: press.key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: press.modifiers,
            });
        }
        b.await_reply.push(press.reply);
        any = true;
    }
    if let Some(typing) = b.types.pop_front() {
        if !typing.text.is_empty() {
            raw_input.events.push(egui::Event::Text(typing.text));
        }
        if typing.submit {
            for pressed in [true, false] {
                raw_input.events.push(egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
        }
        b.await_reply.push(typing.reply);
        any = true;
    }
    if any {
        if let Some(ctx) = b.ctx.clone() {
            ctx.request_repaint();
        }
    }
}

/// Publishes the frame's elements and state, and answers clicks from this frame.
pub fn end_frame(app: &App, ctx: &Context) {
    let drafts = FRAME_ELEMENTS.with(|f| f.borrow_mut().drain(..).collect::<Vec<_>>());
    let text_drafts = FRAME_TEXTS.with(|f| f.borrow_mut().drain(..).collect::<Vec<_>>());
    let rows = FRAME_ROWS.with(|f| f.borrow_mut().drain(..).collect::<Vec<_>>());
    let cards = FRAME_CARDS.with(|f| f.borrow_mut().drain(..).collect::<Vec<_>>());
    let mut elements: Vec<Element> = Vec::with_capacity(drafts.len());
    for (index, d) in drafts.into_iter().enumerate() {
        elements.push(Element {
            id: format!("e{}", index + 1),
            role: d.role,
            label: d.label,
            rect: d.rect,
            enabled: d.enabled,
            selected: d.selected,
        });
    }
    let texts: Vec<Element> = text_drafts
        .into_iter()
        .enumerate()
        .map(|(i, d)| Element {
            id: format!("t{}", i + 1),
            role: d.role,
            label: d.label,
            rect: d.rect,
            enabled: true,
            selected: false,
        })
        .collect();
    let state = build_state(app, ctx, elements.len());
    let replies = {
        let mut b = bridge().lock().unwrap();
        b.elements = elements;
        b.texts = texts;
        b.rows = rows;
        b.cards = cards;
        b.state = state;
        b.ctx = Some(ctx.clone());
        std::mem::take(&mut b.await_reply)
    };
    for reply in replies {
        let _ = reply.send(tool_ok("Clicked."));
    }
}

/// Resolve a compare selector given as a string or an object:
/// `"e12"`, `"Search"`, `{"id":"e12"}`, `{"role":"avatar"}`, `{"role":"profile_name"}`,
/// or `{"role":"tab", "label":"FAILED"}`.
fn lookup_value(b: &Bridge, v: &Value, role: &str) -> Option<(String, String, [f32; 4])> {
    match v {
        Value::String(s) => lookup_node(b, s, role),
        Value::Object(_) => {
            if let Some(id) = v.get("id").and_then(|x| x.as_str()) {
                return lookup_node(b, id, "");
            }
            let r = v
                .get("role")
                .and_then(|x| x.as_str())
                .unwrap_or(role)
                .to_lowercase();
            let label = v.get("label").and_then(|x| x.as_str()).map(|s| s.to_lowercase());
            let find = |e: &Element| -> bool {
                let role_ok = r.is_empty() || e.role == r;
                let label_ok = match &label {
                    Some(l) => e.label.to_lowercase() == *l || e.label.to_lowercase().contains(l),
                    None => true,
                };
                role_ok && label_ok
            };
            if let Some(e) = b.elements.iter().find(|e| find(e)) {
                return Some((e.role.clone(), e.label.clone(), e.rect));
            }
            if let Some(t) = b.texts.iter().find(|t| find(t)) {
                return Some((t.role.clone(), t.label.clone(), t.rect));
            }
            None
        }
        _ => None,
    }
}

fn lookup_node(b: &Bridge, selector: &str, role: &str) -> Option<(String, String, [f32; 4])> {
    let sel = selector.trim();
    if sel.is_empty() {
        return None;
    }
    let low = sel.to_lowercase();
    let matches_role = |r: &str| role.is_empty() || r == role;
    if let Some(e) = b.elements.iter().find(|e| e.id == sel) {
        return Some((e.role.clone(), e.label.clone(), e.rect));
    }
    if let Some(e) = b.elements.iter().find(|e| e.role == sel) {
        return Some((e.role.clone(), e.label.clone(), e.rect));
    }
    if let Some(t) = b.texts.iter().find(|t| t.role == sel) {
        return Some((t.role.clone(), t.label.clone(), t.rect));
    }
    if let Some(e) = b.elements.iter().find(|e| matches_role(&e.role) && e.label.to_lowercase() == low) {
        return Some((e.role.clone(), e.label.clone(), e.rect));
    }
    if let Some(t) = b.texts.iter().find(|t| matches_role(&t.role) && t.label.to_lowercase() == low) {
        return Some((t.role.clone(), t.label.clone(), t.rect));
    }
    if let Some(e) = b.elements.iter().find(|e| matches_role(&e.role) && e.label.to_lowercase().contains(&low)) {
        return Some((e.role.clone(), e.label.clone(), e.rect));
    }
    if let Some(t) = b.texts.iter().find(|t| matches_role(&t.role) && t.label.to_lowercase().contains(&low)) {
        return Some((t.role.clone(), t.label.clone(), t.rect));
    }
    None
}

fn intersect(a: [f32; 4], b: [f32; 4]) -> f32 {
    let x = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
    let y = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
    if x > 0.0 && y > 0.0 { x * y } else { 0.0 }
}

/// Automatic geometry checks for visible settings cards, rows and controls.
fn layout_audit(b: &Bridge, ctx: &Context) -> Value {
    let win = ctx.content_rect();
    let win_rect = [win.left(), win.top(), win.width(), win.height()];
    let mut findings: Vec<Value> = Vec::new();
    let mut add = |kind: &str, message: String, rects: Value| {
        findings.push(json!({ "kind": kind, "message": message, "rects": rects }));
    };
    let is_interactive = |role: &str| {
        matches!(role, "nav" | "button" | "icon_button" | "chip" | "switch" | "input" | "segmented")
    };
    // 1. Overlapping interactive elements.
    let interactive: Vec<&Element> = b.elements.iter().filter(|e| is_interactive(&e.role)).collect();
    for i in 0..interactive.len() {
        for j in (i + 1)..interactive.len() {
            let a = interactive[i];
            let c = interactive[j];
            let area = intersect(a.rect, c.rect);
            if area > 4.0 {
                add(
                    "overlap",
                    format!(
                        "{} \"{}\" overlaps {} \"{}\" by {:.0} px²",
                        a.role, a.label, c.role, c.label, area
                    ),
                    json!([rect_json(a.rect), rect_json(c.rect)]),
                );
            }
        }
    }
    // 2. Elements outside the window.
    for e in &interactive {
        let r = e.rect;
        // A control clipped by a vertical scroll area is normal; only flag
        // horizontal overflow or controls that are fully off-screen.
        let horizontally_out = r[0] < win_rect[0] - 1.0
            || r[0] + r[2] > win_rect[0] + win_rect[2] + 1.0;
        let vertically_gone = r[1] + r[3] <= win_rect[1] || r[1] >= win_rect[1] + win_rect[3];
        if horizontally_out || vertically_gone {
            add(
                "outside_window",
                format!("{} \"{}\" is outside the window", e.role, e.label),
                json!([rect_json(r)]),
            );
        }
        if r[2] < 12.0 || r[3] < 12.0 {
            add(
                "tiny_target",
                format!("{} \"{}\" is very small ({:.0}x{:.0})", e.role, e.label, r[2], r[3]),
                json!([rect_json(r)]),
            );
        }
    }
    // 3. Rows: controls aligned with each other and centred in horizontal rows.
    for row in &b.rows {
        if row.controls.is_empty() {
            continue;
        }
        let min_cy = row.controls.iter().map(|c| c.rect[1] + c.rect[3] / 2.0).fold(f32::INFINITY, f32::min);
        let max_cy = row.controls.iter().map(|c| c.rect[1] + c.rect[3] / 2.0).fold(f32::NEG_INFINITY, f32::max);
        if !row.stacked && row.controls.len() > 1 && max_cy - min_cy > 3.0 {
            add(
                "controls_misaligned",
                format!(
                    "Row \"{}\": controls are not on the same line (vertical centres differ by {:.0} px)",
                    row.label,
                    max_cy - min_cy
                ),
                json!([rect_json(row.rect)]),
            );
        }
        let row_cy = row.rect[1] + row.rect[3] / 2.0;
        let text_cy = match (row.title, row.desc) {
            (Some(t), Some(d)) => (t[1] + d[1] + d[3]) / 2.0,
            (Some(t), None) => t[1] + t[3] / 2.0,
            _ => row_cy,
        };
        if !row.stacked {
            for c in &row.controls {
                let cy = c.rect[1] + c.rect[3] / 2.0;
                if (cy - text_cy).abs() > 4.0 {
                    add(
                        "control_off_center",
                        format!(
                            "Row \"{}\": control \"{}\" is {:.0} px off the row text vertical centre",
                            row.label, c.label, cy - text_cy
                        ),
                        json!([rect_json(row.rect), rect_json(c.rect)]),
                    );
                }
            }
        }
        // Row title/description text overlapping its controls.
        for (kind, rect_opt) in [("title", row.title), ("description", row.desc)] {
            if let Some(tr) = rect_opt {
                for c in &row.controls {
                    let area = intersect(tr, c.rect);
                    if area > 8.0 {
                        add(
                            "row_text_overlaps_control",
                            format!(
                                "Row \"{}\": {} overlaps control \"{}\" by {:.0} px\u{00b2}",
                                row.label, kind, c.label, area
                            ),
                            json!([rect_json(tr), rect_json(c.rect)]),
                        );
                    }
                }
            }
        }
        // Controls overflowing their card.
        if row.card != 0 {
            if let Some(card) = b.cards.iter().find(|c| c.id == row.card) {
                let cr = card.rect;
                if row.rect[0] < cr[0] - 1.5
                    || row.rect[1] < cr[1] - 1.5
                    || row.rect[0] + row.rect[2] > cr[0] + cr[2] + 1.5
                    || row.rect[1] + row.rect[3] > cr[1] + cr[3] + 1.5
                {
                    add(
                        "row_outside_card",
                        format!("Row \"{}\" extends outside its card \"{}\"", row.label, card.title),
                        json!([rect_json(cr), rect_json(row.rect)]),
                    );
                }
            }
        }
    }
    // 4. Cards outside the window horizontally. Cards in a scroll area can sit
    // partly above or below the visible area; that is normal.
    for c in &b.cards {
        if c.rect[0] < -1.0 || c.rect[0] + c.rect[2] > win_rect[2] + 1.0 {
            add(
                "card_outside_window",
                format!("Card \"{}\" is outside the window horizontally", c.title),
                json!([rect_json(c.rect)]),
            );
        }
    }
    // 5a. Media alignment: an avatar's text block must be centred on it; a
    // card cover must line up with its song text (centred or top-aligned).
    let media: Vec<&Element> = b.texts.iter().filter(|t| t.role == "avatar" || t.role == "cover").collect();
    for m in media {
        let mr = m.rect;
        let mut group: Vec<&Element> = b
            .texts
            .iter()
            .filter(|t| {
                if t.role == "avatar" || t.role == "cover" {
                    return false;
                }
                let right_of = t.rect[0] >= mr[0] + mr[2] - 2.0 && t.rect[0] <= mr[0] + mr[2] + 260.0;
                let near_y = t.rect[1] + t.rect[3] > mr[1] - 45.0 && t.rect[1] < mr[1] + mr[3] + 45.0;
                right_of && near_y
            })
            .collect();
        if group.is_empty() {
            continue;
        }
        // Keep only the nearest column of text (same x start, within 2 px).
        group.sort_by(|a, c| a.rect[0].partial_cmp(&c.rect[0]).unwrap_or(std::cmp::Ordering::Equal));
        let x0 = group[0].rect[0];
        group.retain(|t| (t.rect[0] - x0).abs() <= 2.0);
        let top = group.iter().map(|t| t.rect[1]).fold(f32::INFINITY, f32::min);
        let bottom = group.iter().map(|t| t.rect[1] + t.rect[3]).fold(f32::NEG_INFINITY, f32::max);
        let text_cy = (top + bottom) / 2.0;
        let media_cy = mr[1] + mr[3] / 2.0;
        if m.role == "avatar" {
            if (text_cy - media_cy).abs() > 2.5 {
                add(
                    "avatar_text_misaligned",
                    format!(
                        "Avatar \"{}\": text block is {:.0} px off the avatar's vertical centre",
                        m.label,
                        text_cy - media_cy
                    ),
                    json!([rect_json(m.rect), rect_json([x0, top, 0.0, bottom - top])]),
                );
            }
        } else {
            let top_dy = top - mr[1];
            let center_dy = text_cy - media_cy;
            if top_dy.abs() > 2.5 && center_dy.abs() > 2.5 {
                add(
                    "cover_text_misaligned",
                    format!(
                        "Cover art \"{}\": text starts {:.0} px below the cover top and its centre is {:.0} px off",
                        m.label, top_dy, center_dy
                    ),
                    json!([rect_json(m.rect), rect_json([x0, top, 0.0, bottom - top])]),
                );
            }
        }
    }
    // 5b. Button labels must sit on the vertical centre of their button.
    for t in b.texts.iter().filter(|t| t.role == "button_text") {
        for e in &interactive {
            if e.role == "button" && e.label.to_lowercase() == t.label.to_lowercase() && intersect(t.rect, e.rect) > 0.0 {
                let tcy = t.rect[1] + t.rect[3] / 2.0;
                let ecy = e.rect[1] + e.rect[3] / 2.0;
                if (tcy - ecy).abs() > 3.0 {
                    add(
                        "button_text_off_center",
                        format!(
                            "Button \"{}\": label is {:.0} px off the button's vertical centre",
                            t.label,
                            tcy - ecy
                        ),
                        json!([rect_json(e.rect), rect_json(t.rect)]),
                    );
                }
            }
        }
    }
    // 6. Panel gap check: text nodes overlapping interactive controls.
    for t in &b.texts {
        if t.role != "text" && t.role != "heading" {
            continue;
        }
        for e in &interactive {
            let area = intersect(t.rect, e.rect);
            if area > 8.0 {
                add(
                    "text_overlaps_control",
                    format!("Text \"{}\" overlaps {} \"{}\"", t.label, e.role, e.label),
                    json!([rect_json(t.rect), rect_json(e.rect)]),
                );
            }
        }
    }
    let clean = findings.is_empty();
    json!({
        "clean": clean,
        "window": rect_json(win_rect),
        "counts": {
            "interactive": interactive.len(),
            "text_nodes": b.texts.len(),
            "rows": b.rows.len(),
            "cards": b.cards.len(),
        },
        "findings": findings,
    })
}

fn rect_json(r: [f32; 4]) -> Value {
    json!({ "x": r[0].round(), "y": r[1].round(), "width": r[2].round(), "height": r[3].round() })
}


fn build_state(app: &App, ctx: &Context, element_count: usize) -> Value {
    let route = match &app.route {
        Route::Home => "home".to_string(),
        Route::Search => "search".to_string(),
        Route::Library => "library".to_string(),
        Route::Settings => "settings".to_string(),
        Route::Album(_) => "album".to_string(),
        Route::Artist(_) => "artist".to_string(),
        Route::Playlist(_) => "playlist".to_string(),
        Route::Liked => "liked".to_string(),
        Route::Queue => "queue".to_string(),
        Route::Lyrics => "lyrics".to_string(),
        Route::NowPlaying => "now_playing".to_string(),
        Route::Downloads => "downloads".to_string(),
        Route::Charts => "charts".to_string(),
        Route::Similar => "similar".to_string(),
        Route::Discover => "discover".to_string(),
        Route::Stats => "stats".to_string(),
        Route::StatsYear(_) => "stats_year".to_string(),
        Route::Podcasts => "podcasts".to_string(),
        Route::PodcastShow(_) => "podcast_show".to_string(),
        Route::RemoteArtist(_) => "remote_artist".to_string(),
        Route::RemoteAlbum(_) => "remote_album".to_string(),
    };
    let section = match app.settings_section {
        SettingsSection::General => "general",
        SettingsSection::Desktop => "desktop",
        SettingsSection::Account => "account",
        SettingsSection::Apps => "apps",
        SettingsSection::Sources => "sources",
        SettingsSection::Files => "files",
        SettingsSection::Tags => "tags",
        SettingsSection::Navidrome => "navidrome",
        SettingsSection::Library => "library",
        SettingsSection::Users => "users",
        SettingsSection::Server => "server",
        SettingsSection::Developer => "developer",
        SettingsSection::Updates => "updates",
        SettingsSection::About => "about",
    };
    let rect = ctx.content_rect();
    let admin = app.queue_is_admin();
    let username = app
        .session
        .as_ref()
        .map(|s| s.username.clone())
        .unwrap_or_default();
    let role = if app.account.role.is_empty() {
        app.session
            .as_ref()
            .map(|s| s.role.clone())
            .unwrap_or_default()
    } else {
        app.account.role.clone()
    };
    json!({
        "page": route,
        "settings_section": section,
        "window": { "width": rect.width(), "height": rect.height() },
        "signed_in": app.session.is_some(),
        "username": username,
        "role": role,
        "admin": admin,
        "preview_as_user": admin && app.settings_preview_user,
        "mcp_server": {
            "enabled": app.store.settings.mcp_server_enabled,
            "port": app.store.settings.mcp_server_port,
            "running": bridge().lock().unwrap().server.is_some(),
        },
        "visible_elements": element_count,
    })
}

// ---------- HTTP / MCP server ----------

fn handle_connection(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 4096];
    let mut header_end: Option<usize> = None;
    let mut content_len: usize = 0;
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if header_end.is_none() {
                    if let Some(pos) = find_header_end(&buf) {
                        header_end = Some(pos);
                        let head = String::from_utf8_lossy(&buf[..pos]);
                        for line in head.lines() {
                            let lower = line.to_lowercase();
                            if let Some(rest) = lower.strip_prefix("content-length:") {
                                content_len = rest.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                }
                if let Some(pos) = header_end {
                    if buf.len() >= pos + 4 + content_len {
                        break;
                    }
                }
                if buf.len() > 2 * 1024 * 1024 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let Some(pos) = header_end else {
        let _ = write_http(&mut stream, 400, "Bad Request", "text/plain", b"bad request");
        return;
    };
    let head = String::from_utf8_lossy(&buf[..pos]).to_string();
    let mut first = head.lines().next().unwrap_or("").split_whitespace();
    let method = first.next().unwrap_or("");
    let path = first.next().unwrap_or("/");
    let path = path.split('?').next().unwrap_or("/");
    if method == "OPTIONS" {
        let _ = write_http(&mut stream, 204, "No Content", "text/plain", b"");
        return;
    }
    if method != "POST" {
        let body = format!(
            "Downtify Desktop app MCP server. Use POST http://127.0.0.1/mcp with JSON-RPC 2.0.\n"
        );
        let _ = write_http(&mut stream, if path == "/mcp" { 405 } else { 200 }, "OK", "text/plain", body.as_bytes());
        return;
    }
    if path != "/mcp" && path != "/" {
        let _ = write_http(&mut stream, 404, "Not Found", "text/plain", b"not found");
        return;
    }
    let body_start = pos + 4;
    let end = (body_start + content_len).min(buf.len());
    let body = &buf[body_start.min(buf.len())..end];
    let request: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => {
            let err = json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32700, "message": format!("Parse error: {e}") }
            });
            let text = err.to_string();
            let _ = write_http(&mut stream, 200, "OK", "application/json", text.as_bytes());
            return;
        }
    };
    match handle_rpc(&request) {
        Some(response) => {
            let text = response.to_string();
            let _ = write_http(&mut stream, 200, "OK", "application/json", text.as_bytes());
        }
        None => {
            let _ = write_http(&mut stream, 202, "Accepted", "application/json", b"");
        }
    }
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn write_http(stream: &mut TcpStream, code: u16, reason: &str, content_type: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: content-type, mcp-session-id, mcp-protocol-version\r\nAccess-Control-Allow-Methods: POST, GET, OPTIONS\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn handle_rpc(request: &Value) -> Option<Value> {
    let method = request.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let id = request.get("id").cloned();
    let is_notification = id.is_none();
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let result: Result<Value, (i64, String)> = match method {
        "initialize" => Ok(json!({
            "protocolVersion": params
                .get("protocolVersion")
                .and_then(|v| v.as_str())
                .unwrap_or("2025-03-26"),
            "capabilities": { "tools": {} },
            "serverInfo": {
                "name": "downtify-desktop",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "instructions": "Tools for the Downtify Desktop app on this computer: read app state, list visible elements, click them, open pages and take screenshots."
        })),
        "notifications/initialized" | "notifications/cancelled" => return None,
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools_json() })),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            Ok(call_tool(name, args))
        }
        other => Err((-32601, format!("Method not found: {other}"))),
    };
    if is_notification {
        return None;
    }
    let id = id.unwrap_or(Value::Null);
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err((code, message)) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message }
        }),
    })
}

fn call_tool(name: &str, args: Value) -> Value {
    let (reply_tx, reply_rx) = mpsc::channel();
    {
        let mut b = bridge().lock().unwrap();
        if let Some(ctx) = b.ctx.clone() {
            ctx.request_repaint();
        }
        b.commands.push_back(Command {
            name: name.to_string(),
            args,
            reply: reply_tx,
        });
    }
    match reply_rx.recv_timeout(Duration::from_secs(20)) {
        Ok(v) => v,
        Err(_) => json!({
            "content": [{ "type": "text", "text": "The app did not answer in time. Is the window open?" }],
            "isError": true
        }),
    }
}

fn tool_ok(text: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }] })
}

fn tool_err(text: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }], "isError": true })
}

fn tools_json() -> Value {
    json!([
        {
            "name": "app_get_state",
            "description": "Get the current app state: open page, Settings section, window size, signed-in account, admin preview and MCP server status.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "app_list_elements",
            "description": "List interactive elements visible in the app with id, role, label, position and size (in app points, origin at the app window's top-left) and enabled/selected state. Optional filters by role and text in the label.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "role": { "type": "string", "description": "Filter by role: nav, button, icon_button, chip, switch, input, segmented." },
                    "query": { "type": "string", "description": "Only elements whose label contains this text (case-insensitive)." }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "app_click_element",
            "description": "Click a visible element by its id (from app_list_elements), or by label and optional role text. The click goes into the app's own UI input in-process; it does not move the OS mouse. Prefer this over raw coordinates.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "label": { "type": "string" },
                    "role": { "type": "string" }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "app_click_at",
            "description": "Click at x, y coordinates in app points (origin at the app window's top-left).",
            "inputSchema": {
                "type": "object",
                "properties": { "x": { "type": "number" }, "y": { "type": "number" } },
                "required": ["x", "y"],
                "additionalProperties": false
            }
        },
        {
            "name": "app_search",
            "description": "Use the app's own search state: put a query in the global search bar, open the Search page and optionally focus the search field. This is a direct in-app action; it does not use the OS mouse or keyboard.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Text to search for. Empty opens Search with an empty query." },
                    "focus": { "type": "boolean", "description": "Focus the header search field after opening Search. Default true." }
                },
                "required": ["query"],
                "additionalProperties": false
            }
        },
        {
            "name": "app_scroll",
            "description": "Scroll the app content with an in-app wheel event near x, y (default: content area centre). Positive delta_y scrolls down; direction up/down with amount also works. This never touches the OS pointer.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "delta_y": { "type": "number", "description": "Pixels to scroll. Positive scrolls down." },
                    "direction": { "type": "string", "enum": ["up", "down"] },
                    "amount": { "type": "number", "description": "Pixels for direction mode. Default 400." },
                    "x": { "type": "number" },
                    "y": { "type": "number" }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "app_type",
            "description": "Type text into the focused input field using the app's own text input event (not the OS keyboard). Optionally press Enter to submit.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string" },
                    "submit": { "type": "boolean" }
                },
                "required": ["text"],
                "additionalProperties": false
            }
        },
        {
            "name": "app_key",
            "description": "Press and release one key inside the app (for testing keyboard shortcuts), for example space, m, ?, /, g, l, or k with ctrl. This sends an app input event; it never touches the OS keyboard.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "key": { "type": "string" },
                    "modifiers": { "type": "array", "items": { "type": "string", "enum": ["shift", "ctrl", "alt"] } }
                },
                "required": ["key"],
                "additionalProperties": false
            }
        },
        {
            "name": "app_navigate",
            "description": "Open a page in the app. Pages: home, search, library, queue, discover, stats, charts, similar, podcasts, downloads, liked, now_playing, about, settings. For settings, pass section: general, desktop, account, apps, sources, files, tags, navidrome, library, users, server, developer, updates or about. Optional preview_as_user sets admin preview mode.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "page": { "type": "string" },
                    "section": { "type": "string" },
                    "preview_as_user": { "type": "boolean" }
                },
                "required": ["page"],
                "additionalProperties": false
            }
        },
        {
            "name": "app_list_text",
            "description": "List visible text with role, label and box: headings, descriptions, row labels, card titles, and the text on controls. Optional query substring and role filter (text, heading, card, row, or any control role).",
            "inputSchema": {
                "type": "object",
                "properties": { "query": { "type": "string" }, "role": { "type": "string" } },
                "additionalProperties": false
            }
        },
        {
            "name": "app_get_layout",
            "description": "Get structured layout data for the current page: cards (groups) with bounds, rows with their label/title/description boxes and controls, plus current app state.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "app_compare_elements",
            "description": "Compare the position and size of two visible elements. A selector is an element id, a label, or an object such as {\"role\":\"avatar\"}, {\"role\":\"profile_name\"}, {\"role\":\"tab\",\"label\":\"FAILED\"} or {\"id\":\"e12\"}. Returns boxes plus deltas for centres, edges, width/height, gap, same row/column and alignment flags. Also see app_layout_audit for automatic checks.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "a": {
                        "oneOf": [
                            { "type": "string" },
                            { "type": "object", "properties": { "id": { "type": "string" }, "role": { "type": "string" }, "label": { "type": "string" } } }
                        ]
                    },
                    "b": {
                        "oneOf": [
                            { "type": "string" },
                            { "type": "object", "properties": { "id": { "type": "string" }, "role": { "type": "string" }, "label": { "type": "string" } } }
                        ]
                    },
                    "role": { "type": "string" }
                },
                "required": ["a", "b"],
                "additionalProperties": false
            }
        },
        {
            "name": "app_layout_audit",
            "description": "Run automatic geometry checks on the visible page: overlapping controls, controls outside the window, controls in one row with different vertical centres, controls off a row's vertical centre, rows overflowing their card, avatars whose text block is off-centre, cover art whose text does not line up, button labels off the button's vertical centre, and text overlapping controls. Returns findings with coordinates.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        },
        {
            "name": "app_screenshot",
            "description": "Take a screenshot of the full app window and return it as a PNG image.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }
    ])
}

// ---------- screenshot encoding ----------

fn encode_png_base64(image: &ColorImage) -> Option<(String, usize, usize)> {
    let (w, h) = (image.size[0], image.size[1]);
    if w == 0 || h == 0 {
        return None;
    }
    let mut raw = Vec::with_capacity(w * h * 4);
    for c in &image.pixels {
        let [r, g, b, a] = c.to_array();
        raw.extend_from_slice(&[r, g, b, a]);
    }
    let rgba = image::RgbaImage::from_raw(w as u32, h as u32, raw)?;
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(rgba)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .ok()?;
    Some((base64(&out), w, h))
}

fn base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

// A couple of small helpers so call sites stay readable.
#[allow(dead_code)]
fn _color_roundtrip(c: Color32) -> [u8; 4] {
    c.to_array()
}
