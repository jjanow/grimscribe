//! Everything here runs on folder trees made for the test, except the ignored one at the end.

use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

/// A made-up disk, removed when the test ends, also when it fails.
struct Tree(PathBuf);

impl Tree {
    fn new() -> Tree {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("grimscribe-paths-{}-{n}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        fs::create_dir(&dir).unwrap();
        Tree(real_path(&dir))
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }

    fn file(&self, path: &str, content: &str) -> PathBuf {
        let path = self.at(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path
    }

    fn dir(&self, path: &str) -> PathBuf {
        let path = self.at(path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    /// Puts an install at `path`.
    fn game(&self, path: &str) -> PathBuf {
        self.file(&format!("{path}/{GAME_EXE}"), "MZ");
        self.file(&format!("{path}/{GAME_PACK}"), "pack");
        self.at(path)
    }

    /// Roots with only a home folder, `home`, and its config folder.
    fn roots(&self) -> Roots {
        Roots {
            home: Some(self.dir("home")),
            config: Some(self.at("home/.config")),
            ..Roots::default()
        }
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn found(roots: &Roots) -> Vec<(PathBuf, String)> {
    find_installs(roots)
        .into_iter()
        .map(|f| (f.dir, f.source))
        .collect()
}

fn numbers(saves: &[SaveSlot]) -> Vec<u8> {
    saves.iter().map(|s| s.number).collect()
}

const COMMON: &str = "steamapps/common/Grimoire_Heralds_of_the_Winged_Exemplar";
const MANIFEST: &str = "steamapps/appmanifest_650670.acf";
const LIBRARIES: &str = "steamapps/libraryfolders.vdf";

/// A `libraryfolders.vdf` as Steam writes it now.
fn libraries_file(paths: &[&str]) -> String {
    let mut out = String::from("\"libraryfolders\"\n{\n");
    for (i, path) in paths.iter().enumerate() {
        let path = path.replace('\\', "\\\\");
        out += &format!(
            "\t\"{i}\"\n\t{{\n\t\t\"path\"\t\t\"{path}\"\n\t\t\"label\"\t\t\"\"\n\t\t\"apps\"\n\t\t{{\n\t\t\t\"650670\"\t\t\"123\"\n\t\t}}\n\t}}\n"
        );
    }
    out + "}\n"
}

#[test]
fn library_paths_in_both_formats() {
    let new = libraries_file(&[
        r"C:\Program Files (x86)\Steam",
        r"D:\new\tools",
        "/data/Steam",
    ]);
    assert_eq!(
        library_paths(&new),
        [
            r"C:\Program Files (x86)\Steam",
            r"D:\new\tools",
            "/data/Steam"
        ]
    );
    let old = r#""LibraryFolders" { "TimeNextStatsReport" "1" "1" "E:\\Games\\Steam" }"#;
    assert_eq!(library_paths(old), [r"E:\Games\Steam"]);
}

#[test]
fn damaged_vdf_gives_what_is_readable() {
    let whole = libraries_file(&["/one", "/two"]);
    let cut = &whole[..whole.find("/two").unwrap() + 2];
    assert_eq!(library_paths(cut), ["/one"]);
    for text in [
        "",
        "garbage {",
        "}}}",
        "\"a",
        "{{{{",
        "\"libraryfolders\"",
        "\"libraryfolders\" \"x\"",
        "[",
        "\\",
        "\"\\",
    ] {
        assert!(library_paths(text).is_empty(), "{text:?}");
    }
    let odd =
        "\u{feff}// note\nlibraryfolders { } } \"libraryfolders\" { 0 [$WIN32] { path \"/x\" } }";
    assert_eq!(library_paths(odd), ["/x"]);
    // Absurd nesting is cut off, not a stack overflow.
    assert_eq!(vdf::parse(&"{".repeat(10_000)).len(), 1);
}

#[test]
fn install_dir_must_be_a_plain_name() {
    let read =
        |name: &str| install_dir_name(&format!("\"AppState\" {{ \"installdir\" \"{name}\" }}"));
    assert_eq!(read("Grim").as_deref(), Some("Grim"));
    for bad in ["", ".", "..", "../x", r"a\\b", "C:x"] {
        assert_eq!(read(bad), None, "{bad:?}");
    }
    assert_eq!(install_dir_name("\"AppState\" { \"insta"), None);
}

#[test]
fn steam_on_linux_and_macos() {
    for (steam, source) in [
        (".steam/steam", "Steam"),
        (".local/share/Steam", "Steam"),
        (
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            "Steam (Flatpak)",
        ),
        ("snap/steam/common/.local/share/Steam", "Steam (Snap)"),
        ("Library/Application Support/Steam", "Steam"),
    ] {
        let t = Tree::new();
        let game = t.game(&format!("home/{steam}/{COMMON}"));
        assert_eq!(found(&t.roots()), [(game, source.to_string())], "{steam}");
    }
}

#[test]
fn steam_below_a_moved_data_folder_and_from_the_registry() {
    let t = Tree::new();
    let data = t.game(&format!("data/Steam/{COMMON}"));
    let registry = t.game(&format!("pf/Steam/{COMMON}"));
    let roots = Roots {
        data: Some(t.at("data")),
        steam: vec![t.at("missing"), t.at("pf/Steam")],
        ..t.roots()
    };
    let steam = || "Steam".to_string();
    assert_eq!(found(&roots), [(registry, steam()), (data, steam())]);
}

#[test]
fn steam_follows_libraries_and_manifests() {
    let t = Tree::new();
    let steam = "home/.local/share/Steam";
    let extra = t.game("disk 2/Lib/steamapps/common/Renamed");
    t.file(
        &format!("disk 2/Lib/{MANIFEST}"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"650670\"\n\t\"installdir\"\t\t\"Renamed\"\n}\n",
    );
    // No manifest here, and a broken one in the next: the usual name is tried.
    let plain = t.game(&format!("lib3/{COMMON}"));
    let broken = t.game(&format!("lib4/{COMMON}"));
    t.file(&format!("lib4/{MANIFEST}"), "\"AppState\" { \"installdir");
    let listed: Vec<PathBuf> = ["disk 2/Lib", "gone", "lib3", "lib4"]
        .iter()
        .map(|p| t.at(p))
        .collect();
    let listed: Vec<&str> = listed.iter().map(|p| p.to_str().unwrap()).collect();
    t.file(&format!("{steam}/{LIBRARIES}"), &libraries_file(&listed));
    let dirs: Vec<PathBuf> = found(&t.roots()).into_iter().map(|f| f.0).collect();
    assert_eq!(dirs, [extra, plain, broken]);
}

#[test]
fn manifest_name_comes_before_the_usual_one() {
    let t = Tree::new();
    let steam = "home/.local/share/Steam";
    let usual = t.game(&format!("{steam}/{COMMON}"));
    let named = t.game(&format!("{steam}/steamapps/common/Zed"));
    t.file(
        &format!("{steam}/{MANIFEST}"),
        "\"AppState\" { \"installdir\" \"Zed\" }",
    );
    let dirs: Vec<PathBuf> = found(&t.roots()).into_iter().map(|f| f.0).collect();
    assert_eq!(dirs, [named, usual]);
}

#[test]
fn broken_library_file_still_finds_the_steam_folder_itself() {
    let t = Tree::new();
    let game = t.game(&format!("home/.local/share/Steam/{COMMON}"));
    t.file(
        &format!("home/.local/share/Steam/{LIBRARIES}"),
        "\"libraryfolders\" { \"0\" { \"path",
    );
    assert_eq!(found(&t.roots()), [(game, "Steam".into())]);
}

#[test]
fn steam_and_gog_in_bottles() {
    for (prefix, name) in [
        (".wine", "Wine"),
        (".local/share/bottles/bottles/b", "Bottles"),
        (
            ".var/app/com.usebottles.bottles/data/bottles/bottles/b",
            "Bottles",
        ),
        (".cxoffice/b", "CrossOver"),
        (
            "Library/Application Support/CrossOver/Bottles/b",
            "CrossOver",
        ),
        (
            "Library/Containers/com.isaacmarovitz.Whisky/Bottles/b",
            "Whisky",
        ),
        (
            "Applications/Wineskin/G.app/Contents/SharedSupport/prefix",
            "Wineskin",
        ),
        ("Games/Heroic/Prefixes/default/Grimoire", "Heroic"),
        ("Games/Heroic/Prefixes/Grimoire/pfx", "Heroic"),
        ("Games/grimoire", "Wine"),
    ] {
        let t = Tree::new();
        let drive = format!("home/{prefix}/drive_c");
        let steam = t.game(&format!("{drive}/Program Files (x86)/Steam/{COMMON}"));
        let gog = t.game(&format!("{drive}/GOG Games/Grimoire"));
        let galaxy = t.game(&format!("{drive}/Program Files (x86)/GOG Galaxy/Games/G"));
        assert_eq!(
            found(&t.roots()),
            [
                (steam, format!("Steam ({name})")),
                (gog, format!("GOG ({name})")),
                (galaxy, format!("GOG ({name})")),
            ],
            "{prefix}"
        );
    }
}

#[cfg(unix)]
#[test]
fn windows_library_paths_inside_a_bottle() {
    let t = Tree::new();
    let steam = "home/.wine/drive_c/Program Files (x86)/Steam";
    let on_c = t.game(&format!("home/.wine/drive_c/Games/Lib/{COMMON}"));
    let on_d = t.game(&format!("disk/Lib/{COMMON}"));
    t.dir("home/.wine/dosdevices");
    std::os::unix::fs::symlink(t.at("disk"), t.at("home/.wine/dosdevices/d:")).unwrap();
    t.file(
        &format!("{steam}/{LIBRARIES}"),
        // The disk says "Games/Lib": Windows doesn't care, so neither may we.
        &libraries_file(&[r"c:\GAMES\lib", r"D:\Lib", r"E:\Lib", "é:", "C:"]),
    );
    let wine = || "Steam (Wine)".to_string();
    assert_eq!(found(&t.roots()), [(on_c, wine()), (on_d, wine())]);
    // Outside a bottle such a path leads nowhere.
    assert_eq!(local_path(&t.at("home/Steam"), r"D:\Lib"), None);
}

#[test]
fn gog_from_registry_and_common_folders() {
    let t = Tree::new();
    let registry = t.game("custom/Grim");
    let parent = t.game("GOG Galaxy/Games/Grimoire");
    let home_gog = t.game("home/GOG Games/Grimoire");
    let games = t.game("home/Games/Grimoire");
    t.dir("home/GOG Games/Other");
    let roots = Roots {
        gog: vec![t.at("uninstalled"), registry.clone()],
        gog_parents: vec![t.at("missing"), t.at("GOG Galaxy/Games")],
        ..t.roots()
    };
    assert_eq!(
        found(&roots),
        [
            (registry, "GOG".to_string()),
            (parent, "GOG".into()),
            (home_gog, "GOG".into()),
            (games, "Games folder".into()),
        ]
    );
}

#[test]
fn heroic_list_of_installed_games() {
    for config in [
        ".config/heroic",
        ".var/app/com.heroicgameslauncher.hgl/config/heroic",
        "Library/Application Support/heroic",
    ] {
        let t = Tree::new();
        let game = t.game("elsewhere/Grimoire");
        let other = t.game("elsewhere/Other");
        let list = serde_json::json!({ "installed": [
            { "appName": "1", "install_path": other },
            { "appName": GOG_GAME_ID },
            { "appName": GOG_GAME_ID, "install_path": game },
        ]});
        let file = format!("home/{config}/gog_store/installed.json");
        t.file(&file, &list.to_string());
        assert_eq!(found(&t.roots()), [(game, "GOG (Heroic)".into())]);
        for broken in ["", "{", "[]", "3", "{\"installed\":{}}"] {
            t.file(&file, broken);
            assert!(found(&t.roots()).is_empty(), "{broken:?}");
        }
    }
}

#[cfg(unix)]
#[test]
fn links_to_one_folder_count_once() {
    use std::os::unix::fs::symlink;
    let t = Tree::new();
    let game = t.game(&format!("home/.local/share/Steam/{COMMON}"));
    t.dir("home/.steam");
    symlink(t.at("home/.local/share/Steam"), t.at("home/.steam/steam")).unwrap();
    symlink(t.at("home/.local/share/Steam"), t.at("home/.steam/root")).unwrap();
    t.dir("home/Games");
    symlink(&game, t.at("home/Games/Grimoire")).unwrap();
    assert_eq!(found(&t.roots()), [(game, "Steam".into())]);
}

#[cfg(unix)]
#[test]
fn a_link_into_the_flatpak_folder_is_labelled_flatpak() {
    let t = Tree::new();
    let steam = "home/.var/app/com.valvesoftware.Steam/.local/share/Steam";
    let game = t.game(&format!("{steam}/{COMMON}"));
    t.dir("home/.steam");
    std::os::unix::fs::symlink(t.at(steam), t.at("home/.steam/steam")).unwrap();
    assert_eq!(found(&t.roots()), [(game, "Steam (Flatpak)".into())]);
}

#[test]
fn an_install_needs_program_and_pack() {
    let t = Tree::new();
    t.file("home/Games/A/Grimoire.exe", "MZ");
    t.file("home/Games/B/BUNDLE-Z.RSF", "pack");
    t.file("home/Games/C/Grimoire.exe", "MZ");
    t.dir("home/Games/C/BUNDLE-Z.RSF");
    t.file("home/Games/D/001.SVG", "save");
    assert!(found(&t.roots()).is_empty());
    assert!(found(&Roots::default()).is_empty());
}

#[test]
fn letter_case_does_not_matter() {
    let t = Tree::new();
    let dir = "home/.local/share/Steam/SteamApps/Common/grimoire_heralds_of_the_winged_exemplar";
    let exe = t.file(&format!("{dir}/GRIMOIRE.EXE"), "MZ");
    let pack = t.file(&format!("{dir}/bundle-z.rsf"), "pack");
    let installs = find_installs(&t.roots());
    assert_eq!(installs.len(), 1);
    assert_eq!(installs[0].exe.as_ref(), Some(&exe));
    assert_eq!(installs[0].pack.as_ref(), Some(&pack));
}

#[test]
fn slot_names() {
    for (name, slot) in [
        ("001.SVG", Some(1)),
        ("012.svg", Some(12)),
        ("007.SvG", Some(7)),
        ("000.SVG", None),
        ("013.SVG", None),
        ("257.SVG", None),
        ("1.SVG", None),
        ("0001.SVG", None),
        ("+01.SVG", None),
        ("001.SVG.bak", None),
        ("001.bak.SVG", None),
        ("001 - Copy.SVG", None),
        ("001SVG", None),
        ("", None),
    ] {
        assert_eq!(slot_number(name), slot, "{name:?}");
    }
}

#[test]
fn saves_are_listed_by_slot() {
    let t = Tree::new();
    let twelve = t.file("g/012.svg", "123");
    let one = t.file("g/001.SVG", "12345");
    for name in ["000.SVG", "013.SVG", "001.SVG.bak", "Grimoire.exe"] {
        t.file(&format!("g/{name}"), "x");
    }
    t.dir("g/003.SVG");
    let saves = list_saves(&t.at("g"), SavePlace::GameFolder).unwrap();
    assert_eq!(numbers(&saves), [1, 12]);
    assert_eq!((&saves[0].path, saves[0].size), (&one, 5));
    assert_eq!((&saves[1].path, saves[1].size), (&twelve, 3));
    let modified = fs::metadata(&one).unwrap().modified().unwrap();
    assert_eq!(saves[0].modified, Some(modified));
    assert!(list_saves(&t.at("missing"), SavePlace::GameFolder).is_err());
}

#[test]
fn one_slot_in_two_letter_cases() {
    let t = Tree::new();
    let lower = t.file("g/001.svg", "lower");
    let upper = t.file("g/001.SVG", "UPPER!");
    if fs::read_to_string(&lower).unwrap() != "lower" {
        return; // This disk ignores letter case, so there is only one file.
    }
    let saves = list_saves(&t.at("g"), SavePlace::GameFolder).unwrap();
    assert_eq!(numbers(&saves), [1]);
    assert_eq!((&saves[0].path, saves[0].size), (&upper, 6));
    assert_eq!(saves[0].duplicates, [lower]);
}

#[test]
fn opening_a_chosen_folder() {
    let t = Tree::new();
    let roots = t.roots();
    let game = open_folder(&roots, &t.game("game")).unwrap();
    assert!(game.is_install());
    assert!(game.saves().unwrap().is_empty());

    t.file("saves/004.svg", "x");
    let saves = open_folder(&roots, &t.at("saves")).unwrap();
    assert!(!saves.is_install());
    assert_eq!(numbers(&saves.saves().unwrap()), [4]);

    t.file("other/picture.svg", "x");
    assert!(open_folder(&roots, &t.at("other")).is_err());
    assert!(open_folder(&roots, &t.at("missing")).is_err());
}

#[test]
fn saves_redirected_by_windows() {
    let t = Tree::new();
    let place = format!("Program Files (x86)/Steam/{COMMON}");
    let game = t.game(&format!("c/{place}"));
    t.file(&format!("c/{place}/001.SVG"), "old");
    let roots = Roots {
        steam: vec![t.at("c/Program Files (x86)/Steam")],
        program_files: vec![t.at("c/Program Files"), t.at("c/Program Files (x86)")],
        virtual_store: Some(t.at("local/VirtualStore")),
        ..t.roots()
    };
    let install = find_installs(&roots).remove(0);
    assert_eq!(install.dir, game);
    assert_eq!(install.virtual_store(), None);
    assert_eq!(numbers(&install.saves().unwrap()), [1]);

    // The store appears while the folder is open.
    let store = t.at(&format!("local/VirtualStore/{place}"));
    t.file(&format!("local/VirtualStore/{place}/001.SVG"), "newer");
    t.file(&format!("local/VirtualStore/{place}/002.SVG"), "x");
    assert_eq!(install.virtual_store(), Some(store.as_path()));
    let saves = install.saves().unwrap();
    let places: Vec<_> = saves.iter().map(|s| (s.number, s.place)).collect();
    assert_eq!(
        places,
        [
            (1, SavePlace::GameFolder),
            (1, SavePlace::VirtualStore),
            (2, SavePlace::VirtualStore)
        ]
    );

    // Picked directly, the store is still recognised.
    let picked = open_folder(&roots, &store).unwrap();
    let saves = picked.saves().unwrap();
    assert_eq!(numbers(&saves), [1, 2]);
    assert!(saves.iter().all(|s| s.place == SavePlace::VirtualStore));

    // Elsewhere nothing is redirected.
    let elsewhere = open_folder(&roots, &t.game("d/Games/Grimoire")).unwrap();
    assert_eq!(elsewhere.redirect, None);
}

#[test]
fn remembered_folder_round_trip() {
    let t = Tree::new();
    let roots = t.roots();
    assert_eq!(remembered_folder(&roots), None);
    let first = t.game("first");
    remember_folder(&roots, &first).unwrap();
    assert_eq!(remembered_folder(&roots), Some(first));

    let file = roots.settings_file().unwrap();
    let kept = r#"{"window":{"w":900,"on":[true,null]},"game_folder":"/x","zoom":1.25}"#;
    fs::write(&file, kept).unwrap();
    let second = t.game("second");
    remember_folder(&roots, &second).unwrap();
    let mut expected: Value = serde_json::from_str(kept).unwrap();
    expected["game_folder"] = second.to_str().unwrap().into();
    let written: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(written, expected);
    // No temporary file stays behind.
    assert_eq!(entries(file.parent().unwrap()), [file]);
}

#[test]
fn damaged_or_stale_settings_are_no_error() {
    let t = Tree::new();
    let roots = t.roots();
    let installed = t.game("home/Games/Grimoire");
    let chosen = t.game("chosen");
    let file = roots.settings_file().unwrap();
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    for bad in [
        &b""[..],
        b"{\"game_folder\":",
        b"[1]",
        b"\xff\xfe\0",
        b"{\"game_folder\":7}",
        b"{\"game_folder\":\"\"}",
        b"{\"game_folder\":\"relative\"}",
    ] {
        fs::write(&file, bad).unwrap();
        assert_eq!(remembered_folder(&roots), None);
        assert_eq!(startup_folder(&roots).unwrap().dir, installed);
        remember_folder(&roots, &chosen).unwrap();
        assert_eq!(startup_folder(&roots).unwrap().dir, chosen);
    }
    remember_folder(&roots, &t.at("deleted since")).unwrap();
    assert_eq!(startup_folder(&roots).unwrap().dir, installed);

    // Without a config folder nothing is remembered, and nothing breaks.
    let nowhere = Roots::default();
    assert_eq!(remembered_folder(&nowhere), None);
    assert!(remember_folder(&nowhere, &chosen).is_err());
    assert_eq!(startup_folder(&nowhere), None);
}

#[test]
fn a_failed_settings_write_leaves_nothing_behind() {
    let t = Tree::new();
    let roots = t.roots();
    // A folder in the file's place makes the final rename fail.
    let file = roots.settings_file().unwrap();
    fs::create_dir_all(file.join("x")).unwrap();
    assert!(write_settings(&file, Map::new()).is_err());
    assert_eq!(entries(file.parent().unwrap()), [file]);
}

#[test]
fn settings_that_cannot_be_read_are_not_replaced() {
    let t = Tree::new();
    let roots = t.roots();
    // A folder in the file's place can't be read, whoever runs the test.
    let file = roots.settings_file().unwrap();
    fs::create_dir_all(&file).unwrap();
    assert_eq!(remembered_folder(&roots), None);
    assert!(remember_folder(&roots, &t.at("g")).is_err());
    assert!(file.is_dir());
}

#[test]
fn verbatim_windows_paths_are_shown_plainly() {
    let plain = |p| without_verbatim_prefix(p);
    assert_eq!(plain(r"\\?\C:\Games\G").as_deref(), Some(r"C:\Games\G"));
    assert_eq!(plain(r"\\?\UNC\nas\g").as_deref(), Some(r"\\nas\g"));
    assert_eq!(plain(r"\\?\Volume{1}\g"), None);
    assert_eq!(plain(r"C:\Games"), None);
    assert_eq!(plain(&format!(r"\\?\C:\{}", "x".repeat(300))), None);
}

/// Shows what the search finds here. Reads only.
/// `cargo test -- --ignored --nocapture real_search`
#[test]
#[ignore = "looks at this machine's real folders"]
fn real_search_on_this_machine() {
    let roots = Roots::system();
    println!("{roots:#?}\nremembered: {:?}", remembered_folder(&roots));
    for folder in find_installs(&roots) {
        println!("{folder:#?}");
        for save in folder.saves().unwrap() {
            println!("  {save:?}");
        }
    }
}
