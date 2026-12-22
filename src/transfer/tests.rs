use super::*;
use crate::library::Library;
use crate::library::tests::library;
use crate::save::tests::fixture;
use crate::save::{PARTY_SIZE, Save};

/// A save with this many characters, numbered in the Library from 1.
fn save(count: usize) -> Document {
    let mut save = Save::open(fixture()).unwrap();
    for n in 0..PARTY_SIZE {
        let mut bytes = [0; RECORD_SIZE];
        if n < count {
            let mut r = RecordMut::new(&mut bytes).unwrap();
            r.set_name(["A", "B", "C", "D", "E", "F", "G", "H"][n])
                .unwrap();
            r.set_flags(0x43);
            r.set_id(n as u32 + 9);
            r.set_library_number(n as u32 + 1);
            r.set_level(5);
        }
        save.character_mut(n).unwrap().replace(&bytes);
    }
    Document::Save(save)
}

fn a_library() -> Document {
    Document::Library(Library::open(library(&["ANNA", "BRUNO"])).unwrap())
}

fn item(id: u16, flags: u32) -> Item {
    Item {
        id,
        charges: 0,
        quantity: 1,
        flags,
    }
}

fn copy_of(file: &Document, n: usize) -> Copied {
    copy(&file.character(n).unwrap()).unwrap()
}

#[test]
fn from_the_library_into_a_party() {
    let mut to = save(2);
    let anna = copy_of(&a_library(), 0);
    assert_eq!(paste(&mut to, &anna, Place::New, true, None), Ok(2));
    let r = to.character(2).unwrap();
    assert_eq!(
        (r.name().as_str(), r.id(), r.library_number()),
        ("ANNA", 11, 3)
    );
    assert!(r.is_in_party() && r.is_alive());
    assert!(
        Save::open(to.to_bytes().unwrap())
            .unwrap()
            .problem()
            .is_none()
    );

    // A number nobody else has is kept.
    let mut alone = save(1);
    let bruno = copy_of(&a_library(), 1);
    paste(&mut alone, &bruno, Place::New, true, None).unwrap();
    assert_eq!(alone.character(1).unwrap().library_number(), 2);
}

#[test]
fn a_full_party_takes_nobody_new_but_a_replacement() {
    let mut to = save(8);
    let anna = copy_of(&a_library(), 0);
    let before = to.raw().to_vec();
    assert!(
        paste(&mut to, &anna, Place::New, true, None)
            .unwrap_err()
            .contains("full")
    );
    assert_eq!(to.raw(), before);
    assert_eq!(paste(&mut to, &anna, Place::Over(0), true, None), Ok(0));
    let r = to.character(0).unwrap();
    assert_eq!(
        (r.name().as_str(), r.id(), r.library_number()),
        ("ANNA", 17, 1)
    );
}

#[test]
fn from_a_save_into_the_library() {
    let mut from = save(1);
    let mut r = from.character_mut(0).unwrap();
    // Dead, in the dark, with a craft and marks for the panel.
    r.set_flags(0x0201_1842);
    r.set_condition_maximum(1, 40).unwrap();
    let copied = copy_of(&from, 0);
    let mut to = a_library();
    assert_eq!(paste(&mut to, &copied, Place::New, true, None), Ok(2));
    let r = to.character(2).unwrap();
    assert_eq!(
        (r.id(), r.flags(), r.library_number(), r.level()),
        (0, 0x0200_0001, 3, 5)
    );
    assert_eq!(r.condition(1).unwrap().current, 40);

    // Replacing keeps the number, by which the remembered parties go.
    assert_eq!(paste(&mut to, &copied, Place::Over(1), true, None), Ok(1));
    let r = to.character(1).unwrap();
    assert_eq!((r.name().as_str(), r.library_number()), ("A", 2));
    let open = Library::open(to.to_bytes().unwrap()).unwrap();
    assert_eq!(open.problem(), None);
}

#[test]
fn worn_items_come_along_but_never_a_quests() {
    let mut from = save(1);
    let mut r = from.character_mut(0).unwrap();
    r.set_worn(3, item(7, 0)).unwrap();
    r.set_worn(9, item(8, 1 << 24)).unwrap();
    r.set_load(50);
    let copied = copy_of(&from, 0);
    let worn = |with| {
        let mut to = save(1);
        paste(&mut to, &copied, Place::New, with, None).unwrap();
        let r = to.character(1).unwrap();
        ([3, 9].map(|n| r.worn(n).unwrap().id), r.load())
    };
    assert_eq!(worn(true), ([7, 0], 50));
    assert_eq!(worn(false), ([0, 0], 0));
}

