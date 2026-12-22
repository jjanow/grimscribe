use super::*;
use std::io::Write;
use std::path::Path;

// Offsets here are written out from docs/format.md instead of taken from the code under test.
const GAME_AT: usize = 0x4063;
const DISMISSED_AT: usize = 0x13018;
const LIST_AT: usize = 0x20EE5;

/// Small fixed-seed generator (xorshift), so a failure repeats.
struct Random(u64);

impl Random {
    fn next(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize
    }

    fn below(&mut self, end: usize) -> usize {
        self.next() % end
    }
}

/// Builds a save from nothing. Bytes of unknown meaning are noise, so touching one shows.
struct Fixture {
    containers: Vec<[u8; 8]>,
    /// Cell id, and the 12-byte record if there is one.
    map: Vec<(u16, Option<[u8; 12]>)>,
}

impl Fixture {
    fn empty() -> Self {
        Self {
            containers: Vec::new(),
            map: Vec::new(),
        }
    }

    /// Filled bags, the mods' page records, and both kinds of map change.
    fn filled() -> Self {
        let mut containers = Vec::new();
        for bag in 1..=16_u8 {
            // Plain, critical and identified items in every bag the game has.
            for bits in 0..4 {
                containers.push([bag, 1, bits, 1, 0xAA, 0x55, 0, bag << 2 | bits]);
            }
        }
        for page in 0xF0..=0xFF {
            containers.push([page, 2, 0, 9, 1, 2, 3, page]);
        }
        let map = (0..40_u8)
            .map(|i| {
                // A zero inside the record must not be taken for the "no record" mark.
                let record = [i + 1, 0, 0, 7, 0, 0, 0, i, 0, 0, 0, 0x24];
                (u16::from(i) * 300, (i % 3 != 0).then_some(record))
            })
            .collect();
        Self { containers, map }
    }

    fn build(&self) -> Vec<u8> {
        let mut noise = Random(0x5EED_1234_5678);
        let mut b: Vec<u8> = (0..LIST_AT).map(|_| noise.next() as u8).collect();
        b[..0x4E].fill(0);
        write(&mut b, 0x00, b"3.0.0.0-R");
        write(&mut b, 0x10, b"QUICKSAVE");
        write(&mut b, 0x24, b"HERALDS");
        write(&mut b, 0x34, b"MON JAN 01 00:00:00 2024\n");
        for slot in 0..8_u8 {
            let at = GAME_AT + usize::from(slot) * 0x43C;
            character(&mut b[at..at + 0x43C], slot + 1, 0x43, 0);
        }
        // Slot 5 is dead: not alive, no hitpoints, three days gone.
        let dead = &mut b[GAME_AT + 5 * 0x43C..][..0x43C];
        character(dead, 6, 0x42, 0);
        dead[0x30] = 3;
        write(dead, 0x4B, &[0, 0]);
        // Slot 7 is a recruited NPC.
        character(&mut b[GAME_AT + 7 * 0x43C..][..0x43C], 8, 0x3080_0473, 21);
        // A dismissed character waits in the second place of the first world block, with its id cleared.
        character(&mut b[DISMISSED_AT + 0x43C..][..0x43C], 0, 0x43, 0);
        write(&mut b, GAME_AT + 0xA389, &1234_i32.to_le_bytes());

        b.extend((self.containers.len() as u32).to_le_bytes());
        b.extend(self.containers.iter().flatten());
        b.extend((self.map.len() as u32).to_le_bytes());
        for (cell, record) in &self.map {
            b.extend(cell.to_le_bytes());
            match record {
                Some(record) => b.extend(record),
                None => b.push(0),
            }
        }
        fix_up(&mut b);
        b
    }
}

fn write(b: &mut [u8], at: usize, value: &[u8]) {
    b[at..at + value.len()].copy_from_slice(value);
}

fn character(r: &mut [u8], id: u8, flags: u32, npc: u8) {
    write(r, 0, &[id, 0, 0, 0]);
    write(r, 4, b"TESTER\0");
    write(r, 0x18, &flags.to_le_bytes());
    r[0x3F7] = npc;
    write(r, 0x41E, b"GRIMOIRE 1.0\0");
}

