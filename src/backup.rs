//! Backups, atomic writing and the checks made before a write.
//!
//! This module works on paths and bytes only. It doesn't know the save format: the caller passes a function that
//! checks the new bytes. [`open`] returns a file's bytes with a [`Fingerprint`]; [`SafeWriter::write`] replaces the
//! file only if it still matches that fingerprint, and always backs it up first.
//!
//! **Links.** If the path is a symbolic link (or runs through one), the file it points to is read, backed up and
//! replaced; the link itself stays a link. Permissions are kept, and on Unix the owner and group where allowed; where
//! not, a save that belonged to someone else belongs to the current user afterwards. A
//! second hard link to the save keeps the old content, because the save is replaced rather than overwritten.
//!
//! **Slots.** Nothing here creates a save or changes the letter case of its name: a path that doesn't exist is refused.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

/// The game's program file, in lower case.
const GAME_EXE: &str = "grimoire.exe";

/// Saves are about 135 KB. Anything far larger was picked by mistake and isn't read into memory.
const MAX_SIZE: u64 = 64 * 1024 * 1024;

// ---------------------------------------------------------------------------------------------------------------------
// Errors

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    GameRunning,
    /// The process list couldn't be read, so the game may or may not be running.
    GameUnknown,
    Missing,
    NotAFile,
    ReadOnly,
    Unreadable,
    /// The file is no longer the one that was opened.
    ChangedOnDisk,
    /// The caller's check refused the new bytes.
    Rejected,
    BackupFailed,
    /// The backup belongs to another save.
    WrongBackup,
    WriteFailed,
    /// The save was replaced, but reading it back failed or gave something else. The only kind where the save on
    /// disk was touched.
    Unconfirmed,
}

/// Why a file wasn't opened or written, as plain sentences for the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
    /// The backup, if one had been made by then.
    pub backup: Option<PathBuf>,
}

impl Error {
    fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Error {
            kind,
            message: message.into(),
            backup: None,
        }
    }

    /// True if the save on disk may have been changed.
    pub fn save_was_touched(&self) -> bool {
        self.kind == ErrorKind::Unconfirmed
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

// ---------------------------------------------------------------------------------------------------------------------
// Opening

/// Identifies a file's content: its size and SHA-256.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fingerprint {
    size: u64,
    hash: [u8; 32],
}

impl Fingerprint {
    pub fn of(bytes: &[u8]) -> Self {
        Fingerprint {
            size: bytes.len() as u64,
            hash: Sha256::digest(bytes).into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Opened {
    pub bytes: Vec<u8>,
    pub fingerprint: Fingerprint,
}

/// Reads a file, with the fingerprint a later write needs.
pub fn open(path: &Path) -> Result<Opened, Error> {
    let bytes = read_regular(&resolve(path)?)?;
    let fingerprint = Fingerprint::of(&bytes);
    Ok(Opened { bytes, fingerprint })
}

/// The real path of an existing file: links followed, and the name spelled as it is on disk. The spelling matters
/// where file names ignore case, because a rename over the file could otherwise change it.
fn resolve(path: &Path) -> Result<PathBuf, Error> {
    let real = fs::canonicalize(path).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => missing(path),
        _ => unreadable(path, &e),
    })?;
    let (Some(dir), Some(name)) = (real.parent(), real.file_name()) else {
        return Err(not_a_file(path));
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(real);
    };
    let mut other_case = None;
    for entry in entries.flatten() {
        let found = entry.file_name();
        if found == name {
            return Ok(real);
        }
        if found.to_string_lossy().to_lowercase() == name.to_string_lossy().to_lowercase() {
            other_case = Some(dir.join(found));
        }
    }
    Ok(other_case.unwrap_or(real))
}

/// Reads a path that [`resolve`] returned. A link there now means the file was swapped, so links aren't followed.
fn read_regular(path: &Path) -> Result<Vec<u8>, Error> {
    let meta = fs::symlink_metadata(path).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => missing(path),
        _ => unreadable(path, &e),
    })?;
    if !meta.is_file() {
        return Err(not_a_file(path));
    }
    if meta.len() > MAX_SIZE {
        return Err(Error::new(
            ErrorKind::Unreadable,
            format!("{} is far too large to be a save.", shown(path)),
        ));
    }
    fs::read(path).map_err(|e| unreadable(path, &e))
}

fn missing(path: &Path) -> Error {
    let text = format!("There is no file at {}.", shown(path));
    Error::new(ErrorKind::Missing, text)
}

