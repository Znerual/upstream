# 2026-11-23: the corrected chain in the game, campaign to 2100 (Ybbs at Opponitz)

The game's post-2023 weather and the previews use the chain of the offline climate-response experiments
(`docs/modules/climate-game.md`): 15-model monthly pattern, closure on the record (heavy-day share per unit and month in
`climate/heavy_share.csv`), conservation of the true precipitation across the gauge corrections (`land_params.csv`), humidity,
solar radiation and wind sensitivities, CO2 from the game's FaIR state. The test `sim/upstream-cli/tests/game_equivalence.rs`
shows that the game and `upstream-cli climate perturb` give the same perturbed forcing bit for bit (constant 2 K and game year 2050).

Campaign 1950 to 2100 under the default scenario (placeholder baseline, no player action; 2.54 K and 549 ppm in 2100),
package `data/export/ybbs-opponitz-climwire` with the land-cover layer, waterbodies and the rest of the landscape (the offline
table is the lumped basin without them), five seeds (`UPSTREAM_SEED` 0 to 4; `UPSTREAM_SMOKE_DUMP` of
`frontend/scripts/smoke_climate.gd` writes the seasons and daily discharge). Changes of the 2071-2100 mean (global warming
+1.47 K against 1991-2020, CO2 533 ppm), mean of the seeds (standard deviation between seeds):

| Quantity | against 1991-2020 | against the same weather without warming |
|---|---|---|
| Mean discharge | -7.4 % (3.0) | -2.4 % (0.2) |
| MAM7 | -6.7 % (3.4) | -3.9 % (0.8) |
| Evapotranspiration | +7.4 % (0.8) | +8.0 % (0.2) |
| Precipitation | -2.3 % (2.1) | +1.0 % (0.1) |
| Winter / spring / summer / autumn discharge | +31 / -25 / -12 / -11 % | +21 / -13 / -11 / -3 % |

The second column is a control campaign with the same seed and a zero pattern (the generator's weather is identical, so the
difference is the warming and the CO2 effect alone). The first column also contains the weather generator's own bias: its
precipitation runs 2 to 5 % below the record mean in these decades (known limit, `weather-generator.md`), which lowers
discharge by about 5 % with it. Consistency with the offline table (Greimpersdorf, +1 K at 500 ppm: Q -2.8 %, MAM7 -2.8 %, ET +5.5 %;
+2 K at 600 ppm: Q -5.9 %, MAM7 -9.4 %, ET +11.7 %; linear at +1.47 K: Q -4.3 %, MAM7 -6.1 %, ET +8.6 %): evapotranspiration
(+8.0 %), precipitation (+1.0 % against +1.0 %) and the seasonal pattern (winter up, spring and summer down) agree;
discharge and MAM7 fall less in the game (-2.4 % and -3.9 % against -4.3 % and -6.1 %). Reasons not separated here: the other
catchment (Opponitz, 507 km2, wetter) and its land-cover layer, glaciers and water bodies, the lower CO2 (533 against about
550 ppm), a transient run against an equilibrium experiment. The earlier chain (a package without the two new files, 4-model
pattern, no closure) gave -3.7 to -5.2 % discharge against 1991-2020 for the default seed, with ET +5.6 to +6.4 %.
