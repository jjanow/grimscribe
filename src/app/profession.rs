//! The Profession tab.

use eframe::egui::{Checkbox, Ui};

use super::style::{card, named, note};
use super::{Change, TabState};
use crate::record::{LAST_CRAFT, Record};
use crate::rules::{CLASSES, GameData};
use crate::save::Save;

/// What is typed or chosen in this tab but not part of the save.
#[derive(Default)]
pub struct State {}

pub fn show(
    ui: &mut Ui,
    save: &Save,
    r: &Record<'_>,
    names: &GameData,
    _state: &mut TabState,
    changes: &mut Vec<Change>,
) {
    let on = !save.is_read_only();
    card(ui, "Crafts", |ui| crafts(ui, r, names, on, changes));
    card(ui, "Professions held before", |ui| {
        former(ui, r, names, on, changes);
    });
}

fn crafts(ui: &mut Ui, r: &Record<'_>, names: &GameData, on: bool, changes: &mut Vec<Change>) {
    ui.horizontal_wrapped(|ui| {
        for n in 0..=LAST_CRAFT {
            let mut known = r.craft(n) == Some(true);
            let name = names.craft_label(n + 1);
            if ui
                .add_enabled(on, Checkbox::new(&mut known, name))
                .changed()
            {
                changes.push(Change::edit(move |r| r.set_craft(n, known)));
            }
        }
    });
    note(
        ui,
        "What the character can do at a workbench. Crafts come with levels or from craft books. The game gives a missing \
         one back at the next level-up if the class has it by then. The first four are the workbench's own buttons, the \
         fifth helps with merging items, and for the sixth no use is known.",
    );
}

fn former(ui: &mut Ui, r: &Record<'_>, names: &GameData, on: bool, changes: &mut Vec<Change>) {
    ui.horizontal_wrapped(|ui| {
        for class in 1..=CLASSES {
            let mut held = r.former_profession(class) == Some(true);
            let name = names.class_label(class);
            let response = ui.add_enabled(on, Checkbox::new(&mut held, &name));
            named(ui, &response, &format!("Held before: {name}"));
            if response.changed() {
                changes.push(Change::edit(move |r| r.set_former_profession(class, held)));
            }
        }
    });
    note(
        ui,
        "The game doesn't let a character change back to a profession marked here.",
    );
}
