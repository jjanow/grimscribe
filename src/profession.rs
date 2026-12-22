//! Changing a character's profession, as the game does it or without its price.
//!
//! [`change`] works on a copy, and [`differences`] compares it with the original over all known fields. Applying a
//! change means writing exactly those differences, so what was shown is what is done.

use std::fmt;

use crate::edit;
use crate::fields::{self, Field};
use crate::record::{FieldError, LAST_SKILL, LAST_WORN, RECORD_SIZE, Record, RecordMut};
use crate::rules::{CLASSES, Class, Tables};

/// Attributes with class and race minimums. The last one, Destiny, has none and is never changed here. The game's
/// own loop goes one too far and gives it a number that means something else; that is a bug, not a rule.
const LIMITED: std::ops::RangeInclusive<usize> = 1..=10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Way {
    /// The game's rules and the game's result: back to level 1.
    #[default]
    Game,
    /// Any class, keeping the level and the attributes.
    Keep,
}

/// Why the character can't change to a class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Recruited,
    NoSuchClass,
    SameClass,
    /// The character's class can't change to that one in the game.
    NotOnList,
    HeldBefore,
    AttributesTooLow,
    /// The experience for the next level would be more than the game can count, or the save's makes no sense.
    OutOfReach,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Recruited => "A recruited character can't change profession.",
            Self::NoSuchClass => "The game has no such profession.",
            Self::SameClass => "The character has this profession already.",
            Self::NotOnList => "The game doesn't let this profession change to that one.",
            Self::HeldBefore => "The character has held this profession before.",
            Self::AttributesTooLow => "The character's attributes are too low for this profession.",
            Self::OutOfReach => {
                "The save's experience for the next level can't be converted to other steps."
            }
        })
    }
}

/// The class's attribute minimums the character is below, as attribute and minimum. Worn items don't count, as in
/// the game.
pub fn too_low(r: &Record<'_>, class: &Class) -> Vec<(usize, u8)> {
    LIMITED
        .filter_map(|n| Some((n, class.minimum(n)?)))
        .filter(|&(n, least)| r.attribute(n).is_some_and(|a| a.base < least))
        .collect()
}

/// The record after changing to `class`, or why that can't be done.
pub fn change(
    r: &Record<'_>,
    tables: &Tables,
    way: Way,
    class: u8,
) -> Result<[u8; RECORD_SIZE], Refused> {
    if r.is_recruited() {
        return Err(Refused::Recruited);
    }
    if !(1..=CLASSES).contains(&usize::from(class)) {
        return Err(Refused::NoSuchClass);
    }
    if class == r.class() {
        return Err(Refused::SameClass);
    }
    let old = tables
        .classes
        .get(usize::from(r.class()))
        .ok_or(Refused::NoSuchClass)?;
    let new = tables
        .classes
        .get(usize::from(class))
        .ok_or(Refused::NoSuchClass)?;
    let mut bytes = *r.bytes();
    let mut to = RecordMut::new(&mut bytes).expect("a record is as long as a record");
    let done = match way {
        Way::Game => {
            if !old.can_change_to(class) {
                return Err(Refused::NotOnList);
            }
            if r.former_profession(class.into()) == Some(true) {
                return Err(Refused::HeldBefore);
            }
            if !too_low(r, new).is_empty() {
                return Err(Refused::AttributesTooLow);
            }
            as_the_game(&mut to, tables, new, class)
        }
        Way::Keep => {
            let (next, experience) = kept_experience(r, old, new)?;
            to.set_next_level_experience(next);
            to.set_experience(experience);
            keeping_the_level(&mut to, tables, new, class)
        }
    };
    done.map_err(|_| Refused::NoSuchClass)?;
    Ok(bytes)
}

