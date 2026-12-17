# 2026-12-16: Collapse of the Atlantic circulation in the sandbox: pattern, climate of the Ybbs and the country, unchanged campaigns

Question: does the sandbox collapse (`docs/modules/climate-game.md`, section 3) change temperature, precipitation, snow, runoff and
supply as published model runs do, and do campaigns and scenarios stay as they were?

**1. Pattern against independent runs** (change for the loss of the whole circulation, country box). Fitted on NAHosMIP
(CanESM5, HadGEM3-GC31-LL, IPSL-CM6A-LR, MPI-ESM1-2-LR; per-model table in the module page). CESM1 (van Westen et al. 2025) is not in
the fit:

| Half year | Pattern | CESM1, mean of three pairs | CESM1, range of the pairs |
|---|---|---|---|
| October to March | -3.6 K, -15 % | -5.5 K, -11 % | -4.8 to -6.5 K, -10 to -13 % |
| April to September | -2.3 K, -19 % | -2.5 K, -27 % | -1.8 to -3.5 K, -21 to -30 % |

The pattern is milder than CESM1 in winter and wetter in summer. For scale: storyline runs at 2 K of warming with two further
models (HadGEM3-GC31-MM, MPI-ESM1-2-HR; doi:10.5281/zenodo.24954407) cool western and central Europe by 2.3 and 2.5 K in the annual
mean for their own loss.

**2. In the game.** `examples/amoc_run.rs`, sandbox with and without a collapse, same seed and weather, no decisions. Change with the
collapse; snow is the share of the precipitation, flows are those of the gauge, delivered the share of the water demand.

Full collapse (100 %, onset 1950) on the record weather of 2001 to 2023:

| Season | K | Precipitation | Snow share | Evapotranspiration | Runoff | Low flow (5 %) | High flow (99 %) |
|---|---|---|---|---|---|---|---|
| Opponitz DJF | -3.8 | -11 % | 52 to 88 % | -38 % | -63 % | -37 % | -72 % |
| Opponitz MAM | -3.1 | -24 % | 10 to 27 % | -8 % | +8 % | -43 % | -9 % |
| Opponitz JJA | -1.8 | -16 % | 0 | 0 % | -21 % | -17 % | -26 % |
| Opponitz SON | -3.0 | -17 % | 9 to 24 % | -10 % | -29 % | -23 % | -34 % |
| Opponitz year | -2.9 | -17 % | 16 to 32 % | -7 % | -22 % | -30 % | -33 % |
| Greimpersdorf DJF | -3.8 | -11 % | 50 to 84 % | -31 % | -59 % | -38 % | -60 % |
| Greimpersdorf MAM | -3.1 | -24 % | 9 to 24 % | -6 % | +9 % | -26 % | -24 % |
| Greimpersdorf JJA | -1.8 | -16 % | 0 | -2 % | -24 % | -21 % | -32 % |
| Greimpersdorf SON | -3.0 | -17 % | 8 to 22 % | -8 % | -31 % | -26 % | -41 % |
| Greimpersdorf year | -2.9 | -17 % | 15 to 29 % | -6 % | -25 % | -27 % | -38 % |

80 % lost, onset 2030, SSP2-4.5, generated weather of 2071 to 2100, seeds 1 to 3 (a part of the loss is in the warming patterns):

| Season | K | Precipitation | Snow share | Runoff | Low flow (5 %) |
|---|---|---|---|---|---|
| Opponitz DJF / JJA / year | -2.4 / -1.2 / -1.8 | -7 / -10 / -11 % | year 8 to 16 % | -29 / -19 / -16 % | -24 / -15 / -16 % |
| Greimpersdorf DJF / JJA / year | -2.4 / -1.2 / -1.8 | -7 / -10 / -11 % | year 7 to 14 % | -21 / -21 / -17 % | -20 / -17 / -13 % |

Supply: at Opponitz nothing is missing with or without. At Greimpersdorf the summer demand delivered falls from 75.6 to 71.3 % on the
record weather and from 73.4 to 69.9 % under SSP2-4.5.

**The country** (package `austria`, run of 2026-12-17 after the flood-peak change; full collapse, onset 1950, record weather of 2001 to 2010,
seed 1). Area means over all units, the units abroad included; delivered is the share of the demand:

| Season | K | Precipitation | Snow share | Evapotranspiration | Runoff | Low flow (5 %) | High flow (99 %) | Delivered |
|---|---|---|---|---|---|---|---|---|
| DJF | -3.8 | -9 % | 62 to 90 % | -24 % | -39 % | -31 % | -43 % | 100 % in both |
| MAM | -3.1 | -24 % | 17 to 33 % | -7 % | -17 % | -36 % | -11 % | 98.2 to 97.7 % |
| JJA | -1.8 | -16 % | 0 to 1 % | -6 % | -7 % | -11 % | -17 % | 86.6 to 84.5 % |
| SON | -3.0 | -16 % | 16 to 31 % | -10 % | -27 % | -22 % | -31 % | 100 % in both |
| year | -2.9 | -16 % | 19 to 32 % | -8 % | -20 % | -24 % | -23 % | 96.2 to 95.5 % |

The country loses less runoff in summer than the Ybbs, because the snow of the high Alps melts later (summer melt 8 to 34 mm). In spring
it loses runoff where the Ybbs gains some.

**3. Against the literature.**

- Temperature and precipitation of the game equal the pattern to 0.1 K and 1 % in every season: the term arrives where it should.
- Snow: more of it and a later melt, as Jackson et al. (2015, Climate Dynamics 45, 3299-3316) describe for central Europe. Melt
  moves from winter to spring, which is why the spring runoff does not fall although the spring loses most precipitation.
- Runoff: Jackson et al. give 30 to 80 % less flow for rivers of central and eastern Europe in one model. The game has
  22 to 25 % for the full loss on the wet Ybbs and 20 % for the country, which is below that range. A wet mountain catchment has to
  respond less than the Danube plain, but the difference also reflects the milder drying of the pattern.
- The flood design statistics do not follow the collapse, so the fall of the high flows is not seen by the flood works.

**4. Campaigns and scenarios are unchanged.** `save_check compare` of the base commit (c8735a7) and of this branch, with laws, orders,
research and a save on the way; checksums of the daily outflow of every unit, the country state, the score and the facts:

| Package | Run | Seasons | Result |
|---|---|---|---|
| `ybbs-opponitz` | campaign to 2100 | 594 (to 2098) | identical |
| `ybbs-greimpersdorf` | campaign to 2100 | 594 (to 2098) | identical |
| `ybbs-greimpersdorf` | scenario drought-2003 | 12 | identical |
| `austria` | campaign to 2100 | 11 | identical |

A save written by the base commit (sandbox, `ybbs-opponitz`) loads without a collapse and plays 60 seasons to the same checksums.
The checksum of the whole saved state differs, because the save has a new field.

**Limits.** One pattern for the whole country box. The response is taken as linear in the share lost; the models behind it lost 42 to
64 %. Humidity, radiation and wind come from one model. The day-to-day variability does not change, although the storyline runs
cool the coldest nights about twice as much as the mean.
