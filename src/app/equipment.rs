//! The Equipment tab: what the character wears, and what else they could.

use eframe::egui::{self, RichText, Ui};

use super::inventory::{Search, details, no_tables};
use super::style::{accent, card, last_cell, main_button, named, note};
use super::{Change, TabState};
use crate::document::Document;
use crate::gear::{self, PLACES, Source};
use crate::items;
use crate::record::{Item, Record};
use crate::rules::{GameData, Tables};
use crate::save::PARTY_ITEMS;

/// What is typed or chosen in this tab but not part of the save.
#[derive(Default)]
pub struct State {
    /// The place new items are looked for, 0 for none.
    place: usize,
    find: String,
}

/// More new items than this aren't listed at once.
const MOST_ROWS: usize = 60;

pub fn show(
    ui: &mut Ui,
    save: &Document,
    r: &Record<'_>,
    names: &GameData,
    state: &mut TabState,
    changes: &mut Vec<Change>,
) {
    let on = !save.is_read_only();
    let state = &mut state.equipment;
    let tables = names.tables();
    card(ui, "Worn items", |ui| {
        worn(ui, r, names, on, state, changes);
        note(
            ui,
            if save.is_library() {
                "The Library has no party items, so what is taken off here is gone."
            } else {
                "What is taken off goes to the party's items."
            },
        );
        ui.label(format!(
            "Weight {:.1} of {} pounds, armour {:+}",
            f32::from(r.load()) / 10.0,
            gear::load_limit(r),
            total_armour(r)
        ));
    });
    let Some(tables) = tables else {
        card(ui, "Put on", |ui| no_tables(ui, names));
        return;
    };
    if state.place == 0 {
        note(ui, "Choose a place above to put something else there.");
        return;
    }
    let place = names.place_label(state.place);
    let needed = |id| save.as_save().is_some_and(|s| s.is_critical_item(id));
    if let Some(save) = save.as_save() {
        card(ui, &format!("{place}: from the party's items"), |ui| {
            let rows: Vec<(usize, Item)> = (0..PARTY_ITEMS)
                .filter_map(|n| Some((n, save.party_item(n)?)))
                .filter(|(_, i)| {
                    let kind = tables.items.get(usize::from(i.id));
                    kind.is_some_and(|k| usize::from(k.slot) == state.place)
                })
                .collect();
            if rows.is_empty() {
                note(ui, "The party has nothing for this place.");
            }
            let right = ui.max_rect().right();
            egui::Grid::new("from party")
                .num_columns(3)
                .striped(true)
                .spacing([18.0, 6.0])
                .show(ui, |ui| {
                    for (slot, item) in rows {
                        row(
                            ui,
                            r,
                            names,
                            tables,
                            item,
                            Source::Slot(slot),
                            on,
                            right,
                            changes,
                        );
                    }
                });
        });
    }
    card(ui, &format!("{place}: a new item"), |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Find");
            ui.add(
                egui::TextEdit::singleline(&mut state.find)
                    .hint_text("part of an item's name")
                    .desired_width(260.0),
            )
            .labelled_by(label.id);
        });
        let search = Search::new(&state.find);
        let fits: Vec<(u16, Item)> = items::catalogue(tables)
            .filter(|(_, k)| usize::from(k.slot) == state.place && !k.critical)
            .filter(|(id, _)| !needed(*id))
            .filter(|(_, k)| gear::unfit(k, r).is_empty() && search.finds(k))
            .map(|(id, k)| (id, items::new_item(id, k)))
            .collect();
        if fits.is_empty() {
            note(ui, "The game has nothing that fits.");
        }
        let right = ui.max_rect().right();
        egui::Grid::new("new items")
            .num_columns(3)
            .striped(true)
            .spacing([18.0, 6.0])
            .show(ui, |ui| {
                for &(_, item) in fits.iter().take(MOST_ROWS) {
                    row(
                        ui,
                        r,
                        names,
                        tables,
                        item,
                        Source::New(item),
                        on,
                        right,
                        changes,
                    );
                }
            });
        if fits.len() > MOST_ROWS {
            note(
                ui,
                format!("{} more. Type a part of the name.", fits.len() - MOST_ROWS),
            );
        }
        note(
            ui,
            "Only what this character may wear, by race, profession and sex: the game asks for nothing else, neither \
             attributes nor a level. Items needed for quests are left out.",
        );
    });
}

