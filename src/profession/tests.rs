use super::*;
use crate::record::{Item, LAST_ATTRIBUTE};
use crate::rules::tests::game_data;

/// Class 2 and race 1 of the made-up tables, level 3. Class 2 may change to 1 and 15. Class 1 has steps of 500,
/// 1000, 1500 and so on, class 2 of twice that; both start with the first step at level 1.
fn character() -> [u8; RECORD_SIZE] {
    // Filled, so that a byte written by mistake shows.
    let mut bytes = [0xA5; RECORD_SIZE];
    let mut r = RecordMut::new(&mut bytes).unwrap();
    r.set_flags(0b11);
    r.set_race(1);
    r.set_sex(1);
    r.set_class(2);
    r.set_level(3);
    r.set_experience(3500);
    r.set_next_level_experience(4000);
    for class in 1..=16 {
        r.set_former_profession(class, false).unwrap();
    }
    for n in 1..=LAST_ATTRIBUTE {
        r.set_attribute_base(n, 50 + n as u8).unwrap();
    }
    for n in 0..=LAST_SKILL {
        r.set_skill_category(n, 0).unwrap();
        r.set_skill_base(n, 0).unwrap();
    }
    for n in 0..=LAST_WORN {
        r.set_worn(n, Item::default()).unwrap();
    }
    bytes
}

fn edited(f: impl FnOnce(&mut RecordMut<'_>)) -> [u8; RECORD_SIZE] {
    let mut bytes = character();
    f(&mut RecordMut::new(&mut bytes).unwrap());
    bytes
}

fn changed(from: &[u8], way: Way, class: u8) -> Result<[u8; RECORD_SIZE], Refused> {
    let data = game_data();
    change(
        &Record::new(from).unwrap(),
        data.tables().unwrap(),
        way,
        class,
    )
}

/// Every written field is named here; all other bytes must be as before.
#[test]
fn the_games_way_writes_what_the_game_writes() {
    let after = changed(&character(), Way::Game, 1).unwrap();
    let expected = edited(|r| {
        r.set_former_profession(2, true).unwrap();
        r.set_class(1);
        r.set_level(1);
        r.set_skill_category(49, 3).unwrap();
        for n in 1..=10 {
            r.set_attribute_base(n, if n == 4 { 45 } else { 40 })
                .unwrap();
        }
        r.set_monster_experience(0);
        r.set_next_level_experience(4500);
    });
    assert_eq!(after, expected);
}

/// The skills are given before the level drops to 1.
#[test]
fn new_skills_go_by_the_old_level() {
    let mut tables = game_data().tables().unwrap().clone();
    // Skill 49 comes to class 2 at level 6; from class 1 to class 2 at levels 5 and 6.
    tables.classes[1].changes = 0b10;
    for (level, category) in [(5, 0), (6, 3)] {
        let bytes = edited(|r| {
            r.set_class(1);
            r.set_level(level);
        });
        let after = change(&Record::new(&bytes).unwrap(), &tables, Way::Game, 2).unwrap();
        let after = Record::new(&after).unwrap();
        assert_eq!(after.level(), 1);
        assert_eq!(after.skill(49).unwrap().category, category);
    }
}

#[test]
fn a_known_skill_keeps_its_base_and_category() {
    let bytes = edited(|r| {
        r.set_skill_category(49, 1).unwrap();
        r.set_skill_base(49, 77).unwrap();
    });
    for way in [Way::Game, Way::Keep] {
        let after = changed(&bytes, way, 1).unwrap();
        let skill = Record::new(&after).unwrap().skill(49).unwrap();
        assert_eq!((skill.category, skill.base), (1, 77));
    }
}

#[test]
fn attributes_below_the_race_stay_low() {
    let bytes = edited(|r| r.set_attribute_base(1, 12).unwrap());
    let after = changed(&bytes, Way::Game, 1).unwrap();
    let after = Record::new(&after).unwrap();
    assert_eq!(after.attribute(1).unwrap().base, 12);
}

#[test]
fn the_games_rules_are_kept() {
    let game = |bytes: &[u8], class| changed(bytes, Way::Game, class).unwrap_err();
    assert_eq!(game(&character(), 2), Refused::SameClass);
    assert_eq!(game(&character(), 3), Refused::NotOnList);
    assert_eq!(game(&character(), 0), Refused::NoSuchClass);
    assert_eq!(game(&character(), 16), Refused::NoSuchClass);
    let held = edited(|r| r.set_former_profession(1, true).unwrap());
    assert_eq!(game(&held, 1), Refused::HeldBefore);
    // Worn items don't help.
    let weak = edited(|r| {
        r.set_attribute_base(4, 44).unwrap();
        r.set_attribute_item_bonus(4, 20).unwrap();
    });
    assert_eq!(game(&weak, 1), Refused::AttributesTooLow);
    let recruited = edited(|r| r.set_recruited(true));
    for way in [Way::Game, Way::Keep] {
        assert_eq!(changed(&recruited, way, 1), Err(Refused::Recruited));
    }
}

#[test]
fn keeping_the_level_changes_only_what_the_class_needs() {
    // Held before and too weak: neither matters here.
    let before = |r: &mut RecordMut<'_>| {
        r.set_former_profession(1, true).unwrap();
        r.set_attribute_base(4, 30).unwrap();
    };
    let after = changed(&edited(before), Way::Keep, 1).unwrap();
    let expected = edited(|r| {
        before(r);
        r.set_class(1);
        r.set_attribute_base(4, 45).unwrap();
        r.set_skill_category(49, 3).unwrap();
        // Levels 1 to 3 cost 1000 + 1000 + 2000 before and half of it now.
        r.set_next_level_experience(2000);
        r.set_experience(1999);
    });
    assert_eq!(after, expected);
}

