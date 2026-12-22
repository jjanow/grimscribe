//! The character Library, `RPG100.LIB`: a verified byte buffer edited in place, like a save. Layout: `docs/format.md`.

use crate::record::{RECORD_SIZE, Record, RecordMut, text};
use crate::save::EditError;
use std::fmt;

/// Characters it has room for.
pub const LIBRARY_SIZE: usize = 100;
/// Parties it remembers.
pub const PARTIES: usize = 8;

/// The highest number given to a character so far.
const LAST_NUMBER: usize = LIBRARY_SIZE * RECORD_SIZE;
/// Each remembered party: 8 character numbers, a 4-byte count that says when it was stored, and its name.
const PARTY: usize = LAST_NUMBER + 12;
const PARTY_SIZE: usize = 50;
const PARTY_MEMBERS: usize = 8;
const PARTY_NAME: usize = 36;
const CHECKSUM: usize = LENGTH - 4;
pub const LENGTH: usize = 0x1A90C;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The game opens no Library with a wrong checksum.
    Checksum,
    /// A character stands behind an empty place, where the game doesn't look.
    Gap,
    /// Two characters have the same number.
    SameNumber,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Checksum => {
                "The Library's checksum doesn't match its contents. It may be damaged, and the game won't open it."
            }
            Self::Gap => "The Library has an empty place between its characters. It may be damaged.",
            Self::SameNumber => "Two characters in the Library have the same number. It may be damaged.",
        })
    }
}

/// The file has another length than every Library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrongLength(pub usize);

impl fmt::Display for WrongLength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "This isn't a Grimoire character Library: it has {} bytes, and a Library has {LENGTH}.",
            self.0
        )
    }
}

#[derive(Debug)]
pub struct Library {
    bytes: Vec<u8>,
    problem: Option<Problem>,
}

impl Library {
    /// A wrong length refuses the file; anything else wrong opens it for reading only.
    pub fn open(bytes: Vec<u8>) -> Result<Self, WrongLength> {
        if bytes.len() != LENGTH {
            return Err(WrongLength(bytes.len()));
        }
        let problem = verify(&bytes);
        Ok(Self { bytes, problem })
    }

    pub fn problem(&self) -> Option<Problem> {
        self.problem
    }

    pub fn raw(&self) -> &[u8] {
        &self.bytes
    }

    /// The bytes to write, with the checksum brought up to date.
    pub fn to_bytes(&self) -> Result<Vec<u8>, EditError> {
        self.check_writable()?;
        let mut out = self.bytes.clone();
        let sum = checksum(&out);
        out[CHECKSUM..].copy_from_slice(&sum.to_le_bytes());
        match verify(&out) {
            None => Ok(out),
            Some(problem) => Err(EditError::SelfCheck(problem.to_string())),
        }
    }

    /// How many characters there are. They fill the first places.
    pub fn len(&self) -> usize {
        (0..LIBRARY_SIZE)
            .take_while(|&n| number(&self.bytes, n) != 0)
            .count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The character in this place, or `None` for an empty one.
    pub fn character(&self, place: usize) -> Option<Record<'_>> {
        (place < self.len()).then(|| Record::new(record(&self.bytes, place)))?
    }

    pub fn character_mut(&mut self, place: usize) -> Result<RecordMut<'_>, EditError> {
        self.check_writable()?;
        if place >= self.len() {
            return Err(EditError::NoSuchSlot);
        }
        let at = place * RECORD_SIZE;
        RecordMut::new(&mut self.bytes[at..at + RECORD_SIZE]).ok_or(EditError::NoSuchSlot)
    }

    /// Adds a character behind the others, with a new number as the game gives it, and says where it is. `None` when
    /// all places are taken.
    pub fn add(&mut self, character: &[u8; RECORD_SIZE]) -> Result<Option<usize>, EditError> {
        self.check_writable()?;
        let place = self.len();
        if place == LIBRARY_SIZE {
            return Ok(None);
        }
        let taken = |bytes: &[u8], wanted| (0..place).any(|n| number(bytes, n) == wanted);
        let mut next = word(&self.bytes, LAST_NUMBER).wrapping_add(1);
        while next == 0 || taken(&self.bytes, next) {
            next = next.wrapping_add(1);
        }
        self.bytes[LAST_NUMBER..LAST_NUMBER + 4].copy_from_slice(&next.to_le_bytes());
        let at = place * RECORD_SIZE;
        let to = &mut self.bytes[at..at + RECORD_SIZE];
        to.copy_from_slice(character);
        if let Some(mut r) = RecordMut::new(to) {
            r.set_library_number(next);
        }
        Ok(Some(place))
    }

    /// Names of the remembered parties that have this character.
    pub fn parties_of(&self, place: usize) -> Vec<String> {
        let wanted = self.character(place).map_or(0, |r| r.library_number());
        (0..PARTIES)
            .map(|n| PARTY + n * PARTY_SIZE)
            .filter(|&at| (0..PARTY_MEMBERS).any(|m| word(&self.bytes, at + 4 * m) == wanted))
            .map(|at| text(&self.bytes[at + PARTY_NAME..(at + PARTY_SIZE).min(CHECKSUM)]))
            .collect()
    }

    fn check_writable(&self) -> Result<(), EditError> {
        self.problem
            .map_or(Ok(()), |p| Err(EditError::ReadOnlyFile(p.to_string())))
    }
}

fn verify(bytes: &[u8]) -> Option<Problem> {
    if word(bytes, CHECKSUM) != checksum(bytes) {
        return Some(Problem::Checksum);
    }
    let numbers: Vec<u32> = (0..LIBRARY_SIZE).map(|n| number(bytes, n)).collect();
    let used = numbers.iter().take_while(|&&n| n != 0).count();
    if numbers[used..].iter().any(|&n| n != 0) {
        return Some(Problem::Gap);
    }
    let same = |at: usize| numbers[..at].contains(&numbers[at]);
    (1..used).any(same).then_some(Problem::SameNumber)
}

fn checksum(bytes: &[u8]) -> u32 {
    bytes[..CHECKSUM]
        .iter()
        .fold(0, |sum, &b| sum.wrapping_add(b.into()))
}

fn record(bytes: &[u8], place: usize) -> &[u8] {
    &bytes[place * RECORD_SIZE..(place + 1) * RECORD_SIZE]
}

/// The number of the character in this place, 0 for none: what the game goes by.
fn number(bytes: &[u8], place: usize) -> u32 {
    Record::new(record(bytes, place)).map_or(0, |r| r.library_number())
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[cfg(test)]
pub(crate) mod tests;
