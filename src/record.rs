//! Typed access to one 0x43C-byte character record. Layout: `docs/format.md`.
//!
//! [`Record`] reads and [`RecordMut`] writes over borrowed bytes, so the same code serves saves and the Library.
//! A setter writes only its own bytes, and a setter for part of a byte only its own bits. Setters accept
//! whatever the storage holds; the game's own limits are the caller's business.
//!
//! Numbered fields (attributes, skills, conditions, worn items, spells) use the game's numbers. A getter gives
//! `None`, and a setter [`FieldError::NoSuchNumber`], for a number the record has no room for.

use std::fmt;

/// Size of one character record.
pub const RECORD_SIZE: usize = 0x43C;
/// Size of one item record.
pub const ITEM_SIZE: usize = 8;
/// Bytes from the name to the next field. One is needed for the ending zero.
pub const NAME_SIZE: usize = 20;

/// Numbers of the first four conditions. 5 to 30 are ailments and other states.
pub const HITPOINTS: usize = 1;
pub const SPIRIT: usize = 2;
pub const VITALITY: usize = 3;
pub const MAGIC: usize = 4;

/// Highest numbers in use; attributes, conditions and spells start at 1, skills, worn items and crafts at 0.
pub const LAST_CONDITION: usize = 30;
pub const LAST_ATTRIBUTE: usize = 11;
pub const LAST_SKILL: usize = 49;
pub const LAST_WORN: usize = 10;
pub const LAST_SPELL: usize = 199;
pub const LAST_CRAFT: usize = 5;
/// Resistances start at 1.
pub const LAST_RESISTANCE: usize = 16;
/// Places 1 to 7 are also where a blow can land.
pub const LAST_BODY_PART: usize = 7;
/// Former professions are 16 bits, one per class.
pub const LAST_CLASS: usize = 16;

const NAME: usize = 0x004;
const FLAGS: usize = 0x018;
const CONDITIONS: usize = 0x040;
const CONDITION_SIZE: usize = 11;
const ATTRIBUTES: usize = 0x195;
const RESISTANCES: usize = 0x1C5;
const SKILLS: usize = 0x209;
const NATURAL_WEAPON: usize = 0x2D1;
const WORN: usize = 0x2DD;
const WORN_SIZE: usize = 12;
const SPELLS: usize = 0x35D;
const FORMER_PROFESSIONS: usize = 0x3FC;
const GAME_MARK: usize = 0x41E;

const ALIVE: u32 = 1 << 0;
const IN_PARTY: u32 = 1 << 1;
const RECRUITED: u32 = 0b11 << 4;
const FIRST_CRAFT_BIT: usize = 24;

/// Why a setter refused. The record is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldError {
    /// The record has no such attribute, skill, condition, worn item, spell, craft or class.
    NoSuchNumber,
    /// The value needs more bits than the field has.
    TooLarge,
    NameEmpty,
    NameTooLong,
    /// The name has a character other than the plain letters, digits, signs and spaces of ASCII.
    NameCharacter(char),
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchNumber => write!(f, "The character record has no such field."),
            Self::TooLarge => write!(f, "The value is too large for this field."),
            Self::NameEmpty => write!(f, "The name can't be empty."),
            Self::NameTooLong => {
                write!(f, "The name is too long: {} characters fit.", NAME_SIZE - 1)
            }
            Self::NameCharacter(c) => write!(f, "The name can't contain {c:?}."),
        }
    }
}

impl std::error::Error for FieldError {}

/// An 8-byte item record, as worn, carried by the party or kept in a bag. Every bit is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Item {
    /// 0 for an empty slot.
    pub id: u16,
    pub charges: u8,
    pub quantity: u8,
    pub flags: u32,
}

impl Item {
    /// Flag bits.
    pub const MAGICAL: u32 = 10;
    pub const CRITICAL: u32 = 24;
    pub const IDENTIFIED: u32 = 25;

    pub fn from_bytes(b: [u8; ITEM_SIZE]) -> Self {
        Self {
            id: u16::from_le_bytes([b[0], b[1]]),
            charges: b[2],
            quantity: b[3],
            flags: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
        }
    }

