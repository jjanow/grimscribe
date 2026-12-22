//! Finding the game and its saves.
//!
//! The game keeps its saves (`001.SVG` to `012.SVG`) in its own folder, so finding the install finds
//! both. [`find_installs`] looks through Steam libraries, GOG folders, Heroic and Wine bottles;
//! [`open_folder`] opens a folder the user picked; [`startup_folder`] prefers the remembered one.
//!
//! Nothing here asks the system where to look except [`Roots::system`]. Everything else works on the
//! [`Roots`] it is given, so tests run on made-up folder trees. Only [`remember_folder`] writes, and
//! only the program's own settings file.
//!
//! The folders of the macOS wrappers and of Heroic are their usual places and have not been checked
//! on such a machine `[?]`. A copy that isn't found can always be picked by hand.

mod vdf;

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::{Map, Value};

pub const STEAM_APP_ID: &str = "650670";
pub const GOG_GAME_ID: &str = "1569130440";
pub const GAME_EXE: &str = "Grimoire.exe";
pub const GAME_PACK: &str = "BUNDLE-Z.RSF";
pub const GAME_LIBRARY: &str = "RPG100.LIB";
/// Save slots are numbered from 1 to this.
pub const LAST_SLOT: u8 = 12;

/// Steam's folder name for the game, used when its manifest is missing or unreadable.
const STEAM_FOLDER: &str = "Grimoire_Heralds_of_the_Winged_Exemplar";
const FOLDER_KEY: &str = "game_folder";

/// Every place a search starts from.
#[derive(Clone, Debug, Default)]
pub struct Roots {
    pub home: Option<PathBuf>,
    /// The user's data folder (`~/.local/share` or wherever it was moved).
    pub data: Option<PathBuf>,
    /// The user's config folder. The settings file is in `grimscribe` below it, Heroic's in `heroic`.
    pub config: Option<PathBuf>,
    /// Steam installations known from the registry.
    pub steam: Vec<PathBuf>,
    /// Game folders known from GOG's registry entries.
    pub gog: Vec<PathBuf>,
    /// Folders whose subfolders are GOG games.
    pub gog_parents: Vec<PathBuf>,
    /// Windows' `Program Files` folders.
    pub program_files: Vec<PathBuf>,
    /// `%LOCALAPPDATA%\VirtualStore`.
    pub virtual_store: Option<PathBuf>,
}

impl Roots {
    /// The places on this machine for the current user.
    pub fn system() -> Roots {
        #[allow(unused_mut)]
        let mut roots = Roots {
            home: dirs::home_dir(),
            data: dirs::data_dir(),
            config: dirs::config_dir(),
            ..Roots::default()
        };
        #[cfg(windows)]
        add_windows_roots(&mut roots);
        roots
    }

    /// The program's settings file, whether or not it exists yet.
    pub fn settings_file(&self) -> Option<PathBuf> {
        Some(
            self.config
                .as_ref()?
                .join("grimscribe")
                .join("settings.json"),
        )
    }
}

#[cfg(windows)]
fn add_windows_roots(roots: &mut Roots) {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    let read = |hive, key: &str, value: &str| -> Option<PathBuf> {
        let key = RegKey::predef(hive).open_subkey(key).ok()?;
        let text: String = key.get_value(value).ok()?;
        (!text.is_empty()).then(|| PathBuf::from(text))
    };
    for var in ["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432"] {
        if let Some(dir) = std::env::var_os(var) {
            push_unique(&mut roots.program_files, PathBuf::from(dir));
        }
    }

    roots.steam.extend(read(
        HKEY_CURRENT_USER,
        r"Software\Valve\Steam",
        "SteamPath",
    ));
    for key in [r"SOFTWARE\WOW6432Node\Valve\Steam", r"SOFTWARE\Valve\Steam"] {
        roots
            .steam
            .extend(read(HKEY_LOCAL_MACHINE, key, "InstallPath"));
    }
    for (hive, key) in [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\GOG.com\Games"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\GOG.com\Games"),
        (HKEY_CURRENT_USER, r"SOFTWARE\GOG.com\Games"),
    ] {
        roots
            .gog
            .extend(read(hive, &format!(r"{key}\{GOG_GAME_ID}"), "path"));
    }

    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    roots
        .gog_parents
        .push(PathBuf::from(format!(r"{drive}\GOG Games")));
    for dir in &roots.program_files {
        roots.steam.push(dir.join("Steam"));
        roots.gog_parents.push(dir.join(r"GOG Galaxy\Games"));
        roots.gog_parents.push(dir.join("GOG Games"));
    }
    roots.virtual_store = dirs::data_local_dir().map(|dir| dir.join("VirtualStore"));
}

