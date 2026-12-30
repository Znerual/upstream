# Modes of a run: campaign, scenarios, sandbox, debrief (design.md 3.8)

Code: `sim/upstream-game/src/modes.rs` (rules, score, objectives, the record of a run),
`sim/upstream-game/src/turn.rs` (completion, no loss), `sim/upstream-godot/src/start.rs` (start in another year),
`sim/upstream-godot/src/actions/run.rs` (the run of a `Campaign`), `actions/debrief.rs` (texts), `modes_api.rs`
(`UpstreamActions`), `frontend/scripts/mode_screen.gd` (New game, a part of `start_screen.gd`), `run_panel.gd` (strip and debrief).
Tables: `regions/common/modes.toml` (lengths, score, grades, start rules, sandbox ranges) and
`regions/<region>/scenarios.toml` (scenarios and the measured reference campaigns). Neither table changes the
hydrology, so neither is part of the key of the flood-record cache.

## 1. Campaign and score

A campaign runs from the first spring of the record to the autumn of its end year (2000, 2050 or 2100; `[[campaign]]`).
With that season the status is `Completed`. A loss in the same season counts as a loss. After a completed run the
player may go on as free play: no loss, no score, and the end with its score stays as it was. Free play and the
sandbox go to 2150 (`[free_play]`); after the emission tables end in 2100 the emissions of the world stay at their last
value and the climate model runs on.

The score is 0 to 100 points: for each component the mean over the seasons played, mapped between two anchors, times
its weight.

| Component | Quantity | 0 at | Full at | Weight |
|---|---|---|---|---|
| Safe drinking water | share of the people with safe water (the person-years are shown) | 90 % | 100 % | 35 |
| Living rivers | ecology index of the rivers | 0.40 | 0.80 | 30 |
| Sound finances | net debt over the annual GDP | 2 % | 0 | 10 |
| Standing abroad | standing in climate diplomacy | 0 | 100 | 25 |

Weights and anchors are game design. They cover the range that the Austrian packages reach.

### Grades

Maps differ in what a player can reach: without any decision the Ybbs at Opponitz gets 69.7 points to 2100 and the
whole of Austria far fewer. A fixed boundary would grade the map, not the player. The grade is therefore the position of
the score between two measured runs of the same package and length (`[[reference]]`):

- **passive** (0): no decision at all;
- **scripted** (1): the strategy `steady` of `sim/upstream-godot/examples/modes_run.rs`, described below.

Excellent from 1.0, good from 0.6, fair from 0.25, else poor. A passive run is poor by construction. A lost run gets its
score but no grade. Packages without a reference use `[default_reference]`. A package is known by the name of its folder, so a copy under another name is graded
against the default and cannot play the scenarios (`actions/run.rs`, `package_id`).

| Package | To | Passive | Scripted |
|---|---|---:|---:|
| Ybbs at Greimpersdorf | 2000 | 62.0 | 70.4 |
| | 2050 | 64.4 | 73.4 |
| | 2100 | 63.0 | 73.5 |
| Ybbs at Opponitz | 2000 | 66.3 | 74.6 |
| | 2050 | 69.4 | 78.5 |
| | 2100 | 68.8 | 78.3 |
| Austria | 2000 | 51.1 | 54.2 |
| | 2050 | 53.2 | 58.4 |
| | 2100 | 52.1 | 59.5 |

