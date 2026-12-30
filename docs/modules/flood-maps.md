# Flood maps and flood damage by land use

Status (2026-12-19): the maps give the flood-zone people of the levee quote and of the analysis measure and the mapped
area of a unit; the flood damage stays with the power law of `docs/modules/society.md` (`[flood] map_damage = false`),
because the maps with the protection per unit miss the 2013 loss by a factor of twelve (section 5, decision rule). A second
round (2026-12-28, section 8) explained the factor and tested a model of three parts on ten held-out floods; it failed, and
nothing changed in the game. A third round (2026-12-30, section 9) on the better flood peaks failed at the known floods already;
the new unseen data were left closed for a later round.

Code: `sim/upstream-game/src/flood_maps.rs` (the table and the damage), `mandatory::flood_damage` (the damage of a flood
site), `sim/upstream-godot/src/actions/flood_maps.rs` (loading, flood sites of a season, flood-zone people),
`sim/upstream-cli/src/flood_cmd.rs` (overlay), `pipeline/flood_hazard_maps.py` (cut of the maps), step `flood` of
`pipeline/build_region.py` and `pipeline/build_country.py`. Tables: `regions/austria/flood_maps.toml`,
`regions/common/flood_damage.toml`, `regions/common/flood_damage_corine.csv`, `[flood_assets]` of
`regions/austria/society.toml`, `[flood] map_onset_years` and `map_damage` of `regions/common/rules.toml`, `[protection]`
of `regions/austria/flood_maps.toml` (`pipeline/flood_protection_maps.py`, `upstream-cli flood protection`). Validation:
`sim/upstream-godot/examples/flood_record_damage.rs`, `docs/validation.md` (2026-12-19). Units: km2, m, m2, million EUR
at 2020 prices.

## 1. Why

The flood repair of the water fund came from a power law: a depth over the protection `2 m * ((Q / Q_p)^0.6 - 1)`, the
people of the unit times the national share of people in the flood zone of the return period, 60,000 EUR a person and a
JRC depth-damage factor (`docs/modules/society.md`, Mandatory costs). The value per person was fitted to the mean annual
damage, and no part of it knows where a unit's houses stand. With flood maps the damage of a unit comes from the area,
depth and land use that its river floods at a given return period, so levees, polders, reconnected floodplains and land
use act through the same quantities as in a flood-risk study (EAD from hazard, exposure and vulnerability; Huizinga et
al. 2017; Dottori et al. 2022).

## 2. Data

- **Hazard**: JRC European river flood hazard maps (Dottori et al. 2022, ESSD 14, 1549-1569; CC BY 4.0), water depth at
  100 m (EPSG:3035) for the return periods 10, 20, 50, 100, 200 and 500 years. The maps are undefended (no levees) and
  cover rivers with an upstream area above about 150 km2; smaller streams and torrents are not mapped.
- **Land use**: the last CORINE survey of the land-cover step (`corine-at`, 2018, CC BY 4.0) on the terrain grid, mapped
  to five damage classes by `flood_damage_corine.csv` (111 and 112 residential; 121 half commercial, half industrial;
  122 and 124 roads; 123 industrial; 211 to 244 agriculture). Units abroad have no Austrian CORINE and count no assets
  (the game charges no foreign unit).
- **People**: the GHS-POP epoch 2020 of the population step (JRC, CC BY 4.0).
- **Damage functions**: the European curves of the JRC depth-damage database (Huizinga, de Moel and Szewczyk 2017,
  JRC105688, spreadsheet of October 2017), factor 0 to 1 of the maximum damage at 0.5 to 6 m.
- **Maximum damage**: the land-use based values of Austria in the same database (2010 EUR per m2: residential 163.21,
  commercial 338.30, industrial 273.24, roads 25.47 scaled to Austria by the GDP-per-capita ratio of the database,
  agriculture 1,342.84 EUR per ha), brought to 2020 prices with the AMECO GDP deflator of Austria (factor 1.2021):
  196.2, 406.7, 328.5, 33.0 and 0.161 EUR per m2.

## 3. Pipeline

`flood_hazard_maps.py` reads the zips of `data/raw/jrc-flood-hazard` and cuts each map to the window of the terrain grid
at its own resolution (`flood/jrc-efas/rp<NNN>.bin`, float32, with `hazard.json`). `upstream-cli flood exposure`
samples the coarser of the two grids at the cell centres of the finer one and sums per unit and return period:

| Column | Meaning |
|---|---|
| `area_km2` | inundated area |
| `depth_m` | mean depth of the inundated cells |
| `people_share` | share of the unit's GHS-POP people in inundated cells |
| `damage_m2_<class>` | sum over the inundated cells of the class of `cell area * D_class(depth)` (damage-equivalent area) |