/// A folder the editor can open: a full install, or just some saves.
#[derive(Clone, Debug, PartialEq)]
pub struct GameFolder {
    /// The folder's real path.
    pub dir: PathBuf,
    /// Where it was found, for the user: "Steam (Flatpak)", "GOG", "Chosen folder".
    pub source: String,
    /// `Grimoire.exe` under the name it has on disk.
    pub exe: Option<PathBuf>,
    /// `BUNDLE-Z.RSF` under the name it has on disk.
    pub pack: Option<PathBuf>,
    /// Where Windows would keep redirected copies of this folder's files.
    redirect: Option<PathBuf>,
    /// This folder is itself inside the VirtualStore.
    redirected: bool,
}

impl GameFolder {
    /// Whether this is a full install. Without the program and its data pack there are no names for
    /// items, spells and the rest, only numbers.
    pub fn is_install(&self) -> bool {
        self.exe.is_some() && self.pack.is_some()
    }

    /// The VirtualStore copy of this folder, if there is one now.
    pub fn virtual_store(&self) -> Option<&Path> {
        self.redirect.as_deref().filter(|dir| dir.is_dir())
    }

    /// The character Library here and the one in the VirtualStore copy, if they are there.
    pub fn libraries(&self) -> Vec<LibraryFile> {
        let own = if self.redirected {
            SavePlace::VirtualStore
        } else {
            SavePlace::GameFolder
        };
        let places = [
            (Some(&self.dir), own),
            (self.redirect.as_ref(), SavePlace::VirtualStore),
        ];
        places
            .into_iter()
            .filter_map(|(dir, place)| {
                let path = find_file(dir?, GAME_LIBRARY)?;
                let meta = fs::metadata(&path).ok()?;
                Some(LibraryFile {
                    path,
                    size: meta.len(),
                    modified: meta.modified().ok(),
                    place,
                })
            })
            .collect()
    }

