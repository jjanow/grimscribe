//! A small command line over the file layer, for checking edits in the game. Work on copies.
//!
//!   savetool show FILE
//!   savetool diff A B            changed byte ranges, named where the layout is known
//!   savetool set FILE KEY=VALUE...
//!   savetool heal FILE WHAT...    bars, ailments, revive or everything, for the party (`everything`) or one
//!                                character (`2.revive`), or one condition (`2.clear.17`)
//!   savetool profession FILE CHARACTER CLASS FOLDER [keep]
//!                                change profession as the game does it, or keeping the level; the rules are read
//!                                from the game in FOLDER, CHARACTER counts from 0
//!   savetool force-set, force-heal, force-profession ...   the same without the check that the game is closed
//!   savetool names FOLDER KIND NUMBER...   names from the game's files; KIND is item, spell, skill, race or class
//!   savetool game                is the game running?
//!
//! Keys: `gold`, `item.SLOT` (id,charges,quantity,flags), and per character `N.name`, `N.xp`, `N.next`, `N.alive`,
//! `N.attr.A`, `N.attrbonus.A`, `N.level`, `N.skill.S`, `N.skillcat.S`, `N.skillbonus.S`, `N.cur.C`, `N.max.C`, `N.spell.ID`, `N.worn.PLACE` (N from 0; yes/no as 1/0).

use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::time::SystemTime;

use grimscribe::backup::{self, GameState, SafeWriter};
use grimscribe::heal;
use grimscribe::paths::{self, Roots};
use grimscribe::profession::{self, Way};
use grimscribe::record::{
    Item, LAST_ATTRIBUTE, LAST_CONDITION, LAST_SKILL, LAST_SPELL, LAST_WORN, RECORD_SIZE, Record,
};
use grimscribe::rules::GameData;
use grimscribe::save::{PARTY_ITEMS, PARTY_SIZE, Save};

