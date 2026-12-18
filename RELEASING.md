# Releasing Reroll

Saved projects store the seed and settings, not the notes. A project only sounds the same later
if the generator that made it never changes.

## During 0.x development

- The generator (`src/generator/v1.rs`) is **unfrozen** and may change at any time. Any seed may
  give a different melody after an update.
- Builds shared with friends are **dev builds**. Tell them, in the message and the file name
  (e.g. `Reroll-0.1.0-dev.clap`), that melodies can change, and that they should export the
  MIDI of anything they want to keep: drag the part to a MIDI track or render it as MIDI.
- Every project saves the hidden `gen_version` parameter (currently 1), so 1.0 needs no
  migration.
- Keep the genre and scale ids (`"rawstyle"`, `"auto"`, ...) stable. Rename the display names
  freely, but changing an id breaks saved projects.

## Dev build checklist

1. `cargo test --release --lib`
2. `cargo xtask bundle reroll --release` (close REAPER first, or the VST3 copy fails)
3. Listen in REAPER, then send it marked as a dev build.

## First public release (1.0): freeze the generator

1. **Tests pass:** `cargo test --release --lib`
2. **Freeze v1.** Add an `output_is_frozen` test to `src/generator/v1.rs`:
   - Cover every genre, every scale including Auto, keys `[0, 5, 11]`, 4 and 8 bars, density
     `[0.0, 0.25, 0.5, 0.75, 1.0]` and repeat `[0.0, 0.5, 1.0]`.
   - Hash every field of every note (`start`, `len`, `pitch`, `velocity`, `slide`) with FNV-1a.
   - Run it once to read the hash, put the hash into the `assert_eq!`, run it again, and commit
     as "Freeze generator v1".
3. **Bundle:** `cargo xtask bundle reroll --release`
4. **Listen** to every genre in REAPER.
5. **Version and tag:** set `version = "1.0.0"` in `Cargo.toml`, commit, then
   `git tag v1.0.0 && git push origin main --tags`.

From then on, every build that leaves the PC keeps its generator's output frozen.

## Changing the generator after 1.0

Any change to a frozen generator's output, even a bug fix, creates a new version:

1. Copy `src/generator/v1.rs` to `v2.rs`, add `mod v2;`, and in `generate()` in
   `src/generator.rs` send `version 1` to `v1` and everything else to `v2`.
2. Delete `output_is_frozen` from the copy until v2 is released, then freeze it the same way.
3. Raise `LATEST_VERSION` to 2, so new instances get v2 and saved projects keep 1. The
   parameter's range stays 1–`MAX_GENERATOR_VERSION` and never changes.
4. Make the change in `v2.rs` only. `v1.rs` and its hash stay as they are.
5. If a parameter or enum changes shape, migrate old states in `Plugin::filter_state` in
   `src/lib.rs` and add a test for it.
