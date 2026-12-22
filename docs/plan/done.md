# Done

1.1 **Scaffold (s1, 2026-12-21).** Cargo project, empty egui window, license, ignore rules for game files, release
workflow and macOS bundle file adapted from Underkeeper (workflow parsed locally, never run). Build, clippy and format
check pass on Linux.

1.2 **Save codec (s2 and s3, 2026-12-21).** `src/save.rs`, `src/record.rs`. A
save is one verified buffer edited in place; a failed length, checksum or structure check opens it read-only. Names take 1
to 19 printable ASCII characters. Tests: identical round trip, every setter diffed over the whole file, damage,
truncation and random bytes. Real saves pass: the two
from s1, and eight the game wrote in s3, among them a filled chest, the mods' extra pages, a dead character, a dismissed
one and a dismissed NPC. The map-change list was right in all ten. Found there: the 4 bytes beside a worn item come before
it, not after (fixed), and a party can have empty places. Rerun: `GRIMOIRE_SAVES=<folder with copies> cargo test`, which also runs
`tests/file_layer.rs` (find, open, edit, write, restore together).

1.3 **Find the game and its saves (s2, 2026-12-21).** `src/paths.rs`, `src/paths/vdf.rs`. Tests run on made-up folder trees;
the real search finds the Flatpak Steam install with slots 1 and 5
(`cargo test -- --ignored --nocapture real_search`). Not proven: Windows and macOS code compiles but was never run;
VirtualStore redirection `[?]`; Heroic and macOS wrapper folders are their usual places. Lutris and registries inside
Wine bottles aren't read; those copies are picked by hand.

1.4 **Safe writing (s2, 2026-12-21).** `src/backup.rs`. Fingerprint, backup, temporary file, second check, rename, read back;
restore takes the same way. A failure simulated at each step before the rename leaves the save whole. Links are followed
and stay links; a file marked read-only is refused; an unreadable process list counts as "may be running" and refuses.
Tests also pass as a Windows build under Wine. Not proven: real Windows, macOS, and spotting the real game (moved to 1.6).
Steam Cloud: none on the one install checked (no cloud folder, and Steam's log finds no cloud setup for the game).

1.5 **Names and tables (s3, 2026-12-21).** `src/pack.rs`, `src/rules.rs`. Reads items, spells, skills, races, classes,
attributes, conditions and their rules from the player's own files; an unknown program or a missing pack gives numbers instead.
Counts: 1024 item records, 49 skills, 221 spells, 14 races, 15 classes. The whole dump matches a separate reader. In the
game: races, classes and item names agree with the screens, and a level 6 Templar's experience step (44789) is what the
game added. Meanings taken from notes only are marked so in format.md. Rerun: `GRIMOIRE_GAME=<game folder> cargo test`.

1.6 **Proved in the game (s3, 2026-12-21).** `examples/savetool.rs` (show, diff, set) does the edits through the crate's own
codec and safe writer. On a scratch copy under Proton, without mods that change behaviour: name, attribute, hitpoint maximum,
experience, skill and gold were edited, loaded and seen on the game's screens. A known spell, a party item and a worn item
were checked in the file the game wrote afterwards. All survived its save. Answers are in format.md, "What the game changes by itself". `game_state()` says `Running` for
the real game under Proton, and the writer refuses. Not proven: a game started by a Flatpak Steam. A stand-in program in that
sandbox does show its full command line to the outside, which is what the check reads.

2.1 **Window (s4, 2026-12-21).** `src/app.rs`, `src/app/saves.rs`, `style.rs`, `src/session.rs`. Saves with party and date on
the left, party across the top, Save, Revert and Backups at the bottom, dark, light or system theme. Opening another save, changing
folder, restoring and closing ask before dropping changes. A lost slot with backups is listed and says why it can't be restored.
Damaged saves are read-only in every tab. A save the game writes again is reloaded, or marked with a Reload button while
there are unsaved changes. Tests: `src/app/tests.rs` clicks through the window by its accessibility names,
without a display; screenshots at 1180x800 and 900x560 in both themes. A save edited by clicks in the release build loaded in the
game. The Flatpak check moved to 2.7.

2.2 **Stats tab (s4, 2026-12-21).** `src/app/stats.rs`, `src/edit.rs`. In the game: a level 5 character given experience for level 8
gained exactly three levels right after loading, with next level at 251626 as worked out beforehand. "Set the level number only"
moves the threshold by the steps in between, and lowers the experience only if the game would level up again at once.

2.3 **Skills tab (s4, 2026-12-21).** `src/app/skills.rs`. In the game: with Assaying forgotten, a character failed to identify an
item; with it added at 90, the same character identified the same item, and the game's own save then had a training point for it. An
added Lockpicking showed on the sheet at 50 and survived three level-ups and a save. "Points only" marks skills the class can't train.

2.4 **Advanced tab (s4, 2026-12-21).** `src/fields.rs`, `src/app/advanced.rs`. 939 fields with offsets and a search; a value that
doesn't fit is refused with a message. Tests hold every field against the typed accessors, and check that fields and the
undecoded bytes together make up the whole record.

2.5 **Self-update (s4, 2026-12-21).** `src/update.rs`, `src/app/updates.rs`. The checksum is the `digest` GitHub's own API gives for
each file, so the workflow uploads none. Downloads from outside this repository's releases are refused. Tested against a local
stand-in server: an old version sees a release, refuses a damaged download, installs a good one. `ureq` is held at 3.5.1 in
`Cargo.lock`: 3.6.0 brings in a C and assembly library that complicates the Windows and macOS builds.

2.7 **A game started by a Flatpak Steam (s5, 2026-12-21).** The real game was started inside the Steam Flatpak through its container
runtime and Proton, the way Steam does it, on a scratch copy and a private display. `game_state()` said `Running` and the
window showed that the game runs. Steam itself wasn't part of it. No code change was needed.

3.1 **Spells tab (s5, 2026-12-21).** `src/spells.rs`, `src/app/spells.rs`. In the game: a Bard given Cure Light Wounds, which is in
none of her books, found it in the spell window and healed herself. Eldritch opened for the character with flag bit 22 and
stayed shut for one without; the tab has a switch for it. A character without the casting skill healed at full strength, so the
warning names only the spells that can fizzle. Not tried: that those always fizzle then (code only).

3.2 **Crafts and former professions (s5, 2026-12-21).** `src/app/profession.rs`. In the game, on a square marked as a forge in memory: FORGE and
SHARPEN were live for a character given the crafts and dead for one without. Seen in grimoire-mods' workshop screen, which goes by the game's own
rule. POISON and ENCHANT need other benches and weren't tried. A character changed to
Metalsmith got FORGE and SHARPEN from the next level-up by itself. That HEARTH helps with merging is from the notes.

3.3 **Change profession (s5, 2026-12-21).** `src/profession.rs`. The preview is a comparison of the record before and after, and applying it
writes just those fields. "As the game does it": the game changed a Thaumaturge to a Necromancer, and the editor's change of the same
save gave the same record, but for the timers that had run on (with grimoire-mods' Destiny fix on). "Just change it" has no counterpart
in the game: a level 5 character changed to Metalsmith got the threshold a real level 5 Metalsmith in that party has. After either
way, experience at the threshold gave exactly one level. Rerun: `savetool profession`.

3.4 **Heal, cure and raise (s5, 2026-12-21).** `src/heal.rs`, `src/app/health.rs`. In the game: a poisoned character died in a fight and was raised
by the game's own spell; the editor's revive sets the same fields, but gives full hitpoints and leaves out the price (Constitution, times
raised). A party with poison, disease, curse, lycanthropy and paralysis, saved by the game with their effects, was healed, loaded and
well. The vampire and beast form flags are the clock's, not a cure's, so they stay (code). Not tried: somebody dead for 7 days, an
ailment cleared while a spell or an overload lasts, a cure in beast form, a cursed item worn. Rerun: `savetool heal`.

4.1 **Party inventory (s6 and s7, 2026-12-22).** `src/items.rs`, `src/app/inventory.rs`. In the game: added potion, arrows and swords showed on
the bar and survived a save, and the potion was used. An added stack of 3 darts merged with the game's own 24 to 27 (by grimoire-mods'
AUTO-STACK), and a merchant paid the 55 gold he offered for an added sword (5165 to 5220).

4.2 **Requirements view (s6, 2026-12-22).** No one-click fix: the game asks only for race, profession and sex, so the lists show who can wear
an item, and what keeps the others when the pointer is on it.

4.3 **Worn equipment (s6 and s7, 2026-12-22).** `src/gear.rs`, `src/app/equipment.rs`. The game's own take-off and put-on of a sword gave the
same record as the editor's, but for running timers, ids and a leftover combat order (0x37D to 0x3A1, flag bit 6). A cursed blade (item
177) put on by the editor stayed on when taken off by right-click on grimoire-mods' equipment page, where an uncursed ring came off. It
and a two-handed fork sent the shields to the party's items; after loading, a fight and the game's own save, the worn places of the fork's
bearer were byte for byte the same. The game's armour and load were the editor's.

