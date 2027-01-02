//! Web-styled replacements for the Material 3 buttons and chips: same API names,
//! but the web app's sizes (40 px controls, 10 px radius) and icons.

use crate::theme::{self, web};
use crate::ui::icons::paint_icon;
use eframe::egui::{self, Color32, CornerRadius, Rect, Response, Sense, Stroke, Ui, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Primary,
    Secondary,
    Outlined,
    Text,
    Danger,
}

/// Web UiButton: `MaterialButton::filled("Play")`, `filled_tonal`, `outlined`, `text`.
pub struct WebButton {
    label: String,
    kind: Kind,
    icon: Option<String>,
    trailing_icon: Option<String>,
    trailing_color: Option<Color32>,
    color: Option<Color32>,
    full_width: bool,
}

pub fn filled(label: impl ToString) -> WebButton {
    WebButton { label: label.to_string(), kind: Kind::Primary, icon: None, trailing_icon: None, trailing_color: None, color: None, full_width: false }
}

impl WebButton {
    pub fn leading_icon(mut self, name: impl Into<String>) -> Self {
        self.icon = Some(name.into());
        self
    }
    pub fn trailing_icon(mut self, name: impl Into<String>) -> Self {
        self.trailing_icon = Some(name.into());
        self
    }
    pub fn trailing_color(mut self, color: Color32) -> Self {
        self.trailing_color = Some(color);
        self
    }
    pub fn text_color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }
}

/// Builders kept under the old names so the call sites do not change.
impl WebButton {
    pub fn filled(label: impl ToString) -> Self {
        filled(label)
    }
    pub fn filled_tonal(label: impl ToString) -> Self {
        WebButton { label: label.to_string(), kind: Kind::Secondary, icon: None, trailing_icon: None, trailing_color: None, color: None, full_width: false }
    }
    pub fn outlined(label: impl ToString) -> Self {
        WebButton { label: label.to_string(), kind: Kind::Outlined, icon: None, trailing_icon: None, trailing_color: None, color: None, full_width: false }
    }
    pub fn text(label: impl ToString) -> Self {
        WebButton { label: label.to_string(), kind: Kind::Text, icon: None, trailing_icon: None, trailing_color: None, color: None, full_width: false }
    }
    pub fn danger(label: impl ToString) -> Self {
        WebButton { label: label.to_string(), kind: Kind::Danger, icon: None, trailing_icon: None, trailing_color: None, color: None, full_width: false }
    }
}

impl egui::Widget for WebButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let enabled = ui.is_enabled();
        let (h, px, font) = match self.kind {
            Kind::Text => (34.0, 12.0, theme::medium(14.0)),
            _ => (40.0, 16.0, theme::semibold(14.0)),
        };
        let icon_size: f32 = 16.0;
        let gap = if self.icon.is_some() { 8.0 } else { 0.0 };
        let trailing = self.trailing_icon.as_deref().filter(|s| !s.is_empty());
        let trailing_gap = if trailing.is_some() { 8.0 } else { 0.0 };
        let galley = ui.painter().layout_no_wrap(self.label.clone(), font, Color32::WHITE);
        let text_w = galley.size().x;
        let content_w = if self.icon.is_some() { icon_size + gap } else { 0.0 }
            + text_w
            + if trailing.is_some() { icon_size + trailing_gap } else { 0.0 };
        let auto_w = px * 2.0 + content_w;
        let w = if self.full_width { ui.available_width().max(auto_w) } else { auto_w };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w.ceil(), h), if enabled { Sense::click() } else { Sense::hover() });
        crate::app_mcp::element(ui, "button", &self.label, rect, enabled, false);
        let hovered = enabled && resp.hovered();
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let (mut bg, mut border, mut fg) = match self.kind {
            Kind::Primary => (
                if hovered { web::accent_hi() } else { web::accent() },
                web::accent(),
                web::on_accent(),
            ),
            Kind::Secondary => (
                if hovered { web::raised() } else { web::surface2() },
                web::line3(),
                web::text(),
            ),
            Kind::Outlined => (
                if hovered { web::surface2() } else { Color32::TRANSPARENT },
                if hovered { web::line3() } else { web::line2() },
                if hovered { web::text() } else { web::text2() },
            ),
            Kind::Text => (
                if hovered { web::surface2() } else { Color32::TRANSPARENT },
                Color32::TRANSPARENT,
                if hovered { web::text() } else { web::text2() },
            ),
            Kind::Danger => (
                web::alpha(web::danger(), if hovered { 51 } else { 31 }),
                Color32::TRANSPARENT,
                web::danger(),
            ),
        };
        if let Some(c) = self.color {
            fg = c;
        }
        if !enabled {
            fg = fg.gamma_multiply(0.55);
            if bg != Color32::TRANSPARENT {
                bg = bg.gamma_multiply(0.4);
            }
            if border != Color32::TRANSPARENT {
                border = border.gamma_multiply(0.5);
            }
        }
        if matches!(self.kind, Kind::Primary) {
            ui.painter().add(egui::Shape::Rect(
                web::shadow_accent().as_shape(rect, CornerRadius::same(10)),
            ));
        }
        ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
        if border != Color32::TRANSPARENT {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(10),
                Stroke::new(1.0, border),
                egui::StrokeKind::Inside,
            );
        }
        let mut x = if self.full_width
            && trailing.is_none()
            && !matches!(self.kind, Kind::Text)
        {
            rect.center().x - content_w / 2.0
        } else {
            rect.left() + px
        };
        if self.icon.is_some() {
            let ir = Rect::from_center_size(egui::pos2(x + icon_size / 2.0, rect.center().y), Vec2::splat(icon_size));
            paint_icon(ui, ir, self.icon.as_deref().unwrap_or("music"), fg);
            x += icon_size + gap;
        }
        ui.painter().text(
            egui::pos2(x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            self.label,
            match self.kind {
                Kind::Text => theme::medium(14.0),
                _ => theme::semibold(14.0),
            },
            fg,
        );
        if let Some(name) = trailing {
            let tc = self.trailing_color.unwrap_or(fg);
            let ir = Rect::from_center_size(
                egui::pos2(rect.right() - px - icon_size / 2.0, rect.center().y),
                Vec2::splat(icon_size),
            );
            paint_icon(ui, ir, name, tc);
        }
        if enabled { resp } else { resp.with_new_rect(rect) }
    }
}

