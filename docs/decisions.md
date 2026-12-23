# Decisions

Standing rules. Add one only when it changes how later work is done.

## Repo
- The program is called Grimscribe (s1); it was set up under the working name Grimoire Edit.
- One public repo, no private mirror (s1). Plan and format notes are tracked here. Agent files stay local. Research on
  the game's program code belongs to the grimoire-mods project; only what the editor needs to read files is restated here.
- Never commit game files, saves or anything extracted from them. Screenshots may show the game and its pictures (user, s7). Tests build their own small fixtures; tests on real
  files run only when an environment variable names a folder, and work on copies.

## Files
- **Edit in place.** A save stays one byte buffer; an edit writes only that field's bytes. Nothing is rebuilt from
  parsed structures, so unknown bytes and data left there by mods survive.
- **Never write what doesn't verify.** Wrong size or version text: the file doesn't open. Wrong checksum, length or
  structure: it opens read-only.
- Only the current game build (3.0.0.0-R) is supported.
- Every write makes a backup first, goes through a temporary file, and is refused while the game runs or when the
  file changed on disk since it was opened.

## Behaviour
- The game's own limits are the default limits in the normal tabs; the Advanced tab allows any value that fits.
- Prefer letting the game do its own work. Levels are gained by granting experience, so the game rolls hitpoints,
  skill points and spells itself; setting the level number directly is a separate, labelled choice.
- A field whose meaning or effect isn't proven is marked `[?]` in the docs and appears only in Advanced.
- The game has no highest level, so the level is limited only by what the file and the experience can hold.
- Tabs read the save and hand back changes; they never write to it while being drawn. The window is tested by clicking through
  it by accessibility names, so every widget needs one.
- Each stage ends with a check in the real game on a scratch copy, never on the user's own install or saves.

- Nothing the editor does may lose an item silently: what comes off goes to the party's items, or the edit is refused.
- Every button stays in reach in the smallest window, 900x560; long texts wrap in the last cell of their row.

## Releases
- After a release, download every file, unpack it, run the Linux one, and try the update with `GRIMSCRIBE_FAKE_VERSION=0.0.1`.
- Built and published from this PC with `release grimscribe vX.Y.Z` (`~/repos/local-release`; GitHub only builds the macOS app;
  user, 2026-12-23), after the user's go, with hand-written notes. Download names never change after
  the first release, because the updater looks for them.
