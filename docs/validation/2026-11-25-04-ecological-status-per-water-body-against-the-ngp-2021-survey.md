# 2026-11-25: Ecological status per water body against the NGP 2021 (survey, sediment, quality chain, split-sample)

Accuracy round of roadmap item 17 on branch `sim/river-ecology`; model in `docs/modules/ecology.md`. Replaces the
comparison per unit of the entry "Ecological status of the rivers against the NGP 2021 classification" (same day).

### Setup

- **Simulation**: a country package of the calibrated 1,216-unit set (`data/export/austria-full`, an overlay of the
  package of `sim/country-calibration` with its lakes and reservoirs) with the land cover, the quality chain (loads of
  1,123 wastewater plants, land use, Eurostat surplus, OSM roads), the sediment layer of `upstream-erosion`, the 169
  hydropower plants of the calibrated hydropower run and the NGP 2021 survey. Played passively from 1950 to the end of
  2019 with the ecology model (346 s). The status is the class of the last four seasons.
- **Survey** (`pipeline/ecology_reaches.py`; Umweltbundesamt / BMLUK, NGP 2021, data.gv.at, CC BY 4.0): typology
  network 40,243 km, of it 26,206 km in a fish region; 64,476 barriers without the natural obstacles (61 not on the
  network); significant impoundments 1,227 km; residual-flow reaches 4,690 km; hydropeaking reaches 989 km.
- **Reported**: the ecological status or potential of the NGP 2021 river water bodies (potential good or better counted
  as good, moderate or worse as moderate), parsed from the BMLUK tables (validation only, not shipped; licence in
  `data/raw/wisa-ecostatus/SOURCE.txt`). 7,997 water bodies with a status, 7,825 of them on the player's units
  (30,956 km).
- **Per water body**: each body takes the simulated elements of the unit that holds most of its length and its own
  survey (fish region, barriers, impoundments, surveyed residual-flow and peaking reaches). A body whose catchment is
  below 0.9 of the catchment at the unit's outlet is a side stream: it takes only the diffuse elements of the unit
  (nutrients, fine sediment), not the flow, plants, temperature and floodplain of the unit's main river.
- **Split**: by river (the first six digits of the water body number, a hash decides the half), so that a river stays in
  one half: training half 14,964 km, validation half 15,992 km. Tuned on the training half by a coordinate search of the
  weighted kappa (linear weights; agreement beyond chance): the barrier weight of the small fish regions, the
  continuity density limits, the impoundment share limits, the minimum share of a surveyed reach and the main-river
  share. The figures below for "after" are from the validation half.

### Changes of the model in this round

1. Fine sediment: annual mean suspended sediment above a reference run with the fields under grassland cover, classes
   5 / 25 / 80 / 400 mg/L (CCME 1999; EIFAC 1964).
2. Hydromorphology: impoundment as its own element (significant impoundments of the NGP), surveyed residual-flow and
   hydropeaking reaches. The national morphological pressure layer (bank and bed works) is not open data (data.gv.at
   has three provinces only), so it is not used.
3. Barriers: only those in the fish regions count, weighted by the fish region of their segment, per km of fish river
   (the inverse of the mean free-flowing distance); the fish region of every reach from the typology.
4. The general physico-chemical elements (temperature, nutrients) set high, good or moderate only (WFD Annex V 1.2;
   CIS Guidance No. 13). Comparison per water body; the quality chain and the water bodies in the country run.

### Results (validation half, river km; rows reported, columns simulated)

Before (the earlier model, unit classes put on the water bodies):

| Reported \ simulated | high | good | moderate | poor | bad |
|---|---|---|---|---|---|
| high | 0 | 707 | 989 | 567 | 167 |
| good | 0 | 859 | 1,954 | 1,197 | 473 |
| moderate | 0 | 782 | 3,064 | 2,032 | 829 |
| poor | 0 | 244 | 696 | 492 | 309 |
| bad | 0 | 75 | 256 | 160 | 141 |

New elements with the published and first-estimate thresholds (before tuning; main-river share 0.5):

