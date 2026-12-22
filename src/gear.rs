//! Worn items: who may wear what, putting on and taking off, and what wearing adds up to.

use std::fmt;

use crate::document::Document;
use crate::record::{
    FieldError, Item, LAST_ATTRIBUTE, LAST_RESISTANCE, LAST_SKILL, LAST_WORN, Record, RecordMut,
};
use crate::rules::{ItemType, Tables};
use crate::save::PARTY_ITEMS;

/// Places for worn items; the game never uses place 0.
pub const PLACES: std::ops::RangeInclusive<usize> = 1..=LAST_WORN;
/// The hand for weapons, and the other one.
const PRIME: usize = 6;
const ALTER: usize = 7;
const STRENGTH: usize = 4;
const LOAD: usize = 5;

/// What the game's own check holds against a character. There is no check of attributes, level or skills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    Race,
    Class,
    /// The item is for women only.
    Sex,
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Race => "race",
            Self::Class => "profession",
            Self::Sex => "only for women",
        })
    }
}

/// Everything that keeps the character from wearing an item that can be worn. Empty if they may.
pub fn unfit(item: &ItemType, r: &Record<'_>) -> Vec<Unfit> {
    let bit = |mask: u16, n: u8| (1..=16).contains(&n) && mask >> (n - 1) & 1 != 0;
    let mut why = Vec::new();
    if !bit(item.races, r.race()) {
        why.push(Unfit::Race);
    }
    if !bit(item.classes, r.class()) {
        why.push(Unfit::Class);
    }
    if item.females_only && r.sex() == 1 {
        why.push(Unfit::Sex);
    }
    why
}

/// Where an item to put on comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// One of the party's 100 slots.
    Slot(usize),
    /// Out of nothing.
    New(Item),
}

/// Puts an item on, as the game does it: it goes to its own place, and what was there goes to the party's items. So
/// does what is in the other hand if either of the two takes both hands. In the Library there are no party items, and
/// what comes off is gone.
///
/// Nothing is changed on an error, which is a message for the player.
pub fn put_on(
    file: &mut Document,
    who: usize,
    source: Source,
    tables: &Tables,
) -> Result<(), String> {
    let r = file.character(who).ok_or("There is nobody.")?;
    let item = match source {
        Source::New(item) => item,
        Source::Slot(slot) => file
            .as_save()
            .and_then(|s| s.party_item(slot))
            .ok_or("There is no such item.")?,
    };
    let kind = kind(tables, item).ok_or("There is no such item.")?;
    let place = usize::from(kind.slot);
    if !PLACES.contains(&place) {
        return Err("This item can't be worn.".into());
    }
    if let Some(why) = unfit(kind, &r).first() {
        return Err(format!("{} can't wear this: {why}.", r.name()));
    }
    let mut off = vec![place];
    if place == PRIME && kind.two_handed {
        off.push(ALTER);
    }
    if place == ALTER && r.worn(PRIME).is_some_and(|i| takes_both_hands(tables, i)) {
        off.push(PRIME);
    }
    off.retain(|&n| r.worn(n).is_some_and(|i| !i.is_empty()));
    if off
        .iter()
        .any(|&n| r.worn(n).is_some_and(|i| i.curse() > 0))
    {
        return Err("A cursed item is in the way. Take it off first.".into());
    }
    let old: Vec<Item> = off.iter().filter_map(|&n| r.worn(n)).collect();

    let mut item = item;
    if let Ok(save) = file.as_save_mut() {
        if matches!(source, Source::New(_)) && save.is_critical_item(item.id) {
            item = item.with_flag(Item::CRITICAL, true);
        }
        let from = match source {
            Source::Slot(slot) => Some(slot),
            Source::New(_) => None,
        };
        // The item's own slot is the first to become free.
        let free = from.into_iter().chain(free_slots(save));
        let free: Vec<usize> = free.take(old.len()).collect();
        if free.len() < old.len() {
            return Err("The party has no free slot for what comes off.".into());
        }
        let done = (|| {
            if let Some(slot) = from {
                save.set_party_item(slot, Item::default())?;
            } else {
                // Or its name would stay unknown, although this copy is identified.
                save.set_knows_item(item.id)?;
            }
            free.iter()
                .zip(&old)
                .try_for_each(|(&slot, &item)| save.set_party_item(slot, item))
        })();
        done.map_err(|e| e.to_string())?;
    }
    let mut r = file.character_mut(who).map_err(|e| e.to_string())?;
    let done = (|| {
        for n in off {
            r.set_worn(n, Item::default())?;
        }
        r.set_worn(place, item.with_curse(kind.curse))?;
        recompute(&mut r, Some(tables))
    })();
    done.map_err(|e| e.to_string())
}

/// Takes an item off and puts it with the party's; in the Library it is gone. Unlike the game this also takes off a
/// cursed one.
pub fn take_off(
    file: &mut Document,
    who: usize,
    place: usize,
    tables: Option<&Tables>,
) -> Result<(), String> {
    let r = file.character(who).ok_or("There is nobody.")?;
    let item = r.worn(place).filter(|i| !i.is_empty());
    let item = item.ok_or("Nothing is worn there.")?;
    if let Ok(save) = file.as_save_mut() {
        let slot = free_slots(save)
            .next()
            .ok_or("The party has no free slot for it.")?;
        save.set_party_item(slot, item.with_curse(0))
            .map_err(|e| e.to_string())?;
    }
    let mut r = file.character_mut(who).map_err(|e| e.to_string())?;
    r.set_worn(place, Item::default())
        .and_then(|()| recompute(&mut r, tables))
        .map_err(|e| e.to_string())
}

