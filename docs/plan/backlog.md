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
| `update.rs` | self-update | Underkeeper `update.rs` |
| `app/` | the window, one file per tab | Underkeeper `app.rs`, split up |

## Stage 1: the file layer

**1.2 Save codec: the last check.** The code is finished (done.md 1.2). Open only because the two real saves here don't
cover every case.
- Done when: the `GRIMOIRE_SAVES` tests pass on real saves with filled bags, the mods' extra pages, a dead character and a
  dismissed one. Make those saves in the game during 1.6. A recruited NPC is already covered.
- Risk: the map-change encoding fits only two saves so far. If it is wrong, a good save opens read-only; it can't be damaged.

**1.6 Prove it in the game.** Comes next, because its answers can change the tabs. A small test program
does the edits; no window is needed.
- While the game runs there, `backup::game_state()` must say `Running`: so far it was only tried on a stand-in process.
  Try it with a Flatpak Steam too, whose processes run in a sandbox.
- On a scratch copy of the game with its own Wine prefix and private display: change one of each field kind (name,
  attribute, hitpoint maximum, experience, skill, gold), load the save, compare the character sheet, save again in the
  game, reopen and compare.
- Answer here: does the game recompute item bonuses, armour and load when it loads? Do maxima change after an attribute
  edit? Does experience past the threshold trigger the level-ups? Does gold match the game's screen? How long may a name
  be, and which characters? Does the game load a file with a wrong checksum or length? Which unknown header bytes change
  on a re-save? What does a recruited NPC keep?
- Done when: every field shows as edited and survives the game's own re-save. Results go into docs/format.md.

**1.5 Names and tables.** Read-only access to the player's data pack.
- Port the pack reader; decode the text groups for items, spells, skills, races, classes, attributes and conditions.
- Rules needed later: class minimums, class-change mask, skill category and unlock level, experience steps, race
  minimums, spell school and circle, item class, weight, charges, slot and restrictions.
- An unknown `Grimoire.exe` (by hash) or missing pack turns names off and shows numbers; editing basics still works.
- Done when: counts match (1024 items, 49 skills) and spot checks agree with the names in the game.

## Stage 2: first release

**2.1 Window.** Underkeeper's layout: saves on the left (slot, comment, party name, date, characters), the
party across the top, tabs in the middle, status and Save / Revert / Backups at the bottom. Dark, light or system
theme. Unsaved changes ask before being dropped. Recruited NPCs are labelled.
- From 1.4: nothing prunes backups, and a write that fails after its backup leaves that backup behind. A slot whose file
  is gone still lists its backups, but they can't be restored, because the editor never creates a slot: say so.
- Done when: open, edit, save, revert and switching saves work on fixture files, checked by screenshots on a private
  display.

**2.2 Stats tab.** Name, attributes (10 to 100), current and maximum hitpoints, vitality and magic (maximum up to 999),
spirit, age, points left to spend, party gold.
- Levels: "Give experience for level N" fills in the experience and explains that the game performs the level-ups when
  the party next moves. "Set the level number only" sits behind it with a warning, and also sets the next threshold.
- Show the item bonus beside the base value, so a changed base isn't mistaken for the total.
- Done when: limits hold, and a character given experience for three levels gains them in the game.

**2.3 Skills tab.** Every skill with its base (0 to 100), bonus and category; add an unknown skill (sets the category
from the game's table); forget one; "raise all known to N". Mark skills the class can't train.
- Done when: an added skill shows on the game's character sheet and can be used.

**2.4 Advanced tab.** Every decoded field of the record as a number, with its offset, plus conditions and flags.
Undecoded bytes are shown as hex, read-only.
- Done when: every documented field is reachable and out-of-range input is refused.

**2.5 Self-update.** In the first release, so nobody is stranded on an old version. Port Underkeeper's updater:
GitHub's latest release, checksum required, swap in place, off while there are unsaved changes, can be turned off.
- Done when: its tests pass and a fake old version sees a release.

**2.6 Release 0.1.0.** README for players (download, use, backups, where saves are), hand-written notes in
`docs/release-notes/vX.Y.Z.md` (the workflow publishes that file), workflow checked locally. The user approves the tag. After CI: download all three files, run the Linux one, test the update path
with a fake old version. Mac is untested unless someone volunteers; say so in the notes.

## Stage 3: magic and professions

**3.1 Spells tab.** Known spells by school and circle, with search; add, remove, "learn all of this school up to
the character's circle". Warn, don't block, when the class can't cast it. Skip unused spell ids.
- Done when: a learned spell appears in the game's spell window and casts.

**3.2 Crafts and former professions.** Six craft boxes and the list of professions held.
- Done when: a granted craft enables its workshop button.

**3.3 Change profession.** Two choices, each with a preview of every change before it is applied:
- "As the game does it": the class-change list and minimums, level 1, attributes lowered to the race's
  and raised to the new class's minimums, new skills, former profession recorded, next threshold raised. Destiny is
  left alone (the game's own handling of it is a bug that grimoire-mods fixes).
- "Just change it": keep level and attributes, raise only what the class needs, add its skills.
- Not offered for recruited NPCs unless a test shows it is safe `[?]`.
- Done when: both are compared field by field with the game's own result.

**3.4 Heal, cure and raise.** Fill the four bars, clear ailments, revive the dead, for one character or all.
- Reviving must set the same fields the game sets (alive flag, days dead, hitpoints). Lycanthropy and vampire
  weakness also have flag bits, so check those before clearing.
- Done when: a dead and a poisoned character come back healthy in the game with nothing left over.

## Stage 4: items

**4.1 Party inventory.** The 100 slots as a searchable list: add, remove, change quantity and charges, identify. Show
bag contents read-only.
- Quest-critical items are locked by default: adding or removing one can break a quest.
- Limits per item from its definition. Slots only; the length of the file never changes.
- Done when: added items show up in the game, stack, can be used and sold, and survive the game's re-save.

**4.2 Requirements view.** Underkeeper's gear view: which items a character can use, what is missing, and one click to
meet it. First find out what Grimoire restricts by (class, race, sex, attributes); drop the item if there is too little
to show.

**4.3 Worn equipment.** Only if 1.6 shows the game recomputes bonuses on load, or once those derived fields are
known and can be recomputed exactly. Otherwise players add to the inventory and equip in the game.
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

## Later, only if asked for
- Editing bag contents or anything else that changes the file's length.
- World state: quests, map, NPC opinions.
- Translations.
