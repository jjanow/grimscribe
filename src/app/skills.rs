//! The Skills tab.

use eframe::egui::{self, RichText, Ui};

use super::style::{accent, card, main_button, named, note, number};
use super::{Change, TabState};
use crate::document::Document;
use crate::edit::{self, SKILL};
use crate::record::{LAST_SKILL, Record};
use crate::rules::{GameData, Skill, Tables};

const CATEGORIES: [&str; 4] = ["", "Martial", "Physical", "Mental"];

pub fn show(
    ui: &mut Ui,
    save: &Document,
    r: &Record<'_>,
    names: &GameData,
    state: &mut TabState,
    changes: &mut Vec<Change>,
) {
    let on = !save.is_read_only();
    card(ui, "Known skills", |ui| {
        ui.horizontal(|ui| {
            ui.label("Raise all known skills to");
            if let Some(v) = number(ui, "Raise to", state.raise_to.into(), skill_range(), on) {
                state.raise_to = v as i8;
            }
            let to = state.raise_to;
            let any = (1..=LAST_SKILL)
                .filter_map(|n| r.skill(n))
                .any(|s| s.category != 0 && s.base < to);
            if main_button(ui, on && any, "Raise").clicked() {
                changes.push(Change::set(move |r| {
                    edit::raise_known(r, to);
                }));
            }
            note(ui, "Skills that are higher already stay as they are.");
        });
        ui.add_space(4.0);
        egui::Grid::new("skills")
            .num_columns(5)
            .striped(true)
            .spacing([18.0, 6.0])
            .show(ui, |ui| {
                for title in ["Skill", "Base", "With bonuses", "Category", ""] {
                    ui.label(RichText::new(title).small().weak());
                }
                ui.end_row();
                for n in by_name(names) {
                    row(ui, r, names, n, on, changes);
                }
            });
        note(
            ui,
            "The game works out the bonus from worn items by itself. A skill marked \"points only\" doesn't get better \
             through use for this class; only points from level-ups raise it.",
        );
    });
    card(ui, "Add a skill", |ui| {
        add(ui, r, names, state, on, changes)
    });
}

fn skill_range() -> std::ops::RangeInclusive<i64> {
    i64::from(*SKILL.start())..=i64::from(*SKILL.end())
}

/// Skill numbers in the order of their names. The hidden racial skill, number 0, is left to the Advanced tab.
fn by_name(names: &GameData) -> Vec<usize> {
    let mut all: Vec<usize> = (1..=LAST_SKILL).collect();
    if names.tables().is_some() {
        all.sort_by_key(|&n| names.skill_label(n));
    }
    all
}

fn row(
    ui: &mut Ui,
    r: &Record<'_>,
    names: &GameData,
    n: usize,
    on: bool,
    changes: &mut Vec<Change>,
) {
    let Some(s) = r.skill(n).filter(|s| s.category != 0) else {
        return;
    };
    let name = names.skill_label(n);
    ui.label(&name);
    if let Some(v) = number(ui, &name, s.base.into(), skill_range(), on) {
        changes.push(Change::edit(move |r| r.set_skill_base(n, v as i8)));
    }
    let bonus = i32::from(s.item_bonus) + i32::from(s.other_bonus);
    if bonus == 0 {
        ui.label("");
    } else {
        // The game's own sum and limits.
        let total = (i32::from(s.base) + bonus).clamp(0, 200);
        ui.label(RichText::new(format!("{bonus:+} = {total}")).weak());
    }
    let table = names.tables().and_then(|t| t.skills.get(n));
    ui.horizontal(|ui| {
        ui.label(CATEGORIES[usize::from(s.category & 3)]);
        if table.is_some_and(|t| !t.trains(r.class())) {
            ui.label(RichText::new("points only").small().color(accent(ui)));
        }
    });
    let returns = table.and_then(|t| t.unlock_level(r.class()));
    let forget = ui
        .add_enabled(on, egui::Button::new("Forget").small())
        .on_hover_text(match returns {
            Some(level) => format!(
                "The class gets this skill at level {level}, so it comes back, at 0, with the next level-up from there \
                 on."
            ),
            None => "The character won't know the skill any more.".into(),
        });
    named(ui, &forget, &format!("Forget {name}"));
    if forget.clicked() {
        changes.push(Change::edit(move |r| edit::forget_skill(r, n)));
    }
    ui.end_row();
}

fn add(
    ui: &mut Ui,
    r: &Record<'_>,
    names: &GameData,
    state: &mut TabState,
    on: bool,
    changes: &mut Vec<Change>,
) {
    let Some(tables) = names.tables() else {
        note(
            ui,
            "Adding a skill needs the game's own tables, and they couldn't be read.",
        );
        return;
    };
    let unknown: Vec<usize> = by_name(names)
        .into_iter()
        .filter(|&n| r.skill(n).is_some_and(|s| s.category == 0))
        .collect();
    if unknown.is_empty() {
        note(ui, "The character knows every skill.");
        return;
    }
    if !unknown.contains(&state.new_skill) {
        state.new_skill = unknown[0];
    }
    ui.horizontal(|ui| {
        let text = |n: usize| describe(tables, n, r.class());
        let combo = egui::ComboBox::from_id_salt("new skill")
            .width(330.0)
            .selected_text(text(state.new_skill))
            .show_ui(ui, |ui| {
                for &n in &unknown {
                    ui.selectable_value(&mut state.new_skill, n, text(n));
                }
            });
        named(ui, &combo.response, "Skill to add");
        ui.label("at");
        if let Some(v) = number(
            ui,
            "New skill base",
            state.new_base.into(),
            skill_range(),
            on,
        ) {
            state.new_base = v as i8;
        }
        let (n, base) = (state.new_skill, state.new_base);
        let category = tables.skills.get(n).map_or(0, |s| s.category);
        if main_button(ui, on && (1..=3).contains(&category), "Add skill").clicked() {
            changes.push(Change::edit(move |r| edit::add_skill(r, n, category, base)));
        }
    });
}

/// The skill's name and how this class stands to it. A casting skill the class never gets by itself (the
/// Warrior's) is described like any other it doesn't get.
fn describe(tables: &Tables, n: usize, class: u8) -> String {
    let Some(skill) = tables.skills.get(n) else {
        return format!("Skill {n}");
    };
    let gets = |s: &Skill| match s.unlock_level(class) {
        Some(level) => format!("class gets it at level {level}"),
        None => "not a skill of this class".into(),
    };
    let trains = if skill.trains(class) {
        ""
    } else {
        ", points only"
    };
    format!("{} ({}{trains})", skill.name, gets(skill))
}