#[test]
fn the_threshold_keeps_what_an_earlier_change_put_there() {
    let mut tables = game_data().tables().unwrap().clone();
    tables.classes[1].changes = 0b10;
    let bytes = edited(|r| {
        r.set_class(1);
        r.set_next_level_experience(2000 + 700);
        r.set_experience(1500);
    });
    let after = change(&Record::new(&bytes).unwrap(), &tables, Way::Keep, 2).unwrap();
    let r = Record::new(&after).unwrap();
    assert_eq!((r.next_level_experience(), r.experience()), (4700, 1500));
    // And back again.
    let back = change(&r, &tables, Way::Keep, 1).unwrap();
    assert_eq!(
        Record::new(&back).unwrap().next_level_experience(),
        2000 + 700
    );
}

#[test]
fn a_threshold_that_makes_no_sense_is_refused() {
    let low = edited(|r| r.set_next_level_experience(10));
    assert_eq!(changed(&low, Way::Keep, 1), Err(Refused::OutOfReach));
}

/// No field is left out of the preview: writing the shown differences gives the same bytes.
#[test]
fn what_is_shown_is_what_is_done() {
    for way in [Way::Game, Way::Keep] {
        let mut bytes = character();
        let after = changed(&bytes, way, 1).unwrap();
        let shown = differences(&Record::new(&bytes).unwrap(), &Record::new(&after).unwrap());
        assert!(!shown.is_empty());
        apply(&mut RecordMut::new(&mut bytes).unwrap(), &shown).unwrap();
        assert_eq!(bytes, after);
    }
}

#[test]
fn items_the_new_class_cant_wear_are_named() {
    let data = game_data();
    let tables = data.tables().unwrap();
    // Item 7 is for classes 2 and 15, and for females of race 1 and 3.
    let bytes = edited(|r| {
        r.set_sex(2);
        r.set_worn(
            3,
            Item {
                id: 7,
                ..Item::default()
            },
        )
        .unwrap();
    });
    let r = Record::new(&bytes).unwrap();
    assert_eq!(unfit_items(&r, tables, 1), [7]);
    assert!(unfit_items(&r, tables, 15).is_empty());
}
