//! The Spells tab.

use eframe::egui::{self, RichText, TextEdit, Ui};

use super::style::{accent, card, main_button, note, warning};
use super::{Change, TabState};
use crate::document::Document;
use crate::record::{LAST_SPELL, Record};
use crate::rules::{Class, GameData, Spell, Tables};
use crate::spells::{self, LAST_SCHOOL, Offer};

/// What is typed or chosen in this tab but not part of the save.
#[derive(Default)]
pub struct State {
    find: String,
    only_known: bool,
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
    let state = &mut state.spells;
    let Some(tables) = names.tables() else {
        card(ui, "Known spells", |ui| {
            let known = (1..=LAST_SPELL)
                .filter(|&id| r.knows_spell(id) == Some(true))
                .count();
            ui.label(format!("The character knows {known} spells."));
            let why = names
                .problem()
                .map(|p| format!(": {p}"))
                .unwrap_or_default();
            note(
                ui,
                format!(
                    "Showing them by name, school and circle needs the game's own tables, and they couldn't be \
                     read{why}. The Advanced tab lists the spells by number."
                ),
            );
        });
        return;
    };
    let class = spells::class_of(tables, r);
    card(ui, "Casting", |ui| match class {
        Some(class) => casting(ui, r, names, tables, class),
        None => warning(
            ui,
            "The game has no class with this character's class number. The Advanced tab can change it.",
        ),
    });
    card(ui, "Known spells", |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Find");
            ui.add(
                TextEdit::singleline(&mut state.find)
                    .hint_text("part of a spell's name")
                    .desired_width(260.0),
            )
            .labelled_by(label.id);
            ui.checkbox(&mut state.only_known, "Only known spells");
        });
        note(
            ui,
            "Tick a spell to learn it, clear it to forget it. Learning a whole school is offered while nothing is \
             searched for or left out.",
        );
        let mut any = false;
        for school in 1..=LAST_SCHOOL {
            any |= school_list(ui, r, tables, class, school, state, on, changes);
        }
        if !any {
            note(ui, "No spell fits.");
        }
    });
}

/// What the character's class and level mean for spells.
fn casting(ui: &mut Ui, r: &Record<'_>, names: &GameData, tables: &Tables, class: &Class) {
    let level = r.level();
    let books: Vec<&str> = (tables.books.iter().enumerate().skip(1))
        .filter(|&(n, _)| n <= 16 && class.books >> (n - 1) & 1 != 0)
        .map(|(_, name)| name.as_str())
        .collect();
    let name = names.class_label(r.class().into());
    let circle = spells::circle(class, level);
    ui.label(if books.is_empty() {
        format!("{name}: a class without spell books.")
    } else if circle == 0 {
        let first = class.first_spell_level;
        format!("{name}, level {level}: no circle yet, the first one comes at level {first}.")
    } else {
        format!("{name}, level {level}: up to circle {circle}.")
    });
    if !books.is_empty() {
        note(
            ui,
            format!(
                "Level-ups offer spells up to the character's circle, from the class's own books: {}. Each level adds a \
                 circle.",
                books.join(", ")
            ),
        );
    }
    let skill = names.skill_label(class.casting_skill.into());
    let value = spells::casting_value(r, class);
    note(
        ui,
        format!(
            "The game lets a character cast every spell it knows, also those of a former profession or of other \
             classes' books. All are cast with the skill of the present class: {skill}, now {value}."
        ),
    );
    if value == 0 {
        warning(
            ui,
            format!(
                "Without {skill}, spells that can fizzle are all but sure to. Simple ones, such as Cure Light Wounds, still \
                 work. The Skills tab can add or raise it."
            ),
        );
    }
}

