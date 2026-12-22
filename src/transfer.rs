//! Copying a character into another file: from save to save, into the Library, or out of it.

use crate::document::Document;
use crate::gear;
use crate::heal;
use crate::items;
use crate::record::{FieldError, Item, RECORD_SIZE, Record, RecordMut};
use crate::rules::Tables;
use crate::save::{ITEM_KINDS, PARTY_ITEMS};

/// A character taken along, with everything in its record.
#[derive(Debug, Clone)]
pub struct Copied {
    record: Box<[u8; RECORD_SIZE]>,
    pub name: String,
}

/// Where to put it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// An empty place.
    New,
    /// Instead of the character there.
    Over(usize),
}

const ALIVE: u32 = 1 << 0;
const IN_PARTY: u32 = 1 << 1;
/// Set and cleared by the clock at night and by day, for lycanthropes and vampires.
const FORMS: u32 = 0b11 << 11;
/// The flags a character in the Library can have: alive, the Eldritch school opened, and the crafts.
const LIBRARY_FLAGS: u32 = ALIVE | 1 << 22 | 0x3F << 24;

/// The error is a message for the player.
pub fn copy(r: &Record<'_>) -> Result<Copied, String> {
    if r.is_recruited() || r.npc_number() != 0 {
        return Err(
            "A recruited character belongs to the story of one game and can't be copied.".into(),
        );
    }
    Ok(Copied {
        record: Box::new(*r.bytes()),
        name: r.name(),
    })
}

/// Puts a copy into `file` and says where it is now.
///
/// What a quest needs is never copied, or there would be two of it. Everything else worn comes along if `with_items`.
/// What somebody replaced in a party was wearing goes to the party's items; in the Library it is gone.
/// The error is a message for the player, and nothing has changed then.
pub fn paste(
    file: &mut Document,
    copied: &Copied,
    place: Place,
    with_items: bool,
    tables: Option<&Tables>,
) -> Result<usize, String> {
    let mut bytes = *copied.record;
    let mut r = RecordMut::new(&mut bytes).ok_or("The copy is damaged.")?;
    let needed = |item: Item| match &*file {
        Document::Save(save) => items::is_critical(save, item),
        Document::Library(_) => item.is_critical(),
    };
    prepare(&mut r, with_items, needed, tables).map_err(|e| e.to_string())?;
    if let Place::Over(n) = place {
        let old = file.character(n).ok_or("There is nobody to replace.")?;
        if old.is_recruited() || old.npc_number() != 0 {
            return Err(
                "A recruited character can't be replaced: the story would lose them.".into(),
            );
        }
    }
    match file {
        Document::Library(library) => {
            r.set_id(0);
            let flags = r.view().flags() & LIBRARY_FLAGS;
            r.set_flags(flags);
            // It starts a new game with this, so not dead, hurt or ill.
            heal::everything(&mut r).map_err(|e| e.to_string())?;
            match place {
                Place::New => library
                    .add(&bytes)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| "The Library is full: it has room for 100 characters.".into()),
                Place::Over(n) => {
                    let mut to = library.character_mut(n).map_err(|e| e.to_string())?;
                    // The remembered parties go by this number.
                    let number = to.view().library_number();
                    to.replace(&bytes);
                    to.set_library_number(number);
                    Ok(n)
                }
            }
        }
        Document::Save(save) => {
            let others: Vec<(usize, u32, u32)> = (0..crate::save::PARTY_SIZE)
                .filter(|&n| place != Place::Over(n))
                .filter_map(|n| Some((n, save.character(n)?)))
                .filter(|(_, r)| !r.is_empty())
                .map(|(n, r)| (n, r.id(), r.library_number()))
                .collect();
            let n = match place {
                Place::Over(n) => n,
                // The party has no gaps, so the first empty place is the one behind the last character.
                Place::New => (0..crate::save::PARTY_SIZE)
                    .find(|n| others.iter().all(|o| o.0 != *n))
                    .ok_or("The party is full. Replace somebody instead.")?,
            };
            // The game gives new ids when it loads the save; until then they only have to differ.
            r.set_id(
                others
                    .iter()
                    .map(|o| o.1)
                    .max()
                    .unwrap_or(0)
                    .wrapping_add(1)
                    .max(1),
            );
            let number = r.view().library_number();
            if number == 0 || others.iter().any(|o| o.2 == number) {
                let highest = others.iter().map(|o| o.2).max().unwrap_or(0);
                r.set_library_number(highest.wrapping_add(1).max(1));
            }
            let flags = r.view().flags() & !FORMS | IN_PARTY;
            r.set_flags(flags);
            let known: Vec<u16> = worn(&r.view())
                .filter(|i| i.is_identified())
                .map(|i| i.id)
                // A damaged record can hold any number. Nothing may fail after the first write below.
                .filter(|&id| id < ITEM_KINDS)
                .collect();

            let old: Vec<Item> = match place {
                Place::Over(n) => save.character(n).iter().flat_map(worn).collect(),
                Place::New => Vec::new(),
            };
            let free: Vec<usize> = (0..PARTY_ITEMS)
                .filter(|&slot| save.party_item(slot).is_some_and(Item::is_empty))
                .take(old.len())
                .collect();
            if free.len() < old.len() {
                return Err(format!(
                    "What the old character wears goes to the party's items, and that takes {} free slots.",
                    old.len()
                ));
            }
            for (slot, item) in free.into_iter().zip(old) {
                save.set_party_item(slot, item.with_curse(0))
                    .map_err(|e| e.to_string())?;
            }
            // Or their names would be unknown to this party, although the copies are identified.
            for id in known {
                save.set_knows_item(id).map_err(|e| e.to_string())?;
            }
            save.character_mut(n)
                .map_err(|e| e.to_string())?
                .replace(&bytes);
            Ok(n)
        }
    }
}

fn worn(r: &Record<'_>) -> impl Iterator<Item = Item> + use<> {
    let all: Vec<Item> = gear::PLACES
        .filter_map(|n| r.worn(n))
        .filter(|i| !i.is_empty())
        .collect();
    all.into_iter()
}

fn prepare(
    r: &mut RecordMut<'_>,
    with_items: bool,
    needed: impl Fn(Item) -> bool,
    tables: Option<&Tables>,
) -> Result<(), FieldError> {
    let mut worn = false;
    for n in gear::PLACES {
        let item = r.view().worn(n).unwrap_or_default();
        if !item.is_empty() && (!with_items || needed(item)) {
            r.set_worn(n, Item::default())?;
        }
        worn |= !r.view().worn(n).unwrap_or_default().is_empty();
    }
    // Also with everything still on: a character fresh from the Library has its load limit where the weight goes.
    if tables.is_some() || !worn {
        gear::recompute(r, tables)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
