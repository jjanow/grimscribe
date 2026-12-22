use super::*;
use crate::record::RECORD_SIZE;
use crate::rules::GameData;
use crate::rules::tests::game_data_with;
use crate::save::Save;
use crate::save::tests::fixture;

const SWORD: u16 = 20;
const GREATSWORD: u16 = 21;
const SHIELD: u16 = 22;
const MASK: u16 = 23;
const POTION: u16 = 24;

/// Class 2 and race 1 may wear these: a sword, a two-handed sword, a shield, and a cursed mask for women.
pub(crate) fn armoury() -> GameData {
    game_data_with(|tables| {
        let any = ItemType {
            kind: 2,
            class: 1,
            races: 0b1,
            classes: 0b10,
            weight: 100,
            charges: (0, 0),
            ..ItemType::default()
        };
        let mut put = |id: u16, name: &str, item: ItemType| {
            let name = name.into();
            tables.items[usize::from(id)] = ItemType { name, ..item };
        };
        let slot = |slot| ItemType {
            slot,
            ..any.clone()
        };
        put(
            SWORD,
            "Sword",
            ItemType {
                to_hit: 5,
                attribute: (4, 3),
                ..slot(6)
            },
        );
        put(
            GREATSWORD,
            "Greatsword",
            ItemType {
                two_handed: true,
                weight: 900,
                ..slot(6)
            },
        );
        put(
            SHIELD,
            "Shield",
            ItemType {
                armour: 4,
                resistance: (2, -10),
                ..slot(7)
            },
        );
        put(
            MASK,
            "Mask",
            ItemType {
                curse: 2,
                females_only: true,
                skill_bonus: (7, 90),
                ..slot(1)
            },
        );
        put(
            POTION,
            "Potion",
            ItemType {
                charges: (3, 12),
                ..slot(0)
            },
        );
    })
}

/// One woman of class 2 and race 1 with nothing on, and nothing in the party's slots.
fn party() -> Document {
    let mut save = Save::open(fixture()).unwrap();
    for n in 0..PARTY_ITEMS {
        save.set_party_item(n, Item::default()).unwrap();
    }
    let mut r = save.character_mut(0).unwrap();
    let mut bytes = [0; RECORD_SIZE];
    let mut new = RecordMut::new(&mut bytes).unwrap();
    new.set_name("ANNA").unwrap();
    new.set_alive(true);
    new.set_in_party(true);
    new.set_race(1);
    new.set_class(2);
    new.set_sex(2);
    new.set_attribute_base(4, 20).unwrap();
    new.set_condition_maximum(5, 100).unwrap();
    r.replace(&bytes);
    Document::Save(save)
}

fn give(file: &mut Document, slot: usize, id: u16) {
    let item = Item {
        id,
        charges: 0,
        quantity: 1,
        flags: 1 << 25,
    };
    file.as_save_mut()
        .unwrap()
        .set_party_item(slot, item)
        .unwrap();
}

fn slot(file: &Document, n: usize) -> u16 {
    file.as_save().unwrap().party_item(n).unwrap().id
}

fn worn(file: &Document, n: usize) -> u16 {
    file.character(0).unwrap().worn(n).unwrap().id
}

#[test]
fn an_item_goes_on_and_off_and_its_bonuses_with_it() {
    let names = armoury();
    let tables = names.tables().unwrap();
    let mut file = party();
    let before = *file.character(0).unwrap().bytes();
    give(&mut file, 3, SWORD);
    give(&mut file, 5, SHIELD);
    put_on(&mut file, 0, Source::Slot(3), tables).unwrap();
    put_on(&mut file, 0, Source::Slot(5), tables).unwrap();
    assert_eq!(
        (
            worn(&file, 6),
            worn(&file, 7),
            slot(&file, 3),
            slot(&file, 5)
        ),
        (SWORD, SHIELD, 0, 0)
    );
    let r = file.character(0).unwrap();
    assert_eq!((r.load(), r.item_to_hit(), r.item_armour()), (200, 5, 4));
    assert_eq!(r.attribute(4).unwrap().item_bonus, 3);
    assert_eq!(r.resistance(2).unwrap().item_bonus, -10);
    assert_eq!(r.worn_extra(7).unwrap()[2], 4);

    take_off(&mut file, 0, 6, Some(tables)).unwrap();
    take_off(&mut file, 0, 7, Some(tables)).unwrap();
    assert_eq!(*file.character(0).unwrap().bytes(), before);
    assert_eq!((slot(&file, 0), slot(&file, 1)), (SWORD, SHIELD));
    assert!(take_off(&mut file, 0, 6, Some(tables)).is_err());
}