#[test]
fn recruited_characters_stay_where_they_are() {
    let mut file = save(2);
    file.character_mut(1).unwrap().set_recruited(true);
    assert!(copy(&file.character(1).unwrap()).is_err());
    let anna = copy_of(&a_library(), 0);
    assert!(paste(&mut file, &anna, Place::Over(1), true, None).is_err());
    assert!(paste(&mut file, &anna, Place::Over(5), true, None).is_err());
}

#[test]
fn what_a_replaced_character_wears_goes_to_the_party() {
    let mut to = save(2);
    let Document::Save(party) = &mut to else {
        unreachable!()
    };
    for n in 0..PARTY_ITEMS {
        party.set_party_item(n, item(1, 0)).unwrap();
    }
    party.set_party_item(40, Item::default()).unwrap();
    let mut r = party.character_mut(1).unwrap();
    r.set_worn(3, item(7, 0).with_curse(2)).unwrap();
    r.set_worn(9, item(8, 1 << 24)).unwrap();
    let anna = copy_of(&a_library(), 0);

    // One free slot for two things: nothing happens.
    let before = to.raw().to_vec();
    let why = paste(&mut to, &anna, Place::Over(1), true, None).unwrap_err();
    assert!(why.contains("2 free slots"), "{why}");
    assert_eq!(to.raw(), before);

    let party = to.as_save_mut().unwrap();
    party.set_party_item(41, Item::default()).unwrap();
    assert_eq!(paste(&mut to, &anna, Place::Over(1), true, None), Ok(1));
    let party = to.as_save().unwrap();
    assert_eq!(party.party_item(40), Some(item(7, 0)));
    assert_eq!(party.party_item(41), Some(item(8, 1 << 24)));
    assert_eq!(party.character(1).unwrap().name(), "ANNA");
}

#[test]
fn an_impossible_item_doesnt_stop_a_copy_halfway() {
    let mut from = save(1);
    let mut r = from.character_mut(0).unwrap();
    r.set_worn(3, item(5000, 1 << 25)).unwrap();
    let copied = copy_of(&from, 0);
    let mut to = needing(&[]);
    let party = to.as_save_mut().unwrap();
    party.set_party_item(0, Item::default()).unwrap();
    let mut r = party.character_mut(0).unwrap();
    r.set_worn(3, item(7, 0)).unwrap();
    assert_eq!(paste(&mut to, &copied, Place::Over(0), true, None), Ok(0));
    assert_eq!(to.character(0).unwrap().worn(3).unwrap().id, 5000);
    assert_eq!(to.as_save().unwrap().party_item(0), Some(item(7, 0)));
}

/// A save with one character that knows no item, where quests need just these.
fn needing(ids: &[usize]) -> Document {
    let mut bytes = save(1).to_bytes().unwrap();
    for list in [0x8BE2, 0x8B62] {
        bytes[0x4063 + list..][..128].fill(0);
    }
    for id in ids {
        bytes[0x4063 + 0x8BE2 + id / 8] |= 1 << (id % 8);
    }
    crate::save::tests::fix_up(&mut bytes);
    Document::Save(Save::open(bytes).unwrap())
}

#[test]
fn the_other_party_learns_the_items_but_gets_no_second_quest_item() {
    let mut from = save(1);
    let mut r = from.character_mut(0).unwrap();
    r.set_worn(3, item(7, 1 << 25)).unwrap();
    r.set_worn(4, item(9, 0)).unwrap();
    r.set_worn(9, item(8, 1 << 25)).unwrap();
    let copied = copy_of(&from, 0);

    // Here a quest needs item 8, and none of the three is known.
    let mut to = needing(&[8]);
    paste(&mut to, &copied, Place::New, true, None).unwrap();
    let r = to.character(1).unwrap();
    assert_eq!([3, 4, 9].map(|n| r.worn(n).unwrap().id), [7, 9, 0]);
    let party = to.as_save().unwrap();
    assert_eq!(
        [7, 8, 9].map(|id| party.knows_item(id)),
        [true, false, false]
    );
}

#[test]
fn with_the_tables_the_worn_items_are_added_up_again() {
    let names = gear::tests::armoury();
    let mut from = save(1);
    let mut r = from.character_mut(0).unwrap();
    r.set_worn(6, item(20, 0)).unwrap();
    r.set_worn(7, item(22, 1 << 24)).unwrap();
    r.set_load(999);
    let copied = copy_of(&from, 0);
    let mut to = needing(&[]);
    paste(&mut to, &copied, Place::New, true, names.tables()).unwrap();
    // Only the sword is left: 10 pounds, and 5 to hit.
    let r = to.character(1).unwrap();
    assert_eq!((r.load(), r.item_to_hit(), r.item_armour()), (100, 5, 0));
}