    /// The saves here and in the VirtualStore copy, by slot number. When a slot is in both, the one
    /// in the game folder comes first, but a game whose writes are redirected reads the other one.
    pub fn saves(&self) -> io::Result<Vec<SaveSlot>> {
        let place = if self.redirected {
            SavePlace::VirtualStore
        } else {
            SavePlace::GameFolder
        };
        let mut saves = list_saves(&self.dir, place)?;
        if let Some(dir) = &self.redirect {
            match list_saves(dir, SavePlace::VirtualStore) {
                Ok(more) => saves.extend(more),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        saves.sort_by_key(|s| s.number);
        Ok(saves)
    }
}

/// Which copy of the game folder a save is in.
///
/// Windows can redirect what an old program writes below `Program Files` to a private copy of the
/// folder, `%LOCALAPPDATA%\VirtualStore\Program Files...`. Whether that ever happens to this game is
/// unproven `[?]`: Steam and GOG normally make their game folders writable, which avoids it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavePlace {
    GameFolder,
    VirtualStore,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LibraryFile {
    pub path: PathBuf,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub place: SavePlace,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SaveSlot {
    /// 1 to 12.
    pub number: u8,
    /// The file under the exact name it has on disk.
    pub path: PathBuf,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub place: SavePlace,
    /// Other files for the same slot that differ only in letter case; see [`list_saves`].
    pub duplicates: Vec<PathBuf>,
}

/// The slot number of a save file name: `001.SVG` to `012.SVG` in any letter case, nothing else.
pub fn slot_number(name: &str) -> Option<u8> {
    let (digits, extension) = name.split_once('.')?;
    if digits.len() != 3
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || !extension.eq_ignore_ascii_case("svg")
    {
        return None;
    }
    digits.parse().ok().filter(|n| (1..=LAST_SLOT).contains(n))
}

/// The save slots in `dir`, by number.
///
/// A case-sensitive disk can hold both `001.SVG` and `001.svg`. The slot is then the first name in
/// byte order, which puts capitals first: `001.SVG`, the name the game itself writes, always wins.
/// The others are in `duplicates`, so the window can warn about them. (Wine also tries the exact
/// name before looking for other spellings `[?]`, so this should be the file the game reads.)
pub fn list_saves(dir: &Path, place: SavePlace) -> io::Result<Vec<SaveSlot>> {
    let mut names: Vec<(u8, String)> = fs::read_dir(dir)?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            Some((slot_number(&name)?, name))
        })
        .collect();
    names.sort();
    let mut slots: Vec<SaveSlot> = Vec::new();
    for (number, name) in names {
        let path = dir.join(name);
        let Ok(meta) = fs::metadata(&path) else {
            continue; // Removed since the listing, or a dead link.
        };
        if !meta.is_file() {
            continue;
        }
        match slots.last_mut() {
            Some(last) if last.number == number => last.duplicates.push(path),
            _ => slots.push(SaveSlot {
                number,
                path,
                size: meta.len(),
                modified: meta.modified().ok(),
                place,
                duplicates: Vec::new(),
            }),
        }
    }
    Ok(slots)
}

/// Opens a folder the user picked. The error is a message for them.
pub fn open_folder(roots: &Roots, dir: &Path) -> Result<GameFolder, String> {
    if let Err(e) = fs::read_dir(dir) {
        return Err(format!("Can't read the folder {}: {e}", dir.display()));
    }
    let folder = inspect(roots, dir, "Chosen folder");
    let has_saves = || folder.saves().is_ok_and(|saves| !saves.is_empty());
    if folder.is_install() || has_saves() {
        Ok(folder)
    } else {
        Err(format!(
            "{} holds neither the game ({GAME_EXE} and {GAME_PACK}) nor any saves (001.SVG to 012.SVG).",
            dir.display()
        ))
    }
}

/// The folder to start with: the remembered one if it still opens, else the first install found.
pub fn startup_folder(roots: &Roots) -> Option<GameFolder> {
    remembered_folder(roots)
        .and_then(|dir| open_folder(roots, &dir).ok())
        .or_else(|| find_installs(roots).into_iter().next())
}

/// Every install found: Steam's first, then GOG's and Heroic's, then those in common folders and Wine
/// bottles. Each real folder is listed once, under the first source that led to it, and the order is
/// the same on every run.
pub fn find_installs(roots: &Roots) -> Vec<GameFolder> {
    let mut found: Vec<GameFolder> = Vec::new();
    let mut add = |dir: &Path, source: &str| {
        let folder = inspect(roots, dir, source);
        if folder.is_install() && !found.iter().any(|f| f.dir == folder.dir) {
            found.push(folder);
        }
    };
    let prefixes = roots.home.as_deref().map(wine_prefixes).unwrap_or_default();

    for steam in steam_roots(roots, &prefixes) {
        let source = steam_label(&steam);
        for library in library_folders(&steam) {
            for dir in steam_game_dirs(&library) {
                add(&dir, &source);
            }
        }
    }
    for dir in &roots.gog {
        add(dir, "GOG");
    }
    for config in heroic_configs(roots) {
        for dir in heroic_game_dirs(&config) {
            add(&dir, "GOG (Heroic)");
        }
    }
    for parent in &roots.gog_parents {
        for dir in subfolders(parent) {
            add(&dir, "GOG");
        }
    }
    if let Some(home) = &roots.home {
        for (parent, source) in [
            ("GOG Games", "GOG"),
            ("Games/Heroic", "Heroic"),
            ("Games", "Games folder"),
        ] {
            for dir in resolve(home, parent).iter().flat_map(|p| subfolders(p)) {
                add(&dir, source);
            }
        }
    }
    for prefix in &prefixes {
        let source = format!("GOG ({})", wrapper_name(prefix));
        for parent in [
            "drive_c/GOG Games",
            "drive_c/Program Files (x86)/GOG Galaxy/Games",
            "drive_c/Program Files/GOG Galaxy/Games",
            "drive_c/Program Files (x86)/GOG Games",
            "drive_c/Program Files/GOG Games",
        ] {
            for dir in resolve(prefix, parent).iter().flat_map(|p| subfolders(p)) {
                add(&dir, &source);
            }
        }
    }
    found
}

/// Looks at one folder without judging it.
fn inspect(roots: &Roots, dir: &Path, source: &str) -> GameFolder {
    let dir = real_path(dir);
    let store = roots.virtual_store.as_deref().map(real_path);
    GameFolder {
        source: source.into(),
        exe: find_file(&dir, GAME_EXE),
        pack: find_file(&dir, GAME_PACK),
        redirected: store.as_ref().is_some_and(|store| dir.starts_with(store)),
        redirect: store.and_then(|store| {
            roots.program_files.iter().find_map(|program_files| {
                let program_files = real_path(program_files);
                let below = dir.strip_prefix(&program_files).ok()?;
                Some(store.join(program_files.file_name()?).join(below))
            })
        }),
        dir,
    }
}

// Steam

/// The Steam installations that exist, each real folder once.
fn steam_roots(roots: &Roots, prefixes: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in &roots.steam {
        push_unique(&mut out, dir.clone());
    }
    if let Some(home) = &roots.home {
        for place in [
            ".steam/steam",
            ".steam/root",
            ".steam/debian-installation",
            ".local/share/Steam",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            ".var/app/com.valvesoftware.Steam/data/Steam",
            "snap/steam/common/.local/share/Steam",
            "Library/Application Support/Steam",
        ] {
            if let Some(dir) = resolve(home, place) {
                push_unique(&mut out, dir);
            }
        }
    }
    if let Some(data) = &roots.data {
        push_unique(&mut out, data.join("Steam"));
    }
    for prefix in prefixes {
        for place in [
            "drive_c/Program Files (x86)/Steam",
            "drive_c/Program Files/Steam",
        ] {
            if let Some(dir) = resolve(prefix, place) {
                push_unique(&mut out, dir);
            }
        }
    }
    out.retain(|dir| dir.is_dir());
    out
}

/// "Steam (Flatpak)" and the like. The real path counts too: `~/.steam/steam` is often a link into the
/// Flatpak or Snap folder.
fn steam_label(root: &Path) -> String {
    let real = real_path(root);
    let has = |name: &str| {
        [root, &real]
            .iter()
            .any(|path| path.components().any(|c| c.as_os_str() == name))
    };
    if has("drive_c") {
        format!("Steam ({})", wrapper_name(root))
    } else if has("com.valvesoftware.Steam") {
        "Steam (Flatpak)".into()
    } else if has("snap") {
        "Steam (Snap)".into()
    } else {
        "Steam".into()
    }
}

/// The library folders of a Steam installation, starting with the installation itself.
fn library_folders(steam: &Path) -> Vec<PathBuf> {
    let mut out = vec![steam.to_path_buf()];
    for file in ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"] {
        let Some(text) = resolve(steam, file).and_then(|file| read_text(&file)) else {
            continue;
        };
        for path in library_paths(&text) {
            if let Some(dir) = local_path(steam, &path).filter(|dir| dir.is_dir()) {
                push_unique(&mut out, dir);
            }
        }
    }
    out
}

