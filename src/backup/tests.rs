use super::*;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};

pub(super) type Hook = Box<dyn Fn(Step, &Path) -> io::Result<()> + Send + Sync>;

const OLD: &[u8] = b"the save as the game wrote it";
const NEW: &[u8] = b"the save after editing";
/// 2026-12-21 15:30:12 UTC
const NOW: u64 = 1_797_867_012;

/// A folder of its own for each test, removed on drop, so also when the test fails.
struct Dir {
    root: PathBuf,
    #[cfg(unix)]
    locked: Mutex<Vec<PathBuf>>,
}

impl Dir {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, SeqCst);
        let name = format!("grimscribe-backup-test-{}-{n}", std::process::id());
        let root = std::env::temp_dir().join(name);
        fs::create_dir(&root).unwrap();
        let dir = Dir {
            root: fs::canonicalize(root).unwrap(),
            #[cfg(unix)]
            locked: Mutex::default(),
        };
        fs::create_dir(dir.game()).unwrap();
        fs::write(dir.save(), OLD).unwrap();
        dir
    }

    fn game(&self) -> PathBuf {
        self.root.join("game")
    }

    fn save(&self) -> PathBuf {
        self.game().join("001.SVG")
    }

    fn backups(&self) -> PathBuf {
        self.root.join("data").join("backups")
    }

    fn writer(&self) -> SafeWriter {
        self.writer_with(|| GameState::NotRunning)
    }

    fn writer_with(&self, game: impl Fn() -> GameState + Send + Sync + 'static) -> SafeWriter {
        SafeWriter::with(self.backups(), game, || {
            UNIX_EPOCH + Duration::from_secs(NOW)
        })
    }

    fn hooked(
        &self,
        hook: impl Fn(Step, &Path) -> io::Result<()> + Send + Sync + 'static,
    ) -> SafeWriter {
        SafeWriter {
            hook: Box::new(hook),
            ..self.writer()
        }
    }

    /// The save is byte for byte as it was, and nothing else is in its folder.
    #[track_caller]
    fn assert_untouched(&self) {
        assert_eq!(fs::read(self.save()).unwrap(), OLD);
        assert_eq!(names(&self.game()), ["001.SVG"]);
    }

    /// Takes away write permission. False, with a visible note, if that doesn't stop this user (root).
    #[cfg(unix)]
    fn lock(&self, dir: &Path, test: &str) -> bool {
        set_mode(dir, 0o555);
        self.locked.lock().unwrap().push(dir.to_owned());
        let probe = dir.join("probe");
        if fs::write(&probe, "").is_err() {
            return true;
        }
        fs::remove_file(probe).unwrap();
        // Straight to stderr, because the test harness hides what eprintln! prints.
        let _ = writeln!(
            io::stderr(),
            "SKIPPED {test}: permissions don't bind this user"
        );
        false
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        #[cfg(unix)]
        for dir in self.locked.lock().unwrap().iter() {
            set_mode(dir, 0o755);
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn ok(_: &[u8]) -> Result<(), String> {
    Ok(())
}

/// Writes NEW over the save, opened as OLD.
fn write(writer: &SafeWriter, path: &Path) -> Result<Written, Error> {
    writer.write(path, &Fingerprint::of(OLD), NEW, &ok)
}

#[track_caller]
fn refused(result: Result<Written, Error>, kind: ErrorKind) -> Error {
    let e = result.unwrap_err();
    assert_eq!(e.kind, kind, "{e}");
    assert!(!e.save_was_touched());
    assert_eq!(
        e.message
            .matches("Nothing was written to the save.")
            .count(),
        1,
        "{e}"
    );
    e
}

#[test]
fn writes_and_backs_up() {
    let dir = Dir::new();
    let opened = open(&dir.save()).unwrap();
    assert_eq!(opened.bytes, OLD);
    let checked = Mutex::new(Vec::new());
    let verify = |b: &[u8]| {
        checked.lock().unwrap().push(b.to_vec());
        Ok(())
    };
    let done = dir
        .writer()
        .write(&dir.save(), &opened.fingerprint, NEW, &verify)
        .unwrap();
    assert_eq!(checked.into_inner().unwrap(), [NEW]);
    assert_eq!(fs::read(dir.save()).unwrap(), NEW);
    assert_eq!(fs::read(&done.backup).unwrap(), OLD);
    assert_eq!(names(&dir.game()), ["001.SVG"]);
    let origin = done.backup.with_file_name("origin.txt");
    assert_eq!(
        fs::read_to_string(origin).unwrap(),
        shown(&dir.game()),
        "the backup says where it came from"
    );
    // The returned fingerprint carries on to the next write; the first one is stale.
    assert_eq!(done.fingerprint, open(&dir.save()).unwrap().fingerprint);
    refused(write(&dir.writer(), &dir.save()), ErrorKind::ChangedOnDisk);
    dir.writer()
        .write(&dir.save(), &done.fingerprint, OLD, &ok)
        .unwrap();
}

#[cfg(unix)]
#[test]
fn keeps_permissions() {
    use std::os::unix::fs::PermissionsExt;
    for mode in [0o600, 0o640, 0o666] {
        let dir = Dir::new();
        set_mode(&dir.save(), mode);
        write(&dir.writer(), &dir.save()).unwrap();
        let now = fs::metadata(dir.save()).unwrap().permissions().mode();
        assert_eq!(now & 0o7777, mode);
    }
}

#[test]
fn refuses_while_the_game_runs_or_may_run() {
    let dir = Dir::new();
    for (state, kind) in [
        (GameState::Running, ErrorKind::GameRunning),
        (GameState::Unknown, ErrorKind::GameUnknown),
    ] {
        refused(write(&dir.writer_with(move || state), &dir.save()), kind);
        dir.assert_untouched();
        // The game starts while the write is under way.
        let calls = AtomicUsize::new(0);
        let late = dir.writer_with(move || match calls.fetch_add(1, SeqCst) {
            0 => GameState::NotRunning,
            _ => state,
        });
        let e = refused(write(&late, &dir.save()), kind);
        assert!(e.backup.unwrap().exists());
        dir.assert_untouched();
    }
}

#[test]
fn never_creates_a_slot() {
    let dir = Dir::new();
    for name in ["002.SVG", "no such folder/001.SVG", "001.SVG/x"] {
        let path = dir.game().join(name);
        assert_eq!(open(&path).unwrap_err().kind, ErrorKind::Missing);
        refused(write(&dir.writer(), &path), ErrorKind::Missing);
        dir.assert_untouched();
    }
    assert!(!dir.backups().exists());
}

#[test]
fn keeps_the_letter_case_of_the_name() {
    let dir = Dir::new();
    let path = dir.game().join("001.svg");
    // Refused where case counts, written under the old name where it doesn't.
    match write(&dir.writer(), &path) {
        Ok(_) => assert_eq!(names(&dir.game()), ["001.SVG"]),
        Err(e) => {
            assert_eq!(e.kind, ErrorKind::Missing);
            dir.assert_untouched();
        }
    }
}

#[test]
fn refuses_what_is_not_a_plain_writable_file() {
    let dir = Dir::new();
    let folder = dir.root.join("folder.SVG");
    fs::create_dir(&folder).unwrap();
    assert_eq!(open(&folder).unwrap_err().kind, ErrorKind::NotAFile);
    refused(write(&dir.writer(), &folder), ErrorKind::NotAFile);

    let huge = dir.root.join("huge.SVG");
    File::create(&huge).unwrap().set_len(MAX_SIZE + 1).unwrap();
    assert_eq!(open(&huge).unwrap_err().kind, ErrorKind::Unreadable);

    let before = fs::metadata(dir.save()).unwrap().permissions();
    let mut locked = before.clone();
    locked.set_readonly(true);
    fs::set_permissions(dir.save(), locked).unwrap();
    refused(write(&dir.writer(), &dir.save()), ErrorKind::ReadOnly);
    dir.assert_untouched();
    fs::set_permissions(dir.save(), before).unwrap();
}

#[test]
fn refuses_when_changed_on_disk() {
    let dir = Dir::new();
    let mut same_size = OLD.to_vec();
    same_size[3] ^= 1;
    let opened = Fingerprint::of(&same_size);
    let result = dir.writer().write(&dir.save(), &opened, NEW, &ok);
    refused(result, ErrorKind::ChangedOnDisk);
    dir.assert_untouched();
    assert!(!dir.backups().exists());
}

#[test]
fn refuses_when_the_check_fails() {
    let dir = Dir::new();
    let bad = |_: &[u8]| Err("The checksum is wrong.".to_owned());
    let result = dir
        .writer()
        .write(&dir.save(), &Fingerprint::of(OLD), NEW, &bad);
    let e = refused(result, ErrorKind::Rejected);
    assert!(e.message.contains("The checksum is wrong."));
    dir.assert_untouched();
    assert!(!dir.backups().exists());
}

#[test]
fn a_change_during_the_write_is_kept() {
    let dir = Dir::new();
    let (save, calls) = (dir.save(), AtomicUsize::new(0));
    let writer = dir.writer_with(move || {
        if calls.fetch_add(1, SeqCst) == 1 {
            fs::write(&save, "changed meanwhile").unwrap();
        }
        GameState::NotRunning
    });
    refused(write(&writer, &dir.save()), ErrorKind::ChangedOnDisk);
    assert_eq!(fs::read(dir.save()).unwrap(), b"changed meanwhile");
    assert_eq!(names(&dir.game()), ["001.SVG"]);
}

#[test]
fn a_failure_at_any_step_leaves_the_save_whole() {
    use Step::*;
    for (step, kind) in [
        (BackupCreate, ErrorKind::BackupFailed),
        (BackupReadBack, ErrorKind::BackupFailed),
        (TempCreate, ErrorKind::WriteFailed),
        (TempWrite, ErrorKind::WriteFailed),
        (TempSync, ErrorKind::WriteFailed),
        (Rename, ErrorKind::WriteFailed),
    ] {
        let dir = Dir::new();
        let writer = dir.hooked(move |at, _| match at == step {
            true => Err(io::Error::other("simulated")),
            false => Ok(()),
        });
        let e = refused(write(&writer, &dir.save()), kind);
        assert!(e.message.contains("simulated"), "{e}");
        dir.assert_untouched();
        let listed = writer.list_backups(&dir.save()).unwrap();
        let expected = usize::from(kind == ErrorKind::WriteFailed);
        assert_eq!(listed.len(), expected, "no failed backup stays: {step:?}");
        assert_eq!(e.backup.is_some(), expected == 1);
    }
}

#[test]
fn a_real_rename_failure_leaves_the_save_whole() {
    let dir = Dir::new();
    let writer = dir.hooked(|step, path| match step {
        Step::Rename => fs::remove_file(path),
        _ => Ok(()),
    });
    refused(write(&writer, &dir.save()), ErrorKind::WriteFailed);
    dir.assert_untouched();
}

#[test]
fn a_damaged_backup_stops_the_write() {
    let dir = Dir::new();
    let writer = dir.hooked(|step, path| match step {
        Step::BackupReadBack => fs::write(path, "garbage"),
        _ => Ok(()),
    });
    refused(write(&writer, &dir.save()), ErrorKind::BackupFailed);
    dir.assert_untouched();
    assert_eq!(writer.list_backups(&dir.save()).unwrap(), []);
}

#[test]
fn a_mismatch_after_the_rename_names_the_backup() {
    let dir = Dir::new();
    for fail in [false, true] {
        fs::write(dir.save(), OLD).unwrap();
        let writer = dir.hooked(move |step, path| match step {
            Step::ReadBack if fail => Err(io::Error::other("simulated")),
            Step::ReadBack => fs::write(path, "garbage"),
            _ => Ok(()),
        });
        let e = write(&writer, &dir.save()).unwrap_err();
        assert_eq!(e.kind, ErrorKind::Unconfirmed);
        assert!(e.save_was_touched());
        assert!(!e.message.contains("Nothing was written"));
        let backup = e.backup.unwrap();
        assert!(e.message.contains(&shown(&backup)));
        assert_eq!(fs::read(backup).unwrap(), OLD);
    }
}

#[test]
fn backup_folder_cannot_be_made() {
    let dir = Dir::new();
    fs::write(dir.root.join("data"), "a file in the way").unwrap();
    refused(write(&dir.writer(), &dir.save()), ErrorKind::BackupFailed);
    dir.assert_untouched();
}

#[cfg(unix)]
#[test]
fn backup_folder_not_writable() {
    let dir = Dir::new();
    fs::create_dir_all(dir.backups()).unwrap();
    if dir.lock(&dir.backups(), "backup_folder_not_writable") {
        refused(write(&dir.writer(), &dir.save()), ErrorKind::BackupFailed);
        dir.assert_untouched();
    }
}

#[cfg(unix)]
#[test]
fn game_folder_not_writable() {
    let dir = Dir::new();
    if dir.lock(&dir.game(), "game_folder_not_writable") {
        refused(write(&dir.writer(), &dir.save()), ErrorKind::WriteFailed);
        dir.assert_untouched();
    }
}

#[test]
fn an_old_temporary_file_is_left_alone() {
    let dir = Dir::new();
    let name = format!("001.SVG.grimscribe-{}-0.tmp", std::process::id());
    fs::write(dir.game().join(&name), "from a crash").unwrap();
    write(&dir.writer(), &dir.save()).unwrap();
    assert_eq!(fs::read(dir.save()).unwrap(), NEW);
    assert_eq!(fs::read(dir.game().join(name)).unwrap(), b"from a crash");
}

#[cfg(unix)]
#[test]
fn a_link_stays_a_link() {
    let dir = Dir::new();
    let link = dir.root.join("link.SVG");
    std::os::unix::fs::symlink(dir.save(), &link).unwrap();
    let opened = open(&link).unwrap();
    write(&dir.writer(), &link).unwrap();
    assert_eq!(opened.bytes, OLD);
    assert_eq!(fs::read_link(&link).unwrap(), dir.save());
    assert_eq!(fs::read(dir.save()).unwrap(), NEW);
    // Both ways to the file share its backups.
    let writer = dir.writer();
    let listed = writer.list_backups(&link).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed, writer.list_backups(&dir.save()).unwrap());
    // A link to nothing isn't filled in.
    fs::remove_file(dir.save()).unwrap();
    refused(write(&writer, &link), ErrorKind::Missing);
    assert_eq!(names(&dir.game()), [""; 0]);
}

#[test]
fn backups_never_collide() {
    let dir = Dir::new();
    let other = dir.root.join("second").join("game").join("001.SVG");
    fs::create_dir_all(other.parent().unwrap()).unwrap();
    fs::write(&other, OLD).unwrap();
    let writer = dir.writer(); // the clock stands still
    let mut opened = Fingerprint::of(OLD);
    for n in 0..12u8 {
        opened = writer
            .write(&dir.save(), &opened, &[n], &ok)
            .unwrap()
            .fingerprint;
    }
    write(&writer, &other).unwrap();

    let listed = writer.list_backups(&dir.save()).unwrap();
    let contents: Vec<_> = listed.iter().map(|b| fs::read(&b.path).unwrap()).collect();
    let mut expected: Vec<Vec<u8>> = (0..11u8).rev().map(|n| vec![n]).collect();
    expected.push(OLD.to_vec());
    assert_eq!(contents, expected, "newest first, none lost");
    let other_listed = writer.list_backups(&other).unwrap();
    assert_eq!(other_listed.len(), 1);
    assert_eq!(other_listed[0].save, other);
}

#[test]
fn lists_newest_first_and_only_real_backups() {
    let dir = Dir::new();
    assert_eq!(dir.writer().list_backups(&dir.save()).unwrap(), []);
    let hour = Arc::new(AtomicUsize::new(0));
    let clock = hour.clone();
    let writer = SafeWriter::with(
        dir.backups(),
        || GameState::NotRunning,
        move || UNIX_EPOCH + Duration::from_secs(NOW + 3600 * clock.load(SeqCst) as u64),
    );
    let mut opened = Fingerprint::of(OLD);
    let mut made = Vec::new();
    for h in [0, 1, 20, 9000] {
        hour.store(h, SeqCst);
        let done = writer
            .write(&dir.save(), &opened, h.to_string().as_bytes(), &ok)
            .unwrap();
        opened = done.fingerprint;
        made.insert(0, done.backup);
    }
    let folder = made[0].parent().unwrap();
    for stray in [
        "001.SVG.bak",
        "001.SVG.x.bak",
        "002.SVG.20261221-153012.bak",
    ] {
        fs::write(folder.join(stray), "").unwrap();
    }
    let listed = writer.list_backups(&dir.save()).unwrap();
    let paths: Vec<_> = listed.iter().map(|b| b.path.clone()).collect();
    assert_eq!(paths, made);
    assert_eq!(
        listed.last().unwrap().taken,
        UNIX_EPOCH + Duration::from_secs(NOW)
    );
    fs::remove_file(dir.save()).unwrap();
    assert_eq!(writer.list_backups(&dir.save()).unwrap(), listed);
}

#[test]
fn restores_through_the_safe_write() {
    let dir = Dir::new();
    let writer = dir.writer();
    let done = write(&writer, &dir.save()).unwrap();
    let backup = writer.list_backups(&dir.save()).unwrap().remove(0);

    let other = dir.game().join("002.SVG");
    fs::write(&other, OLD).unwrap();
    let wrong = writer.restore(&backup, &other, &Fingerprint::of(OLD), &ok);
    refused(wrong, ErrorKind::WrongBackup);
    fs::remove_file(other).unwrap();

    let stale = writer.restore(&backup, &dir.save(), &Fingerprint::of(OLD), &ok);
    refused(stale, ErrorKind::ChangedOnDisk);
    let damaged = writer.restore(&backup, &dir.save(), &done.fingerprint, &|_| {
        Err("It is damaged.".to_owned())
    });
    refused(damaged, ErrorKind::Rejected);
    assert_eq!(fs::read(dir.save()).unwrap(), NEW);

    let back = writer
        .restore(&backup, &dir.save(), &done.fingerprint, &ok)
        .unwrap();
    dir.assert_untouched();
    assert_eq!(fs::read(&back.backup).unwrap(), NEW);
    assert_eq!(fs::read(&backup.path).unwrap(), OLD);
    assert_eq!(writer.list_backups(&dir.save()).unwrap().len(), 2);

    fs::remove_file(&backup.path).unwrap();
    let gone = writer.restore(&backup, &dir.save(), &back.fingerprint, &ok);
    refused(gone, ErrorKind::Missing);
}

#[test]
fn stamps_read_back() {
    for (secs, text) in [
        (0, "19700101-000000"),
        (951_782_400, "20000229-000000"),
        (NOW, "20261221-153012"),
        (4_107_542_399, "21000228-235959"),
        (4_107_542_400, "21000301-000000"),
    ] {
        let time = UNIX_EPOCH + Duration::from_secs(secs);
        assert_eq!(stamp(time), text);
        assert_eq!(parse_stamp(text), Some((time, 1)));
        assert_eq!(parse_stamp(&format!("{text}-12")), Some((time, 12)));
    }
    for bad in [
        "",
        "20261221",
        "20260230-000000",
        "20261321-000000",
        "20261221-250000",
        "20261221-153012x",
        "20261221-153012-",
        "2026122\u{e9}-153012",
    ] {
        assert_eq!(parse_stamp(bad), None, "{bad}");
    }
}

#[test]
fn messages_show_plain_paths() {
    assert_eq!(
        shown(Path::new(r"\\?\C:\Games\001.SVG")),
        r"C:\Games\001.SVG"
    );
    assert_eq!(
        shown(Path::new(r"\\?\UNC\nas\g\001.SVG")),
        r"\\nas\g\001.SVG"
    );
    assert_eq!(shown(Path::new("/games/001.SVG")), "/games/001.SVG");
}

#[test]
fn recognises_the_game() {
    const PRELOADER: &str = "/opt/proton/files/bin/wine64-preloader";
    let table: &[(bool, &str, &str, &[&str])] = &[
        // Windows
        (
            true,
            "Grimoire.exe",
            r"C:\Games\Grimoire\Grimoire.exe",
            &[r"C:\Games\Grimoire\Grimoire.exe"],
        ),
        (true, "GRIMOIRE.EXE", "", &[]),
        (true, "", r"D:\g\GRIMOIRE.EXE", &[]),
        // Proton and Wine
        (
            true,
            "Grimoire.exe",
            PRELOADER,
            &[r"S:\common\Grimoire\Grimoire.exe"],
        ),
        (
            true,
            "wine64-preloade",
            PRELOADER,
            &[r"Z:\home\me\my games\grimoire.exe", "-x"],
        ),
        (true, "Main", PRELOADER, &["/home/me/Grimoire/Grimoire.exe"]),
        (
            true,
            "wine",
            "/usr/bin/wine",
            &["/usr/bin/wine", "./Grimoire.exe"],
        ),
        (
            true,
            "wine64-preloade",
            PRELOADER,
            &[
                "/usr/bin/wine64-preloader",
                "/usr/bin/wine64",
                r"C:\g\Grimoire.exe",
            ],
        ),
        // Only mentions it
        (
            false,
            "vim",
            "/usr/bin/vim",
            &["vim", "/games/Grimoire.exe"],
        ),
        (
            false,
            "bash",
            "/usr/bin/bash",
            &["bash", "-c", r"ls C:\g\Grimoire.exe"],
        ),
        (
            false,
            "wine",
            "/usr/bin/wine",
            &["wine", "regedit.exe", r"C:\g\Grimoire.exe"],
        ),
        (
            false,
            "editor",
            "/games/Grimoire.exe/editor",
            &["/games/Grimoire.exe/editor"],
        ),
        // Other names
        (
            false,
            "grimscribe",
            "/usr/bin/grimscribe",
            &["grimscribe", "/games/Grimoire.exe"],
        ),
        (
            false,
            "grimscribe.exe",
            r"C:\Grimoire\grimscribe.exe",
            &[r"C:\Grimoire\grimscribe.exe"],
        ),
        (false, "Grimoire.exe.ba", "", &["Grimoire.exe.bak"]),
        (false, "NotGrimoire.exe", "", &["NotGrimoire.exe"]),
        (false, "grimoire", "/usr/bin/grimoire", &["grimoire"]),
        (false, "", "", &[]),
    ];
    for (expected, name, exe, cmd) in table {
        assert_eq!(is_game(name, exe, cmd), *expected, "{name} {exe} {cmd:?}");
    }
}

/// Not a test of its own: `finds_a_running_game` starts this program again to run it, as a stand-in for the game.
#[cfg(target_os = "linux")]
#[test]
fn stand_in() {
    if std::env::var_os("GRIMSCRIBE_TEST_STAND_IN").is_some() {
        println!();
        let _ = io::stdin().read_line(&mut String::new());
    }
}

/// The real process list, with a stand-in started under the name Proton gives the game.
#[cfg(target_os = "linux")]
#[test]
fn finds_a_running_game() {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let mut child = Command::new(std::env::current_exe().unwrap())
        .arg0(r"S:\common\Grimoire\Grimoire.exe")
        .args(["--exact", "backup::tests::stand_in", "--nocapture"])
        .env("GRIMSCRIBE_TEST_STAND_IN", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let state = game_state();
    drop(child.stdin.take()); // ends it
    child.wait().unwrap();
    assert_eq!(state, GameState::Running);
}

#[test]
fn reads_the_process_list() {
    // The game itself may be running on this machine, so only "unknown" is wrong.
    assert_ne!(game_state(), GameState::Unknown);
}
