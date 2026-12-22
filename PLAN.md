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

2026-12-21: the file layer finds the game, opens and checks a save, edits it in place and writes it safely with a backup.
It passes on copies of two real saves, but no edited save has been loaded in the game yet. The window is still empty.

## Next, in order

**Stage 1, the file layer (no window needed)**
- 1.6 Prove it in the game: an edited save loads and re-saves (before anything is built on top)
- 1.2 Save codec: code done; still to check on real saves with filled bags, mod pages, a dead and a dismissed character
  (make them during 1.6)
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

None.

## Last session

s2 (2026-12-21): 1.2, 1.3 and 1.4 built in parallel, merged and reviewed. 1.3 and 1.4 are done; 1.2 waits only for real
saves of the rarer kinds. Field widths and signs in docs/format.md settled from the game's code. Next: 1.6.