/// As the character's sheet adds it up, but for what spells add for a while.
fn total_armour(r: &Record<'_>) -> i32 {
    [
        r.natural_armour(),
        r.class_armour(),
        r.condition_armour(),
        r.item_armour(),
    ]
    .into_iter()
    .map(i32::from)
    .sum::<i32>()
    .clamp(-125, 125)
}

fn worn(
    ui: &mut Ui,
    r: &Record<'_>,
    names: &GameData,
    on: bool,
    state: &mut State,
    changes: &mut Vec<Change>,
) {
    let tables = names.tables();
    let right = ui.max_rect().right();
    egui::Grid::new("worn")
        .num_columns(5)
        .striped(true)
        .spacing([18.0, 6.0])
        .show(ui, |ui| {
            for n in PLACES {
                let place = names.place_label(n);
                let item = r.worn(n).unwrap_or_default();
                ui.label(&place);
                if item.is_empty() {
                    ui.label(RichText::new("nothing").weak());
                } else {
                    let mut text = names.item_label(item.id.into());
                    if item.quantity > 1 {
                        text += &format!(" x{}", item.quantity);
                    }
                    ui.label(text);
                }
                let mut open = state.place == n;
                let text = if item.is_empty() {
                    "Put on…"
                } else {
                    "Change…"
                };
                let button =
                    ui.add_enabled(on && tables.is_some(), egui::Button::selectable(open, text));
                named(ui, &button, &format!("Choose for {place}"));
                if button.clicked() {
                    open = !open;
                    state.place = if open { n } else { 0 };
                    state.find.clear();
                }
                let off = ui.add_enabled(on && !item.is_empty(), egui::Button::new("Take off"));
                named(ui, &off, &format!("Take off {place}"));
                if off.clicked() {
                    changes.push(Change::file(move |file, who, names| {
                        gear::take_off(file, who, n, names.tables())
                    }));
                }
                let mut texts = Vec::new();
                let kind = tables.and_then(|t| Some((t, t.items.get(usize::from(item.id))?)));
                if let Some((tables, kind)) = kind.filter(|_| !item.is_empty()) {
                    texts.push(RichText::new(details(tables, kind)).weak());
                    for why in gear::unfit(kind, r) {
                        let text = format!("against the rules: {why}");
                        texts.push(RichText::new(text).color(accent(ui)));
                    }
                }
                if item.curse() > 0 {
                    texts.push(RichText::new("cursed, stuck").color(accent(ui)));
                }
                last_cell(ui, right, texts);
                ui.end_row();
            }
        });
    let cursed = PLACES.filter_map(|n| r.worn(n)).any(|i| i.curse() > 0);
    if cursed {
        note(
            ui,
            "A cursed item can't be taken off in the game. Here it can, but it sticks again when somebody puts it on.",
        );
    }
}

#[expect(clippy::too_many_arguments, reason = "called twice, just above")]
fn row(
    ui: &mut Ui,
    r: &Record<'_>,
    names: &GameData,
    tables: &Tables,
    item: Item,
    source: Source,
    on: bool,
    right: f32,
    changes: &mut Vec<Change>,
) {
    let Some(kind) = tables.items.get(usize::from(item.id)) else {
        return;
    };
    let name = names.item_label(item.id.into());
    let why = gear::unfit(kind, r);
    let button = main_button(ui, on && why.is_empty(), "Put on");
    let label = match source {
        Source::Slot(slot) => format!("Put on {name} from slot {}", slot + 1),
        Source::New(_) => format!("Put on new {name}"),
    };
    named(ui, &button, &label);
    if button.clicked() {
        changes.push(Change::file(move |file, who, names| {
            let tables = names.tables().ok_or("The game's tables are missing.")?;
            gear::put_on(file, who, source, tables)
        }));
    }
    if item.quantity > 1 {
        ui.label(format!("{name} x{}", item.quantity));
    } else {
        ui.label(name);
    }
    let mut texts = vec![RichText::new(details(tables, kind)).weak()];
    if !why.is_empty() {
        let why: Vec<String> = why.iter().map(ToString::to_string).collect();
        let text = format!("can't wear it: {}", why.join(", "));
        texts.push(RichText::new(text).color(accent(ui)));
    }
    if kind.curse > 0 {
        let text = "cursed: the game won't let it be taken off";
        texts.push(RichText::new(text).color(accent(ui)));
    }
    last_cell(ui, right, texts);
    ui.end_row();
}
