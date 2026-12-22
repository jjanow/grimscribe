use super::*;

/// A record whose bytes all differ from their neighbours, so a getter reading the wrong place shows.
fn patterned() -> Vec<u8> {
    (0..RECORD_SIZE).map(|i| (i * 7 + i / 256) as u8).collect()
}

fn named(field: &[u8; NAME_SIZE]) -> Vec<u8> {
    let mut bytes = patterned();
    bytes[4..0x18].copy_from_slice(field);
    bytes
}

/// Sets the name and returns the 20 name bytes, after checking that nothing else changed.
fn rename(field: &[u8; NAME_SIZE], name: &str) -> Vec<u8> {
    let before = named(field);
    let mut after = before.clone();
    let mut record = RecordMut::new(&mut after).unwrap();
    record.set_name(name).unwrap();
    assert_eq!(record.view().name(), name);
    assert_eq!(after[..4], before[..4]);
    assert_eq!(after[0x18..], before[0x18..]);
    after[4..0x18].to_vec()
}

#[test]
fn only_a_whole_record_is_accepted() {
    for len in [0, RECORD_SIZE - 1, RECORD_SIZE + 1] {
        assert!(Record::new(&vec![0; len]).is_none());
        assert!(RecordMut::new(&mut vec![0; len]).is_none());
    }
    assert!(Record::new(&patterned()).is_some());
}

#[test]
fn a_shorter_name_clears_only_the_old_name() {
    assert_eq!(
        rename(b"LONGNAME\0junkjunk\0\0\0", "ABC"),
        b"ABC\0\0\0\0\0\0junkjunk\0\0\0"
    );
}

#[test]
fn a_longer_name_overwrites_only_what_it_needs() {
    assert_eq!(
        rename(b"ABC\0junkjunkjunk\0\0\0\0", "LONGER"),
        b"LONGER\0kjunkjunk\0\0\0\0"
    );
    assert_eq!(
        rename(b"ABC\0junkjunkjunk\0\0\0\0", "NINETEEN LETTERS XY"),
        b"NINETEEN LETTERS XY\0"
    );
}

#[test]
fn a_name_without_an_ending_zero_is_handled() {
    let field = b"TWENTY LETTERS HERE!";
    assert_eq!(
        Record::new(&named(field)).unwrap().name(),
        "TWENTY LETTERS HERE!"
    );
    assert_eq!(
        rename(field, "X"),
        b"X\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0"
    );
}

#[test]
fn names_that_do_not_fit_are_refused_unchanged() {
    let before = patterned();
    for (name, error) in [
        ("", FieldError::NameEmpty),
        ("TWENTY LETTERS HERE!", FieldError::NameTooLong),
        ("ZO\u{cb}", FieldError::NameCharacter('\u{cb}')),
        ("A\0B", FieldError::NameCharacter('\0')),
        ("A\nB", FieldError::NameCharacter('\n')),
        ("A\u{7f}", FieldError::NameCharacter('\u{7f}')),
    ] {
        let mut after = before.clone();
        let result = RecordMut::new(&mut after).unwrap().set_name(name);
        assert_eq!(result, Err(error), "{name:?}");
        assert_eq!(after, before);
    }
}

#[test]
fn getters_read_the_documented_bytes() {
    let bytes = patterned();
    let r = Record::new(&bytes).unwrap();
    let u8_at = |at: usize| bytes[at];
    let u16_at = |at: usize| u16::from(bytes[at]) | u16::from(bytes[at + 1]) << 8;
    let i16_at = |at: usize| u16_at(at) as i16;
    let u32_at = |at: usize| u32::from(u16_at(at)) | u32::from(u16_at(at + 2)) << 16;

    assert_eq!(r.id(), u32_at(0));
    assert_eq!(r.flags(), u32_at(0x18));
    assert_eq!(r.age(), u16_at(0x28));
    assert_eq!(
        [r.race(), r.sex(), r.class(), r.subtype()],
        bytes[0x2A..0x2E]
    );
    assert_eq!(
        [r.level(), r.times_raised(), r.days_dead()],
        bytes[0x2E..0x31]
    );
    for n in 1..=30 {
        let at = 0x40 + 11 * n;
        let c = r.condition(n).unwrap();
        assert_eq!(
            (c.current, c.minimum, c.maximum),
            (i16_at(at), i16_at(at + 2), i16_at(at + 4))
        );
        assert_eq!(c.timer, bytes[at + 6..at + 11]);
    }
    for n in 1..=11 {
        let at = 0x195 + 4 * n;
        let a = r.attribute(n).unwrap();
        assert_eq!(
            [a.base, a.percent[0], a.percent[1], a.item_bonus as u8],
            bytes[at..at + 4]
        );
    }
    for n in 0..=49 {
        let at = 0x209 + 4 * n;
        let s = r.skill(n).unwrap();
        let flags = s.category | s.training << 2 | u8::from(s.improved) << 7;
        assert_eq!(
            [s.base as u8, s.item_bonus as u8, s.other_bonus as u8, flags],
            bytes[at..at + 4]
        );
        assert!(s.category < 4 && s.training < 32);
    }
    for n in 0..=10 {
        let at = 0x2DD + 12 * n;
        let item = r.worn(n).unwrap();
        assert_eq!(item.id, u16_at(at));
        assert_eq!([item.charges, item.quantity], bytes[at + 2..at + 4]);
        assert_eq!(item.flags, u32_at(at + 4));
        if n < 10 {
            assert_eq!(r.worn_extra(n).unwrap(), bytes[at + 8..at + 12]);
        }
    }
    for id in 1..=199 {
        let bit = bytes[0x35D + id / 8] >> (id % 8) & 1;
        assert_eq!(r.knows_spell(id), Some(bit == 1));
    }
    for class in 1..=16 {
        let bit = u16_at(0x3FC) >> (class - 1) & 1;
        assert_eq!(r.former_profession(class), Some(bit == 1));
    }
    assert_eq!(r.portrait(), u8_at(0x3EC));
    assert_eq!(r.npc_number(), u8_at(0x3F7));
    assert_eq!(r.spells_to_learn(), i16_at(0x3F8));
    assert_eq!(r.old_age(), u16_at(0x402));
    assert_eq!(r.experience(), u32_at(0x404));
    assert_eq!(r.next_level_experience(), u32_at(0x408));
    assert_eq!(r.bonus_points(), i16_at(0x414));
    assert_eq!(r.martial_points(), i16_at(0x418));
    assert_eq!(r.physical_points(), i16_at(0x41A));
    assert_eq!(r.mental_points(), i16_at(0x41C));
}

