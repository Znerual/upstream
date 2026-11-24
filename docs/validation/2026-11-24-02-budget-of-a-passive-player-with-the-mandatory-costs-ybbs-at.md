# 2026-11-24: budget of a passive player with the mandatory costs (Ybbs at Opponitz)

Task: the national water fund paid only a flat 60 MEUR a year besides what the player built, so a
passive player piled up reserves (208 MEUR at the end of 1957, 1,063 MEUR by 1970 and 8,115 MEUR by 2020 on
main 1941ebe). The fund now pays the mandatory recurring costs of `docs/modules/society.md`
(Mandatory costs). Run: `UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_BUDGET_YEARS=71 cargo test --release -p
upstream-godot real_campaign_budget -- --include-ignored --nocapture` (package
`data/export/ybbs-opponitz` re-exported in this branch; seed 1, no decisions, election losses
ignored). Million EUR at 2020 prices, sums of the seasons of the year (1950 has three seasons).
Research staff is 0 throughout (no node bought) and not shown.

| Year | Revenue (levy + tariffs) | Network | Grants | Administration | Outbreak | Flood repair | Drought | Interest | Balance | Debt at year end (negative: reserve) |
|---|---|---|---|---|---|---|---|---|---|---|
| 1951 | 77.9 (18.5 + 59.4) | 64.4 | 0.2 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +6.2 | -12.7 |
| 1955 | 92.5 (20.0 + 72.4) | 71.3 | 2.4 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +11.8 | -58.7 |
| 1957 | 99.6 (20.7 + 78.9) | 77.1 | 3.5 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +12.0 | -82.8 |
| 1960 | 111.1 (22.1 + 89.0) | 86.0 | 6.0 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +12.1 | -119.6 |
| 1965 | 129.5 (24.4 + 105.1) | 100.5 | 13.6 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +8.4 | -168.8 |
| 1970 | 148.1 (26.9 + 121.2) | 115.0 | 21.6 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +4.6 | -199.4 |
| 1975 | 164.0 (29.3 + 134.7) | 140.7 | 30.9 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | -14.5 | -170.7 |
| 1980 | 177.1 (32.1 + 144.9) | 149.7 | 38.4 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | -17.9 | -130.4 |
| 1985 | 188.5 (35.3 + 153.2) | 144.7 | 45.1 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | -8.1 | -96.6 |
| 1990 | 199.9 (38.7 + 161.2) | 153.3 | 48.3 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | -8.6 | -54.2 |
| 1995 | 206.0 (43.0 + 163.0) | 155.7 | 47.9 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | -4.5 | -21.3 |
| 2000 | 211.8 (48.1 + 163.7) | 156.6 | 45.6 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +2.6 | -19.9 |
| 2005 | 216.6 (53.0 + 163.6) | 157.2 | 42.9 | 6.9 | 0.1 | 0.0 | 0.0 | 0.0 | +9.5 | -42.9 |
| 2007 | 218.9 (55.2 + 163.7) | 157.5 | 41.7 | 6.9 | 0.0 | 376.5 | 0.0 | 0.0 | -363.8 | 310.5 |
| 2009 | 219.4 (55.5 + 163.9) | 157.9 | 40.5 | 6.9 | 0.0 | 193.5 | 0.0 | 10.6 | -190.0 | 495.5 |
| 2010 | 221.6 (57.7 + 163.9) | 158.0 | 39.9 | 6.9 | 0.0 | 0.0 | 0.0 | 14.9 | +1.9 | 493.6 |
| 2015 | 228.8 (64.6 + 164.2) | 159.4 | 36.7 | 6.9 | 0.0 | 0.0 | 0.0 | 13.8 | +12.0 | 451.6 |
| 2020 | 234.4 (69.5 + 164.9) | 161.2 | 36.9 | 6.9 | 0.0 | 0.0 | 0.0 | 11.4 | +18.0 | 369.3 |

Findings:

- 1950 to 1970: small surpluses of 6 to 12 MEUR a year, reserve 199 MEUR at the end of 1970 (before:
  1,063). The grants line starts in 1950 (2 % of the eligible investment), rises after the fund of
  1959 (5 %) and reaches 48 MEUR in 1990; commitments still to pay peak at 655 MEUR in 1989.
- 1974 to 1995: small deficits (oil-price factor on the network, grants at their peak); the reserve
  falls to about 20 MEUR by 2000.
- Floods: the hydrology-only record (1950 to 2023, Gumbel per unit) gives seasons above the HQ30
  protection in 1997 and 2006 (below 1 MEUR for the fund), 2002 (10 MEUR), autumn 2007 (a 282-year peak: 2.5 bn EUR of damage across the
  region, 377 MEUR for the fund) and 2009 (149 years, 194 MEUR). The fund ends 2007 in debt (311
  MEUR) and 2009 at 496 MEUR, then repays 10 to 18 MEUR a year: 369 MEUR at the end of 2020, 1.6
  years of revenue. Mean flood repair 1951 to 2020: 8.3 MEUR a year.
- Drought emergency supply stays 0: the passive player's household shortages after 1970 (up to 18 %
  in 2007) come from full intakes (missing capacity), which the line does not charge.
- Outbreak response stays below 0.5 MEUR a year: the Ybbs supply (springs and groundwater) rarely
  fails the microbial check.
- Flood statistics from the gauge record would not work for the game: the model's daily peaks at
  Opponitz are 0.36 to 1.0 (mostly 0.5 to 0.8) of the observed annual maxima 1951 to 1990, so no
  season reached the observed HQ30 (largest peak 0.35 of it); the game's own record is used.
