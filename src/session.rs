//! One open save or Library, from reading the file to writing it back.

use std::path::{Path, PathBuf};

use crate::backup::{self, Backup, Error, Fingerprint, SafeWriter, Written};
use crate::document::{Document, Kind};
use crate::paths::{GameFolder, LAST_SLOT};

/// An open file with its unsaved changes.
#[derive(Debug)]
pub struct Session {
    path: PathBuf,
    /// The file as it was opened or last written.
    original: Vec<u8>,
    fingerprint: Fingerprint,
    kind: Kind,
    save: Document,
}

impl Session {
    /// The error is a message for the player.
    pub fn open(path: &Path) -> Result<Self, String> {
        let opened = backup::open(path).map_err(|e| e.message)?;
        let kind = Kind::of(path);
        let save = Document::open(kind, opened.bytes.clone())?;
        Ok(Self {
            path: path.to_owned(),
            original: opened.bytes,
            fingerprint: opened.fingerprint,
            kind,
            save,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn save(&self) -> &Document {
        &self.save
    }

    pub fn save_mut(&mut self) -> &mut Document {
        &mut self.save
    }

    /// Whether anything differs from the file. Setting a value back to what it was counts as no change.
    pub fn is_dirty(&self) -> bool {
        self.save.raw() != self.original
    }

    /// Whether the file is there with other contents than were opened or last written, as after a save in the game.
    pub fn changed_on_disk(&self) -> bool {
        backup::open(&self.path).is_ok_and(|now| now.fingerprint != self.fingerprint)
    }

    /// Drops the unsaved changes. The file isn't read again: if another program changed it, the next write says so.
    pub fn revert(&mut self) {
        if let Ok(save) = Document::open(self.kind, self.original.clone()) {
            self.save = save;
        }
    }

    /// Writes the changes, after a backup. On an error they are still there, unsaved.
    pub fn write(&mut self, writer: &SafeWriter) -> Result<Written, String> {
        let bytes = self.save.to_bytes().map_err(|e| e.to_string())?;
        let save = Document::open(self.kind, bytes.clone())?;
        let kind = self.kind;
        let written = writer
            .write(&self.path, &self.fingerprint, &bytes, &|b| verify(kind, b))
            .map_err(|e: Error| e.message)?;
        self.fingerprint = written.fingerprint;
        self.original = bytes;
        self.save = save;
        Ok(written)
    }

    /// Puts a backup of this save back and opens it. Unsaved changes are lost, but only if it works.
    pub fn restore(&mut self, writer: &SafeWriter, backup: &Backup) -> Result<Written, String> {
        let kind = self.kind;
        let written = writer
            .restore(backup, &self.path, &self.fingerprint, &|b| verify(kind, b))
            .map_err(|e| e.message)?;
        *self = Self::open(&self.path)?;
        Ok(written)
    }
}

/// The check every file passes before it is written.
fn verify(kind: Kind, bytes: &[u8]) -> Result<(), String> {
    Document::open(kind, bytes.to_vec())?
        .problem()
        .map_or(Ok(()), Err)
}

/// Slots whose file is gone while backups of it are still there: the number and how many. They can be looked up but
/// not restored, because the editor never creates a save.
pub fn lost_slots(writer: &SafeWriter, folder: &GameFolder) -> Vec<(u8, usize)> {
    let Ok(saves) = folder.saves() else {
        return Vec::new();
    };
    (1..=LAST_SLOT)
        .filter(|number| saves.iter().all(|s| s.number != *number))
        .filter_map(|number| {
            let path = folder.dir.join(format!("{number:03}.SVG"));
            let backups = writer.list_backups(&path).ok()?.len();
            (backups > 0).then_some((number, backups))
        })
        .collect()
}

#[cfg(test)]
mod tests;
