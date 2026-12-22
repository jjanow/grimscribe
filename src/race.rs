//! Changing a character's race: what the game sets once, when a character is made, set again for another race.
//!
//! Read from its code (0x4EB450 and what it calls). Not touched: attributes, because a character's have grown since,
//! and how fast conditions come and go, which depends on race and class at creation.

use crate::edit;
use crate::record::{
    FieldError, Item, LAST_BODY_PART, LAST_RESISTANCE, RECORD_SIZE, Record, RecordMut,
};
use crate::rules::Tables;

/// Starting age, highest age and old age by race, from the game's program. The unfixed game looks its first line up
/// for nearly every race, 20, 100 and 90; these are the lines meant.
const AGES: [[u16; 3]; 14] = [
    [20, 120, 70],
    [32, 250, 180],
    [40, 600, 500],
    [10, 80, 60],
    [16, 900, 800],
    [8, 70, 50],
    [13, 1300, 1200],
    [50, 2200, 2000],
    [4, 50, 40],
    [12, 90, 80],
    [9, 9900, 9000],
    [20, 12000, 10000],
    [60, 20000, 16000],
    [100, 1000, 900],
];

/// The racial skill, never shown in the game.
const RACIAL_SKILL: usize = 0;
/// A new racial skill starts between 4 and 24.
const NEW_RACIAL_SKILL: i8 = 24;

/// The record with another race, or `None` if either race isn't in the game's tables.
pub fn change(r: &Record<'_>, tables: &Tables, race: u8) -> Option<[u8; RECORD_SIZE]> {
    let old = tables
        .races
        .get(usize::from(r.race()))
        .filter(|_| r.race() != 0)?;
    let new = tables.races.get(usize::from(race)).filter(|_| race != 0)?;
    let ages = AGES.get(usize::from(race) - 1)?;
    let mut bytes = *r.bytes();
    let mut to = RecordMut::new(&mut bytes)?;
    let done = (|| -> Result<(), FieldError> {
        to.set_race(race);
        for n in 1..=LAST_RESISTANCE {
            // What a character has gained in play stays.
            let base = r.resistance(n).map_or(0, |x| x.base);
            let gained = base.saturating_sub(old.starting_resistance(n, r.class()));
            let value = new.starting_resistance(n, r.class()).saturating_add(gained);
            to.set_resistance_base(n, value.min(new.highest_resistance(n)))?;
        }
        to.set_natural_armour(new.armour as i8);
        for n in 1..=LAST_BODY_PART {
            let (chance, part) = new.body[n - 1];
            let worn = r.worn_extra(n).unwrap_or_default()[2];
            to.set_worn_extra(n, [chance, part, worn, new.armour as i8 as u8])?;
        }
        if let Some(kind) = tables.items.get(new.weapon as usize) {
            to.set_natural_weapon(crate::items::new_item(new.weapon as u16, kind));
        }
        let [starting, oldest, old_age] = *ages;
        to.set_starting_age(starting);
        to.set_oldest_age(oldest);
        to.set_old_age(old_age);
        let (spell, strength, other) = new.power.unwrap_or_default();
        to.set_power(spell);
        to.set_power_strength(strength);
        to.set_power_other(other);
        if spell == 0 {
            edit::forget_skill(&mut to, RACIAL_SKILL)
        } else {
            let base = r.skill(RACIAL_SKILL).map_or(0, |s| s.base);
            let base = if base == 0 { NEW_RACIAL_SKILL } else { base };
            edit::add_skill(&mut to, RACIAL_SKILL, 2, base)
        }
    })();
    done.ok()?;
    Some(bytes)
}

/// Worn items the character may not put on, by the rules for `race` and `sex`.
pub fn unfit_items(r: &Record<'_>, tables: &Tables, race: u8, sex: u8) -> Vec<u16> {
    crate::gear::PLACES
        .filter_map(|n| r.worn(n))
        .filter(|i: &Item| !i.is_empty())
        .filter(|i| {
            let kind = tables.items.get(usize::from(i.id));
            kind.is_some_and(|k| !k.wearable_by(race, r.class(), sex))
        })
        .map(|i| i.id)
        .collect()
}

#[cfg(test)]
mod tests;