/// The paths in a `libraryfolders.vdf`: `"1" { "path" "D:\\Lib" }`, or `"1" "D:\\Lib"` in old ones.
fn library_paths(text: &str) -> Vec<String> {
    let file = vdf::parse(text);
    vdf::block(&file, "libraryfolders")
        .iter()
        .filter(|e| !e.key.is_empty() && e.key.bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|e| match &e.value {
            vdf::Value::Text(path) => Some(path.clone()),
            vdf::Value::Block(library) => vdf::text(library, "path").map(str::to_string),
        })
        .collect()
}

/// Where a library path from Steam's files is for us. A Steam inside a Wine bottle writes Windows
/// paths, which are mapped through the bottle's drives. `None` if the path can't be placed.
fn local_path(steam: &Path, path: &str) -> Option<PathBuf> {
    let bytes = path.as_bytes();
    let has_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if cfg!(windows) || !has_drive {
        return Some(PathBuf::from(path)).filter(|p| p.is_absolute());
    }
    let drive_c = steam
        .ancestors()
        .find(|dir| dir.file_name() == Some(OsStr::new("drive_c")))?;
    let drive = match bytes[0].to_ascii_lowercase() {
        b'c' => drive_c.to_path_buf(),
        letter => drive_c
            .parent()?
            .join("dosdevices")
            .join(format!("{}:", char::from(letter))),
    };
    resolve(&drive, &path[2..].replace('\\', "/"))
}

/// Where the game may be in a library: the folder its manifest names, then the usual one.
fn steam_game_dirs(library: &Path) -> Vec<PathBuf> {
    let manifest = resolve(
        library,
        &format!("steamapps/appmanifest_{STEAM_APP_ID}.acf"),
    )
    .and_then(|file| read_text(&file));
    let named = manifest.as_deref().and_then(install_dir_name);
    [named.as_deref(), Some(STEAM_FOLDER)]
        .into_iter()
        .flatten()
        .filter_map(|name| resolve(library, &format!("steamapps/common/{name}")))
        .collect()
}

