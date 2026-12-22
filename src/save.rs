//! A save as a verified byte buffer, edited in place. Layout: `docs/format.md`.
//!
//! [`Save::open`] takes the file's bytes and [`Save::to_bytes`] gives the bytes to write. Nothing here touches
//! the disk, and nothing is rebuilt from parsed values, so bytes this program doesn't understand survive.

use crate::record::{ITEM_SIZE, Item, RECORD_SIZE, Record, RecordMut, text};
use std::fmt;
use std::ops::Range;

/// The only version text accepted.
pub const VERSION: &str = "3.0.0.0-R";
/// Character records in the party.
pub const PARTY_SIZE: usize = 8;
/// Item slots the party shares.
pub const PARTY_ITEMS: usize = 100;

const VERSION_TEXT: Range<usize> = 0x00..0x10;
const COMMENT: Range<usize> = 0x10..0x24;
const PARTY_NAME: Range<usize> = 0x24..0x34;
const DATE: Range<usize> = 0x34..0x4E;
const CHECKSUM: usize = 0x52;
const LENGTH: usize = 0x56;
/// The game block; the checksum covers everything from here to the end.
const GAME: usize = 0x4063;
const ITEMS: usize = GAME + 0x48F0;
const GOLD: usize = GAME + 0xA389;
/// One bit per kind of item.
const KNOWN_ITEMS: usize = GAME + 0x8B62;
const CRITICAL_ITEMS: usize = GAME + 0x8BE2;
/// Item numbers have room for this many bits in both.
pub const ITEM_KINDS: u16 = 1024;
/// Where the fixed blocks end and the container list starts.
const CONTAINERS: usize = 0x20EE5;

/// The file can't be opened at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    TooShort { length: usize },
    WrongVersion { found: String },
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { length } => write!(
                f,
                "This isn't a complete Grimoire save: it has {length} bytes, and a save has at least {CONTAINERS}."
            ),
            Self::WrongVersion { found } => write!(
                f,
                "This isn't a save of the supported game version {VERSION}: its version text is {found:?}."
            ),
        }
    }
}

impl std::error::Error for Refused {}

/// Something about the file doesn't add up, so it can be looked at but not changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Length {
        stored: u32,
        actual: usize,
    },
    Checksum {
        stored: u32,
        actual: u32,
    },
    /// The container list runs past the end of the file.
    Containers,
    /// The map-change list doesn't end exactly at the end of the file.
    MapChanges,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length { stored, actual } => write!(
                f,
                "The save says it is {stored} bytes long, but it has {actual}. It may be cut short or damaged."
            ),
            Self::Checksum { .. } => write!(
                f,
                "The save's checksum doesn't match its contents. It may be damaged or changed by another program."
            ),
            Self::Containers => write!(
                f,
                "The list of items in bags doesn't fit in the save. It may be damaged."
            ),
            Self::MapChanges => write!(
                f,
                "The list of map changes doesn't end where the save ends. It may be damaged."
            ),
        }
    }
}

impl std::error::Error for Problem {}

/// Why an edit or a write was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    ReadOnly(Problem),
    /// The same for the Library.
    ReadOnlyFile(String),
    /// No character or item slot with this number.
    NoSuchSlot,
    /// The finished bytes failed the check every save gets on opening. A bug, never the player's doing.
    SelfCheck(String),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadOnly(problem) => write!(f, "This save is open for reading only. {problem}"),
            Self::ReadOnlyFile(problem) => {
                write!(f, "This file is open for reading only. {problem}")
            }
            Self::NoSuchSlot => write!(f, "The save has no such slot."),
            Self::SelfCheck(why) => write!(
                f,
                "The edited save failed its own check, so it was not written. {why}"
            ),
        }
    }
}

impl std::error::Error for EditError {}

/// One save file in memory.
#[derive(Debug)]
pub struct Save {
    bytes: Vec<u8>,
    problem: Option<Problem>,
}

impl Save {
    /// Checks size, version text, stored length, checksum, container list and map-change list, in that order.
    /// The first two refuse the file; a later failure opens it read-only, see [`Save::problem`].
    pub fn open(bytes: Vec<u8>) -> Result<Self, Refused> {
        let problem = verify(&bytes)?;
        Ok(Self { bytes, problem })
    }

