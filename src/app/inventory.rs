//! The Inventory tab: the party's 100 item slots, and what is in the bags.

use eframe::egui::{self, RichText, TextEdit, Ui};

use super::style::{card, last_cell, main_button, named, note, number, warning};
use super::{Change, TabState};
use crate::document::Document;
use crate::gear;
use crate::items;
use crate::record::{Item, Record};
use crate::rules::{GameData, ItemType, Tables};
use crate::save::{PARTY_ITEMS, Save};

/// What is typed or chosen in this tab but not part of the save.
#[derive(Default)]
pub struct State {
    find: String,
    find_new: String,
    /// Quest items may be added and removed.
    unlocked: bool,
}

/// More new items than this aren't listed at once.
const MOST_ROWS: usize = 40;

/// Finds items by a part of their name or of what kind of thing they are.
pub struct Search(String);

impl Search {
    pub fn new(text: &str) -> Self {
        Self(text.trim().to_lowercase())
    }

    pub fn finds(&self, kind: &ItemType) -> bool {
        self.0.is_empty() || kind.name.to_lowercase().contains(&self.0)
    }
}

pub fn no_tables(ui: &mut Ui, names: &GameData) {
    let why = names
        .problem()
        .map(|p| format!(": {p}"))
        .unwrap_or_default();
    note(
        ui,
        format!("This needs the game's own item table, and it couldn't be read{why}."),
    );
}

/// What an item is and does, in a few words.
pub fn details(tables: &Tables, kind: &ItemType) -> String {
    let name = |list: &[String], n: u8| list.get(usize::from(n)).cloned().unwrap_or_default();
    let mut parts = vec![name(&tables.item_classes, kind.class)];
    if kind.damage.0 > 0 && kind.damage.1 > 0 {
        parts.push(format!("damage {}d{}", kind.damage.0, kind.damage.1));
    }
    if kind.armour != 0 {
        parts.push(format!("armour {:+}", kind.armour));
    }
    if kind.to_hit != 0 {
        parts.push(format!("to-hit {:+}", kind.to_hit));
    }
    for (list, (n, value)) in [
        (&tables.attributes, kind.attribute),
        (&tables.resistances, kind.resistance),
    ] {
        if n != 0 && value != 0 {
            parts.push(format!("{} {value:+}", name(list, n)));
        }
    }
    if let (n @ 1.., bonus @ 1..) = kind.skill_bonus
        && let Some(skill) = tables.skills.get(usize::from(n))
    {
        parts.push(format!("{} +{bonus}", skill.name));
    }
    if kind.two_handed {
        parts.push("both hands".into());
    }
    if kind.teaches != 0
        && let Some(spell) = tables.spells.get(usize::from(kind.teaches))
    {
        parts.push(format!("teaches {}", spell.name));
    }
    parts.retain(|p| !p.is_empty());
    parts.join(", ")
}

pub fn show(
    ui: &mut Ui,
    save: &Document,
    _: &Record<'_>,
    names: &GameData,
    state: &mut TabState,
    changes: &mut Vec<Change>,
) {
    let on = !save.is_read_only();
    let state = &mut state.inventory;
    let people: Vec<Record<'_>> = save.characters().map(|(_, r)| r).collect();
    let Some(save) = save.as_save() else {
        return;
    };
    card(ui, "The party's items", |ui| {
        slots(ui, save, &people, names, on, state, changes);
    });
    card(ui, "Add an item", |ui| match names.tables() {
        None => no_tables(ui, names),
        Some(tables) => new(ui, save, &people, names, tables, on, state, changes),
    });
    bags(ui, save, names);
}

