//! Names and rules from the player's own copy of the game. Layout: `docs/format.md`.
//!
//! [`GameData::load`] never fails. Without the game, with another build of it or with a damaged data
//! pack there are no [`Tables`], the labels show numbers, and everything else goes on as before.
//!
//! Numbers are the game's own and start at 1. Classes, races, skills and so on are looked up with the
//! numbers a character record holds.

use std::fmt;
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek};

use sha2::{Digest, Sha256};

use crate::pack::{Error, Keys, Pack, Texts, damaged, i16_at, i32_at, u16_at, u32_at};
use crate::paths::GameFolder;
use crate::portraits::Portraits;
use crate::record::{LAST_BODY_PART, LAST_CRAFT};

/// SHA-256 of `Grimoire.exe` 3.0.0.0-R, the only build whose keys and tables are known.
const KNOWN_PROGRAM: [u8; 32] = [
    0x85, 0x88, 0x9e, 0xfb, 0x06, 0xfe, 0x23, 0x67, 0x1e, 0x9a, 0xbc, 0xcc, 0x74, 0x66, 0x86, 0xbe,
    0xa6, 0x90, 0x23, 0xe0, 0x12, 0xfb, 0xb6, 0x87, 0x46, 0xd1, 0x01, 0x93, 0x66, 0xe5, 0x16, 0xe8,
];

pub const RACES: usize = 14;
pub const CLASSES: usize = 15;
pub const SKILLS: usize = 49;
/// Item numbers run from 1 to one less than this.
pub const ITEMS: usize = 1024;
/// How many attributes have class and race minimums: all but the last, Destiny.
const LIMITED_ATTRIBUTES: usize = 10;

const CONDITIONS: usize = 30;
const RESISTANCES: usize = crate::record::LAST_RESISTANCE;
const LAST_RACE_WITHOUT_POWER: usize = 5;
const ATTRIBUTES: usize = 11;
const BOOKS: usize = 5;
/// Where the crafts' names are in the `@GUI` texts, from craft 1 on. The game has this list in its program.
const CRAFT_TEXTS: [usize; LAST_CRAFT + 1] = [152, 153, 154, 155, 186, 187];
const STEPS: usize = 8;

const ITEM_SIZE: usize = 0x72;
const SPELL_SIZE: usize = 16;
const SPELL_NOT_LEARNABLE: u32 = 1 << 14;

const RACE_SIZE: usize = 0x5F;
const CLASS_START: usize = 0x5F0;
const CLASS_SIZE: usize = 0xDB;
const SKILL_START: usize = 0x13A0;
const SKILL_SIZE: usize = 0x78;
const STEP_START: usize = 0x2B88;

/// Why there are no names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The folder has no `Grimoire.exe`.
    NoProgram,
    /// The folder has no `BUNDLE-Z.RSF`.
    NoPack,
    /// `Grimoire.exe` is not the build the editor knows.
    UnknownProgram,
    /// A file can't be read or its contents don't fit; the text says more.
    Unreadable(String),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Problem::NoProgram => write!(f, "Grimoire.exe is not in this folder"),
            Problem::NoPack => write!(f, "BUNDLE-Z.RSF is not in this folder"),
            Problem::UnknownProgram => {
                write!(f, "this Grimoire.exe is not version 3.0.0.0-R")
            }
            Problem::Unreadable(why) => write!(f, "{why}"),
        }
    }
}

/// What the game's own files say, if they could be read.
pub struct GameData {
    tables: Result<Tables, Problem>,
    portraits: Portraits,
}

impl GameData {
    /// Reads the tables from the game in `folder`. Reads files only; takes a moment, so do it once.
    pub fn load(folder: &GameFolder) -> GameData {
        let mut portraits = Portraits::default();
        let tables = load(folder, &mut portraits);
        if tables.is_ok() {
            portraits.add_custom(&folder.dir);
        }
        GameData { tables, portraits }
    }

    /// No game at hand.
    pub fn none() -> GameData {
        GameData {
            tables: Err(Problem::NoProgram),
            portraits: Portraits::default(),
        }
    }

