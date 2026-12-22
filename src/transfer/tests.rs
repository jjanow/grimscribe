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
