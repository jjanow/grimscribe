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
