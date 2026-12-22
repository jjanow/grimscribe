//! The names and rules of a real install. Runs only when `GRIMOIRE_GAME` names its folder, and only reads.
//!
//! No name from the game is written here. What the tables say about each other is checked instead:
//! that only holds if every number and offset is right.

use std::path::Path;

use grimscribe::document::{Document, Kind};
use grimscribe::gear;
use grimscribe::items;
use grimscribe::paths::{self, Roots};
use grimscribe::race;
use grimscribe::record::RecordMut;
use grimscribe::rules::{self, GameData};

/// The item class of spellbooks.
const SPELLBOOK: u8 = 34;

/// A name without case, quotes and spaces.
fn plain(name: &str) -> String {
    let letters = name.chars().filter(|c| c.is_ascii_alphanumeric());
    letters.map(|c| c.to_ascii_lowercase()).collect()
}

#[test]
fn a_real_install_has_names_and_rules() {
    let Some(source) = std::env::var_os("GRIMOIRE_GAME") else {
        eprintln!("skipped: GRIMOIRE_GAME is not set");
        return;
    };
    let folder = paths::open_folder(&Roots::default(), Path::new(&source)).unwrap();
    let data = GameData::load(&folder);
    assert_eq!(data.problem(), None);
    let tables = data.tables().unwrap();

    assert_eq!(tables.items.len(), rules::ITEMS);
    assert_eq!(tables.skills.len() - 1, 49);
    assert_eq!(tables.spells.len() - 1, 221);
    assert_eq!(tables.races.len() - 1, 14);
    assert_eq!(tables.classes.len() - 1, 15);
    assert_eq!(tables.attributes.len() - 1, 11);
    assert_eq!(tables.conditions.len() - 1, 30);
    let printable = |s: &str| !s.is_empty() && s.bytes().all(|b| (b' '..=b'~').contains(&b));
    assert!(tables.items[1..].iter().all(|i| printable(&i.name)));
    assert!(tables.spells[1..].iter().all(|s| printable(&s.name)));
    assert!(tables.skills[1..].iter().all(|s| printable(&s.name)));

    // Nearly every spellbook is named after the spell it teaches; a few are spelled differently.
    let books = tables.items.iter().filter(|i| i.class == SPELLBOOK);
    let (same, other): (Vec<_>, Vec<_>) = books.partition(|book| {
        let spell = &tables.spells[usize::from(book.teaches)];
        plain(&book.name) == plain(&spell.name)
    });
    assert_eq!((same.len(), other.len()), (50, 4));

    // All that aren't offered are the 118 ways monsters and bare hands hit, and one unfinished bow.
    assert_eq!(items::catalogue(tables).count(), 1023 - 119);
    for item in &tables.items {
        assert!(usize::from(item.kind) < tables.item_kinds.len());
        assert!(usize::from(item.class) < tables.item_classes.len());
        assert!(usize::from(item.skill) < tables.skills.len());
        assert!(item.slot <= 10);
        assert!(item.weight >= 0);
        assert!(item.charges.0 <= item.charges.1);
    }
    for spell in &tables.spells {
        assert!(usize::from(spell.school) < tables.schools.len());
    }
    for (id, class) in (0u8..).zip(&tables.classes).skip(1) {
        assert!(!class.can_change_to(id));
        assert_ne!(class.changes, 0);
        assert!((1..=11).all(|a| class.minimum(a).is_none_or(|m| m <= 100)));
        // There is a spell for its first spell level.
        assert_ne!(class.casting_skill, 0);
        let first = Some(u16::from(class.first_spell_level));
        assert!(tables.spells.iter().any(|s| s.level_for(class) == first));
        let steps: Vec<i32> = (1..=40).map(|level| class.experience_step(level)).collect();
        assert_eq!(steps[0], steps[1]);
        assert!(steps[0] > 0 && steps[1..].is_sorted_by(|a, b| a < b));
    }
    for skill in &tables.skills[1..] {
        assert!((1..=3).contains(&skill.category));
    }
    for race in &tables.races[1..] {
        assert!((1..=10).all(|a| race.minimum(a).is_some_and(|m| (10..=100).contains(&m))));
    }
}

/// The game stores what it added up for worn items and what it set for the race. Doing both again must give the same
/// record, or the rules here aren't the game's. Needs `GRIMOIRE_SAVES` as well.
#[test]
fn worn_items_and_races_add_up_as_in_real_files() {
    let (Some(game), Some(saves)) = (
        std::env::var_os("GRIMOIRE_GAME"),
        std::env::var_os("GRIMOIRE_SAVES"),
    ) else {
        eprintln!("skipped: GRIMOIRE_GAME or GRIMOIRE_SAVES is not set");
        return;
    };
    let folder = paths::open_folder(&Roots::default(), Path::new(&game)).unwrap();
    let data = GameData::load(&folder);
    let tables = data.tables().unwrap();
    assert!((1..=40).all(|n| {
        [1, 2]
            .iter()
            .all(|&sex| data.portraits().picture(sex, n).is_some())
    }));
    assert!((1..=33).all(|n| data.portraits().npc_picture(n).is_some()));

    let (mut people, mut races) = (0, 0);
    for entry in std::fs::read_dir(&saves).unwrap().flatten() {
        let path = entry.path();
        let kind = match path.extension().and_then(|e| e.to_str()) {
            Some("SVG") => Kind::Save,
            Some("LIB") => Kind::Library,
            _ => continue,
        };
        let file = Document::open(kind, std::fs::read(&path).unwrap()).unwrap();
        for (n, r) in file.characters() {
            let mut bytes = *r.bytes();
            let mut again = RecordMut::new(&mut bytes).unwrap();
            gear::recompute(&mut again, Some(tables)).unwrap();
            // Creating a character ends with its load limit written where the weight goes. The first change of its
            // equipment puts that right.
            if kind == Kind::Library {
                again.set_load(r.load());
            }
            let changed = |bytes: &[u8]| -> Vec<String> {
                (0..bytes.len())
                    .filter(|&at| bytes[at] != r.bytes()[at])
                    .map(|at| format!("{at:#05x}: {} to {}", r.bytes()[at], bytes[at]))
                    .collect()
            };
            assert_eq!(changed(&bytes), [""; 0], "{} {n} worn", path.display());
            people += 1;
            if r.npc_number() == 0 {
                let mut same = race::change(&r, tables, r.race()).unwrap();
                // The unfixed game's sum of ailments also lands on the racial skill's last byte (0x1C8 + 4 * 17), and
                // stays there for a race without a power. Setting the race clears it.
                let stray = r.skill(0).is_some_and(|s| s.category == 0);
                if stray && tables.races[usize::from(r.race())].power.is_none() {
                    same[0x20C] = r.bytes()[0x20C];
                }
                assert_eq!(changed(&same), [""; 0], "{} {n} race", path.display());
                races += 1;
            }
        }
    }
    eprintln!("{people} characters, {races} races");
    assert!(people > 0 && races > 0);
}
