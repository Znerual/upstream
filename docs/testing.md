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

## Features without a test on unseen data

`regions/common/feature_classes.toml` lists every feature that the game shows from a record (class B) or draws from an untested range (class C), and the older
rules that rest on fewer than five cases (kind E) or failed a test (kind F; `docs/design/feature-classes.md`, section 15). Three checks hold it:

- `feature_classes.rs` (Rust, default run): a feature of class C that acts has at least five cases, else it is shown only; kinds E and F are refused for every name outside a closed list; every feature has its mark
  in the views it names, or names the branch that brings it; no script marks a feature that the table does not name; page and validation entry exist.
- `class_mark_checks.gd` (step `class_marks` of `frontend/check.sh`, both tiers): word, tooltip with range and number of cases or with the reason, and note of every feature, in English and German.
- `validation_index.py --check`: an entry of class C has its sections and does not call itself passed, validated or verified.

A feature that acts without a test and has no row in the table is found by none of them: that is a matter of review.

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
branch with `main`; its campaigns and those of the branch are played once for all worktrees ("The store of campaigns" below).

The third campaign starts in 2023 because the game takes no later start than the last year of the record. The save lies before the
autumn of 2028, which has the first closures of transport links with this seed. `save_check` counts what the simulated economy did after
the save, and the gate fails unless it had two winters, a summer, a closed link and a loss above zero. When a change
of the weather or of the draws leaves the campaign without a closure, choose other seasons in `identity()` of `scripts/gate.sh`.

| Option of `merge` and `identity` | What it adds or changes |
|---|---|
| `--changed-results` | a difference from main is a note, not a failure. The Austria campaign from 2023 must then differ from main. A package that main cannot read is not compared (below) |
| `--economy off` | Austria from 2023 with the economic model refused (`UPSTREAM_ECONOMY=off`) must equal that of main |
| `--with FILE:KEY=VALUE,...` | Austria from 2023 with these values in a copy of `regions/`, e.g. `--with austria/market:enabled=true,common/economy2:chains.enabled=true`: resumed equals uninterrupted. Can be given several times, one campaign each |
| `--with-elections FILE:KEY=VALUE,...` | as `--with`, for switches that act only on elections, e.g. `--with-elections austria/voters:coupling.elections=true`. The other campaigns keep the office whatever an election says (`UPSTREAM_DEV_KEEP_OFFICE`), so such a switch does nothing in them. These campaigns can lose it, and the defaults are played once more in the same way for the comparison |
| `--start YEAR`, `--seasons N` | one more Austria campaign against main, and the two options above on it. Default: from 2023, 28 seasons; the last 6 come after the save. Example: `--seasons 32` ends in winter 2030/31 |

`--start` takes the years of the record of the package (1950 to 2023); the script refuses others at once. The simulated economy begins
in spring 2028, so 16 seasons from 2023 meet nothing of it, and 28 are the least with two winters.

### The store of campaigns

`~/.cache/upstream-gate/v3` (`UPSTREAM_GATE_CACHE`) keeps every campaign that a gate or `scripts/campaign_cache.sh` has played, of main and of
the branches, for all worktrees. A run is named by the contents of all that decides its result. Whoever asks for a run with the same key gets
its files; nobody plays it a second time. The code is in `scripts/campaign_store.sh`, its tests in `scripts/campaign_store_test.sh`.

| Part of the key | What it covers |
|---|---|
| Program | names, modes and contents of `Cargo.toml`, `Cargo.lock`, `.cargo/`, `regions/` and `sim/`, without the files that only tests and other examples compile; compiler, linker, C library, processor, `RUSTFLAGS` and `CARGO_*`, the settings of cargo |
| Package | the name of its folder, names and contents of its files without its `cache/` |
| Region tables | names and contents of the folder that the run reads (`--with` and `--regions` play with a changed copy) |
| Arguments and variables | start, seasons, strategy, seed; every `UPSTREAM_*` variable that reaches the run |

Therefore the gate plays nothing again after a failed stage, after a commit that changes only documents, tests, `frontend/`, `pipeline/` or
`scripts/`, or after a merge of main that brought only such changes. After a merge into main that gives main the sources of the checked branch,
`gate.sh warm` finds the campaigns of the branch and plays nothing. A branch with the sources of main is compared with the same run, and the
log says so.

Why a hit is the same as a rerun:

- **Nothing else goes into the program.** A program of a commit is built from an archive with exactly the files of the key, so one that needed
  another file would not build. A program of a worktree is built there and kept only when the list of files that cargo has read (dep-info) names
  none outside the key and no source changed during the build. Cargo compares file times and misses a file that came back with an old time
  (`mv`, `cp -p`), so such a file gets the time of now before the build.