fn not_a_file(path: &Path) -> Error {
    let text = format!("{} is not an ordinary file.", shown(path));
    Error::new(ErrorKind::NotAFile, text)
}

fn unreadable(path: &Path, e: &io::Error) -> Error {
    let text = format!("{} can't be read ({e}).", shown(path));
    Error::new(ErrorKind::Unreadable, text)
}

/// A path for a message, without the `\\?\` that Windows puts in front of resolved paths.
fn shown(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
}

// ---------------------------------------------------------------------------------------------------------------------
// Writing

/// Where backups go unless the caller chooses otherwise: `grimscribe/backups` in the user's local data folder.
pub fn default_backup_dir() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("grimscribe").join("backups"))
}

/// Replaces saves safely. The backup folder, the check for the running game and the clock are passed in.
pub struct SafeWriter {
    backup_dir: PathBuf,
    game: Box<dyn Fn() -> GameState + Send + Sync>,
    clock: Box<dyn Fn() -> SystemTime + Send + Sync>,
    #[cfg(test)]
    hook: tests::Hook,
}

/// A successful write.
#[derive(Clone, Debug)]
pub struct Written {
    /// Pass this to the next write.
    pub fingerprint: Fingerprint,
    /// The state that was replaced.
    pub backup: PathBuf,
}

/// The points where tests can make a write fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    BackupCreate,
    BackupReadBack,
    TempCreate,
    TempWrite,
    TempSync,
    Rename,
    ReadBack,
}

impl SafeWriter {
    /// For the program itself: the real process list and clock.
    pub fn new(backup_dir: PathBuf) -> Self {
        Self::with(backup_dir, game_state, SystemTime::now)
    }

    pub fn with(
        backup_dir: PathBuf,
        game: impl Fn() -> GameState + Send + Sync + 'static,
        clock: impl Fn() -> SystemTime + Send + Sync + 'static,
    ) -> Self {
        SafeWriter {
            backup_dir,
            game: Box::new(game),
            clock: Box::new(clock),
            #[cfg(test)]
            hook: Box::new(|_, _| Ok(())),
        }
    }

    /// Replaces the file at `path` with `new`, after a backup.
    ///
    /// `opened` is the fingerprint from [`open`] or the previous write. `verify` checks the new bytes and gives its
    /// reason as a full sentence. On any error except [`ErrorKind::Unconfirmed`] the save is as it was.
    ///
    /// Two gaps can't be closed. Between the last check and the rename, another program could still change the save
    /// or the game could start; no system offers "rename only if unchanged". The gap is tiny, but a change made in it is
    /// lost, because the backup was made before. Also, a crash in the middle can leave a `.tmp` file behind.
    pub fn write(
        &self,
        path: &Path,
        opened: &Fingerprint,
        new: &[u8],
        verify: &dyn Fn(&[u8]) -> Result<(), String>,
    ) -> Result<Written, Error> {
        self.replace(path, opened, new, verify)
            .map_err(say_unwritten)
    }

    fn replace(
        &self,
        path: &Path,
        opened: &Fingerprint,
        new: &[u8],
        verify: &dyn Fn(&[u8]) -> Result<(), String>,
    ) -> Result<Written, Error> {
        self.check_game()?;
        let save = resolve(path)?;
        let old = read_unchanged(&save, opened)?;
        let meta = fs::metadata(&save).map_err(|e| unreadable(&save, &e))?;
        if meta.permissions().readonly() {
            // Unix would let the rename through and Windows wouldn't. Respect the mark on both.
            let text = format!("{} is marked read-only.", shown(&save));
            return Err(Error::new(ErrorKind::ReadOnly, text));
        }
        verify(new).map_err(|why| {
            let text = format!("The edited save didn't pass its check: {why}");
            Error::new(ErrorKind::Rejected, text)
        })?;

        let backup = self.back_up(&save, &old)?;
        self.swap_in(&save, opened, new, &meta)
            .map(|fingerprint| Written {
                fingerprint,
                backup: backup.clone(),
            })
            .map_err(|mut e| {
                if e.save_was_touched() {
                    let text = format!(" The save as it was before is in {}.", shown(&backup));
                    e.message.push_str(&text);
                }
                e.backup = Some(backup);
                e
            })
    }

