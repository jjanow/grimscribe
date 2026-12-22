use super::*;
use crate::record::{RECORD_SIZE, SPIRIT, VITALITY};

type Bytes = [u8; RECORD_SIZE];

/// Every byte is 0x55 except the conditions: bars at 40 of 100, the rest at 0 with a message number that isn't.
fn record(alive: bool) -> Bytes {
    let mut bytes = [0x55; RECORD_SIZE];
    let mut r = RecordMut::new(&mut bytes).unwrap();
    r.set_alive(alive);
    for n in 1..=LAST_CONDITION {
        let bar = n <= MAGIC;
        r.set_condition_minimum(n, 0).unwrap();
        r.set_condition_maximum(n, 100).unwrap();
        r.set_condition_current(n, if bar { 40 } else { 0 })
            .unwrap();
        r.set_condition_timer(n, [10, 3, 7, 8, 9]).unwrap();
    }
    bytes
}

fn edit(bytes: &mut Bytes, f: impl FnOnce(&mut RecordMut<'_>) -> Result<(), FieldError>) {
    f(&mut RecordMut::new(bytes).unwrap()).unwrap();
}

/// `(offset, new byte)` of everything that differs.
fn diff(before: &Bytes, after: &Bytes) -> Vec<(usize, u8)> {
    (0..RECORD_SIZE)
        .filter(|&i| before[i] != after[i])
        .map(|i| (i, after[i]))
        .collect()
}

fn changes(
    before: &Bytes,
    f: impl FnOnce(&mut RecordMut<'_>) -> Result<(), FieldError>,
) -> Vec<(usize, u8)> {
    let mut after = *before;
    edit(&mut after, f);
    diff(before, &after)
}

fn at(n: usize) -> usize {
    0x40 + 11 * n
}

/// What the game sets to 0 once no condition is left.
fn effects() -> Vec<(usize, u8)> {
    [0x39, 0x3E]
        .into_iter()
        .chain((0..12).map(|n| 0x197 + 4 * n))
        .chain((0..17).map(|n| 0x1C8 + 4 * n))
        .map(|i| (i, 0))
        .collect()
}

fn sorted(mut v: Vec<(usize, u8)>) -> Vec<(usize, u8)> {
    v.sort_unstable();
    v
}

#[test]
fn filling_writes_only_the_current_value() {
    let r = record(true);
    for n in [HITPOINTS, SPIRIT, VITALITY, MAGIC] {
        assert_eq!(changes(&r, |r| fill(r, n)), [(at(n), 100)]);
    }
    assert_eq!(
        changes(&r, fill_all),
        [1, 2, 3, 4].map(|n| (at(n), 100)).to_vec()
    );
}

#[test]
fn filling_never_lowers_and_leaves_the_dead_alone() {
    let mut r = record(true);
    edit(&mut r, |r| r.set_condition_current(MAGIC, 120));
    assert_eq!(changes(&r, |r| fill(r, MAGIC)), []);
    assert_eq!(changes(&record(false), fill_all), []);
}

#[test]
fn clearing_the_last_condition_forgets_its_effects() {
    for n in AILMENTS {
        let mut r = record(true);
        edit(&mut r, |r| r.set_condition_current(n, 30));
        let mut expected = effects();
        expected.extend([(at(n), 0), (at(n) + 9, 0), (at(n) + 10, 0)]);
        assert_eq!(changes(&r, |r| clear(r, n)), sorted(expected), "{n}");
    }
}

#[test]
fn clearing_one_of_two_leaves_the_other_and_the_effects() {
    let mut r = record(true);
    edit(&mut r, |r| {
        r.set_condition_current(POISON, 300)?;
        r.set_condition_current(CURSE, 5)
    });
    let p = at(POISON);
    assert_eq!(
        changes(&r, |r| clear(r, POISON)),
        [(p, 0), (p + 1, 0), (p + 9, 0), (p + 10, 0)]
    );
}

#[test]
fn clearing_what_isnt_there_changes_nothing() {
    let r = record(true);
    assert_eq!(changes(&r, |r| clear(r, POISON)), []);
    assert_eq!(changes(&r, clear_all), []);
    let mut bytes = r;
    let mut r = RecordMut::new(&mut bytes).unwrap();
    assert_eq!(clear(&mut r, 31), Err(FieldError::NoSuchNumber));
    assert_eq!(fill(&mut r, 0), Err(FieldError::NoSuchNumber));
}

#[test]
fn clearing_all_spares_the_load_and_the_spells_at_work() {
    let mut r = record(true);
    for n in ENCUMBRANCE..=LAST_CONDITION {
        edit(&mut r, |r| r.set_condition_current(n, 30));
    }
    let expected = AILMENTS
        .into_iter()
        .flat_map(|n| [(at(n), 0), (at(n) + 9, 0), (at(n) + 10, 0)])
        .collect();
    assert_eq!(changes(&r, clear_all), sorted(expected));

    edit(&mut r, clear_all);
    let left: Vec<usize> = (ENCUMBRANCE..=LAST_CONDITION)
        .filter(|&n| has(&Record::new(&r).unwrap(), n))
        .collect();
    assert_eq!(left, [5, 23, 25, 26, 27, 28, 29, 30]);
}

#[test]
fn reviving_writes_the_flag_the_days_and_the_hitpoints() {
    let mut r = record(false);
    edit(&mut r, |r| r.set_condition_current(HITPOINTS, -18));
    assert_eq!(
        changes(&r, revive),
        [
            (0x18, r[0x18] | 1),
            (0x30, 0),
            (at(HITPOINTS), 100),
            (at(HITPOINTS) + 1, 0)
        ]
    );
    assert_eq!(changes(&record(true), revive), []);

    edit(&mut r, |r| r.set_condition_maximum(HITPOINTS, 0));
    edit(&mut r, revive);
    let hitpoints = Record::new(&r).unwrap().condition(HITPOINTS).unwrap();
    assert_eq!(hitpoints.current, 1);
}

#[test]
fn everything_is_all_three_and_only_once() {
    let mut r = record(false);
    edit(&mut r, |r| r.set_condition_current(LYCANTHROPY, 30));
    assert!(needs_healing(&Record::new(&r).unwrap()));
    let l = at(LYCANTHROPY);
    let mut expected = effects();
    expected.extend([(0x18, r[0x18] | 1), (0x30, 0)]);
    expected.extend([1, 2, 3, 4].map(|n| (at(n), 100)));
    expected.extend([(l, 0), (l + 9, 0), (l + 10, 0)]);
    assert_eq!(changes(&r, everything), sorted(expected));

    edit(&mut r, everything);
    assert!(!needs_healing(&Record::new(&r).unwrap()));
    assert_eq!(changes(&r, everything), []);
}
