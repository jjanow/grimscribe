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

2026-12-21: Stages 2 and 3 are built: saves, stats, levels, skills, spells, crafts, professions, health, every decoded field, backups
and self-update. Edits from every tab were tried in the game; done.md says what wasn't. Nothing is published: the first release comes when every
stage is done, and no CI runs before that.

## Next, in order

**Stage 4, items**
- 4.1 Party inventory
- 4.2 Requirements view
- 4.3 Worn equipment

**Stage 5, Library and the rest**
- 5.1 Library characters (`RPG100.LIB`)
- 5.2 Portrait, race and sex
- 5.3 Copy a character between files

**Last**
- 2.6 First release: prepared; after everything above, a trial run of the workflow, then the tag, each with the user's go

## Parked branches

None.

## Open questions for the user

None.

## Last session

s5 (2026-12-21): 2.7 and all of Stage 3 finished. The editor's class change gave the same record as the game's own, and its
revive sets the fields the game's does. The release now waits for Stages 4 and 5 (user). Next: 4.1.