    /// Everything after the backup: temporary file, last checks, rename, read back.
    fn swap_in(
        &self,
        save: &Path,
        opened: &Fingerprint,
        new: &[u8],
        meta: &fs::Metadata,
    ) -> Result<Fingerprint, Error> {
        let failed = |what: &str, e: io::Error| {
            let text = format!("{what} {} ({e}).", shown(save));
            Error::new(ErrorKind::WriteFailed, text)
        };
        let (temp, file) = self
            .create_temp(save)
            .map_err(|e| failed("A temporary file couldn't be made next to", e))?;

        let renamed = self
            .fill_temp(&temp, file, new, meta)
            .map_err(|e| failed("The new content couldn't be stored next to", e))
            .and_then(|()| {
                // The slower check goes first, so that the content check is as close to the rename as possible.
                self.check_game()?;
                read_unchanged(save, opened)?;
                self.step(Step::Rename, &temp)
                    .and_then(|()| fs::rename(&temp, save))
                    .map_err(|e| failed("The new content couldn't be moved over", e))
            });
        if let Err(mut e) = renamed {
            if let Err(left) = fs::remove_file(&temp)
                && left.kind() != io::ErrorKind::NotFound
            {
                let text = format!(" A temporary file was left at {}.", shown(&temp));
                e.message.push_str(&text);
            }
            return Err(e);
        }
        sync_parent(save);

        let unconfirmed = |what: String| {
            let text = format!("The save was replaced, but {what}.");
            Error::new(ErrorKind::Unconfirmed, text)
        };
        let back = self
            .step(Step::ReadBack, save)
            .and_then(|()| fs::read(save))
            .map_err(|e| unconfirmed(format!("reading it back failed ({e})")))?;
        if back != new {
            return Err(unconfirmed(
                "what is on disk now differs from what was written".to_owned(),
            ));
        }
        Ok(Fingerprint::of(new))
    }

    fn check_game(&self) -> Result<(), Error> {
        match (self.game)() {
            GameState::NotRunning => Ok(()),
            GameState::Running => Err(Error::new(
                ErrorKind::GameRunning,
                "Grimoire is running. Close the game first.",
            )),
            GameState::Unknown => Err(Error::new(
                ErrorKind::GameUnknown,
                "Grimscribe couldn't find out whether Grimoire is running, because the list of running programs can't \
                 be read.",
            )),
        }
    }

    /// Makes an empty file next to the save. The name doesn't end in `.SVG`, so the game won't list it.
    fn create_temp(&self, save: &Path) -> io::Result<(PathBuf, File)> {
        for n in 0..100 {
            let mut name = save.file_name().unwrap_or_default().to_owned();
            name.push(format!(".grimscribe-{}-{n}.tmp", std::process::id()));
            let temp = save.with_file_name(name);
            self.step(Step::TempCreate, &temp)?;
            match OpenOptions::new().write(true).create_new(true).open(&temp) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                made => return made.map(|file| (temp, file)),
            }
        }
        Err(io::Error::other("too many old temporary files"))
    }

    fn fill_temp(
        &self,
        temp: &Path,
        mut file: File,
        new: &[u8],
        meta: &fs::Metadata,
    ) -> io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            // Only matters when the save belongs to someone else, and is often not allowed then.
            let _ = std::os::unix::fs::fchown(&file, Some(meta.uid()), Some(meta.gid()));
        }
        file.set_permissions(meta.permissions())?;
        self.step(Step::TempWrite, temp)?;
        file.write_all(new)?;
        file.flush()?;
        self.step(Step::TempSync, temp)?;
        file.sync_all()
    }

    #[cfg(not(test))]
    fn step(&self, _: Step, _: &Path) -> io::Result<()> {
        Ok(())
    }

    #[cfg(test)]
    fn step(&self, step: Step, path: &Path) -> io::Result<()> {
        (self.hook)(step, path)
    }
}

/// Every message about a write ends by saying whether the save was written to.
fn say_unwritten(mut e: Error) -> Error {
    if !e.save_was_touched() {
        e.message.push_str(" Nothing was written to the save.");
    }
    e
}

fn read_unchanged(save: &Path, opened: &Fingerprint) -> Result<Vec<u8>, Error> {
    let bytes = read_regular(save)?;
    if Fingerprint::of(&bytes) != *opened {
        return Err(Error::new(
            ErrorKind::ChangedOnDisk,
            format!(
                "{} was changed by another program since it was opened. Open it again to see its current state.",
                shown(save)
            ),
        ));
    }
    Ok(bytes)
}

/// Makes a new or renamed entry in a folder survive a power cut. Failure is ignored: some file systems don't support
/// it, and the content itself is already in place and synced. Windows has no counterpart.
fn sync_parent(path: &Path) {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        let _ = File::open(dir).and_then(|d| d.sync_all());
    }
    #[cfg(not(unix))]
    let _ = path;
}

