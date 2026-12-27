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

In the fast tier the frontend checks use the library of the debug build, which the Rust tests have compiled already; the release
library in `frontend/bin/` comes back at the end. The merge tier checks the library with the profile that is shipped. The sound
check (74 s in real time) runs in the fast tier only when `frontend/assets/audio`, `frontend/assets/music`, `audio.gd`, `music.gd`,
`audio_checks.gd` or the scripts that make the sounds differ from main, and always in the merge tier.

## A run of its own

A run belongs to its worktree. It is a copy of the script in a process session of its own
(`data/logs/gate/checks-of-<worktree>`), so it goes on when the shell that started it ends or is killed, and a merge that changes the
script does not reach it. A second run in the same worktree is refused.

```sh
scripts/gate.sh status   # stages so far, of the last run when none is going on
scripts/gate.sh stop     # ends the run of this worktree with everything it started, and nothing else
```

Never use `pkill` or `killall` with the name of a script or program (`gate.sh`, `check.sh`, `cargo`, `godot`, `save_check`): it ends the
runs of the other worktrees too. A stage that somebody ended this way says "ended by a signal from outside" and counts as failed.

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
`sim/upstream-gpu/tests/`, which pass without a comparison on a machine without a graphics adapter, and the bound on the suspended
sediment of a campaign (`sim/upstream-godot/src/actions/sediment_tests.rs`), which passes without a test when there is no Austria package.

Tests of determinism, saves, the water balance, licences, the language and published reference values stay in the default run.

## Save identity

`scripts/gate.sh identity` plays three campaigns with `save_check compare`, saves each and lets a new process continue
(`docs/modules/save.md`):

| Campaign | Seasons before and after the save | What it is there for |
|---|---|---|
| `ybbs-greimpersdorf` from 1950 | 560 and 30 | a long game: works, laws, research, the climate far into the projection |
| `austria` from 1950 | 12 and 4 | the country with its record years |
| `austria` from 2023 | 22 and 6 | the years in which the economic model acts on the game, from spring 2028, with the transport links |

The resumed run must equal the uninterrupted one, and both must equal the runs of main byte by byte. Main is the merge base of the
branch with `main`; its program and its runs are made once for all worktrees ("The cache of main" below).

The third campaign starts in 2023 because the game takes no later start than the last year of the record. The save lies before the
autumn of 2028, which has the first closures of transport links with this seed. `save_check` counts what the simulated economy did after
the save, and the gate fails unless it had two winters, a summer, a closed link and a loss above zero. When a change
of the weather or of the draws leaves the campaign without a closure, choose other seasons in `identity()` of `scripts/gate.sh`.

| Option of `merge` and `identity` | What it adds or changes |
|---|---|
| `--changed-results` | a difference from main is a note, not a failure. The Austria campaign from 2023 must then differ from main |
| `--economy off` | Austria from 2023 with the economic model refused (`UPSTREAM_ECONOMY=off`) must equal that of main |
| `--with FILE:KEY=VALUE,...` | Austria from 2023 with these values in a copy of `regions/`, e.g. `--with austria/market:enabled=true,common/economy2:chains.enabled=true`: resumed equals uninterrupted. Can be given several times, one campaign each |
| `--with-elections FILE:KEY=VALUE,...` | as `--with`, for switches that act only on elections, e.g. `--with-elections austria/voters:coupling.elections=true`. The other campaigns keep the office whatever an election says (`UPSTREAM_DEV_KEEP_OFFICE`), so such a switch does nothing in them. These campaigns can lose it, and the defaults are played once more in the same way for the comparison |
| `--start YEAR`, `--seasons N` | one more Austria campaign against main, and the two options above on it. Default: from 2023, 28 seasons; the last 6 come after the save. Example: `--seasons 32` ends in winter 2030/31 |

`--start` takes the years of the record of the package (1950 to 2023); the script refuses others at once. The simulated economy begins
in spring 2028, so 16 seasons from 2023 meet nothing of it, and 28 are the least with two winters.

### The cache of main

`~/.cache/upstream-gate/v2` (`UPSTREAM_GATE_CACHE`) holds the program and the campaigns of main for all worktrees. The summary of a gate
says for each "kept", "made" or "played", and how long it waited for another gate; `scripts/gate.sh status` lists the builds.

| Entry | Made again when one of these differs |
|---|---|
| Program and regions | sources of the commit of main, compiler, linker, C library, `RUSTFLAGS` and `CARGO_*`, the settings of cargo |
| Campaign | the program, names and contents of the files of the package (without its `cache/`), start, seasons, variables such as `UPSTREAM_ECONOMY=off` |

