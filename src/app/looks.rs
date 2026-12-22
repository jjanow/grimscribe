//! The Appearance tab: portrait, race and sex.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use eframe::egui::{self, ColorImage, RichText, TextureHandle, TextureOptions, Ui, Vec2};

use super::inventory::no_tables;
use super::style::{accent, card, main_button, named, note, warning};
use super::{Change, TabState};
use crate::document::Document;
use crate::portraits::{Picture, SIZE, STOCK};
use crate::race;
use crate::record::Record;
use crate::rules::{GameData, RACES, Tables};

const MALE: u8 = 1;
const FEMALE: u8 = 2;

/// Which set of pictures, and the number in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Face {
    Character { sex: u8, number: u8 },
    Npc(u8),
}

/// What is chosen in this tab but not part of the save, and the pictures already handed to the graphics card.
#[derive(Default)]
pub struct State {
    /// 0 until one is chosen.
    race: u8,
    textures: HashMap<Face, TextureHandle>,
}

impl State {
    /// A choice is for one character only.
    pub fn forget_choice(&mut self) {
        self.race = 0;
    }

    #[cfg(test)]
    pub fn choose_race(&mut self, race: u8) {
        self.race = race;
    }

    fn texture(&mut self, ui: &Ui, names: &GameData, face: Face) -> Option<&mut TextureHandle> {
        match self.textures.entry(face) {
            Entry::Occupied(old) => Some(old.into_mut()),
            Entry::Vacant(new) => {
                let picture = match face {
                    Face::Character { sex, number } => names.portraits().picture(sex, number),
                    Face::Npc(number) => names.portraits().npc_picture(number),
                }?;
                let options = TextureOptions::LINEAR;
                Some(new.insert(ui.ctx().load_texture("portrait", image(picture), options)))
            }
        }
    }
}

fn image(picture: &Picture) -> ColorImage {
    ColorImage::from_rgb([SIZE, SIZE], picture.as_flattened())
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
    let state = &mut state.looks;
    card(ui, "Portrait", |ui| {
        portrait(ui, r, names, on, state, changes);
    });
    if r.is_recruited() || r.npc_number() != 0 {
        note(
            ui,
            "Race and sex of a recruited character can't be changed here: the game brings its own numbers for them.",
        );
        return;
    }
    card(ui, "Sex", |ui| sex(ui, r, names, on, changes));
    card(ui, "Race", |ui| match names.tables() {
        None => no_tables(ui, names),
        Some(tables) => change_race(ui, r, names, tables, on, state, changes),
    });
}

fn portrait(
    ui: &mut Ui,
    r: &Record<'_>,
    names: &GameData,
    on: bool,
    state: &mut State,
    changes: &mut Vec<Change>,
) {
    let npc = r.is_recruited() || r.npc_number() != 0;
    let now = if npc {
        Face::Npc(r.portrait())
    } else {
        Face::Character {
            sex: r.sex(),
            number: r.portrait(),
        }
    };
    ui.horizontal(|ui| {
        match state.texture(ui, names, now) {
            Some(texture) => {
                ui.image((texture.id(), Vec2::splat(2.0 * SIZE as f32)));
            }
            None => note(ui, "The picture of this number can't be shown."),
        }
        ui.vertical(|ui| {
            ui.label(format!("Portrait number {}", r.portrait()));
            if npc {
                note(
                    ui,
                    "A recruited character keeps the face the story gave them.",
                );
            }
        });
    });
    if npc {
        return;
    }
    let sex = r.sex();
    let stock: Vec<(u8, String)> = (1..=STOCK)
        .filter(|&n| names.portraits().picture(sex, n).is_some())
        .map(|n| (n, format!("Portrait {n}")))
        .collect();
    if stock.is_empty() {
        note(
            ui,
            "The pictures come from the game's own files, and those couldn't be read. The Advanced tab can set the number.",
        );
    }
    pictures(ui, names, sex, r.portrait(), &stock, on, state, changes);
    let custom: Vec<(u8, String)> = names
        .portraits()
        .custom()
        .map(|(n, file)| (n, format!("Portrait {n}: {file}")))
        .collect();
    if !custom.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new("Your own, from the portraits mod").strong());
        pictures(ui, names, sex, r.portrait(), &custom, on, state, changes);
        note(
            ui,
            "Without the mod the game shows one of its own pictures instead.",
        );
    }
}