    pub fn tables(&self) -> Option<&Tables> {
        self.tables.as_ref().ok()
    }

    /// Empty without the game.
    pub fn portraits(&self) -> &Portraits {
        &self.portraits
    }

    /// Why there are no tables. `None` when there are.
    pub fn problem(&self) -> Option<&Problem> {
        self.tables.as_ref().err()
    }

    /// The identified name, or "Item 12" without one. The other labels work the same way.
    pub fn item_label(&self, id: usize) -> String {
        self.label("Item", id, |t| t.items.get(id).map(|i| &i.name))
    }

    pub fn spell_label(&self, id: usize) -> String {
        self.label("Spell", id, |t| t.spells.get(id).map(|s| &s.name))
    }

    pub fn skill_label(&self, id: usize) -> String {
        self.label("Skill", id, |t| t.skills.get(id).map(|s| &s.name))
    }

    pub fn race_label(&self, id: usize) -> String {
        self.label("Race", id, |t| t.races.get(id).map(|r| &r.name))
    }

    pub fn class_label(&self, id: usize) -> String {
        self.label("Class", id, |t| t.classes.get(id).map(|c| &c.name))
    }

    pub fn attribute_label(&self, id: usize) -> String {
        self.label("Attribute", id, |t| t.attributes.get(id))
    }

    pub fn condition_label(&self, id: usize) -> String {
        self.label("Condition", id, |t| t.conditions.get(id))
    }

    pub fn resistance_label(&self, id: usize) -> String {
        self.label("Resistance", id, |t| t.resistances.get(id))
    }

    /// Places for worn items, 1 to 10.
    pub fn place_label(&self, id: usize) -> String {
        self.label("Place", id, |t| t.slots.get(id))
    }

    /// Crafts are numbered from 1 here; craft n is number n - 1 of a character record.
    pub fn craft_label(&self, id: usize) -> String {
        self.label("Craft", id, |t| t.crafts.get(id))
    }

    fn label<'a>(
        &'a self,
        kind: &str,
        id: usize,
        name: impl Fn(&'a Tables) -> Option<&'a String>,
    ) -> String {
        match self.tables().and_then(name) {
            Some(name) if !name.is_empty() => name.clone(),
            _ => format!("{kind} {id}"),
        }
    }
}

fn load(folder: &GameFolder, portraits: &mut Portraits) -> Result<Tables, Problem> {
    let program = folder.exe.as_ref().ok_or(Problem::NoProgram)?;
    let pack = folder.pack.as_ref().ok_or(Problem::NoPack)?;

    let unreadable = |name, e: Error| Problem::Unreadable(format!("{name}: {e}"));
    let exe = fs::read(program).map_err(|e| unreadable(crate::paths::GAME_EXE, e.into()))?;
    if Sha256::digest(&exe)[..] != KNOWN_PROGRAM {
        return Err(Problem::UnknownProgram);
    }
    let keys = Keys::from_exe(&exe).map_err(|e| unreadable(crate::paths::GAME_EXE, e))?;
    File::open(pack)
        .map_err(Error::from)
        .and_then(|file| Pack::open(BufReader::new(file), keys))
        .and_then(|mut pack| {
            *portraits = Portraits::read(&mut pack);
            Tables::read(&mut pack)
        })
        .map_err(|e| unreadable(crate::paths::GAME_PACK, e))
}

/// Everything read from the data pack. Each list is indexed by the game's number, and entry 0 is an
/// empty placeholder. Names are as the game has them, some with quotes or all in capitals.
#[derive(Debug, Clone, PartialEq)]
pub struct Tables {
    pub items: Vec<ItemType>,
    pub spells: Vec<Spell>,
    pub skills: Vec<Skill>,
    pub races: Vec<Race>,
    pub classes: Vec<Class>,
    /// 1 to 11.
    pub attributes: Vec<String>,
    /// 1 to 30, numbered like the conditions of a character record.
    pub conditions: Vec<String>,
    /// 1 to 16.
    pub resistances: Vec<String>,
    /// Names for [`ItemType::kind`].
    pub item_kinds: Vec<String>,
    /// Names for [`ItemType::class`].
    pub item_classes: Vec<String>,
    /// Names for [`ItemType::slot`]. One more follows them, for two-handed.
    pub slots: Vec<String>,
    /// Names for [`Spell::school`].
    pub schools: Vec<String>,
    /// Names of the spell books. Book n is `circles[n - 1]` of a spell and bit n - 1 of [`Class::books`].
    pub books: Vec<String>,
    /// 1 to 6.
    pub crafts: Vec<String>,
}

