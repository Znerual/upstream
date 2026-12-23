# 2026-12-23: Economic model: causes of losses and outages of electricity and water

Tables of Austria of 2022, `economy2_check`, section "Nationwide outage". Electricity or water is missing in the whole country at the start of a season; losses over four seasons, million EUR of value added. A day of the undisturbed economy gives 1,107.

| Missing | Days | Direct | Total | Total / direct | By missing inputs | By missing orders |
|---|---:|---:|---:|---:|---:|---:|
| Electricity | 1 | 900 | 994 | 1.10 | 81 | 13 |
| | 2 | 1,800 | 2,199 | 1.22 | 368 | 30 |
| | 7 | 6,301 | 9,489 | 1.51 | 3,047 | 141 |
| Water | 1 | 403 | 412 | 1.02 | 0 | 9 |
| | 2 | 806 | 1,133 | 1.40 | 306 | 20 |
| | 7 | 2,822 | 6,815 | 2.41 | 3,899 | 93 |

**Comparison.** Reichl, Schmidthaler and Schneider give 1,690 million EUR for an outage of 48 h in January in all of Austria, households included (read by the author of `docs/research/blackout.md` on branch `energy/blackstart-1`; the
price year was not checked). The direct loss of two days here is 1,800 million EUR in the economy of 2022 without households. Same order of size; not a fit, no value was changed for it. The weekly steps do not see the hours of an
outage: starting up again and production made up later are missing unless the caller gives the lost output itself.

**Weak points.** The dependence of the industries is expert judgement for the United States of 1991 and for a long outage. The factor for water of 2.4 after a week rests on the critical inputs of the solver and on stocks of 30 days; no
observed case was found to test it.

**Causes.** The parts of the loss of every cell (flood, shortage of water, electricity, water, missing inputs by supplier, missing orders) add up to its loss within 1e-9 of the direct loss, also in the report that names only the larger ones.
The results of the solver without an outage were unchanged at this step: the flood cases of entry 2026-12-23-08 were identical (see the correction below).

## In a game of Austria with outages

Economy, hourly electricity balance and outages on, passive, one seed, 2020 to 2070, one run (`outage_seasons`, package of Austria with `energy/` and `economy/`; switches changed only in a copy of `regions/`). The economic model acts from 2028.

- The outages reach the solver in every season that has one. Two blackouts of 16 hours in 8 states fell into the projection, in summer and autumn 2053:

| Season | Missing electricity | Damage by the outage model | Loss by electricity in the solver |
|---|---:|---:|---:|
| 2053 summer | 75 GWh | 470 million EUR | about 410 |
| 2053 autumn | 91 GWh | 602 million EUR | about 510 |

  The first figure contains households, the second only value added and its season also holds other losses. Both use the same closed hours, so this checks the join and not the size.
- 36 seasons, a save and 4 seasons more: the loaded campaign is identical.
- **Error found and corrected.** Buyers returned to their old suppliers only in seasons without any direct loss. Weather outages close a little somewhere in nearly every season, so the shares of the suppliers drifted for decades: autumn 2054 had a loss of 108 million EUR after a direct one of 0.8. Buyers now return to a supplier as far as it delivers.
  From 2028 to 2070 the total loss over the direct one falls from 1.10 to 0.99. In the 69 seasons with a direct loss below 15 million EUR the loss beyond it goes from +22 million EUR on average (at most +108) to -15 (at most +53); negative means that stocks are refilled.
  The table of the nationwide outage above does not change. Four seasons after a closure of one state move by at most 0.03 (0.13 without spare capacity). The flood cases are therefore no longer identical to entry 2026-12-23-08.
- Not tested: a campaign with orders of the player and all three models to 2100, and more than one seed.
