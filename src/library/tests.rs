use super::*;

/// A Library with these characters, numbered from 1, noise in the numbers behind them, and the first two in party 3.
pub(crate) fn library(names: &[&str]) -> Vec<u8> {
    let mut b = vec![0; LENGTH];
    for (n, name) in names.iter().enumerate() {
        let mut r = RecordMut::new(&mut b[n * RECORD_SIZE..][..RECORD_SIZE]).unwrap();
        r.set_name(name).unwrap();
        r.set_alive(true);
        r.set_library_number(n as u32 + 1);
        r.set_race(1);
        r.set_class(2);
        r.set_sex(1);
        r.set_level(1);
        r.set_next_level_experience(1000);
        for a in 1..=11 {
            r.set_attribute_base(a, 50).unwrap();
        }
        for c in 1..=4 {
            r.set_condition_maximum(c, 30).unwrap();
            r.set_condition_current(c, 30).unwrap();
        }
    }
    let count = names.len() as u32;
    b[LAST_NUMBER..LAST_NUMBER + 4].copy_from_slice(&count.to_le_bytes());
    for n in 0..PARTIES {
        let at = PARTY + n * PARTY_SIZE + PARTY_NAME;
        b[at..at + 7].copy_from_slice(format!("PARTY {}", n + 1).as_bytes());
    }
    b[PARTY + 2 * PARTY_SIZE] = 1;
    b[PARTY + 2 * PARTY_SIZE + 4] = 2;
    fix_up(&mut b);
    b
}

fn fix_up(b: &mut [u8]) {
    let sum = checksum(b);
    b[CHECKSUM..].copy_from_slice(&sum.to_le_bytes());
}

#[test]
fn an_unedited_library_comes_out_identical() {
    let bytes = library(&["ANNA", "BRUNO"]);
    let open = Library::open(bytes.clone()).unwrap();
    assert_eq!((open.problem(), open.len()), (None, 2));
    assert_eq!(open.to_bytes().unwrap(), bytes);
    assert_eq!(open.character(1).unwrap().name(), "BRUNO");
    assert!(open.character(2).is_none() && open.character(100).is_none());
    assert_eq!(open.parties_of(0), ["PARTY 3"]);
    assert!(Library::open(library(&[])).unwrap().is_empty());
}

#[test]
fn an_edit_changes_its_own_bytes_and_the_checksum() {
    let bytes = library(&["ANNA", "BRUNO"]);
    let mut open = Library::open(bytes.clone()).unwrap();
    open.character_mut(1).unwrap().set_level(7);
    let out = open.to_bytes().unwrap();
    let changed: Vec<usize> = (0..LENGTH).filter(|&at| out[at] != bytes[at]).collect();
    assert_eq!(changed, [RECORD_SIZE + 0x2E, CHECKSUM]);
    assert_eq!(Library::open(out).unwrap().problem(), None);
    assert!(open.character_mut(2).is_err());
}

#[test]
fn a_new_character_gets_the_next_number() {
    let mut open = Library::open(library(&["ANNA", "BRUNO"])).unwrap();
    let copy = *open.character(0).unwrap().bytes();
    assert_eq!(open.add(&copy).unwrap(), Some(2));
    assert_eq!(open.character(2).unwrap().library_number(), 3);
    // The counter may have been left behind; a number in use is skipped.
    open.bytes[LAST_NUMBER] = 1;
    assert_eq!(open.add(&copy).unwrap(), Some(3));
    assert_eq!(open.character(3).unwrap().library_number(), 4);
    while open.add(&copy).unwrap().is_some() {}
    assert_eq!(open.len(), LIBRARY_SIZE);
    let full = Library::open(open.to_bytes().unwrap()).unwrap();
    assert_eq!((full.problem(), full.len()), (None, LIBRARY_SIZE));
}

#[test]
fn damage_is_noticed() {
    let good = library(&["ANNA", "BRUNO", "CORA"]);
    for length in [0, LENGTH - 1, LENGTH + 1] {
        let mut bytes = good.clone();
        bytes.resize(length, 0);
        assert_eq!(Library::open(bytes).unwrap_err(), WrongLength(length));
    }
    let problem = |change: fn(&mut Vec<u8>), fixed: bool| {
        let mut bytes = good.clone();
        change(&mut bytes);
        if fixed {
            fix_up(&mut bytes);
        }
        let mut open = Library::open(bytes).unwrap();
        assert!(open.to_bytes().is_err() == open.problem().is_some());
        assert!(open.character_mut(0).is_err() == open.problem().is_some());
        assert!(open.add(&[0; RECORD_SIZE]).is_err() == open.problem().is_some());
        open.problem()
    };
    assert_eq!(problem(|b| b[5] ^= 1, false), Some(Problem::Checksum));
    let gap = |b: &mut Vec<u8>| b[RECORD_SIZE + 0x410] = 0;
    assert_eq!(problem(gap, true), Some(Problem::Gap));
    let same = |b: &mut Vec<u8>| b[RECORD_SIZE + 0x410] = 3;
    assert_eq!(problem(same, true), Some(Problem::SameNumber));
}

/// The player's own Library, only read. Runs when `GRIMOIRE_SAVES` names a folder that has one.
#[test]
fn a_real_library() {
    let Some(folder) = std::env::var_os("GRIMOIRE_SAVES") else {
        return;
    };
    let Ok(bytes) = std::fs::read(std::path::Path::new(&folder).join("RPG100.LIB")) else {
        return;
    };
    let open = Library::open(bytes.clone()).unwrap();
    assert_eq!(open.problem(), None);
    assert_eq!(open.to_bytes().unwrap(), bytes);
    for n in 0..open.len() {
        let r = open.character(n).unwrap();
        assert_eq!((r.game_mark().as_str(), r.id()), ("GRIMOIRE 1.0", 0));
    }
}