| Reported \ simulated | high | good | moderate | poor | bad |
|---|---|---|---|---|---|
| high | 1,224 | 933 | 194 | 73 | 6 |
| good | 604 | 1,652 | 1,395 | 503 | 328 |
| moderate | 351 | 818 | 2,455 | 1,907 | 1,177 |
| poor | 52 | 348 | 685 | 346 | 309 |
| bad | 17 | 120 | 335 | 79 | 82 |

After (thresholds set on the training half, now in `regions/common/ecology.toml`):

| Reported \ simulated | high | good | moderate | poor | bad |
|---|---|---|---|---|---|
| high | 1,254 | 1,002 | 174 | 0 | 0 |
| good | 674 | 2,030 | 1,646 | 47 | 86 |
| moderate | 369 | 1,332 | 4,240 | 258 | 509 |
| poor | 70 | 393 | 1,024 | 49 | 205 |
| bad | 48 | 123 | 399 | 1 | 60 |

| Measure (share of the length) | Before | New, untuned | After, training half | After, validation half | All moderate (reference) |
|---|---|---|---|---|---|
| Same class | 28.5 % | 36.0 % | 51.2 % | 47.7 % | 41.9 % |
| Within one class | 70.0 % | 78.1 % | 88.0 % | 86.1 % | 80.9 % |
| Objective met or missed in both | 59.7 % | 73.7 % | 75.4 % | 73.2 % | 56.8 % |
| Good or better: reported / simulated | 43.2 / 16.7 % | 43.2 / 38.3 % | 43.1 / 42.7 % | 43.2 / 45.6 % | 43.2 / 0 % |
| Weighted kappa | 0.067 | 0.278 | 0.382 | 0.343 | 0 |

The measured water bodies alone (assessment type A, validation half, 4,473 km, 91 % of them moderate or worse): same
class 42.2 %, weighted kappa 0.055 (before 41.7 %, 0.117).

Tuned values: barrier weight 0.25 in the headwater and lowland-brook regions (codes 10, 30, 35, 45), 1 elsewhere;
continuity good up to 0.2 weighted open barriers per km of fish river, moderate above (no poor or bad from barriers);
impoundment good up to 5 % of the fish river, moderate above; surveyed reaches count from 10 % of the river length;
main-river share 0.9. Limiting elements over all water bodies (km): nutrients 12,111, continuity 9,009, residual flow
4,429, fine sediment 1,444, impoundment 1,172, water temperature 1,085, floodplain 778, hydropeaking 740, flow regime
187.

### Reading

The class per water body is right for 48 % of the length of the validation half against 29 % before, and the weighted
kappa rises from 0.07 to 0.34: a fair agreement beyond chance, above the reference of calling every water body
moderate (42 %, kappa 0). Most of the gain comes from four changes that are rules rather than fits: the high class
becomes reachable (no barrier, impoundment or surveyed pressure in the fish regions, and the simulated river elements
only on the main river), the physico-chemical cap at moderate, the barriers counted in the fish regions only, and the
surveyed residual-flow reaches. The tuning on the training half adds about 12 points on the validation half; the drop
from the training to the validation half is 3.5 points (kappa 0.04).

Poor and bad stay weak: the model calls 3 % of the reported poor length and 9 % of the bad length right (most of
both it calls moderate). The rules
that remain (no poor or bad from continuity, impoundment or the physico-chemical elements) leave poor and bad to the
flow regime, residual flow, peaking and fine sediment, and the reported poor and bad water bodies are mostly lowland
streams whose main pressure is morphology (straightened and fixed beds), which the open data does not hold. The
measured water bodies, chosen at pressure points, are almost all moderate or worse; among them the model separates
little (kappa 0.06).

### Open points

- The national morphological pressure layer (bank and bed works) if BMLUK publishes it; the regional layers of Tyrol,
  Salzburg and Upper Austria (CC BY 4.0) cover too little to fit.
- The fish-region code table of the typology is inferred (`ecology.toml`); a published key would remove that doubt.
- Distance to the next barrier along the network and the habitat upstream of a barrier instead of the density per
  unit or water body.
- Side streams have no simulated flow or temperature of their own (one river per unit).