/// `installdir` from an app manifest, if it is a plain folder name.
fn install_dir_name(manifest: &str) -> Option<String> {
    let file = vdf::parse(manifest);
    vdf::text(vdf::block(&file, "AppState"), "installdir")
        .filter(|name| !matches!(*name, "" | "." | "..") && !name.contains(['/', '\\', ':']))
        .map(str::to_string)
}

// Heroic and Wine

fn heroic_configs(roots: &Roots) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(config) = &roots.config {
        push_unique(&mut out, config.join("heroic"));
    }
    if let Some(home) = &roots.home {
        for place in [
            ".config/heroic",
            ".var/app/com.heroicgameslauncher.hgl/config/heroic",
            "Library/Application Support/heroic",
        ] {
            push_unique(&mut out, home.join(place));
        }
    }
    out
}

/// The game's folders in Heroic's list of installed GOG games.
fn heroic_game_dirs(config: &Path) -> Vec<PathBuf> {
    let list = read_text(&config.join("gog_store/installed.json"))
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .unwrap_or_default();
    list.get("installed")
        .unwrap_or(&list)
        .as_array()
        .into_iter()
        .flatten()
        .filter(|game| game.get("appName").and_then(Value::as_str) == Some(GOG_GAME_ID))
        .filter_map(|game| game.get("install_path")?.as_str())
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .collect()
}

/// Wine prefixes below `home`: Wine's own, and those of the programs that wrap it.
fn wine_prefixes(home: &Path) -> Vec<PathBuf> {
    let mut candidates = vec![home.join(".wine")];
    for parent in [
        ".local/share/bottles/bottles",
        ".var/app/com.usebottles.bottles/data/bottles/bottles",
        ".cxoffice",
        "Library/Application Support/CrossOver/Bottles",
        "Library/Containers/com.isaacmarovitz.Whisky/Bottles",
        "Library/Application Support/com.isaacmarovitz.Whisky/Bottles",
        "Games/Heroic/Prefixes",
        "Games/Heroic/Prefixes/default",
        "Games",
    ] {
        candidates.extend(subfolders(&home.join(parent)));
    }
    // A Wineskin or Kegworks wrapper is an app bundle with its prefix inside.
    for parent in ["Applications/Wineskin", "Applications/Kegworks"] {
        for app in subfolders(&home.join(parent)) {
            candidates.push(app.join("Contents/SharedSupport/prefix"));
        }
    }
    let mut out = Vec::new();
    for dir in candidates {
        // Proton keeps the prefix one level down.
        for prefix in [dir.join("pfx"), dir] {
            if prefix.join("drive_c").is_dir() {
                push_unique(&mut out, prefix);
            }
        }
    }
    out
}

/// The program a path inside a Wine prefix belongs to.
fn wrapper_name(path: &Path) -> &'static str {
    let path = path.to_string_lossy().replace('\\', "/");
    [
        ("/CrossOver/", "CrossOver"),
        ("/.cxoffice/", "CrossOver"),
        ("com.isaacmarovitz.Whisky", "Whisky"),
        (".app/Contents/SharedSupport/", "Wineskin"),
        ("/bottles/bottles/", "Bottles"),
        ("/Games/Heroic/", "Heroic"),
    ]
    .into_iter()
    .find(|(part, _)| path.contains(part))
    .map_or("Wine", |(_, name)| name)
}

// The remembered folder

/// The folder the user chose last. A missing or damaged settings file just means there is none; the
/// folder itself may be gone, which [`startup_folder`] checks.
pub fn remembered_folder(roots: &Roots) -> Option<PathBuf> {
    let settings = read_settings(&roots.settings_file()?).ok()?;
    let dir = PathBuf::from(settings.get(FOLDER_KEY)?.as_str()?);
    dir.is_absolute().then_some(dir)
}

/// Remembers `dir` for the next start. Everything else in the settings file is kept; a file that
/// isn't valid settings is replaced. One that is there but can't be read is an error, not a reason to
/// replace it.
pub fn remember_folder(roots: &Roots, dir: &Path) -> io::Result<()> {
    let file = roots
        .settings_file()
        .ok_or_else(|| io::Error::other("this system has no config folder"))?;
    let dir = dir.to_str().ok_or_else(|| {
        io::Error::other("the folder's name isn't valid Unicode, so it can't be remembered")
    })?;
    let mut settings = read_settings(&file)?;
    settings.insert(FOLDER_KEY.into(), dir.into());
    write_settings(&file, settings)
}

