//! Every decoded number of a character record as one list, for the Advanced tab. Layout: `docs/format.md`.
//!
//! The offsets are written out a second time here; the tests hold them against the accessors in [`crate::record`].

use std::ops::RangeInclusive;
use std::sync::LazyLock;

use crate::record::{
    FieldError, LAST_ATTRIBUTE, LAST_BODY_PART, LAST_CLASS, LAST_CONDITION, LAST_CRAFT,
    LAST_RESISTANCE, LAST_SKILL, LAST_SPELL, LAST_WORN, NAME_SIZE, RECORD_SIZE, Record, RecordMut,
};
use crate::rules::GameData;

/// Where the name is. It is text, so it isn't in the list.
const NAME: usize = 0x004;

/// How the number is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    U8,
    I8,
    U16,
    I16,
    U32,
    /// Some bits of one byte.
    Bits {
        shift: u8,
        width: u8,
    },
}

/// The headings of the Advanced tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    General,
    Flags,
    Conditions,
    Attributes,
    Resistances,
    Skills,
    Worn,
    Spells,
    FormerProfessions,
}

impl Group {
    pub const ALL: [(Group, &'static str); 9] = [
        (Group::General, "General"),
        (Group::Flags, "Flags and crafts"),
        (Group::Conditions, "Conditions"),
        (Group::Attributes, "Attributes"),
        (Group::Resistances, "Resistances"),
        (Group::Skills, "Skills"),
        (Group::Worn, "Worn items"),
        (Group::Spells, "Known spells"),
        (Group::FormerProfessions, "Former professions"),
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    pub offset: usize,
    pub kind: Kind,
    pub group: Group,
    /// Number of the skill, condition and so on. 0 in [`Group::General`].
    pub number: usize,
    /// Which value of that skill or condition, or the field's own name.
    pub part: &'static str,
    /// False for a field whose meaning isn't known.
    pub known: bool,
}

impl Field {
    pub fn label(&self, names: &GameData) -> String {
        let n = self.number;
        let thing = match self.group {
            Group::General => return self.part.into(),
            Group::Flags if self.part.is_empty() => return format!("Flag {n}"),
            Group::Flags if (24..=29).contains(&n) => return names.craft_label(n - 23),
            Group::Flags => return self.part.into(),
            Group::Conditions => names.condition_label(n),
            Group::Attributes => names.attribute_label(n),
            Group::Resistances => names.resistance_label(n),
            Group::Skills if n == 0 => "Racial power".into(),
            Group::Skills => names.skill_label(n),
            Group::Worn => format!("Place {n}"),
            Group::Spells => return names.spell_label(n),
            Group::FormerProfessions => return names.class_label(n),
        };
        format!("{thing}: {}", self.part)
    }

    /// The bytes it takes up, or shares.
    pub fn size(&self) -> usize {
        match self.kind {
            Kind::U8 | Kind::I8 | Kind::Bits { .. } => 1,
            Kind::U16 | Kind::I16 => 2,
            Kind::U32 => 4,
        }
    }

    /// Whether it is a single bit, to be shown as a check box.
    pub fn is_switch(&self) -> bool {
        matches!(self.kind, Kind::Bits { width: 1, .. })
    }

    /// Every value that fits.
    pub fn range(&self) -> RangeInclusive<i64> {
        match self.kind {
            Kind::U8 => 0..=u8::MAX.into(),
            Kind::I8 => i8::MIN.into()..=i8::MAX.into(),
            Kind::U16 => 0..=u16::MAX.into(),
            Kind::I16 => i16::MIN.into()..=i16::MAX.into(),
            Kind::U32 => 0..=u32::MAX.into(),
            Kind::Bits { width, .. } => 0..=(1 << width) - 1,
        }
    }

    pub fn get(&self, r: &Record<'_>) -> i64 {
        let b = &r.bytes()[self.offset..];
        match self.kind {
            Kind::U8 => b[0].into(),
            Kind::I8 => (b[0] as i8).into(),
            Kind::U16 => u16::from_le_bytes([b[0], b[1]]).into(),
            Kind::I16 => i16::from_le_bytes([b[0], b[1]]).into(),
            Kind::U32 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]).into(),
            Kind::Bits { shift, width } => i64::from(b[0] >> shift) & ((1 << width) - 1),
        }
    }