/// One school, folded up unless the character knows some of it. False if no spell fits what is searched for.
#[expect(clippy::too_many_arguments, reason = "one place calls it")]
fn school_list(
    ui: &mut Ui,
    r: &Record<'_>,
    tables: &Tables,
    class: Option<&Class>,
    school: u8,
    state: &State,
    on: bool,
    changes: &mut Vec<Change>,
) -> bool {
    let wanted = state.find.trim().to_lowercase();
    let filtered = !wanted.is_empty() || state.only_known;
    let knows = |id| r.knows_spell(id) == Some(true);
    let all: Vec<(usize, &Spell)> = spells::of_school(tables, school).collect();
    let known = all.iter().filter(|&&(id, _)| knows(id)).count();
    let circle = |s: &Spell| class.and_then(|c| s.circle_for(c));
    let mut rows: Vec<(usize, &Spell)> = (all.iter().copied())
        .filter(|&(id, s)| {
            s.name.to_lowercase().contains(&wanted) && (knows(id) || !state.only_known)
        })
        .collect();
    if rows.is_empty() {
        return false;
    }
    // Spells outside the class's books come last.
    rows.sort_by_key(|&(_, s)| (circle(s).unwrap_or(u8::MAX), &s.name));

    let name = tables.schools.get(usize::from(school));
    let name = name.map_or_else(|| format!("School {school}"), String::clone);
    let title = format!("{name}: {known} of {} known", all.len());
    egui::CollapsingHeader::new(title)
        .id_salt(("school", school, filtered))
        .default_open(filtered || known > 0)
        .show(ui, |ui| {
            if school == spells::ELDRITCH {
                let mut open = spells::is_school_open(r, school);
                let text = format!("Open {name} for this character");
                if ui.add_enabled(on, egui::Checkbox::new(&mut open, text)).changed() {
                    changes.push(Change::set(move |r| spells::open_eldritch(r, open)));
                }
                if !open {
                    warning(ui, "The game's spell window keeps this school closed, so none of it can be cast.");
                }
            }
            if !filtered {
                learn_all(ui, r, tables, class, school, &name, on, changes);
            }
            egui::Grid::new(("spells", school))
                .num_columns(5)
                .striped(true)
                .spacing([18.0, 6.0])
                .show(ui, |ui| {
                    for title in ["Spell", "Circle", "Magic per power", "Books and circles", ""] {
                        ui.label(RichText::new(title).small().weak());
                    }
                    ui.end_row();
                    for (id, s) in rows {
                        let mut known = knows(id);
                        let label = if s.name.is_empty() {
                            format!("Spell {id}")
                        } else {
                            s.name.clone()
                        };
                        if ui
                            .add_enabled(on, egui::Checkbox::new(&mut known, label))
                            .changed()
                        {
                            changes.push(Change::edit(move |r| r.set_knows_spell(id, known)));
                        }
                        ui.label(circle(s).map_or(String::new(), |c| c.to_string()));
                        ui.label(s.cost.to_string());
                        ui.label(RichText::new(books(tables, s)).small().weak());
                        remarks(ui, r, class, s);
                        ui.end_row();
                    }
                });
        });
    true
}

#[expect(clippy::too_many_arguments, reason = "one place calls it")]
fn learn_all(
    ui: &mut Ui,
    r: &Record<'_>,
    tables: &Tables,
    class: Option<&Class>,
    school: u8,
    name: &str,
    on: bool,
    changes: &mut Vec<Change>,
) {
    let Some(class) = class else {
        return;
    };
    if !spells::of_school(tables, school).any(|(_, s)| s.level_for(class).is_some()) {
        note(
            ui,
            "Level-ups never offer this class a spell of this school.",
        );
        return;
    }
    let circle = spells::circle(class, r.level());
    if circle == 0 {
        note(ui, "The character has no circle yet.");
        return;
    }
    let ids = spells::to_learn(tables, r, school);
    ui.horizontal(|ui| {
        let text = format!("Learn all of {name} up to circle {circle}");
        let button = main_button(ui, on && !ids.is_empty(), &text);
        note(
            ui,
            match ids.len() {
                0 => "Nothing left to learn there.".into(),
                1 => "1 spell to learn.".into(),
                n => format!("{n} spells to learn."),
            },
        );
        if button.clicked() {
            changes.push(Change::edit(move |r| spells::learn(r, &ids)));
        }
    });
}

fn books(tables: &Tables, spell: &Spell) -> String {
    let circles = (1..).zip(spell.circles).filter(|&(_, circle)| circle != 0);
    circles
        .map(|(n, circle): (usize, u8)| match tables.books.get(n) {
            Some(book) => format!("{book} {circle}"),
            None => format!("Book {n} {circle}"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// How the class stands to the spell, and what keeps the character from casting it.
fn remarks(ui: &mut Ui, r: &Record<'_>, class: Option<&Class>, spell: &Spell) {
    ui.horizontal(|ui| {
        match class.map(|c| spells::offer(spell, c, r.level())) {
            None | Some(Offer::Now) => {}
            Some(Offer::Later(level)) => note(ui, format!("offered from level {level}")),
            Some(Offer::OtherBooks) => note(ui, "not in the class's books"),
            Some(Offer::Never) => note(ui, "never offered at level-ups"),
        }
        if !spells::has_magic_for(r, spell) {
            let text = "costs more than the character's full magic";
            ui.label(RichText::new(text).small().color(accent(ui)));
        }
    });
}