    pub fn to_bytes(self) -> [u8; ITEM_SIZE] {
        let [i0, i1] = self.id.to_le_bytes();
        let [f0, f1, f2, f3] = self.flags.to_le_bytes();
        [i0, i1, self.charges, self.quantity, f0, f1, f2, f3]
    }

    pub fn is_empty(self) -> bool {
        self.id == 0
    }

    pub fn with_flag(self, bit: u32, on: bool) -> Self {
        let flags = self.flags & !(1 << bit) | u32::from(on) << bit;
        Self { flags, ..self }
    }

    /// The curse level the game notes on an item when it is put on. Above 0 it can't be taken off.
    pub fn curse(self) -> u8 {
        (self.flags >> 20 & 7) as u8
    }

    pub fn with_curse(self, level: u8) -> Self {
        let flags = self.flags & !(7 << 20) | u32::from(level & 7) << 20;
        Self { flags, ..self }
    }

    /// How far it is forged, 0 to 7. Each step is a point of armour.
    pub fn forged(self) -> u8 {
        (self.flags >> 14 & 7) as u8
    }

    pub fn is_critical(self) -> bool {
        self.flags & 1 << Self::CRITICAL != 0
    }

    pub fn is_identified(self) -> bool {
        self.flags & 1 << Self::IDENTIFIED != 0
    }

    /// The kind of bag the item sits in. Only means that in the container list.
    pub fn bag(self) -> u8 {
        (self.flags >> 26) as u8
    }

    /// In the container list: a record of grimoire-mods' extra inventory pages, not in any bag of the game's.
    pub fn is_mod_page(self) -> bool {
        self.flags >> 28 == 0xF
    }
}

/// One condition: hitpoints, spirit, vitality, magic or an ailment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Condition {
    pub current: i16,
    pub minimum: i16,
    pub maximum: i16,
    /// `[?]` Unproven here: by the notes a step delay, a countdown, then three bytes of unknown use.
    pub timer: [u8; 5],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attribute {
    pub base: u8,
    /// Two percent modifiers; 0 means none.
    pub percent: [u8; 2],
    pub item_bonus: i8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resistance {
    pub base: u8,
    pub item_bonus: i8,
    /// From spells; wears off.
    pub magic: i8,
    /// From conditions; 0 means none.
    pub percent: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Skill {
    pub base: i8,
    pub item_bonus: i8,
    pub other_bonus: i8,
    /// 0 when the character doesn't know the skill.
    pub category: u8,
    /// Points towards the next increase, 0 to 31.
    pub training: u8,
    pub improved: bool,
}

/// Read access to one character record.
#[derive(Clone, Copy)]
pub struct Record<'a>(&'a [u8; RECORD_SIZE]);

/// Write access to one character record.
pub struct RecordMut<'a>(&'a mut [u8; RECORD_SIZE]);

fn get<const N: usize>(b: &[u8; RECORD_SIZE], at: usize) -> [u8; N] {
    std::array::from_fn(|i| b[at + i])
}

/// `at` of entry `n` in a table, or `None` when `n` is outside `first..=last`.
fn entry(table: usize, size: usize, n: usize, first: usize, last: usize) -> Option<usize> {
    (first..=last).contains(&n).then(|| table + size * n)
}

fn condition_at(n: usize) -> Option<usize> {
    entry(CONDITIONS, CONDITION_SIZE, n, 1, LAST_CONDITION)
}

fn attribute_at(n: usize) -> Option<usize> {
    entry(ATTRIBUTES, 4, n, 1, LAST_ATTRIBUTE)
}

fn resistance_at(n: usize) -> Option<usize> {
    entry(RESISTANCES, 4, n, 1, LAST_RESISTANCE)
}

fn skill_at(n: usize) -> Option<usize> {
    entry(SKILLS, 4, n, 0, LAST_SKILL)
}

fn worn_at(n: usize) -> Option<usize> {
    entry(WORN, WORN_SIZE, n, 0, LAST_WORN)
}