fn free_slots(save: &crate::save::Save) -> impl Iterator<Item = usize> + use<> {
    let free: Vec<usize> = (0..PARTY_ITEMS)
        .filter(|&n| save.party_item(n).is_some_and(Item::is_empty))
        .collect();
    free.into_iter()
}

fn kind(tables: &Tables, item: Item) -> Option<&ItemType> {
    (!item.is_empty()).then(|| tables.items.get(usize::from(item.id)))?
}

fn takes_both_hands(tables: &Tables, item: Item) -> bool {
    kind(tables, item).is_some_and(|k| k.two_handed)
}

/// Adds up what the worn items do, as the game does after every change and whenever it loads a save: weight, armour,
/// to-hit, and the bonuses of attributes, resistances and skills. Then encumbrance follows the weight.
///
/// Without the game's tables this can only be done for somebody who wears nothing; otherwise the numbers stay, and the
/// game corrects them when it loads the save.
pub fn recompute(r: &mut RecordMut<'_>, tables: Option<&Tables>) -> Result<(), FieldError> {
    let view = r.view();
    let worn: Vec<(usize, Item)> = (0..=LAST_WORN)
        .filter_map(|n| Some((n, view.worn(n)?)))
        .filter(|(_, item)| !item.is_empty())
        .collect();
    let mut kinds = Vec::new();
    for &(n, item) in &worn {
        match tables.and_then(|t| kind(t, item)) {
            Some(kind) => kinds.push((n, item, kind)),
            None => return Ok(()),
        }
    }

    let mut attributes = [0; LAST_ATTRIBUTE + 1];
    let mut resistances = [0; LAST_RESISTANCE + 1];
    let mut skills = [0; LAST_SKILL + 1];
    let mut places = [0; LAST_WORN + 1];
    let (mut weight, mut to_hit, mut armour) = (0, 0, 0);
    // The game clamps after every item, not at the end.
    let add = |sum: &mut i32, more: i32, least: i32, most: i32| {
        *sum = (*sum + more).clamp(least, most);
    };
    for (n, item, kind) in kinds {
        weight += i32::from(kind.weight) * i32::from(item.quantity);
        add(&mut to_hit, kind.to_hit.into(), -127, 127);
        if let (1.., Some(sum)) = (
            kind.attribute.0,
            attributes.get_mut(usize::from(kind.attribute.0)),
        ) {
            add(sum, kind.attribute.1.into(), -127, 127);
        }
        if let (1.., Some(sum)) = (
            kind.resistance.0,
            resistances.get_mut(usize::from(kind.resistance.0)),
        ) {
            add(sum, kind.resistance.1.into(), -127, 127);
        }
        if let (1.., Some(sum)) = (
            kind.skill_bonus.0,
            skills.get_mut(usize::from(kind.skill_bonus.0)),
        ) {
            add(sum, kind.skill_bonus.1.into(), 0, 100);
        }
        add(
            &mut places[n],
            i32::from(kind.armour) + i32::from(item.forged()),
            -125,
            125,
        );
        add(&mut armour, places[n], -125, 125);
    }

    r.set_load(weight.clamp(0, u16::MAX.into()) as u16);
    r.set_item_to_hit(to_hit as i8);
    r.set_item_armour(armour as i8);
    for (n, sum) in attributes.into_iter().enumerate().skip(1) {
        r.set_attribute_item_bonus(n, sum as i8)?;
    }
    for (n, sum) in resistances.into_iter().enumerate().skip(1) {
        r.set_resistance_item_bonus(n, sum as i8)?;
    }
    for (n, sum) in skills.into_iter().enumerate() {
        r.set_skill_item_bonus(n, sum as i8)?;
    }
    for (n, sum) in places.into_iter().enumerate() {
        let [chance, part, _, race] = r.view().worn_extra(n).unwrap_or_default();
        r.set_worn_extra(n, [chance, part, sum as i8 as u8, race])?;
    }
    encumber(r)
}

/// Pounds the character can carry: one and a half for each point of strength as it is now.
pub fn load_limit(r: &Record<'_>) -> i32 {
    const BEAST_FORM: u32 = 1 << 11;
    const DAYLIGHT: u32 = 1 << 12;
    let Some(a) = r.attribute(STRENGTH) else {
        return 0;
    };
    let mut now = i32::from(a.base) + i32::from(a.item_bonus);
    for percent in a.percent.into_iter().filter(|&p| p != 0) {
        now = now * i32::from(percent) / 100;
    }
    if r.flags() & BEAST_FORM != 0 {
        now *= 2;
    }
    if r.flags() & DAYLIGHT != 0 {
        now /= 2;
    }
    now.clamp(0, 200) * 150 / 100
}

/// Encumbrance is how many percent the load is over the limit. What it does to attributes the game works out itself,
/// at the next change of any condition.
fn encumber(r: &mut RecordMut<'_>) -> Result<(), FieldError> {
    let view = r.view();
    let (most, load) = (load_limit(&view), i32::from(view.load() / 10));
    let c = view.condition(LOAD).ok_or(FieldError::NoSuchNumber)?;
    let mut over = 0;
    if most < load && c.minimum <= c.maximum {
        let percent = if most == 0 {
            0
        } else {
            (load - most) * 100 / most
        };
        over = percent.clamp(c.minimum.into(), c.maximum.into());
    }
    let [delay, countdown, other, ..] = c.timer;
    let step = (over / 25).clamp(0, 3) as u8;
    r.set_condition_current(LOAD, over as i16)?;
    r.set_condition_timer(LOAD, [delay, countdown, other, step, 0])
}

#[cfg(test)]
pub(crate) mod tests;
