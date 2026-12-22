//! Reading the player's data pack, `BUNDLE-Z.RSF`. Layout: `docs/format.md`.
//!
//! The pack's entries are XORed with one of four keys, which are read from the player's own
//! `Grimoire.exe`. Only reading is possible here. Nothing in either file is trusted: whatever doesn't
//! fit is an error, never a panic.

use std::fmt;
use std::io::{self, Read, Seek, SeekFrom};

/// Where the program keeps its table of four pointers to the keys, once loaded.
const KEY_TABLE: u32 = 0x6B_5620;
const IMAGE_BASE: u32 = 0x40_0000;
const LONGEST_KEY: usize = 256;

const HEADER_SIZE: usize = 0xB4;
const TYPE_COUNT: usize = 0xA6;
const ENTRY_COUNT: usize = 0xA8;
const TYPE_SIZE: usize = 8;
const ENTRY_SIZE: usize = 0x1A;
const ENTRY_NAME: usize = 13;
/// Entry flag: the entry holds texts, each XORed on its own.
const TEXT_FLAG: u8 = 1 << 4;

const TEXT_HEADER: usize = 8;
const STRING_SIZE: usize = 6;
const GROUP_SIZE: usize = 8;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// A file's contents don't fit its layout; says which part.
    Damaged(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Damaged(part) => write!(f, "damaged or of an unknown layout: {part}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

pub(crate) fn damaged<T>(part: impl Into<String>) -> Result<T, Error> {
    Err(Error::Damaged(part.into()))
}

/// The four keys. What is XORed with key n is n bytes long, counted modulo 4.
pub struct Keys([Vec<u8>; 4]);

impl Keys {
    /// Reads the keys from the bytes of `Grimoire.exe`. They are only where this looks in the build
    /// the editor knows, so check that first.
    pub fn from_exe(exe: &[u8]) -> Result<Keys, Error> {
        let keys = (0..4)
            .map(|n| {
                let pointer = u32_at(exe, file_offset(exe, KEY_TABLE + 4 * n)?)?;
                let key = exe.get(file_offset(exe, pointer)?..)?;
                let end = key.iter().take(LONGEST_KEY + 1).position(|&b| b == 0)?;
                (end > 0).then(|| key[..end].to_vec())
            })
            .collect::<Option<Vec<_>>>()
            .and_then(|keys| keys.try_into().ok());
        match keys {
            Some(keys) => Ok(Keys(keys)),
            None => damaged("the program's keys"),
        }
    }

    fn decode(&self, bytes: &mut [u8]) {
        let key = &self.0[bytes.len() % 4];
        for (byte, k) in bytes.iter_mut().zip(key.iter().cycle()) {
            *byte ^= k;
        }
    }
}

/// Where the byte loaded at `address` is in the program file.
fn file_offset(exe: &[u8], address: u32) -> Option<usize> {
    let address = address.checked_sub(IMAGE_BASE)?;
    let pe = u32_at(exe, 0x3C)? as usize;
    let sections = u16_at(exe, pe.checked_add(6)?)? as usize;
    let first = pe.checked_add(24 + u16_at(exe, pe.checked_add(20)?)? as usize)?;
    (0..sections).find_map(|n| {
        let section = exe.get(first.checked_add(n * 40)?..)?;
        let size = u32_at(section, 8)?;
        let start = u32_at(section, 12)?;
        let inside = address.checked_sub(start).filter(|&at| at < size)?;
        usize::try_from(u32_at(section, 20)?.checked_add(inside)?).ok()
    })
}

struct Entry {
    name: String,
    flags: u8,
    size: u32,
    offset: u32,
}

/// An open data pack. Entries are read when asked for.
pub struct Pack<R> {
    file: R,
    length: u64,
    entries: Vec<Entry>,
    keys: Keys,
}

impl<R: Read + Seek> Pack<R> {
    /// Reads the pack's list of entries.
    pub fn open(mut file: R, keys: Keys) -> Result<Self, Error> {
        let length = file.seek(SeekFrom::End(0))?;
        let header = read_at(&mut file, length, 0, HEADER_SIZE, "the pack's header")?;
        let count = |at| match i16_at(&header, at) {
            Some(n) if n > 0 => Ok(n as usize),
            _ => damaged("the pack's header"),
        };
        // The types aren't needed: names of entries are unique without them.
        let start = HEADER_SIZE + count(TYPE_COUNT)? * TYPE_SIZE;
        let size = count(ENTRY_COUNT)? * ENTRY_SIZE;
        let entries = read_at(
            &mut file,
            length,
            start as u64,
            size,
            "the pack's list of entries",
        )?
        .as_chunks::<ENTRY_SIZE>()
        .0
        .iter()
        .filter_map(|e| {
            Some(Entry {
                name: latin1(e[..ENTRY_NAME].split(|&b| b == 0).next()?),
                flags: e[ENTRY_NAME],
                size: u32_at(e, 0x0E)?,
                offset: u32_at(e, 0x12)?,
            })
        })
        .collect();
        Ok(Pack {
            file,
            length,
            entries,
            keys,
        })
    }

    /// The decoded bytes of a data entry, such as `GPC.DBS`.
    pub fn data(&mut self, name: &str) -> Result<Vec<u8>, Error> {
        let mut bytes = self.raw(name, false)?;
        self.keys.decode(&mut bytes);
        Ok(bytes)
    }

    /// The texts of a text entry, such as `MASTER.TXT`.
    pub fn texts(&mut self, name: &str) -> Result<Texts, Error> {
        let raw = self.raw(name, true)?;
        match Texts::decode(&raw, &self.keys) {
            Some(texts) => Ok(texts),
            None => damaged(name),
        }
    }

    fn raw(&mut self, name: &str, text: bool) -> Result<Vec<u8>, Error> {
        let Some(entry) = self.entries.iter().find(|e| e.name == name) else {
            return damaged(format!("{name} is missing"));
        };
        if (entry.flags & TEXT_FLAG != 0) != text {
            return damaged(name);
        }
        let (offset, size) = (u64::from(entry.offset), entry.size as usize);
        read_at(&mut self.file, self.length, offset, size, name)
    }
}

/// Reads `size` bytes, after checking that the file has them, so a wrong size can't ask for memory.
fn read_at(
    file: &mut (impl Read + Seek),
    length: u64,
    offset: u64,
    size: usize,
    part: &str,
) -> Result<Vec<u8>, Error> {
    if offset.saturating_add(size as u64) > length {
        return damaged(format!("{part} is cut off"));
    }
    let mut bytes = vec![0; size];
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

/// A decoded text entry: strings in groups. The first string of a group is its label, `@ITEMS`, and
/// the rest are numbered from 1.
pub struct Texts {
    strings: Vec<String>,
    /// First string and count.
    groups: Vec<(usize, usize)>,
}

impl Texts {
    fn decode(raw: &[u8], keys: &Keys) -> Option<Texts> {
        let strings = usize::try_from(i32_at(raw, 2)?).ok()?;
        let groups = usize::try_from(i16_at(raw, 6)?).ok()?;
        let group_table = TEXT_HEADER.checked_add(strings.checked_mul(STRING_SIZE)?)?;
        let text_start = group_table.checked_add(groups * GROUP_SIZE)?;
        let text = raw.get(text_start..)?;

        // Strings that together are longer than the text would overlap. Refusing them bounds the memory.
        let mut left = text.len();
        let strings: Vec<String> = raw[TEXT_HEADER..group_table]
            .as_chunks::<STRING_SIZE>()
            .0
            .iter()
            .map(|s| {
                let size = usize::try_from(i16_at(s, 0)?).ok()?;
                let start = usize::try_from(i32_at(s, 2)?).ok()?;
                left = left.checked_sub(size)?;
                let mut bytes = text.get(start..start.checked_add(size)?)?.to_vec();
                keys.decode(&mut bytes);
                Some(latin1(&bytes))
            })
            .collect::<Option<_>>()?;
        let groups = raw[group_table..text_start]
            .as_chunks::<GROUP_SIZE>()
            .0
            .iter()
            .map(|g| {
                let first = usize::try_from(i32_at(g, 0)?).ok()?;
                let count = usize::try_from(i32_at(g, 4)?).ok()?;
                (first.checked_add(count)? <= strings.len()).then_some((first, count))
            })
            .collect::<Option<_>>()?;
        Some(Texts { strings, groups })
    }

    /// A group by its label. The label itself is string 0, so a text's number is its index.
    pub fn group(&self, label: &str) -> Option<&[String]> {
        self.groups
            .iter()
            .map(|&(first, count)| &self.strings[first..first + count])
            .find(|group| group.first().is_some_and(|s| s == label))
    }
}

/// The game's texts are plain ASCII; Latin-1 gives any other byte a character too.
fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

fn bytes_at<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..)?.first_chunk().copied()
}

pub(crate) fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    bytes_at(bytes, at).map(u16::from_le_bytes)
}

pub(crate) fn i16_at(bytes: &[u8], at: usize) -> Option<i16> {
    bytes_at(bytes, at).map(i16::from_le_bytes)
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    bytes_at(bytes, at).map(u32::from_le_bytes)
}

pub(crate) fn i32_at(bytes: &[u8], at: usize) -> Option<i32> {
    bytes_at(bytes, at).map(i32::from_le_bytes)
}

#[cfg(test)]
pub(crate) mod tests;