    /// Writes only this field's bytes or bits. A value that doesn't fit is refused.
    pub fn set(&self, r: &mut RecordMut<'_>, value: i64) -> Result<(), FieldError> {
        if !self.range().contains(&value) {
            return Err(FieldError::TooLarge);
        }
        // In range, so the low bytes are the value in every width, signed or not.
        let [a, b, c, d, ..] = value.to_le_bytes();
        match self.kind {
            Kind::U8 | Kind::I8 => r.put(self.offset, [a]),
            Kind::U16 | Kind::I16 => r.put(self.offset, [a, b]),
            Kind::U32 => r.put(self.offset, [a, b, c, d]),
            Kind::Bits { shift, width } => {
                let mask = (((1u16 << width) - 1) << shift) as u8;
                r.put_bits(self.offset, mask, a << shift);
            }
        }
        Ok(())
    }
}

/// All fields, by group and then by offset.
pub fn all() -> &'static [Field] {
    static ALL: LazyLock<Vec<Field>> = LazyLock::new(list);
    &ALL
}

fn list() -> Vec<Field> {
    use Kind::{Bits, I8, I16, U8, U16, U32};
    let mut fields = Vec::new();
    let mut add = |group, number, offset, kind, part: &'static str, known| {
        fields.push(Field {
            offset,
            kind,
            group,
            number,
            part,
            known,
        });
    };
    let bit = |n: usize| Bits {
        shift: (n % 8) as u8,
        width: 1,
    };

    for (offset, kind, name) in [
        (0x000, U32, "Id (the game gives a new one at every load)"),
        (0x022, U32, "Experience for defeating it (monsters only)"),
        (
            0x026,
            U16,
            "Weight carried, in tenths of a pound (worked out at loading)",
        ),
        (0x028, U16, "Age"),
        (0x037, I8, "Armour from the race"),
        (0x038, I8, "Armour from the class"),
        (0x039, I8, "Armour from conditions"),
        (0x03A, I8, "Armour from items (worked out at loading)"),
        (0x03E, I8, "To-hit from conditions"),
        (0x03F, I8, "To-hit from items (worked out at loading)"),
        (0x02A, U8, "Race"),
        (0x02B, U8, "Sex (2 = female)"),
        (0x02C, U8, "Class"),
        (0x02D, U8, "Subtype"),
        (0x02E, U8, "Level"),
        (0x02F, U8, "Times raised"),
        (0x030, U8, "Days dead"),
        (0x2D1, U16, "Natural weapon: item"),
        (0x2D3, U8, "Natural weapon: charges"),
        (0x2D4, U8, "Natural weapon: quantity"),
        (0x2D5, U32, "Natural weapon: flags"),
        (0x3EC, U8, "Portrait"),
        (0x3ED, U8, "Racial power (a spell number)"),
        (0x3EF, U8, "Racial power: strength"),
        (0x3F7, U8, "NPC number (0 = created character)"),
        (0x3F8, I16, "Spells left to learn"),
        (0x3FE, U16, "Starting age of the race"),
        (0x400, U16, "Highest age of the race"),
        (0x402, U16, "Old age"),
        (0x404, U32, "Experience"),
        (0x408, U32, "Experience for the next level"),
        (0x410, U32, "Library number (0 = none)"),
        (0x414, I16, "Attribute points left"),
        (0x418, I16, "Martial skill points left"),
        (0x41A, I16, "Physical skill points left"),
        (0x41C, I16, "Mental skill points left"),
    ] {
        add(Group::General, 0, offset, kind, name, true);
    }
    add(
        Group::General,
        0,
        0x3EE,
        U8,
        "Racial power: other number",
        false,
    );

    const CRAFTS: [&str; LAST_CRAFT + 1] = [
        "Craft 1", "Craft 2", "Craft 3", "Craft 4", "Craft 5", "Craft 6",
    ];
    for n in 0..32 {
        let name = match n {
            0 => "Alive",
            1 => "In the party",
            4 => "Recruited NPC, first bit",
            5 => "Recruited NPC, second bit",
            24..=29 => CRAFTS[n - 24],
            _ => "",
        };
        add(
            Group::Flags,
            n,
            0x018 + n / 8,
            bit(n),
            name,
            !name.is_empty(),
        );
    }

    for n in 1..=LAST_CONDITION {
        let at = 0x040 + 11 * n;
        for (offset, name) in [(0, "now"), (2, "minimum"), (4, "maximum")] {
            add(Group::Conditions, n, at + offset, I16, name, true);
        }
        for (offset, name) in [
            (6, "timer 1"),
            (7, "timer 2"),
            (8, "timer 3"),
            (9, "timer 4"),
            (10, "timer 5"),
        ] {
            add(Group::Conditions, n, at + offset, U8, name, false);
        }
    }

    for n in 1..=LAST_ATTRIBUTE {
        let at = 0x195 + 4 * n;
        add(Group::Attributes, n, at, U8, "base", true);
        add(Group::Attributes, n, at + 1, U8, "percent 1", true);
        add(Group::Attributes, n, at + 2, U8, "percent 2", true);
        add(Group::Attributes, n, at + 3, I8, "from items", true);
    }

    for n in 1..=LAST_RESISTANCE {
        let at = 0x1C5 + 4 * n;
        add(Group::Resistances, n, at, U8, "base", true);
        add(Group::Resistances, n, at + 1, I8, "from items", true);
        add(Group::Resistances, n, at + 2, I8, "from spells", true);
        add(Group::Resistances, n, at + 3, U8, "percent", true);
    }

    for n in 0..=LAST_SKILL {
        let at = 0x209 + 4 * n;
        add(Group::Skills, n, at, I8, "base", true);
        add(Group::Skills, n, at + 1, I8, "from items", true);
        add(Group::Skills, n, at + 2, I8, "other bonus", true);
        for (shift, width, name) in [
            (0, 2, "category (0 = unknown)"),
            (2, 5, "training points"),
            (7, 1, "improved"),
        ] {
            let kind = Bits { shift, width };
            add(Group::Skills, n, at + 3, kind, name, true);
        }
    }

    for n in 0..=LAST_WORN {
        let at = 0x2D9 + 12 * n;
        // Only the first seven places are parts of the body.
        let body = (1..=LAST_BODY_PART).contains(&n);
        add(Group::Worn, n, at, U8, "chance to be hit there", body);
        add(Group::Worn, n, at + 1, U8, "name of the body part", body);
        add(
            Group::Worn,
            n,
            at + 2,
            U8,
            "armour (worked out at loading)",
            true,
        );
        add(Group::Worn, n, at + 3, U8, "armour from the race", body);
        add(Group::Worn, n, at + 4, U16, "item", true);
        add(Group::Worn, n, at + 6, U8, "charges", true);
        add(Group::Worn, n, at + 7, U8, "quantity", true);
        add(Group::Worn, n, at + 8, U32, "flags", true);
    }

    for n in 1..=LAST_SPELL {
        add(Group::Spells, n, 0x35D + n / 8, bit(n), "", true);
    }
    for n in 1..=LAST_CLASS {
        let at = 0x3FC + (n - 1) / 8;
        add(Group::FormerProfessions, n, at, bit(n - 1), "", true);
    }
    fields
}

/// The stretches of a record that no field covers, as offset and length.
pub fn undecoded() -> &'static [(usize, usize)] {
    static GAPS: LazyLock<Vec<(usize, usize)>> = LazyLock::new(|| {
        let mut covered = [false; RECORD_SIZE];
        covered[NAME..NAME + NAME_SIZE].fill(true);
        for field in all() {
            covered[field.offset..field.offset + field.size()].fill(true);
        }
        let mut gaps: Vec<(usize, usize)> = Vec::new();
        for at in (0..RECORD_SIZE).filter(|&at| !covered[at]) {
            match gaps.last_mut() {
                Some((start, length)) if *start + *length == at => *length += 1,
                _ => gaps.push((at, 1)),
            }
        }
        gaps
    });
    &GAPS
}

#[cfg(test)]
mod tests;
