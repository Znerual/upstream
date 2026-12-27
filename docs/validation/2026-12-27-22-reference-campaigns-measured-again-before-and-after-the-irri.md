# 2026-12-27: Reference campaigns measured again, before and after the irrigation by district

Why: the references of the grades dated from 2026-12-24, before the corrected weather forcing and the rebuilt package (2026-12-26), the firm
network and the economic model on by default, the refitted glacier factors and the new flood record (2026-12-27), the repair of the economic
model (entry 2026-12-27-16) and the irrigation by district (entry 2026-12-27-18). A steady campaign that was "excellent" printed "good".

**Method**, as in entry 2026-12-23-06: campaigns to 2100 and every scenario of the three packages, passive and scripted, seeds 1 to 3, elections
held (96 runs), `modes_run` with the default settings of a new run. The default now has the economic model on in Austria (firm network included);
the catchment packages have no tables of the model and play without it. The binary and the region tables were copied before the runs. Scenario
strategies as in `docs/modules/modes.md`, all with `UPSTREAM_RUNS_DEBT=0.001`; all 96 runs of each state ended with return code 0.

Two states were measured, each on a fresh copy of main's packages with equal content hashes:

- **A**, main 55475e94, before the irrigation by district. Superseded the same day; kept for comparison.
- **B**, main 70752dcf, with the irrigation by district and the rebuilt packages. These are the references now.

**References** (passive / scripted, means of seeds 1 to 3):

| Package | To | 2026-12-24 | A (before irrigation) | B (now) | B: passive seeds 1, 2, 3 | B: scripted seeds 1, 2, 3 |
|---|---|---|---|---|---|---|
| Ybbs at Greimpersdorf | 2000 | 62.0 / 70.3 | 62.0 / 70.3 | 62.0 / 70.4 | 62.0, 62.0, 62.0 | 70.4, 70.4, 70.4 |
| | 2050 | 64.5 / 73.4 | 64.5 / 73.5 | 64.5 / 73.4 | 64.5, 64.5, 64.5 | 73.4, 73.5, 73.3 |
| | 2100 | 63.0 / 73.8 | 63.1 / 74.0 | 63.1 / 73.5 | 63.0, 63.1, 63.1 | 73.7, 74.1, 72.6 |
| Ybbs at Opponitz | 2000 | 66.3 / 74.6 | 66.3 / 74.6 | 66.3 / 74.6 | 66.3, 66.3, 66.3 | 74.7, 74.7, 74.3 |
| | 2050 | 69.4 / 78.5 | 69.4 / 78.5 | 69.4 / 78.5 | 69.4, 69.4, 69.4 | 78.8, 78.9, 77.8 |
| | 2100 | 68.8 / 78.3 | 68.8 / 78.3 | 68.8 / 78.3 | 68.8, 68.8, 68.8 | 78.4, 78.5, 78.1 |
| Austria | 2000 | 47.8 / 51.7 | 48.4 / 52.2 | 48.8 / 51.8 | 48.3, 48.8, 49.2 | 52.2, 51.3, 51.9 |
| | 2050 | 49.5 / 57.4 | 50.4 / 57.7 | 51.2 / 55.9 | 50.9, 51.2, 51.4 | 55.8, 55.7, 56.1 |
| | 2100 | 49.1 / 58.4 | 49.7 / 58.7 | 50.3 / 57.2 | 50.1, 50.3, 50.4 | 57.3, 57.2, 57.2 |

**Grades of the six Austrian campaigns to 2100** (share of the distance between the two references, and the grade; computed from the points as
printed with one decimal):

| State | Table | passive 1 / 2 / 3 | scripted 1 / 2 / 3 |
|---|---|---|---|
| A | of 2026-12-24 | 0.05, 0.09, 0.04: poor | 0.99 good / 1.01 excellent / 1.10 excellent |
| B | of 2026-12-24 (printed by the program) | 0.11, 0.13, 0.14: poor | 0.88, 0.87, 0.87: good |
| B | of B | -0.03, 0.00, 0.01: poor | 1.01, 1.00, 1.00 |

The scripted run is the upper reference itself, and "excellent" begins at a share of 1.0. Its own seeds therefore lie on the limit, and whether
one of them prints "excellent" or "good" is decided by the elections and by rounding.

