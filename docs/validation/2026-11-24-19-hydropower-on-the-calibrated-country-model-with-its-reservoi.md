# 2026-11-24: Hydropower on the calibrated country model with its reservoirs

Follow-up of `2026-11-24-16-hydropower-national-generation-1950-2023-against-e-control.md`, branch
`sim/hydropower-energy` after the merge of round 5 (`docs/modules/hydropower.md`).

### Setup

- Hydrology: the calibrated country model of the 1,216-unit domain (twelve donors and the two parameter zones of
  round 5; `data/processed/austria` linked to that data set, read-only) with the 189 lakes and reservoirs of
  `waterbodies/waterbodies.csv` placed from their construction year (`--waterbodies`). Median KGE 0.664 (1963-1992) and
  0.617 (1993-2023), as round 5. The Austrian Danube now carries 6 to 11 % too much water (beta 1.06 at Kienstock, 1.07
  at Melk, 1.11 at Aschach; before 1.24 to 1.36).
- Plants: as before (169 plants, `regions/austria/hydropower.csv`), with storage and pumped-storage plants linked to
  the reservoirs (`upstream-cli hydropower --waterbodies`, `[link]` of `hydropower.toml`): the national table names the
  reservoir for six plants (Malta Hauptstufe Koelnbrein, Gerlos Durlassboden, Mayrhofen Zillergruendl; Schwarzach, Jenbach,
  Koralpe none), the others take the largest seasonal reservoir (hydropower or unknown purpose, at least 5 Mm3, not run as
  run of river) on their unit or at most three reaches upstream. 26 plants (6.8 GW) are linked. A linked plant turbines
  the regulated outflow of the reservoir's unit (the reservoir's rule curve of the water-body table decides the release;
  nothing here changes it) with the volume of its full-load hours, because a 10 km unit holds more than the reservoir's
  own catchment and the tunnels of the schemes are not resolved. A pumped-storage plant beside a larger plant on the same
  reservoir gets no natural inflow (it works the same water in parallel): Kuehtai, Luenerseewerk, Rifa, Obervermuntwerk
  II, Malta Oberstufe, Rodund, Reisseck II.
- Everything else as in the first entry (small hydropower aggregate, E-Control comparison of the natural-inflow
  generation, whole seasons from 1951).

### National generation

| Period | Observed natural, GWh/yr | Simulated, GWh/yr | Bias | RMSE, GWh | r of the year-to-year changes | First entry |
|---|---|---|---|---|---|---|
| 1951-1969 | 11,248 | 12,218 | +8.6 % | 1,301 | 0.82 | +11.2 % |
| 1970-1989 | 26,546 | 26,182 | -1.4 % | 1,342 | 0.91 | +3.0 % |
| 1990-2009 | 36,853 | 34,975 | -5.1 % | 2,008 | 0.91 | -2.4 % |
| 2010-2023 | 38,748 | 36,560 | -5.6 % | 2,443 | 0.92 | -2.3 % |
| 1951-2023 | 27,728 | 26,947 | -2.8 % | 1,784 | 0.91 | +0.5 % |

| Year | 1960 | 1970 | 1980 | 1990 | 2000 | 2010 | 2020 | 2023 |
|---|---|---|---|---|---|---|---|---|
| Simulated over observed | 1.09 | 1.04 | 0.99 | 1.01 | 0.96 | 0.93 | 0.97 | 0.93 |

The wet and dry years follow better (r 0.91, before 0.87); the level is lower by 3.3 points. Run of river (listed) stays at
23.3 TWh a year in 1990-2023 although the Danube lost most of its volume bias: the plants run at their design flow most
of the year, and the smaller rivers (Inn, Enns, Drau) of the calibrated set carry less. The Danube plants are now at 0.86
to 0.98 of their reported mean generation (Altenwoerth 0.95, Aschach 0.98, Ybbs-Persenbeug 0.98, Greifenstein 0.88,
Melk 0.86, Freudenau 0.86), before 0.92 to 1.13. Storage and pumped storage (natural inflow) 6.3 TWh a year in 1990-2023,
before 7.4: the pump-turbines beside a larger plant now take no natural inflow (pumped storage 1.3 against 2.2 TWh).

Linked storage plants against their reported mean generation: Kaprun Hauptstufe 0.85, Mayrhofen 0.88, Gerlos 1.11,
Kaunertal 0.67, Kopswerk I 0.65, Silz 1.77 (the reported value covers part of the group); pumped storage, whose reported
values include the generation from pumping: Malta Hauptstufe 0.18 (600 full-load hours of the pumped-storage default for
the main plant of Koelnbrein), Kaprun Oberstufe and Limberg II 0.45, Kopswerk II 0.44, Rosshag 0.43.

### Levers

| Run | Total 1951-2023, GWh/yr | Change |
|---|---|---|
| No law (above) | 26,947 | |
| Residual flow half the mean annual low flow | 26,409 | -2.0 % |
| Residual flow MJNQ_T plus 20 % of the flow above it | 24,958 | -7.4 % |
| Peaking limit 1:3 | 26,948 | 0.0 % |

The strict residual flow costs 7.4 % (before 5.9 %): the linked storage plants are diversions whose intake now sees the
reservoir's regulated outflow, low in the filling season. RestStrom gives -5.0 to -5.9 % for the comparable scenarios.
The game's rest-of-country cut (`[game] rest_loss_at_strict`) is set to 0.074 and the national seasonal series of the game
(`regions/austria/hydropower_national.csv`) is this run's. The peaking limit keeps the energy and cuts the storage-plant
days above 1:3 from 87 % to 9 %.

### Open points

- The cascades and parallel plants of one reservoir system (Kops, Vermunt, Rodund on one 12 Mm3 reservoir of the Ill) are
  linked by a rule, not by the scheme layout; a table of the schemes (stages, the reservoirs and diversions of each)
  would replace the rule.
- Full-load hours per plant (Malta Hauptstufe is mainly a storage plant with pumps) belong in the national table.
- The per-reservoir operating rules being added in `upstream-calib` enter through the water-body table; the plants read
  the outflow and need no change.