Measured on 2026-12-30 with the flood form and the weather generator fitted on the corrected rain (validation entry 2026-12-30-02), with the default settings of a new run, so with the economic model and
the firm network on in Austria; means of seeds 1 to 3, elections held, script of "The reference script". To 2100 the seeds agree within 0.4 points on the
Ybbs at Opponitz, 1.5 on Greimpersdorf and 1.0 on Austria. The scripted run is the upper reference and "excellent" begins there, so its single
seeds print "excellent" or "good" by the chance of the elections and by rounding. On Austria to 2000 the two references lie only 3.1 points apart,
so the limits of "good" and "excellent" are 1.2 points apart: the spread of the scripted seeds there (0.7) is more than half as large as a grade. Earlier values: entries 2026-12-23-06, 2026-12-24-01,
2026-12-27-22, 2026-12-28-06 and 2026-12-28-15.
The rivers round of 2026-12-17 (validation entry 2026-12-17-03) raised Austria by 6 to 10 points without any decision and by 6 to 8 with the script, mostly through
safe water. The integration of 2026-12-20 (channel routing with local stores, 07:00 rain day, storm field, society links, flood maps and
zoning laws; validation entries 2026-12-19-02 to 2026-12-20-02) raised Austria by a further 2 to 4 points (passive) and 2 to 3 (scripted),
mostly through safe water (0.912 against 0.904 in 1951). The scripted Ybbs at Greimpersdorf fell by 1.6 points to 2000 and by 4 to 5 points
to 2050 and 2100: with the channel routing the campaign spends 232 instead of 92 seasons in a minority government and passes 21 instead of 31
laws, so the ecology of the reaches stays lower (0.66 against 0.73); without any decision its ecology is unchanged (0.617). Removing only the
channel routing from the package restores the old score (77.9 points to 2100, seed 1).
With the script before, the two runs on the Ybbs at Opponitz lay only 0.5 to 1.4 points apart.

**A change of the hydrology, the ecology, the society rules or a package moves these numbers and the targets of the
scenarios.** The combined pressure index of 2026-12-15 raised the ecology index of the Ybbs by 0.05 to 0.08, and four
scenarios were won without a decision until their targets were set again. `smoke_modes.gd` fails when one order wins the
shortest scenario of the package. To measure again:

```
UPSTREAM_COMPUTE=cpu cargo run --release -p upstream-godot --example modes_run -- \
    data/export/ybbs-opponitz campaign:2100 steady 1,2,3
```

The run prints the points at every campaign length and the elections lost. `UPSTREAM_DEV_KEEP_OFFICE=1` takes the elections
out and plays on after a loss.

The strategy pledged 5 % at every summit from 2026-12-16 (2 % before) until 2026-12-17. With the pledge rule by ambition
(`society.md`, Diplomacy) the Ybbs at Opponitz to 2100 gives, for seeds 1 to 3 alike:

| Pledge at every summit | 2 % | 5 % | 10 % | 30 % (seed 1) | cut of the last five years | none |
|---|---|---|---|---|---|---|
| Mean standing | 47.5 | 48.4 | 41.7 | 24.2 | 48.4 | 44.3 |
| Points | 76.7 | 76.9 | 75.2 | 70.9 | 76.9 | 75.9 |

What does not pay in points, measured on the Ybbs at Greimpersdorf to 2100 before the combined pressure index of the
ecology (passive 64.1 then): municipal grants at 45 % of
the range (56.8, the fund goes into debt), the renewables programme from 2012 (59.6; from 1950 it costs about 1.1 billion
EUR a season), climate pledges without a law that cuts emissions (60.6, missed pledges cost standing).

### The reference script

`steady` plays what a careful player could decide from the quotes and windows. Two shortcuts remain: it compares combinations of works
that a player sees only one quote at a time, and it knows that a step of the carbon price cuts about 8 % in five years.

- **Laws**, one a season while the approval is above 55: residual flow at the strict rule, the water charge at 30 % of its range, the
  fertiliser limit and the peaking limit in full. While the debt is above half of the script's limit the charge rises by steps of 30 % of the range, before
  any other law and from an approval of 50. Once the reserve exceeds the same limit the charge falls by such steps, down to 30 %.
- **Climate**: at every summit it raises the carbon price by 40 EUR/t, if it governs and approval and capital allow. It pledges 90 % of the cut to
  expect: the change of the last five years without its policy (the grey line of the Climate window) and 8 % for a new step. Without a cut to
  expect it stays away.
- **Rivers**: for every reach it asks the quotes which of fish passes, 80 % of the diked floodplain and the restoration of the
  straightened river, alone or together, raise the class (`Campaign::class_outlook`, `river-restoration.md`), and takes the cheapest per kilometre. Besides, wastewater
  plants and buffer strips.
- **Supply and health** as before: treatment, and wells and reservoirs where the supply fails.
- **Money**: full upkeep of all works; each season 15 % of the room below a debt of 0.3 % of the GDP, best value first. A reserve counts as
  room, so it is spent once there is work that helps.

What each part adds (points to 2100 and mean ecology index, seed 1):