/// The extra bytes come before their item.
fn worn_extra_at(n: usize) -> Option<usize> {
    entry(WORN - 4, WORN_SIZE, n, 0, LAST_WORN)
}

/// Byte and mask of a spell's bit.
fn spell_at(id: usize) -> Option<(usize, u8)> {
    (1..=LAST_SPELL)
        .contains(&id)
        .then_some((SPELLS + (id >> 3), 1 << (id & 7)))
}

fn craft_mask(n: usize) -> Option<u32> {
    (n <= LAST_CRAFT).then(|| 1 << (FIRST_CRAFT_BIT + n))
}

fn class_mask(class: usize) -> Option<u16> {
    (1..=LAST_CLASS).contains(&class).then(|| 1 << (class - 1))
}

/// Text up to the first zero. Bytes outside ASCII are shown as Latin-1 `[?]`, so reading never fails.
pub(crate) fn text(b: &[u8]) -> String {
    b.iter()
        .take_while(|&&c| c != 0)
        .map(|&c| char::from(c))
        .collect()
}

/// Plain little-endian numbers: a getter on `Record` and a setter on `RecordMut` each.
macro_rules! numbers {
    ($($(#[$doc:meta])* $get:ident, $set:ident: $ty:ty = $at:literal;)*) => {
        impl Record<'_> {
            $($(#[$doc])* pub fn $get(&self) -> $ty {
                <$ty>::from_le_bytes(get(self.0, $at))
            })*
        }
        impl RecordMut<'_> {
            $($(#[$doc])* pub fn $set(&mut self, value: $ty) {
                self.put($at, value.to_le_bytes());
            })*
        }
    };
}

numbers! {
    /// 1 or higher in a save, 0 in the Library.
    id, set_id: u32 = 0x000;
    /// All flag bits. The proven ones have accessors of their own.
    flags, set_flags: u32 = 0x018;
    /// What the party gets for defeating it, if it is a monster. The game zeroes it in a class
    /// change.
    monster_experience, set_monster_experience: u32 = 0x022;
    /// Weight carried in tenths of a pound. The game works it out again when it loads a save.
    load, set_load: u16 = 0x026;
    age, set_age: u16 = 0x028;
    /// The parts of the armour value: the race's, the class's, the conditions' and the worn items'.
    natural_armour, set_natural_armour: i8 = 0x037;
    class_armour, set_class_armour: i8 = 0x038;
    condition_armour, set_condition_armour: i8 = 0x039;
    item_armour, set_item_armour: i8 = 0x03A;
    condition_to_hit, set_condition_to_hit: i8 = 0x03E;
    item_to_hit, set_item_to_hit: i8 = 0x03F;
    race, set_race: u8 = 0x02A;
    /// 2 is female.
    sex, set_sex: u8 = 0x02B;
    class, set_class: u8 = 0x02C;
    subtype, set_subtype: u8 = 0x02D;
    level, set_level: u8 = 0x02E;
    times_raised, set_times_raised: u8 = 0x02F;
    days_dead, set_days_dead: u8 = 0x030;
    /// 1 to 40; 42 to 81 belong to the portraits mod.
    portrait, set_portrait: u8 = 0x3EC;
    /// A racial power: a spell number, 0 for none.
    power, set_power: u8 = 0x3ED;
    /// `[?]` Comes from the game's race table with the power.
    power_other, set_power_other: u8 = 0x3EE;
    power_strength, set_power_strength: u8 = 0x3EF;
    /// 0 for a created character.
    npc_number, set_npc_number: u8 = 0x3F7;
    spells_to_learn, set_spells_to_learn: i16 = 0x3F8;
    starting_age, set_starting_age: u16 = 0x3FE;
    oldest_age, set_oldest_age: u16 = 0x400;
    old_age, set_old_age: u16 = 0x402;
    experience, set_experience: u32 = 0x404;
    /// Total experience at which the next level is reached.
    next_level_experience, set_next_level_experience: u32 = 0x408;
    /// The Library's own number for a character. It keeps it in a game; 0 for an NPC. In the Library, 0 means that the
    /// place is empty.
    library_number, set_library_number: u32 = 0x410;
    /// Unspent points for attributes.
    bonus_points, set_bonus_points: i16 = 0x414;
    martial_points, set_martial_points: i16 = 0x418;
    physical_points, set_physical_points: i16 = 0x41A;
    mental_points, set_mental_points: i16 = 0x41C;
}