/// What all copies of an item have in common.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemType {
    pub name: String,
    /// What the game shows until the item is identified.
    pub unidentified_name: String,
    /// Armour, weapon and so on. 0 = none.
    pub kind: u8,
    /// The finer kind: sword, bow, potion. 0 = none, as on body parts that monsters fight with.
    pub class: u8,
    /// The skill for using it. 0 = none.
    pub skill: u8,
    /// The worn item slot it goes in, 1 to 10, numbered like a character record's. 0 = can't be worn.
    pub slot: u8,
    /// In tenths of a pound, for one.
    pub weight: i16,
    /// A new copy gets a random number of charges from the first to the second of these.
    pub charges: (u8, u8),
    /// Copies stack by quantity.
    pub stacks: bool,
    pub two_handed: bool,
    /// Above 0, the slot takes no other item once this one is worn.
    pub curse: u8,
    /// The spell it teaches. 0 = none.
    pub teaches: u8,
    /// Bit race - 1: this race may wear it.
    pub races: u16,
    /// Bit class - 1: this class may wear it.
    pub classes: u16,
    pub females_only: bool,
    /// Needed by a quest, for as long as the save doesn't say otherwise.
    pub critical: bool,
    pub magical: bool,
    /// Copies stack by their charges.
    pub stacks_charges: bool,
    /// The kind of bag it is. 0 = none.
    pub container: u8,
    /// What wearing it adds: the number of an attribute, resistance or skill, and how much. 0 = none.
    pub attribute: (u8, i16),
    pub resistance: (u8, i16),
    pub skill_bonus: (u8, u8),
    pub armour: i16,
    pub to_hit: i16,
    /// Number of dice and their sides.
    pub damage: (u8, u8),
}

