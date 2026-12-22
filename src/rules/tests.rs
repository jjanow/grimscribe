//! Everything here is made up, names and numbers included.

use super::*;
use crate::pack::tests::{keys, pack_file, text_entry, xor};
use crate::paths::{self, Roots};
use std::io::Cursor;
use std::path::PathBuf;

/// A class of which only the experience steps matter.
pub(crate) fn class_with_steps(steps: [i32; STEPS]) -> Class {
    Class {
        steps,
        ..Class::default()
    }
}

/// The made-up tables as the window gets them.
pub(crate) fn game_data() -> GameData {
    game_data_with(|_| {})
}

/// The same with something changed.
pub(crate) fn game_data_with(change: impl FnOnce(&mut Tables)) -> GameData {
    let mut tables = Fixture::new().read().unwrap();
    change(&mut tables);
    GameData {
        tables: Ok(tables),
        portraits: Portraits::default(),
    }
}

/// With one grey picture for every number the game has.
pub(crate) fn with_portraits(data: GameData) -> GameData {
    GameData {
        portraits: Portraits::plain(),
        ..data
    }
}

/// The unencoded parts of a data pack.
struct Fixture {
    texts: Vec<Vec<String>>,
    items: Vec<u8>,
    spells: Vec<u8>,
    rules: Vec<u8>,
    powers: Vec<u8>,
}

fn put(data: &mut [u8], at: usize, bytes: &[u8]) {
    data[at..at + bytes.len()].copy_from_slice(bytes);
}

impl Fixture {
    fn new() -> Fixture {
        let mut texts: Vec<Vec<String>> = [
            ("@ITEMS", ITEMS - 1),
            ("@SPELLS", 210),
            ("@SKILLS", SKILLS),
            ("@RACES", RACES),
            ("@MONSTYPE", CLASSES + 3),
            ("@ATTRIBUTES", ATTRIBUTES),
            ("@CONDITIONS", CONDITIONS),
            ("@RESISTANCES", RESISTANCES),
            ("@ITEMTYPE", 7),
            ("@ITEMCLASSES", 63),
            ("@EQUIP", 11),
            ("@PAGES", 12),
            ("@SPELLBOOK", BOOKS),
            ("@GUI", 195),
        ]
        .iter()
        .map(|&(label, last)| {
            let names = (1..=last).map(|n| format!("{} {n}", &label[1..]));
            std::iter::once(label.to_string()).chain(names).collect()
        })
        .collect();
        texts[0][7] = "\"Pointy\", Hat".into();
        texts[0][8] = "Kick,Hard,k".into();
        texts[0][9] = String::new();

        let mut items = vec![0; ITEMS * ITEM_SIZE];
        let hat = 7 * ITEM_SIZE;
        put(&mut items, hat, &(1u16 << 9 | 1 << 2).to_le_bytes());
        put(&mut items, hat + 2, &(0b101u16 | 1 << 14).to_le_bytes());
        put(&mut items, hat + 4, &(0b10u16 | 1 << 14).to_le_bytes());
        put(&mut items, hat + 6, &[1, 44, 12]);
        items[hat + 0x0A] = 3;
        put(&mut items, hat + 0x22, &258i16.to_le_bytes());
        items[hat + 0x24] = 2;
        items[hat + 0x5B] = 5;
        put(&mut items, hat + 0x65, &[4, 9]);
        items[hat + 0x09] = 3;
        put(&mut items, hat + 0x10, &[4, 5, 0, 2, 246, 255, 7, 8]);
        put(&mut items, hat + 0x20, &(1u16 << 15).to_le_bytes());
        put(&mut items, hat + 0x25, &[6, 0, 254, 255]);
        put(&mut items, hat + 0x2B, &[2, 6]);

        let mut spells = vec![0; 256 * SPELL_SIZE];
        put(&mut spells, 5 * SPELL_SIZE + 2, &[6, 0, 0, 2, 0, 3, 8]);
        put(&mut spells, 6 * SPELL_SIZE + 2, &[1, 1, 1, 1, 1]);
        put(
            &mut spells,
            6 * SPELL_SIZE + 12,
            &SPELL_NOT_LEARNABLE.to_le_bytes(),
        );

        let mut rules = vec![0; STEP_START + (CLASSES + 1) * STEPS * 4];
        put(
            &mut rules,
            14 * RACE_SIZE + 2,
            &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
        );
        // Race 1 and class 1 are for changing profession.
        put(&mut rules, RACE_SIZE + 2, &[40; 10]);
        rules[CLASS_START + CLASS_SIZE + 0x75 + 3] = 45;
        let class = CLASS_START + 2 * CLASS_SIZE;
        put(&mut rules, class + 0x75, &[10, 0, 8, 7, 6, 5, 4, 3, 2, 1]);
        put(&mut rules, class + 0x87, &[0b01001, 3, 43, 4]);
        put(&mut rules, class + 0xD9, &(1u16 << 14 | 1).to_le_bytes());
        // Race 14: armour, two resistances with a limit on the second, parts of the body, class percents and a power.
        let race = 14 * RACE_SIZE;
        put(&mut rules, race, &22i16.to_le_bytes());
        put(&mut rules, race + 0x0C, &[30, 0, 50, 0]);
        put(&mut rules, race + 0x2D, &[1, 2, 3, 4, 5, 6, 7]);
        put(&mut rules, race + 0x35, &[70, 60, 50, 40, 30, 20, 10]);
        put(&mut rules, race + 0x3C, &8i16.to_le_bytes());
        put(&mut rules, race + 0x3E + 2, &(-50i16).to_le_bytes());
        put(&mut rules, race + 0x5C, &[2, 40, 0]);
        let mut powers = vec![0; 80];
        for (at, value) in [(0, 9), (13, 5), (0x1F + 14, 12), (0x2F + 14, 1)] {
            powers[at] = value;
        }
        let skill = SKILL_START + 49 * SKILL_SIZE;
        rules[skill + 7] = 3;
        put(&mut rules, skill + 8, &[0, 1, 6]);
        put(&mut rules, skill + 0x18, &[7, 0, 12]);
        for (class, first) in [(1, 500), (2, 1000)] {
            for n in 0..STEPS {
                let step = first * (n as i32 + 1);
                let at = STEP_START + (class * STEPS + n) * 4;
                put(&mut rules, at, &step.to_le_bytes());
            }
        }
        Fixture {
            texts,
            items,
            spells,
            rules,
            powers,
        }
    }