#[test]
fn both_hands_make_room_for_each_other() {
    let names = armoury();
    let tables = names.tables().unwrap();
    let mut file = party();
    for (n, id) in [(0, SWORD), (1, SHIELD), (2, GREATSWORD)] {
        give(&mut file, n, id);
    }
    put_on(&mut file, 0, Source::Slot(0), tables).unwrap();
    put_on(&mut file, 0, Source::Slot(1), tables).unwrap();
    put_on(&mut file, 0, Source::Slot(2), tables).unwrap();
    assert_eq!((worn(&file, 6), worn(&file, 7)), (GREATSWORD, 0));
    // The slot the greatsword came from is used first.
    assert_eq!([0, 1, 2].map(|n| slot(&file, n)), [SHIELD, 0, SWORD]);
    put_on(&mut file, 0, Source::Slot(0), tables).unwrap();
    assert_eq!(
        (worn(&file, 6), worn(&file, 7), slot(&file, 0)),
        (0, SHIELD, GREATSWORD)
    );
}

#[test]
fn what_doesnt_work_changes_nothing() {
    let names = armoury();
    let tables = names.tables().unwrap();
    let mut file = party();
    give(&mut file, 0, SWORD);
    give(&mut file, 1, POTION);
    let refused = |file: &mut Document, source| {
        let before = file.raw().to_vec();
        let why = put_on(file, 0, source, tables).unwrap_err();
        assert_eq!(file.raw(), before);
        why
    };
    assert!(refused(&mut file, Source::Slot(1)).contains("can't be worn"));
    assert!(refused(&mut file, Source::Slot(2)).contains("no such item"));
    assert!(refused(&mut file, Source::Slot(500)).contains("no such item"));
    file.character_mut(0).unwrap().set_class(3);
    assert!(refused(&mut file, Source::Slot(0)).contains("profession"));
    file.character_mut(0).unwrap().set_class(2);

    // Two things come off, but only one slot gets free.
    put_on(&mut file, 0, Source::Slot(0), tables).unwrap();
    let new = |id: u16| Source::New(crate::items::new_item(id, &tables.items[usize::from(id)]));
    put_on(&mut file, 0, new(SHIELD), tables).unwrap();
    assert!(file.as_save().unwrap().knows_item(SHIELD));
    for n in 0..PARTY_ITEMS {
        give(&mut file, n, GREATSWORD);
    }
    assert!(refused(&mut file, Source::Slot(0)).contains("no free slot"));
    assert!(refused(&mut file, new(SWORD)).contains("no free slot"));
    assert!(
        take_off(&mut file, 0, 6, Some(tables))
            .unwrap_err()
            .contains("no free slot")
    );
}

#[test]
fn a_cursed_item_sticks_until_it_is_taken_off_here() {
    let names = armoury();
    let tables = names.tables().unwrap();
    let mut file = party();
    give(&mut file, 0, MASK);
    give(&mut file, 1, MASK);
    put_on(&mut file, 0, Source::Slot(0), tables).unwrap();
    let r = file.character(0).unwrap();
    assert_eq!(r.worn(1).unwrap().curse(), 2);
    assert_eq!(r.skill(7).unwrap().item_bonus, 90);
    assert!(
        put_on(&mut file, 0, Source::Slot(1), tables)
            .unwrap_err()
            .contains("cursed")
    );
    take_off(&mut file, 0, 1, Some(tables)).unwrap();
    assert_eq!(file.as_save().unwrap().party_item(0).unwrap().curse(), 0);

    file.character_mut(0).unwrap().set_sex(1);
    let r = file.character(0).unwrap();
    assert_eq!(unfit(&tables.items[usize::from(MASK)], &r), [Unfit::Sex]);
}

#[test]
fn encumbrance_follows_the_load() {
    let names = armoury();
    let tables = names.tables().unwrap();
    let mut file = party();
    // 20 strength carry 30 pounds, and 90 are 200 percent too many; the condition stops at 100.
    assert_eq!(load_limit(&file.character(0).unwrap()), 30);
    give(&mut file, 0, GREATSWORD);
    put_on(&mut file, 0, Source::Slot(0), tables).unwrap();
    let c = file.character(0).unwrap().condition(5).unwrap();
    assert_eq!((c.current, c.timer), (100, [0, 0, 0, 3, 0]));
    take_off(&mut file, 0, 6, Some(tables)).unwrap();
    let c = file.character(0).unwrap().condition(5).unwrap();
    assert_eq!((c.current, c.timer), (0, [0; 5]));
}

#[test]
fn without_tables_only_taking_everything_off_adds_up() {
    let names = armoury();
    let mut file = party();
    give(&mut file, 0, SWORD);
    give(&mut file, 1, SHIELD);
    for n in 0..2 {
        put_on(&mut file, 0, Source::Slot(n), names.tables().unwrap()).unwrap();
    }
    take_off(&mut file, 0, 6, None).unwrap();
    assert_eq!(file.character(0).unwrap().load(), 200, "left for the game");
    take_off(&mut file, 0, 7, None).unwrap();
    assert_eq!(file.character(0).unwrap().load(), 0);
}