| Variant | Opponitz | Greimpersdorf |
|---|---:|---:|
| script as above | 79.6, 0.742 | 78.4, 0.727 |
| without river restoration | 79.6, 0.742 | 78.0, 0.722 |
| without fish passes | 78.6, 0.729 | 73.8, 0.665 |
| without floodplains | 73.9, 0.666 | 74.4, 0.673 |
| without all three | 73.3, 0.658 | 70.9, 0.626 |
| 60 % or 100 % of the floodplain | 79.1 or 79.7 | 77.9 or 78.5 |
| upkeep 80 % | 79.4 | 77.6 |
| no rise of the water charge | 78.7 | 78.1 |
| debt limit 0.1 % of the GDP | 79.5 | 78.3 |

Measured on the way, with 80 % of the floodplain and the water charge at 60 %: a carbon price that stops at 80 EUR/t gives 77.0 and 77.2 points
(78.6 and 77.6 with all steps); the charge at 30 % instead adds 0.7 and 0.8 through the approval. The renewables programme
at 30 % changes the points by 0.1 and -0.2.

**Standing.** Only summits move the standing that the score counts (and one point for a justified complaint). Treaties and payments change
trust and relations, not the standing, so the script signs none. A fixed pledge of 5 % was missed about every second time, because the emissions
of the country rise until about 2005 and then swing with the laws; the mean standing was 46 to 48. The new rule gives 59 to 60.

**Reserve.** On the Ybbs the fund still ends with about 1 % of the GDP. After about 1965 no further work raises the class of a reach: what is left is held by
towns, weirs and diversions (`river-restoration.md`, section 4). Less income, not more spending, is the sensible answer, and the script takes it.

**Austria** is short of money, not of work: without the rise of the water charge the script passed its debt limit after the floods of 1965 and built nothing on the
rivers (37.2 points to 2000). A charge that only rises fails in the long run: in "The last of the ice" the fund held 30 billion EUR in 2100, the approval
stayed near 51, below the 55 that further laws and steps of the carbon price need, and the mean standing of 47.3 missed the target of 50. Hence the rule that lowers the charge. With it the same
run reaches a standing of 49.5 and a reserve of 0.02 % of the GDP; the target was set to 45. The campaign to 2100 reaches 58.7 points.

### Elections

An election is a draw: the chance to win is a logistic function of the approval (`[election]` in
`regions/common/rules.toml`), 94 % at an approval of 67. Since 2026-12-16 a lost election ends no run: the player goes into
opposition and influences laws through motions (`society.md`, Opposition). Over the about 32 elections to 2100 the measured
runs lost 1 to 2 (passive, Ybbs), 5 to 7 (scripted, Ybbs, approval 57) and 7 to 12 (Austria, approval 48 to 51), with 16 to 224 of
603 seasons in opposition; every one of the 18 runs reached 2100. A game that a person starts draws a new seed
(`RunSetup::seed`), automated runs keep 1. These numbers are from before the camps and coalitions of 2026-12-16
(`society.md`, Camps, governments and coalitions), which campaigns and scenarios with an election play unless
`RunSetup::simple_elections` is set (New game: "Simple elections"; `UPSTREAM_RUNS_SIMPLE=1` for `modes_run`). The scripted runs
answer offers, trade bills and keep promises by the rules of `politics/auto.rs`; the comparison is in the validation entry
"Camps, governments and coalitions".

### Economic model

The page New game has the switch "Economic model" in all three modes, on by default since 2026-12-25 (`economy.md`, section 1; `RunSetup::economy`, `UPSTREAM_ECONOMY=off`
for `modes_run`, `save_check` and the game). On a map without the tables of the model it is off, cannot be set and gives the reason. The scores,
references and scenario runs on this page were measured with the default, model on where the package has its tables (entry 2026-12-27-22); a run
with the model off is graded against the same references, which were not measured for it. Validation entry 2026-12-25-40 says what the default moves.

## 2. Scenarios

A scenario (`[[scenario]]`) has a start and an end year, a briefing with sources, a task, objectives, starting
conditions and the packages it is balanced for. An objective takes a quantity (`safe_share`, `served_share`,
`delivered_share`, `ecology`, `debt_meur`, `debt_per_gdp`, `standing`, `approval`, `deaths_per_100k`,
`flood_damage_meur`, `glacier_km2`), a statistic (`end`, `mean`, `min`, `max`, `sum`), optionally the seasons and the
first year that count, and a direction. The threshold is set per package. The scenario is won when every
objective is met at the end. The format names no place, so another region writes its own file.