- The sources are the names, modes and contents of all files of the commit except `docs/` and the `*.md` files of the top folder.
  Commits of main that differ in these alone share one entry, and `status` lists the commits that each entry has served. Everything else
  counts, also `frontend/`, `pipeline/`, `scripts/` and a `*.md` file further down, although the campaigns read none of them. A merge of
  such a branch therefore still builds main again.
- Leaving `docs/` out is safe: the build gets only the files of the key, so a program that needed another one would not build, and
  `save_check` opens nothing but the package, the regions and its flood records. The checks that do read `docs/` (the index of the
  validation log, the table of the danger panel) run in the worktree of the branch at every gate and are never kept.
- Gates of branches with the older `scripts/gate.sh`, which names an entry by its commit, work in the same folder: neither reuses the
  entries of the other, and both list and remove them by the same rules.
- File times do not count, contents do: a copy of a package gives the same key, a new export with other contents does not. The seed
  is part of the program. `--with` has no campaign of main.
- An entry is made in `tmp/` and moved into place when it is complete; its checksums are compared at every use, and a damaged one is
  made again. When the package changes during a run, the run fails and nothing is kept.
- Two gates that need the same build or campaign make it once: the second waits. A build in use is not removed.
- Variables `UPSTREAM_*` of the calling shell do not reach the campaigns.
- After each run what was not used for 7 days goes, then the longest unused beyond 12 builds or 8 GB (`UPSTREAM_GATE_CACHE_GB`), the
  cargo folder included.

`scripts/gate.sh warm`, run in main after a merge, builds the head of main and plays its three campaigns, with `--economy off`,
`--start` or `--seasons` those too. Without it the first gate on the new main does the same and the others wait for it. It uses the
package of the worktree it runs in. A branch with a package of its own content needs its own runs of main all the same.

What the results prove:

- `--changed-results` turns the comparison with main off. It does not prove that a result changed only where it was meant to, or that
  the new result is right. When a campaign that reaches the simulated economy equals main all the same, the gate fails: the claim is
  wrong, or the change does not take part (no tables in the package, a switch that is off). A campaign that does not reach these years says
  so in a note. A branch that changes nothing in Austria after 2023 goes without the flag; if the Ybbs or the record years differ then,
  that failure is the change, and the report of the branch has to say so.
- `--with` fails when the switches change nothing against the defaults. It does not compare with main.

## What the gate does not cover

- **Models without tables in the package.** The hourly electricity balance and the outages read the folder `energy` of the package, and
  the Austria package of 2026-12-25 has none. They have their unit tests, but no campaign of the gate plays with them, and
  `--with austria/power_balance:enabled=true,austria/outage:enabled=true` fails as a switch without an effect. The packages of the Ybbs
  have no tables of the economic model.
- **Models that are switched off** (`regions/austria/*.toml`), unless `--with` names them.
- **Previews.** The preview of a work is checked on the synthetic basin (`actions/trial_tests.rs`) and on `ybbs-opponitz`
  (`preview_checks.gd`), that it runs and leaves the save as it was. Nobody compares its figures with main or with a played campaign on
  the country.
- **Views.** The frontend checks load the views on `ybbs-opponitz` without a window and read their texts and the size of their boxes. The
  economic windows run on invented tables. Only the borders and the continent are checked on the country package too. No check looks at a
  picture. A change of a view needs a look at a screenshot (`frontend/README.md`).
- **The release and its licence key.** Every tier builds without the feature `licence-required`, as a checkout does, so no check needs a
  key. The gate runs the tests of the key and the step `licence` of `frontend/check.sh`. The library that asks for a key is built only by
  `scripts/release.sh` and played by `scripts/release_test.sh`, without a key and with one; run both after a change of the licence, the
  start of the game or the loading (`docs/modules/licence.md`, section 5).
- **Right results.** Equal to main means unchanged, not right. That is what `docs/validation/` is for.
- **Later years and other runs.** Austria is not played beyond the winter of 2029/30, and only seed 1 and the standard campaign are
  played, no scenario and no sandbox. The frame rate, the memory and the time of a season are not measured.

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
| `frontend/check.sh fast` with its build, after an edit | 171 s | 34 s |
| build of the library, cold / after an edit | 251 s / 127 to 160 s | the same; nothing to build after an edit in `tests.rs` or `*_tests.rs` |
| save identity, nothing to build, runs of main and flood record kept | 235 s (Ybbs and one Austria campaign, with the build) | 248 s, with the campaign from 2023 |
| save identity, new commit of main and changed library | the same for every branch | 977 s: two builds, the runs of main and of the branch, two flood records |

