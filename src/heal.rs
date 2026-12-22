//! Filling the bars, curing ailments and raising the dead, with the bytes the game itself changes.
//!
//! What the game does when a condition is cured, when somebody dies and when somebody is raised was read from its
//! code; the comments say what.

use crate::record::{
    FieldError, HITPOINTS, LAST_ATTRIBUTE, LAST_CONDITION, MAGIC, Record, RecordMut,
};

pub const SLEEP: usize = 8;
pub const CURSE: usize = 16;
pub const POISON: usize = 17;
pub const DISEASE: usize = 19;
pub const PETRIFICATION: usize = 21;
pub const LYCANTHROPY: usize = 24;
pub const ENCUMBRANCE: usize = 5;

/// The conditions a healer would cure: Beholden, Unconscious, Sleep, Silence, Fear, Confusion, Irritation, Berserk,
/// Nausea, Blindness, Curse, Poison, Charm, Disease, Insanity, Petrification, Paralysis and Lycanthropy.
///
/// Not among them: Encumbrance, which follows the load, and Blink, Invisibility, Protection, Morphed, the two shields
/// and the Fizzle Field, which are spells at work.
pub const AILMENTS: [usize; 18] = [
    6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 24,
];

const BEAST_FORM: u32 = 1 << 11;

/// Numbers the game sums up from the active conditions, all 0 when there are none: armour and to-hit, and a percent
/// in each attribute and in each of the 17 resistances.
const ARMOUR: usize = 0x039;
const TO_HIT: usize = 0x03E;
const ATTRIBUTE_PERCENT: usize = 0x197;
const RESISTANCE_PERCENT: usize = 0x1C8;
const LAST_RESISTANCE: usize = 16;

/// Whether the character has this condition now. Like the game, anything but 0 counts.
pub fn has(r: &Record<'_>, n: usize) -> bool {
    r.condition(n).is_some_and(|c| c.current != 0)
}

/// Somebody with Lycanthropy, changed for the night. The game changes them back in the morning, cured or not.
pub fn is_in_beast_form(r: &Record<'_>) -> bool {
    r.flags() & BEAST_FORM != 0
}

/// Raises one bar to its maximum. The dead stay as they are: hitpoints alone don't make them live.
pub fn fill(r: &mut RecordMut<'_>, bar: usize) -> Result<(), FieldError> {
    let c = r.view().condition(bar).ok_or(FieldError::NoSuchNumber)?;
    if r.view().is_alive() && c.current < c.maximum {
        r.set_condition_current(bar, c.maximum)?;
    }
    Ok(())
}

pub fn fill_all(r: &mut RecordMut<'_>) -> Result<(), FieldError> {
    (HITPOINTS..=MAGIC).try_for_each(|n| fill(r, n))
}

/// Cures one condition the way the game does: its value and its last two bytes, the number of a message, become 0.
/// Limits, delay and countdown stay, as they are there for a condition never had, too. No flag changes, not even for
/// Lycanthropy.
pub fn clear(r: &mut RecordMut<'_>, n: usize) -> Result<(), FieldError> {
    let c = r.view().condition(n).ok_or(FieldError::NoSuchNumber)?;
    if c.current == 0 {
        return Ok(());
    }
    let [delay, countdown, other, _, _] = c.timer;
    r.set_condition_current(n, 0)?;
    r.set_condition_timer(n, [delay, countdown, other, 0, 0])?;
    forget_effects(r);
    Ok(())
}

pub fn clear_all(r: &mut RecordMut<'_>) -> Result<(), FieldError> {
    AILMENTS.into_iter().try_for_each(|n| clear(r, n))
}

/// The game sums up the effects of the conditions again whenever one changes, but not when it loads a save. With no
/// condition left the sums are 0. With one left they need the game's own table, so they stay until the game does
/// it: at the next change of any condition, and vitality alone changes every so many minutes of its time.
fn forget_effects(r: &mut RecordMut<'_>) {
    if (ENCUMBRANCE..=LAST_CONDITION).any(|n| has(&r.view(), n)) {
        return;
    }
    r.put(ARMOUR, [0]);
    r.put(TO_HIT, [0]);
    for n in 0..=LAST_ATTRIBUTE {
        r.put(ATTRIBUTE_PERCENT + 4 * n, [0]);
    }
    for n in 0..=LAST_RESISTANCE {
        r.put(RESISTANCE_PERCENT + 4 * n, [0]);
    }
}

/// Brings a dead character back with full hitpoints: alive, no days dead.
///
/// In the game raising also adds 1 to the times raised and takes 10 points of Constitution (down to 10 at the
/// least). That is its price rather than something the living need, so it isn't asked for here.
pub fn revive(r: &mut RecordMut<'_>) -> Result<(), FieldError> {
    if r.view().is_alive() {
        return Ok(());
    }
    r.set_alive(true);
    r.set_days_dead(0);
    fill(r, HITPOINTS)?;
    // Only a damaged record has a maximum this low, but nobody lives on 0.
    if r.view().condition(HITPOINTS).is_some_and(|c| c.current < 1) {
        r.set_condition_current(HITPOINTS, 1)?;
    }
    Ok(())
}

/// Revives, cures every ailment and fills the bars.
pub fn everything(r: &mut RecordMut<'_>) -> Result<(), FieldError> {
    revive(r)?;
    clear_all(r)?;
    fill_all(r)
}

/// Whether [`everything`] would change anything.
pub fn needs_healing(r: &Record<'_>) -> bool {
    let mut bytes = *r.bytes();
    RecordMut::new(&mut bytes).is_some_and(|mut copy| everything(&mut copy).is_ok())
        && bytes != *r.bytes()
}

#[cfg(test)]
mod tests;
