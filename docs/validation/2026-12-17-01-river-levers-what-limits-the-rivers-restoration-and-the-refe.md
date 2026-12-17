# 2026-12-17: River levers: what limits the rivers, restoration, and the reference script

Question: with every present lever the ecology index of the Ybbs rose by 0.007 only. What limits the reaches, which honest lever is
missing, and what does a script reach that uses the levers as a good player would?

**What limits the class** (`UPSTREAM_RUNS_REACHES=1` of `modes_run`, seed 1, share of the river length at the end of the run; "all" is
every law in full, fish passes, wastewater plants and strips with a debt limit of 2 % of the GDP, before this change):

| | Opponitz passive | all | Greimpersdorf passive | all | Austria 1991 passive | all |
|---|---:|---:|---:|---:|---:|---:|
| good, floodplain alone | 47.5 % | 50.6 % | 19.2 % | 29.3 % | 3.8 % | 4.0 % |
| good, pressure index (and floodplain) | 15.8 % | 15.8 % | 24.8 % | 27.7 % | | 3.9 % |
| moderate, pressure index alone | 36.7 % | 33.6 % | 53.2 % | 32.7 % | 35.2 % | 41.2 % |
| mean ecology index | 0.658 | 0.665 | 0.616 | 0.664 | 0.533 | 0.558 |

The worst element sets the class. Fish passes raise the pressure index of many reaches to high, and the diked floodplain, which no script had
touched, keeps them at good. The moderate reaches are held by the built-up corridor, the diversions and the impoundments.

**Restoration** (`docs/modules/river-restoration.md`): the new work lowers the terms of the straightened and built banks. A static count
on the survey tables (all passes, laws and restorations, without the floodplain) gave its ceiling before it was built:

| Ecology index, pressure index alone | Opponitz | Greimpersdorf | Austria |
|---|---:|---:|---:|
| nothing | 0.777 | 0.665 | 0.581 |
| passes and laws | 0.792 | 0.735 | 0.664 |
| and restoration, response 0.5 | 0.792 | 0.742 | 0.680 |
| and restoration, response 0.67 | 0.808 | 0.748 | 0.686 |
| and restoration, full response | 0.843 | 0.762 | 0.697 |

**In play** (seed 1 to 2100) restoration adds nothing on Opponitz and 0.005 on Greimpersdorf; the reconnected floodplain adds 0.076 and 0.054, the fish
passes 0.013 and 0.062. The restoration is a lever of single reaches, not of a country, as its literature says: 1 of 24 restored German sections
reached good status (Haase et al. 2013).

**The reference script** (`docs/modules/modes.md`, The reference script), seeds 1 to 3 on the Ybbs, seed 1 on Austria:

| | Index passive | script before | now | Standing before | now |
|---|---:|---:|---:|---:|---:|
| Opponitz to 2100 | 0.658 | 0.665 | 0.740 | 48.0 | 59.5 |
| Greimpersdorf to 2100 | 0.616 | 0.664 | 0.726 | 46.4 | 59.6 |
| Austria to 2000 | @AEP@ | @AEO@ | 0.562 | @ASO@ | 54.8 |

**Scenarios** with the new script (seed 1, debt limit 0.1 % of the GDP, `laws,rivers,health,supply`, floods with `laws,floods`). The targets of
`scenarios.toml` are unchanged:

@SC@

**Limits.** The response share is derived from success counts, not measured as a change of class. The floodplain element counts
every reach as diked, also brooks in forest, so the gain of the reconnection is an upper bound there. Nothing here was compared with
observed status after a restoration: the open data hold no such series.
