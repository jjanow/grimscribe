//! The file layer as the window will use it: list the saves of a folder, open one, edit it, write it safely, restore.
//!
//! Runs only when `GRIMOIRE_SAVES` names a folder with saves, and works on copies of them.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use grimscribe::backup::{self, ErrorKind, GameState, SafeWriter};
use grimscribe::paths::{self, Roots};
use grimscribe::save::Save;

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn verify(bytes: &[u8]) -> Result<(), String> {
    let save = Save::open(bytes.to_vec()).map_err(|e| e.to_string())?;
    save.problem().map_or(Ok(()), |p| Err(p.to_string()))
}

fn gold(path: &Path) -> i32 {
    Save::open(fs::read(path).unwrap()).unwrap().gold()
}

#[test]
fn edit_write_and_restore_real_saves() {
    let Some(source) = std::env::var_os("GRIMOIRE_SAVES") else {
        eprintln!("skipped: GRIMOIRE_SAVES is not set");
        return;
    };
    let scratch =
        Scratch(std::env::temp_dir().join(format!("grimscribe-layer-{}", std::process::id())));
    let game = scratch.0.join("game");
    fs::create_dir_all(&game).unwrap();
    for slot in paths::list_saves(Path::new(&source), paths::SavePlace::GameFolder).unwrap() {
        fs::copy(&slot.path, game.join(slot.path.file_name().unwrap())).unwrap();
    }

    let saves = paths::open_folder(&Roots::default(), &game)
        .unwrap()
        .saves()
        .unwrap();
    assert!(!saves.is_empty(), "no saves in GRIMOIRE_SAVES");
    let writer = SafeWriter::with(
        scratch.0.join("backups"),
        || GameState::NotRunning,
        SystemTime::now,
    );
    for slot in saves {
        let opened = backup::open(&slot.path).unwrap();
        let mut save = Save::open(opened.bytes.clone()).unwrap();
        let new_gold = save.gold() ^ 1;
        save.set_gold(new_gold).unwrap();
        let bytes = save.to_bytes().unwrap();

        let written = writer
            .write(&slot.path, &opened.fingerprint, &bytes, &verify)
            .unwrap();
        assert_eq!(gold(&slot.path), new_gold);
        assert_eq!(fs::read(&written.backup).unwrap(), opened.bytes);

        // The fingerprint from before the write no longer fits.
        let stale = writer.write(&slot.path, &opened.fingerprint, &bytes, &verify);
        assert_eq!(stale.unwrap_err().kind, ErrorKind::ChangedOnDisk);

        let backups = writer.list_backups(&slot.path).unwrap();
        assert_eq!(backups.len(), 1);
        writer
            .restore(&backups[0], &slot.path, &written.fingerprint, &verify)
            .unwrap();
        assert_eq!(fs::read(&slot.path).unwrap(), opened.bytes);
    }
}
