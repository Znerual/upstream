# Testing: which checks run when

One script runs the checks: `scripts/gate.sh`. It prints the seconds and the result of each stage and keeps the logs in
`data/logs/gate/`. (`docs/verification.md` is about constants and licences, not about these checks.)

| Tier | When | Command | What runs |
|---|---|---|---|
| single | after an edit | `cargo test -p upstream-game economy2` (crate and a part of the name) | the tests of the module |
| fast | while working on a change | `scripts/gate.sh fast` | format, clippy, all Rust tests without the slow tier; the pipeline checks, `frontend/check.sh fast` and the slow tier only when `pipeline/`, `frontend/` or `sim/upstream-gpu/` differs from main |
| merge | before a merge into main, with main merged into the branch | `scripts/gate.sh merge` | format, clippy, all Rust tests, the slow tier, the pipeline checks, every step of `frontend/check.sh`, the save identity against main |
| by hand | when its subject changes | see "Tests that need a package" | the ignored tests that need an exported package |

A change is ready for main only after the merge tier. The rules of `AGENTS.md` stand beside the tiers: a commit that touches `sim/`
or `frontend/` needs `frontend/check.sh` without a failure. The fast tier alone does not build the library of the game unless
`frontend/` differs, so it does not see a fault between the scripts and a changed Rust interface.

## The slow tier

A test belongs to the slow tier when it takes more than about 4 s alone and guards a part that few changes touch. It is marked
in the source:

```rust
#[test]
#[ignore = "slow tier"]
fn land_phase_on_the_gpu_matches_the_cpu() {
```

`cargo test` skips it. `scripts/gate.sh` finds the marks, runs exactly those tests and fails when fewer ran than are marked.
By hand: `cargo test -p upstream-gpu --tests -- --ignored`. Today: seven comparisons of the GPU with the CPU in
`sim/upstream-gpu/tests/`. They pass without a comparison on a machine without a graphics adapter.

Tests of determinism, saves, the water balance, licences, the language and published reference values stay in the default run.

## Save identity

`scripts/gate.sh identity` plays a campaign with `save_check compare` on `ybbs-greimpersdorf` (560 and 30 seasons) and on `austria`
(12 and 4 seasons), saves it and lets a new process continue (`docs/modules/save.md`). The resumed run must equal the
uninterrupted one, and both must equal the runs of main byte by byte. Main is the merge base of the branch with `main`; its
program and its runs are made once per commit and package and kept in `~/.cache/upstream-gate` (`UPSTREAM_GATE_CACHE`) for all
worktrees, the last five commits. A branch that is meant to change results uses `--changed-results`: the difference from main is
then a note, and a resumed run that differs from the uninterrupted one still fails.

The script compares the defaults of the branch with those of main. A branch with a switch that is off by default has to check the
state with the switch on itself.

## Tests that need a package

36 tests are ignored for another reason: 33 read an exported package (`UPSTREAM_DATA` or fixed ones) and play up to a whole
campaign, three are printouts. Many print figures for `docs/validation/` instead of asserting. No tier runs them:

```sh
UPSTREAM_DATA=$PWD/data/export/ybbs-opponitz cargo test --release -p upstream-godot <name> -- --ignored --nocapture
```

## Times

`scripts/test-times.sh` lists the seconds of every Rust test, slowest first, and `frontend/check.sh` those of every step. Measured on
2026-12-25 on the shared machine (16 cores, load 15 to 40, 3 test threads, 4 compiler jobs):

| Stage | Before | Now |
|---|---|---|
| clippy, cold / after an edit in `upstream-game` | 86 s / 32 s | 57 s / 11 s (lower load, no change of the stage) |
| build of the tests, cold / after an edit | 211 s / 41 to 81 s | 190 s / 20 s |
| run of the tests in the default run | 210 to 222 s | 44 to 47 s |
| slow tier | in the default run | 28 to 30 s |
| `frontend/check.sh` without its build | 261 s | 93 to 117 s |
| build of the library, cold / after an edit | 251 s / 133 to 160 s | unchanged |
| save identity, branch | 235 s | 225 s (104 s when the library has not changed since the last run) |
| save identity, main | built and played by every branch | once per commit of main: 200 to 250 s for the build and 235 s for the runs |

In processor time the same tests fall from 380 s to 158 s (the optimised simulation crate, at the same or a higher load), and the
default run without the slow tier takes 107 s.

What decides the time:

- The simulation crate is optimised in debug builds (`Cargo.toml`, `opt-level = 1`). The other crates are not: a rebuild after an
  edit in `upstream-game` would take seven times the processor time.
- A new test program costs a link of about 300 MB. Put tests into the crate or into an existing file in `tests/`; a program
  in `src/bin` without tests gets `test = false`.
- `frontend/build.sh` builds the library optimised, without the incremental cache, which takes longer than all the tests. It is
  needed after every change to `upstream-sim`, `upstream-game` or `upstream-godot`, also in their tests, because the game
  compares a fingerprint of all their sources.
- The packages hold a fingerprint of the files of their exporters, their tests included (`sim/upstream-godot/build.rs`). An edit in the tests
  of `population_path.rs`, `water.rs`, `export.rs`, `geology.rs`, `package_manifest.rs`, `climate_export.rs`, `landscape_export.rs`,
  `sites_export.rs` or `upstream-sim/src/emissions_data.rs` makes every package stale.
- A build folder holds about 6 GB after the tests and clippy, half of it the incremental cache, and about 2 GB more for the
  optimised build. To free space delete `target/debug/incremental`: the next build took 55 s. After `cargo clean` it takes
  about 200 s and the library again 250 to 340 s.
- Read region tables once per test program (`data::test_config`), and play only the seasons that the assertion needs.

## Checks that failed without a change in the code

- `audio` (`audio_checks.gd`): 2 of 14 runs beside other steps failed with "thunder: louder than the bed and quieter than the
  music", neither of the two that ran alone. The level of the river alone is the highest peak of 1.5 s; on a busy machine the window
  meets a louder place of the recording (-25.4 dB instead of -37.7 dB). `frontend/check.sh` repeats the step alone and counts that result.
- `language` (`language_checks.gd`): "the labels did not change back to de". The note "This map has no tables of the economy"
  goes after 4 s by the clock, and in some runs that fell into the 0.2 s in which the check compares the labels. Corrected: the
  check closes the note first, and a failure now names the labels that differ.
- `analysis` (a measure below 500 ms) and `preview` (a frame below 400 ms) hold limits in real time. Both passed 16 of 16 runs
  side by side.