fn slots(
    ui: &mut Ui,
    save: &Save,
    people: &[Record<'_>],
    names: &GameData,
    on: bool,
    state: &mut State,
    changes: &mut Vec<Change>,
) {
    let all: Vec<(usize, Item)> = (0..PARTY_ITEMS)
        .filter_map(|n| Some((n, save.party_item(n)?)))
        .filter(|(_, item)| !item.is_empty())
        .collect();
    ui.horizontal(|ui| {
        let label = ui.label("Find");
        ui.add(
            TextEdit::singleline(&mut state.find)
                .hint_text("part of an item's name")
                .desired_width(240.0),
        )
        .labelled_by(label.id);
        ui.label(format!("{} of {PARTY_ITEMS} slots used", all.len()));
        let unknown: Vec<usize> = all
            .iter()
            .filter(|(_, i)| !i.is_identified())
            .map(|(n, _)| *n)
            .collect();
        let button = egui::Button::new("Identify all");
        if ui.add_enabled(on && !unknown.is_empty(), button).clicked() {
            changes.push(Change::file(move |file, _, _| {
                let save = file.as_save_mut().map_err(|e| e.to_string())?;
                unknown.iter().try_for_each(|&n| items::identify(save, n))
            }));
        }
    });
    ui.checkbox(&mut state.unlocked, "Unlock quest items");
    if state.unlocked {
        warning(
            ui,
            "A quest that asks for an item you removed can't be finished, and one you added can make things happen too \
             early. The game takes the mark off an item once its quest is over.",
        );
    }
    let wanted = state.find.trim().to_lowercase();
    let rows: Vec<&(usize, Item)> = all
        .iter()
        .filter(|(_, i)| {
            let name = names.item_label(i.id.into()).to_lowercase();
            wanted.is_empty() || name.contains(&wanted)
        })
        .collect();
    if rows.is_empty() {
        note(ui, "Nothing here.");
        return;
    }
    let right = ui.max_rect().right();
    egui::Grid::new("party items")
        .num_columns(7)
        .striped(true)
        .spacing([10.0, 6.0])
        .show(ui, |ui| {
            for title in ["Slot", "Item", "Quantity", "Charges", "", "", "Can wear it"] {
                ui.label(RichText::new(title).small().weak());
            }
            ui.end_row();
            for &&(n, item) in &rows {
                slot(
                    ui,
                    save,
                    people,
                    names,
                    (n, item),
                    on,
                    state.unlocked,
                    right,
                    changes,
                );
            }
        });
}

/// Writes one slot again.
fn set(slot: usize, item: Item) -> Change {
    Change::file(move |file, _, _| {
        file.as_save_mut()
            .and_then(|save| save.set_party_item(slot, item))
            .map_err(|e| e.to_string())
    })
}

#[expect(clippy::too_many_arguments, reason = "one place calls it")]
fn slot(
    ui: &mut Ui,
    save: &Save,
    people: &[Record<'_>],
    names: &GameData,
    (n, item): (usize, Item),
    on: bool,
    unlocked: bool,
    right: f32,
    changes: &mut Vec<Change>,
) {
    let tables = names.tables();
    let kind = tables.and_then(|t| t.items.get(usize::from(item.id)));
    let critical = items::is_critical(save, item);
    let number_of = n + 1;
    ui.label(number_of.to_string());
    let name = ui.label(names.item_label(item.id.into()));
    if let (Some(tables), Some(kind)) = (tables, kind) {
        name.on_hover_text(details(tables, kind));
    }
    let on_here = on && (!critical || unlocked);
    let amount = |ui: &mut Ui, what: &str, value: u8, range: std::ops::RangeInclusive<u8>| {
        if range.start() == range.end() {
            ui.label(value.to_string());
            return None;
        }
        let range = i64::from(*range.start())..=i64::from(*range.end());
        let label = format!("{what} in slot {number_of}");
        number(ui, &label, value.into(), range, on_here).map(|v| v as u8)
    };
    if let Some(quantity) = amount(ui, "Quantity", item.quantity, items::quantities(kind, item)) {
        changes.push(set(n, Item { quantity, ..item }));
    }
    if let Some(charges) = amount(ui, "Charges", item.charges, items::charges(kind, item)) {
        changes.push(set(n, Item { charges, ..item }));
    }
    if item.is_identified() {
        note(ui, if critical { "quest item" } else { "" });
    } else {
        let button = ui.add_enabled(on, egui::Button::new("Identify").small());
        named(ui, &button, &format!("Identify slot {number_of}"));
        if button.clicked() {
            changes.push(Change::file(move |file, _, _| {
                items::identify(file.as_save_mut().map_err(|e| e.to_string())?, n)
            }));
        }
    }
    let remove = ui.add_enabled(on_here, egui::Button::new("Remove").small());
    named(ui, &remove, &format!("Remove slot {number_of}"));
    if remove.clicked() {
        changes.push(set(n, Item::default()));
    }
    if critical && !unlocked {
        remove.on_disabled_hover_text("A quest may need it. Unlock quest items above first.");
    }
    wearers_cell(ui, right, Vec::new(), wearers(people, kind));
    ui.end_row();
}

/// Who may wear an item, and what keeps the others. `None` if nobody can, because it isn't for wearing.
fn wearers(people: &[Record<'_>], kind: Option<&ItemType>) -> Option<(String, String)> {
    let kind = kind.filter(|k| k.slot != 0)?;
    let mut can = Vec::new();
    let mut others = Vec::new();
    for r in people {
        let why = gear::unfit(kind, r);
        if why.is_empty() {
            can.push(r.name());
        } else {
            let why: Vec<String> = why.iter().map(ToString::to_string).collect();
            others.push(format!("{}: {}", r.name(), why.join(", ")));
        }
    }
    let text = match can.len() {
        0 => "nobody".into(),
        n if n == people.len() => "everybody".into(),
        _ => can.join(", "),
    };
    Some((text, others.join("\n")))
}

/// The last cell of a row: `texts`, then who can wear it. What is missing for the others shows when the pointer is on it.
fn wearers_cell(
    ui: &mut Ui,
    right: f32,
    mut texts: Vec<RichText>,
    wearers: Option<(String, String)>,
) {
    let (text, others) = wearers.unwrap_or_default();
    texts.push(RichText::new(text));
    let cell = last_cell(ui, right, texts);
    if !others.is_empty() {
        cell.on_hover_text(format!("What keeps the others:\n{others}"));
    }
}

#[expect(clippy::too_many_arguments, reason = "one place calls it")]
fn new(
    ui: &mut Ui,
    save: &Save,
    people: &[Record<'_>],
    names: &GameData,
    tables: &Tables,
    on: bool,
    state: &mut State,
    changes: &mut Vec<Change>,
) {
    ui.horizontal(|ui| {
        let label = ui.label("Find a new one");
        ui.add(
            TextEdit::singleline(&mut state.find_new)
                .hint_text("part of an item's name")
                .desired_width(240.0),
        )
        .labelled_by(label.id);
    });
    if state.find_new.trim().is_empty() {
        note(
            ui,
            "Type a part of the name. New items are identified and full.",
        );
        return;
    }
    let search = Search::new(&state.find_new);
    let critical = |id: u16, kind: &ItemType| kind.critical || save.is_critical_item(id);
    let (open, locked): (Vec<_>, Vec<_>) = items::catalogue(tables)
        .filter(|(_, kind)| search.finds(kind))
        .partition(|(id, kind)| state.unlocked || !critical(*id, kind));
    if open.is_empty() && locked.is_empty() {
        note(ui, "The game has no such item.");
    }
    let right = ui.max_rect().right();
    egui::Grid::new("add items")
        .num_columns(3)
        .striped(true)
        .spacing([14.0, 6.0])
        .show(ui, |ui| {
            for &(id, kind) in open.iter().take(MOST_ROWS) {
                let button = main_button(ui, on, "Add");
                let name = names.item_label(id.into());
                named(ui, &button, &format!("Add {name}"));
                if button.clicked() {
                    changes.push(Change::file(move |file, _, names| {
                        let tables = names.tables().ok_or("The game's tables are missing.")?;
                        let save = file.as_save_mut().map_err(|e| e.to_string())?;
                        items::add(save, id, tables).map(|_| ())
                    }));
                }
                ui.label(name);
                let mut texts = vec![RichText::new(details(tables, kind)).weak()];
                let wearers = wearers(people, Some(kind));
                if wearers.is_some() {
                    texts.push(RichText::new("Can wear it:").weak());
                }
                wearers_cell(ui, right, texts, wearers);
                ui.end_row();
            }
        });
    if open.len() > MOST_ROWS {
        note(
            ui,
            format!("{} more. Type more of the name.", open.len() - MOST_ROWS),
        );
    }
    if !locked.is_empty() {
        note(
            ui,
            format!("Quest items left out: {}. Unlock them above.", locked.len()),
        );
    }
}

/// Bags are only shown: changing them would change the length of the file.
fn bags(ui: &mut Ui, save: &Save, names: &GameData) {
    let inside: Vec<Item> = save.container_items().filter(|i| !i.is_empty()).collect();
    if inside.is_empty() {
        return;
    }
    card(ui, "In bags", |ui| {
        note(
            ui,
            "Only shown. Take things out in the game to change them here.",
        );
        let bag_name = |item: Item| {
            if item.is_mod_page() {
                return "Extra pages of the grimoire-mods inventory".to_owned();
            }
            let bag = names.tables().and_then(|t| {
                let kinds = t.items.iter().filter(|k| items::is_real(k));
                kinds.into_iter().find(|k| k.container == item.bag())
            });
            bag.map_or_else(|| format!("Bag {}", item.bag()), |k| k.name.clone())
        };
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for item in inside {
            let mut text = names.item_label(item.id.into());
            if item.quantity > 1 {
                text += &format!(" x{}", item.quantity);
            }
            let bag = bag_name(item);
            match groups.iter_mut().find(|(name, _)| *name == bag) {
                Some((_, list)) => list.push(text),
                None => groups.push((bag, vec![text])),
            }
        }
        for (bag, list) in groups {
            ui.label(RichText::new(bag).strong());
            ui.label(list.join(", "));
        }
    });
}
