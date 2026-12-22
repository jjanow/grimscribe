# File formats

Little-endian throughout. Everything here is for game version 3.0.0.0-R. Evidence: **real** = decoded correctly on real
files in s1; **game** = tried in the running game in s3 to s5, on edited copies; **notes** = from the grimoire-mods research, not yet rechecked here; `[?]` = not known.

## Save: `001.SVG` to `012.SVG`, in the game folder

| File offset | Size | What | Evidence |
| --- | --- | --- | --- |
| 0x00 | 16 | version text, `3.0.0.0-R` | real |
| 0x10 | 20 | save comment (`QUICKSAVE` for quick saves) | real |
| 0x24 | 16 | party name, default `HERALDS` | real |
| 0x34 | 26 | date text ending in a line feed | real |
| 0x4E | 4 | `[?]`, the same after a re-save | |
| 0x52 | 4 | checksum: sum of all bytes from 0x4063 to the end, 32-bit wrapping | real |
| 0x56 | 4 | file length | real |
| 0x5A | 9 | the picture's width and height, 2 bytes each (128, 128), then 5 zero bytes `[?]` | game |
| 0x63 | 0x4000 | the slot's picture, a byte per pixel; redrawn at every save | game |
| 0x4063 | 0xEFB5 | game block (below) | real |
| 0x13018 | 0xDECD | fixed-size world blocks: map, dismissed characters, NPCs, held item and more | sizes real, contents notes |
| 0x20EE5 | 4 + 8n | container list: count, then item records | real; filled bags and the mods' pages: game |
| after it | varies | map changes: count, then per entry a 2-byte cell id and either one zero byte or a 12-byte record | real |

The map-change list ends exactly at the end of the file, a strong structure check when opening. After the cell id, a
zero byte means "no record"; any other value is the first byte of the 12-byte record (this reading ends exactly at the
end of both real saves, with 133 and 117 entries).

The game doesn't check the checksum or the length: it lists and loads a save with either one wrong, and writes both right
at the next save (game). The editor checks both and rewrites both.

### What the game changes by itself (game)

- **When loading:** each character gets a new id (1 to 8 became 9 to 16). Everything that comes from worn items is worked
  out again: item bonuses of attributes and skills, resistances (one seen, at 0x1D2), armour (0x03A and the third byte before
  each worn item) and the weight carried (0x026). Wrong values there are corrected, so an edit only has to
  set the worn item itself. The load limit follows an edited strength
  (about 1.5 lb a point on the four sheets seen).
- **Not changed:** the maxima of hitpoints, vitality and magic, after raising strength and constitution. Devotion, which magic
  grows by, wasn't tried `[?]`.
- **Experience at or above the next threshold:** the level-up screen opens by itself right after loading, and rolls hitpoints,
  vitality, magic, attributes, points, crafts and spells. It repeats until the experience is below the threshold: three
  levels at once were gained in s4, and each threshold was the one worked out from the steps below. Only living characters in
  the party level (code). No highest level: the game adds one to the byte and checks nothing (code). (With
  grimoire-mods the player starts it by a click instead: notes.)
- **As time passes:** the timer bytes of the conditions, position, clock and NPC timers.

### Game block (offsets from 0x4063)

| Offset | What | Evidence |
| --- | --- | --- |
| 0x0000 | 8 character records of 0x43C bytes | real |
| 0x48F0 | 100 party item slots of 8 bytes | real |
| 0x8BE2 | one bit per item type: quest-critical | notes |
| 0x8B62 | one bit per item type: known to the party. Without it even an identified copy is called `?Sword?` | game |
| 0xA389 | party gold, 4 bytes, signed | game: matches the screen, and an edit shows |

