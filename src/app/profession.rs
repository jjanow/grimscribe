//! The Profession tab.

use eframe::egui::{self, Checkbox, RichText, Ui};

use super::style::{card, main_button, named, note, warning};
use super::{Change, TabState};
use crate::document::Document;
use crate::fields::Group;
use crate::profession::{self, Difference, Refused, Way};
use crate::record::{LAST_CRAFT, Record};
use crate::rules::{CLASSES, GameData, Tables};

/// What is typed or chosen in this tab but not part of the save.
#[derive(Default)]
pub struct State {
    way: Way,
    /// 0 until one is chosen.
    class: u8,
}

pub fn show(
    ui: &mut Ui,
    save: &Document,
    r: &Record<'_>,
    names: &GameData,
    state: &mut TabState,
    changes: &mut Vec<Change>,
) {
    let on = !save.is_read_only();
    card(ui, "Crafts", |ui| crafts(ui, r, names, on, changes));
    card(ui, "Professions held before", |ui| {
        former(ui, r, names, on, changes);
    });
    card(ui, "Change profession", |ui| {
        change(ui, r, names, &mut state.profession, on, changes);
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

fn change(
    ui: &mut Ui,
    r: &Record<'_>,
    names: &GameData,
    state: &mut State,
    on: bool,
    changes: &mut Vec<Change>,
) {
    if r.is_recruited() {
        note(
            ui,
            "Not offered for a recruited character. The game's own party menu refuses them too, and what the game does \
             with one whose profession has changed isn't known.",
        );
        return;
    }
    let Some(tables) = names.tables() else {
        note(
            ui,
            "Changing the profession needs the game's own tables, and they couldn't be read.",
        );
        return;
    };
    ui.horizontal(|ui| {
        for (way, text) in [
            (Way::Game, "As the game does it"),
            (Way::Keep, "Just change it"),
        ] {
            ui.add_enabled_ui(on, |ui| ui.radio_value(&mut state.way, way, text));
        }
    });
    let way = state.way;
    note(
        ui,
        match way {
            Way::Game => {
                "The character starts the new profession at level 1. Attributes drop to what the race starts with, or to \
                 what the profession needs. Skills, spells, hitpoints, crafts and experience stay, and skills the \
                 profession has by the old level are added. The first step of the new profession is added to the \
                 experience for the next level. Unlike the unmodded game, Destiny isn't touched."
            }
            Way::Keep => {
                "Level and attributes stay; an attribute is raised only if the profession needs more. Skills the \
                 profession has by this level are added. The old profession isn't marked as held before."
            }
        },
    );
    let result = |class| profession::change(r, tables, way, class);
    let offered: Vec<u8> = (1..=CLASSES as u8).filter(|&c| result(c).is_ok()).collect();
    if way == Way::Game {
        needs(ui, r, tables, names);
    }
    let unfit: Vec<String> = (1..=CLASSES as u8)
        .filter(|&class| result(class) == Err(Refused::OutOfReach))
        .map(|class| names.class_label(class.into()))
        .collect();
    if !unfit.is_empty() {
        note(
            ui,
            format!("Not offered: {}. {}", unfit.join(", "), Refused::OutOfReach),
        );
    }
    if offered.is_empty() {
        note(
            ui,
            "There is no profession the character can change to this way.",
        );
        return;
    }
    if !offered.contains(&state.class) {
        state.class = 0;
    }
    ui.add_enabled_ui(on, |ui| {
        let text = |class: u8| match class {
            0 => "Choose a profession".into(),
            class => names.class_label(class.into()),
        };
        let combo = egui::ComboBox::from_id_salt("new profession")
            .width(220.0)
            .selected_text(text(state.class))
            .show_ui(ui, |ui| {
                for &class in &offered {
                    ui.selectable_value(&mut state.class, class, text(class));
                }
            });
        named(ui, &combo.response, "New profession");
    });
    if let Ok(after) = result(state.class) {
        let after = Record::new(&after).expect("a record is as long as a record");
        let differences = profession::differences(r, &after);
        preview(ui, r, &after, names, &differences);
        for id in profession::unfit_items(r, tables, state.class) {
            warning(
                ui,
                format!(
                    "{} is worn, but the new profession can't put it on. It stays on; the Equipment tab takes it off, \
                     if you want to play by the rules.",
                    names.item_label(id.into())
                ),
            );
        }
        if way == Way::Keep {
            note(ui, KEPT_EXPERIENCE);
        }
        let text = format!("Change to {}", names.class_label(state.class.into()));
        if main_button(ui, on, &text).clicked() {
            state.class = 0;
            changes.push(Change::edit(move |r| profession::apply(r, &differences)));
        }
    }
}

const KEPT_EXPERIENCE: &str = "Each profession has its own experience steps, and the game never works out the next level's \
    experience again. So the steps so far are swapped for the new profession's. Experience stays, unless it would raise \
    the level at once; then it is lowered to one point below. Crafts of the new profession come with the next level-up, \
    or tick them above. Hitpoints, magic and spells don't change.";

/// What keeps the character from the professions the game would otherwise let it change to.
fn needs(ui: &mut Ui, r: &Record<'_>, tables: &Tables, names: &GameData) {
    for class in 1..=CLASSES as u8 {
        let name = names.class_label(class.into());
        match profession::change(r, tables, Way::Game, class) {
            Err(Refused::HeldBefore) => note(ui, format!("{name}: held before.")),
            Err(Refused::AttributesTooLow) => {
                let needs: Vec<String> =
                    profession::too_low(r, &tables.classes[usize::from(class)])
                        .into_iter()
                        .map(|(n, least)| {
                            let base = r.attribute(n).map_or(0, |a| a.base);
                            format!("{} {least} (has {base})", names.attribute_label(n))
                        })
                        .collect();
                note(ui, format!("{name} needs {}.", needs.join(", ")));
            }
            _ => {}
        }
    }
}

/// Every field that changes, before and after.
fn preview(
    ui: &mut Ui,
    before: &Record<'_>,
    after: &Record<'_>,
    names: &GameData,
    differences: &[Difference],
) {
    egui::Grid::new("profession preview")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            for title in ["What changes", "Now", "After"] {
                ui.label(RichText::new(title).small().weak());
            }
            ui.end_row();
            for d in differences {
                let class = |r: &Record<'_>| names.class_label(r.class().into());
                let number = d.field.number;
                let (what, old, new) = match d.field.group {
                    Group::General if d.field.part == "Class" => {
                        ("Profession".into(), class(before), class(after))
                    }
                    Group::Attributes => (
                        names.attribute_label(number),
                        d.before.to_string(),
                        d.after.to_string(),
                    ),
                    // The only thing a change does to a skill is to make it known.
                    Group::Skills => (
                        names.skill_label(number),
                        "not known".into(),
                        format!("known, at {}", after.skill(number).map_or(0, |s| s.base)),
                    ),
                    Group::FormerProfessions => (
                        format!("{} held before", names.class_label(number)),
                        "no".into(),
                        "yes".into(),
                    ),
                    _ => (
                        d.field.label(names),
                        d.before.to_string(),
                        d.after.to_string(),
                    ),
                };
                ui.label(what);
                ui.label(old);
                ui.label(new);
                ui.end_row();
            }
        });
}
