# PLAN: grimscribe (index)

A character editor for Grimoire: Heralds of the Winged Exemplar (Steam app 650670, and the identical GOG build), made
the way [Underkeeper](https://github.com/jjanow/underkeeper) is: one self-contained Rust program with an egui window,
for Windows, Linux and macOS. **Short index: keep it under 5 KB.**

| File | What's in it | When to read it |
| --- | --- | --- |
| [docs/plan/backlog.md](docs/plan/backlog.md) | every open item in full: steps, done-when, risks | before starting one |
| [docs/plan/done.md](docs/plan/done.md) | finished items with evidence | when an item number comes up |
| [docs/plan/sessions.md](docs/plan/sessions.md) | older session notes | rarely |
| [docs/format.md](docs/format.md) | the save, Library and character record layouts, with what is and isn't proven | before touching file code |
| [docs/decisions.md](docs/decisions.md) | standing rules and design choices | at session start |

Item numbers never change; new items take the next free number in their stage.

## Where we are

2026-12-21: Stage 2 is built and version 0.1.0 is ready to release. The window lists the saves, edits stats, levels, skills and
every decoded field, saves with a backup, restores, and updates itself. Edits made in it were loaded and used in the game. Nothing
is published yet: that needs the user's go.

## Next, in order

**Stage 2, first release (0.1.0)**
- 2.6 Release 0.1.0: prepared; waits for the user's go, then the checks on the published files
- 2.7 A game started by a Flatpak Steam is noticed as running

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

- 2.6: may the release workflow get a manual trial run (it publishes nothing; its Windows and macOS jobs have never run), and if
  that passes, may 0.1.0 be tagged?

## Last session

s4 (2026-12-21): 2.1 to 2.5 finished and 2.6 prepared. In the game, experience for three levels gave exactly three, and an added
skill worked where the character had failed without it. The game has no highest level. Next: the go for 2.6, then 3.1.