- **Nothing else reaches the run.** It starts with an empty environment and gets the variables of the key. Only `save_check` and `modes_run` are
  admitted; the test looks at every file they open (`strace`): the package, the tables, the flood record, the save, the system.
- **Not in the key, because the result does not depend on it:** the number of threads (tested), file times, and the flood record, which the
  program checks by a key of its own.
- **A doubt is a miss.** A link among the sources, a file outside the key or a source edited during the build: the campaign is played and not
  kept. A failed run is not kept, nor one during which the package or the tables changed. Checksums are compared at every use, and a damaged entry
  is played again.
- **Clock readings** (`[load 5 s, play 988 s]`, the column `turn_ms`) are those of the run that was played. They are the only bytes in which two
  runs with the same key differ. Do not measure speed with a stored run.

Two processes that need the same run play it once: the second waits. After each gate the store drops what was not used for 7 days, then the
longest unused beyond 1000 runs, 24 programs or 8 GB (`UPSTREAM_GATE_CACHE_DAYS`, `_RUNS`, `_PROGRAMS`, `_GB`; the folder of cargo counts); never
an entry in use. `scripts/gate.sh status` lists the store. `scripts/campaign_cache.sh prune` applies the limits and `clear` empties it; do not
delete files in it by hand while a gate runs.

`scripts/gate.sh warm`, run in main after a merge, plays the three campaigns of the head of main, with `--economy off`, `--start` or `--seasons`
those too, as far as the gate of the branch has not. It uses the package of the worktree it runs in. A package of other contents needs its own runs.

Gates of branches with the script of before 2026-12-28 use the folder `v2` beside it. Neither reads or removes the entries of the other. When no
branch with the older script is left, delete `~/.cache/upstream-gate/v2`.

### Campaigns outside the gate

```sh
scripts/campaign_cache.sh set six --out data/logs/after            # Austria to 2100, passive and steady, seeds 1 to 3
scripts/campaign_cache.sh set references --out data/logs/after     # the 18 reference campaigns, the six among them
scripts/campaign_cache.sh set scenarios --out data/logs/after      # the 78 runs behind the scenario targets
scripts/campaign_cache.sh run --out o -- modes_run data/export/austria campaign:2100 passive 1
UPSTREAM_ECONOMY=off scripts/campaign_cache.sh run -- modes_run data/export/austria campaign:2100 steady 2
```

Take a set where one fits: two worktrees share a run only when all of it is equal, the variables included. A set writes the economy and the series
files of every run for that reason. "Before" is the same command in a checkout of main; somebody has usually played it. A set takes the program
and the tables of its start, so the sources may be edited while it plays. `run --fresh` plays again and compares with the store. The flood record of
a package, 105 to 240 s for Austria after every change of the library, is computed once for each program instead of once for each run.

What the results prove:

- `--changed-results` turns the comparison with main off. It does not prove that a result changed only where it was meant to, or that
  the new result is right. When a campaign that reaches the simulated economy equals main all the same, the gate fails: the claim is
  wrong, or the change does not take part (no tables in the package, a switch that is off). A campaign that does not reach these years says
  so in a note. A branch that changes nothing in Austria after 2023 goes without the flag; if the Ybbs or the record years differ then,
  that failure is the change, and the report of the branch has to say so.
- A branch may give the package something that main's program refuses, such as a new parameter in `params.txt`. When the package
  loader of main's program rejects it (`save_check compare` exits with 3; a parse or schema error, a missing file of the package),
  `--changed-results` notes `note <name>: main <sha> cannot read this package (<error>); no comparison with main`. The campaign of the
  branch is still played, its resumed run must equal the uninterrupted one, and the third campaign must reach the simulated economy.
  A crash of main's program, a failure while it plays or in anything but the package loader fails the gate, and so does a rejected
  package without the flag. A main from before this exit code exits with 1 and fails too.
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

With the store of campaigns (2026-12-28, load 17 to 30, 3 threads, an empty store at the start):

| Run | Identity | Whole merge tier |
|---|---|---|
| store empty, branch with the sources of main | 675 s: program of main 276 s, campaigns 36 + 232 + 128 s | 1,613 s with everything to compile (sum of two runs: 938 s, whose identity stopped at once on a fault of the new script, and the 675 s) |
| the same head again | 3 s | 288 s |
| a branch that changes `sim/`, main in the store | 592 s: program 196 s, campaigns 43 + 244 + 106 s | not measured |

Of the 232 and 244 s about 180 s are the flood record. The script before the store plays the campaigns of the branch at every gate: 173 s at the least load, median
473 s. The states of the three campaigns equal those that the older script keeps for the same commit of main, byte by byte.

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

### Where the time goes

