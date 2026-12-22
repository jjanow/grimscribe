//! The party's items: what a new one looks like, and what can be changed about one.

use std::ops::RangeInclusive;

use crate::record::Item;
use crate::rules::{ItemType, Tables};
use crate::save::{PARTY_ITEMS, Save};

/// The game's own stacks stop here.
const HIGHEST: u8 = 254;

/// Whether it is something a party can have. The table also holds what monsters fight with, which has no class, and one
/// thing left unfinished, a bow called `*`. Potions, keys and much else have no kind.
pub fn is_real(kind: &ItemType) -> bool {
    kind.class != 0 && !kind.name.is_empty() && kind.unidentified_name != "*"
}

/// The numbers and definitions of all items worth offering.
pub fn catalogue(tables: &Tables) -> impl Iterator<Item = (u16, &ItemType)> {
    (0..)
        .zip(&tables.items)
        .skip(1)
        .filter(|(_, kind)| is_real(kind))
}

/// How many can be in one slot. Things that don't stack come one by one, but a stack that is there already may stay.
pub fn quantities(kind: Option<&ItemType>, item: Item) -> RangeInclusive<u8> {
    let most = match kind {
        Some(kind) if kind.stacks => HIGHEST,
        Some(_) => 1,
        None => item.quantity,
    };
    1..=most.max(item.quantity).max(1)
}

/// The charges a copy can have: up to a full new one's, or as many as the game would merge.
pub fn charges(kind: Option<&ItemType>, item: Item) -> RangeInclusive<u8> {
    let most = match kind {
        Some(kind) if kind.stacks_charges => HIGHEST,
        // For ammunition and the like this is how many there are in a new stack.
        Some(kind) if kind.stacks => 1,
        Some(kind) => kind.charges.1,
        None => item.charges,
    };
    0..=most.max(item.charges)
}

/// A new identified copy, as the game makes one. Where it rolls a number, this is the highest one.
pub fn new_item(id: u16, kind: &ItemType) -> Item {
    let full = kind.charges.1;
    let (charges, quantity) = if kind.stacks {
        (1, full.max(1))
    } else {
        (full, 1)
    };
    Item {
        id,
        charges,
        quantity,
        flags: 0,
    }
    .with_flag(Item::CRITICAL, kind.critical)
    .with_flag(Item::MAGICAL, kind.magical)
    .with_flag(Item::IDENTIFIED, true)
}

/// Whether a quest needs this copy, or things of its kind: then selling it or losing it can end the quest for good.
pub fn is_critical(save: &Save, item: Item) -> bool {
    item.is_critical() || save.is_critical_item(item.id)
}

/// Puts a new copy in the first free slot, and gives the slot. The error is a message for the player.
pub fn add(save: &mut Save, id: u16, tables: &Tables) -> Result<usize, String> {
    let kind = tables.items.get(usize::from(id)).filter(|k| is_real(k));
    let kind = kind.ok_or("The game has no such item.")?;
    let slot = (0..PARTY_ITEMS).find(|&n| save.party_item(n).is_some_and(Item::is_empty));
    let slot = slot.ok_or("All 100 slots are taken.")?;
    let item = new_item(id, kind).with_flag(Item::CRITICAL, save.is_critical_item(id));
    save.set_party_item(slot, item)
        .and_then(|()| save.set_knows_item(id))
        .map_err(|e| e.to_string())?;
    Ok(slot)
}

/// Identifies one copy the way the game does: the copy, and its kind for the whole party.
pub fn identify(save: &mut Save, slot: usize) -> Result<(), String> {
    let item = save.party_item(slot).filter(|i| !i.is_empty());
    let item = item.ok_or("The slot is empty.")?;
    save.set_party_item(slot, item.with_flag(Item::IDENTIFIED, true))
        .and_then(|()| save.set_knows_item(item.id))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