/// Another setting by its name. `None` if it was never stored.
pub fn setting(roots: &Roots, key: &str) -> Option<Value> {
    read_settings(&roots.settings_file()?).ok()?.remove(key)
}

/// Stores a setting and keeps the others, like [`remember_folder`].
pub fn store_setting(roots: &Roots, key: &str, value: Value) -> io::Result<()> {
    let file = roots
        .settings_file()
        .ok_or_else(|| io::Error::other("this system has no config folder"))?;
    let mut settings = read_settings(&file)?;
    settings.insert(key.into(), value);
    write_settings(&file, settings)
}

/// The settings; empty if the file is missing or damaged.
fn read_settings(file: &Path) -> io::Result<Map<String, Value>> {
    match fs::read(file) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Map::new()),
        Err(e) => Err(e),
    }
}

/// Writes a temporary file next to the settings and renames it over them, so a crash leaves either
/// the old settings or the new ones.
fn write_settings(file: &Path, settings: Map<String, Value>) -> io::Result<()> {
    // Follow a link, so the file it points to is replaced and not the link.
    let file = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let text = format!("{:#}\n", Value::Object(settings));
    let temporary = file.with_extension(format!("{}.tmp", std::process::id()));
    let written = fs::File::create(&temporary)
        .and_then(|mut f| {
            f.write_all(text.as_bytes())?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, &file));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

// Files and folders

/// Follows `path` (with `/`) down from `base`. A name that isn't there as written is looked for in
/// other letter cases, because Windows and Wine don't care about them and a Linux disk does.
fn resolve(base: &Path, path: &str) -> Option<PathBuf> {
    let mut at = base.to_path_buf();
    for name in path.split('/').filter(|name| !name.is_empty()) {
        let exact = at.join(name);
        at = if exact.exists() {
            exact
        } else {
            names_like(&at, name).into_iter().next()?
        };
    }
    at.exists().then_some(at)
}

/// The file `name` in `dir` under the name it has on disk: the exact one if there is one, else the
/// first in byte order that differs only in letter case.
fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut found = names_like(dir, name);
    found.retain(|path| path.is_file());
    let exact = found
        .iter()
        .position(|path| path.file_name() == Some(OsStr::new(name)));
    (!found.is_empty()).then(|| found.swap_remove(exact.unwrap_or(0)))
}

/// What `dir` holds under `name` in any letter case, in byte order.
fn names_like(dir: &Path, name: &str) -> Vec<PathBuf> {
    let mut out = entries(dir);
    out.retain(|path| {
        path.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    });
    out
}

fn subfolders(dir: &Path) -> Vec<PathBuf> {
    let mut out = entries(dir);
    out.retain(|path| path.is_dir());
    out
}

/// Everything in `dir`, sorted; nothing if it can't be read.
fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    out.sort();
    out
}

/// A text file, with bytes that aren't UTF-8 replaced rather than refused.
fn read_text(file: &Path) -> Option<String> {
    let bytes = fs::read(file).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Adds `dir` unless the same real folder is already there. The path is kept as given: where a Steam
/// folder sits inside a bottle matters later, and resolving links could lose it.
fn push_unique(list: &mut Vec<PathBuf>, dir: PathBuf) {
    let real = real_path(&dir);
    if !list.iter().any(|known| real_path(known) == real) {
        list.push(dir);
    }
}

/// The path with links resolved, or as given if it doesn't exist.
fn real_path(path: &Path) -> PathBuf {
    match fs::canonicalize(path) {
        Ok(real) if cfg!(windows) => match real.to_str().and_then(without_verbatim_prefix) {
            Some(plain) => PathBuf::from(plain),
            None => real,
        },
        Ok(real) => real,
        Err(_) => path.to_path_buf(),
    }
}

/// `\\?\C:\Games` as `C:\Games`. Windows resolves paths to the first form, which reads badly and which
/// some programs refuse. `None` if there is nothing to change or the plain form would be too long.
fn without_verbatim_prefix(path: &str) -> Option<String> {
    let rest = path.strip_prefix(r"\\?\")?;
    let plain = match rest.strip_prefix(r"UNC\") {
        Some(share) => format!(r"\\{share}"),
        None if rest.as_bytes().get(1) == Some(&b':') => rest.to_string(),
        None => return None,
    };
    (plain.len() < 260).then_some(plain)
}

#[cfg(test)]
mod tests;
