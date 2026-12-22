//! The Stats tab.

use eframe::egui::{self, RichText, TextEdit, Ui};

use super::style::{card, main_button, note, number, warning};
use super::{Change, TabState};
use crate::document::Document;
use crate::edit::{self, ATTRIBUTE, HIGHEST_MAXIMUM, NAME_LENGTH};
use crate::record::{HITPOINTS, LAST_ATTRIBUTE, MAGIC, Record, SPIRIT, VITALITY};
use crate::rules::GameData;

const HIGHEST_POINTS: i64 = 999;
const MOST_GOLD: i64 = 999_999_999;

pub fn show(
    ui: &mut Ui,
    save: &Document,
    r: &Record<'_>,
    names: &GameData,
    state: &mut TabState,
    changes: &mut Vec<Change>,
) {
    let on = !save.is_read_only();
    let wide = ui.available_width() > 760.0;
    ui.columns(if wide { 2 } else { 1 }, |columns| {
        let last = columns.len() - 1;
        let left = &mut columns[0];
        card(left, "Character", |ui| {
            character(ui, r, names, state, changes, on)
        });
        card(left, "Level", |ui| level(ui, r, names, state, changes, on));
        card(left, "Points left to spend", |ui| {
            points(ui, r, changes, on)
        });
        let right = &mut columns[last];
        card(right, "Attributes", |ui| {
            attributes(ui, r, names, changes, on)
        });
        card(right, "Health and magic", |ui| health(ui, r, changes, on));
        if let Some(save) = save.as_save() {
            card(right, "Party", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Gold, shared by the whole party");
                    if let Some(v) = number(ui, "Gold", save.gold().into(), 0..=MOST_GOLD, on) {
                        changes.push(Change::Gold(v as i32));
                    }
                });
            });
        }
    });
}

fn character(
    ui: &mut Ui,
    r: &Record<'_>,
    names: &GameData,
    state: &mut TabState,
    changes: &mut Vec<Change>,
    on: bool,
) {
    let sex = if r.sex() == 2 { "female" } else { "male" };
    let who = format!(
        "{} {}, {sex}",
        names.race_label(r.race().into()),
        names.class_label(r.class().into())
    );
    ui.label(who);
    if r.is_recruited() {
        note(
            ui,
            "A recruited NPC, not a character you created. Edits work the same way.",
        );
    }
    if !r.is_alive() {
        warning(
            ui,
            "This character is dead. The Health tab can revive them.",
        );
    }
    ui.horizontal(|ui| {
        let label = ui.label("Name");
        let edit = TextEdit::singleline(&mut state.name).desired_width(200.0);
        let response = ui.add_enabled(on, edit).labelled_by(label.id);
        if response.changed() {
            state.name = edit::clean_name(&state.name);
            let name = state.name.trim().to_owned();
            if !name.is_empty() {
                changes.push(Change::edit(move |r| r.set_name(&name)));
            }
        }
        if response.lost_focus() {
            state.name = r.name();
        }
    });
    if state.name.trim().is_empty() {
        warning(ui, "A character needs a name, so the last one is kept.");
    } else if state.name.len() > NAME_LENGTH {
        warning(
            ui,
            format!(
                "The game's own dialog takes {NAME_LENGTH} characters. Longer names work, but the character sheet \
                 cuts them off."
            ),
        );
    }
    ui.horizontal(|ui| {
        ui.label("Age");
        if let Some(v) = number(ui, "Age", r.age().into(), 1..=9999, on) {
            changes.push(Change::set(move |r| r.set_age(v as u16)));
        }
        if r.old_age() != 0 {
            note(ui, format!("Old age begins at {}.", r.old_age()));
        }
    });
}

