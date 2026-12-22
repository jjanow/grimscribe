//! Colours, spacing and the small pieces every part of the window uses.

use eframe::egui::{
    self, Align, Color32, CornerRadius, DragValue, FontSelection, Margin, Response, RichText,
    Stroke, Ui, Vec2, text::LayoutJob,
};
use std::ops::RangeInclusive;
use std::time::SystemTime;

pub const ACCENT: Color32 = Color32::from_rgb(0xA8, 0x7B, 0xD9); // amethyst
const ACCENT_LIGHT: Color32 = Color32::from_rgb(0x75, 0x42, 0xB0);
pub const BUTTON: Color32 = Color32::from_rgb(0x6B, 0x3F, 0xA0);
const DISABLED: Color32 = Color32::from_gray(90);

/// The accent as text, readable on the current theme.
pub fn accent(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        ACCENT
    } else {
        ACCENT_LIGHT
    }
}

pub fn good(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(0x5F, 0xC4, 0x63)
    } else {
        Color32::from_rgb(0x1F, 0x7A, 0x2B)
    }
}

pub fn bad(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(0xF0, 0x6A, 0x6E)
    } else {
        Color32::from_rgb(0xB3, 0x20, 0x26)
    }
}

pub fn set_up(ctx: &egui::Context) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |style| {
            use egui::{FontId, TextStyle};
            style.text_styles = [
                (TextStyle::Small, FontId::proportional(12.0)),
                (TextStyle::Body, FontId::proportional(15.0)),
                (TextStyle::Button, FontId::proportional(15.0)),
                (TextStyle::Monospace, FontId::monospace(13.0)),
                (TextStyle::Heading, FontId::proportional(22.0)),
            ]
            .into();
            style.spacing.item_spacing = Vec2::new(8.0, 6.0);
            style.spacing.button_padding = Vec2::new(10.0, 5.0);
            style.spacing.interact_size.y = 26.0;
            let v = &mut style.visuals;
            let round = CornerRadius::same(6);
            for widget in [
                &mut v.widgets.noninteractive,
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                widget.corner_radius = round;
            }
            v.window_corner_radius = CornerRadius::same(10);
            v.selection.bg_fill = BUTTON;
            v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
            if theme == egui::Theme::Dark {
                v.hyperlink_color = ACCENT;
                v.panel_fill = Color32::from_rgb(0x17, 0x17, 0x1C);
                v.window_fill = Color32::from_rgb(0x1E, 0x1E, 0x26);
                v.extreme_bg_color = Color32::from_rgb(0x10, 0x10, 0x14);
                v.faint_bg_color = Color32::from_rgb(0x23, 0x23, 0x2C);
            } else {
                v.hyperlink_color = ACCENT_LIGHT;
                v.panel_fill = Color32::from_rgb(0xF3, 0xF1, 0xF5);
                v.window_fill = Color32::from_rgb(0xFB, 0xFA, 0xFC);
                v.faint_bg_color = Color32::from_rgb(0xE9, 0xE6, 0xED);
                v.extreme_bg_color = Color32::from_rgb(0xEC, 0xE9, 0xF0);
            }
        });
    }
}

pub fn card(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let fill = if ui.visuals().dark_mode {
        Color32::from_rgb(0x20, 0x20, 0x28)
    } else {
        Color32::WHITE
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, title);
            add(ui)
        });
    ui.add_space(4.0);
}

pub fn section(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).strong());
    ui.add_space(2.0);
}

/// A small, quiet explanation.
pub fn note(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).small().weak());
}

/// The last cell of a row in a grid: small texts one after another, wrapped at `right`, where the card ends. So long
/// ones never push anything out of the window. Laid out first, or the row wouldn't know how high it has to be.
pub fn last_cell(ui: &mut Ui, right: f32, texts: Vec<RichText>) -> Response {
    let mut job = LayoutJob::default();
    job.wrap.max_width = (right - ui.cursor().left()).max(70.0);
    for (n, text) in texts.into_iter().enumerate() {
        let gap = if n == 0 { "" } else { "  " };
        for part in [RichText::new(gap), text] {
            part.small()
                .append_to(&mut job, ui.style(), FontSelection::Default, Align::Center);
        }
    }
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    ui.label(galley)
}

pub fn warning(ui: &mut Ui, text: impl Into<String>) {
    let color = accent(ui);
    ui.label(RichText::new(text).small().color(color));
}

/// The button for the main action of its place.
pub fn main_button(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    let button = egui::Button::new(RichText::new(text).strong().color(Color32::WHITE))
        .fill(if enabled { BUTTON } else { DISABLED });
    ui.add_enabled(enabled, button)
}

/// A number to drag or type. What is typed ends up inside `range`; a value already outside it stays until it is
/// edited. Gives the new value when it changed. `name` is what screen readers and tests call it.
pub fn number(
    ui: &mut Ui,
    name: &str,
    value: i64,
    range: RangeInclusive<i64>,
    enabled: bool,
) -> Option<i64> {
    let mut edited = value;
    let speed = ((range.end() - range.start()) as f64 / 400.0).clamp(0.1, 50.0);
    let widget = DragValue::new(&mut edited)
        .range(range)
        .clamp_existing_to_range(false)
        .speed(speed);
    let response = ui.add_enabled(enabled, widget);
    named(ui, &response, name);
    (edited != value).then_some(edited)
}

/// Gives a widget without a text of its own a name.
pub fn named(ui: &Ui, response: &Response, name: &str) {
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
}

pub fn age(time: SystemTime) -> String {
    let secs = SystemTime::now()
        .duration_since(time)
        .map_or(0, |d| d.as_secs());
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86399 => format!("{} h ago", secs / 3600),
        86400..=172_799 => "yesterday".into(),
        _ => format!("{} days ago", secs / 86400),
    }
}
