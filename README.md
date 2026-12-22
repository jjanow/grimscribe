# Grimscribe

A character editor for **Grimoire: Heralds of the Winged Exemplar** save files.

- One self-contained program for **Windows, Linux and macOS**. Nothing to install.
- Works with the **Steam and GOG** versions of the game (3.0.0.0-R) and finds them, and your saves, by itself.
- **Stats:** name, age, attributes, hitpoints, spirit, vitality, magic, points left to spend, party gold.
- **Levels:** give a character the experience for the level you want. The game does the level-ups itself.
- **Skills:** change, add, forget, or raise all known ones at once.
- **Spells:** the known spells by school and circle, with a search. Learn or forget single ones, or a whole school up to the
  character's circle.
- **Profession:** crafts, professions held before, and a change of profession: as the game does it, back at level 1, or keeping
  level and attributes. Every change is shown before it is made.
- **Health:** fill the bars, clear ailments, revive the dead, for one character or the whole party.
- **Equipment:** take worn items off, put on others from the party's items or new ones. Only what the character may wear is offered.
- **Inventory:** add, remove and identify the party's items, change quantities and charges, and see who can wear what. Items a quest
  needs are locked at first.
- **Appearance:** portrait, race and sex.
- **Library:** edit the characters you start new games with, and copy characters between saves and the Library.
- **Advanced:** every decoded number of the character record.
- **A backup on every save**, and it refuses to save while the game is running.
- Reads names and rules from your own copy of the game. No game files are included here.

There is no release yet: see [PLAN.md](PLAN.md).

## Download

Get the file for your system from the [Releases](https://github.com/jjanow/grimscribe/releases) page:

| System | File | How to run |
|---|---|---|
| Windows | `Grimscribe-windows-x64.exe` | Double-click. If SmartScreen complains, choose *More info*, then *Run anyway*. |
| Linux, Steam Deck | `grimscribe-linux-x64.tar.gz` | Extract, then run `./grimscribe`. |
| macOS (Intel and Apple Silicon) | `Grimscribe-macos-universal.zip` | Unzip, move the app to Applications, then right-click it and choose *Open* the first time (it isn't notarized). |

## How to use

1. **Close the game.** Grimscribe won't save while it runs.
2. Open Grimscribe and pick a save on the left. If the game wasn't found, use **Choose folder…** and pick the folder with
   `Grimoire.exe` in it.
3. Pick a character at the top and change what you like.
4. Click **Save changes**, start the game and load that save.

Saves are the files `001.SVG` to `012.SVG` in the game's own folder, one for each slot. Grimscribe changes only the values you
edit, and leaves everything else in the file as it was. It never creates a save in an empty slot.

### Levels

*Give experience for level N* sets the experience. The game then raises the levels one after another as soon as you load the save:
it rolls hitpoints, vitality and magic and gives attributes, points, skills, crafts and spells, as if they had been earned.

*Set the level number only* changes the number and nothing else.

### Good to know

- Attributes are shown without the bonus from worn items, which stands beside them.
- The maximums of hitpoints, vitality and magic don't follow an attribute you raise here. Set them yourself.
- If a character forgets a skill that belongs to their class, it comes back with the next level-up.
- A character casts every spell they know, whatever their class. Many spells can fizzle without the class's own casting skill, and
  the Spells tab says when it is missing.
- Reviving here is free. In the game, being raised costs 10 points of Constitution.
- Recruited characters can't change profession, as in the game's own menu.
- A save that is damaged, or was changed in a way Grimscribe doesn't understand, opens for reading only.

## Backups

Every save makes a backup of the old file first. **Backups** at the bottom lists those of the open save and puts one back; what it
replaces becomes a backup too. Grimscribe never deletes any. They are in:

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%\grimscribe\backups` |
| Linux | `~/.local/share/grimscribe/backups` |
| macOS | `~/Library/Application Support/grimscribe/backups` |

A backup can only go back into a slot that still has a save. If you deleted it, save in that slot in the game first.

## Updates

Grimscribe asks GitHub for the latest release when it starts, and offers to install a newer one. The download is checked against the
SHA-256 checksum GitHub gives for it, and nothing changes if that doesn't match. The version button at the top right checks by hand
and turns the check at the start off.

Updating needs write access to the folder the program is in.

## Building from source

Requires [Rust](https://rustup.rs) (stable).

```sh
cargo build --release
./target/release/grimscribe
```

It works on the same saves as the [grimoire-mods](https://github.com/jjanow/grimoire-mods) loader and mods, but needs neither.

## Disclaimer

This is a fan-made tool, not affiliated with or endorsed by the developer of Grimoire.
