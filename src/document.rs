//! An open file with characters in it: a save or the Library. Most tabs don't care which.

use std::path::Path;

use crate::library::Library;
use crate::record::{Record, RecordMut};
use crate::save::{EditError, PARTY_SIZE, Save};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Save,
    Library,
}

impl Kind {
    /// By the file's name, as the game does it.
    pub fn of(path: &Path) -> Kind {
        match path.extension() {
            Some(e) if e.eq_ignore_ascii_case("lib") => Kind::Library,
            _ => Kind::Save,
        }
    }
}

#[derive(Debug)]
pub enum Document {
    Save(Save),
    Library(Library),
}

impl Document {
    /// The error is a message for the player.
    pub fn open(kind: Kind, bytes: Vec<u8>) -> Result<Self, String> {
        match kind {
            Kind::Save => Save::open(bytes).map(Self::Save).map_err(|e| e.to_string()),
            Kind::Library => Library::open(bytes)
                .map(Self::Library)
                .map_err(|e| e.to_string()),
        }
    }

    /// Why the file can only be looked at; `None` when it can be edited.
    pub fn problem(&self) -> Option<String> {
        match self {
            Self::Save(save) => save.problem().map(|p| p.to_string()),
            Self::Library(library) => library.problem().map(|p| p.to_string()),
        }
    }

    pub fn is_read_only(&self) -> bool {
        self.problem().is_some()
    }

    pub fn is_library(&self) -> bool {
        matches!(self, Self::Library(_))
    }

    pub fn raw(&self) -> &[u8] {
        match self {
            Self::Save(save) => save.raw(),
            Self::Library(library) => library.raw(),
        }
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, EditError> {
        match self {
            Self::Save(save) => save.to_bytes(),
            Self::Library(library) => library.to_bytes(),
        }
    }

    /// Places to look for characters in, taken or not.
    pub fn places(&self) -> usize {
        match self {
            Self::Save(_) => PARTY_SIZE,
            Self::Library(library) => library.len(),
        }
    }

    /// The character in this place, `None` if nobody is there.
    pub fn character(&self, place: usize) -> Option<Record<'_>> {
        match self {
            Self::Save(save) => save.character(place).filter(|r| !r.is_empty()),
            Self::Library(library) => library.character(place),
        }
    }

    pub fn character_mut(&mut self, place: usize) -> Result<RecordMut<'_>, EditError> {
        match self {
            Self::Save(save) => save.character_mut(place),
            Self::Library(library) => library.character_mut(place),
        }
    }

    pub fn characters(&self) -> impl Iterator<Item = (usize, Record<'_>)> {
        (0..self.places()).filter_map(|n| Some((n, self.character(n)?)))
    }

    /// The save, for what only a save has: gold and the party's items.
    pub fn as_save(&self) -> Option<&Save> {
        match self {
            Self::Save(save) => Some(save),
            Self::Library(_) => None,
        }
    }

    pub fn as_save_mut(&mut self) -> Result<&mut Save, EditError> {
        match self {
            Self::Save(save) => Ok(save),
            Self::Library(_) => Err(EditError::NoSuchSlot),
        }
    }
}
