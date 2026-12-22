//! A made-up program and pack, written here from the layout in `docs/format.md`.

use super::*;
use std::io::Cursor;

/// Four keys of different lengths, none of them the game's.
const TEST_KEYS: [&str; 4] = ["first", "the second", "3rd", "number four"];

pub(crate) fn xor(bytes: &[u8]) -> Vec<u8> {
    let key = TEST_KEYS[bytes.len() % 4].as_bytes();
    let pairs = bytes.iter().enumerate();
    pairs.map(|(n, b)| b ^ key[n % key.len()]).collect()
}

fn put(file: &mut Vec<u8>, at: usize, bytes: &[u8]) {
    file.resize(file.len().max(at + bytes.len()), 0);
    file[at..at + bytes.len()].copy_from_slice(bytes);
}

/// A program file with two sections, the second holding the key table and the keys.
pub(crate) fn program() -> Vec<u8> {
    let (pe, sections, data) = (0x80, 0x80 + 24 + 0x20, 0x400);
    let mut exe = b"MZ".to_vec();
    put(&mut exe, 0x3C, &(pe as u32).to_le_bytes());
    put(&mut exe, pe, b"PE\0\0");
    put(&mut exe, pe + 6, &2u16.to_le_bytes());
    put(&mut exe, pe + 20, &0x20u16.to_le_bytes());
    let start = KEY_TABLE - IMAGE_BASE - 0x20;
    for (n, (address, offset)) in [(0x1000, 0x300), (start, data as u32)].iter().enumerate() {
        for (field, value) in [(8, 0x100), (12, *address), (20, *offset)] {
            put(&mut exe, sections + n * 40 + field, &value.to_le_bytes());
        }
    }
    let mut at = 0x40;
    for (n, key) in TEST_KEYS.iter().enumerate() {
        let address = IMAGE_BASE + start + at as u32;
        put(&mut exe, data + 0x20 + n * 4, &address.to_le_bytes());
        put(&mut exe, data + at, key.as_bytes());
        at += key.len() + 1;
    }
    exe.push(0);
    exe
}

pub(crate) fn keys() -> Keys {
    Keys::from_exe(&program()).unwrap()
}

/// A text entry with these groups; the first string of each is its label.
pub(crate) fn text_entry(groups: &[Vec<String>]) -> Vec<u8> {
    let strings: Vec<&String> = groups.iter().flatten().collect();
    let mut entry = vec![0; 2];
    entry.extend((strings.len() as i32).to_le_bytes());
    entry.extend((groups.len() as i16).to_le_bytes());
    let mut text = Vec::new();
    for string in strings {
        entry.extend((string.len() as i16).to_le_bytes());
        entry.extend((text.len() as i32).to_le_bytes());
        text.extend(xor(string.as_bytes()));
    }
    let mut first = 0;
    for group in groups {
        entry.extend((first as i32).to_le_bytes());
        entry.extend((group.len() as i32).to_le_bytes());
        first += group.len();
    }
    entry.extend(text);
    entry
}

/// A pack with these entries: name, whether it holds texts, and the bytes as they are in the file.
pub(crate) fn pack_file(entries: &[(&str, bool, Vec<u8>)]) -> Vec<u8> {
    let mut file = vec![0; HEADER_SIZE];
    put(&mut file, TYPE_COUNT, &1i16.to_le_bytes());
    let count = entries.len() as i16;
    put(&mut file, ENTRY_COUNT, &count.to_le_bytes());
    file.extend(b"DBS\0\0\0\0\0");
    let mut offset = file.len() + entries.len() * ENTRY_SIZE;
    for (name, text, bytes) in entries {
        let mut entry = [0; ENTRY_SIZE];
        entry[..name.len()].copy_from_slice(name.as_bytes());
        entry[ENTRY_NAME] = if *text { TEXT_FLAG } else { 0 };
        entry[0x0E..0x12].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        entry[0x12..0x16].copy_from_slice(&(offset as u32).to_le_bytes());
        file.extend(entry);
        offset += bytes.len();
    }
    for (_, _, bytes) in entries {
        file.extend(bytes);
    }
    file
}

fn group(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|s| s.to_string()).collect()
}

fn sample() -> Vec<u8> {
    pack_file(&[
        ("NUMBERS.DBS", false, xor(b"some plain bytes")),
        (
            "WORDS.TXT",
            true,
            text_entry(&[group(&["@A", "one", "", "three"]), group(&["@B", "four"])]),
        ),
    ])
}

fn open(file: Vec<u8>) -> Result<Pack<Cursor<Vec<u8>>>, Error> {
    Pack::open(Cursor::new(file), keys())
}

fn is_damaged<T>(result: Result<T, Error>) -> bool {
    matches!(result, Err(Error::Damaged(_)))
}

#[test]
fn finds_the_keys_in_the_program() {
    assert_eq!(keys().0, TEST_KEYS.map(|key| key.as_bytes().to_vec()));
}

#[test]
fn reads_data_and_texts() {
    let mut pack = open(sample()).unwrap();
    assert_eq!(pack.data("NUMBERS.DBS").unwrap(), b"some plain bytes");
    let texts = pack.texts("WORDS.TXT").unwrap();
    assert_eq!(texts.group("@A").unwrap(), ["@A", "one", "", "three"]);
    assert_eq!(texts.group("@B").unwrap(), ["@B", "four"]);
    assert!(texts.group("@C").is_none());
}

#[test]
fn refuses_missing_entries_and_the_wrong_kind() {
    let mut pack = open(sample()).unwrap();
    assert!(is_damaged(pack.data("OTHER.DBS")));
    assert!(is_damaged(pack.data("WORDS.TXT")));
    assert!(is_damaged(pack.texts("NUMBERS.DBS")));
}

#[test]
fn a_cut_off_program_has_no_keys() {
    let exe = program();
    for length in 0..exe.len() {
        assert!(is_damaged(Keys::from_exe(&exe[..length])), "{length}");
    }
}

#[test]
fn a_program_header_out_of_range_has_no_keys() {
    let mut exe = program();
    exe[0x3C..0x40].fill(0xFF);
    assert!(is_damaged(Keys::from_exe(&exe)));
}

#[test]
fn a_cut_off_pack_is_an_error() {
    let file = sample();
    for length in 0..file.len() {
        let texts = open(file[..length].to_vec()).and_then(|mut pack| pack.texts("WORDS.TXT"));
        assert!(is_damaged(texts), "{length}");
    }
}

/// Every byte in turn set to values that make sizes and offsets huge or negative.
#[test]
fn wrong_bytes_never_panic() {
    for value in [0x00, 0x7F, 0x80, 0xFF] {
        let exe = program();
        for at in 0..exe.len() {
            let mut exe = exe.clone();
            exe[at] = value;
            let _ = Keys::from_exe(&exe);
        }
        let file = sample();
        for at in 0..file.len() {
            let mut file = file.clone();
            file[at] = value;
            if let Ok(mut pack) = open(file) {
                let _ = pack.data("NUMBERS.DBS");
                let _ = pack.texts("WORDS.TXT");
            }
        }
    }
}

#[test]
fn overlapping_strings_are_refused() {
    let mut entry = text_entry(&[group(&["@A", "one", "two"])]);
    // The third string now starts at the label and covers everything.
    entry[TEXT_HEADER + 2 * STRING_SIZE..][..6].copy_from_slice(&[8, 0, 0, 0, 0, 0]);
    let mut pack = open(pack_file(&[("WORDS.TXT", true, entry)])).unwrap();
    assert!(is_damaged(pack.texts("WORDS.TXT")));
}
