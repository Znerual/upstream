# 2026-11-23: forcing package in Rust, Penman-Monteith per unit

`upstream-cli forcing` builds the daily forcing per unit in Rust: SPARTACUS precipitation
and temperature from 1961, ERA5-Land scaled per unit and month (overlap 1961-1990) before,
ERA5-Land vapour pressure, radiation and wind throughout. Independent check 1991-2020,
catchment mean: precipitation bias -3.7 %, daily r 0.76, 30-day r 0.92, t_max bias 0.00 C
(same as the earlier Python merge per band).

5 km units with aquifer and karst, 3000 DDS runs (227 s), simulation from 1950-01-02:

| PET and forcing | Cal. KGE / NSE / NSE(log) | Val. KGE / NSE / NSE(log) | Springs KGE |
|---|---|---|---|
| Hargreaves, SPARTACUS from 1961 | 0.85 / 0.70 / 0.59 | 0.78 / 0.68 / 0.60 | 0.67 / 0.71 |
| Penman-Monteith per unit, package from 1950 | 0.85 / 0.70 / 0.45 | 0.81 / 0.71 / 0.50 | 0.65 / 0.72 |

Penman-Monteith improves the validation KGE (0.81 versus 0.78) and keeps the springs, but
low flows get worse (NSE of log flow 0.50 versus 0.60): the calibration moved to a fast
matrix (50 days instead of 931) and a large field capacity (542 mm). Calibrating on KGE
alone underweights low flows; a combined objective (KGE plus KGE of log flow) is the next
check. Rain and snow correction 1.13 and 1.29.
