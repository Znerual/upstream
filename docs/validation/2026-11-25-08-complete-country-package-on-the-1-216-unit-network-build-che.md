# 2026-11-25: Complete country package on the 1,216-unit network: build, checks and a passive campaign 1950-2025


The whole-country game package built on the 1,216-unit network with every layer (coordinator, 2026-11-25), checked and
played without decisions from 1950 into the first seasons after the record. Build, sizes and the changes: 
`docs/modules/country.md`, 6.3 and 6.5. Package `data/export/austria` (1.0 GB).

### 1. Checks

| Check | Result |
|---|---|
| `check_package.gd` | PACKAGE OK, no missing file |
| `smoke.gd` | SMOKE OK (783 named settlements and 12 hamlets, 432 towns abroad; spin-up 3 cycles) |
| `smoke_climate.gd` | SMOKE CLIMATE OK (after the fix of the lake on a glacier unit, a balance error of 7.7e-5 mm in 1955) |
| Loading (`load_timing.gd`) | 73 s without the flood-record cache, 6 s with it |

### 2. Passive campaign

`UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_CAMPAIGN_YEARS=76 cargo test --release -p upstream-godot real_campaign_report --
--include-ignored --nocapture`, seed 1, no decisions, 304 seasons (1950 to 2025, the last two years with the weather
generator) in 7.5 minutes. Per decade: revenue and costs of the water fund (MEUR a year) and the debt at the end;
served share (people with a connection and their supply), delivered share of the public and of all demand; diarrhoea
cases a year and deaths per 100,000 a year; ecology index; electricity demand, hydropower (and its reference without
the player's decisions), thermal plants and net imports (GWh a year); seasons with a Day Zero countdown; the highest
season mean nitrate-N of a reach; the largest return period of a flood and the flood damage (MEUR a year).

| Decade | Revenue / cost / debt | Served / public / all % | Cases, deaths per 100k | Ecology | Demand / hydro / thermal / imports | Day Zero | Max nitrate-N | Worst flood T, damage | Population |
|---|---|---|---|---|---|---|---|---|---|
| 1950s | 99 / 109 / 105 | 37 / 99.5 / 86 | 4.5 M, 3.2 | 0.51 | 8,306 / 10,240 / 916 / -2,873 | 0 | 81 (unit 444) | 369, 131 | 7.28 M |
| 1960s | 152 / 214 / 731 | 53 / 99.7 / 92 | 4.2 M, 2.8 | 0.51 | 16,674 / 18,298 / 2,032 / -3,701 | 0 | 50 | 219,585, 342 | 7.57 M |
| 1970s | 215 / 308 / 1,661 | 66 / 99.7 / 94 | 3.9 M, 2.5 | 0.51 | 30,405 / 25,887 / 6,924 / -2,671 | 0 | 51 | 1,329, 233 | 7.77 M |
| 1980s | 276 / 387 / 2,772 | 76 / 99.7 / 95 | 3.6 M, 2.3 | 0.51 | 41,278 / 35,385 / 8,052 / -2,962 | 0 | 50 | 4,206, 63 | 7.95 M |
| 1990s | 330 / 532 / 4,799 | 83 / 99.7 / 96 | 3.4 M, 2.1 | 0.52 | 52,805 / 39,588 / 12,004 / -369 | 0 | 50 | 7,756, 475 | 8.23 M |
| 2000s | 361 / 633 / 7,519 | 85 / 99.6 / 95 | 3.4 M, 2.0 | 0.52 | 65,041 / 42,157 / 15,358 / 3,371 | 0 | 50 | 1.5e7, 649 | 8.54 M |
| 2010s | 388 / 671 / 10,352 | 87 / 99.5 / 95 | 3.4 M, 1.9 | 0.52 | 72,141 / 42,671 / 11,857 / 7,042 | 0 | 50 | 2,393, 293 | 9.10 M |
| 2020s | 407 / 749 / 12,491 | 89 / 99.3 / 95 | 3.5 M, 1.9 | 0.52 | 72,604 / 43,404 / 8,265 / 3,131 | 1 (2 days) | 50 | 954, 87 | 9.35 M |

Before the fixes (same campaign, first run): population 6.9 M in every decade, Day Zero countdowns in 24 to 30
seasons a decade from the 1980s on, nitrate-N of a reach up to 37,375 mg/L, flood return periods up to 166,423
years (after the population fix: 4e12 and inf, flood damage about 1 bn EUR a year, debt 24 bn EUR by the 2020s).

### 3. Plausibility

- Population of the player's units 7.28 M (1950s mean) to 9.35 M (2020s mean): Austria 6.9 M (1951) to 9.1 M (2023);
  plausible, about 3 to 5 % high (the demand tables of the population step).
- Electricity: hydropower 10 TWh a year in the 1950s, 42 to 43 TWh after 2000 (Austria about 36 to 45 TWh), demand
  73 TWh in the 2020s (about 70 TWh); plausible.
- Flood damage: decade means 63 to 649 MEUR a year, mean 284 MEUR a year over the eight decades (Rechnungshof 2025/35 expects
  240 to 285 MEUR a year); the 2000s carry 2002 and 2005.
- Health: 3.2 to 1.9 deaths per 100,000 a year from diarrhoeal disease, falling with the connections; plausible in
  trend, not validated.
- Implausible or open: the debt of the passive player grows to 12.5 bn EUR by 2025 (the whole-country fund is not
  balanced: costs 1.8 times the revenue in the 2020s); single flood return periods of 1e5 to 1e7 years (Gumbel fits
  by moments of the hourly floods of small units; the damage is bounded, the figure is shown); one Day Zero season
  in the 2020s (Vienna short of water by more than 10 % in a dry season, with only its own groundwater as reserve);
  the nitrate of the driest reaches sits at the bound of 50 mg/L nitrate-N.