    /// The first thing found wrong with the file; `None` when it can be edited.
    pub fn problem(&self) -> Option<Problem> {
        self.problem
    }

    pub fn is_read_only(&self) -> bool {
        self.problem.is_some()
    }

    /// The file as it is in memory. Length and checksum are only brought up to date by [`Save::to_bytes`].
    pub fn raw(&self) -> &[u8] {
        &self.bytes
    }

    /// The bytes to write: the buffer with length and checksum brought up to date, checked like a file being
    /// opened. An unedited save comes out identical. A read-only save is refused.
    pub fn to_bytes(&self) -> Result<Vec<u8>, EditError> {
        self.check_writable()?;
        let mut out = self.bytes.clone();
        let length = u32::try_from(out.len())
            .map_err(|_| EditError::SelfCheck("It is too large.".into()))?;
        put(&mut out, LENGTH, length.to_le_bytes());
        let sum = checksum(&out);
        put(&mut out, CHECKSUM, sum.to_le_bytes());
        match verify(&out) {
            Ok(None) => Ok(out),
            Ok(Some(problem)) => Err(EditError::SelfCheck(problem.to_string())),
            Err(refused) => Err(EditError::SelfCheck(refused.to_string())),
        }
    }

    /// The comment, `QUICKSAVE` for quick saves.
    pub fn comment(&self) -> String {
        text(&self.bytes[COMMENT])
    }

    pub fn party_name(&self) -> String {
        text(&self.bytes[PARTY_NAME])
    }

    /// The date as the game wrote it, without its line feed.
    pub fn date(&self) -> String {
        text(&self.bytes[DATE]).trim_end().to_owned()
    }

    /// Party gold. The game treats it as a signed number.
    pub fn gold(&self) -> i32 {
        i32::from_le_bytes(get(&self.bytes, GOLD))
    }

    pub fn set_gold(&mut self, gold: i32) -> Result<(), EditError> {
        self.check_writable()?;
        put(&mut self.bytes, GOLD, gold.to_le_bytes());
        Ok(())
    }

    /// The character record in slot 0 to 7. A slot may be unused, see [`Record::is_in_party`].
    pub fn character(&self, slot: usize) -> Option<Record<'_>> {
        Record::new(&self.bytes[character_range(slot)?])
    }

    pub fn character_mut(&mut self, slot: usize) -> Result<RecordMut<'_>, EditError> {
        self.check_writable()?;
        let range = character_range(slot).ok_or(EditError::NoSuchSlot)?;
        RecordMut::new(&mut self.bytes[range]).ok_or(EditError::NoSuchSlot)
    }

    /// The party's item in slot 0 to 99, empty or not.
    pub fn party_item(&self, slot: usize) -> Option<Item> {
        Some(Item::from_bytes(get(&self.bytes, item_at(slot)?)))
    }

    pub fn set_party_item(&mut self, slot: usize, item: Item) -> Result<(), EditError> {
        self.check_writable()?;
        let at = item_at(slot).ok_or(EditError::NoSuchSlot)?;
        put(&mut self.bytes, at, item.to_bytes());
        Ok(())
    }

    /// Whether the party knows this kind of item, so that it is called by its name and a spellbook of it can be read.
    pub fn knows_item(&self, id: u16) -> bool {
        id < ITEM_KINDS && self.bytes[KNOWN_ITEMS + usize::from(id / 8)] >> (id % 8) & 1 != 0
    }

    pub fn set_knows_item(&mut self, id: u16) -> Result<(), EditError> {
        self.check_writable()?;
        if id >= ITEM_KINDS {
            return Err(EditError::NoSuchSlot);
        }
        self.bytes[KNOWN_ITEMS + usize::from(id / 8)] |= 1 << (id % 8);
        Ok(())
    }

    /// Whether a quest still needs this kind of item. The game takes a kind off this list once it is done with.
    pub fn is_critical_item(&self, id: u16) -> bool {
        id < ITEM_KINDS && self.bytes[CRITICAL_ITEMS + usize::from(id / 8)] >> (id % 8) & 1 != 0
    }

    /// Every record in the container list, mod pages included. Empty when the list runs past the end of the file.
    pub fn container_items(&self) -> impl ExactSizeIterator<Item = Item> + '_ {
        let list = container_list(&self.bytes).unwrap_or(0..0);
        self.bytes[list]
            .as_chunks::<ITEM_SIZE>()
            .0
            .iter()
            .map(|item| Item::from_bytes(*item))
    }

    fn check_writable(&self) -> Result<(), EditError> {
        self.problem.map_or(Ok(()), |p| Err(EditError::ReadOnly(p)))
    }
}