fn level(
    ui: &mut Ui,
    r: &Record<'_>,
    names: &GameData,
    state: &mut TabState,
    changes: &mut Vec<Change>,
    on: bool,
) {
    ui.label(format!(
        "Level {}, {} experience, next level at {}",
        r.level(),
        r.experience(),
        r.next_level_experience()
    ));
    let tables = names.tables();
    let Some(class) = tables.and_then(|t| t.classes.get(usize::from(r.class()))) else {
        note(
            ui,
            "Changing the level needs the game's own tables, and they couldn't be read. Experience can be set in \
             the Advanced tab.",
        );
        return;
    };
    if r.experience() >= r.next_level_experience() {
        note(
            ui,
            "There is enough experience for a higher level: the game gives it right after loading.",
        );
    }
    ui.horizontal(|ui| {
        ui.label("New level");
        if let Some(v) = number(ui, "New level", state.level.into(), 1..=255, on) {
            state.level = v as u8;
        }
        let needed = edit::experience_for(r, class, state.level);
        let text = format!("Give experience for level {}", state.level);
        let button = main_button(ui, on && needed.is_ok(), &text);
        match needed {
            Ok(needed) => {
                if button
                    .on_hover_text(format!("Sets the experience to {needed}."))
                    .clicked()
                {
                    changes.push(Change::set(move |r| r.set_experience(needed)));
                }
            }
            Err(why) => {
                button.on_disabled_hover_text(why.to_string());
            }
        }
    });
    note(
        ui,
        "The game raises the levels itself, right after you load the save: it rolls hitpoints, vitality and magic, and \
         gives attributes, points, skills, crafts and spells. A dead character gains them once raised.",
    );
    ui.collapsing("Set the level number only", |ui| {
        warning(
            ui,
            "This gives nothing that comes with a level: no hitpoints, points, skills, crafts or spells, and lowering \
             the number takes none away.",
        );
        match edit::level_number(r, class, state.level) {
            Ok(change) => {
                let mut text = format!("Next level at {}", change.next);
                if change.experience != r.experience() {
                    text += &format!(
                        ", experience from {} down to {}, or the game would raise the level again",
                        r.experience(),
                        change.experience
                    );
                }
                note(ui, text + ".");
                let label = format!("Set the number to {}", state.level);
                let button = egui::Button::new(label);
                if ui.add_enabled(on && change.level != r.level(), button).clicked() {
                    changes.push(Change::set(move |r| change.write(r)));
                }
            }
            Err(why) => note(ui, why.to_string()),
        }
    });
}

fn attributes(ui: &mut Ui, r: &Record<'_>, names: &GameData, changes: &mut Vec<Change>, on: bool) {
    egui::Grid::new("attributes")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            for n in 1..=LAST_ATTRIBUTE {
                let Some(a) = r.attribute(n) else { continue };
                let name = names.attribute_label(n);
                ui.label(&name);
                let range = i64::from(*ATTRIBUTE.start())..=i64::from(*ATTRIBUTE.end());
                if let Some(v) = number(ui, &name, a.base.into(), range, on) {
                    changes.push(Change::edit(move |r| r.set_attribute_base(n, v as u8)));
                }
                if a.item_bonus == 0 {
                    ui.label("");
                } else {
                    let total = i32::from(a.base) + i32::from(a.item_bonus);
                    ui.label(
                        RichText::new(format!("{:+} from worn items = {total}", a.item_bonus))
                            .weak(),
                    );
                }
                ui.end_row();
            }
        });
    note(
        ui,
        "These are the values without items, 10 to 100. Hitpoints, vitality and magic don't follow a change here; set \
         their maximums below.",
    );
}

fn health(ui: &mut Ui, r: &Record<'_>, changes: &mut Vec<Change>, on: bool) {
    egui::Grid::new("health").num_columns(4).show(ui, |ui| {
        for (n, name) in [
            (HITPOINTS, "Hitpoints"),
            (SPIRIT, "Spirit"),
            (VITALITY, "Vitality"),
            (MAGIC, "Magic"),
        ] {
            let Some(c) = r.condition(n) else { continue };
            ui.label(name);
            let now = 0..=i64::from(c.maximum.max(0));
            if let Some(v) = number(ui, name, c.current.into(), now, on && r.is_alive()) {
                changes.push(Change::edit(move |r| r.set_condition_current(n, v as i16)));
            }
            ui.label("of");
            if n == SPIRIT {
                // No level-up or item raises it, so it has no limit of its own to offer here.
                ui.label(c.maximum.to_string());
            } else {
                let most = 1..=i64::from(HIGHEST_MAXIMUM);
                let label = format!("{name} maximum");
                if let Some(v) = number(ui, &label, c.maximum.into(), most, on) {
                    changes.push(Change::edit(move |r| {
                        r.set_condition_maximum(n, v as i16)?;
                        // Never more than the maximum; a full bar follows it up.
                        if c.current > v as i16 || c.current == c.maximum {
                            r.set_condition_current(n, v as i16)?;
                        }
                        Ok(())
                    }));
                }
            }
            ui.end_row();
        }
    });
}

fn points(ui: &mut Ui, r: &Record<'_>, changes: &mut Vec<Change>, on: bool) {
    type Set = fn(&mut crate::record::RecordMut<'_>, i16);
    let rows: [(&str, i16, Set); 4] = [
        ("Attribute points", r.bonus_points(), |r, v| {
            r.set_bonus_points(v)
        }),
        ("Martial skill points", r.martial_points(), |r, v| {
            r.set_martial_points(v)
        }),
        ("Physical skill points", r.physical_points(), |r, v| {
            r.set_physical_points(v)
        }),
        ("Mental skill points", r.mental_points(), |r, v| {
            r.set_mental_points(v)
        }),
    ];
    egui::Grid::new("points").num_columns(2).show(ui, |ui| {
        for (name, value, set) in rows {
            ui.label(name);
            if let Some(v) = number(ui, name, value.into(), 0..=HIGHEST_POINTS, on) {
                changes.push(Change::set(move |r| set(r, v as i16)));
            }
            ui.end_row();
        }
    });
    note(ui, "Spend them in the game, on the character's sheet.");
}
