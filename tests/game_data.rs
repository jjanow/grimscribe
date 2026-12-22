//! The names and rules of a real install. Runs only when `GRIMOIRE_GAME` names its folder, and only reads.
//!
//! No name from the game is written here. What the tables say about each other is checked instead:
//! that only holds if every number and offset is right.

use std::path::Path;

use grimscribe::paths::{self, Roots};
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