impl<'a> Record<'a> {
    /// `None` unless the slice is exactly [`RECORD_SIZE`] long.
    pub fn new(bytes: &'a [u8]) -> Option<Self> {
        bytes.try_into().ok().map(Self)
    }

    /// The whole record.
    pub fn bytes(&self) -> &'a [u8; RECORD_SIZE] {
        self.0
    }

    /// The name up to its ending zero. In the Library an empty name means an empty slot.
    pub fn name(&self) -> String {
        text(&self.0[NAME..NAME + NAME_SIZE])
    }

    /// A place without a character. A party of fewer than eight has them at the end.
    pub fn is_empty(&self) -> bool {
        self.0[NAME] == 0
    }

    pub fn is_alive(&self) -> bool {
        self.flags() & ALIVE != 0
    }

    pub fn is_in_party(&self) -> bool {
        self.flags() & IN_PARTY != 0
    }

    /// A recruited NPC rather than a created character.
    pub fn is_recruited(&self) -> bool {
        self.flags() & RECRUITED == RECRUITED
    }

    /// Crafts are numbered 0 to 5 by their flag bit.
    pub fn craft(&self, n: usize) -> Option<bool> {
        Some(self.flags() & craft_mask(n)? != 0)
    }

    pub fn condition(&self, n: usize) -> Option<Condition> {
        let at = condition_at(n)?;
        Some(Condition {
            current: i16::from_le_bytes(get(self.0, at)),
            minimum: i16::from_le_bytes(get(self.0, at + 2)),
            maximum: i16::from_le_bytes(get(self.0, at + 4)),
            timer: get(self.0, at + 6),
        })
    }

    pub fn attribute(&self, n: usize) -> Option<Attribute> {
        let [base, percent1, percent2, bonus] = get(self.0, attribute_at(n)?);
        Some(Attribute {
            base,
            percent: [percent1, percent2],
            item_bonus: bonus as i8,
        })
    }

    pub fn resistance(&self, n: usize) -> Option<Resistance> {
        let [base, item, magic, percent] = get(self.0, resistance_at(n)?);
        Some(Resistance {
            base,
            item_bonus: item as i8,
            magic: magic as i8,
            percent,
        })
    }

    /// What the character fights with bare-handed, as an item of its own kind.
    pub fn natural_weapon(&self) -> Item {
        Item::from_bytes(get(self.0, NATURAL_WEAPON))
    }

    pub fn skill(&self, n: usize) -> Option<Skill> {
        let [base, item, other, flags] = get(self.0, skill_at(n)?);
        Some(Skill {
            base: base as i8,
            item_bonus: item as i8,
            other_bonus: other as i8,
            category: flags & 3,
            training: flags >> 2 & 31,
            improved: flags & 0x80 != 0,
        })
    }

    pub fn worn(&self, n: usize) -> Option<Item> {
        Some(Item::from_bytes(get(self.0, worn_at(n)?)))
    }

    /// The 4 bytes before a worn item: for places 1 to 7 how likely a blow lands there and the name of that part of
    /// the body, then the item's armour, which the game works out again when it loads a save, and the race's armour.
    pub fn worn_extra(&self, n: usize) -> Option<[u8; 4]> {
        Some(get(self.0, worn_extra_at(n)?))
    }

    pub fn knows_spell(&self, id: usize) -> Option<bool> {
        let (at, mask) = spell_at(id)?;
        Some(self.0[at] & mask != 0)
    }

    /// Whether the character has held this class before.
    pub fn former_profession(&self, class: usize) -> Option<bool> {
        let bits = u16::from_le_bytes(get(self.0, FORMER_PROFESSIONS));
        Some(bits & class_mask(class)? != 0)
    }

    /// The text `GRIMOIRE 1.0` the game puts in every record. A mark rather than a value, so it has no setter.
    pub fn game_mark(&self) -> String {
        text(&self.0[GAME_MARK..])
    }
}