// ---------------------------------------------------------------------------------------------------------------------
// Backups
//
// Layout: <backup folder>/<game folder name>-<hash of its full path>/001.SVG.20261221-153012.bak, with the full path in
// origin.txt beside it. A second backup in the same second gets "-2" after the time. Times are UTC.

/// A backup of one save, from [`SafeWriter::list_backups`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    pub path: PathBuf,
    /// The save it was made from, links resolved.
    pub save: PathBuf,
    /// When it was made, to the second.
    pub taken: SystemTime,
    /// Tells backups from the same second apart; the first is 1.
    pub number: u32,
}

impl SafeWriter {
    /// Backups of the save at `path`, newest first. Also works when the save itself is gone.
    pub fn list_backups(&self, path: &Path) -> Result<Vec<Backup>, Error> {
        let save = match resolve(path) {
            Err(e) if e.kind == ErrorKind::Missing => {
                let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
                    return Err(e);
                };
                let dir = if dir.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    dir
                };
                fs::canonicalize(dir).map_err(|_| e)?.join(name)
            }
            other => other?,
        };
        let dir = self.folder_for(&save);
        let failed = |e: io::Error| {
            let text = format!("The backups in {} can't be listed ({e}).", shown(&dir));
            Error::new(ErrorKind::Unreadable, text)
        };
        let entries = match fs::read_dir(&dir) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            other => other.map_err(failed)?,
        };
        let prefix = format!("{}.", backup_name(&save));
        let mut backups = Vec::new();
        for entry in entries {
            let entry = entry.map_err(failed)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let stamp = name
                .strip_prefix(&prefix)
                .and_then(|n| n.strip_suffix(".bak"));
            if let Some((taken, number)) = stamp.and_then(parse_stamp) {
                backups.push(Backup {
                    path: entry.path(),
                    save: save.clone(),
                    taken,
                    number,
                });
            }
        }
        backups.sort_by_key(|b| std::cmp::Reverse((b.taken, b.number)));
        Ok(backups)
    }

    /// Puts a backup back, through the same checks as [`SafeWriter::write`]. The state it replaces is backed up too.
    pub fn restore(
        &self,
        backup: &Backup,
        path: &Path,
        opened: &Fingerprint,
        verify: &dyn Fn(&[u8]) -> Result<(), String>,
    ) -> Result<Written, Error> {
        if resolve(path).map_err(say_unwritten)? != backup.save {
            let text = format!("This backup belongs to {}.", shown(&backup.save));
            return Err(say_unwritten(Error::new(ErrorKind::WrongBackup, text)));
        }
        let bytes = read_regular(&backup.path).map_err(say_unwritten)?;
        self.write(path, opened, &bytes, verify)
    }

    /// One folder per folder of saves, so two installs never share one.
    fn folder_for(&self, save: &Path) -> PathBuf {
        let dir = save.parent().unwrap_or(save);
        let hash = Sha256::digest(dir.as_os_str().as_encoded_bytes());
        let mut name = dir.file_name().unwrap_or_default().to_owned();
        name.push("-");
        for byte in &hash[..8] {
            name.push(format!("{byte:02x}"));
        }
        self.backup_dir.join(name)
    }

    /// Stores `old` as a new backup and reads it back.
    fn back_up(&self, save: &Path, old: &[u8]) -> Result<PathBuf, Error> {
        let dir = self.folder_for(save);
        let failed = |why: String| {
            let text = format!("A backup couldn't be made in {} ({why}).", shown(&dir));
            Error::new(ErrorKind::BackupFailed, text)
        };
        let origin = shown(save.parent().unwrap_or(save));
        self.start_backup(&dir, save, &origin)
            .and_then(|(path, mut file)| {
                let stored = file
                    .write_all(old)
                    .and_then(|()| file.sync_all())
                    .and_then(|()| self.step(Step::BackupReadBack, &path))
                    .and_then(|()| fs::read(&path))
                    .and_then(|back| {
                        if back == old {
                            Ok(())
                        } else {
                            Err(io::Error::other("it reads back differently"))
                        }
                    });
                drop(file);
                if let Err(e) = stored {
                    // A damaged backup is worse than none: it would show up in the list.
                    let _ = fs::remove_file(&path);
                    return Err(e);
                }
                sync_parent(&path);
                Ok(path)
            })
            .map_err(|e| failed(e.to_string()))
    }

    /// Creates the folder and an empty backup file under a name not taken yet.
    fn start_backup(&self, dir: &Path, save: &Path, origin: &str) -> io::Result<(PathBuf, File)> {
        fs::create_dir_all(dir)?;
        let note = dir.join("origin.txt");
        if fs::read(&note).ok().as_deref() != Some(origin.as_bytes()) {
            fs::write(&note, origin)?;
        }
        let base = format!("{}.{}", backup_name(save), stamp((self.clock)()));
        let mut number = 1u32;
        loop {
            let name = match number {
                1 => format!("{base}.bak"),
                n => format!("{base}-{n}.bak"),
            };
            let path = dir.join(name);
            self.step(Step::BackupCreate, &path)?;
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => number += 1,
                made => return made.map(|file| (path, file)),
            }
        }
    }
}

