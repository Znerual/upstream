# 2026-11-23: water use and drought low flows (Ybbs at Greimpersdorf)

Population 2023 (71,174 people, GHS-POP scaled to Statistik Austria municipal totals) and
the Austrian water-use parameters (`regions/austria/water_use.toml`) give a demand of
12,875 m3/day at the points of use and 14,833 m3/day of withdrawals including network
losses, supplied from springs, then wells, then rivers, without shortage. Effect at the
outlet, 1979-2023: mean 31.36 m3/s instead of 31.40, lowest 7-day mean 3.90 instead of
3.92 m3/s.

Open issue: drought low flows are too low. Lowest 7-day means, observed versus simulated:
2003 6.7 / 4.6, 2015 7.4 / 4.7, 2018 6.5 / 4.4 m3/s; over 1979-2023 6.3 / 3.9 m3/s. The
5 % exceedance flow is close (9.3 / 8.5 m3/s). The slow groundwater of the valley gravels
is the likely missing store; spatial aquifer properties (GLHYMPS) are the next step.
