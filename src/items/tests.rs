use super::*;
use crate::rules::tests::game_data_with;
use crate::save::tests::fixture;

const ARROWS: u16 = 30;
const KEY: u16 = 31;
const WAND: u16 = 32;
const CLAW: u16 = 33;
const UNFINISHED: u16 = 34;

fn tables() -> Tables {
    let data = game_data_with(|tables| {
        let mut put = |id: u16, item: ItemType| tables.items[usize::from(id)] = item;
        let any = |name: &str| ItemType {
            name: name.into(),
            kind: 0,
            class: 3,
            ..ItemType::default()
        };
        put(
            ARROWS,
            ItemType {
                stacks: true,
                charges: (12, 36),
                ..any("Arrows")
            },
        );
        put(
            KEY,
            ItemType {
                critical: true,
                ..any("Key")
            },
        );
        put(
            WAND,
            ItemType {
                charges: (3, 9),
                magical: true,
                ..any("Wand")
            },
        );
        put(
            UNFINISHED,
            ItemType {
                unidentified_name: "*".into(),
                ..any("Bow")
            },
        );
        put(
            CLAW,
            ItemType {
                class: 0,
                ..any("Claw")
            },
        );
    });
    data.tables().unwrap().clone()
}

fn empty_save() -> Save {
    let mut save = Save::open(fixture()).unwrap();
    for n in 0..PARTY_ITEMS {
        save.set_party_item(n, Item::default()).unwrap();
    }
    save
}

#[test]
fn new_copies_look_like_the_games() {
    let tables = tables();
    let new = |id: u16| new_item(id, &tables.items[usize::from(id)]).to_bytes();
    assert_eq!(new(ARROWS), [30, 0, 1, 36, 0, 0, 0, 2]);
    assert_eq!(new(KEY), [31, 0, 0, 1, 0, 0, 0, 3]);
    assert_eq!(new(WAND), [32, 0, 9, 1, 0, 4, 0, 2]);
}

#[test]
fn items_are_added_until_the_slots_are_full() {
    let tables = tables();
    let mut save = empty_save();
    assert!(add(&mut save, CLAW, &tables).is_err());
    assert!(add(&mut save, UNFINISHED, &tables).is_err());
    assert!(add(&mut save, 5000, &tables).is_err());
    for n in 0..PARTY_ITEMS {
        assert_eq!(add(&mut save, WAND, &tables), Ok(n));
    }
    assert!(save.knows_item(WAND));
    assert!(add(&mut save, WAND, &tables).is_err());
    assert!(
        Save::open(save.to_bytes().unwrap())
            .unwrap()
            .problem()
            .is_none()
    );
}

#[test]
fn a_copy_is_critical_while_the_save_says_so() {
    let tables = tables();
    let mut bytes = fixture();
    let at = 0x4063 + 0x8BE2;
    for (id, on) in [(KEY, false), (WAND, true)] {
        let bit = 1 << (id % 8);
        let byte = &mut bytes[at + usize::from(id / 8)];
        *byte = *byte & !bit | if on { bit } else { 0 };
    }
    let sum = bytes[0x4063..]
        .iter()
        .fold(0_u32, |s, &b| s.wrapping_add(b.into()));
    bytes[0x52..0x56].copy_from_slice(&sum.to_le_bytes());
    let mut save = Save::open(bytes).unwrap();
    assert!(save.problem().is_none());
    for n in 0..PARTY_ITEMS {
        save.set_party_item(n, Item::default()).unwrap();
    }
    let key = add(&mut save, KEY, &tables).unwrap();
    let wand = add(&mut save, WAND, &tables).unwrap();
    assert!(!save.party_item(key).unwrap().is_critical());
    assert!(save.party_item(wand).unwrap().is_critical());
    assert!(is_critical(&save, save.party_item(wand).unwrap()));
}

#[test]
fn identifying_tells_the_party_too() {
    let mut save = empty_save();
    let item = Item {
        id: 700,
        charges: 1,
        quantity: 1,
        flags: 0x0800_0000,
    };
    save.set_party_item(4, item).unwrap();
    identify(&mut save, 4).unwrap();
    assert_eq!(save.party_item(4).unwrap().flags, 0x0A00_0000);
    assert!(save.knows_item(700) && !save.knows_item(5000));
    assert!(identify(&mut save, 5).is_err());
}

#[test]
fn amounts_have_limits() {
    let tables = tables();
    let of = |id: u16| Some(&tables.items[usize::from(id)]);
    let item = |charges, quantity| Item {
        id: 1,
        charges,
        quantity,
        flags: 0,
    };
    assert_eq!(quantities(of(ARROWS), item(1, 5)), 1..=254);
    assert_eq!(charges(of(ARROWS), item(1, 5)), 0..=1);
    assert_eq!(
        (
            quantities(of(WAND), item(3, 1)),
            charges(of(WAND), item(3, 1))
        ),
        (1..=1, 0..=9)
    );
    // What is there already stays allowed.
    assert_eq!(
        (
            quantities(of(KEY), item(0, 3)),
            charges(of(WAND), item(200, 1))
        ),
        (1..=3, 0..=200)
    );
    assert_eq!(
        (quantities(None, item(4, 0)), charges(None, item(4, 0))),
        (1..=1, 0..=4)
    );
}