/// Web UiIconButton: 40 px square with an 18 px icon and a soft hover fill.
pub struct WebIconButton {
    icon_name: String,
    tip: String,
    color: Option<Color32>,
    size: f32,
    icon_size: f32,
}

impl WebIconButton {
    pub fn standard(name: impl Into<String>) -> Self {
        WebIconButton {
            icon_name: name.into(),
            tip: String::new(),
            color: None,
            size: 40.0,
            icon_size: 18.0,
        }
    }
    pub fn filled(name: impl Into<String>) -> Self {
        Self::standard(name)
    }
    pub fn label(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into();
        self
    }
    pub fn icon_color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
    pub fn compact(mut self) -> Self {
        self.size = 32.0;
        self.icon_size = 16.0;
        self
    }
}

impl egui::Widget for WebIconButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let enabled = ui.is_enabled();
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(self.size), if enabled { Sense::click() } else { Sense::hover() });
        let icon_label = if self.tip.is_empty() { self.icon_name.as_str() } else { self.tip.as_str() };
        crate::app_mcp::element(ui, "icon_button", icon_label, rect, enabled, false);
        let hovered = enabled && resp.hovered();
        if hovered {
            ui.painter().rect_filled(rect, CornerRadius::same(10), web::surface2());
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let color = if !enabled {
            web::faint()
        } else if let Some(c) = self.color {
            c
        } else if hovered {
            web::text()
        } else {
            web::text2()
        };
        let ir = Rect::from_center_size(rect.center(), Vec2::splat(self.icon_size));
        paint_icon(ui, ir, &self.icon_name, color);
        if self.tip.is_empty() {
            resp
        } else {
            resp.on_hover_text(self.tip)
        }
    }
}

/// Web UiChips: pill filters, 32 px high; selected is light on dark.
pub struct WebChip {
    label: String,
    selected: bool,
}

impl WebChip {
    pub fn filter(label: impl Into<String>, selected: &mut bool) -> Self {
        WebChip { label: label.into(), selected: *selected }
    }
    pub fn enabled(self, _on: bool) -> Self {
        self
    }
    pub fn leading_icon(self, _name: &str) -> Self {
        self
    }
    pub fn show(self, ui: &mut Ui) -> Response {
        let enabled = ui.is_enabled();
        let font = theme::medium(13.0);
        let galley = ui.painter().layout_no_wrap(self.label.clone(), font.clone(), Color32::WHITE);
        let w = galley.size().x + 24.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w.ceil(), 32.0), if enabled { Sense::click() } else { Sense::hover() });
        crate::app_mcp::element(ui, "chip", &self.label, rect, enabled, self.selected);
        let hovered = enabled && resp.hovered();
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let (bg, fg) = if self.selected {
            (web::text(), web::bg())
        } else if hovered {
            (web::raised(), web::text())
        } else {
            (web::surface2(), web::text2())
        };
        ui.painter().rect_filled(rect, CornerRadius::same(255), bg);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            self.label,
            font,
            if enabled { fg } else { fg.gamma_multiply(0.45) },
        );
        resp
    }
}

/// Aliases so the page code can keep the old widget names.
pub use WebButton as MaterialButton;
pub use WebChip as MaterialChip;
pub use WebIconButton as MaterialIconButton;
