use super::*;
use crate::backup::GameState;
use crate::paths::{Roots, open_folder};
use crate::save::tests::fixture;
use std::fs;
use std::time::{Duration, UNIX_EPOCH};

struct Scratch(PathBuf);

impl Scratch {
    /// A folder with slots 1 and 3, and a backup folder.
    fn new(name: &str) -> (Self, SafeWriter) {
        let id = std::process::id();
        let dir = std::env::temp_dir().join(format!("grimscribe-session-{id}-{name}"));
        fs::create_dir_all(dir.join("game")).unwrap();
        let scratch = Scratch(dir);
        for slot in [1, 3] {
            fs::write(scratch.slot(slot), fixture()).unwrap();
        }
        let clock = || UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let writer = SafeWriter::with(scratch.0.join("backups"), || GameState::NotRunning, clock);
        (scratch, writer)
    }

    fn slot(&self, number: u8) -> PathBuf {
        self.0.join("game").join(format!("{number:03}.SVG"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn gold(session: &Session) -> i32 {
    session.save().as_save().unwrap().gold()
}

#[test]
fn edit_revert_write_restore() {
    let (scratch, writer) = Scratch::new("round");
    let mut session = Session::open(&scratch.slot(1)).unwrap();
    assert!(!session.is_dirty());

    session
        .save_mut()
        .as_save_mut()
        .unwrap()
        .set_gold(77)
        .unwrap();
    assert!(session.is_dirty());
    session
        .save_mut()
        .as_save_mut()
        .unwrap()
        .set_gold(1234)
        .unwrap();
    assert!(!session.is_dirty(), "the old value again is no change");
    session
        .save_mut()
        .as_save_mut()
        .unwrap()
        .set_gold(78)
        .unwrap();
    session.revert();
    assert_eq!((session.is_dirty(), gold(&session)), (false, 1234));

    session
        .save_mut()
        .as_save_mut()
        .unwrap()
        .set_gold(79)
        .unwrap();
    session.write(&writer).unwrap();
    assert!(!session.is_dirty());
    // A second write goes on from the first.
    session
        .save_mut()
        .as_save_mut()
        .unwrap()
        .set_gold(80)
        .unwrap();
    session.write(&writer).unwrap();
    assert_eq!(gold(&Session::open(&scratch.slot(1)).unwrap()), 80);

    let backups = writer.list_backups(&scratch.slot(1)).unwrap();
    assert_eq!(backups.len(), 2);
    session
        .save_mut()
        .as_save_mut()
        .unwrap()
        .set_gold(81)
        .unwrap();
    session.restore(&writer, &backups[1]).unwrap();
    assert_eq!((session.is_dirty(), gold(&session)), (false, 1234));
    assert_eq!(fs::read(scratch.slot(1)).unwrap(), fixture());
}

#[test]
fn a_file_changed_by_another_program_keeps_both_sides() {
    let (scratch, writer) = Scratch::new("changed");
    let mut session = Session::open(&scratch.slot(1)).unwrap();
    session
        .save_mut()
        .as_save_mut()
        .unwrap()
        .set_gold(77)
        .unwrap();
    fs::write(scratch.slot(1), b"something else").unwrap();
    assert!(
        session
            .write(&writer)
            .unwrap_err()
            .contains("another program")
    );
    assert_eq!(fs::read(scratch.slot(1)).unwrap(), b"something else");
    assert!(session.is_dirty());
}

#[test]
fn a_damaged_save_can_only_be_read_or_replaced() {
    let (scratch, writer) = Scratch::new("damaged");
    let mut session = Session::open(&scratch.slot(1)).unwrap();
    session
        .save_mut()
        .as_save_mut()
        .unwrap()
        .set_gold(77)
        .unwrap();
    session.write(&writer).unwrap();
    let mut bytes = fs::read(scratch.slot(1)).unwrap();
    bytes[0x5000] ^= 1;
    fs::write(scratch.slot(1), &bytes).unwrap();

    let mut session = Session::open(&scratch.slot(1)).unwrap();
    assert!(session.save().is_read_only());
    assert!(
        session
            .save_mut()
            .as_save_mut()
            .unwrap()
            .set_gold(1)
            .is_err()
    );
    assert!(session.write(&writer).is_err());
    let backup = &writer.list_backups(&scratch.slot(1)).unwrap()[0];
    session.restore(&writer, backup).unwrap();
    assert!(!session.save().is_read_only());
}

#[test]
fn slots_without_a_file_are_listed_if_they_have_backups() {
    let (scratch, writer) = Scratch::new("lost");
    let folder = open_folder(&Roots::default(), &scratch.0.join("game")).unwrap();
    let mut session = Session::open(&scratch.slot(3)).unwrap();
    session
        .save_mut()
        .as_save_mut()
        .unwrap()
        .set_gold(77)
        .unwrap();
    session.write(&writer).unwrap();
    assert_eq!(lost_slots(&writer, &folder), []);
    fs::remove_file(scratch.slot(3)).unwrap();
    fs::remove_file(scratch.slot(1)).unwrap();
    assert_eq!(lost_slots(&writer, &folder), [(3, 1)]);
}

#[test]
fn a_library_is_edited_written_and_restored_too() {
    let (scratch, writer) = Scratch::new("library");
    let path = scratch.0.join("game").join("RPG100.LIB");
    let bytes = crate::library::tests::library(&["ANNA", "BRUNO"]);
    fs::write(&path, &bytes).unwrap();
    let mut session = Session::open(&path).unwrap();
    assert!(session.save().is_library());
    session.save_mut().character_mut(1).unwrap().set_level(9);
    session.write(&writer).unwrap();
    let again = Session::open(&path).unwrap();
    assert_eq!(again.save().problem(), None);
    assert_eq!(again.save().character(1).unwrap().level(), 9);

    let backups = writer.list_backups(&path).unwrap();
    session.restore(&writer, &backups[0]).unwrap();
    assert_eq!(fs::read(&path).unwrap(), bytes);
    // A save never goes over the Library.
    let wrong = writer.list_backups(&scratch.slot(1)).unwrap();
    assert!(wrong.is_empty());
}