**The merge tier**, 93 runs in the logs of all worktrees up to 2026-12-28 (load mostly 5 to 30), all with the script before the store of
campaigns:

| Stage | Median | Share of all the time |
|---|---|---|
| save identity | 473 s | 57 % |
| `frontend/check.sh` | 220 s | 23 % |
| tests | 83 s | 11 % |
| slow tier | 43 s | 6 % |
| clippy | 22 s | 3 % |
| all | 877 s | 86,256 s together |

Inside the identity, medians: building the program of main 150 s; its campaigns Ybbs 35 s, Austria from 1950 178 s (53 s with the flood record),
Austria from 2023 94 s; the same again for the branch, and `gate.sh warm` once more after the merge (501 s on 2026-12-28). Inside
`frontend/check.sh` building the library takes 98 s, the sound check 72 s; every other step of Godot takes less than 17 s, three at a time.

**The references and scenario targets**, 96 runs of 2026-12-27 with one thread each:

| Runs | Loading | Playing |
|---|---|---|
| six campaigns of Austria to 2100 | 682 s | 7,195 s (passive 974 to 1,025 s, steady 1,320 to 1,461 s each) |
| 12 campaigns of the Ybbs to 2100 | 42 s | 214 s |
| 36 scenario runs of Austria | 5,235 s | 12,079 s |
| 42 scenario runs of the Ybbs | 225 s | 111 s |

Together 25,800 s, or 2.4 hours with three at a time. A quarter is loading, nearly all of it the flood record, which every run computed
for itself. For a short scenario such as `drought-2003` (23 seasons, 28 to 78 s) that is most of the time.

With the store (2026-12-28, three at a time, one thread each, load 20 to 47) the 18 reference campaigns took 4,937 s and 175 s for the program the
first time, and 2 s the second time, with equal files; the six of Austria are 12,842 s of playing in the first run and took 1 s the second time.

**Inside a campaign** (Austria to 2100, passive, seed 1, 603 seasons, wall time of the main thread, measured on 2026-12-28 with temporary clocks in
`Campaign::advance` and `Game::advance_season` on a crowded machine, so only the shares count):

| Part | Share |
|---|---|
| hydrology, the daily step of the basin with water use, quality and sediment | 66.4 % |
| end of the season of the hydrology: records, observation network, sediment, avalanches | 12.4 % |
| waiting for the natural reference basin, which runs beside it in a second thread | 6.0 % |
| supply, health, ecology and hazards of the season | 5.3 % |
| landscape, bookkeeping by day, start of the second thread | 3.6 % |
| climate engine and weather generator | 1.5 % |
| economy, transport, politics and society together (`resolve_turn_with`) | 0.1 % |
| messages, facts, trials, power, demand | 1.0 % |
| loading: the package about 5 s, the flood record about 165 s here | 3.6 % |

The run to 2032 has the same shares. In a scripted run (`steady`, seed 1) the strategy of `modes_run`, which asks for quotes and outlooks, takes 17.5 %
and the daily step 53 %. Saving takes 0.2 s and loading a save 2 s, once in a campaign of the gate.

### Faster hydrology with the same bits (2026-12-28)

`hydrology_bench` (an example of `upstream-godot`) saves a passive campaign once and plays its next seasons from the file, so that two versions
are compared without the flood record; it prints the times and a checksum of the daily outflow of every unit and of the saved state. The table
is for Austria, seasons after 1960 and after 2029, four seasons, least of five alternating runs, load 11 to 14, processors as given:

| Processors | Before, wall | After, wall | Gain | Before, all threads | After, all threads |
|---|---|---|---|---|---|
| 1 | 7.45 and 7.58 s | 5.14 and 5.21 s | 31 % | 7.44 and 7.56 s | 5.12 and 5.17 s |
| 2 | 6.70 and 6.65 s | 4.41 and 4.66 s | 34 and 30 % | 8.12 and 8.22 s | 5.33 and 5.60 s |
| 3 | 5.99 and 6.42 s | 3.66 and 4.18 s | 39 and 35 % | 8.12 and 8.25 s | 5.18 and 5.52 s |
| 6 | 5.92 and 5.90 s | 3.30 and 3.58 s | 44 and 39 % | 8.77 and 8.66 s | 5.34 and 5.57 s |

A reference to 2100 (603 seasons, one thread, seed 1, both versions side by side on the same machine at the same time, played once): passive from
1,589 to 1,013 s (36 % less), `steady` from 1,847 to 1,169 s (37 %). All 18 references have the files of main, clock readings apart.

Shares of `Campaign::advance` on the main thread (processor time, passive campaign after 2029, 12 seasons; a line contains the lines it calls):

