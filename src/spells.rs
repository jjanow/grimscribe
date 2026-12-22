//! What the game's rules say about a character's spells.
//!
//! Casting asks only whether the spell is known: neither its books nor the class, the level or former professions
//! are looked at. The chance to fizzle, for the spells that can, comes from the casting skill of the present class.
//! Books and circles only decide what a level-up offers.

use crate::record::{FieldError, LAST_SPELL, MAGIC, Record, RecordMut};
use crate::rules::{Class, Spell, Tables};

/// Schools are numbered from 1 to this.
pub const LAST_SCHOOL: u8 = 12;
/// The school the spell window keeps closed until [`is_school_open`].
pub const ELDRITCH: u8 = 12;
const ELDRITCH_OPEN: u32 = 1 << 22;

/// The spells of a school with their numbers. Those of no school are never listed by the game.
pub fn of_school(tables: &Tables, school: u8) -> impl Iterator<Item = (usize, &Spell)> {
    let spells = tables.spells.iter().enumerate();
    spells.filter(move |&(id, s)| (1..=LAST_SPELL).contains(&id) && s.school == school)
}

/// The character's class, unless the save has a number that is none.
pub fn class_of<'a>(tables: &'a Tables, r: &Record<'_>) -> Option<&'a Class> {
    tables
        .classes
        .get(usize::from(r.class()))
        .filter(|_| r.class() != 0)
}

/// The highest circle a level-up to `level` offers this class. 0 = none yet, or a class without books.
pub fn circle(class: &Class, level: u8) -> u16 {
    if class.books == 0 {
        return 0;
    }
    (u16::from(level) + 1).saturating_sub(class.first_spell_level.into())
}

/// How a class gets a spell at level-ups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    /// The level is high enough.
    Now,
    /// From this level on.
    Later(u16),
    /// Only other classes get it.
    OtherBooks,
    /// Nobody does. Such a spell has its own spellbook, or none.
    Never,
}

pub fn offer(spell: &Spell, class: &Class, level: u8) -> Offer {
    match spell.level_for(class) {
        Some(from) if from <= level.into() => Offer::Now,
        Some(from) => Offer::Later(from),
        None if spell.learnable && spell.circles != [0; 5] => Offer::OtherBooks,
        None => Offer::Never,
    }
}

/// The unknown spells of a school that the character's class and level would be offered.
pub fn to_learn(tables: &Tables, r: &Record<'_>, school: u8) -> Vec<usize> {
    let Some(class) = class_of(tables, r) else {
        return Vec::new();
    };
    of_school(tables, school)
        .filter(|&(id, s)| {
            r.knows_spell(id) == Some(false) && offer(s, class, r.level()) == Offer::Now
        })
        .map(|(id, _)| id)
        .collect()
}

pub fn learn(r: &mut RecordMut<'_>, spells: &[usize]) -> Result<(), FieldError> {
    spells
        .iter()
        .try_for_each(|&id| r.set_knows_spell(id, true))
}

/// The value of the skill the character casts every spell with, bonuses included. 0 if it isn't known: then what
/// can fizzle always does.
pub fn casting_value(r: &Record<'_>, class: &Class) -> i32 {
    r.skill(class.casting_skill.into())
        .filter(|s| s.category != 0)
        .map_or(0, |s| {
            let sum = i32::from(s.base) + i32::from(s.item_bonus) + i32::from(s.other_bonus);
            sum.clamp(0, 200)
        })
}

/// Whether the spell window lets the character choose from this school.
pub fn is_school_open(r: &Record<'_>, school: u8) -> bool {
    school != ELDRITCH || r.flags() & ELDRITCH_OPEN != 0
}

pub fn open_eldritch(r: &mut RecordMut<'_>, open: bool) {
    let others = r.view().flags() & !ELDRITCH_OPEN;
    r.set_flags(if open { others | ELDRITCH_OPEN } else { others });
}