fn backup_name(save: &Path) -> String {
    let name = save.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// `YYYYMMDD-HHMMSS` in UTC.
fn stamp(time: SystemTime) -> String {
    let secs = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rem) = (secs / 86400, secs % 86400);
    // Civil-from-days (Howard Hinnant), for dates from 1970 on.
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Reads `YYYYMMDD-HHMMSS` or `YYYYMMDD-HHMMSS-N`; None for anything [`stamp`] wouldn't produce.
fn parse_stamp(text: &str) -> Option<(SystemTime, u32)> {
    let (time, number) = match text.get(15..)? {
        "" => (text, 1),
        rest => (&text[..15], rest.strip_prefix('-')?.parse().ok()?),
    };
    let field = |from: usize, to: usize| time.get(from..to)?.parse::<u64>().ok();
    let (year, month, day) = (field(0, 4)?, field(4, 6)?, field(6, 8)?);
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days-from-civil, the reverse of the above.
    let y = year - u64::from(month <= 2);
    let (era, yoe) = (y / 400, y % 400);
    let mp = (month + 9) % 12;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + (153 * mp + 2) / 5 + day - 1;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86400 + field(9, 11)? * 3600 + field(11, 13)? * 60 + field(13, 15)?;
    let taken = UNIX_EPOCH + Duration::from_secs(secs);
    (stamp(taken) == time).then_some((taken, number))
}

// ---------------------------------------------------------------------------------------------------------------------
// Is the game running?

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    NotRunning,
    Running,
    /// The process list couldn't be read.
    Unknown,
}

/// Looks through the running programs. Takes some milliseconds, so don't call it on every frame.
pub fn game_state() -> GameState {
    use sysinfo::{ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};
    let (Ok(own), Ok(mut sys)) = (sysinfo::get_current_pid(), System::new()) else {
        return GameState::Unknown;
    };
    let what = ProcessRefreshKind::nothing()
        .with_exe(UpdateKind::Always)
        .with_cmd(UpdateKind::Always)
        .without_tasks();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
    if sys.process(own).is_none() {
        // A list without this very program isn't a real list.
        return GameState::Unknown;
    }
    let running = sys.processes().iter().any(|(pid, p)| {
        let cmd: Vec<_> = p.cmd().iter().map(|a| a.to_string_lossy()).collect();
        let exe = p.exe().map(|e| e.to_string_lossy()).unwrap_or_default();
        *pid != own
            // A process that has ended but not been collected by its parent can't write any more.
            && !matches!(p.status(), ProcessStatus::Zombie | ProcessStatus::Dead)
            && is_game(&p.name().to_string_lossy(), &exe, &cmd)
    });
    if running {
        GameState::Running
    } else {
        GameState::NotRunning
    }
}

/// Whether a process is the game, by its name, its program file or the program its command line starts.
///
/// Under Wine and Proton the program file is Wine's own loader, and the name or the first argument is `Grimoire.exe`,
/// with a Windows path. Linux cuts names at 15 characters, which `Grimoire.exe` (12) fits. Later arguments don't
/// count, so an editor or shell given the path isn't taken for the game; only behind Wine's loader is the next one read.
pub fn is_game<S: AsRef<str>>(name: &str, exe: &str, cmd: &[S]) -> bool {
    let started = cmd
        .iter()
        .map(|arg| file_name(arg.as_ref()))
        .find(|name| !is_wine_loader(name));
    file_name(name) == GAME_EXE
        || file_name(exe) == GAME_EXE
        || started.is_some_and(|name| name == GAME_EXE)
}

/// The part after the last slash of either kind, in lower case.
fn file_name(path: &str) -> String {
    let path = path.trim().trim_matches('"');
    path.rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_lowercase()
}

fn is_wine_loader(name: &str) -> bool {
    matches!(
        name,
        "wine" | "wine64" | "wine-preloader" | "wine64-preloader"
    )
}

#[cfg(test)]
mod tests;
