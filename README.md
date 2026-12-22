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

![The Stats tab](docs/screenshots/stats.png)

Contents: [Download](#download) · [How to use](#how-to-use) · [The tabs](#the-tabs) · [Library and copying](#the-library-and-copying-characters)
· [Backups](#backups) · [Updates](#updates) · [Problems](#if-something-goes-wrong) · [Building](#building-from-source)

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

**Revert** drops everything you haven't saved yet. The box at the top right chooses the dark, light or system theme.

## The tabs

Numbers can be dragged or typed. The normal tabs keep to the game's own limits; Advanced takes anything that fits.

### Stats

Name, age, attributes, hitpoints, spirit, vitality and magic with their maximums, points left to spend, and the party's gold.

- *Give experience for level N* sets the experience. The game then raises the levels one after another as soon as you load the
  save: it rolls hitpoints, vitality and magic and gives attributes, points, skills, crafts and spells, as if they had been earned.
- *Set the level number only* changes the number and nothing else.
- Attributes are shown without the bonus from worn items, which stands beside them.
- The maximums of hitpoints, vitality and magic don't follow an attribute you raise here. Set them yourself.

### Skills

Change a skill, add one the character doesn't know, forget one, or raise all known skills to a number at once. If a character
forgets a skill that belongs to their class, it comes back with the next level-up.

### Spells

![The Spells tab](docs/screenshots/spells.png)

Open a school and tick a spell to learn it, or clear it to forget it. *Learn all of …* teaches a school up to the character's
circle. A character casts every spell they know, whatever their class. Many spells can fizzle without the class's own casting
skill, and the tab says when it is missing.

### Profession

Crafts, professions held before, and a change of profession in one of two ways:

- **As the game does it:** back at level 1, with attributes lowered to where the race and the new profession start.
- **Just change it:** level and attributes stay.

Every change is listed before you make it. Recruited characters can't change profession, as in the game's own menu.

### Health

Fill the bars, clear ailments one by one or all at once, and revive the dead, for one character or for everybody. Reviving here is
free. In the game, being raised costs 10 points of Constitution.

### Equipment

![The Equipment tab](docs/screenshots/equipment.png)

*Put on…* or *Change…* offers what fits the place, first from the party's items, then new ones. The game asks only for race,
profession and sex, so only what the character may wear can be put on.

- What comes off goes to the party's items. A two-handed weapon also takes the other hand's item off.
- A cursed item sticks in the game. Here it can be taken off, but it sticks again when somebody puts it on.

### Inventory

![The Inventory tab](docs/screenshots/inventory.png)

The party's 100 slots: change quantities and charges, identify, remove, and add new items by a part of their name. *Can wear it*
names who may wear a thing; hold the pointer over it to see what keeps the others.

- Items a quest needs are locked. *Unlock quest items* frees them, but a quest whose item is gone can't be finished.
- What is inside bags is shown, but can't be changed. Take it out in the game first.

### Appearance

![The Appearance tab](docs/screenshots/appearance.png)

Portrait, race and sex. A new race brings its resistances, natural armour, ages and racial power, listed before you change it;
attributes stay as they are. Pictures from the portraits mod of [grimoire-mods](https://github.com/jjanow/grimoire-mods) are
offered too. Recruited characters keep their race, sex and face.

### Advanced

Every decoded number of the character record, with a search. The game may not cope with every value, so try it in a spare slot.

## The Library and copying characters

![Copying a character](docs/screenshots/copy.png)

The **Library** on the left holds the characters you start new games with. They are edited like those of a save, except that the
Library has no party items: what you take off there is gone.

To copy a character, click **Copy character**, open another save or the Library, and choose **Add … here** or **Replace … with …**.

- *With worn items* takes the equipment along, except for items a quest needs.
- What a replaced party member was wearing goes to the party's items, so there must be free slots for it.
- A copy in the Library is healed and keeps its level.
- Recruited characters can't be copied or replaced: they belong to the story of one game.
- A party has eight places, the Library 100.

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

## If something goes wrong

| What you see | What to do |
|---|---|
| *Grimoire wasn't found* | Use **Choose folder…** and pick the folder with `Grimoire.exe`. |
| *Grimoire is running* | Close the game; saving works again right after. |
| *Damaged, read only* | The save fails a check. **Backups** can put an older one back. |
| Numbers instead of names | The game isn't version 3.0.0.0-R, or its files couldn't be read. |
| A save doesn't behave in the game | Put the last backup back, and please [open an issue](https://github.com/jjanow/grimscribe/issues). |

Tried on Linux, with edited saves played in the game under Proton. The Windows and macOS versions are built from the same code but
haven't been tried on real machines yet.

## Building from source

Requires [Rust](https://rustup.rs) (stable).

```sh
cargo build --release
./target/release/grimscribe
```

The layout of the files is described in [docs/format.md](docs/format.md), and the plan is in [PLAN.md](PLAN.md).

It works on the same saves as the [grimoire-mods](https://github.com/jjanow/grimoire-mods) loader and mods, but needs neither.

## Disclaimer

This is a fan-made tool, not affiliated with or endorsed by the developer of Grimoire.
