//! Edits that keep to the game's rules: its limits, what levels cost, and what a known skill looks like.

use std::fmt;
use std::ops::RangeInclusive;

use crate::record::{FieldError, LAST_SKILL, NAME_SIZE, Record, RecordMut};
use crate::rules::Class;

/// The game keeps an attribute's base within this.
pub const ATTRIBUTE: RangeInclusive<u8> = 10..=100;
/// Level-ups stop raising hitpoints, vitality and magic here.
pub const HIGHEST_MAXIMUM: i16 = 999;
/// Training and points stop here.
pub const SKILL: RangeInclusive<i8> = 0..=100;
/// What the game's own dialog takes. Longer names work, but the character sheet cuts them off.
pub const NAME_LENGTH: usize = 12;
/// The game compares experience as an unsigned number; the lower half is plenty and safe either way.
const MOST_EXPERIENCE: i64 = i32::MAX as i64;

/// `text` as the game would have it: capitals, digits, `!` and spaces, cut to what the record holds.
pub fn clean_name(text: &str) -> String {
    text.chars()
        .map(|c| c.to_ascii_uppercase())
        .filter(|c| matches!(c, 'A'..='Z' | '0'..='9' | '!' | ' '))
        .take(NAME_SIZE - 1)
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelError {
    /// The character has this level already, or a higher one.
    NotHigher,
    /// The character already has the experience for it and gains the level when the game loads the save.
    AlreadyEnough,
    /// The experience for it is more than the game can count, or the numbers in the save make no sense.
    OutOfReach,
}

impl fmt::Display for LevelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotHigher => "Choose a level above the current one.",
            Self::AlreadyEnough => "The character already has enough experience for this level.",
            Self::OutOfReach => "This level needs more experience than the game can count.",
        })
    }
}

/// What reaching the levels after `from` up to `to` adds to the experience needed for the next one.
pub(crate) fn steps(class: &Class, from: u8, to: u8) -> Result<i64, LevelError> {
    (from..to).try_fold(0, |sum, level| {
        // The game's arithmetic wraps for absurd levels; a step that isn't positive means that happened.
        let step = i64::from(class.experience_step(level + 1));
        (step > 0)
            .then_some(sum + step)
            .ok_or(LevelError::OutOfReach)
    })
}

pub(crate) fn experience(value: i64) -> Result<u32, LevelError> {
    if (1..=MOST_EXPERIENCE).contains(&value) {
        u32::try_from(value).map_err(|_| LevelError::OutOfReach)
    } else {
        Err(LevelError::OutOfReach)
    }
}

/// The least experience with which the game raises the character to exactly `level`.
///
/// The game levels a character while the experience is at or above the threshold, and each level gained moves the
/// threshold up by that level's step.
pub fn experience_for(r: &Record<'_>, class: &Class, level: u8) -> Result<u32, LevelError> {
    if level <= r.level() {
        return Err(LevelError::NotHigher);
    }
    let needed =
        experience(i64::from(r.next_level_experience()) + steps(class, r.level(), level - 1)?)?;
    if needed <= r.experience() {
        return Err(LevelError::AlreadyEnough);
    }
    Ok(needed)
}

/// The fields that change when only the level number is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelNumber {
    pub level: u8,
    /// Experience needed for the next level.
    pub next: u32,
    /// Lower than before if the character would otherwise level up again at once.
    pub experience: u32,
}

/// Works out [`LevelNumber`] without writing it. The threshold moves by the steps in between, so whatever else is
/// in it, such as a class change, stays.
pub fn level_number(r: &Record<'_>, class: &Class, level: u8) -> Result<LevelNumber, LevelError> {
    let next = i64::from(r.next_level_experience());
    let next = experience(if level >= r.level() {
        next + steps(class, r.level(), level)?
    } else {
        next - steps(class, level, r.level())?
    })?;
    Ok(LevelNumber {
        level,
        next,
        experience: r.experience().min(next - 1),
    })
}

impl LevelNumber {
    pub fn write(self, r: &mut RecordMut<'_>) {
        r.set_level(self.level);
        r.set_next_level_experience(self.next);
        r.set_experience(self.experience);
    }
}

/// Makes a skill known. `category` is the one in the game's skill table, 1 to 3.
pub fn add_skill(
    r: &mut RecordMut<'_>,
    skill: usize,
    category: u8,
    base: i8,
) -> Result<(), FieldError> {
    r.set_skill_category(skill, category)?;
    r.set_skill_base(skill, base)
}

/// Makes a skill unknown, with the zeros the game has there for one never learned. The bonus from worn items stays:
/// the game works it out itself.
pub fn forget_skill(r: &mut RecordMut<'_>, skill: usize) -> Result<(), FieldError> {
    r.set_skill_base(skill, 0)?;
    r.set_skill_other_bonus(skill, 0)?;
    r.set_skill_training(skill, 0)?;
    r.set_skill_improved(skill, false)?;
    r.set_skill_category(skill, 0)
}

/// Raises every known skill below `to`, and says how many. The hidden racial skill, number 0, isn't touched.
pub fn raise_known(r: &mut RecordMut<'_>, to: i8) -> usize {
    (1..=LAST_SKILL)
        .filter(|&n| {
            let low = |s: crate::record::Skill| s.category != 0 && s.base < to;
            r.view().skill(n).is_some_and(low) && r.set_skill_base(n, to).is_ok()
        })
        .count()
}

#[cfg(test)]
mod tests;