The table goes into the package as `flood/exposure.csv` (manifest section `flood_maps`); the step re-ships the flood
record (`export_flood_cache`) because the record key changes with every package file. Austria (909 units): 2,966 rows,
150 kB; Ybbs at Opponitz: 7 rows (the Ybbs above Opponitz is mostly below the mapped size).

## 4. Damage

For a unit with a peak `Q` of return period `T` (the unit's GEV, `docs/modules/society.md`):

1. **Footprint** at `T`: linear in `ln T` between the mapped return periods, falling linearly in `ln T` to zero at the
   bankfull onset `T_0 = 1.5` years (`map_onset_years`; the mean annual flood of a GEV is near 2.3 years, the bankfull
   flow near 1.5 years, Leopold, Wolman and Miller 1964) below the first map, the 500-year map above it.
2. **Protection**: the share `1 - cover` of the unit is protected to the unit's own standard `T_base` in the game year
   (`flood/protection.csv`, below; without it the country's `flood_protection_years`, Austria 30, estimated), the share
   `cover` (levee projects of the player, condition-weighted, of the people of the mapped 100-year
   zone) to the design `T_d = 100` years or `T_base` if higher. Flooded share
   `f = (1 - cover) [T > T_base] + cover [T > max(T_d, T_base)]`: a protection
   that is overtopped floods its whole undefended footprint (the maps are undefended).
3. **Damage** `= f * sum_c A_c(T) * v_c * s * GDP_t / GDP_2010` with `A_c` the damage-equivalent area, `v_c` the
   maximum damage, `s` the catchment scale of the flood (`1 + (k - 1) * 0.2`, 1 for a country package) and the real GDP
   of the game year over that of 2010 (353,482 MEUR at 2020 prices) for the growth of the asset stock. People flooded
   `= f * P * people_share(T)`. Fund share, insurance and Katastrophenfonds shares, approval and output effects are
   those of the power law.

**Protection per unit** (`[protection]` of `regions/austria/flood_maps.toml`): the FLOPROS merged layer (Scussolini et
al. 2016, river standard `MerL_Riv` of the first sub-national unit; Austrian states) that holds most of the unit's people,
for all years: 100 years in Vorarlberg, Tirol, Salzburg, Kaernten, Steiermark and Burgenland, 1,000 years in Ober- and
Niederoesterreich and Wien (the design-layer maximum of the Danube with its hydropower dams and of Vienna). Dated places
replace it in the unit under them: Machland Nord (Mauthausen to Grein, units 419, 420 and 466 of the country package)
the bankfull flow until 2011 and 100 years from 2012 (dam built 2009 to 2012, Land Oberoesterreich); the Danube in
Vienna (units 389 and 432) 10,000 years from 1988 (Neue Donau relief channel 1972 to 1988 for 14,000 m3/s, Stadt Wien;
FLOPROS design layer). Country package: 375 units at 100 years, 108 at 1,000; the Ybbs units lie in Niederoesterreich
(1,000 years). No value was fitted to recorded losses.

**Switch** `[flood] map_damage`: `true` values the damage of the mapped units on the maps; `false` (the default since
the decision rule below) keeps the power law for the damage and uses the maps only for the flood-zone people of the
levee quote and the levee cover, the analysis measure `flood_zone` and the mapped area (`flood_zone_km2`).

Reservoirs, polders and reconnected floodplains lower `Q` and therefore `T` and the footprint; levees raise the
protection of their share; land use enters through the classes (fewer houses in the zone, less damage). Without
`flood/exposure.csv` a package keeps the power law unchanged. The flood-zone people of the levee quote and of the
analysis measure `flood_zone` come from the maps' 100-year zone when the package has them. A unit without rows in the
table (streams below the mapped size) keeps the power law and the national flood-zone shares (`FloodMaps::covers`);
Austria: 499 of the 909 units are on the maps, the Ybbs at Greimpersdorf 7 of 38, at Opponitz 2 of 23.

## 5. Validation (`docs/validation.md`, 2026-12-19)

`flood_record_damage` replays the 74 annual maxima (1950-2023) of the country package's flood record per unit with both
models (passive player, no levees, real GDP). Recorded losses at 2020 prices: 2002 about 4.0 bn EUR (2.9 bn nominal,
WIFO; EUSF aid of 134 MEUR consistent), 2005 about 0.78 bn (EUSF aid 14.8 MEUR at the 2.5 % rate, 592 MEUR nominal),
2013 0.99 bn (866 MEUR, EUSF), mean 240 to 285 MEUR a year (Rechnungshof 2025/35).

| Model | 2002 | 2005 | 2013 | Mean 1950-2023 |
|---|---|---|---|---|
| power law (`T_base` 30) | 2,472 (-39 %) | 139 (-82 %) | 1,259 (+28 %) | 175 |
| flood maps, `T_base` 30 | 20,392 (+407 %) | 1,077 (+39 %) | 21,983 (+2,132 %) | 1,099 |
| flood maps, `T_base` 80 (sensitivity) | 1,556 (-61 %) | 502 (-35 %) | 12,516 (+1,171 %) | 393 |
| flood maps, `T_base` 100 (sensitivity) | 1,466 (-64 %) | 499 (-36 %) | 1 (-100 %) | 177 |
| flood maps, protection per unit (FLOPROS and dated places) | 3,544 (x 0.88) | 754 (x 0.97) | 80 (x 0.08) | 367 (x 1.3 to 1.5) |

The flood-map rows value the units off the maps (no rows in the table) with the power law, as the game does.
With the game's protection of 30 years the maps overestimate the mean four times and the large events five to twenty
times: the overtopped units flood their whole undefended footprint, and the Danube units (an HQ100 footprint of 2 to 4
bn EUR each) dominate. FLOPROS (Scussolini et al. 2016) gives 100 years for the Austrian design and urban policy
layers, 30 years for rural policy and 48 to 146 years (area mean 80) in the model layer; the two uniform sensitivity
rows use those values and are not fitted.

**Decision rule** (fixed by the user on 2026-12-19 before the per-unit run): the maps become the damage default only if
each of 2002, 2005 and 2013 lies within a factor of about 2 of the recorded loss and the 1950-2023 mean within a factor
of 2. With the protection per unit 2002 and 2005 agree (0.88 and 0.97 times the record) and the mean is 1.3 to 1.5
times the Rechnungshof range, but 2013 is 0.08 times the record: the 1,000 years of the merged layer for Upper and
Lower Austria keep the Danube units dry, while the 2013 flood did great damage in places without such protection (the
Eferding basin upstream of Linz, Land Oberoesterreich 2023). The rule is not met; the power law stays the damage default (`map_damage =
false`). No value was changed after the comparison.

## 6. Tests

`flood_maps::tests` (parse, interpolation in `ln T`, monotonic footprint), `mandatory::tests::mapped_damage_follows_the_footprint_and_the_asset_values`,
`mandatory::tests::levees_and_lower_peaks_reduce_the_mapped_damage`, `actions::flood_maps_tests` (the season loop values
its floods on the maps; levees keep the mapped zone dry up to the design flood and are overtopped above it; a package
without the table keeps the power law; the unit's own protection follows its years; `map_damage = false` keeps the
power law for the damage and the maps for the zone), `flood_maps::tests::protection_follows_the_years_of_its_rows`,
`flood_cmd::tests` (overlay and tally; the standard of most people and the dated places).

## 7. Limits

- Undefended maps with a single protection level per share of a unit: a real dike breach or a partial overtopping is not
  resolved. The protection per unit is the state-wide FLOPROS value of about 2015 except at the dated places; the
  protection built after 2002 and 2013 elsewhere (Wachau, Eferding basin, Linz) and the lower standards before it are
  not dated in the table.
- Streams below about 150 km2 and torrents are not mapped: a unit without rows in the table keeps the power law
  (`FloodMaps::covers`); a unit with a small mapped tributary but an unmapped main stream is undervalued.
- One return period per unit: a tributary of the unit floods with the return period of the outlet peak.
- Asset values are land-use averages; deep alpine valley floors (depths of 10 to 35 m in the maps) saturate the curves.

## 8. Second round (2026-12-28): diagnosis, model of three parts, protocol

### 8.1 Where the factor of twelve comes from (no fitting)

Package of main 38a5afde, June 2013, million EUR at 2020 prices. Recorded 985 (866 nominal, EU Solidarity Fund). The maps
with the FLOPROS standards give 43 on the mapped units and the power law 92 off them, 135 in all (0.14 of the record; 80 on
19 December 2026 with the older flood record). Missing: 850.

| Part | MEUR | Share of the missing | Evidence |
|---|---|---|---|
| Protection standard on the Danube | 315 | 37 % | recorded loss along the Danube 276.8 MEUR nominal (event documentation 2013, part 5, table 8-1); the maps give about nothing, because FLOPROS sets 1,000 years for the whole of Upper and Lower Austria |
| Comparison: infrastructure off the Danube that no JRC class holds (rail, protection works, waterways, forest roads, energy) | about 194 | 23 % | the sectors of the 866 MEUR (part 1 of the documentation) |
| Rivers below their state-wide 100 or 1,000 years, and small rivers off the Danube | about 341 | 40 % | the rest; the ministry lists 2,654 km of risk areas, 12 % without protection against even the 30-year flood |

Not the cause: the **return period** (simulated 80 to 118 years on the Danube, as recorded; twice the return period gives
3,077, half gives 0: the result hangs on a step); the **exposure** (913,000 people against 957,000); the **depth-damage
functions**, which err the other way (54,000 to 66,000 EUR per flooded person; the undefended Danube footprint of 2013 holds
17,174 MEUR, 4,285 in Upper Austria without the protected Machland, against 315 recorded on the whole river).

A second fault concerns every event: the simulated peaks. At 190 eHYD gauges (daily means, one GEV shape) the gauges above
the 30-year flood number, observed / simulated: 2002 36 / 33, 2005 18 / 7 (Tyrol 9 / 1), 2009 6 / 18, 2013 36 / 30.

### 8.2 Data added

- Protection per unit at the end of 2011: maps "bestehender Hochwasserschutz" of the areas of potential significant flood
  risk, 22 December 2011 (BMLFUW, three sheets 1:250,000; protected to HQ30 or more along the whole area, in parts, not).
  The lines were read from the georeferenced sheets as river km per unit (2,665 km against 2,654 published; 316 km without
  protection against 311). Protected share = whole + half of "in parts"; 1 in a unit without a risk area. No licence is
  stated; only a share per unit would ship.
- People in the red and yellow torrent zones of the hazard zone plans (WLV_GZP, 51,866 zones, 307,000 people; "no conditions
  apply", CREDITS flag 27), and the event cadastre of the control service (rate of events by return period, 8,190 events).
- Torrent damage by year and Land 1972 to 2004 (Oberndorfer et al. 2007 in WIFO 2009, quoted): 33 MEUR a year at 2020
  prices, 127 in 2002. Torrents are about 3 % of the loss of 2002.

### 8.3 Model (form 4)

With `W` the real GDP over that of 2010, `T` the return period of the unit's peak, `P` its people and `F(T; S) =
Phi(ln(T / S) / sigma)`:

- River: `kappa W D_JRC(T) [ (1 - c) F(T; S0) + c F(T; S) ]`, `c` the protected share of 2011 times a line from `r` (1950) to
  1 (2011); Vienna 10,000 years from 1988, Machland `c = 0` until 2011.
- Small rivers: `w W P F(T'; S0) (T' / 100)^b`, `T'` capped at 1,000 years.
- Torrents: `520 EUR W P_zone g(T') (T' / 100)^1.2`, `g` the event rate of the cadastre over that at 70 years and more.

`T'` is the unit's own return period up to 500 km2 upstream, else the mean of the three nearest such units. Play-time cost: a
handful of operations per unit and season, no new state.

### 8.4 Protocol (committed before any held-out figure was read)

- **Order, as it was.** Four model forms were fitted on the open events before this protocol was committed; the task asked for
  the protocol first. The held-out figures were collected by a separate agent into sealed files and were not read. Known of
  them: which totals exist, their sources and coverage, the dates, the simulated and gauged return periods, and the general
  knowledge that all were notable floods. 2002, 2005 and 2013 had been compared with both older models before.
- **Fit**: 1966, 2002, 2005, 2009, 2013 (totals; states of 2002 and 2005; the Danube part of 2013), with the return periods
  corrected at the gauges, so that errors of the hydrology do not enter the parameters; torrents on the yearly series
  without the years of held-out events. Forms: 1 (river and torrent zones), 2 (threshold and severity), 3 (own level for the
  Danube, no gain, dropped), 4 (above). Forms 1 to 3 were fitted on simulated return periods.
- **Held out, tested once**: 1965, 1975, 1991, 1997, 1999, 2006, 2016, 2018, 2021, 2023. Not testable: 1954 and 1959 (no total
  published), 2024 (the forcing ends in 2023). The total of 2018 includes storm damage; it stays in.
- **Record**: the total accepted for the EU Solidarity Fund, else a government total, else HANZE v3.1 (doi
  10.5281/zenodo.25014146, CC BY 4.0); GDP deflator AMECO to 2020 prices; months of the HANZE dates.
- **Criteria**, with the peaks the game simulates (this mode alone decides), each also better than the power law:
  (1) at least 8 of the 10 events within a factor of 2; (2) none off by more than a factor of 4; (3) rank of the states: mean
  Spearman correlation of at least 0.5 over 1965 (three Laender, statements in the Nationalrat) and 2016, 2018, 2021, 2023
  (nine Laender, payments of the Katastrophenfonds in the year and the next, all natural hazards); (4) the sum over all
  events of 1951 to 2023 with a published total within 30 % of the recorded sum.
- **Second mode, decides nothing**: the same with the return periods corrected at the gauges. It separates the damage step
  from the hydrology.

### 8.5 Freeze

kappa 0.09192, S_years 270.4, sigma 0.6469, w_eur_per_inhabitant 720.1, ramp1950 0.3707, S0_years 28.39, b 1.316. Fit events, model / record: gauge-corrected
275 / 333, 3,610 / 4,020, 685 / 777, 180 / 170, 1,264 / 985; simulated peaks 312, 7,515, 299, 650, 1,179. Mean 1950 to 2023
over the seasons 269 MEUR a year (Rechnungshof: 240 to 285; not fitted), power law 187. SHA-256 (first 16 digits) of the scripts and
inputs in `data/logs/flood-damage-1/`:
`SEALED.csv` 023fc524e9ac81fa, `SEALED-hanze-austria-v3.1.csv` 93a5cf912cb56399, `record.py` e83ef3d74e45cce3, `core.py` b073cb13232fbcdd, `model.py` 97e4527dc11f8ef7, `gaug_lib.py` 2db97a4162ef7edd, `fit.py` 95370689c5937a51, `torr.py` cdf1c91481df95a1, `test.py` dec1e62410004433, `frozen.json` 22a7f81985cdd16d, `peaks/daily.f32` f9c89ed6afabd501, `protkm.npy` f0346e11f935333f, `zones_unit.npz` bd226634d3c64d64, `donor.npy` c158f3085d4dbdd3.

### 8.6 Result: not in the game

One test on 2026-12-28 (validation entry 2026-12-28-07 with all events).

| Criterion (ten held-out events, simulated peaks) | Limit | New model | Power law | Result |
|---|---|---|---|---|
| events within a factor of 2 | 8 of 10, more than the power law | 1 | 2 | **fails**, worse than the power law |
| worst factor | 4, less than the power law | 288 (2021) | no damage at all in 2021 | **fails** (better than the power law) |
| rank of the states, mean Spearman | 0.5, more than the power law | 0.65 (1965 1.0, 2016 0.53, 2018 0.55, 2021 0.74, 2023 0.40) | 0.42 | passes |
| sum of all 23 events 1951 to 2023 over the recorded sum | 0.7 to 1.3, closer than the power law | 1.61 | 1.04 | **fails**, worse than the power law |

Why:

- **The damage step does not generalise.** With the return periods of the gauges the five fit events lie within a factor of
  1.3, but only one held-out event lies within 2. Seven parameters on five events, four of them after 2000, were too many;
  the good fit was no evidence.
- **Vienna in 1997 and 1975.** The small-river term is an amount per inhabitant. The unit of the river Wien (226 km2, return
  period 195 years simulated) takes 681 MEUR and the rest of Vienna 722, although its basins are built for far rarer floods. Taken
  out after the test, as a check that decides nothing: 1997 0.32 (gauges 1.78), 1975 13.1 (7.0); still 1 of 10 within a
  factor of 2 with simulated peaks and 2 of 10 with the gauges. The failure is not this one fault.
- **The simulated peaks miss events.** Gauges above the 30-year flood, observed / simulated: 1965 13 / 5, 1975 7 / 23, 1997
  14 / 3, 1987 5 / 0, 1999 9 / 13, 2006 3 / 10, 2021 9 / 0, 2023 4 / 11. No damage function repairs 2021.
- **Damage without a rare daily flood.** 2016 and most of the small events (1958, 1983, 1995, 1996, 2017) are cloudbursts
  or floods that no gauge or simulated daily peak shows; half of the torrent events of the cadastre fall in months below a
  return period of 1.05 years, and the yearly torrent damage has a rank correlation of 0.05 with the model.
- **The record itself is uncertain by a factor of two and more.** 1975: 140 million ATS (HANZE) against 330 in Styria alone (the
  year to October). 1965: 600 million ATS (HANZE) against 520 in Tyrol and 567 in Carinthia. 1997: 2.0 billion ATS against 2.5
  in Lower Austria alone. The total of 2018 holds the storm damage.

What would decide:

1. The official flood zones HQ30, HQ100 and HQ300 with the present works (BML, CC BY 4.0, INSPIRE service 000801). They would
   replace the undefended maps, the protection shares and the per-inhabitant term. Their host refuses automated clients in
   its robots.txt, so they were not fetched; the owner can download them by hand.
2. Recognised damage of the Katastrophenfonds by municipality or district and event, not payments by Land and year.
3. Simulated peaks that hold the rank of the floods: the check at the gauges above is the measure. As long as 2005 and 2021
   are missing in Tyrol, no event test on simulated peaks can pass. Tried on 2026-12-28 (`docs/research/flood-peaks.md`): better on
   held-out gauges in two rounds, not adopted, 2005 and 2021 still mostly missed.

## 9. Third round (2026-12-30): recount on the new peaks, new data, protocol

### 9.1 Recount (no damage figure used)

Gauges above the 30-year flood on the peaks of number 94 (`flood-peaks.md`, sections 19 to 21), same 190 gauges and script as section 8.1. These gauges were in the fit of number 94, so the count flatters it.

| Event | Observed | Old peaks | New peaks | | Event | Observed | Old peaks | New peaks |
|---|---|---|---|---|---|---|---|---|
| 1965 | 13 | 5 | 9 | | 2005 | 18 | 7 | 15 (Tyrol 9 observed, 3) |
| 1966 | 26 | 34 | 23 | | 2006 | 3 | 10 | 4 |
| 1975 | 7 | 23 | **22** | | 2009 | 6 | 18 | **14** |
| 1987 | 5 | 0 | **0** | | 2013 | 36 | 30 | 27 |
| 1991 | 8 | 8 | 10 | | 2016 | 0 | 0 | 0 |
| 1997 | 14 | 3 | 13 | | 2018 | 6 | 4 | 5 |
| 1999 | 9 | 13 | 7 | | 2021 | 9 | 0 | 5 (Tyrol 9 observed, 4) |
| 2002 | 36 | 33 | 40 | | 2023 | 4 | 11 | **26** (Tyrol 2 observed, 15) |

2005 and 2021 are in the model now, so the round goes on. **Deviation:** the rule written down before the count was stricter than the task: it also asked for half of the observed gauges in at least half of the states with three or
more of them. 2021 misses that clause by one gauge (Tyrol 4 of 9). The task stops the round only if the events are still absent, and they are not; the round went on under that wording. 1975, 2009 and above all 2023 have too many
floods in the model.

**Follow-up (2026-12-30, `flood-peaks.md`, sections 22 to 27).** The table reads the record and the model with two different fits. With one fit for both, on all 360 known gauges, the pairs are 1975 15 and 25, 2009 21 and 19, 2023 16 and 34. The peaks of 1975 and
2009 have the recorded size, but the flood curve of the model is too flat; 2023 is too high by about 40 %, mostly in high catchments. A correction for these was tried and not taken, because it loses the flood of 2005 on the Inn.
A fifth round (sections 28 to 34 there) gave the high units a store that spills late: 2023 falls from 33 to 22 gauges, but the flood of 2005 on the upper Inn is lost (44 gauges for 50, limit 48), so the peaks of the game are unchanged.

### 9.2 New data

| Data | What | State before this protocol |
|---|---|---|
| **U1** flood of September 2024 | total accepted for the EU Solidarity Fund; Lower Austria's share | never simulated (the forcing ended in 2023). Not blind in general knowledge: 1.3 billion EUR (WIFO, estimate) and 1.07 billion for Lower Austria (state government) were seen in search results |
| **U2** claims for buildings and contents, category flood, by state and year (Albrecher et al. 2020, Water 12, 1805, table 3) | largest, mean, median and smallest year: Upper Austria 2006 to 2013, Lower Austria 2005 to 2013, Styria 1989 to 2013, Salzburg 1991 to 2013 | only the layout was read, digits masked |
| **U3** recognised damage of private persons, municipalities and the state, Carinthia and Tyrol, 2015 to 2023 (Rechnungshof 2025/35, tables 5 and 7) | 18 state-years, all extreme weather with storm and snow | collected on 28 December, compared with no model; the values of Carinthia and Tyrol for 2015 and of private persons for 2016 were seen on the screen. The payments of 2018, 2021 and 2023 ranked the states in section 8 |

Weather of 2024: SPARTACUS and ERA5-Land of the avalanche rounds. The rain gauges of eHYD end in 2023, so from August to October 2024 the rain of a unit is the mean of SPARTACUS and INCA, each over its own monthly mean (the form
that left-out gauges rate as good as the corrected rain, `flood-peaks.md`, section 18).

### 9.3 Model: three fitted numbers

`W` real GDP over that of 2010, `P` people, `T` return period of the unit's daily peak, `Phi` the normal distribution.

- **River**: `kappa W E(T) [ (1 - c) Phi(ln(T / 30) / 0.5) + c Phi(ln(T / S) / 0.5) ]`. `E` is the JRC damage on the undefended footprint (section 4); a unit off the maps takes the mean `E(T)` per inhabitant of the mapped units
  outside Vienna. `c` is the protected share of 2011 (section 8.2) at all times. Fixed, not fitted: 30 years where nothing is built, the width 0.5, Vienna 1,000 years and on the Danube 10,000 from 1988, Machland `c = 0` until 2011.
- **Cloudburst**: `lambda W P g(T_r)`, `T_r` the return period of the largest daily rain of the unit (GEV of its yearly maxima 1961 to 2023, one shape for the country).
- Fitted: `kappa`, `S`, `lambda`.

Forms, no others: **F1** `g = max(0, ln(T_r / 2))`; **F2** `g = min(T_r, 1000) / 100` above 5 years; **F3** F1 with the return period of the hourly peak in the river term; **F4** F1 with the people of the national flood-zone shares
times the depth factor of the power law in the place of `E`.

### 9.4 Protocol

- **Development data** (all spent): the 23 events of 1951 to 2023 of section 8. The fit minimises the squared logarithm of model over record (0.5 million EUR added to both) with a soft limit at a factor of 2; the eight small events count half.
- **Choice**: each form is fitted 23 times with one event left out; the form with the smallest root mean square logarithm at the 15 larger events is taken.
- **Gate D (not blind)**. If the chosen form misses D1, D2 or D3, the round ends there: **U1 to U3 are not opened and stay unspent**.
- **Freeze** by a commit with parameters and checksums, then one run of the test script on U1 to U3. No change afterwards.

| No. | Criterion | Limit |
|---|---|---|
| D1 | 15 larger events, each left out of its fit, within a factor of 2 | at least 9, and more than the power law |
| D2 | the same within a factor of 4 | at least 13, and more than the power law |
| D3 | sum over the 23 events (left out) over the recorded sum | 0.7 to 1.3 |
| D4 | mean of all seasons 1950 to 2023, million EUR a year (Rechnungshof 240 to 285) | 131 to 525 |
| U1a | September 2024, total over record | 0.5 to 2 |
| U1b | Lower Austria takes the largest share, and at least half | yes |
| U2a | mean yearly claims, sum of the four states, model over record | 0.5 to 2 |
| U2b | largest year of each state within a factor of 3 | at least 3 of 4 |
| U3a | rank correlation over the 18 state-years | at least 0.40 (chance: 5 %) |
| U3b | mean 2015 to 2023 of each of the two states within a factor of 3 | both |
| P | the root mean square logarithm over U1, the four means and four largest years of U2 and the two means of U3 is smaller than that of the power law | yes |

Why these limits: the record itself is uncertain by a factor of 1.5 to 2 (section 8.6). A perfect law against a record with an error of a factor of 1.6 has 86 % of the events within a factor of 2 and passes D1 in more than
99 % of cases; 9 of 15 is the share of a law whose error, record included, is a factor of about 2.3. U1 is one event: a law with that error passes U1a six times in ten, so U1a alone proves little, and all criteria have to hold.

Conversions, fixed now: claims of U2 are private buildings and contents, the model gives all damage; the model is multiplied by the share of private households in 2002 (690 of 2,900 million EUR, 0.238). U3 holds no federal damage, railways or
farms; the model is taken without a share. Both are compared at 2020 prices (AMECO deflator; U2 from its price year, as the paper states it).

**Outcome.** All criteria hold: the model replaces the power law, class A. One is missed: nothing changes, the power law stays with its mark F, and the miss is reported. Class C stays closed whenever an amount fails with enough power
(`feature-classes.md`, section 2); it opens only if D holds and the unseen part fails for lack of cases (U1b or U3a alone), with at least five comparable cases, as a range on the total.

### 9.5 Result: gate D missed, unseen data not opened, nothing in the game changes

Left out of the fit, 15 larger events of 1965 to 2023, new peaks (protocol a0e40106; `dev.py`, 2026-12-30):

| Form | Within 2 (limit 9) | Within 4 (limit 13) | Root mean square of ln | Sum of 23 over record (0.7 to 1.3) | kappa, S, lambda, fit on all |
|---|---|---|---|---|---|
| Power law of the game | 7 | 9 | 1.62 | 1.03 | - |
| F1 | 6 | 11 | 1.23 | 0.65 | 0.071, 31, 5.6 |
| F2 | 6 | 11 | 1.22 | 0.70 | 0.067, 31, 71 |
| F3 | 5 | 12 | 1.20 | 0.76 | 0.100, 45, 5.6 |
| **F4, chosen** | **7** | **12** | **1.10** | **0.81** | 1.47, 31, 7.5 |

| No. | Criterion | Limit | Result | |
|---|---|---|---|---|
| D1 | within a factor of 2 | at least 9 of 15, and more than the power law (7) | 7 | **missed** |
| D2 | within a factor of 4 | at least 13 of 15, and more than the power law (9) | 12 | **missed** |
| D3 | sum of 23 events | 0.7 to 1.3 | 0.81 | met |
| D4 | mean 1950 to 2023, million EUR a year | 131 to 525 | 138 | met |
| U1 to U3, P | | | not run | unspent |

| Event | Record | F4 left out | Ratio | Power law, ratio | | Event | Record | F4 left out | Ratio | Power law, ratio |
|---|---|---|---|---|---|---|---|---|---|---|
| 1965 | 234 | 67 | 0.29 | 0.79 | | 2006 | 93 | 50 | 0.53 | 1.12 |
| 1966 | 333 | 301 | 0.90 | 2.06 | | 2009 | 170 | 420 | 2.47 | 1.42 |
| 1975 | 32 | 150 | 4.64 | 9.8 | | 2013 | 985 | 1,564 | 1.59 | 1.67 |
| 1991 | 120 | 70 | 0.59 | 0.53 | | 2016 | 13 | 12 | 0.95 | 0 |
| 1997 | 212 | 627 | 2.96 | 10.8 | | 2018 | 339 | 32 | 0.09 | 0.08 |
| 1999 | 43 | 263 | 6.09 | 4.0 | | 2021 | 83 | 64 | 0.77 | 0.07 |
| 2002 | 4,020 | 2,222 | 0.55 | 0.56 | | 2023 | 181 | 441 | 2.43 | 1.25 |
| 2005 | 777 | 232 | 0.30 | 0.21 | | | | | | |

### 9.6 Diagnosis (after the gate, decides nothing)

- **The new peaks help the power law without any change to it**: 7 of 15 events within a factor of 2; on the ten events of the test of section 8, 4 instead of 2. These events are known, so this is no passed test and the mark F stays.
- **The return periods are no longer the main obstacle.** With the return periods of the gauges in F1, 8 of 15 are within 2 and 13 within 4: D1 is missed with near-perfect hydrology as well. 1975, 1991 and 1999 stay too high, 2002, 1965 and 2018 too low.
- **The protected share explains nothing.** `S` runs to the lower bound of 31 years set in the script (the protocol names no bound). With a bound of 5 years the counts are the same (F4: 7 and 12) and `S` falls below the 30 years of unprotected land, which has no
  meaning. The shares of 2011 by unit do not say where the houses that were flooded stood.
- **The cloudburst term works where there is no rare discharge** (2016 0.95, 2021 0.77, 1996 1.5), but not the storm in the total of 2018, nor the flood of 1987 in Tyrol, whose discharge the
  model misses (record 376 million EUR, model 1).
- **The record limits any test on national totals.** 1975 and 1999 rest on one row of HANZE each, 2018 holds the storm; the record of 1975 lies below the figure of Styria for that year to October.

What would decide now: damage and flood zones by place, not better national totals. (1) The official zones HQ30, HQ100 and HQ300 in the place of undefended footprint and protected share (`docs/research/owner-data-list.md`). (2) U1 to U3, still
unspent, as the test of a law built on them. (3) The yearly claims of 480 municipalities in the south-east (same list) as development data. The forms F1 to F4 should not be tried again on the national totals.

Scripts and output: `data/logs/flood-damage-2/` (`lib3.py`, `dev.py`, `diag.py`, `gaug-new.txt`, `dev.txt`, `diag.txt`; not versioned).

## Sources

- Dottori, F., Alfieri, L., Bianchi, A., Skoien, J., Salamon, P. (2022): A new dataset of river flood hazard maps for
  Europe and the Mediterranean Basin. ESSD 14, 1549-1569, doi:10.5194/essd-14-1549-2022 (data CC BY 4.0).
- Huizinga, J., de Moel, H., Szewczyk, W. (2017): Global flood depth-damage functions. JRC105688, EUR 28552 EN,
  doi:10.2760/16510.
- Scussolini, P. et al. (2016): FLOPROS: an evolving global database of flood protection standards. NHESS 16,
  1049-1061, doi:10.5194/nhess-16-1049-2016.
- European Commission, EU Solidarity Fund case study Austria 2013; EUSF annual reports 2002-2005.
- Land Oberoesterreich (2023): Jahrhundertprojekt Machlanddamm, 10 Jahre wirksamer Schutz,
  https://www.land-oberoesterreich.gv.at/285965.htm.
- Stadt Wien: Hochwasserschutz an der Donau, https://www.wien.gv.at/umwelt/gewaesser/hochwasserschutz/donau/.
- Rechnungshof (2025): Hochwasserschutz, Reihe Bund 2025/35 (mean damage, 957,000 people in the HQ100 zone; the maps
  give 913,000).
- BMLFUW (2011): Hochwasserrisikogebiete, bestehender Hochwasserschutz, sheets Nord, Sued and West, 22 December 2011,
  https://www.bmluk.gv.at/themen/wasser/wisa/hochwasserrisiko/risikomanagementplan-2015/risikobewertung/vorl_hwrisikobew2011.html.
- HANZE v3.1, historical floods in Europe, doi:10.5281/zenodo.25014146 (CC BY 4.0).
- BMLFUW: Ereignisdokumentation Hochwasser Juni 2013, parts 1 and 5 (quoted).
- WIFO (2009), tables 4, 19 and 20, with Oberndorfer et al. 2007, Krapesch 2008 and the FloodRisk project (quoted).
- BMF: Katastrophenfondsberichte 2012 to 2025 (payments by Land, quoted). Nationalrat, X. GP, 88th sitting, 21 September 1965.
- Albrecher, H., Kortschak, D., Prettenthaler, F. (2020): Spatial dependence modeling of flood risk using max-stable processes: the example of Austria.
  Water 12, 1805, doi:10.3390/w12061805.
- Leopold, L. B., Wolman, M. G., Miller, J. P. (1964): Fluvial Processes in Geomorphology.