The scenarios of Austria and what the two headless runs reached (seed 1, measured on 2026-12-30 with the flood form; the thresholds lie
between the two runs). The scripted floods in Austria stay 189 to 218 million EUR below the target over seeds 1 to 3:

| Scenario | Package | Objective | Target | Passive | Scripted |
|---|---|---|---:|---:|---:|
| Water for the recovery, 1950-1970 | Austria | safe water, share of the people | 91.5 % | 94.8 % | 94.9 % |
| | | ecology index | 0.553 | 0.542 | 0.583 |
| | | debt, share of the GDP, at most | 0.25 % | 0.33 % | 0.18 % |
| | Greimpersdorf | safe water | 95.8 % | 95.2 % | 96.4 % |
| | | ecology index | 0.680 | 0.617 | 0.725 |
| | Opponitz | ecology index | 0.710 | 0.658 | 0.755 |
| The rivers come back, 1970-1991 | Austria | ecology index | 0.548 | 0.538 | 0.597 |
| | Greimpersdorf | ecology index | 0.700 | 0.617 | 0.733 |
| | Opponitz | ecology index | 0.730 | 0.658 | 0.792 |
| The floods of 2002 to 2013, 1998-2013 | Austria | damage in all, million EUR, at most | 5,300 | 5,517 | 5,110 |
| | Greimpersdorf | damage in all, million EUR, at most | 600 | 1,475 | 21 |
| The summer of 2003, 2000-2005 | Austria | demand delivered, worst summer | 99 % | 99.9 % | 99.9 % |
| | | ecology index | 0.545 | 0.540 | 0.555 |
| | Greimpersdorf | demand delivered, worst summer | 99 % | 100 % | 100 % |
| | | ecology index | 0.635 | 0.617 | 0.652 |
| The dry years, 2012-2020 | Austria | demand delivered, mean summer | 99 % | 100 % | 100 % |
| | | ecology index | 0.547 | 0.543 | 0.557 |
| | Greimpersdorf | demand delivered, mean summer | 99 % | 100 % | 100 % |
| | | ecology index | 0.680 | 0.617 | 0.742 |
| The last of the ice, 1970-2100 | Austria | demand delivered, mean summer from 2070 | 93 % | 100 % | 100 % |
| | | standing abroad, mean | 45 | 37.9 | 50.1 |

Every scenario but the last also limits the debt, which the scripted runs keep. The strategy is the one of "The reference script" with a debt limit of
0.1 % of the GDP (`UPSTREAM_RUNS_DEBT=0.001`) and without climate policy (`laws,rivers,health,supply`). The floods take levees and the laws
(`laws,floods`), the last of the ice adds climate policy. On the Ybbs the river targets need the reconnected floodplain:
fish passes, strips and treatment plants alone reached 0.66 to 0.67 there.

Since the irrigation by district (entry 2026-12-27-18) the towns get their water without any decision, so a passive run won "The summer of 2003" on both packages and "The dry
years" on Austria. Since 2026-12-28 an ecology target in the middle between the two runs decides there. The targets for delivered water rose to 99 %: they
do not separate the two runs, they keep the player from saving the rivers at the cost of the taps. The scripted run meets every target with each of the seeds 1 to 3, the passive run
misses at least one of every scenario (entries 2026-12-28-06, 2026-12-28-15 and 2026-12-30-02).

The targets are set for the game, not history: the model does not reproduce the historic damage or supply of a single
year exactly (`docs/validation.md`).

### Start in another year

The forcing of a package holds every day of the record. For a start year the model spins up on the calendar year three
years before it (`lead_years`), runs the observed days up to 1 March of the start year, and then begins. Soils, snow,
rivers, lakes and shallow aquifers so carry the real weather before the start. Population, connections, networks,
wastewater plants, land cover and industry follow the historical tables of the year. The flood statistics and previews
still read the whole record. The flood record of the package belongs to the standard campaign; it is computed once, by a
standard load before the run, only when neither the package nor the user cache holds it.

What the code cannot supply, and what is done instead:

- the spin-up takes the weather of one year as the climate before the lead-in;
- nitrate in the groundwater and phosphorus in the lakes start at the level of the lead-in year's loads, without an older
  legacy;