/// Makes length and checksum right for whatever the bytes are.
pub(crate) fn fix_up(b: &mut [u8]) {
    let length = b.len() as u32;
    write(b, 0x56, &length.to_le_bytes());
    let sum = b[GAME_AT..]
        .iter()
        .fold(0_u32, |sum, &x| sum.wrapping_add(x.into()));
    write(b, 0x52, &sum.to_le_bytes());
}

/// A save with bags, map changes and noise everywhere else, for tests of other modules.
pub(crate) fn fixture() -> Vec<u8> {
    Fixture::filled().build()
}

fn all_fixtures() -> [Vec<u8>; 4] {
    let only_containers = Fixture {
        map: Vec::new(),
        ..Fixture::filled()
    };
    let only_map = Fixture {
        containers: Vec::new(),
        ..Fixture::filled()
    };
    [
        Fixture::empty(),
        only_containers,
        only_map,
        Fixture::filled(),
    ]
    .map(|f| f.build())
}

fn problem_of(bytes: Vec<u8>) -> Option<Problem> {
    Save::open(bytes).expect("opens").problem()
}

// ---- Round trip and setters, shared by fixtures and real saves ----

/// Turns a field's bits all on or all off.
type Set = Box<dyn Fn(&mut Save, bool)>;
type SetRecord = Box<dyn Fn(&mut RecordMut<'_>, bool)>;

/// A setter with the bits it may touch: `mask` over the bytes at `at`. `apply(_, true)` must turn all of them
/// on and `apply(_, false)` all of them off, which pins both the place and the width of the field.
struct Edit {
    name: String,
    at: usize,
    mask: Vec<u8>,
    apply: Set,
}

fn record_edits(slot: usize) -> Vec<Edit> {
    let mut edits = Vec::new();
    let mut add = |name: String, at: usize, mask: Vec<u8>, set: SetRecord| {
        edits.push(Edit {
            name: format!("character {slot}: {name}"),
            at: GAME_AT + slot * 0x43C + at,
            mask,
            apply: Box::new(move |save, on| set(&mut save.character_mut(slot).unwrap(), on)),
        });
    };
    /// All bits on is the largest unsigned and -1 as a signed number.
    macro_rules! whole {
        ($($set:ident: $ty:ty = $at:literal;)*) => {$(
            add(stringify!($set).into(), $at, vec![0xFF; size_of::<$ty>()],
                Box::new(|r, on| r.$set(if on { !0 } else { 0 })));
        )*};
    }
    whole! {
        set_id: u32 = 0x000;
        set_flags: u32 = 0x018;
        set_age: u16 = 0x028;
        set_race: u8 = 0x02A;
        set_sex: u8 = 0x02B;
        set_class: u8 = 0x02C;
        set_subtype: u8 = 0x02D;
        set_level: u8 = 0x02E;
        set_times_raised: u8 = 0x02F;
        set_days_dead: u8 = 0x030;
        set_portrait: u8 = 0x3EC;
        set_npc_number: u8 = 0x3F7;
        set_spells_to_learn: i16 = 0x3F8;
        set_old_age: u16 = 0x402;
        set_experience: u32 = 0x404;
        set_next_level_experience: u32 = 0x408;
        set_bonus_points: i16 = 0x414;
        set_martial_points: i16 = 0x418;
        set_physical_points: i16 = 0x41A;
        set_mental_points: i16 = 0x41C;
    }
    /// Like `whole`, for a numbered field.
    macro_rules! numbered {
        ($n:ident, $set:ident, $at:expr, $mask:expr, $on:expr, $off:expr) => {
            add(
                format!("{} {}", stringify!($set), $n),
                $at,
                $mask.to_vec(),
                Box::new(move |r, on| r.$set($n, if on { $on } else { $off }).unwrap()),
            )
        };
    }
    add(
        "set_alive".into(),
        0x18,
        vec![0x01],
        Box::new(|r, on| r.set_alive(on)),
    );
    add(
        "set_in_party".into(),
        0x18,
        vec![0x02],
        Box::new(|r, on| r.set_in_party(on)),
    );
    add(
        "set_recruited".into(),
        0x18,
        vec![0x30],
        Box::new(|r, on| r.set_recruited(on)),
    );
    for n in 0..=5 {
        numbered!(n, set_craft, 0x1B, [1 << n], true, false);
    }
    for n in 1..=30 {
        let at = 0x40 + 11 * n;
        numbered!(n, set_condition_current, at, [0xFF; 2], -1, 0);
        numbered!(n, set_condition_minimum, at + 2, [0xFF; 2], -1, 0);
        numbered!(n, set_condition_maximum, at + 4, [0xFF; 2], -1, 0);
        numbered!(n, set_condition_timer, at + 6, [0xFF; 5], [0xFF; 5], [0; 5]);
    }
    for n in 1..=11 {
        let at = 0x195 + 4 * n;
        numbered!(n, set_attribute_base, at, [0xFF], 0xFF, 0);
        numbered!(
            n,
            set_attribute_percent,
            at + 1,
            [0xFF; 2],
            [0xFF; 2],
            [0; 2]
        );
        numbered!(n, set_attribute_item_bonus, at + 3, [0xFF], -1, 0);
    }
    for n in 0..=49 {
        let at = 0x209 + 4 * n;
        numbered!(n, set_skill_base, at, [0xFF], -1, 0);
        numbered!(n, set_skill_item_bonus, at + 1, [0xFF], -1, 0);
        numbered!(n, set_skill_other_bonus, at + 2, [0xFF], -1, 0);
        numbered!(n, set_skill_category, at + 3, [0x03], 3, 0);
        numbered!(n, set_skill_training, at + 3, [0x7C], 31, 0);
        numbered!(n, set_skill_improved, at + 3, [0x80], true, false);
    }
    for n in 0..=10 {
        let at = 0x2DD + 12 * n;
        let (full, none) = (Item::from_bytes([0xFF; 8]), Item::default());
        numbered!(n, set_worn, at, [0xFF; 8], full, none);
        numbered!(n, set_worn_extra, at - 4, [0xFF; 4], [0xFF; 4], [0; 4]);
    }
    for id in 1..=199 {
        numbered!(
            id,
            set_knows_spell,
            0x35D + id / 8,
            [1 << (id % 8)],
            true,
            false
        );
    }
    for class in 1..=16 {
        let bit = class - 1;
        numbered!(
            class,
            set_former_profession,
            0x3FC + bit / 8,
            [1 << (bit % 8)],
            true,
            false
        );
    }
    edits
}

fn save_edits() -> Vec<Edit> {
    let mut edits = vec![Edit {
        name: "set_gold".into(),
        at: GAME_AT + 0xA389,
        mask: vec![0xFF; 4],
        apply: Box::new(|s, on| s.set_gold(if on { -1 } else { 0 }).unwrap()),
    }];
    for slot in 0..100 {
        edits.push(Edit {
            name: format!("set_party_item {slot}"),
            at: GAME_AT + 0x48F0 + 8 * slot,
            mask: vec![0xFF; 8],
            apply: Box::new(move |s, on| {
                let item = Item::from_bytes([if on { 0xFF } else { 0 }; 8]);
                s.set_party_item(slot, item).unwrap();
            }),
        });
    }
    edits
}

/// Runs one edit both ways on `save`, comparing the whole buffer each time, then puts the old bytes back.
/// With `write_out`, the bytes to write are compared too: they may differ only in the field and the checksum.
fn check_edit(save: &mut Save, original: &[u8], edit: &Edit, write_out: bool) {
    let mut expected = original.to_vec();
    let old_sum = u32::from_le_bytes(original[0x52..0x56].try_into().unwrap());
    for on in [true, false] {
        (edit.apply)(save, on);
        let mut sum = old_sum;
        for (i, mask) in edit.mask.iter().enumerate() {
            let old = original[edit.at + i];
            let new = if on { old | mask } else { old & !mask };
            expected[edit.at + i] = new;
            sum = sum.wrapping_sub(old.into()).wrapping_add(new.into());
        }
        assert!(
            save.bytes == expected,
            "{} ({on}) touched other bytes",
            edit.name
        );
        if write_out {
            let mut file = expected.clone();
            write(&mut file, 0x52, &sum.to_le_bytes());
            assert!(
                save.to_bytes().unwrap() == file,
                "{} ({on}): wrong file",
                edit.name
            );
        }
    }
    save.bytes.copy_from_slice(original);
}

fn check_round_trip(original: &[u8]) {
    let save = Save::open(original.to_vec()).unwrap();
    assert_eq!(save.problem(), None);
    assert!(save.to_bytes().unwrap() == original, "round trip differs");
}

fn check_setters(original: &[u8]) {
    let mut save = Save::open(original.to_vec()).unwrap();
    for slot in 0..8 {
        for edit in record_edits(slot) {
            check_edit(&mut save, original, &edit, slot == 0);
        }
        // The name's rule depends on the old name; record.rs tests it byte by byte.
        let at = GAME_AT + slot * 0x43C + 4;
        save.character_mut(slot)
            .unwrap()
            .set_name("RENAMED")
            .unwrap();
        let file = save.to_bytes().unwrap();
        assert!(file[..0x52] == original[..0x52] && file[0x56..at] == original[0x56..at]);
        assert!(file[at + 20..] == original[at + 20..]);
        let reopened = Save::open(file).unwrap();
        assert_eq!(reopened.problem(), None);
        assert_eq!(reopened.character(slot).unwrap().name(), "RENAMED");
        save.bytes.copy_from_slice(original);
    }
    for edit in save_edits() {
        check_edit(&mut save, original, &edit, true);
    }
}

/// Reads everything there is to read.
fn read_all(save: &Save) {
    let _ = (save.comment(), save.party_name(), save.date(), save.gold());
    for slot in 0..8 {
        let r = save.character(slot).unwrap();
        let _ = (r.name(), r.game_mark(), r.flags());
    }
    let _ = (0..100).filter_map(|n| save.party_item(n)).count();
    let _ = save.container_items().filter(|i| i.is_mod_page()).count();
}

// ---- Fixtures ----

#[test]
fn unchanged_round_trip_is_identical() {
    for bytes in all_fixtures() {
        check_round_trip(&bytes);
    }
}

#[test]
fn setters_change_only_their_own_bytes_and_the_checksum() {
    check_setters(&Fixture::filled().build());
}

#[test]
fn header_gold_and_people_are_read() {
    let mut save = Save::open(Fixture::filled().build()).unwrap();
    assert_eq!(save.comment(), "QUICKSAVE");
    assert_eq!(save.party_name(), "HERALDS");
    assert_eq!(save.date(), "MON JAN 01 00:00:00 2024");
    assert_eq!(save.gold(), 1234);
    save.set_gold(0x0102_0304).unwrap();
    assert_eq!(save.bytes[GAME_AT + 0xA389..][..4], [4, 3, 2, 1]);

    let healthy = save.character(0).unwrap();
    assert_eq!((healthy.id(), healthy.name().as_str()), (1, "TESTER"));
    assert!(healthy.is_alive() && healthy.is_in_party() && !healthy.is_recruited());
    assert_eq!(healthy.game_mark(), "GRIMOIRE 1.0");
    let dead = save.character(5).unwrap();
    assert!(!dead.is_alive() && dead.is_in_party());
    assert_eq!(dead.days_dead(), 3);
    assert_eq!(dead.condition(crate::record::HITPOINTS).unwrap().current, 0);
    let npc = save.character(7).unwrap();
    assert!(npc.is_recruited() && npc.is_alive());
    assert_eq!(npc.npc_number(), 21);
}

#[test]
fn slots_outside_the_save_are_refused() {
    let mut save = Save::open(Fixture::empty().build()).unwrap();
    for slot in [8, usize::MAX] {
        assert!(save.character(slot).is_none());
        assert_eq!(save.character_mut(slot).err(), Some(EditError::NoSuchSlot));
    }
    for slot in [100, usize::MAX] {
        assert!(save.party_item(slot).is_none());
        let result = save.set_party_item(slot, Item::default());
        assert_eq!(result, Err(EditError::NoSuchSlot));
    }
}

#[test]
fn containers_and_mod_pages_survive_edits() {
    let fixture = Fixture::filled();
    let original = fixture.build();
    let mut save = Save::open(original.clone()).unwrap();
    save.set_gold(99_999).unwrap();
    let item = Item::from_bytes([1, 2, 3, 4, 5, 6, 7, 8]);
    save.set_party_item(99, item).unwrap();
    let mut dead = save.character_mut(5).unwrap();
    dead.set_name("RAISED").unwrap();
    dead.set_alive(true);

    let file = save.to_bytes().unwrap();
    assert!(file[LIST_AT..] == original[LIST_AT..]);
    // The dismissed character's block and the rest of the world.
    assert!(file[DISMISSED_AT..LIST_AT] == original[DISMISSED_AT..LIST_AT]);
    let reopened = Save::open(file).unwrap();
    assert_eq!(reopened.problem(), None);
    assert_eq!(reopened.party_item(99), Some(item));
    let items: Vec<_> = reopened.container_items().map(Item::to_bytes).collect();
    assert_eq!(items, fixture.containers);
    assert_eq!(reopened.container_items().len(), 80);
    let pages = reopened.container_items().filter(|i| i.is_mod_page());
    assert_eq!(pages.count(), 16);
}

#[test]
fn unusable_files_are_refused() {
    let good = Fixture::filled().build();
    for length in [0, 1, 0x0F, 0x10, 0x56, 0x4063, LIST_AT - 1] {
        let refused = Save::open(good[..length].to_vec()).unwrap_err();
        assert_eq!(refused, Refused::TooShort { length });
    }
    for version in [
        &b"3.0.0.1-R"[..],
        b"2.0.0.0-R",
        b"3.0.0.0-RX",
        b"\0",
        b"\xFF",
    ] {
        let mut bytes = good.clone();
        // Everything else is wrong too: the version is looked at first.
        bytes.pop();
        write(&mut bytes, 0, version);
        let refused = Save::open(bytes).unwrap_err();
        assert!(
            matches!(refused, Refused::WrongVersion { .. }),
            "{version:?}"
        );
        assert!(refused.to_string().contains(VERSION));
    }
}

/// Damage, and the test for the problem it must give.
type Damage = (&'static str, fn(&mut Vec<u8>), fn(Problem) -> bool);

#[test]
fn damaged_files_open_read_only() {
    let containers = |p| p == Problem::Containers;
    let map = |p| p == Problem::MapChanges;
    // In the filled fixture 80 records follow the count, so the map changes' count is here.
    const MAP_AT: usize = LIST_AT + 4 + 80 * 8;
    fn count(b: &mut [u8], at: usize, count: u32) {
        write(b, at, &count.to_le_bytes());
        fix_up(b);
    }
    fn cut(b: &mut Vec<u8>, length: usize) {
        b.truncate(length);
        fix_up(b);
    }
    fn extend(b: &mut Vec<u8>) {
        b.push(0);
        fix_up(b);
    }
    let table: &[Damage] = &[
        (
            "one byte short",
            |b| b.truncate(b.len() - 1),
            |p| matches!(p, Problem::Length { .. }),
        ),
        (
            "one byte more",
            |b| b.push(0),
            |p| matches!(p, Problem::Length { .. }),
        ),
        (
            "wrong length",
            |b| b[0x59] = 0xFF,
            |p| matches!(p, Problem::Length { .. }),
        ),
        (
            "wrong length and checksum",
            |b| b[0x52..0x5A].fill(0xFF),
            |p| matches!(p, Problem::Length { .. }),
        ),
        (
            "wrong checksum",
            |b| b[0x52] ^= 1,
            |p| matches!(p, Problem::Checksum { .. }),
        ),
        (
            "changed byte",
            |b| b[0x5000] ^= 1,
            |p| matches!(p, Problem::Checksum { .. }),
        ),
        (
            "changed last byte",
            |b| *b.last_mut().unwrap() ^= 1,
            |p| matches!(p, Problem::Checksum { .. }),
        ),
        ("no container count", |b| cut(b, LIST_AT), containers),
        (
            "half a container count",
            |b| cut(b, LIST_AT + 3),
            containers,
        ),
        (
            "containers past the end",
            |b| count(b, LIST_AT, 5000),
            containers,
        ),
        (
            "container count that overflows 32 bits",
            |b| count(b, LIST_AT, 0x2000_0000),
            containers,
        ),
        (
            "largest container count",
            |b| count(b, LIST_AT, u32::MAX),
            containers,
        ),
        ("no map count", |b| cut(b, MAP_AT), map),
        ("half a map count", |b| cut(b, MAP_AT + 2), map),
        ("a map change too few", |b| count(b, MAP_AT, 39), map),
        ("a map change too many", |b| count(b, MAP_AT, 41), map),
        ("largest map count", |b| count(b, MAP_AT, u32::MAX), map),
        ("map record cut short", |b| cut(b, b.len() - 1), map),
        ("bytes behind the map changes", extend, map),
    ];
    for (name, damage, expected) in table {
        let mut bytes = Fixture::filled().build();
        damage(&mut bytes);
        let mut save = Save::open(bytes.clone()).expect(name);
        let problem = save.problem().expect(name);
        assert!(expected(problem), "{name}: {problem:?}");
        assert!(save.is_read_only() && !problem.to_string().is_empty());

        // Looking works, changing and writing don't.
        read_all(&save);
        let refused = EditError::ReadOnly(problem);
        assert_eq!(save.set_gold(1), Err(refused.clone()));
        assert_eq!(
            save.set_party_item(0, Item::default()),
            Err(refused.clone())
        );
        assert_eq!(save.character_mut(0).err(), Some(refused.clone()));
        assert_eq!(save.to_bytes(), Err(refused));
        assert!(save.bytes == bytes);
    }
}

#[test]
fn output_that_does_not_verify_is_not_given_out() {
    let mut save = Save::open(Fixture::filled().build()).unwrap();
    save.bytes[LIST_AT] += 1;
    assert!(matches!(save.to_bytes(), Err(EditError::SelfCheck(_))));
}

#[test]
fn truncation_never_panics() {
    let good = Fixture::filled().build();
    // Every length through the lists, and steps through the fixed blocks.
    let lengths = (LIST_AT - 20..good.len()).chain((0..LIST_AT).step_by(997));
    for length in lengths {
        let mut bytes = good[..length].to_vec();
        if length < LIST_AT {
            assert!(Save::open(bytes).is_err());
            continue;
        }
        let problem = problem_of(bytes.clone());
        assert!(matches!(problem, Some(Problem::Length { .. })));
        // With length and checksum made right, the structure check alone must find it.
        fix_up(&mut bytes);
        let save = Save::open(bytes).unwrap();
        assert!(save.is_read_only(), "cut to {length}");
        read_all(&save);
    }
}

#[test]
fn random_damage_never_panics() {
    let good = Fixture::filled().build();
    let mut random = Random(0x0BAD_CAFE_F00D);
    let (mut opened, mut writable) = (0, 0);
    for round in 0..600 {
        let mut bytes = good.clone();
        for _ in 0..=random.below(4) {
            // Mostly in the header and the lists, where the structure is.
            let at = match random.below(4) {
                0 => random.below(0x5A),
                1 => random.below(good.len()),
                _ => LIST_AT + random.below(good.len() - LIST_AT),
            };
            bytes[at] ^= 1 << random.below(8);
        }
        if round % 4 != 0 {
            fix_up(&mut bytes);
        }
        let Ok(mut save) = Save::open(bytes.clone()) else {
            continue;
        };
        opened += 1;
        read_all(&save);
        if save.is_read_only() {
            assert!(save.to_bytes().is_err() && save.set_gold(0).is_err());
        } else {
            writable += 1;
            assert!(save.to_bytes().unwrap() == bytes);
        }
    }
    // The damage must reach past the first checks for this to mean anything.
    assert!(
        writable > 50 && opened - writable > 50,
        "{opened} {writable}"
    );
}

// ---- Real saves ----

/// Runs on the `.SVG` files in the folder `GRIMOIRE_SAVES` names. They are only read.
#[test]
fn real_saves() {
    // Straight to stderr: the test runner hides what a passing test prints.
    let mut log = std::io::stderr();
    let Some(folder) = std::env::var_os("GRIMOIRE_SAVES") else {
        writeln!(log, "real_saves SKIPPED: GRIMOIRE_SAVES is not set").unwrap();
        return;
    };
    let mut count = 0;
    for file in std::fs::read_dir(Path::new(&folder)).unwrap() {
        let path = file.unwrap().path();
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
        {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        check_round_trip(&bytes);
        check_setters(&bytes);
        let save = Save::open(bytes).unwrap();
        read_all(&save);
        // After a dismissal the party has fewer than eight, and the last places are empty.
        let party: Vec<_> = (0..8).map(|n| save.character(n).unwrap()).collect();
        let size = party.iter().take_while(|c| !c.is_empty()).count();
        assert!(size > 0);
        for (place, character) in party.iter().enumerate() {
            assert_eq!(character.is_empty(), place >= size);
            assert_eq!(character.is_in_party(), place < size);
            assert!(place >= size || character.game_mark() == "GRIMOIRE 1.0");
        }
        let recruited = (0..8).filter(|&n| save.character(n).unwrap().is_recruited());
        writeln!(
            log,
            "real_saves: {} passed, {} container records, {} recruited",
            path.file_name().unwrap().display(),
            save.container_items().len(),
            recruited.count()
        )
        .unwrap();
        count += 1;
    }
    assert!(count > 0, "no .SVG files in GRIMOIRE_SAVES");
}
