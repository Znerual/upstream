# 2026-12-15: Modes: measured campaigns and scenarios, saved runs

Branch `feature/campaign-modes` (`docs/modules/modes.md`). `examples/modes_run.rs` plays a campaign or a scenario headless,
without any decision (passive) and with the fixed strategy `steady` (residual flow, water charge, then treatment,
wastewater, fish passes, buffer strips, wells and reservoirs by value per euro). CPU path.

**Campaigns, points of 100** (`UPSTREAM_DEV_KEEP_OFFICE=1`, so that the whole length is measured; seeds 1 to 3 agree within
0.1 point):

| Package | To | Passive | Scripted |
|---|---|---:|---:|
| Greimpersdorf | 2000 / 2050 / 2100 | 61.4 / 64.8 / 64.1 | 67.2 / 72.1 / 72.2 |
| Opponitz | 2000 / 2050 / 2100 | 67.0 / 70.3 / 69.8 | 70.3 / 74.0 / 73.5 |

The grades are read against these pairs: passive is poor, the strategy is excellent.

**Scenarios, six seeds each, elections on.** Nobody wins one without a decision. The strategy meets the targets in every
run that is not ended by an election; weather and hydrology of the record do not depend on the seed.

| Scenario | Package | Passive won | Scripted won | Scripted lost at an election |
|---|---|---:|---:|---:|
| Water for the recovery (1950-1970) | Greimpersdorf | 0 of 6 | 4 of 6 | 2 |
| | Opponitz | 0 of 6 | 4 of 6 | 2 |
| The rivers come back (1970-1991) | Greimpersdorf | 0 of 6 | 3 of 6 | 3 |
| | Opponitz | 0 of 6 | 3 of 6 | 3 |
| The floods of 2002 to 2013 | Greimpersdorf | 0 of 6 | 4 of 6 | 2 |
| The summer of 2003 | Greimpersdorf | 0 of 6 | 5 of 6 | 1 |
| The dry years (2012-2020) | Greimpersdorf | 0 of 6 | 5 of 6 | 1 |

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
