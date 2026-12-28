# 2026-12-28: Own water of industry and power stations: volumes on, the link to output failed; heat pumps on; food spikes and air conditioning stay tables

Criteria were fixed and committed before each test: `docs/research/industrial-water.md` (commit 480ed65e) and `docs/research/food-spikes-heat-pumps.md` (commit 84d3a533). Each test ran once. Branch `game/water-demand-links-1`.

**Finding before the change.** The own water of industry and the cooling water of power stations were zero in the game: about 1,540 million m3 in 2023, twice the public supply. Entry 2026-12-23-14 says that the demand tables hold the own supply of industry; they did not.

**Tests on held-out years.**

| Subject | Result | Verdict |
|---|---|---|
| Industrial water follows output (M1 to M6) | level within 9.4 % in every year, but the sign of 2020 is wrong (-3.7 against +4.9 %), and a constant is 2.08 points better (limit 2) | **failed** (M4, M5) |
| Place by state from output alone (P1) | Upper Austria 34 % for 62 % | **failed** |
| Place of the wells (P2) | rank correlation 0.55 over 45 groundwater bodies, 261 for 270 million m3 | met |
| Cooling follows thermal generation (E1 to E3) | mean error 13.5 % (limit 10), up to -21 % in 2000 and 2002 | **failed** (E1) |
| Food price spikes by El Nino or by the oil price | Brier score 0.2 and 1.5 % worse than a constant chance | **failed**; world stocks not tested (server did not answer) |
| Heat pumps, five years ahead from 2009, 2014, 2019 | stock -12.8, +8.0, -14.9 % (limit 20); better than constant sales in 2 of 3 | met |
| Electricity for air conditioning | error 72 % (limit 25); the series does not follow hot summers | **failed**, no usable record |

**On by default.** Volumes and places of the works' own water, as a table of the record with an allocation after towns and farms (`water-use.md`, Works); heat pumps after the record (`[weather.heat_pumps]`). **Off:** the link to output and generation (`couplings.works_water`), a shadow in the supply window. **Tables as before:** the spike chance, air conditioning.

**Two errors found on the way and corrected.** (1) The table let the Ternitz works take 70 % river water, an estimate. The Schwarza left it a third short in every season; it now takes wells (amendment, section 8 of the first note). (2) The groundwater quota also cut river water of the works; now it cuts wells only.

**Large users** (`works_run`, 36 seasons from 1998): 99.97 % of the water delivered. Low flow -3 % at Ternitz (worst season -17 %), at most -2.5 % elsewhere, below 0.1 % on the Danube. Groundwater up to -5.9 m in the units of the largest well fields. Deliveries to towns and farms unchanged.

**Old saves.** A save of main (`save_check`, Austria from 2023, season 8), resumed for six seasons with this branch and its package, gives the outflow, score and facts of main bit by bit.

**Six pairs of campaigns to 2100** (`modes_run <package> campaign:2100 passive|steady <seed>`, one thread; "main" is the program before the heat pumps with the works switched off in the package):

| | passive 1 | passive 2 | passive 3 | steady 1 | steady 2 | steady 3 |
|---|---|---|---|---|---|---|
| Score 2050 and 2100, main | 53.6, 53.2 | 53.9, 53.6 | 54.7, 54.3 | 58.5, 59.8 | 58.4, 60.3 | 58.9, 60.3 |
| The same, branch | 53.8, 53.4 | 54.0, 53.7 | 54.7, 54.3 | 58.7, 60.0 | 58.6, 60.6 | 59.1, 60.4 |
| GDP from 2028 | -0.015 % | -0.015 % | -0.016 % | -0.015 % | -0.024 % | -0.015 % |
| Electricity demand from 2028 | -0.70 % | -0.70 % | -0.70 % | -0.70 % | -0.70 % | -0.70 % |
| Thermal generation from 2028 | -2.2 % | -2.2 % | -2.2 % | -1.9 % | -2.4 % | -1.6 % |
| Season on the branch over main, ms from 2028 | loaded | 1,922 / 1,808 | 1,718 / 1,759 | loaded | 1,927 / 1,816 | 1,881 / 1,917 |

- GDP falls by 0.007 % before 2028. The cause is the water that single works miss. Water for households changes by less than 0.001 % where the course of politics is the same; in steady 2 one election and with it the later laws differ, which moves the household water by 8 %.
- Electricity demand falls after 2028 because the winters of the game get warmer than the normal 1991-2020 and the heat pumps now answer that.
- The times differ within the load of the machine (-2 to +6 %); no cost of the works can be seen. "loaded" marks pairs whose runs met different loads.
- **The groundwater quota now costs output.** In the test campaign from 2023 with all laws at 60 % of their range, works on wells miss 0.8 % of the industry's water in autumn 2028, and missing water stops output of 233 million EUR in that season. No standard strategy uses the quota.

**Scenario targets** (all six for Austria, passive and steady, seed 1, main and branch): no objective changes between met and missed, so no target needs a new value.

| Largest move, main to branch | Value | Target |
|---|---|---|
| Flood damage, floods | 5,624 to 5,620 (passive), 5,558 to 5,553 (steady) million EUR | 5,300 |
| Ecology of the rivers, clean-rivers passive | 0.5372 to 0.5375 | 0.548 |
| Debt over GDP, recovery steady | 0.00372 to 0.00374 | 0.0032 |
| Standing abroad, last-ice steady | 49.0 to 49.1 | 45 |
| Score, any scenario | at most +0.2 points | |

A first series of the runs of main showed 500 million EUR more flood damage. It had loaded its package while an export rewrote linked files, and later runs reused that flood record from the user cache. All runs of main were repeated; the table holds the repeats.
