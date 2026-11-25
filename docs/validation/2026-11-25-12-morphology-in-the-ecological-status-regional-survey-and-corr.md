# 2026-11-25: Morphology in the ecological status: regional survey and corridor index, split on the NGP 2021 water bodies

Branch `sim/accuracy-eco-hydro`; model in `docs/modules/ecology.md`. Follows the entries "Ecological status per water body
against the NGP 2021" (2026-11-25-04) and "Riparian rule" (2026-11-25-06), which left poor and bad status almost never
reproduced because bank and bed works (morphology) were missing.

### Data

| Source | Coverage | Licence | Use |
|---|---|---|---|
| Land Tirol, "Morphologie" (data.gv.at 5d7410c6-..., `data/raw/hymo-tirol`) | 8,457 sections of about 500 m, 4,028 km; bank dynamics (UFERDYNAMIK) and bed dynamics (SOHLDYNAMIK), classes 1 natural to 5 piped or dry | CC BY 4.0 | regional survey |
| Land Salzburg, "NGP: Ufer- und Sohldynamik" (data.gv.at 1c8134f7-..., `data/raw/hymo-salzburg`) | 6,348 sections, 3,118 km; the same classes and four more components | CC BY 4.0 | regional survey |
| Land Oberösterreich, "hydromorphologisch sehr gute Gewässerstrecken" (`data/raw/hymo-ooe`) | 229 reaches, 532 km; only the very good reaches | CC BY 4.0 | class 1 |
| CORINE Land Cover 2018 (Copernicus, `data/raw/corine-at`) | Austria | Copernicus data policy | corridor land cover |
| NGP 2021 water body lines (UBA/BMLUK, CC BY 4.0) | 8,116 bodies | CC BY 4.0 | straightened length |

No national morphology layer is published (data.gv.at, BMLUK open data; checked for all nine provinces: Kärnten, Niederösterreich,
Vorarlberg, Steiermark, Burgenland and Wien publish none; NÖ's "NÖMORPH" is not open). The agent's checks of the
provincial GIS viewers were by catalogue search only.

### Method

`pipeline/ecology_reaches.py --morphology` samples every 100 m: the regional sections snapped to the NGP typology within
100 m (3,986 km of Tirol, 2,668 km of Salzburg, 532 km of Upper Austria on the network), each taking the worse of bank and bed;
the corridor land cover four times 100 m from the river line (north, east, south, west; 40,229 km with land cover, urban
5,273 km and arable 5,295 km weighted by their shares); the straightened length along the water body lines (1 km windows
with a sinuosity below 1.05: 6,513 of 29,607 km). New element **morphology** (`upstream_sim::ecology::Survey::morphology`):
the regional survey's length-weighted mean class where it covers enough of the river, else the corridor index = urban
share + arable share of the corridor + straightened share (0 to 3; the floodplain land-use proxies of hydromorphological
alteration of Grizzetti et al. 2017, Scientific Reports 7, 205, search summary, plus the straightening).

First look per water body (all bodies with a status; means of the index): reported high 0.07, good 0.31, moderate 0.51,
poor 0.66, bad 0.70. Surveyed mean class rounded against the reported class (km): high is found (2,063 of 2,072 km of the
reported high length at class 1), good and moderate overlap, and the reported poor and bad bodies are surveyed no worse
than the moderate ones (mostly classes 2 and 3).

Comparison per water body as in entry -04 (`real_country_ecology_against_the_reported_status`, passive run of the country
package `data/export/austria` of round 8 to 2019, 390 s, quality chain and sediment), split by river, thresholds set on
the training half by the coordinate search of the weighted kappa, the other half reports. Tuned: the index limits of high,
good, moderate and poor (0.4, 1.0, 2.0, 2.0: above 2.0 bad), the mean-class limits of the survey (1.25, 2.5, 4.5, none) and
the survey coverage (a quarter of the river length). A rule "poor from N elements at moderate or worse" (multiple
pressures) was searched on the training half among 2, 3, 4 and off and stayed off; it is not in the model.

### Results (validation half, river km; rows reported, columns simulated)

Without morphology (the model of the riparian entry on the round-8 package):

| Reported \ simulated | high | good | moderate | poor | bad |
|---|---|---|---|---|---|
| high | 1,399 | 878 | 135 | 17 | 0 |
| good | 704 | 2,199 | 1,441 | 54 | 86 |
| moderate | 386 | 1,585 | 4,036 | 193 | 509 |
| poor | 70 | 510 | 930 | 26 | 205 |
| bad | 48 | 156 | 361 | 7 | 60 |

With morphology (limits set on the training half):

| Reported \ simulated | high | good | moderate | poor | bad |
|---|---|---|---|---|---|
| high | 1,353 | 921 | 138 | 17 | 0 |
| good | 398 | 2,191 | 1,754 | 54 | 86 |
| moderate | 151 | 1,401 | 4,452 | 193 | 510 |
| poor | 29 | 234 | 1,244 | 28 | 205 |
| bad | 11 | 149 | 406 | 7 | 60 |

| Measure (share of the length) | Without, training | With, training | Without, validation | With, validation | All moderate |
|---|---|---|---|---|---|
| Same class | 51.1 % | 52.9 % | 48.3 % | 50.6 % | 41.9 % |
| Within one class | 87.9 % | 90.2 % | 85.4 % | 88.8 % | 80.9 % |
| Objective met or missed in both | 75.1 % | 76.6 % | 71.9 % | 74.8 % | 56.8 % |
| Good or better: reported / simulated | 43.1 / 44.4 % | 43.1 / 38.6 % | 43.2 / 49.6 % | 43.2 / 42.8 % | 43.2 / 0 % |
| Weighted kappa | 0.383 | 0.414 | 0.345 | **0.384** | 0 |

Measured water bodies of the validation half (assessment A, 4,473 km): kappa 0.054 -> 0.064. Morphology is set by the
survey on 6,647 km and by the corridor index on 24,310 km; it limits the class on 2,932 km of all water bodies.

### Reading

The element moves water bodies in the right direction where the land beside the river is built on or farmed: high and
good simulated on reported moderate, poor and bad bodies fall from 2,755 to 1,975 km, and the simulated good-or-better
share comes down to the reported one (42.8 against 43.2 %). The held-out weighted kappa rises from 0.345 to 0.384 (training
0.383 to 0.414; the drop from training to validation is 0.03, as before).

Poor and bad are still not reproduced (poor 28 of 1,740 km, bad 60 of 632 km in the validation half). Neither the corridor
index nor the regional survey separates them from moderate: their index is only 0.15 to 0.2 higher on average with a wide
spread, and the surveyed classes of the poor and bad Alpine bodies are no worse than those of the moderate ones. The
weighted kappa then prefers calling them moderate; a cumulative rule did not help. The NGP class of those bodies rests on
the fish index, which reacts to the combination of bed works, impoundment, barriers and habitat loss along the lowland
streams; the open data describe the land beside the river, not the bed. A national bank and bed survey, or the per-body
pressure tables of the NGP with a licence that allows use (the BMLUK tables state none), would be the next step.

Not changed: the earlier thresholds (continuity, impoundment, surveyed reaches, main-river share) kept their values in
the search. The game package gains the columns when the `ecology` and `display` steps are rerun (`reaches.csv` with
`morph_1_km` to `straight_km`); without them the element is left out.