/// `Err` for a file that can't be opened, `Ok(Some(_))` for one that may only be read.
fn verify(bytes: &[u8]) -> Result<Option<Problem>, Refused> {
    if bytes.len() < CONTAINERS {
        return Err(Refused::TooShort {
            length: bytes.len(),
        });
    }
    let version = text(&bytes[VERSION_TEXT]);
    if version != VERSION {
        return Err(Refused::WrongVersion { found: version });
    }

    let stored = u32::from_le_bytes(get(bytes, LENGTH));
    if usize::try_from(stored) != Ok(bytes.len()) {
        let actual = bytes.len();
        return Ok(Some(Problem::Length { stored, actual }));
    }
    let stored = u32::from_le_bytes(get(bytes, CHECKSUM));
    let actual = checksum(bytes);
    if stored != actual {
        return Ok(Some(Problem::Checksum { stored, actual }));
    }
    let Some(containers) = container_list(bytes) else {
        return Ok(Some(Problem::Containers));
    };
    if map_changes_end(bytes, containers.end) != Some(bytes.len()) {
        return Ok(Some(Problem::MapChanges));
    }
    Ok(None)
}

fn checksum(bytes: &[u8]) -> u32 {
    bytes[GAME..]
        .iter()
        .fold(0, |sum, &b| sum.wrapping_add(b.into()))
}

/// Where the container records are, without their count.
fn container_list(bytes: &[u8]) -> Option<Range<usize>> {
    let (count, start) = count_at(bytes, CONTAINERS)?;
    let end = count.checked_mul(ITEM_SIZE)?.checked_add(start)?;
    (end <= bytes.len()).then_some(start..end)
}

/// Where the map-change list starting at `at` ends, or `None` when it runs past the end of the file.
fn map_changes_end(bytes: &[u8], at: usize) -> Option<usize> {
    let (count, mut at) = count_at(bytes, at)?;
    // Every entry takes at least 3 bytes, so a made-up count runs out of file long before it runs out of turns.
    for _ in 0..count {
        // A 2-byte event record number, then a zero byte (the record is gone) or the 12-byte record, whose first byte isn't zero.
        at += if *bytes.get(at + 2)? == 0 { 3 } else { 2 + 12 };
    }
    (at <= bytes.len()).then_some(at)
}

/// The 4-byte count at `at`, and the offset behind it.
fn count_at(bytes: &[u8], at: usize) -> Option<(usize, usize)> {
    let end = at.checked_add(4)?;
    let count = u32::from_le_bytes(bytes.get(at..end)?.try_into().ok()?);
    Some((count.try_into().ok()?, end))
}

fn character_range(slot: usize) -> Option<Range<usize>> {
    (slot < PARTY_SIZE).then(|| {
        let at = GAME + slot * RECORD_SIZE;
        at..at + RECORD_SIZE
    })
}

fn item_at(slot: usize) -> Option<usize> {
    (slot < PARTY_ITEMS).then(|| ITEMS + slot * ITEM_SIZE)
}

/// Bytes at an offset known to be inside.
fn get<const N: usize>(bytes: &[u8], at: usize) -> [u8; N] {
    std::array::from_fn(|i| bytes[at + i])
}

fn put<const N: usize>(bytes: &mut [u8], at: usize, value: [u8; N]) {
    bytes[at..at + N].copy_from_slice(&value);
}

#[cfg(test)]
pub(crate) mod tests;
