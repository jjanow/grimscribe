//! The Health tab.

use eframe::egui::{self, ProgressBar, RichText, Ui};

use super::style::{bad, card, main_button, named, note, warning};
use super::{Change, TabState};
use crate::heal::{self, AILMENTS, CURSE, DISEASE, ENCUMBRANCE, LYCANTHROPY, PETRIFICATION};
use crate::record::{HITPOINTS, Item, LAST_CONDITION, LAST_WORN, MAGIC, Record, SPIRIT, VITALITY};
use crate::rules::GameData;
use crate::save::{PARTY_SIZE, Save};

const BARS: [(usize, &str); 4] = [
    (HITPOINTS, "hitpoints"),
    (SPIRIT, "spirit"),
    (VITALITY, "vitality"),
    (MAGIC, "magic"),
];

pub fn show(
    ui: &mut Ui,
    save: &Save,
    r: &Record<'_>,
    names: &GameData,
    _state: &mut TabState,
    changes: &mut Vec<Change>,
) {
    let on = !save.is_read_only();
    card(ui, "The whole party", |ui| {
        let any = (0..PARTY_SIZE)
            .filter_map(|n| save.character(n))
            .any(|r| !r.is_empty() && heal::needs_healing(&r));
        ui.horizontal(|ui| {
            if main_button(ui, on && any, "Heal everybody").clicked() {
                changes.push(Change::Party(Box::new(heal::everything)));
            }
            note(
                ui,
                if any {
                    "Revives the dead, clears all ailments and fills the bars of everyone in the party."
                } else {
                    "Everyone in the party is well."
                },
            );
        });
    });
    if !r.is_alive() {
        card(ui, "Dead", |ui| dead(ui, r, on, changes));
    }
    card(ui, "Bars", |ui| bars(ui, r, on, changes));
    card(ui, "Ailments", |ui| ailments(ui, r, names, on, changes));
    others(ui, r, names);
}

fn dead(ui: &mut Ui, r: &Record<'_>, on: bool, changes: &mut Vec<Change>) {
    let days = match r.days_dead() {
        0 => "Died less than a day ago.".into(),
        1 => "Dead for 1 day.".into(),
        n => format!("Dead for {n} days."),
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(days).color(bad(ui)));
        if main_button(ui, on, "Revive").clicked() {
            changes.push(Change::edit(heal::revive));
        }
    });
    note(
        ui,
        "Alive again with full hitpoints, however long it has been. Being raised in the game costs 10 Constitution and \
         adds a life to the character's sheet; here it costs nothing. Death has already taken away Curse, Poison, \
         Disease, Blindness, Paralysis, Petrification and Lycanthropy.",
    );
}

fn bars(ui: &mut Ui, r: &Record<'_>, on: bool, changes: &mut Vec<Change>) {
    let on = on && r.is_alive();
    let mut any = false;
    egui::Grid::new("bars")
        .num_columns(3)
        .spacing([18.0, 6.0])
        .show(ui, |ui| {
            for (n, name) in BARS {
                let Some(c) = r.condition(n) else { continue };
                let low = c.current < c.maximum;
                any |= low;
                ui.label(name);
                let part = if c.maximum > 0 {
                    f32::from(c.current) / f32::from(c.maximum)
                } else {
                    0.0
                };
                let bar = ProgressBar::new(part.clamp(0.0, 1.0))
                    .desired_width(260.0)
                    .text(format!("{} of {}", c.current, c.maximum));
                let bar = ui.add(bar);
                named(ui, &bar, &format!("Bar of {name}"));
                let fill = ui.add_enabled(on && low, egui::Button::new("Fill").small());
                named(ui, &fill, &format!("Fill {name}"));
                if fill.clicked() {
                    changes.push(Change::edit(move |r| heal::fill(r, n)));
                }
                ui.end_row();
            }
        });
    ui.horizontal(|ui| {
        if main_button(ui, on && any, "Fill all bars").clicked() {
            changes.push(Change::edit(heal::fill_all));
        }
        note(
            ui,
            if r.is_alive() {
                "The Stats tab sets them to any number, and their maximums."
            } else {
                "Revive the character first."
            },
        );
    });
}

fn ailments(ui: &mut Ui, r: &Record<'_>, names: &GameData, on: bool, changes: &mut Vec<Change>) {
    let active: Vec<usize> = AILMENTS.into_iter().filter(|&n| heal::has(r, n)).collect();
    if active.is_empty() {
        note(ui, "None.");
    } else {
        egui::Grid::new("ailments")
            .num_columns(4)
            .striped(true)
            .spacing([18.0, 6.0])
            .show(ui, |ui| {
                for &n in &active {
                    ailment(ui, r, names, n, on, changes);
                }
            });
        if main_button(ui, on, "Clear all ailments").clicked() {
            changes.push(Change::edit(heal::clear_all));
        }
    }
    if heal::is_in_beast_form(r) {
        warning(
            ui,
            "In beast form. As in the game, a cure doesn't end it at once: the character changes back at 4 in the \
             morning.",
        );
    }
    if heal::has(r, CURSE) || (0..=LAST_WORN).any(|n| r.worn(n).is_some_and(is_stuck)) {
        note(
            ui,
            "Clearing Curse doesn't loosen a cursed item: it stays stuck to the character, but doesn't bring the \
             ailment back either.",
        );
    }
}

/// The game copies an item's curse level into these bits when it is put on.
fn is_stuck(item: Item) -> bool {
    !item.is_empty() && item.flags >> 20 & 7 != 0
}

fn ailment(
    ui: &mut Ui,
    r: &Record<'_>,
    names: &GameData,
    n: usize,
    on: bool,
    changes: &mut Vec<Change>,
) {
    let name = names.condition_label(n);
    ui.label(&name);
    if let Some(c) = r.condition(n) {
        ui.label(RichText::new(format!("{} of {}", c.current, c.maximum)).weak());
    }
    let clear = ui.add_enabled(on, egui::Button::new("Clear").small());
    named(ui, &clear, &format!("Clear {name}"));
    if clear.clicked() {
        changes.push(Change::edit(move |r| heal::clear(r, n)));
    }
    note(
        ui,
        match n {
            CURSE => "Doesn't wear off, and can cause Disease.",
            DISEASE if heal::has(r, CURSE) => {
                "Doesn't wear off. Clear the Curse too, or it can bring this back."
            }
            DISEASE => "Doesn't wear off, and can cause other ailments.",
            PETRIFICATION | LYCANTHROPY => "Never wears off.",
            _ => "",
        },
    );
    ui.end_row();
}

/// Conditions that aren't ailments are only listed.
fn others(ui: &mut Ui, r: &Record<'_>, names: &GameData) {
    let active: Vec<String> = (ENCUMBRANCE..=LAST_CONDITION)
        .filter(|n| !AILMENTS.contains(n) && heal::has(r, *n))
        .map(|n| names.condition_label(n))
        .collect();
    if !active.is_empty() {
        card(ui, "Other conditions", |ui| {
            ui.label(active.join(", "));
            note(
                ui,
                "Not ailments, so healing leaves them alone: the load decides about encumbrance, and the others are \
                 spells at work. While one of them lasts, what a cleared ailment did to attributes, resistances and \
                 armour goes away only after a little time in the game.",
            );
        });
    }
}
