# Done

1.1 **Scaffold (s1, 2026-12-21).** Cargo project, empty egui window, license, ignore rules for game files, release
workflow and macOS bundle file adapted from Underkeeper (workflow parsed locally, never run). Build, clippy and format
check pass on Linux.

1.2 **Save codec, code only (s2, 2026-12-21; its last check is still in the backlog).** `src/save.rs`, `src/record.rs`. A
save is one verified buffer edited in place; a failed length, checksum or structure check opens it read-only. Names take 1
to 19 printable ASCII characters. Tests: identical round trip, every setter diffed over the whole file, damage,
truncation and random bytes. Real saves 001 and 005 pass (one recruited NPC each). Fixtures only: filled bags, mod
pages, a dead and a dismissed character. Rerun: `GRIMOIRE_SAVES=<folder with copies> cargo test`, which also runs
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
