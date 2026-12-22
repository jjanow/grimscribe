# Backlog

Every open item, in order. An item is done when its "Done when" holds; then it moves to done.md with the evidence.

## How the program is put together

One crate. The file layer knows nothing about the window, so it is fully testable without one.

| Module | Job | Starting point |
| --- | --- | --- |
| `save.rs` | a save as a verified byte buffer; checksum, length, container list | new (`docs/format.md`) |
| `record.rs` | typed get and set on one 0x43C character record; shared by saves and the Library | new |
| `library.rs` | `RPG100.LIB` | built |
| `pack.rs` | data pack reader, keys from the exe | grimoire-mods `gametext.rs` |
| `rules.rs` | items, spells, classes, races, skills, experience steps | new |
| `paths.rs` | find installs and saves | Underkeeper `paths.rs`, grimoire-mods `paths.rs` |
| `backup.rs` | backup, atomic write, process check | Underkeeper `save.rs`, `app.rs` |
| `session.rs` | one open save: unsaved changes, write, revert, restore | done |
| `edit.rs` | edits within the game's rules: limits, levels, skills | done |
| `fields.rs` | every decoded field as a list, for the Advanced tab | done |
| `update.rs` | self-update | done |
| `spells.rs`, `profession.rs`, `heal.rs` | the rules behind those tabs | done |
| `items.rs`, `gear.rs`, `race.rs`, `portraits.rs`, `transfer.rs` | inventory, worn items, race, pictures, copying | built, see Stages 4 and 5 |
| `document.rs` | an open file, save or Library | built |
| `app/` | the window, one file per tab | built |

## Stage 1: the file layer

Finished in s3; see done.md.

## Stages 2 and 3

Finished, but for the release (2.6), which comes last; see done.md.

## Stages 4 and 5: built in s6, checks left

All of it is written and has tests. What s6 saw in the game is listed with each item; an item moves to done.md when what is
left has been looked at.

**4.1 Party inventory.** `src/items.rs`, `src/app/inventory.rs`. Seen: added potion, arrows and swords show on the bar with their
numbers, the potion was used (12 to 11 charges), all survived the game's save.
- Left: sell an added item, and stack one with the game's own. Rig: `rigstart.sh N menu selftest.shop_npc=4`, load the
  save, Ctrl + click an action icon.

**4.2 Requirements view.** Decided: no one-click. The game asks only for race, profession and sex, so the lists show who can wear an
item, and what keeps the others when the pointer is on it. Nothing left but to look at it.

**4.3 Worn equipment.** `src/gear.rs`, `src/app/equipment.rs`. Seen: the game's own take-off and put-on of a sword gave the same
record as the editor's, but for running timers, ids and a leftover combat order (0x37D to 0x3A1, flag bit 6).
- Left: a cursed item put on by the editor sticks in the game (weapons 17 and 177 are cursed), a two-handed one beside a shield.

**5.1 Library characters.** `src/library.rs`, `src/document.rs`. Seen: an edited Library opens, its remembered party loads, and a new game
starts with the edits. The game refuses a wrong checksum.
- Left: nothing but moving it to done.md.

**5.2 Portrait, race and sex.** `src/race.rs`, `src/portraits.rs`, `src/app/looks.rs`. Seen: a changed race, sex and portrait load and
survive a save. On 21 real characters, changing to their own race changes nothing.
- Left: use a new racial power once; look at the picture grid, also with pictures of the portraits mod.

**5.3 Copy a character between files.** `src/transfer.rs`, the bar above the tabs. Seen: Library to save (over a party member) and save to
Library, then a new game with the level 5 copy.
- Left: save to save, and adding to a party with an empty place.

**For all of them**
- Look at the three new tabs and the copy bar at 1180x800 and 900x560 in both themes; there are nine tabs in one row now.
- A second opinion on the whole change. Then README and release notes, and 2.6.

## Last: the release

**2.6 First release.** Waits until every stage is done (user, s5); no CI run before that, trial runs included. Prepared in s4 as 0.1.0: version number, README, notes in `docs/release-notes/v0.1.0.md`, workflow checked with
actionlint, Linux build and package steps run by hand, Windows and macOS code compiled as a check only.
- Before it: bring README and release notes up to date, and choose the version number.
- First a manual run of the workflow, once the user agrees: its Windows and macOS jobs have never run, and a tag whose build
  fails would have to be deleted again. A manual run publishes nothing.
- The tag: the user agreed in s6 to a release at the end of Stages 4 and 5 if no problems turn up.
- After CI: download all three files, run the Linux one, test the update path with a fake old version
  (`GRIMSCRIBE_FAKE_VERSION=0.0.1`). Mac is untested unless someone volunteers; the notes say so.

## Later, only if asked for
- Editing bag contents or anything else that changes the file's length.
- World state: quests, map, NPC opinions.
- Translations.
