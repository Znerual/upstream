# Flood maps and flood damage by land use

Status (2026-12-19): the maps give the flood-zone people of the levee quote and of the analysis measure and the mapped
area of a unit; the flood damage stays with the power law of `docs/modules/society.md` (`[flood] map_damage = false`),
because the maps with the protection per unit miss the 2013 loss by a factor of twelve (section 5, decision rule).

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
- Leopold, L. B., Wolman, M. G., Miller, J. P. (1964): Fluvial Processes in Geomorphology.
