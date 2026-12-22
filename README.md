# Grimoire Edit

A character editor for **Grimoire: Heralds of the Winged Exemplar** save files, for Windows, Linux and macOS.

**Status: in development.** There is nothing to download yet. [PLAN.md](PLAN.md) shows what is being built and in
which order.

## What it will do

- Edit each character in a saved game: name, attributes, level and experience, hitpoints, magic, vitality, skills,
  spells, crafts and points left to spend, plus the party's gold and items.
- Edit characters in the game's Library before they set out.
- Find the Steam and GOG versions of the game, and their saves, by itself.
- Back up the file on every save, refuse to save while the game is running, and never write to a file it doesn't
  fully understand.
- Read item, spell and skill names from your own installation. No game files are included here.

It works on the same saves as the [grimoire-mods](https://github.com/jjanow/grimoire-mods) loader and mods, but needs
neither.

## Building from source

Requires [Rust](https://rustup.rs) (stable).

```sh
cargo build --release
./target/release/grimoire-edit
```

## Disclaimer

This is a fan-made tool, not affiliated with or endorsed by the developer of Grimoire.
