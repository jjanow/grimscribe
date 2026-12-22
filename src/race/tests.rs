use super::*;
use crate::rules::tests::game_data;

/// Of the made-up races, 1 has nothing special, and 14 has armour, resistances and a power; see the fixture.
#[test]
fn a_race_brings_its_own_and_gains_stay() {
    let data = game_data();
    let tables = data.tables().unwrap();
    let mut bytes = [0x11; RECORD_SIZE];
    let mut r = RecordMut::new(&mut bytes).unwrap();
    r.set_race(1);
    r.set_class(1);
    for n in 1..=16 {
        r.set_resistance_base(n, 3).unwrap();
    }
    forget(&mut r);
    let before = *r.view().bytes();
    let view = Record::new(&before).unwrap();
    let after = change(&view, tables, 14).unwrap();
    let to = Record::new(&after).unwrap();
    let base = |r: &Record<'_>, n| r.resistance(n).unwrap().base;
    // Race 1 starts at 0, so 3 were gained; the second stops at its limit.
    assert_eq!([1, 2, 3].map(|n| base(&to, n)), [33, 40, 3]);
    assert_eq!(
        (to.natural_armour(), to.old_age(), to.oldest_age()),
        (22, 900, 1000)
    );
    assert_eq!(to.worn_extra(7).unwrap(), [10, 7, 0x11, 22]);
    assert_eq!(to.worn_extra(8), view.worn_extra(8));
    assert_eq!(to.natural_weapon().id, 8);
    assert_eq!(
        (to.power(), to.power_strength(), to.power_other()),
        (5, 1, 12)
    );
    let skill = to.skill(0).unwrap();
    assert_eq!((skill.category, skill.base), (2, 24));
    assert_eq!(to.attribute(4), view.attribute(4));

    // And back: all but the capped one are as before, and the power is gone.
    let back = change(&to, tables, 1).unwrap();
    let back = Record::new(&back).unwrap();
    assert_eq!([1, 2, 3].map(|n| base(&back, n)), [3, 0, 3]);
    assert_eq!((back.power(), back.skill(0).unwrap().category), (0, 0));
}

fn forget(r: &mut RecordMut<'_>) {
    edit::forget_skill(r, 0).unwrap();
}

#[test]
fn unknown_races_are_refused() {
    let data = game_data();
    let mut bytes = [0; RECORD_SIZE];
    let tables = data.tables().unwrap();
    let r = |bytes: &[u8; RECORD_SIZE], race| change(&Record::new(bytes).unwrap(), tables, race);
    assert!(r(&bytes, 1).is_none());
    bytes[0x2A] = 1;
    assert!(r(&bytes, 0).is_none() && r(&bytes, 15).is_none());
    assert!(r(&bytes, 2).is_some());
}