#[expect(clippy::too_many_arguments, reason = "called twice, just above")]
fn pictures(
    ui: &mut Ui,
    names: &GameData,
    sex: u8,
    now: u8,
    list: &[(u8, String)],
    on: bool,
    state: &mut State,
    changes: &mut Vec<Change>,
) {
    ui.horizontal_wrapped(|ui| {
        for (number, label) in list {
            let number = *number;
            let Some(texture) = state.texture(ui, names, Face::Character { sex, number }) else {
                continue;
            };
            let picture = egui::Image::new((texture.id(), Vec2::splat(SIZE as f32)));
            let button = ui.add_enabled(on, egui::Button::image(picture).selected(number == now));
            named(ui, &button, label);
            if button.on_hover_text(label).clicked() {
                changes.push(Change::set(move |r| r.set_portrait(number)));
            }
        }
    });
}

fn sex(ui: &mut Ui, r: &Record<'_>, names: &GameData, on: bool, changes: &mut Vec<Change>) {
    ui.horizontal(|ui| {
        for (value, name) in [(MALE, "Male"), (FEMALE, "Female")] {
            let button = egui::RadioButton::new(r.sex() == value, name);
            if ui.add_enabled(on, button).clicked() && r.sex() != value {
                changes.push(Change::set(move |r| r.set_sex(value)));
            }
        }
    });
    note(
        ui,
        "Decides the set of portraits and a few items only women can wear. A new woman starts with a quarter less \
         strength and a fifth more fellowship than a man; attributes don't change here.",
    );
    if let Some(tables) = names.tables() {
        misfits(ui, r, names, tables, r.race(), r.sex());
    }
}

fn misfits(ui: &mut Ui, r: &Record<'_>, names: &GameData, tables: &Tables, race: u8, sex: u8) {
    let items: Vec<String> = race::unfit_items(r, tables, race, sex)
        .into_iter()
        .map(|id| names.item_label(id.into()))
        .collect();
    if !items.is_empty() {
        warning(
            ui,
            format!(
                "Worn against the rules: {}. The game leaves such items on; the Equipment tab takes them off.",
                items.join(", ")
            ),
        );
    }
}

fn change_race(
    ui: &mut Ui,
    r: &Record<'_>,
    names: &GameData,
    tables: &Tables,
    on: bool,
    state: &mut State,
    changes: &mut Vec<Change>,
) {
    ui.label(format!("Now {}.", names.race_label(r.race().into())));
    ui.add_enabled_ui(on, |ui| {
        let text = |race: u8| match race {
            0 => "Choose a race".into(),
            race => names.race_label(race.into()),
        };
        let combo = egui::ComboBox::from_id_salt("new race")
            .width(220.0)
            .selected_text(text(state.race))
            .show_ui(ui, |ui| {
                for race in (1..=RACES as u8).filter(|&race| race != r.race()) {
                    ui.selectable_value(&mut state.race, race, text(race));
                }
            });
        named(ui, &combo.response, "New race");
    });
    note(
        ui,
        "Changes what the game gives a race once, at creation: resistances (what was gained since stays), natural armour \
         and weapon, the racial power, and old age. Attributes stay, and a level-up raises those below the new race's \
         start. How fast the character heals stays too.",
    );
    if state.race == 0 {
        return;
    }
    let race = state.race;
    let Some(after) = race::change(r, tables, race) else {
        warning(ui, "The game's tables don't have this character's race.");
        return;
    };
    let after_record = Record::new(&after).expect("a record is as long as a record");
    egui::Grid::new("race preview")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            for title in ["What changes", "Now", "After"] {
                ui.label(RichText::new(title).small().weak());
            }
            ui.end_row();
            for (what, before, after) in differences(r, &after_record, names) {
                if before != after {
                    ui.label(what);
                    ui.label(before);
                    ui.label(RichText::new(after).color(accent(ui)));
                    ui.end_row();
                }
            }
        });
    misfits(ui, r, names, tables, race, r.sex());
    let text = format!("Change to {}", names.race_label(race.into()));
    if main_button(ui, on, &text).clicked() {
        state.race = 0;
        changes.push(Change::set(move |r| r.replace(&after)));
    }
}

fn differences(
    before: &Record<'_>,
    after: &Record<'_>,
    names: &GameData,
) -> Vec<(String, String, String)> {
    let mut rows = Vec::new();
    let mut add = |what: String, value: &dyn Fn(&Record<'_>) -> String| {
        rows.push((what, value(before), value(after)));
    };
    add("Race".into(), &|r| names.race_label(r.race().into()));
    for n in 1..=crate::record::LAST_RESISTANCE {
        add(format!("Resistance: {}", names.resistance_label(n)), &|r| {
            r.resistance(n).map_or(0, |x| x.base).to_string()
        });
    }
    add("Natural armour".into(), &|r| r.natural_armour().to_string());
    add("Natural weapon".into(), &|r| {
        names.item_label(r.natural_weapon().id.into())
    });
    add("Racial power".into(), &|r| match r.power() {
        0 => "none".into(),
        spell => names.spell_label(spell.into()),
    });
    add("Old age".into(), &|r| r.old_age().to_string());
    rows
}
