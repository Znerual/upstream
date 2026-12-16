# 2026-12-16: Country previews and campaign modes together: runs and previews equal to main, sandbox levers, flood record of other start years

Merge of main `bc3b2db` (campaign modes) into `sim/country-gpu`. Both binaries ran on the same packages on the CPU path, the branch
also with `UPSTREAM_COMPUTE=auto` (previews on an NVIDIA RTX PRO 2000).

**Runs equal to main.** `save_check compare` with orders, laws and research, every run saved, loaded in a new process and played on;
compared at the end: daily outflow of every unit, country state, score and the facts of the map.

| Package | Run | Seasons before + after the save | Branch against main |
|---|---|---|---|
| Opponitz | scenario "Water for the recovery" | 30 + 50 | identical |
| Opponitz | sandbox, +1.5 K, demand 1.5 times, free money, capital and knowledge | 20 + 40 | identical |
| Opponitz | the same with SSP3-7.0 | 0 + 320 | identical |
| Opponitz | the same with SSP2-4.5, to its end in 2150 | 500 + 300 | identical |
| Greimpersdorf | scenario "The dry years", to its end | 20 + 14 | identical |
| Greimpersdorf | sandbox | 30 + 60 | identical |
| Austria | scenario "The floods of 2002 to 2013" | 4 + 4 | identical |
| Austria | sandbox | 3 + 5 | identical |

The whole saved state of the Greimpersdorf sandbox and recovery (12 + 12 seasons) is equal byte for byte, apart from the field
`cpu_nested` that the branch no longer writes. `modes_run` prints the same points, means and objectives for Opponitz to 2100 (`steady`,
75.9), Greimpersdorf to 2100 (`passive`, 69.4), the dry years (`steady`) and the floods (levees and the two laws). The targets
and grades of the modes hold without a change. Twelve standard seasons of the country have the same outflow hashes.

**Previews under the sandbox levers equal to main.** Warming 0, +3, +3, -1 and 0 K with a demand of 1, 1, 6, 6 and 1 times, two
seasons each, in a sandbox from 1950, 1990 and 2022 on Opponitz and 2018 on Greimpersdorf (the last two reach the generated weather):
every band of every preview has the same bits. `actions/preview_tests.rs` compares what the game shows after each change (lever, season, load, other start
year, free play to 2150) with a preview computed from nothing kept; with the dropping of the kept weather or the subtraction of the
stored offset taken out, three of its tests fail.
The preview before a save and after its load is the same on Opponitz (5 seasons from 1950, 12 from 1990) and Greimpersdorf (30 from
2018) with +2 K and twice the demand, on both paths of the previews.

**Flood record of a run that starts in another year** (Greimpersdorf, the floods of 2002 to 2013):

| Record | Load of the scenario |
|---|---|
| In no cache | the standard campaign is loaded first, 2.75 s in all (a first standard load: 2.50 s), one record written |
| In the user cache | 0.1 to 0.2 s, no standard load |
| Shipped with the package | 0.25 s, no standard load, nothing written to the user cache |

The first load with the GPU reads the same record and adds the benchmark of the previews once.

**Found by the comparison and fixed.**
- The natural reference of the ecology ran a second day ahead after every 29 February on this branch (the first version of its own
  thread read the calendar before the landscape set it from the date). The outflow, the country state and the score were equal, the
  flow indices were not. A test follows both calendars through five years.
- On a package without a land-cover layer the first preview after a load read the weather without the rise of CO2, because the
  series is set when a season is played. It comes back with the state now. The same on main; none of the packages with a campaign
  is concerned.

**The natural reference one day ahead** (as on main, not changed). Measured with a build of main that gives the reference the
calendar of the game's basin: the ecology points, means and objectives of Opponitz to 2100 (`steady`, `passive`), Greimpersdorf to 2100
(`passive`), the recovery and the dry years (`steady` and `passive`) do not change in any printed digit, nor do the ecology index
of 16 seasons of the country and the class of any of its reaches. Below the index: the flow EQR of a reach moves by at most
0.001 on Opponitz after 150 seasons and 0.02 on the country after 16.
