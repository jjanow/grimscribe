# PLAN: grimoire-edit (index)

A character editor for Grimoire: Heralds of the Winged Exemplar (Steam app 650670, and the identical GOG build), made
the way [Underkeeper](https://github.com/jjanow/underkeeper) is: one self-contained Rust program with an egui window,
for Windows, Linux and macOS. **Short index: keep it under 5 KB.**

| File | What's in it | When to read it |
| --- | --- | --- |
| [docs/plan/backlog.md](docs/plan/backlog.md) | every open item in full: steps, done-when, risks | before starting one |
| [docs/plan/done.md](docs/plan/done.md) | finished items with evidence | when an item number comes up |
| [docs/format.md](docs/format.md) | the save, Library and character record layouts, with what is and isn't proven | before touching file code |
| [docs/decisions.md](docs/decisions.md) | standing rules and design choices | at session start |

Item numbers never change; new items take the next free number in their stage.

## Where we are

2026-12-21: repo set up, an empty window builds, plan written. The save layout is known well enough to start: header,
checksum, eight character records, party items and gold decode correctly on two real saves, and the Library's records
and checksum on one real file.

## Next, in order

**Stage 1, the file layer (no window needed)**
- 1.2 Save codec: open, verify, edit in place, write
- 1.6 Prove it in the game: an edited save loads and re-saves (before anything is built on top)
- 1.3 Find the game and its saves
- 1.4 Safe writing: backups, game-running check, changed-on-disk check
- 1.5 Read names and tables from the player's own game files

**Stage 2, first release (0.1.0)**
- 2.1 Window: save list, party, save, revert, backups, theme
- 2.2 Stats tab
- 2.3 Skills tab
- 2.4 Advanced tab
- 2.5 Self-update
- 2.6 Release 0.1.0

**Stage 3, magic and professions (0.2.0)**
- 3.1 Spells tab
- 3.2 Crafts and former professions
- 3.3 Change profession
- 3.4 Heal, cure and raise

**Stage 4, items (0.3.0)**
- 4.1 Party inventory
- 4.2 Requirements view
- 4.3 Worn equipment

**Stage 5, Library and the rest (0.4.0)**
- 5.1 Library characters (`RPG100.LIB`)
- 5.2 Portrait, race and sex
- 5.3 Copy a character between files

## Parked branches

None.

## Open questions for the user

- The program's name: "Grimoire Edit" is the working title. It must be final before 2.5, because the updater looks
  for exact download names.

## Last session

s1 (2026-12-21): repo set up like Underkeeper, layouts checked against real files, plan written.