    fn file(&self) -> Vec<u8> {
        pack_file(&[
            ("GPC.DBS", false, xor(&self.rules)),
            ("MASTER.TXT", true, text_entry(&self.texts)),
            ("RPGITEMS.DBS", false, xor(&self.items)),
            ("SPELLDAT.DBS", false, xor(&self.spells)),
            ("SPELLGRP.DBS", false, xor(&self.powers)),
        ])
    }

    fn read(&self) -> Result<Tables, Error> {
        Tables::read(&mut Pack::open(Cursor::new(self.file()), keys())?)
    }
}

#[test]
fn reads_every_list() {
    let tables = Fixture::new().read().unwrap();
    assert_eq!(tables.items.len(), 1024);
    assert_eq!(tables.spells.len(), 211);
    assert_eq!(tables.skills.len(), 50);
    assert_eq!(tables.races.len(), 15);
    assert_eq!(tables.classes.len(), 16);
    assert_eq!(tables.attributes[11], "ATTRIBUTES 11");
    assert_eq!(tables.conditions[30], "CONDITIONS 30");
    assert_eq!(tables.schools[12], "PAGES 12");
    // The groups' labels are not names.
    assert_eq!(tables.attributes[0], "");
    assert_eq!(tables.items[0], ItemType::default());
}

#[test]
fn crafts_are_named_by_the_games_own_list() {
    let data = game_data();
    let names: Vec<String> = (1..=7).map(|n| data.craft_label(n)).collect();
    let expected = [
        "GUI 152", "GUI 153", "GUI 154", "GUI 155", "GUI 186", "GUI 187", "Craft 7",
    ];
    assert_eq!(names, expected);
    assert_eq!(GameData::none().craft_label(1), "Craft 1");
}

