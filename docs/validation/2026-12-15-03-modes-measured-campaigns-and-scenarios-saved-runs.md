# 2026-12-15: Modes: measured campaigns and scenarios, saved runs

Branch `feature/campaign-modes` (`docs/modules/modes.md`). `examples/modes_run.rs` plays a campaign or a scenario headless,
without any decision (passive) and with the fixed strategy `steady` (residual flow, water charge, then treatment,
wastewater, fish passes, buffer strips, wells and reservoirs by value per euro). CPU path, packages and code of main 9cd3b3a
(combined pressure index, glaciers, sediment, flood peaks).

**Campaigns, points of 100** (`UPSTREAM_DEV_KEEP_OFFICE=1`, so that the whole length is measured; seeds 1 to 3 agree within
0.1 point):

| Package | To | Passive | Scripted |
|---|---|---:|---:|
| Greimpersdorf | 2000 / 2050 / 2100 | 66.6 / 70.2 / 69.4 | 71.0 / 74.9 / 74.8 |
| Opponitz | 2000 / 2050 / 2100 | 70.8 / 74.2 / 73.7 | 72.7 / 76.3 / 75.9 |
| Austria (seed 1) | 2000 / 2050 / 2100 | 38.4 / 36.4 / 36.9 | 40.1 / 41.9 / 42.9 |

The grades are read against these pairs: passive is poor, the strategy is excellent.

**Scenarios, elections on, six seeds each on the Ybbs, three or six on Austria (passive: one, kept in office).** Nobody wins one without a decision. The strategy meets the targets in every
run that is not ended by an election; weather and hydrology of the record do not depend on the seed.

| Scenario | Package | Passive won | Scripted won | Scripted lost at an election |
|---|---|---:|---:|---:|
| Water for the recovery (1950-1970) | Greimpersdorf | 0 of 6 | 6 of 6 | 0 |
| | Opponitz | 0 of 6 | 6 of 6 | 0 |
| | Austria | 0 of 1 | 4 of 6 | 2 |
| The rivers come back (1970-1991) | Greimpersdorf | 0 of 6 | 3 of 6 | 3 |
| | Opponitz | 0 of 6 | 3 of 6 | 3 |
| | Austria | 0 of 1 | 1 of 3 | 2 |
| The floods of 2002 to 2013 | Greimpersdorf | 0 of 6 | 4 of 6 | 2 |
| | Austria | 0 of 1 | 1 of 3 | 2 |
| The summer of 2003 | Greimpersdorf | 0 of 6 | 5 of 6 | 1 |
| | Austria | 0 of 1 | 2 of 3 | 1 |
| The dry years (2012-2020) | Greimpersdorf | 0 of 6 | 5 of 6 | 1 |
| | Austria | 0 of 1 | 2 of 3 | 1 |
| The last of the ice (1970-2100, no elections) | Austria | 0 of 1 | 1 of 1 | 0 |

With an election every four years from 1954 the recovery was won in 4 of 6 runs on both maps; the scenario now lets the
grand coalition govern until 1966 (`first_election_year`).

The fund of Austria is in debt without any decision until 1970 (0.37 % of the GDP). Its recovery is won with three laws
(residual flow, municipal grants, levy), at an approval of 47, so each of the two elections is close to even.

(The floods with levees and the two laws instead of `steady`, which builds no levees and ends at the passive damage.)

**Saved runs.** `save_check compare` with a run, every checksum identical on the CPU path:

| Package | Run | Seasons before + after the save |
|---|---|---|
| Opponitz | campaign to 2100 | 300 + 12 (generated weather) |
| Opponitz | scenario "Water for the recovery" | 40 + 12 |
| Greimpersdorf | scenario "The summer of 2003" (starts in 2000) | 10 + 12 |
| Greimpersdorf | scenario "The dry years" (starts in 2012) | 20 + 16 (to its end) |
| Opponitz | sandbox, +1.5 K, demand 1.5 times, free money, capital and knowledge | 0 + 8 |
| Opponitz | the same with SSP1-2.6 | 290 + 20 |
| Greimpersdorf | the same with SSP3-7.0 | 280 + 30 |
| Austria | scenario "The dry years" | 4 + 4 |