/// The game's routine, 0x5F5020 in 3.0.0.0-R, in its order. Everything it doesn't write stays: hitpoints and the
/// other maximums, spells, points left, crafts, worn items and experience. Left out are its Destiny bug and the
/// marks at 0x01C that tell the party panel what to draw again, which the panel clears once it has.
fn as_the_game(
    r: &mut RecordMut<'_>,
    tables: &Tables,
    new: &Class,
    class: u8,
) -> Result<(), FieldError> {
    let old = r.view().class();
    r.set_former_profession(old.into(), true)?;
    r.set_class(class);
    // Before the level is lowered, so the old level counts.
    add_skills(r, tables)?;
    r.set_level(1);
    let race = tables.races.get(usize::from(r.view().race()));
    for n in LIMITED {
        // The class minimums come after the race's, so they win.
        let most = race.map_or(u8::MAX, |race| race.minimum(n).unwrap_or(0));
        let least = new.minimum(n).unwrap_or(0);
        let base = r.view().attribute(n).map_or(0, |a| a.base);
        r.set_attribute_base(n, base.min(most).max(least))?;
    }
    r.set_monster_experience(0);
    let step = new.experience_step(1) as u32;
    let next = r.view().next_level_experience().wrapping_add(step);
    r.set_next_level_experience(next);
    Ok(())
}

fn keeping_the_level(
    r: &mut RecordMut<'_>,
    tables: &Tables,
    new: &Class,
    class: u8,
) -> Result<(), FieldError> {
    r.set_class(class);
    add_skills(r, tables)?;
    for (n, least) in too_low(&r.view(), new) {
        r.set_attribute_base(n, least)?;
    }
    Ok(())
}

/// Experience for the next level, and experience, once the levels so far are counted by the new class's steps.
///
/// The game never works the threshold out again, it only adds to it, so the old class's steps would stay in it for
/// good. Whatever else is in it, such as an earlier class change, is kept. Experience is lowered only if the game
/// would raise the level at once.
fn kept_experience(r: &Record<'_>, old: &Class, new: &Class) -> Result<(u32, u32), Refused> {
    let steps = |class| edit::steps(class, 0, r.level()).map_err(|_| Refused::OutOfReach);
    let next = i64::from(r.next_level_experience()) - steps(old)? + steps(new)?;
    let next = edit::experience(next).map_err(|_| Refused::OutOfReach)?;
    Ok((next, r.experience().min(next - 1)))
}

/// Makes the skills known that the class has by the character's level. Their base stays, normally 0.
fn add_skills(r: &mut RecordMut<'_>, tables: &Tables) -> Result<(), FieldError> {
    let (class, level) = (r.view().class(), r.view().level());
    for n in 1..=LAST_SKILL {
        let (Some(skill), Some(has)) = (tables.skills.get(n), r.view().skill(n)) else {
            continue;
        };
        if has.category == 0 && skill.unlock_level(class).is_some_and(|l| l <= level) {
            edit::add_skill(r, n, skill.category & 3, has.base)?;
        }
    }
    Ok(())
}

/// One field that a change alters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Difference {
    pub field: &'static Field,
    pub before: i64,
    pub after: i64,
}

pub fn differences(before: &Record<'_>, after: &Record<'_>) -> Vec<Difference> {
    fields::all()
        .iter()
        .map(|field| Difference {
            field,
            before: field.get(before),
            after: field.get(after),
        })
        .filter(|d| d.before != d.after)
        .collect()
}

/// Writes the differences into the record they were worked out for.
pub fn apply(r: &mut RecordMut<'_>, differences: &[Difference]) -> Result<(), FieldError> {
    differences.iter().try_for_each(|d| d.field.set(r, d.after))
}

/// Worn items, by id, that `now` can wear and `class` couldn't put on. Neither the game nor the editor takes them off.
pub fn unfit_items(now: &Record<'_>, tables: &Tables, class: u8) -> Vec<u16> {
    let fits = |id: u16, class| {
        let item = tables.items.get(usize::from(id));
        item.is_some_and(|i| i.wearable_by(now.race(), class, now.sex()))
    };
    (0..=LAST_WORN)
        .filter_map(|n| now.worn(n))
        .filter(|i| !i.is_empty() && fits(i.id, now.class()) && !fits(i.id, class))
        .map(|i| i.id)
        .collect()
}

#[cfg(test)]
mod tests;