The campaigns alone, with the flood record kept (3 threads, load 9 to 16): Ybbs 35 s (34 s of processor time), Austria from 1950 81 s
(93 s), Austria from 2023 129 s (157 s).

In processor time the same tests fall from 380 s to 158 s (the optimised simulation crate, at the same or a higher load), and the
default run without the slow tier takes 107 s.

By `GATE_THREADS` (threads of the tests and campaigns, frontend steps at a time), without anything to compile and with main in
the cache. The run with 1 thread met the higher load, 25 to 48 against 10 to 28:

| Stage | 3 threads | 1 thread |
|---|---|---|
| tests | 22 to 47 s | 107 s |
| slow tier | 28 to 43 s | 85 s |
| frontend, every step | 96 to 124 s | 338 s |
| identity | 248 s | not measured with the campaign from 2023; about 400 s without it |
| all of the merge tier | 431 s | not measured; about 16 minutes without the campaign from 2023 |

The whole merge tier took 1406 s right after a merge of a new main (load about 20), 977 s of it the identity.
With main kept by `warm` or by another gate it took 1138 s after a merge that changed the library, 386 s of it the identity, and 561 s
with nothing to compile (2026-12-26, load 13 to 19; the slow tier had grown to 191 to 208 s by then).
With the short flood record of the sediment test the slow tier takes 41 to 54 s (2026-12-27, load 8 to 15).

Add for compiling after an edit about 2 minutes for the library and the tests, and about 130 s for the flood record of the Austria
package when the sources of the library changed. When nobody has played this commit of main with this package yet, main is built and
played too, with its own flood record; a new export of the package counts as a new package. Each option of the identity costs one
campaign from 2023 more, and `--economy off`, `--start` and `--seasons` one of main the first time.
`CARGO_BUILD_JOBS` (4) sets the compiler alone. Beside a long campaign take `GATE_THREADS=1`; the result is the same.

What decides the time:

- The simulation crate is optimised in debug builds (`Cargo.toml`, `opt-level = 1`). The other crates are not: a rebuild after an
  edit in `upstream-game` would take seven times the processor time.
- A new test program costs a link of about 300 MB. Put tests into the crate or into an existing file in `tests/`; a program
  in `src/bin` without tests gets `test = false`.
- `frontend/build.sh` builds the library optimised, without the incremental cache, which takes longer than all the tests. It is
  needed after every change to `upstream-sim`, `upstream-game`, `upstream-godot`, `upstream-language` or `upstream-licence`, because the game compares
  a fingerprint of their sources. Files named `tests.rs` or `*_tests.rs` do not count, so tests in a file of their own cost
  no build of the library; tests inside a source file do.
- The packages hold a fingerprint of the files of their exporters, their tests included (`sim/upstream-godot/build.rs`). An edit in the tests
  of `population_path.rs`, `water.rs`, `export.rs`, `geology.rs`, `package_manifest.rs`, `climate_export.rs`, `landscape_export.rs`,
  `sites_export.rs` or `upstream-sim/src/emissions_data.rs` makes every package stale.
- A build folder holds about 6 GB after the tests and clippy, half of it the incremental cache, and about 2 GB more for the
  optimised build. To free space delete `target/debug/incremental`: the next build took 55 s. After `cargo clean` it takes
  about 200 s and the library again 250 to 340 s.
- Read region tables once per test program (`data::test_config`), and play only the seasons that the assertion needs.

## Checks that failed without a change in the code

- `audio` (`audio_checks.gd`): 2 of 14 runs beside other steps failed with "thunder: louder than the bed and quieter than the
  music". The meter of the master bus shows only the last mix of about 12 ms, and the check read it every 0.1 s: a splash in the
  recording of the river was met or missed by chance. Corrected: the check takes every sample of a given length of sound and compares
  the mean level. 14 of 14 runs side by side during a compilation passed, with levels equal to 0.1 dB.
- `language` (`language_checks.gd`): "the labels did not change back to de". The note "This map has no tables of the economy"
  goes after 4 s by the clock, and in some runs that fell into the 0.2 s in which the check compares the labels. Corrected: the
  check closes the note first, and a failure now names the labels that differ.
- `analysis` (a measure below 500 ms) and `preview` (a frame below 400 ms) hold limits in real time. Both passed 16 of 16 runs
  side by side.
