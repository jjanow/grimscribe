# File formats

Little-endian throughout. Everything here is for game version 3.0.0.0-R. Evidence: **real** = decoded correctly on real
files in s1; **notes** = from the grimoire-mods research, not yet rechecked here; `[?]` = not known.

## Save: `001.SVG` to `012.SVG`, in the game folder

| File offset | Size | What | Evidence |
| --- | --- | --- | --- |
| 0x00 | 16 | version text, `3.0.0.0-R` | real |
| 0x10 | 20 | save comment (`QUICKSAVE` for quick saves) | real |
| 0x24 | 16 | party name, default `HERALDS` | real |
| 0x34 | 26 | date text ending in a line feed | real |
| 0x4E | 4 | `[?]`, differs between saves | |
| 0x52 | 4 | checksum: sum of all bytes from 0x4063 to the end, 32-bit wrapping | real |
| 0x56 | 4 | file length | real |
| 0x5A | | rest of the header, `[?]` | |
| 0x4063 | 0xEFB5 | game block (below) | real |
| 0x13018 | 0xDECD | fixed-size world blocks: map, dismissed characters, NPCs, held item and more | sizes real, contents notes |
| 0x20EE5 | 4 + 8n | container list: count, then item records | real, empty in both saves |
| after it | varies | map changes: count, then per entry a 2-byte cell id and either one zero byte or a 12-byte record | real |

The map-change list ends exactly at the end of the file, a strong structure check when opening. After the cell id, a
zero byte means "no record"; any other value is the first byte of the 12-byte record (this reading ends exactly at the
end of both real saves, with 133 and 117 entries).

The game was not found to check the checksum or length when loading. The editor checks both and rewrites both.

### Game block (offsets from 0x4063)

| Offset | What | Evidence |
| --- | --- | --- |
| 0x0000 | 8 character records of 0x43C bytes | real |
| 0x48F0 | 100 party item slots of 8 bytes | real |
| 0x8BE2 | one bit per item type: quest-critical | notes |
| 0xA389 | party gold, 4 bytes, signed | value plausible, not compared with the game's screen |

Dismissed characters: 8 records of 0x43C bytes at file offset 0x13018, in use when flag bit 1 is set (notes; not in
`save.rs` yet).

### Item record (8 bytes)

2-byte item id (0 = empty), 1-byte charges, 1-byte quantity, 4-byte flags. Flags: bit 24 critical, bit 25 identified,
bits 26 to 31 the bag it sits in (container list only). With grimoire-mods, bits 26 and 27 are also its junk and lock marks,
and container records with bits 28 to 31 all set are its extra inventory pages: keep them untouched.

## Character record (0x43C bytes)

Widths and signs were read from the game's code in s2. Fields are 1 byte unless the table says otherwise. Signed: skill
base and bonuses, the attributes' item bonus, and the points left (0x3F8, 0x414 to 0x41C). Unsigned: attribute
base and percents, experience. Conditions are read as signed, not checked in the code `[?]`.

| Offset | What | Evidence |
| --- | --- | --- |
| 0x000 | 4-byte id: 1 to 8 or higher in a save, 0 in the Library | real |
| 0x004 | name, upper case, zero-ended; 20 bytes to the next field | real, longest allowed name `[?]` |
| 0x018 | 4-byte flags: bit 0 alive, 1 in party, bits 4 and 5 both set = recruited NPC, 24 to 29 crafts | real / notes |
| 0x028 | 2-byte age | real |
| 0x02A | race, sex (2 = female), class; 0x2D is a subtype | real |
| 0x02E | level | real |
| 0x02F, 0x030 | times raised, days dead | notes |
| 0x040 + 11n | condition n: 2-byte current, minimum, maximum, then timer bytes. 1 hitpoints, 2 spirit, 3 vitality, 4 magic, 5 and up are ailments | real for 1 to 4 |
| 0x195 + 4n | attribute n, 1 to 11: base, two percent modifiers, item bonus. Order: INT WIS WIL STR CON SPE AGI FEL DEV MET DES | real |
| 0x209 + 4n | skill n, 0 to 49 (0 = racial power): base, item bonus, other bonus, flags (bits 0 and 1 category, 0 = unknown; 2 to 6 training points; 7 improved) | real |
| 0x2DD + 12n | worn item n, 0 to 10: item record, then 4 more bytes `[?]`. The last one (10, ammunition) has no extra bytes: the known spells start there | real |
| 0x35D | known spells, one bit per spell id: bit `id & 7` of byte `id >> 3`, ids 1 to 199 | bits present, ids not checked |
| 0x3EC | portrait number (1 to 40; 42 to 81 are the portraits mod's) | notes |
| 0x3F7 | NPC number, 0 for a created character | real |
| 0x3F8 | spells left to learn, 2 bytes | notes |
| 0x3FC | former professions, 2 bytes, bit class - 1 | notes |
| 0x402 | old age, 2 bytes | notes |
| 0x404, 0x408 | experience, experience needed for the next level, 4 bytes each | real |
| 0x414 | bonus points left; 0x418, 0x41A, 0x41C skill points left (martial, physical, mental); 2 bytes each | notes |
| 0x41E | text `GRIMOIRE 1.0` | real |

Hitpoint, vitality and magic maxima are stored, so they can be edited (unlike in Underkeep).

## Library: `RPG100.LIB`, 108 812 bytes, in the game folder

| File offset | What | Evidence |
| --- | --- | --- |
| 0x00000 | 100 character records; an empty slot is all zero at the name | real |
| 0x1A770 | 48 bytes: 12 numbers `[?]`, probably how many there are and who is in the chosen party | |
| 0x1A7A0 | 8 party names of 50 bytes, the last one cut short | real |
| last 4 bytes | checksum: sum of all bytes before it | real, one file |

Whether the game checks this checksum is `[?]`; the editor keeps it right.

## Names and rules: `BUNDLE-Z.RSF` and `Grimoire.exe`

The data pack holds the item table (1024 records of 0x72 bytes), spell table, class, race and skill tables and all
names. Entries are XORed with one of four keys that are read from the player's own `Grimoire.exe`. A working reader
under the MIT license is in grimoire-mods, `crates/manager/src/gametext.rs`.