#[test]
fn numbers_the_record_has_no_room_for_are_refused() {
    let before = patterned();
    let r = Record::new(&before).unwrap();
    for n in [0, 31, usize::MAX] {
        assert_eq!(r.condition(n), None);
    }
    for n in [0, 12, usize::MAX] {
        assert_eq!(r.attribute(n), None);
    }
    for n in [50, usize::MAX] {
        assert_eq!(r.skill(n), None);
    }
    for n in [11, usize::MAX] {
        assert_eq!(r.worn(n), None);
    }
    for n in [10, usize::MAX] {
        assert_eq!(r.worn_extra(n), None);
    }
    for n in [0, 200, usize::MAX] {
        assert_eq!(r.knows_spell(n), None);
    }
    for n in [0, 17, usize::MAX] {
        assert_eq!(r.former_profession(n), None);
    }
    for n in [6, usize::MAX] {
        assert_eq!(r.craft(n), None);
    }

    let mut after = before.clone();
    let mut w = RecordMut::new(&mut after).unwrap();
    for result in [
        w.set_condition_current(0, 1),
        w.set_condition_minimum(31, 1),
        w.set_condition_maximum(usize::MAX, 1),
        w.set_condition_timer(31, [1; 5]),
        w.set_attribute_base(0, 1),
        w.set_attribute_percent(12, [1, 1]),
        w.set_attribute_item_bonus(12, 1),
        w.set_skill_base(50, 1),
        w.set_skill_item_bonus(50, 1),
        w.set_skill_other_bonus(50, 1),
        w.set_skill_category(50, 1),
        w.set_skill_training(50, 1),
        w.set_skill_improved(50, true),
        w.set_worn(11, Item::default()),
        w.set_worn_extra(10, [1; 4]),
        w.set_knows_spell(0, true),
        w.set_knows_spell(200, true),
        w.set_former_profession(0, true),
        w.set_former_profession(17, true),
        w.set_craft(6, true),
    ] {
        assert_eq!(result, Err(FieldError::NoSuchNumber));
    }
    assert_eq!(w.set_skill_category(1, 4), Err(FieldError::TooLarge));
    assert_eq!(w.set_skill_training(1, 32), Err(FieldError::TooLarge));
    assert_eq!(after, before);
}

#[test]
fn clearing_recruited_leaves_a_single_bit_alone() {
    let mut bytes = patterned();
    let mut r = RecordMut::new(&mut bytes).unwrap();
    r.set_flags(0x10);
    r.set_recruited(false);
    assert_eq!(r.view().flags(), 0x10);
    r.set_recruited(true);
    assert!(r.view().is_recruited());
    assert_eq!(r.view().flags(), 0x30);
}

#[test]
fn item_bytes_round_trip() {
    let bytes = [0x34, 0x12, 5, 9, 1, 2, 3, 0xF7];
    let item = Item::from_bytes(bytes);
    assert_eq!((item.id, item.charges, item.quantity), (0x1234, 5, 9));
    assert_eq!(item.flags, 0xF703_0201);
    assert!(item.is_critical() && item.is_identified() && item.is_mod_page());
    assert_eq!(item.bag(), 0x3D);
    assert_eq!(item.to_bytes(), bytes);
    assert!(Item::default().is_empty());
}