/// Whether full magic is enough for the lowest power.
pub fn has_magic_for(r: &Record<'_>, spell: &Spell) -> bool {
    r.condition(MAGIC)
        .is_some_and(|magic| magic.maximum >= spell.cost.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::RECORD_SIZE;
    use crate::rules::tests::game_data;

    fn spell(school: u8, circles: [u8; 5]) -> Spell {
        Spell {
            school,
            circles,
            cost: 4,
            learnable: true,
            ..Spell::default()
        }
    }

    /// Class 2 has books 1 and 4 and its first spells at level 4.
    fn tables() -> Tables {
        let mut t = game_data().tables().unwrap().clone();
        t.spells[10] = spell(3, [1, 0, 0, 0, 0]);
        t.spells[11] = spell(3, [9, 0, 0, 2, 0]);
        t.spells[12] = spell(3, [3, 0, 0, 0, 0]);
        t.spells[13] = spell(3, [0, 1, 0, 0, 0]);
        t.spells[14] = spell(3, [0; 5]);
        t.spells[15] = Spell {
            learnable: false,
            ..spell(3, [1; 5])
        };
        t.spells[16] = spell(0, [1; 5]);
        t.spells[17] = spell(4, [1; 5]);
        // Past what a record holds.
        t.spells[205] = spell(3, [1; 5]);
        t
    }

    #[test]
    fn learning_all_stops_at_the_circle_and_the_books() {
        let t = tables();
        let mut bytes = [0; RECORD_SIZE];
        let mut r = RecordMut::new(&mut bytes).unwrap();
        r.set_class(2);
        r.set_level(3);
        assert!(to_learn(&t, &r.view(), 3).is_empty());
        r.set_level(4);
        assert_eq!(to_learn(&t, &r.view(), 3), [10]);
        r.set_level(5);
        assert_eq!(to_learn(&t, &r.view(), 3), [10, 11]);
        r.set_level(255);
        assert_eq!(to_learn(&t, &r.view(), 3), [10, 11, 12]);
        r.set_knows_spell(11, true).unwrap();
        let ids = to_learn(&t, &r.view(), 3);
        assert_eq!(ids, [10, 12]);
        learn(&mut r, &ids).unwrap();
        assert!(to_learn(&t, &r.view(), 3).is_empty());
        let known: Vec<usize> = (1..=LAST_SPELL)
            .filter(|&id| r.view().knows_spell(id) == Some(true))
            .collect();
        assert_eq!(known, [10, 11, 12]);
        // Neither no class nor one that doesn't exist.
        for class in [0, 200] {
            r.set_class(class);
            assert!(to_learn(&t, &r.view(), 4).is_empty());
        }
    }

    #[test]
    fn the_circle_agrees_with_the_level_a_spell_is_offered_at() {
        let mut class = tables().classes[2].clone();
        for first in [0, 1, 4, 10] {
            class.first_spell_level = first;
            for level in 1..=40 {
                for c in 1..=42 {
                    let now = offer(&spell(3, [c, 0, 0, 0, 0]), &class, level) == Offer::Now;
                    assert_eq!(
                        now,
                        u16::from(c) <= circle(&class, level),
                        "{first} {level} {c}"
                    );
                }
            }
        }
        class.books = 0;
        assert_eq!(circle(&class, 40), 0);
    }

    #[test]
    fn offers() {
        let t = tables();
        let of = |id: usize| offer(&t.spells[id], &t.classes[2], 4);
        assert_eq!(
            [10, 11, 13, 14, 15].map(of),
            [
                Offer::Now,
                Offer::Later(5),
                Offer::OtherBooks,
                Offer::Never,
                Offer::Never
            ]
        );
        let listed: Vec<usize> = of_school(&t, 3).map(|(id, _)| id).collect();
        assert_eq!(listed, [10, 11, 12, 13, 14, 15]);
    }

    #[test]
    fn what_stands_in_the_way_of_casting() {
        let t = tables();
        let mut bytes = [0; RECORD_SIZE];
        let mut r = RecordMut::new(&mut bytes).unwrap();
        r.set_skill_base(43, 30).unwrap();
        assert_eq!(casting_value(&r.view(), &t.classes[2]), 0, "not known");
        r.set_skill_category(43, 3).unwrap();
        r.set_skill_other_bonus(43, 5).unwrap();
        assert_eq!(casting_value(&r.view(), &t.classes[2]), 35);
        r.set_skill_other_bonus(43, -50).unwrap();
        assert_eq!(casting_value(&r.view(), &t.classes[2]), 0);

        assert!(is_school_open(&r.view(), 11) && !is_school_open(&r.view(), 12));
        r.set_flags(0x81);
        open_eldritch(&mut r, true);
        assert!(is_school_open(&r.view(), 12));
        assert_eq!(r.view().flags(), 0x81 | 1 << 22);
        open_eldritch(&mut r, false);
        assert_eq!(r.view().flags(), 0x81);

        assert!(!has_magic_for(&r.view(), &t.spells[10]));
        r.set_condition_maximum(MAGIC, 4).unwrap();
        assert!(has_magic_for(&r.view(), &t.spells[10]));
    }
}