const GAME_BLOCK: usize = 0x4063;
const ITEMS: usize = GAME_BLOCK + 0x48F0;
const DISMISSED: usize = 0x13018;
const CONTAINERS: usize = 0x20EE5;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["show", file] => load(file).map(|(bytes, save)| show(&bytes, &save)),
        ["diff", a, b] => diff(a, b),
        ["set", file, ref edits @ ..] if !edits.is_empty() => set(file, edits, backup::game_state),
        ["force-set", file, ref edits @ ..] if !edits.is_empty() => {
            set(file, edits, || GameState::NotRunning)
        }
        ["heal", file, ref what @ ..] if !what.is_empty() => {
            heal(file, what, backup::game_state)
        }
        ["force-heal", file, ref what @ ..] if !what.is_empty() => {
            heal(file, what, || GameState::NotRunning)
        }
        ["profession", file, who, class, folder, ref way @ ..] => {
            profession(file, [who, class, folder], way, backup::game_state)
        }
        ["force-profession", file, who, class, folder, ref way @ ..] => {
            profession(file, [who, class, folder], way, || GameState::NotRunning)
        }
        ["names", folder, kind, ref numbers @ ..] => names(folder, kind, numbers),
        ["game"] => {
            println!("{:?}", backup::game_state());
            Ok(())
        }
        _ => Err("usage: savetool show FILE | diff A B | set FILE KEY=VALUE... | heal FILE WHAT... | profession FILE CHARACTER CLASS FOLDER [keep] | names FOLDER KIND NUMBER... | game".into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn load(file: &str) -> Res<(Vec<u8>, Save)> {
    let bytes = fs::read(file)?;
    let save = Save::open(bytes.clone()).map_err(|e| e.to_string())?;
    Ok((bytes, save))
}

fn names(folder: &str, kind: &str, numbers: &[&str]) -> Res<()> {
    let data = GameData::load(&paths::open_folder(&Roots::default(), Path::new(folder))?);
    if let Some(problem) = data.problem() {
        println!("no names: {problem}");
    }
    for number in numbers {
        let n = number.parse()?;
        let name = match kind {
            "item" => data.item_label(n),
            "spell" => data.spell_label(n),
            "skill" => data.skill_label(n),
            "race" => data.race_label(n),
            "class" => data.class_label(n),
            _ => return Err("unknown kind".into()),
        };
        println!("{n} {name}");
        if let (true, Some(class)) = (
            kind == "class",
            data.tables().and_then(|t| t.classes.get(n)),
        ) {
            let steps: Vec<_> = (1..=12).map(|level| class.experience_step(level)).collect();
            println!("  experience steps {steps:?}");
        }
    }
    Ok(())
}

fn show(bytes: &[u8], save: &Save) {
    println!(
        "{:?} party {:?} date {:?} gold {} problem {}",
        save.comment(),
        save.party_name(),
        save.date(),
        save.gold(),
        save.problem().map_or("none".into(), |p| p.to_string())
    );
    for slot in 0..PARTY_SIZE {
        if let Some(r) = save.character(slot) {
            character(&format!("{slot}"), &r);
        }
    }
    for slot in 0..8 {
        let at = DISMISSED + slot * RECORD_SIZE;
        if let Some(r) = Record::new(&bytes[at..at + RECORD_SIZE]) {
            character(&format!("dismissed {slot}"), &r);
        }
    }
    let items: Vec<String> = (0..PARTY_ITEMS)
        .filter_map(|i| Some((i, save.party_item(i)?)))
        .filter(|(_, item)| !item.is_empty())
        .map(|(i, item)| format!("{i}:{}", text(item)))
        .collect();
    println!("items {}", items.join(" "));
    for (i, item) in save.container_items().enumerate() {
        println!(
            "container {i}: {} bag {} mod page {}",
            text(item),
            item.bag(),
            item.is_mod_page()
        );
    }
}

fn text(i: Item) -> String {
    format!("{},{},{},{:#x}", i.id, i.charges, i.quantity, i.flags)
}

fn character(label: &str, r: &Record<'_>) {
    if r.is_empty() {
        return;
    }
    println!(
        "{label} {:?} level {} class {} race {} xp {}/{} alive {} party {} recruited {} mark {:?}",
        r.name(),
        r.level(),
        r.class(),
        r.race(),
        r.experience(),
        r.next_level_experience(),
        r.is_alive(),
        r.is_in_party(),
        r.is_recruited(),
        r.game_mark()
    );
    let conditions: Vec<String> = (1..=LAST_CONDITION)
        .filter_map(|n| Some((n, r.condition(n)?)))
        .filter(|(n, c)| *n <= 4 || c.current != 0)
        .map(|(n, c)| format!("{n}:{}/{}", c.current, c.maximum))
        .collect();
    let attributes: Vec<String> = (1..=LAST_ATTRIBUTE)
        .filter_map(|n| r.attribute(n))
        .map(|a| format!("{}{:+}", a.base, a.item_bonus))
        .collect();
    let skills: Vec<String> = (0..=LAST_SKILL)
        .filter_map(|n| Some((n, r.skill(n)?)))
        .filter(|(_, s)| s.category != 0 || s.base != 0)
        .map(|(n, s)| format!("{n}:{}{:+}{:+}", s.base, s.item_bonus, s.other_bonus))
        .collect();
    let worn: Vec<String> = (0..=LAST_WORN)
        .filter_map(|n| Some((n, r.worn(n)?)))
        .filter(|(_, i)| !i.is_empty())
        .map(|(n, i)| format!("{n}:{}", text(i)))
        .collect();
    let spells: Vec<String> = (1..=LAST_SPELL)
        .filter(|n| r.knows_spell(*n) == Some(true))
        .map(|n| n.to_string())
        .collect();
    println!("  conditions {}", conditions.join(" "));
    println!("  attributes {}", attributes.join(" "));
    println!("  skills {}", skills.join(" "));
    println!("  worn {}", worn.join(" "));
    println!("  spells {}", spells.join(" "));
}

/// Where a file offset lies, for reading a diff.
fn place(at: usize) -> String {
    let record = |start: usize, who: &str| {
        let (n, off) = ((at - start) / RECORD_SIZE, (at - start) % RECORD_SIZE);
        format!("{who} {n} +{off:#05x}")
    };
    if at < GAME_BLOCK {
        "header".into()
    } else if at < GAME_BLOCK + 8 * RECORD_SIZE {
        record(GAME_BLOCK, "character")
    } else if (ITEMS..ITEMS + 8 * PARTY_ITEMS).contains(&at) {
        format!("party item {}", (at - ITEMS) / 8)
    } else if at < DISMISSED {
        format!("game +{:#x}", at - GAME_BLOCK)
    } else if at < DISMISSED + 8 * RECORD_SIZE {
        record(DISMISSED, "dismissed")
    } else if at < CONTAINERS {
        format!("world +{:#x}", at - DISMISSED)
    } else {
        "lists".into()
    }
}

fn diff(a: &str, b: &str) -> Res<()> {
    let (a, b) = (fs::read(a)?, fs::read(b)?);
    println!("lengths {} {}", a.len(), b.len());
    let end = a.len().min(b.len());
    let mut at = 0;
    while at < end {
        if a[at] == b[at] {
            at += 1;
            continue;
        }
        let start = at;
        while at < end && a[at] != b[at] {
            at += 1;
        }
        let hex = |x: &[u8]| {
            x.iter()
                .take(16)
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
        println!(
            "{start:#07x} {:24} {:4} bytes  {} -> {}",
            place(start),
            at - start,
            hex(&a[start..at]),
            hex(&b[start..at])
        );
    }
    Ok(())
}

fn set(file: &str, edits: &[&str], game: fn() -> GameState) -> Res<()> {
    rewrite(file, game, |save| {
        for edit in edits {
            let (key, value) = edit.split_once('=').ok_or("an edit is KEY=VALUE")?;
            apply(save, key, value).map_err(|e| format!("{edit}: {e}"))?;
        }
        Ok(())
    })
}

/// The Health tab's edits.
fn heal(file: &str, what: &[&str], game: fn() -> GameState) -> Res<()> {
    rewrite(file, game, |save| {
        for text in what {
            let (who, action) = match text.split_once('.') {
                Some((n, action)) => {
                    let n: usize = n.parse()?;
                    (n..n + 1, action)
                }
                None => (0..PARTY_SIZE, *text),
            };
            let one = who.len() == 1;
            for n in who {
                if save.character(n).is_none_or(|r| r.is_empty()) {
                    if one {
                        return Err(format!("{text}: nobody there").into());
                    }
                    continue;
                }
                let mut r = save.character_mut(n).map_err(|e| e.to_string())?;
                match action.split_once('.') {
                    Some(("clear", c)) => heal::clear(&mut r, c.parse()?),
                    None if action == "bars" => heal::fill_all(&mut r),
                    None if action == "ailments" => heal::clear_all(&mut r),
                    None if action == "revive" => heal::revive(&mut r),
                    None if action == "everything" => heal::everything(&mut r),
                    _ => return Err(format!("{text}: unknown").into()),
                }
                .map_err(|e| format!("{text}: {e}"))?;
            }
        }
        Ok(())
    })
}

fn profession(
    file: &str,
    [who, class, folder]: [&str; 3],
    way: &[&str],
    game: fn() -> GameState,
) -> Res<()> {
    let way = match way {
        [] => Way::Game,
        ["keep"] => Way::Keep,
        _ => return Err("the way is keep or left out".into()),
    };
    let data = GameData::load(&paths::open_folder(&Roots::default(), Path::new(folder))?);
    let Some(tables) = data.tables() else {
        let why = data.problem().map(|p| p.to_string());
        return Err(why.unwrap_or_default().into());
    };
    let (who, class) = (who.parse()?, class.parse()?);
    rewrite(file, game, |save| {
        let mut r = save.character_mut(who).map_err(|e| e.to_string())?;
        if r.view().is_empty() {
            return Err("nobody has this place".into());
        }
        let after = profession::change(&r.view(), tables, way, class).map_err(|e| e.to_string())?;
        let after = Record::new(&after).ok_or("not a record")?;
        let differences = profession::differences(&r.view(), &after);
        for d in &differences {
            println!(
                "+{:#05x} {}: {} -> {}",
                d.field.offset,
                d.field.label(&data),
                d.before,
                d.after
            );
        }
        Ok(profession::apply(&mut r, &differences).map_err(|e| e.to_string())?)
    })
}

fn rewrite(
    file: &str,
    game: fn() -> GameState,
    edit: impl FnOnce(&mut Save) -> Res<()>,
) -> Res<()> {
    let path = Path::new(file);
    let opened = backup::open(path).map_err(|e| e.message)?;
    let mut save = Save::open(opened.bytes.clone()).map_err(|e| e.to_string())?;
    edit(&mut save)?;
    let bytes = save.to_bytes().map_err(|e| e.to_string())?;
    let backups = path
        .parent()
        .unwrap_or(Path::new("."))
        .join("savetool-backups");
    let written = SafeWriter::with(backups, game, SystemTime::now)
        .write(path, &opened.fingerprint, &bytes, &|b| {
            let save = Save::open(b.to_vec()).map_err(|e| e.to_string())?;
            save.problem().map_or(Ok(()), |p| Err(p.to_string()))
        })
        .map_err(|e| format!("{:?}: {}", e.kind, e.message))?;
    println!("written, backup {}", written.backup.display());
    Ok(())
}

fn item(value: &str) -> Res<Item> {
    let v: Vec<&str> = value.split(',').collect();
    let [id, charges, quantity, flags] = v[..] else {
        return Err("an item is id,charges,quantity,flags".into());
    };
    Ok(Item {
        id: id.parse()?,
        charges: charges.parse()?,
        quantity: quantity.parse()?,
        flags: u32::from_str_radix(flags.trim_start_matches("0x"), 16)?,
    })
}

fn apply(save: &mut Save, key: &str, value: &str) -> Res<()> {
    let parts: Vec<&str> = key.split('.').collect();
    match parts[..] {
        ["gold"] => return Ok(save.set_gold(value.parse()?).map_err(|e| e.to_string())?),
        ["item", slot] => {
            let item = item(value)?;
            return Ok(save
                .set_party_item(slot.parse()?, item)
                .map_err(|e| e.to_string())?);
        }
        _ => {}
    }
    let mut r = save
        .character_mut(parts[0].parse()?)
        .map_err(|e| e.to_string())?;
    match parts[1..] {
        ["name"] => r.set_name(value),
        ["xp"] => {
            r.set_experience(value.parse()?);
            Ok(())
        }
        ["next"] => {
            r.set_next_level_experience(value.parse()?);
            Ok(())
        }
        ["alive"] => {
            r.set_alive(value == "1");
            Ok(())
        }
        ["attr", n] => r.set_attribute_base(n.parse()?, value.parse()?),
        ["skill", n] => r.set_skill_base(n.parse()?, value.parse()?),
        ["skillcat", n] => r.set_skill_category(n.parse()?, value.parse()?),
        ["level"] => {
            r.set_level(value.parse()?);
            Ok(())
        }
        ["worn", n] => r.set_worn(n.parse()?, item(value)?),
        ["attrbonus", n] => r.set_attribute_item_bonus(n.parse()?, value.parse()?),
        ["skillbonus", n] => r.set_skill_item_bonus(n.parse()?, value.parse()?),
        ["cur", n] => r.set_condition_current(n.parse()?, value.parse()?),
        ["max", n] => r.set_condition_maximum(n.parse()?, value.parse()?),
        ["spell", n] => r.set_knows_spell(n.parse()?, value == "1"),
        _ => return Err("unknown key".into()),
    }
    .map_err(|e| e.to_string().into())
}