5.1 **Library characters (s6, 2026-12-22).** `src/library.rs`, `src/document.rs`. An edited Library opens in the game, its remembered party
loads, and a new game starts with the edits. The game refuses a wrong checksum.

5.2 **Portrait, race and sex (s6 and s7, 2026-12-22).** `src/race.rs`, `src/portraits.rs`, `src/app/looks.rs`. A changed race, sex and portrait
load and survive a save. A Feyfolk changed to a Drake got USE POWER in a fight and breathed fire. Setting a character's own race again
changes nothing on real files, but for a stray byte the unfixed game leaves at 0x20C, which it clears. The picture grid was looked at,
also with a picture of the portraits mod.

5.3 **Copy a character between files (s6 and s7, 2026-12-22).** `src/transfer.rs`, the bar above the tabs. In the game: Library to save, save to
Library with a new game, and save to save into the empty eighth place; the game's own save then had the same name, race, level,
experience, attributes, skills, spells and worn items. A review found that replacing somebody destroyed what they wore. Now it goes to the
party's items, or the copy is refused if they don't fit.

**Window (s7, 2026-12-22).** All tabs were looked at in 1180x800 and 900x560 in both themes. Found and fixed: the last tabs and the buttons of
long rows were out of reach. A test holds them inside the smallest window.

2.6 **First release, 1.0.0 (s7, 2026-12-22).** Tag `v1.0.0`; CI built all three systems the first time. The trial run was started and then
skipped (user). All downloads were checked. Found: the Linux archive held the program without its execute permission, because the
artifact steps drop it. The same program was packed again and the file replaced within minutes, before any download; the workflow now
sets the permission. The downloaded Linux build runs, and as a fake 0.0.1 it found 1.0.0, installed it and restarted. Right after a file is
replaced, GitHub's public answer can still give the old checksum: the updater refuses then, and works a little later. Windows and macOS
builds have never been run on real machines.