impl<'a> RecordMut<'a> {
    /// `None` unless the slice is exactly [`RECORD_SIZE`] long.
    pub fn new(bytes: &'a mut [u8]) -> Option<Self> {
        bytes.try_into().ok().map(Self)
    }

    pub fn view(&self) -> Record<'_> {
        Record(self.0)
    }

    pub(crate) fn put<const N: usize>(&mut self, at: usize, bytes: [u8; N]) {
        self.0[at..at + N].copy_from_slice(&bytes);
    }

    fn put_entry<const N: usize>(
        &mut self,
        at: Option<usize>,
        bytes: [u8; N],
    ) -> Result<(), FieldError> {
        self.put(at.ok_or(FieldError::NoSuchNumber)?, bytes);
        Ok(())
    }

    /// Writes only the bits of `mask` in the byte at `at`.
    pub(crate) fn put_bits(&mut self, at: usize, mask: u8, bits: u8) {
        self.0[at] = self.0[at] & !mask | bits & mask;
    }

    fn put_flags(&mut self, mask: u32, on: bool) {
        let bits = if on { u32::MAX } else { 0 };
        for (i, (m, b)) in mask
            .to_le_bytes()
            .into_iter()
            .zip(bits.to_le_bytes())
            .enumerate()
        {
            self.put_bits(FLAGS + i, m, b);
        }
    }

    /// Writes the name and its ending zero, and zeroes what is left of the old name. Bytes behind the old
    /// name's ending zero stay as they are unless the new name reaches them.
    ///
    /// Takes 1 to 19 printable ASCII characters. The game's own names are upper case; case is kept as given.
    pub fn set_name(&mut self, name: &str) -> Result<(), FieldError> {
        if name.is_empty() {
            return Err(FieldError::NameEmpty);
        }
        if let Some(c) = name.chars().find(|c| !matches!(c, ' '..='~')) {
            return Err(FieldError::NameCharacter(c));
        }
        if name.len() >= NAME_SIZE {
            return Err(FieldError::NameTooLong);
        }
        let field = &mut self.0[NAME..NAME + NAME_SIZE];
        let old_len = field.iter().position(|&c| c == 0).unwrap_or(NAME_SIZE);
        field[..old_len].fill(0);
        field[..name.len()].copy_from_slice(name.as_bytes());
        field[name.len()] = 0;
        Ok(())
    }

    pub fn set_alive(&mut self, alive: bool) {
        self.put_flags(ALIVE, alive);
    }

    pub fn set_in_party(&mut self, in_party: bool) {
        self.put_flags(IN_PARTY, in_party);
    }

    /// Sets or clears both bits. One bit alone has no known meaning, so clearing leaves that case as it is.
    pub fn set_recruited(&mut self, recruited: bool) {
        if recruited != self.view().is_recruited() {
            self.put_flags(RECRUITED, recruited);
        }
    }

    pub fn set_craft(&mut self, n: usize, known: bool) -> Result<(), FieldError> {
        self.put_flags(craft_mask(n).ok_or(FieldError::NoSuchNumber)?, known);
        Ok(())
    }

    pub fn set_condition_current(&mut self, n: usize, value: i16) -> Result<(), FieldError> {
        self.put_entry(condition_at(n), value.to_le_bytes())
    }

    pub fn set_condition_minimum(&mut self, n: usize, value: i16) -> Result<(), FieldError> {
        self.put_entry(condition_at(n).map(|at| at + 2), value.to_le_bytes())
    }

    pub fn set_condition_maximum(&mut self, n: usize, value: i16) -> Result<(), FieldError> {
        self.put_entry(condition_at(n).map(|at| at + 4), value.to_le_bytes())
    }

    /// `[?]` See [`Condition::timer`].
    pub fn set_condition_timer(&mut self, n: usize, value: [u8; 5]) -> Result<(), FieldError> {
        self.put_entry(condition_at(n).map(|at| at + 6), value)
    }

    pub fn set_attribute_base(&mut self, n: usize, value: u8) -> Result<(), FieldError> {
        self.put_entry(attribute_at(n), [value])
    }

    pub fn set_attribute_percent(&mut self, n: usize, value: [u8; 2]) -> Result<(), FieldError> {
        self.put_entry(attribute_at(n).map(|at| at + 1), value)
    }

    pub fn set_attribute_item_bonus(&mut self, n: usize, value: i8) -> Result<(), FieldError> {
        self.put_entry(attribute_at(n).map(|at| at + 3), value.to_le_bytes())
    }

    pub fn set_resistance_base(&mut self, n: usize, value: u8) -> Result<(), FieldError> {
        self.put_entry(resistance_at(n), [value])
    }

    pub fn set_resistance_item_bonus(&mut self, n: usize, value: i8) -> Result<(), FieldError> {
        self.put_entry(resistance_at(n).map(|at| at + 1), value.to_le_bytes())
    }

    pub fn set_natural_weapon(&mut self, item: Item) {
        self.put(NATURAL_WEAPON, item.to_bytes());
    }

    /// Puts another record in this one's place.
    pub fn replace(&mut self, bytes: &[u8; RECORD_SIZE]) {
        *self.0 = *bytes;
    }

    pub fn set_skill_base(&mut self, n: usize, value: i8) -> Result<(), FieldError> {
        self.put_entry(skill_at(n), value.to_le_bytes())
    }

    pub fn set_skill_item_bonus(&mut self, n: usize, value: i8) -> Result<(), FieldError> {
        self.put_entry(skill_at(n).map(|at| at + 1), value.to_le_bytes())
    }

    pub fn set_skill_other_bonus(&mut self, n: usize, value: i8) -> Result<(), FieldError> {
        self.put_entry(skill_at(n).map(|at| at + 2), value.to_le_bytes())
    }

    fn put_skill_bits(
        &mut self,
        n: usize,
        shift: u8,
        max: u8,
        value: u8,
    ) -> Result<(), FieldError> {
        let at = skill_at(n).ok_or(FieldError::NoSuchNumber)?;
        if value > max {
            return Err(FieldError::TooLarge);
        }
        self.put_bits(at + 3, max << shift, value << shift);
        Ok(())
    }

    /// 0 to 3; 0 makes the skill unknown.
    pub fn set_skill_category(&mut self, n: usize, value: u8) -> Result<(), FieldError> {
        self.put_skill_bits(n, 0, 3, value)
    }

    /// 0 to 31.
    pub fn set_skill_training(&mut self, n: usize, value: u8) -> Result<(), FieldError> {
        self.put_skill_bits(n, 2, 31, value)
    }

    pub fn set_skill_improved(&mut self, n: usize, value: bool) -> Result<(), FieldError> {
        self.put_skill_bits(n, 7, 1, value.into())
    }

    /// Writes the 8-byte item record and leaves the extra bytes before it alone.
    pub fn set_worn(&mut self, n: usize, item: Item) -> Result<(), FieldError> {
        self.put_entry(worn_at(n), item.to_bytes())
    }

    /// See [`Record::worn_extra`].
    pub fn set_worn_extra(&mut self, n: usize, value: [u8; 4]) -> Result<(), FieldError> {
        self.put_entry(worn_extra_at(n), value)
    }

    pub fn set_knows_spell(&mut self, id: usize, known: bool) -> Result<(), FieldError> {
        let (at, mask) = spell_at(id).ok_or(FieldError::NoSuchNumber)?;
        self.put_bits(at, mask, if known { mask } else { 0 });
        Ok(())
    }

    pub fn set_former_profession(&mut self, class: usize, held: bool) -> Result<(), FieldError> {
        let mask = class_mask(class).ok_or(FieldError::NoSuchNumber)?;
        for (i, m) in mask.to_le_bytes().into_iter().enumerate() {
            self.put_bits(FORMER_PROFESSIONS + i, m, if held { m } else { 0 });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