#[test]
fn item_fields_and_restrictions() {
    let tables = Fixture::new().read().unwrap();
    let hat = &tables.items[7];
    let expected = ItemType {
        name: "\"Pointy\"".into(),
        unidentified_name: "Hat".into(),
        kind: 1,
        class: 44,
        skill: 12,
        slot: 3,
        weight: 258,
        charges: (4, 9),
        stacks: true,
        two_handed: true,
        curse: 2,
        teaches: 5,
        races: 0b101,
        classes: 0b10 | 1 << 14,
        females_only: true,
        critical: false,
        magical: false,
        stacks_charges: true,
        container: 3,
        attribute: (4, 5),
        resistance: (2, -10),
        skill_bonus: (7, 8),
        armour: 6,
        to_hit: -2,
        damage: (2, 6),
    };
    assert_eq!(*hat, expected);
    assert_eq!(tables.items[8].name, "Kick");
    assert_eq!(tables.items[8].unidentified_name, "Hard");

    assert!(hat.wearable_by(3, 15, 2));
    assert!(!hat.wearable_by(3, 15, 1), "a man");
    assert!(!hat.wearable_by(2, 15, 2), "the wrong race");
    assert!(
        !hat.wearable_by(15, 15, 2),
        "the bit for females is no race"
    );
    assert!(!hat.wearable_by(3, 1, 2), "the wrong class");
    assert!(!hat.wearable_by(0, 200, 2));
    let not_worn = ItemType {
        slot: 0,
        ..expected
    };
    assert!(!not_worn.wearable_by(3, 15, 2));
}

#[test]
fn class_race_and_skill_rules() {
    let tables = Fixture::new().read().unwrap();
    let race = &tables.races[14];
    let least = [0, 1, 10, 11].map(|attribute| race.minimum(attribute));
    assert_eq!(least, [None, Some(1), Some(10), None]);
    assert_eq!((race.armour, race.weapon), (22, 8));
    assert_eq!((race.body[0], race.body[6]), ((70, 1), (10, 7)));
    // The second resistance has a limit of 40; class 2 halves both.
    let start = |class| [0, 1, 2, 3, 17].map(|n| race.starting_resistance(n, class));
    assert_eq!(start(1), [0, 30, 40, 0, 0]);
    assert_eq!(start(2), [0, 15, 25, 0, 0]);
    assert_eq!(race.power, Some((5, 1, 12)));
    assert_eq!(tables.races[1].power, None, "only later races have one");
    let class = &tables.classes[2];
    assert_eq!(class.name, "MONSTYPE 2");
    let least = [1, 2, 10, 11].map(|attribute| class.minimum(attribute));
    assert_eq!(least, [Some(10), None, Some(1), None]);
    assert_eq!(class.casting_skill, 43);
    assert_eq!(class.spells_per_level, 3);
    let changes: Vec<u8> = (0..=255).filter(|&c| class.can_change_to(c)).collect();
    assert_eq!(changes, [1, 15]);

    let skill = &tables.skills[49];
    assert_eq!(skill.category, 3);
    assert_eq!(
        [0, 1, 2, 200].map(|class| skill.trains(class)),
        [true, false, true, false]
    );
    let levels = [0, 1, 2, 3, 200].map(|class| skill.unlock_level(class));
    assert_eq!(levels, [None, Some(1), Some(6), None, None]);
}

#[test]
fn experience_steps() {
    let class = Fixture::new().read().unwrap().classes[2].clone();
    let steps = [0, 1, 2, 3, 8, 9, 10, 29].map(|level| class.experience_step(level));
    assert_eq!(steps, [1000, 1000, 1000, 2000, 7000, 8000, 8400, 16000]);
    let huge = Class {
        steps: [i32::MAX; STEPS],
        ..class
    };
    huge.experience_step(255);
}

