# 2026-12-19: Society links to the simulation: heat, use restrictions, degree days, harvest price, lasting losses

Question: four quantities of the society layer followed tables only. They were the household water demand, the
electricity demand, the domestic food price and the potential GDP. Do they now answer the simulated weather, harvest,
shortages and floods, and do the record years stay as they were? Branch `game/links-1`, `docs/modules/society.md`,
section "Links to the simulation". No coefficient was fitted: each comes from a source or is an estimate kept small, and
nothing was calibrated on 1993-2023.

Measurement: main's reference set of `data/logs/meas/r9.sh` (campaigns to 2100 passive and steady on the three packages,
the eight scenarios passive and with their strategy, seeds 1 to 3, 96 pairs) with `data/logs/meas/links.sh`. Both sides
use one `modes_run` binary with frozen copies of `regions/`. "Before" uses the tables of main a60b19f, where every link is
off; it reproduces main's Austria passive campaign of seed 1 exactly (46.1 points, approval 59.2, elections lost 1974,
1978, 1982, 1990 and 2015). "After" uses the tables of the branch. The package did not change during the runs (checksums
at start and end). Each run also wrote its season series (`UPSTREAM_RUNS_SERIES`), which give the record years below.

| Record years 1950-2023, mean over the runs | Austria campaigns (6) | last-ice (6) | Opponitz campaigns (6) | Greimpersdorf campaigns (6) |
|---|---:|---:|---:|---:|
| GDP, change | -0.01 % | +0.02 % | 0.00 % | 0.00 % |
| GDP, mean absolute deviation from `gdp.csv` | 2.26 to 2.27 % | 1.79 to 1.76 % | 0.99 to 0.99 % | 1.86 to 1.86 % |
| Electricity demand, change (deviation from `energy_history.csv`) | 0.00 % (0.00 %) | 0.00 % (0.00 %) | 0.00 % (0.00 %) | 0.00 % (0.00 %) |
| Household water requested, change | -0.63 % | -0.47 % | -0.61 % | -0.70 % |
| Consumer food index, mean | 1.0021 to 1.0004 | 1.0025 to 1.0024 | 1.0021 to 1.0020 | 1.0020 to 1.0010 |
| Farm income index, mean | 1.0095 to 1.0055 | 1.0073 to 1.0068 | 1.0101 to 1.0099 | 1.0525 to 1.0502 |

| After the record, 2024-2100 | Austria campaigns | last-ice | Opponitz campaigns | Greimpersdorf campaigns |
|---|---:|---:|---:|---:|
| GDP, change | -0.40 % | -0.37 % | -0.09 % | -0.37 % |
| Electricity demand, change | -1.31 % | -1.31 % | -0.30 % | -1.32 % |
| Household water requested, change | +2.08 % | +2.06 % | +2.19 % | +2.27 % |
| Consumer food index, mean | 1.0104 to 1.0105 | 1.0119 to 1.0118 | 1.0101 to 1.0101 | 1.0090 to 1.0086 |

**Record years.** The electricity record is unchanged by construction: while a season lies in the weather record, the
degree days are compared with the observed degree days of the same days. GDP stays within 0.02 %, because the lasting
losses start only after the observed GDP years. The household demand is 0.5 to 0.7 % lower. The demand table holds no
weather, and the restrictions after the simulated droughts apply in the record too. In 2023 the table gives 130 L per
person and day, and the Austrian end-use study measured 138 (Neunteufel et al. 2024), so the record moves a little further
from the observation. The import price of the food record is untouched. The domestic term lowers the record mean of the
consumer index by 0.17 points in the Austria campaigns, from the rising harvests of the 1950s and 1960s. It moves the
2003 drought (national anomaly 0.79) by +4.2 % at the farm gate and the summer of 2003 (+2.2 K over the 1991-2020
summers) by +4.5 % of household demand. No observed series of the Austrian consumer food price is in the repository to
compare.

**After the record.** Warming lowers the heating electricity more than it raises the cooling, -1.3 % net. This lies at
the edge of the -0.5 to -1.2 % that Töglhofer et al. 2012 give for +1.4 to +2.5 K. Heat raises the household demand by
2 %. In the passive Austria campaign, potential output is 0.67 % lower on average over 2030-2100: the shortage scar
accounts for 0.66 % of it and uninsured flood capital (about 260 million EUR still missing on average) for the rest. The
model's shortage gap of about 3 % in that campaign leaves this scar. In the steady campaign the loss is 0.1 %.

**Scenarios and campaigns.** No objective changes its status in the 96 pairs. The mean points of a run type move by
at most 0.2. Summer supply objectives improve by up to 0.55 % of their target, because restrictions lower the demand. The
largest objective change is +0.91 % of target (river status, Austria clean-rivers with the strategy). The mean approval
of a run type changes by -0.63 to +0.10 points. It falls most in the Austria passive campaigns (-0.63) and the recovery
scenarios (-0.2 to -0.5). The election results change in all three Austria steady campaigns and in one Greimpersdorf
steady campaign. There, single runs move by up to 2.7 points of approval in either direction, and their points move by
-0.3 to +0.2.

**Two corrections the measurement found.** First, the shortage scar was counted in every year at first. The passive
replay has shortage gaps of 1 to 3 % from the model's own stress, so record GDP fell by 0.63 % (deviation from the series
2.73 to 3.34 %). The scar now starts after the observed GDP years. Second, the domestic price was set against the normal
at first (`E = 1`). The fields of the Ybbs packages run 10 to 13 % above the national normal in every decade, so their
food price was 1 % lower and their farm income 2.6 points lower in every year. The price now answers the anomaly against
the last five harvests. The tables above are after both corrections. For the second correction only the "after" runs were
repeated with the new binary, and the "before" runs (all links off) do not depend on it.

Open: per-capita demand still starts from the table, with no published temperature elasticity for Europe. The shortage
scar and the rebound times are estimates. Heat pumps and air conditioning do not grow after the record.
