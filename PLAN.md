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

2026-12-22: Stages 2 and 3 are done. Stages 4 and 5 are built and tested, and the main cases were seen in the game; a few checks are
left for most items (backlog.md lists them). Nothing is published: the first release comes when every stage is done, and no CI runs
before that.

## Next, in order

**Finish Stages 4 and 5: the checks left**
- 4.1 Party inventory: sell and stack an added item
- 4.3 Worn equipment: a cursed item, a two-handed one
- 5.2 Portrait, race and sex: a racial power, the picture grid
- 5.3 Copy a character between files: save to save, adding to an open place
- 4.2 Requirements view and 5.1 Library characters: only to be closed
- For all: look at the new tabs in both sizes and themes, second opinion

**Last**
- 2.6 First release: README and notes, a trial run of the workflow, then the tag. The user agreed to it (s6) if no problems turn up

## Parked branches

None.

## Open questions for the user

None.

## Last session

s6 (2026-12-22): Stages 4 and 5 built. The editor's put-on and take-off gave the same record as the game's. The Library's numbers are
decoded, and the game does check its checksum. A new game started with an edited and a copied character. Stopped by the user before
the last checks. Next: those checks.
