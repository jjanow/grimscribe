# Backlog

Every open item, in order. An item is done when its "Done when" holds; then it moves to done.md with the evidence.

## How the program is put together

One crate. The file layer knows nothing about the window, so it is fully testable without one.

| Module | Job | Starting point |
| --- | --- | --- |
| `save.rs` | a save as a verified byte buffer; checksum, length, container list | new (`docs/format.md`) |
| `record.rs` | typed get and set on one 0x43C character record; shared by saves and the Library | new |
| `library.rs` | `RPG100.LIB` | done |
| `pack.rs` | data pack reader, keys from the exe | grimoire-mods `gametext.rs` |
| `rules.rs` | items, spells, classes, races, skills, experience steps | new |
| `paths.rs` | find installs and saves | Underkeeper `paths.rs`, grimoire-mods `paths.rs` |
| `backup.rs` | backup, atomic write, process check | Underkeeper `save.rs`, `app.rs` |
| `session.rs` | one open save: unsaved changes, write, revert, restore | done |
| `edit.rs` | edits within the game's rules: limits, levels, skills | done |
| `fields.rs` | every decoded field as a list, for the Advanced tab | done |
| `update.rs` | self-update | done |
| `spells.rs`, `profession.rs`, `heal.rs` | the rules behind those tabs | done |
| `items.rs`, `gear.rs`, `race.rs`, `portraits.rs`, `transfer.rs` | inventory, worn items, race, pictures, copying | done |
| `document.rs` | an open file, save or Library | done |
| `app/` | the window, one file per tab | built |

## Stage 1: the file layer

Finished in s3; see done.md.

## Stages 2 to 5

Finished, with the release of 1.0.0; see done.md. Nothing is open.

## Later, only if asked for
- Editing bag contents or anything else that changes the file's length.
- World state: quests, map, NPC opinions.
- Translations.