#[test]
fn spells_come_from_the_lowest_circle_in_a_book_of_the_class() {
    let tables = Fixture::new().read().unwrap();
    let mut class = tables.classes[2].clone();
    let spell = &tables.spells[5];
    assert_eq!((spell.cost, spell.school), (3, 8));
    // Books 1 (circle 6) and 4 (circle 2), first spells at level 4.
    assert_eq!(spell.level_for(&class), Some(5));
    class.books = 0b1;
    assert_eq!(spell.level_for(&class), Some(9));
    class.books = 0b10;
    assert_eq!(spell.level_for(&class), None);
    assert!(!tables.spells[6].learnable);
    assert_eq!(tables.spells[6].level_for(&class), None);
}

#[test]
fn a_shrunken_pack_is_an_error() {
    type Change = fn(&mut Fixture);
    let changes: [Change; 7] = [
        |f| f.items.truncate(ITEMS * ITEM_SIZE - 1),
        |f| f.items.extend([0; ITEM_SIZE]),
        |f| f.spells.truncate(100 * SPELL_SIZE),
        |f| f.rules.truncate(STEP_START),
        |f| f.rules.clear(),
        |f| f.powers.truncate(40),
        |f| f.texts[2].truncate(SKILLS),
    ];
    for (n, change) in changes.iter().enumerate() {
        let mut fixture = Fixture::new();
        change(&mut fixture);
        assert!(matches!(fixture.read(), Err(Error::Damaged(_))), "{n}");
    }
    for n in 0..Fixture::new().texts.len() {
        let mut fixture = Fixture::new();
        fixture.texts.remove(n);
        assert!(matches!(fixture.read(), Err(Error::Damaged(_))), "{n}");
    }
}

/// Every byte of the pack's lists and of the first texts' tables in turn set to extreme values.
#[test]
fn wrong_bytes_in_the_pack_never_panic() {
    let file = Fixture::new().file();
    let texts = file.len() - Fixture::new().powers.len() - 256 * SPELL_SIZE - ITEMS * ITEM_SIZE;
    let texts = texts - text_entry(&Fixture::new().texts).len();
    for at in (0..0x130).chain(texts..texts + 100) {
        for value in [0x00, 0x7F, 0xFF] {
            let mut file = file.clone();
            file[at] = value;
            let _ = Pack::open(Cursor::new(file), keys()).and_then(|mut p| Tables::read(&mut p));
        }
    }
}

#[test]
fn labels_fall_back_to_numbers() {
    let data = game_data();
    assert_eq!(data.problem(), None);
    assert_eq!(data.item_label(7), "\"Pointy\"");
    assert_eq!(data.item_label(9), "Item 9", "an empty name");
    assert_eq!(data.item_label(5000), "Item 5000");
    assert_eq!(data.condition_label(0), "Condition 0");

    let none = GameData {
        tables: Err(Problem::NoPack),
        ..GameData::none()
    };
    assert!(none.tables().is_none());
    let labels = [
        none.item_label(1),
        none.spell_label(2),
        none.skill_label(3),
        none.race_label(4),
        none.class_label(5),
        none.attribute_label(6),
        none.condition_label(7),
    ];
    let numbers = [
        "Item 1",
        "Spell 2",
        "Skill 3",
        "Race 4",
        "Class 5",
        "Attribute 6",
        "Condition 7",
    ];
    assert_eq!(labels, numbers);
}

/// A folder that is removed when the test ends, also when it fails.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_folder_without_the_known_game_has_a_reason() {
    let dir = Folder(std::env::temp_dir().join(format!("grimscribe-rules-{}", std::process::id())));
    fs::create_dir(&dir.0).unwrap();
    fs::write(dir.0.join("001.SVG"), "save").unwrap();
    let problem = || {
        let folder = paths::open_folder(&Roots::default(), &dir.0).unwrap();
        GameData::load(&folder).problem().cloned()
    };
    assert_eq!(problem(), Some(Problem::NoProgram));
    fs::write(dir.0.join("Grimoire.exe"), "some other program").unwrap();
    assert_eq!(problem(), Some(Problem::NoPack));
    fs::write(dir.0.join("BUNDLE-Z.RSF"), Fixture::new().file()).unwrap();
    assert_eq!(problem(), Some(Problem::UnknownProgram));
}