- glaciers start from the inventory of the package (about 1969) whatever the start year, so the glacier scenario starts
  in 1970;
- the research of the start year is every node whose real first year is at least five years past
  (`knowledge_lag_years`); no stations stand unless the scenario lists them;
- the fund starts without debt or reserve and the laws at their defaults, unless the scenario sets them: no game was
  played before the start, and no series of the fund exists;
- the start must lie in the record (no start after 2023);
- elections follow the interval of the country from the start year, unless the scenario gives `first_election_year`. The
  recovery does: the grand coalition of Austria stayed in office until the election of 1966. The last of the ice has none:
  the player there is the administration over 130 years.

## 3. Sandbox

No loss and no score; the top bar, the strip and the Run window say Sandbox. Levers:

| Lever | Range | What it does |
|---|---|---|
| Extra warming | -1 to +4 K | added to the warming of every season through the regional patterns per kelvin of the climate model; the CO2 level, the global temperature shown and the flood design statistics do not follow it |
| Water demand | 0.25 to 20 times | factor on every demand |
| Atlantic collapse | on, off; begin of the decline up to 2100; 20 to 100 % of the circulation lost | a collapse of the Atlantic overturning circulation over 50 years beside the warming: colder, and drier above all in summer (`climate-game.md`, section 3). It can be changed until the decline has begun, then it goes on |
| World emissions | energy model, SSP1-2.6, SSP2-4.5 or SSP3-7.0 | baseline of the world; fixed at the start |
| Free money | on, off | the fund never keeps a debt |
| Free political capital | on, off | the capital is full every season |
| All knowledge | on, off | every node of the knowledge tree; fixed at the start |

A cleared Amazon (`docs/brainstorm/game-loop.md`) is not offered: the model has no such process. Campaigns and scenarios
never have a collapse of the Atlantic circulation; the screen says that its probability is uncertain.

## 4. Debrief

The Run window shows, after the end and as a running record before it:

- why a run was lost: the last event and what led to it (approval causes of the last two years, shortages, floods, debt;
  the reserve and the shortage of the capital; deaths and safe share), or for a scenario each missed objective with
  the season that cost most;
- the score, its four parts and the two reference runs; the parts and the approval over time;
- the events of the run (the largest flood of a season stands for all);
- the decisions. A work whose preview was open before the order keeps what the preview expected (`actions.md`, "With and
  without the work"), and every season of its first year in effect is set beside it. The debrief shows for each quantity the season in
  which the work was expected to change most. A law keeps the bands of its ensemble, compared with its first season. The actual value contains everything else that happened (other measures, weather,
  growth), so "outside the preview" is not proof of a wrong preview;
- treaty violations of neighbours that nothing measured.

## 5. Saved runs

`RunState` (`Campaign::run().state`) holds everything a run adds to a campaign: `setup` (`RunSetup`: mode, scenario,
years, seed, `SandboxLevers`), `phase`, `end` (`RunEnd`), `samples` (the score history), `decisions`, `violations` and
`log`. With the previews of the open turn and the decisions still under construction it is part of every save
(`Snapshot` of `Run`, `docs/modules/save.md`). The start year and the emissions path decide how the campaign is built, so
`RunSetup` also stands in the header of the save; `Campaign::resume_run` reads it from there. The horizon of the free
play and the warming of the sandbox are state of `ClimateGame`.

- The list of saves and Continue name the mode ("Scenario: ...", "Sandbox, no score", "Campaign to 2100").
- A finished run writes no automatic save and is never offered by Continue; loaded from the list it opens with its
  debrief and stays finished until the player goes on without a score.
- Continue offers the newest automatic save before the end, if there is one: the last year of a lost run can be
  played again.
- A save made before the modes existed loads as the campaign to the last length; its score history starts with the load.

## 6. Checks

Rust: `modes_tests.rs`, `actions/run_tests.rs`, `actions/debrief.rs`. Game: `frontend/scripts/smoke_modes.gd` in
`frontend/check.sh` plays the shortest scenario of the package to its end, reads the debrief, goes on as free play and
starts a sandbox. `save_checks.gd` saves a scenario on its way and at its end, and a sandbox, and loads them again.
`save_check compare PACKAGE BEFORE AFTER scenario:ID|sandbox` compares every number of a loaded run.