**Spread of the seeds against the grades.** The distance between the limits of "good" and "excellent" is 0.4 of the span between the references,
between "fair" and "good" 0.35. In B the span of Austria is 3.0 points to 2000, 4.7 to 2050 and 6.9 to 2100 (A: 3.8, 7.3, 9.0): the irrigation
by district narrows it, because the passive run gains and the scripted one loses. To 2000 the distance "good" to "excellent" is 1.2 points and
the seeds spread by 0.9 (passive and scripted): three seeds do not separate a change of the score of this size from the chance of the elections.
To 2100 the spread is small in B (0.3 and 0.1) but was 1.0 in A, and on Greimpersdorf it is 1.5 in B (scripted). Proposed, not adopted:
begin "excellent" at a share of 0.9, so that the scripted strategy does not sit on a limit, and average the references over more seeds (nine
runs a strategy), or grade with a fixed sequence of election draws.

**Scenarios.** The scripted player meets every target in every seed in both states. In A the passive player misses at least one target of every
scenario, as before. In B this no longer holds: with the irrigation served, the delivery objectives are met without any decision.

| Scenario, package | Objective | Target | B passive, seeds 1 to 3 | B scripted | Passive run |
|---|---|---:|---:|---:|---|
| drought-2003, Austria | worst summer delivered | 0.875 | 1.000 (A: 0.847) | 1.000 | **wins** |
| drought-2003, Greimpersdorf | worst summer delivered | 0.75 | 1.000 (A: 0.704) | 1.000 | **wins** |
| dry-years, Austria | mean summer delivered | 0.92 | 1.000 (A: 0.885 to 0.890) | 1.000 | **wins** (ecology 0.540 against 0.538) |
| dry-years, Greimpersdorf | mean summer delivered | 0.85 | 1.000 (A: 0.801 to 0.808) | 1.000 | loses on ecology (0.617 against 0.68) |
| last-ice, Austria | mean summer delivered from 2070 | 0.93 | 1.000 (A: 0.862 to 0.868) | 1.000 | loses on standing (37.9 against 45) |

For the owner (no target was changed):

- **drought-2003** tests nothing now: no threshold of the delivered share separates 1.000 from 1.000. It needs another quantity or another task.
- **dry-years**: the delivery objective is empty. On Austria an ecology target between 0.540 and 0.554, for example 0.547, would make the
  passive run lose again; on the Ybbs the ecology target still does that.
- **last-ice**: the delivery objective is empty; the standing alone decides.
- **recovery, Austria** (already before): the passive run meets safe water and ecology and loses on the debt only. A river target of 0.555 would
  lie between passive (0.541) and scripted (0.564 to 0.574).

**Limits.** Three seeds. Austria with the economic model switched off was not measured, although a player can switch it off and is graded
against the same references. `austria-5km` has no reference and was not measured. The `measured` notes of the scenarios hold the values of B.

**References and the name of a package.** A package is identified by the name of its folder (`sim/upstream-godot/src/actions/run.rs`,
`package_id`, line 141). `ModeTables::reference` (`sim/upstream-game/src/modes.rs`, line 377) falls back without a message to
`[default_reference]` of `regions/common/modes.toml` (60 / 70) for an unknown name, so a copy of the Austria package under another name grades a
steady campaign "poor"; its scenarios are blocked (`run.rs`, `scenario_blocked`). Not repaired here, because a repair needs a writer in the
package builders as well as a reader. Proposed: the builders write the name of the region or catchment table into the package (one small file),
a function beside `package_id` reads it with the folder name as fallback, and references, scenario targets and `scenario_blocked` use it; the
save header keeps the folder name, so saves are unaffected.

Logs: `data/logs/refs/` (A), `data/logs/refs2/` (B): `jobs.txt`, `one.sh`, `meas/`, `eval.py`, `eval.txt`, `commit.txt`.

**Later merges and gate.** After the measurement main gained the elections by the voter model behind a switch (off), transport and power work, and
documents, up to b6cc67a5; the campaigns to 2100 were not played again. `scripts/gate.sh merge` without `--changed-results`, commit 663ff06a on
main b6cc67a5: format, clippy, tests, slow tier, frontend and identity pass, and the ybbs, austria and austria-2023 campaigns of the gate equal
main, resumed and uninterrupted.