| Part | Before | After |
|---|---|---|
| `Game::step_day`, the day with the landscape and the records | 76.6 % | 79.2 % |
| `Basin::step_weather`, the day of the basin | 56.1 % | 62.8 % |
| rain hours (`SubdailyLayer::begin_day`) | 9.2 % | 4.9 % |
| land phase | 7.7 % | 7.8 % |
| allocation of the water | 8.7 % | 8.0 % |
| routing of the daily network and of the quick flow (Muskingum-Cunge) | 11.0 % | 10.3 % |
| landscape before and after the day | 8.3 % | 12.3 % |
| sums of the allocations at the end of a season (`SeasonWater`, `SupplyReport`) | 7.3 % | 1.5 % |
| groundwater | 0.7 % | 1.2 % |

By wall time the mobility sums of the cholera model took another 17.7 % before, in which the main thread waited for the pool of threads. What is left is
flat: at the end of a season the avalanches take 11 % of the wall time and the weather generator 9 %, both on the pool, and no function of the
day takes more than 6 % by itself.

- **What was done** (one commit each on `game/hydrology-speed-1`, with its gain): exact zeros left out of the mobility sums, reaches routed four at a
  time, sums over the claims without copies, rain hours and withdrawals without allocations, terms of the evapotranspiration and of the
  land-cover classes computed once, weather shared with the natural reference, only the table entries that the generator reads.
- **Tried and dropped:** AVX2 for the inner loops of the routing and of the generator, chosen at run time (wall 0.4 %, all threads 2.9 %; it
  needs `unsafe`); eight reaches at a time instead of four; a new solver for the groundwater, which has nothing left to gain.
- **Left to the owner:** the whole program built for processors with AVX2 (`-C target-cpu=x86-64-v3`) gave the same checksum in 4 and 12 seasons
  and took 7 % less wall time and 7 % less time of all threads (least of 6 runs), but it does not start on processors from before
  about 2013. With the exponential and logarithm of the avalanche model and fused multiply-add in the hydrology as well, the bits change and nothing
  more was gained (main thread 2.75 against 2.66 s in 4 seasons): the daily outflows of 12 seasons differ by 2e-11 in the
  median and by at most 4e-4, relative. Not recommended.
- **The GPU** computes only the ensembles of the previews in a game. Seasons, flood records and references run on the processor on every
  machine, because the kernels use 32-bit numbers and change the results ([gpu.md](modules/gpu.md)); `upstream-cli` uses it only for the fit of the
  weather generator and the hourly glacier balance, when asked. GPU times were not measured (no driver on that day).

### Reuse inside a campaign: examined, not built

- **Package and derived tables on disk.** Reading the package takes 5 to 9 s, less than 1 % of a campaign to 2100. The slow part, the flood record, has
  its own file already; the store now shares it between runs. A key narrower than the whole library would save it after changes of the economy
  or the politics too, but the record runs through `Game` in `upstream-godot`, the crate that holds everything else, so nothing proves
  today that such a change cannot reach it. That needs a crate of its own for the hydrology of the game.
- **Going on from a saved season** when variants differ only by switches that act later. That a switch acts later is an assumption about the
  code: the tables are read at the start, and many derive static data there. Equal sources, package and switches up to a season are a proof
  only when all tables are equal, and then the whole run is equal and comes from the store. Not built.
- **Replaying the hydrology of a passive run** under a changed economy. It would save about 85 %, but a passive run has these feedbacks into the
  hydrology, every season or year:
  - demand: population path, and the multipliers of income, prices and restrictions set the abstraction (`prepare`, `demand_multiplier`);
  - abstraction itself, with wells and pumps that follow the demand, permits, the level rule and the irrigated area (`follow_demand`, `set_field_levers`);
  - politics: after a lost election the government builds works and plans research (`govern`, `actions/government.rs`), and laws of
    other parties set residual flow, fertiliser, protection and building land;
  - climate: energy mix and carbon price set the emissions, and these the generated weather after the record (`climate.set_multiplier`);
  - land take and zoning change the land cover (`step_land_take`, `step_zoning`).

  Measured on passive campaigns of Austria: with the economic model off instead of on, the sediment concentration of the reaches (which follows
  their flow) is the same bit for bit up to spring 2028 and differs from summer 2028 on, the first year of the simulated economy, in 10,387 values
  of unit and season up to 2030. Between seeds 1 and 2 nothing differs from 1950 to 1975. So parts of two runs can be equal, but that is seen
  only after both have been played: which change of the economy leaves demand, laws and emissions alone up to which season does not follow from
  its key. A check mode that replays everything would cost the campaign it saves. It is offered nowhere.
- **The natural reference basin** sees no water use and would be the only part without most of these feedbacks. It runs in a second thread, and
  the main thread waits for it 6 % of the time. After the record its weather still depends on the emissions. Below the 15 % that would justify it.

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