impl ItemType {
    /// Whether the game lets such a character put it on. `sex` is as in the record: 1 = male. What is
    /// already worn there isn't considered.
    pub fn wearable_by(&self, race: u8, class: u8, sex: u8) -> bool {
        self.slot != 0
            && has(self.races, race)
            && has(self.classes, class)
            && !(self.females_only && sex == 1)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spell {
    pub name: String,
    /// 1 to 12. 0 = none, and then the game's spell window never lists it.
    pub school: u8,
    /// Spell points per level of power.
    pub cost: u8,
    /// The circle it has in each book; 0 = not in that book.
    pub circles: [u8; BOOKS],
    /// False for spells that only monsters and items cast.
    pub learnable: bool,
}

impl Spell {
    /// The lowest circle it has in the books of this class. `None` if it is in none of them.
    pub fn circle_for(&self, class: &Class) -> Option<u8> {
        (1..)
            .zip(self.circles)
            .filter(|&(book, circle)| circle != 0 && has(class.books, book))
            .map(|(_, circle)| circle)
            .min()
    }

    /// The character level at which this class can choose the spell when levels are gained. `None` if
    /// it never can; a few such spells can still be learned from their own spellbook.
    pub fn level_for(&self, class: &Class) -> Option<u16> {
        let circle = self.circle_for(class)?;
        (self.learnable)
            .then(|| (u16::from(class.first_spell_level) + u16::from(circle) - 1).max(1))
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Skill {
    pub name: String,
    /// 1 martial, 2 physical, 3 mental: what a character record stores for a known skill.
    pub category: u8,
    unlock: [u8; CLASSES + 1],
    training: [u8; CLASSES + 1],
}

impl Skill {
    /// The level at which a class gets the skill. `None` if it never does.
    pub fn unlock_level(&self, class: u8) -> Option<u8> {
        let level = *self.unlock.get(usize::from(class))?;
        (level != 0).then_some(level)
    }

    /// Whether the skill gets better by using it, for this class. If not, only points spent at a level-up raise it.
    pub fn trains(&self, class: u8) -> bool {
        self.training
            .get(usize::from(class))
            .is_some_and(|&points| points != 0)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Race {
    pub name: String,
    minimums: [u8; LIMITED_ATTRIBUTES],
    pub armour: i16,
    resistances: [i16; RESISTANCES],
    /// One resistance can't grow beyond a limit: its number, 0 for none, and the limit.
    pub limit: (u8, i16),
    /// Chance to be hit and name of each part of the body, places 1 to 7 of the worn items.
    pub body: [(u8, u8); LAST_BODY_PART],
    /// The item that stands for its bare hands, claws or bite.
    pub weapon: i16,
    /// How much better or worse the race is at each class, in percent; class 1 first.
    class_percent: [i16; CLASSES],
    /// The racial power, if created characters have one: its spell, its strength, and a third number `[?]`.
    pub power: Option<(u8, u8, u8)>,
}

impl Race {
    /// The resistance a new character of this class starts with.
    pub fn starting_resistance(&self, n: usize, class: u8) -> u8 {
        let value = n.checked_sub(1).and_then(|n| self.resistances.get(n));
        let value = i32::from(value.copied().unwrap_or(0));
        let percent = usize::from(class).checked_sub(1);
        let percent = percent.and_then(|c| self.class_percent.get(c));
        let percent = i32::from(percent.copied().unwrap_or(0));
        (value + value * percent / 100).clamp(0, self.highest_resistance(n).into()) as u8
    }

    pub fn highest_resistance(&self, n: usize) -> u8 {
        match self.limit {
            (limited, most) if limited != 0 && usize::from(limited) == n => {
                most.clamp(0, 100) as u8
            }
            _ => 100,
        }
    }

    /// What a new character starts from in an attribute, before the change for sex. Gaining a level
    /// raises a lower one to this. `None` for an attribute without one, such as Destiny.
    pub fn minimum(&self, attribute: usize) -> Option<u8> {
        minimum(&self.minimums, attribute)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Class {
    pub name: String,
    minimums: [u8; LIMITED_ATTRIBUTES],
    /// Bit class - 1: a character of this class may change to that one.
    pub changes: u16,
    /// Bit book - 1: the class learns from that spell book.
    pub books: u16,
    /// The character level at which the class learns its first spells.
    pub first_spell_level: u8,
    /// The most spells chosen for one level.
    pub spells_per_level: u8,
    /// The skill it casts with.
    pub casting_skill: u8,
    steps: [i32; STEPS],
}

impl Class {
    /// The least of an attribute the class needs. `None` if any will do.
    pub fn minimum(&self, attribute: usize) -> Option<u8> {
        minimum(&self.minimums, attribute)
    }

    pub fn can_change_to(&self, class: u8) -> bool {
        has(self.changes, class)
    }

    /// How much the experience needed for the next level rises when `level` is reached. The game
    /// starts a new character with the amount for level 1.
    pub fn experience_step(&self, level: u8) -> i32 {
        let level = i32::from(level);
        let step = self.steps[(level - 2).clamp(0, STEPS as i32 - 1) as usize];
        if level > 9 {
            // The game's own arithmetic, also where it would overflow.
            step.wrapping_add(step.wrapping_mul((level - 9) * 5) / 100)
        } else {
            step
        }
    }
}

/// The minimum of attribute 1 to 10; 0 in the table means none.
fn minimum(minimums: &[u8; LIMITED_ATTRIBUTES], attribute: usize) -> Option<u8> {
    let least = *minimums.get(attribute.checked_sub(1)?)?;
    (least != 0).then_some(least)
}

/// Whether bit `number - 1` is set.
fn has(mask: u16, number: u8) -> bool {
    (1..=16).contains(&number) && mask >> (number - 1) & 1 != 0
}

impl Tables {
    fn read<R: Read + Seek>(pack: &mut Pack<R>) -> Result<Tables, Error> {
        let texts = pack.texts("MASTER.TXT")?;
        let items = pack.data("RPGITEMS.DBS")?;
        let spells = pack.data("SPELLDAT.DBS")?;
        let rules = pack.data("GPC.DBS")?;
        let powers = pack.data("SPELLGRP.DBS")?;
        // The game has a fixed number of items, so any other size means another layout.
        if items.len() != ITEMS * ITEM_SIZE {
            return damaged("RPGITEMS.DBS");
        }

        let item_names = names(&texts, "@ITEMS", ITEMS - 1)?;
        let spell_names = names(&texts, "@SPELLS", crate::record::LAST_SPELL)?;
        let skill_names = names(&texts, "@SKILLS", SKILLS)?;
        let race_names = names(&texts, "@RACES", RACES)?;
        // Monster types; the first ones are the classes.
        let class_names = names(&texts, "@MONSTYPE", CLASSES)?;

        Ok(Tables {
            items: table(ITEMS - 1, "RPGITEMS.DBS", |id| {
                item(items.get(id * ITEM_SIZE..)?, &item_names[id])
            })?,
            spells: table(spell_names.len() - 1, "SPELLDAT.DBS", |id| {
                spell(spells.get(id * SPELL_SIZE..)?, &spell_names[id])
            })?,
            skills: table(SKILLS, "GPC.DBS", |id| {
                let record = rules.get(SKILL_START + id * SKILL_SIZE..)?;
                Some(Skill {
                    name: skill_names[id].clone(),
                    category: *record.get(0x07)?,
                    unlock: *record.get(0x08..)?.first_chunk()?,
                    training: *record.get(0x18..)?.first_chunk()?,
                })
            })?,
            races: table(RACES, "GPC.DBS", |id| {
                race(&rules, &powers, id, &race_names[id])
            })?,
            classes: table(CLASSES, "GPC.DBS", |id| class(&rules, id, &class_names[id]))?,
            attributes: names(&texts, "@ATTRIBUTES", ATTRIBUTES)?,
            conditions: names(&texts, "@CONDITIONS", CONDITIONS)?,
            resistances: names(&texts, "@RESISTANCES", RESISTANCES)?,
            item_kinds: names(&texts, "@ITEMTYPE", 7)?,
            item_classes: names(&texts, "@ITEMCLASSES", 63)?,
            slots: names(&texts, "@EQUIP", crate::record::LAST_WORN)?,
            schools: names(&texts, "@PAGES", 12)?,
            books: names(&texts, "@SPELLBOOK", BOOKS)?,
            crafts: crafts(&names(&texts, "@GUI", CRAFT_TEXTS[LAST_CRAFT])?),
        })
    }
}

/// The texts of a group with at least `last` of them; the label in front is blanked.
fn names(texts: &Texts, label: &str, last: usize) -> Result<Vec<String>, Error> {
    match texts.group(label) {
        Some([_, names @ ..]) if names.len() >= last => Ok(std::iter::once(String::new())
            .chain(names.iter().map(|name| name.trim().to_string()))
            .collect()),
        _ => damaged(format!("MASTER.TXT, {label}")),
    }
}

fn crafts(texts: &[String]) -> Vec<String> {
    let names = CRAFT_TEXTS.iter().map(|&n| texts[n].clone());
    std::iter::once(String::new()).chain(names).collect()
}

/// A list of `last` things after an empty one.
fn table<T: Default>(
    last: usize,
    part: &str,
    read: impl Fn(usize) -> Option<T>,
) -> Result<Vec<T>, Error> {
    let list: Option<Vec<T>> = std::iter::once(Some(T::default()))
        .chain((1..=last).map(read))
        .collect();
    list.map_or_else(|| damaged(part), Ok)
}

fn item(record: &[u8], names: &str) -> Option<ItemType> {
    let flags = u16_at(record, 0x00)?;
    let races = u16_at(record, 0x02)?;
    // "Name,name while unidentified"; what monsters fight with has more parts or only one.
    let mut names = names.split(',').map(|name| name.trim().to_string());
    Some(ItemType {
        name: names.next()?,
        unidentified_name: names.next().unwrap_or_default(),
        kind: *record.get(0x06)?,
        class: *record.get(0x07)?,
        skill: *record.get(0x08)?,
        slot: *record.get(0x0A)?,
        weight: i16_at(record, 0x22)?,
        charges: (*record.get(0x65)?, *record.get(0x66)?),
        stacks: flags & 1 << 9 != 0,
        two_handed: flags & 1 << 2 != 0,
        curse: *record.get(0x24)?,
        teaches: *record.get(0x5B)?,
        races: races & 0x3FFF,
        classes: u16_at(record, 0x04)?,
        females_only: races & 1 << 14 != 0,
        critical: flags & 1 != 0,
        magical: flags & 1 << 1 != 0,
        stacks_charges: u16_at(record, 0x20)? & 1 << 15 != 0,
        container: *record.get(0x09)?,
        attribute: (*record.get(0x10)?, i16_at(record, 0x11)?),
        resistance: (*record.get(0x13)?, i16_at(record, 0x14)?),
        skill_bonus: (*record.get(0x16)?, *record.get(0x17)?),
        armour: i16_at(record, 0x25)?,
        to_hit: i16_at(record, 0x27)?,
        damage: (*record.get(0x2B)?, *record.get(0x2C)?),
    })
}

fn spell(record: &[u8], name: &str) -> Option<Spell> {
    Some(Spell {
        name: name.to_string(),
        school: *record.get(0x08)?,
        cost: *record.get(0x07)?,
        circles: *record.get(0x02..)?.first_chunk()?,
        learnable: u32_at(record, 0x0C)? & SPELL_NOT_LEARNABLE == 0,
    })
}

fn race(rules: &[u8], powers: &[u8], id: usize, name: &str) -> Option<Race> {
    let record = rules.get(id * RACE_SIZE..)?;
    let words = |at: usize, n: usize| i16_at(record, at + 2 * n);
    let mut race = Race {
        name: name.to_string(),
        minimums: *record.get(0x02..)?.first_chunk()?,
        armour: i16_at(record, 0x00)?,
        limit: (*record.get(0x5C)?, i16_at(record, 0x5D)?),
        weapon: i16_at(record, 0x3C)?,
        ..Race::default()
    };
    for (n, value) in race.resistances.iter_mut().enumerate() {
        *value = words(0x0C, n)?;
    }
    for (n, value) in race.class_percent.iter_mut().enumerate() {
        *value = words(0x3E, n)?;
    }
    for (n, (chance, part)) in race.body.iter_mut().enumerate() {
        (*chance, *part) = (*record.get(0x35 + n)?, *record.get(0x2D + n)?);
    }
    // The table has a row for the first races too, but creating a character only looks at it from race 6 on.
    let spell = *powers.get(id.checked_sub(1)?)?;
    if id > LAST_RACE_WITHOUT_POWER && spell != 0 {
        race.power = Some((spell, *powers.get(0x2F + id)?, *powers.get(0x1F + id)?));
    }
    Some(race)
}

fn class(rules: &[u8], id: usize, name: &str) -> Option<Class> {
    let record = rules.get(CLASS_START + id * CLASS_SIZE..)?;
    let mut steps = [0; STEPS];
    for (n, step) in steps.iter_mut().enumerate() {
        *step = i32_at(rules, STEP_START + (id * STEPS + n) * 4)?;
    }
    Some(Class {
        name: name.to_string(),
        minimums: *record.get(0x75..)?.first_chunk()?,
        changes: u16_at(record, 0xD9)?,
        books: u16::from(*record.get(0x87)?),
        first_spell_level: *record.get(0x8A)?,
        spells_per_level: *record.get(0x88)?,
        casting_skill: *record.get(0x89)?,
        steps,
    })
}

#[cfg(test)]
pub(crate) mod tests;
