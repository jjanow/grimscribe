//! The Advanced tab: every decoded number of the record, and the rest as hex.

use eframe::egui::{self, DragValue, RichText, TextEdit, Ui};

use super::style::{accent, card, named, note, warning};
use super::{Change, TabState};
use crate::document::Document;
use crate::fields::{self, Field, Group};
use crate::record::Record;
use crate::rules::GameData;

pub fn show(
    ui: &mut Ui,
    save: &Document,
    r: &Record<'_>,
    names: &GameData,
    state: &mut TabState,
    changes: &mut Vec<Change>,
) {
    let on = !save.is_read_only();
    card(ui, "Every field of the character", |ui| {
        warning(
            ui,
            "Any number that fits is taken here, whether or not the game can live with it. Save under another slot in \
             the game first if you want to experiment. Fields marked [?] are not understood.",
        );
        ui.horizontal(|ui| {
            let label = ui.label("Find");
            ui.add(
                TextEdit::singleline(&mut state.find)
                    .hint_text("a name, or an offset such as 0x404")
                    .desired_width(260.0),
            )
            .labelled_by(label.id);
        });
    });
    let wanted = state.find.trim().to_lowercase();
    for (group, title) in Group::ALL {
        let rows: Vec<(&Field, String)> = fields::all()
            .iter()
            .filter(|f| f.group == group)
            .map(|f| (f, label(f, names)))
            .filter(|(f, text)| wanted.is_empty() || matches(f, text, &wanted))
            .collect();
        if rows.is_empty() {
            continue;
        }
        egui::CollapsingHeader::new(format!("{title} ({})", rows.len()))
            .id_salt((title, wanted.is_empty()))
            .default_open(!wanted.is_empty())
            .show(ui, |ui| {
                egui::Grid::new(title)
                    .num_columns(3)
                    .striped(true)
                    .show(ui, |ui| {
                        for (field, text) in rows {
                            row(ui, r, field, &text, on, changes);
                        }
                    });
            });
    }
    if wanted.is_empty() {
        ui.collapsing("Undecoded bytes", |ui| {
            note(ui, "Shown only. The editor never changes them.");
            for &(start, length) in fields::undecoded() {
                for at in (start..start + length).step_by(16) {
                    let end = (at + 16).min(start + length);
                    let hex: Vec<String> = r.bytes()[at..end]
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect();
                    ui.monospace(format!("0x{at:03X}  {}", hex.join(" ")));
                }
            }
        });
    }
}

fn label(field: &Field, names: &GameData) -> String {
    let mark = if field.known { "" } else { " [?]" };
    field.label(names) + mark
}

fn offset(field: &Field) -> String {
    format!("0x{:03X}", field.offset)
}

fn matches(field: &Field, text: &str, wanted: &str) -> bool {
    text.to_lowercase().contains(wanted) || offset(field).to_lowercase() == wanted
}

fn row(
    ui: &mut Ui,
    r: &Record<'_>,
    field: &'static Field,
    text: &str,
    on: bool,
    changes: &mut Vec<Change>,
) {
    ui.label(RichText::new(offset(field)).monospace().weak());
    if field.known {
        ui.label(text);
    } else {
        ui.label(RichText::new(text).color(accent(ui)));
    }
    let value = field.get(r);
    let mut edited = value;
    let response = if field.is_switch() {
        let mut set = value != 0;
        let response = ui.add_enabled(on, egui::Checkbox::without_text(&mut set));
        edited = set.into();
        response
    } else {
        // No range here: what doesn't fit is refused with a message, not turned into something else.
        let range = field.range();
        ui.add_enabled(on, DragValue::new(&mut edited).speed(0.2))
            .on_hover_text(format!("{} to {}", range.start(), range.end()))
    };
    named(ui, &response, text);
    if edited != value {
        let (range, text) = (field.range(), text.to_owned());
        if range.contains(&edited) {
            changes.push(Change::edit(move |r| field.set(r, edited)));
        } else {
            changes.push(Change::Refused(format!(
                "{text}: {edited} doesn't fit. The field takes {} to {}.",
                range.start(),
                range.end()
            )));
        }
    }
    ui.end_row();
}
