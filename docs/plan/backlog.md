# Backlog

Every open item, in order. An item is done when its "Done when" holds; then it moves to done.md with the evidence.

## How the program is put together

One crate. The file layer knows nothing about the window, so it is fully testable without one.

| Module | Job | Starting point |
| --- | --- | --- |
| `save.rs` | a save as a verified byte buffer; checksum, length, container list | new (`docs/format.md`) |
| `record.rs` | typed get and set on one 0x43C character record; shared by saves and the Library | new |
| `library.rs` | `RPG100.LIB` | new |
| `pack.rs` | data pack reader, keys from the exe | grimoire-mods `gametext.rs` |
| `rules.rs` | items, spells, classes, races, skills, experience steps | new |
| `paths.rs` | find installs and saves | Underkeeper `paths.rs`, grimoire-mods `paths.rs` |
| `backup.rs` | backup, atomic write, process check | Underkeeper `save.rs`, `app.rs` |
| `session.rs` | one open save: unsaved changes, write, revert, restore | done |
| `edit.rs` | edits within the game's rules: limits, levels, skills | done |
| `fields.rs` | every decoded field as a list, for the Advanced tab | done |
| `update.rs` | self-update | done |
| `spells.rs`, `profession.rs`, `heal.rs` | the rules behind those tabs | done |
| `app/` | the window, one file per tab | done for Stages 2 and 3 |

## Stage 1: the file layer

Finished in s3; see done.md.

## Stages 2 and 3

Finished, but for the release (2.6), which comes last; see done.md.

## Stage 4: items

**4.1 Party inventory.** The 100 slots as a searchable list: add, remove, change quantity and charges, identify. Show
bag contents read-only.
- Quest-critical items are locked by default: adding or removing one can break a quest.
- Limits per item from its definition. Slots only; the length of the file never changes.
- Done when: added items show up in the game, stack, can be used and sold, and survive the game's re-save.

**4.2 Requirements view.** Underkeeper's gear view: which items a character can use, what is missing, and one click to
meet it. First find out what Grimoire restricts by (class, race, sex, attributes); drop the item if there is too little
to show.

**4.3 Worn equipment.** The game works out bonuses, armour, resistances and weight again when it loads (1.6), so the
editor only sets the item. Still to check: cursed and two-handed items, and items the character may not wear.
- Done when: equip and unequip give the same record as doing it in the game.

## Stage 5: Library and the rest

**5.1 Library characters.** Open `RPG100.LIB` beside the saves, with the same tabs minus party gold and items.
- First: decode the 12 numbers before the party names, and test whether the game checks the checksum.
- Done when: an edited Library character starts a new game with the edits.

**5.2 Portrait, race and sex.** Portrait picker drawn from the player's own files, including the portraits mod's
numbers. Race sets resistances and natural armour at creation, so changing it needs those recomputed or a warning.

**5.3 Copy a character between files.** Save to Library, Library to save, save to save. Needs the rules for the id at
the start of the record (dismissed characters in the save hold full records too, so ids must not clash with theirs), and
for what equipment travels along. NPCs can't be copied.

## Last: the release

**2.6 First release.** Waits until every stage is done (user, s5); no CI run before that, trial runs included. Prepared in s4 as 0.1.0: version number, README, notes in `docs/release-notes/v0.1.0.md`, workflow checked with
actionlint, Linux build and package steps run by hand, Windows and macOS code compiled as a check only.
- Before it: bring README and release notes up to date, and choose the version number.
- First a manual run of the workflow, once the user agrees: its Windows and macOS jobs have never run, and a tag whose build
  fails would have to be deleted again. A manual run publishes nothing.
- Then the user approves the tag.
- After CI: download all three files, run the Linux one, test the update path with a fake old version
  (`GRIMSCRIBE_FAKE_VERSION=0.0.1`). Mac is untested unless someone volunteers; the notes say so.

## Later, only if asked for
- Editing bag contents or anything else that changes the file's length.
- World state: quests, map, NPC opinions.
- Translations.
