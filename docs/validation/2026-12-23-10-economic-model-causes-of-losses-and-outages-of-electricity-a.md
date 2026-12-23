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
The results of the solver without an outage are unchanged: the flood cases of entry 2026-12-23-08 are identical.