Dismissed characters: 8 records of 0x43C bytes at file offset 0x13018, in use when flag bit 1 is set
(game,
one seen; not in `save.rs` yet). A dismissed created character lands there whole, without its items. A dismissed NPC doesn't: it goes
back to its place in the world. The party's last places are then empty records, all zero but for a few bytes.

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
| 0x000 | 4-byte id: 1 to 8 or higher in a save, given anew at every load; 0 in the Library | real / game |
| 0x004 | name, upper case, zero-ended; 20 bytes to the next field | game: 19 characters load, show and are saved again (the character sheet cuts the end off). The game's own dialog takes 12; it took letters, digits and `!`, not `-`, `'` or `.` |
| 0x018 | 4-byte flags: bit 0 alive, 1 in party, bits 4 and 5 both set = recruited NPC, 11 beast form of a lycanthrope (18:00 to 04:00) and 12 vampire in daylight (both set and cleared by the clock), 16 and 17 poison marks, 22 opens the Eldritch school, 24 to 29 crafts: FORGE, SHARPEN, POISON, ENCHANT, HEARTH, ALCHEMY | real; 22, 24 and 25: game; the rest: code |
| 0x01C | marks for the party panel, what to draw again; set by a class change and cleared by the panel | code |
| 0x022 | 4 bytes: experience for defeating it, for monsters; a class change zeroes it | code |
| 0x026 | 2-byte weight carried, in tenths of a pound; worked out at loading | game |
| 0x028 | 2-byte age | real |
| 0x02A | race, sex (2 = female), class; 0x2D is a subtype | real |
| 0x02E | level | real |
| 0x02F, 0x030 | times raised, days dead | game / code |
| 0x040 + 11n | condition n: 2-byte current, minimum, maximum, then timer bytes. 1 hitpoints, 2 spirit, 3 vitality, 4 magic, 5 is the load, the others ailments and spells at work; 17 is poison. One never had has minimum 0, maximum 100 and its timers | game for 1, 16, 17, 19, 22 and 24, real for 2 to 4 |
| 0x195 + 4n | attribute n, 1 to 11: base, two percent modifiers, item bonus. Order: INT WIS WIL STR CON SPE AGI FEL DEV MET DES | real |
| 0x209 + 4n | skill n, 0 to 49 (0 = racial power): base, item bonus, other bonus, flags (bits 0 and 1 category, 0 = unknown; 2 to 6 training points; 7 improved). A skill is known when its category isn't 0; one never learned is four zeros | real; a skill added with category and base shows on the sheet and works: game |
| 0x2DD + 12n | worn item n, 0 to 10: item record. The 4 bytes before it (0x2D9 + 12n) belong to it: for places 1 to 7 the chance to be hit there and the name of the body part, then the item's armour, worked out at loading, and the race's armour | game; the first two and the last: code, real |
| 0x35D | known spells, one bit per spell id: bit `id & 7` of byte `id >> 3`, ids 1 to 199 | game |
| 0x037 to 0x03A | armour from race, class, conditions and items, signed | code; real |
| 0x03E, 0x03F | to-hit from conditions and from items, signed | code; real |
| 0x1C5 + 4n | resistance n, 1 to 16: base, item bonus, from spells, percent from conditions | code; real |
| 0x2D1 | natural weapon, an item record | code; real |
| 0x3ED to 0x3EF | racial power: spell (0 = none), `[?]`, strength | code; real |
| 0x3FE, 0x400 | starting age and highest age of the race, 2 bytes each | code |
| 0x410 | 4-byte Library number, see there | code; game |
| 0x3EC | portrait number (1 to 40; 42 to 81 are the portraits mod's) | notes |
| 0x3F7 | NPC number, 0 for a created character | real |
| 0x3F8 | spells left to learn, 2 bytes | notes |
| 0x3FC | former professions, 2 bytes, bit class - 1 | game |
| 0x402 | old age, 2 bytes | notes |
| 0x404, 0x408 | experience, experience needed for the next level, 4 bytes each | real |
| 0x414 | bonus points left; 0x418, 0x41A, 0x41C skill points left (martial, physical, mental); 2 bytes each | notes |
| 0x41E | text `GRIMOIRE 1.0` | real |

A character that dies loses flag bit 0 and the conditions 15, 16, 17, 19, 21, 22 and 24 (code). Its hitpoints are 0 or less
(0 and -18 of 19 seen). The game moves the dead to the end of the party. Being raised sets bit 0, zeroes the days dead, adds 1 to
the times raised and takes 10 points of Constitution, not below 10 (code; game: all but the days, which were 0). A recruited NPC keeps every edited field in the party through loading and saving: name, attribute,
hitpoints, skill, spell, experience. (game)

**Curing a condition** zeroes its current value and the word at +9 of its entry; no flag changes (code). Whenever any condition
changes, the game sums up what all of them do and stores it: armour at 0x039, to-hit at 0x03E, a percent at 0x197 + 4n for each
attribute and at 0x1C8 + 4n for each resistance n, 0 to 16. With no condition left all of these are 0. Loading a save doesn't do
this sum, so an editor that cures has to (code; game: five ailing characters healed that way were well after loading, and their
bytes were those of healthy ones). In the unfixed game the sum also goes astray into skill bytes, such as 0x20C `[?]`.

**Changing profession** in the game writes: the former profession's bit, the class, the category of every skill the new class has
by the *old* level, level 1, attributes 1 to 10 (down to the race's start values, then up to the class's minimums), 0x022 = 0, and
the experience needed for the next level plus the new class's first step. Experience, hitpoints, spells, crafts, points and worn
items stay. (code; game: the editor's result for a Thaumaturge turned Necromancer was the same record, but for the running timers.)
The unfixed game also changes Destiny, by mistake.

**Casting** asks only whether the spell is known, not for class, book, level or circle (code; game: a Bard cast a spell of
other books). Every spell uses the present class's casting skill: base and both bonuses, 0 to 200, and 0 if it isn't known.

Hitpoint, vitality and magic maxima are stored, so they can be edited (unlike in Underkeep).

## Library: `RPG100.LIB`, 108 812 bytes, in the game folder

| File offset | What | Evidence |
| --- | --- | --- |
| 0x00000 | 100 character records; an empty slot is all zero at the name | real |
| 0x1A770 | 4 bytes: the last character number given out | code; real |
| 0x1A774 | 4 bytes: how often a party was stored | code; real |
| 0x1A778 | 4 bytes `[?]`, 0 | |
| 0x1A77C + 50n | remembered party n, 0 to 7: 8 character numbers of 4 bytes, the count at 0x1A774 when it was stored (0 = never), then its name; the last name is cut short by the checksum | code; real |
| last 4 bytes | checksum: sum of all bytes before it | real |

The game refuses a file of another length (code) or with a wrong checksum: "Character Library Checksum Failed!", and the Library stays
shut (game). A place is taken when the character's number (record offset 0x410) isn't 0; the characters fill the first places without a
gap. A new one gets the next number. The number stays with the character in a game; an NPC has 0. Joining a party copies the record and sets
flag bit 1 (code). Creation leaves the load limit, not the weight, at 0x026 (code; real); the game works it out at loading.

## Names and rules: `BUNDLE-Z.RSF` and `Grimoire.exe`

Read by `pack.rs` (the container) and `rules.rs` (the tables). The editor never writes either file. In this section,
**real** = decoded from an installed game in s3, with the same result as the notes' own reader; **code** = the game's use
of the value was read in its program in s3; **notes** = what it means comes from the notes and wasn't rechecked.

### Keys

Four zero-ended texts in `Grimoire.exe`; the table of pointers to them is at address 0x6B5620 (image base 0x400000).
That address holds only for 3.0.0.0-R, so the editor checks the program's SHA-256 first, and shows numbers instead of
names for any other. What is encoded with key n has a length of n modulo 4; the key repeats from its first byte. (real)

### Container

| File offset | Size | What | Evidence |
| --- | --- | --- | --- |
| 0x00 | 0xB4 | header: 0xA6 = number of types, 0xA8 = number of entries, 2 bytes each | real |
| 0xB4 | 8 per type | types: name (6), first entry (2). Not needed to find an entry by name | real |
| after it | 0x1A per entry | entries: name (13, zero-ended), flags (1), size (4), file offset (4), then 4 bytes `[?]` | real |

Entry flag bit 4 clear: one block of data, XORed as a whole. Set: texts, laid out as below, where only the strings are
XORed, each on its own.

| Offset | Size | What | Evidence |
| --- | --- | --- | --- |
| 0x00 | 2 | length of the longest string | notes |
| 0x02, 0x06 | 4, 2 | number of strings, number of groups | real |
| 0x08 | 6 per string | length (2), offset from the start of the text (4) | real |
| after it | 8 per group | first string (4), number of strings (4) | real |
| after it | | the text | real |

A group's first string is its label, so a name's number is its place in the group. The names are in `MASTER.TXT` (real):

| Label | Names of | Numbers |
| --- | --- | --- |
| `@ITEMS` | items: `name,name while unidentified`. Natural weapons have one or three parts | 1 to 1023; 0 is "no item" |
| `@SPELLS` | spells; from 200 on none can be learned | 1 to 221 |
| `@SKILLS` | skills | 1 to 49 |
| `@RACES` | races | 1 to 14 |
| `@MONSTYPE` | classes, then monster types | 1 to 15 are classes |
| `@ATTRIBUTES`, `@CONDITIONS` | attributes, conditions | 1 to 11, 1 to 30 |
| `@ITEMTYPE`, `@ITEMCLASSES`, `@EQUIP` | item kinds, item classes, worn item slots | 1 to 7, 1 to 63, 1 to 10 (11 = two-handed) |
| `@GUI` | crafts 1 to 6 are its texts 152 to 155, 186 and 187 | |
| `@PAGES`, `@SPELLBOOK` | spell schools, spell books | 1 to 12, 1 to 5 |

In the tables below the values are real; the last column says how the meaning is known. Only what the editor uses is listed.

### Items: `RPGITEMS.DBS`, 1024 records of 0x72 bytes

| Offset | What | Meaning |
| --- | --- | --- |
| 0x00 | 2-byte flags: bit 2 two-handed, bit 9 stacks by quantity | notes |
| 0x02 | 2 bytes: bit race - 1 = this race may wear it; bit 14 = not for males | code |
| 0x04 | 2 bytes: bit class - 1 = this class may wear it | code |
| 0x06, 0x07 | kind, class. Kind is 0 for potions, keys and much else; class is 0 only for the 118 natural weapons | real |
| 0x09 | kind of bag, 0 = none | notes |
| 0x10, 0x13, 0x16 | attribute, resistance and skill it adds to (1 byte), then how much (2, 2 and 1 bytes) | code; real |
| 0x20 | 2-byte flags: bit 15 stacks by charges | notes; game |
| 0x25, 0x27 | armour and to-hit, 2 bytes each | code; real |
| 0x2B | damage: dice, sides | notes |
| 0x08 | skill used with it; 0 = none | notes |
| 0x0A | worn item slot, the same number as in the character record; 0 = can't be worn | code |
| 0x22 | 2-byte weight in tenths of a pound, for one | notes |
| 0x24 | curse level; above 0 the slot takes nothing else once the item is worn | notes; the slot check is code |
| 0x5B | spell taught by a spellbook; only items of class 34 have one | notes; 50 of the 54 have its name, spaces and hyphens aside, and 4 a variant of it |
| 0x65, 0x66 | fewest and most charges of a new copy | notes |

### Spells: `SPELLDAT.DBS`, 256 records of 16 bytes

| Offset | What | Meaning |
| --- | --- | --- |
| 0x02 to 0x06 | circle in each of the five spell books; 0 = not in it | code |
| 0x07 | spell points per level of power | notes |
| 0x08 | school; 0 = none, and the spell window doesn't list it | notes |
| 0x0A | low 4 bits: how easily it fizzles. 0 = never, also without the casting skill (game); 55 of the 146 spells with a school have more | code |
| 0x0C | 4-byte flags: bit 14 = can't be learned | code |

A class can choose a spell from the level "first spell level + circle - 1", with the lowest circle among its books. (code)

### Worn items

The game lets a character wear an item by race, class and sex, and if nothing cursed is in its place; it asks for nothing else (code).
Putting on copies the curse level to flag bits 20 to 22 of the copy, and then everything worn is added up again (code). `gear.rs` does the
same sum: on 23 real characters it gives every stored byte again (real).

### Races, classes, skills and experience: `GPC.DBS`

| Offset | What | Meaning |
| --- | --- | --- |
| 0x5F x race + 0x02 | 10 bytes: attributes 1 to 10 at the start; a level gained raises lower ones to these | notes |
| 0x5F x race + 0x00 | 2 bytes: natural armour | code; real |
| + 0x0C | 16 resistances of 2 bytes; a new character has them changed by the class percent below | code; real |
| + 0x2D, + 0x35 | names of 7 parts of the body, and the chance to be hit there | code; real |
| + 0x3C, + 0x3E | natural weapon (2 bytes), 15 class percents of 2 bytes | code; real |
| + 0x5C, + 0x5D | a resistance with a limit, and the limit (2 bytes) | code; real |
| 0x5F0 + 0xDB x class | the class's record, with the next six fields | code |
| + 0x75 | 10 bytes: minimums of attributes 1 to 10; 0 = none | notes |
| + 0x87 | spell books, bit book - 1 | code |
| + 0x88 | most spells chosen for one level | code |
| + 0x89 | casting skill. A warrior's isn't among the skills the class gets | notes |
| + 0x8A | first spell level | code |
| + 0xD9 | 2 bytes: classes it may change to, bit class - 1 | code |
| 0x13A0 + 0x78 x skill + 0x07 | category: 1 martial, 2 physical, 3 mental | notes |
| 0x13A0 + 0x78 x skill + 0x08 + class | level at which the class gets the skill; 0 = never. Checked at every level-up for unknown skills, so a forgotten one comes back | code |
| 0x13A0 + 0x78 x skill + 0x18 + class | training points for one more point of base; 0 = using the skill never raises it | code |
| 0x2B88 + 0x20 x class | 8 experience steps of 4 bytes | code |

Reaching level L adds one step to the experience needed for the next level: step number L - 2, counted from 0 and kept
within 0 to 7, plus 5 percent of it for each level above 9, rounded down. (code) A new character needs the first step.
(notes)

The racial powers of races 6 to 14 are in the first row of `SPELLGRP.DBS`: spell at race - 1, strength at 0x2F + race, a third number `[?]`
at 0x1F + race. (code; real)

### Portraits

`MP001.BMP` to `MP040.BMP` for men, `FP...` for women, `NP001` to `NP033` for recruited characters. Not Windows bitmaps: width and height
(70, 70; 2 bytes each), 5 bytes, then a byte per pixel, bottom row first. The colours are in `TRUERGB.PAL`, 256 of three 6-bit values. (real)
