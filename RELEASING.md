# Releasing Reroll

A "release" is any build that leaves this PC: a demo for a friend, a beta, a public download.
Saved projects store the seed and settings, not the notes, so a project only sounds the same
later if the generator that made it never changes.

## The rule

Once a build leaves the PC, the generator version it uses (`LATEST_VERSION` in
`src/generator.rs`) is frozen. Any later change to its output, even a bug fix, goes into a new
version instead.

## Checklist

1. **Tests pass**
   `cargo test --release --lib`

2. **Freeze the current generator.** Skip this if `src/generator/vN.rs` already has an
   `output_is_frozen` test.
   - Add `output_is_frozen` to `vN.rs`, copying the one in `src/generator/v1.rs`.
   - Have it cover every genre, every scale including Auto, keys `[0, 5, 11]`, 4 and 8 bars,
     density `[0.0, 0.25, 0.5, 0.75, 1.0]` and repeat `[0.0, 0.5, 1.0]`.
   - Hash every field of every note: `start`, `len`, `pitch`, `velocity` and `slide`.
   - Run it once to read the hash, put the hash into the `assert_eq!`, run it again, and commit
     as "Freeze generator vN".

3. **Bundle**
   `cargo xtask bundle reroll --release` (close REAPER first, or the VST3 copy fails)

4. **Listen.** Load `target/bundled/Reroll.clap` or `Reroll.vst3` in REAPER, try every genre, and
   check that a project saved with an older build still plays the same melody.

5. **Version and tag.** Bump `version` in `Cargo.toml`, commit, then
   `git tag vX.Y.Z && git push origin main --tags`.

6. **Send the build** and note which generator version it uses.

## Changing a frozen generator

1. Copy `src/generator/vN.rs` to `vN+1.rs`, add `mod vN+1;` and route `version N+1` to it in
   `generate()` in `src/generator.rs`.
2. Delete `output_is_frozen` from the copy, because the new version is not released yet.
3. Raise `LATEST_VERSION` to `N+1`. The hidden `gen_version` parameter's range follows it, so
   new instances get `N+1` and saved projects keep `N`.
4. Make the change in `vN+1.rs` only. `vN.rs` and its hash stay as they are.
5. If a parameter or enum changes shape, migrate old states in `filter_state` in `src/lib.rs`
   and add a test like `old_projects_keep_generator_v1_and_their_choices`.
