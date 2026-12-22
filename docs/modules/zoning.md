# Zoning laws: flood zones, groundwater protection zones, new building land

Status (2026-12-20): four laws built.

- The building ban in flood zones keeps the growth of the towns out of the flood zone of 30 or 100 years. It lowers
  the flood-zone people of the levee quote, the analysis measure and the flood damage.
- Groundwater protection zones cap the nitrogen surplus over the recharge area of the public wells and springs.
- After the record, the new households take new building land, allocated to the units by a rule fitted on CORINE
  (section 6). Settlement boundaries steer it to the towns and out of the flood and protection zones.
- A land-take cap limits it and keeps the retention areas free, which makes floodplain works cheaper.

Code: `sim/upstream-game/src/zoning.rs` (the laws' inputs and the parameters), `sim/upstream-godot/src/actions/zoning.rs`
(the bookkeeping of the ban, the recharge areas, the hooks), `SupplyQuality::set_protection_multipliers`
(`sim/upstream-godot/src/supply_quality.rs`), inspector rows in `floodplain_views::flood_ban_rows` and
`landscape_views::protection_row`, `landscape_views::building_land_row` and the Retention areas row of the
Floodplains view; the allocation rule in `sim/upstream-game/src/land_take.rs`, its fit in
`sim/upstream-godot/examples/land_take_fit.rs`, the built-up offsets in `Landscape::set_built_offsets`
(`sim/upstream-godot/src/landscape.rs`); the analysis measure Built-up land. Tables: `regions/common/zoning.toml`, the
policies `flood_zone_ban`, `groundwater_protection`, `settlement_boundaries` and `land_take_cap` of
`regions/common/policies.toml`. Tests: `sim/upstream-godot/src/actions/zoning_tests.rs`,
`sim/upstream-game/src/zoning.rs`. Scripted check: `sim/upstream-godot/examples/zoning_run.rs`. Validation:
`docs/validation.md` (2026-12-20).

## 1. Legal basis

**Flood zones.** Austria has no federal building ban in flood zones; building and zoning are law of the Laender.

- The federal Water Act (WRG 1959) requires a permit for buildings in the 30-year flood zone (section 38(3)).
- Section 42a and the ordinance on flood-risk zone plans (WRG-Gefahrenzonenplanungsverordnung, WRG-GZPV, BGBl. II
  145/2014) define the zones:
  - red zones: the 100-year flood is a danger to life or buildings (section 8);
  - yellow zones: the rest of the 100-year flood zone (section 9);
  - red-yellow hatched retention areas, which must be kept free (section 10);
  - the 300-year flood as a hatched zone.
- The spatial planning laws ban new building land in flood zones:
  - Upper Austria: the HQ100 zone, Oberoesterreichisches Raumordnungsgesetz section 21(1a), since 2005;
  - Styria: LGBl. 117/2005;
  - Lower Austria: the HQ100 zone, Niederoesterreichisches Raumordnungsgesetz 2014 section 15(3); retention areas as
    Freihalteflaechen in section 15(7).
- Land already zoned stays building land unless the municipality takes it back. The Austrian Court of Audit counted
  270,996 residents in the HQ30 zone, 957,258 in the HQ100 zone and 1,419,473 in the HQ300 zone (Rechnungshof
  2025/35, table 3). Properties with buildings in the flood zones of the torrent service grew from 170,814 to
  177,070 between 31 December 2020 and 21 July 2024, by 3.7 % (table 16).

The game's law is a federal-and-Land rule as one: no new zoning and no permit for new houses and works in the zone of
the chosen return period, in all the player's units.

**Groundwater protection zones.** WRG 1959 section 34 lets the water authority protect an intake:

- 34(1): a protection zone (Wasserschutzgebiet) by decision, with limits on fertiliser, grazing and building;
- 34(2): a wider conservation area (Schongebiet) by ordinance of the Landeshauptmann;
- 34(4): the holder of the water right compensates the land owners.

Section 35 reserves zones for the future supply. The zones follow the OeVGW guideline W72: zone I is the well field,
zone II has no manure and no grazing, and zone III bans winter nitrogen (Land Oberoesterreich, Leitlinie
Trinkwasser-Schutzgebiete 2021). The game's law sets zones over the whole recharge area of every public well and
spring, with a cap on the nitrogen surplus of their farmland.

**New building land.** Zoning is law of the Laender and decision of the municipalities (Flaechenwidmungsplan).

- Settlement boundaries (Siedlungsgrenzen) are drawn in the regional spatial programmes: Lower Austria after NOe ROG
  2014 section 11, Salzburg in the Landesentwicklungsprogramm 2022, Tyrol in its Raumordnungsplaene.
- The Austrian spatial development concept puts inner development before outer development (OeREK 2030; OeROK
  recommendation no. 56, 2017).
- The target of 2.5 ha of land take a day by 2030 is in the government programme 2020-2024 and in the soil protection
  strategy of the OeROK (2024). It is not law.
- Umweltbundesamt counted 11.3 ha a day as the three-year mean of 2021 and 6.5 ha a day for 2022-2025 by its new
  method. Its yearly figures were above 20 ha a day in the 2000s.
- Retention areas are kept free by WRG-GZPV section 10, NOe ROG 2014 section 15(7) and OeROK recommendation no. 57
  (2018).

The game's laws are national rules for all the player's units.

## 2. Building ban in flood zones

The people of a unit follow the census (the demand tables) and after 2023 the population projection
(`docs/modules/population-path.md`). In every year the record puts the share `s(T)` of them in
the flood zone of return period `T`. The shares come from the package's flood maps (`docs/modules/flood-maps.md`;
GHS-POP 2020 on the JRC maps) and, where a unit has no map, from the national shares of the power law (3.0 % at 30
years, 10.6 % at 100 years and 15.8 % at 300 years).

**Constant shares without a ban.** With constant shares, the flood-zone people grow as fast as the people of their
unit. Fuchs, Keiler and Zischg (2015) found the same for Austria: from 1919 to 2012 the buildings exposed to river
floods grew by 650 %, and all buildings by 643 %. In those years 8.1 to 10.6 % of the new buildings were in the
exposed zones.

**The ban, per season.** A ban on the zone of `T_b` with compliance `c` keeps `c s(T_b) g` people out of the zone, where
`g` is the growth of the unit's record people in the season. Where they build:

- **Units with room.** The kept growth builds in the same unit, outside the zone, in proportion to the land there.
- **Units without room.** In a unit with more than `room_share` of its people in the zone, the share
  `(s(T_b) - room) / (1 - room)` of the kept growth moves to the neighbouring units on the river network:
  - the neighbours are the downstream unit and the units that drain into it;
  - the moved people are split by the neighbours' people;
  - they do not enter the neighbours' flood zones;
  - their water use goes with them (`adjust_rows`: household, service and network water per person; industry, farms
    and livestock stay).

`room_share = 0.5` is an estimate: a valley floor more than half in the 100-year zone has little other flat land.

When the record people of a unit fall, the kept and moved people fall in proportion. A repealed ban keeps the people it
kept out, and new growth enters the zone again.

**People in the flood zone.** With `X` the record people, the people in the zone of a flood of `T` are:

- for `T <= T_b`: `s(T) X - kept s(T) / s(T_b)` (the smaller zone lies inside the banned zone);
- for `T > T_b`: `s(T) X - kept + (kept - left) (s(T) - s(T_b)) / (1 - s(T_b))`. The growth that stayed in the unit
  spreads over the land outside the banned zone, and part of that land lies in the larger zone.

Every user of the flood-zone people reads this factor:

| Reader | Effect |
|---|---|
| `flood_zone_share` | the levee quote, the protection cover, the analysis measure "People in the flood zone without levees" |
| `flood_sites` | the people of every flood site (power-law damage) and the mapped assets (map damage, `[flood] map_damage`) |

The assets of the maps are scaled with the record people of the zone. The maps' people and assets are those of 2020,
held through the campaign.

**Politics and cost.** The law costs 14 political capital and 0.5 million EUR at once. Its enforcement is the
building-permit control of the Laender, 0.4 million EUR a season at full enforcement. It enters into force after eight
seasons: the zoning plans have to change.

| Group | Stance | Reason |
|---|---|---|
| Rural communities | -15 | they lose building land; the Gemeindebund defends the zoning power of the municipalities |
| Farmers | -10 | land owners lose the value of building land |
| Industry | -6 | works on the valley floors |
| Environmental groups | +10 | |
| Households | +5 | |

The weights are estimates. The compliance floor is 0.3: municipalities that already follow a Land ban keep to it
without enforcement.

## 3. Groundwater protection zones

**Recharge area of the intakes.** The recharge area of the public wells and springs of a unit is their abstraction
over the recharge.

- **Abstraction.** The running mean over four seasons of the withdrawals of the public claims from the unit's aquifer
  cell and springs (`public_intakes_m3d`).
- **Recharge.** Half of the unit's precipitation surplus of the spin-up (`recharge_share = 0.5`), at least 50 mm a
  year.
- **Check.** For Austria this gives about 3,000 km2, 3.6 % of the country: 753 million m3 a year of public supply over
  a recharge of about 250 mm (Wasserschatz Oesterreichs 2021). The Schongebiete cover about 5,500 km2 (7 %).

The share `z` of the unit in that area is protected (at most the whole unit).

**Effect.** The law of effective strictness `q` multiplies the nitrogen surplus of the unit's farmland by
`1 - 0.4 q z`. The leaching into the unit's aquifer cell and karst store falls with it, and the nitrate at the
public taps follows over the travel time of the vadose zone and the aquifer. The unit's mixed cell sees the average
cut `1 - cut z` (`cut = 0.4 q`); a public intake drawing the protected zone's water sees the zone concentration,
`(1 - cut) / (1 - cut z)` of the cell's (the per-intake mixing share, `SupplyQuality::set_protection_intakes` and
`QualityLayer::intake_nitrate_factor`). With `z` small this is up to `1 - cut` (a 40 % cut at full strictness), not
the unit average of 1 to 2 %. The factor builds up with the renewal time of the unit's groundwater (travel time of the
unsaturated zone plus residence time of the cell, `SupplyQuality::intake_lag_days`) and fades as slowly when the law ends.
On the Ybbs at Greimpersdorf strict zones from 1990 lower the tap nitrate by 3 % in 2000 and 17 % in 2060 (entry
2026-12-22-01).

- `effect_scale = 0.4` is an estimate above the voluntary OEPUL measure Vorbeugender Grundwasserschutz, which lowers
  the leaching of the Marchfeld fields by 18 to 23 % (OEPUL evaluation 2017).
- The cooperation model of Lower Saxony cut the surplus by about 11 kg N/ha and the shallow groundwater nitrate from 55
  to 45 mg/L (NLWKN).
- The law multiplies the fertiliser limit; units abroad are not touched.

**Cost.** The compensation is about 165 EUR per ha and year on about 120,000 ha of farmland in the recharge areas:
about 20 million EUR a year, or 5 million EUR a season at full enforcement (estimate).

**Politics.**

| Group | Stance | Reason |
|---|---|---|
| Water utilities | +25 | they gain most |
| Environmental groups | +15 | |
| Households | +5 | |
| Farmers | -12 | the zones bind about 5 % of the farmland, and the farmers are compensated (the fertiliser limit, on all farmland: -40) |
| Rural communities | -4 | |

**Mixing share.** A unit is still one mixed groundwater box: the cell concentration, the river drainage and the
other users see the average cut `1 - cut z`. The per-intake factor applies the zone concentration to the unit's
groundwater source in the drinking-water chain; the source serves all its users (public and private wells), since
the model has one source per unit and no separate well-field box. The zone's share of the recharge is the same `z`
as for the leaching cut.

## 4. Without a law

Without a zoning law, every factor is 1:

- the zoning state stays empty;
- the protection vector of the quality chain stays empty;
- the demand rows are those of the table;
- the land cover of the record years is the record's.

After the record, new households take new building land without a law (section 6). From 2024 a campaign therefore
differs from the code before this change, whatever the player does. `[land_take] after_record = false` restores the
old behaviour, with the land cover of the record's last year held.

The test `without_a_zoning_law_the_seasons_are_unchanged` plays six seasons with and without the zoning table and
compares the outflows, the season summaries and the demand rows. The scripted check with the law `none` compares the
two runs of every year (section 5). The measurement of the reference campaigns and scenarios before and after the
change is in the validation entry.

## 5. Tests and scripted check

**Unit tests** (`zoning_tests.rs`):

- a full ban keeps a 100-year zone at its people while the unit grows by half;
- the smaller and larger zones follow the formulas above;
- half compliance keeps half out;
- a unit without room sends 60 % of the kept growth to its neighbours, and the total stays;
- the rows follow the people;
- falling people shrink what the ban kept, and a repeal keeps it;
- units abroad ignore the law;
- the recharge area is abstraction over recharge;
- the running mean of the intakes;
- in the season loop, a ban lowers the zone people, the levee quote and the damage of the same peak (power law and
  maps);
- protection zones lower the leaching of the units with public intakes by their factor, the intake factor is
  `(1 - cut) / (1 - cut z)`, and the nitrate view names them;
- nothing changes without a law;
- after the record the new households take land: the built-up share of each unit grows by its offset, the country's
  land take matches the households, and a cap at half of it halves it;
- settlement boundaries move new land out of the 100-year flood zones, and the total stays;
- land beyond a unit's cropland and grassland goes to the units with room;
- in the record years without a law, the land cover is the record's and the seasons equal those of a campaign
  without the zoning tables;
- kept-free retention areas lower the quote, the commitment and the projects view of a floodplain order by
  `cost_cut`, and the Floodplains view names them.

`land_take.rs` (upstream-game) tests the fit on a synthetic rule, the shares and the check. `zoning.rs` tests the cap
in ha a day.

**Scripted check** (`zoning_run PACKAGE LAW LEVEL FROM TO`). It plays the campaign without and with the law and prints
one line a year: zone people at 30, 100 and 300 years, the expected annual damage, the flooded people and damage of
the seasons, the leaching and the tap nitrate, the built-up area and the land take, and the approval of the camps. The results are in the validation
entries of 2026-12-20 and 2026-12-21-07 (the per-intake mixing share: Austria tap nitrate -5.7 to -5.9 %, Ybbs
-23 to -25 % at strict zones, once the groundwater has renewed) and 2026-12-22-01 (the build-up over that time).

## 6. New building land, settlement boundaries, land-take cap and retention areas

**Record years.** The land cover of the record (CORINE 1990-2018 on the WorldCover base, HILDA+ before 1990,
`docs/modules/landcover.md`) gives the built-up share of every unit and year, and the census gives the people. Without
a law on building land the record years replay both unchanged: the code does not run at all (`step_land_take` skips a
year with no law and no growth after the record).

**After the record.** The land cover of the record ends in 2023 (CORINE is held from 2018), and the people of the units
follow the population projection from 2023 (`docs/modules/population-path.md`). New building land then comes from the new
households:

- the households are the people of the player's units over the mean household size of the year;
- the size falls from 2.21 people in 2024 to 2.087 in 2050 and 2.052 in 2080 (Statistik Austria, Haushaltsprognose
  2026) and is held after 2080. With the people of the main scenario the households of Austria grow to about 2050 and
  then fall a little, so the land take ends about 2051 (the land is not given back when households fall);
- each new household adds `built_per_household_m2 = 340` m2 of built-up land (CORINE definition). This is the CORINE
  growth of the Austrian units 2006-2018 (144 km2) over the new households of those years (about 426,000).

The same ratio for 1990-2006 is about 1,300 m2: the land take has slowed, and the CORINE revisions of 2000 and 2006 add
changes. For Austria the game's land take in the UBA definition is 15.1 ha a day in 2024, 9.5 in 2030, 7.2 in 2040 and
2.3 in 2050, then nothing (campaign without a law, seed 1, validation entry 2026-12-20-03). Before the population path it
was 3.5 ha a day in 2024 and 7.1 in 2030 from the household size alone. UBA counted 6.5 ha a day for 2022-2025 by its new
method.

`[land_take] after_record = false` keeps the land cover of the record's last year, as before this change.

**Allocation rule.** Unit `u` of area `A` receives the share `A exp(beta . x) / sum` of the new built-up land
(`upstream_game::land_take`). The features `x` are:

- the log built-up share;
- the log people per km2;
- the relief (mean height above the outlet over the square root of the area, km per km);
- the share of the people in the 100-year flood zone.

`beta` is fitted by maximum likelihood on the CORINE growth 1990-2006 of the 789 Austrian units and checked on
2006-2018 (`examples/land_take_fit.rs`). Both are with the features of the first year of the period.

| Rule | R2 of the unit shares, 2006-2018 | Correlation | Growth in the top tenth of units |
|---|---|---|---|
| fitted 1990-2006 (the game's rule) | 0.35 | 0.62 | 43.0 % |
| fitted 2006-2018 (in sample) | 0.38 | 0.62 | 44.6 % |
| by area | 0.25 | 0.55 | 37.7 % |
| by built-up area | 0.25 | 0.57 | 42.1 % |

On 1990-2006 the rule fitted on 2006-2018 reaches R2 0.51, against 0.34 by area and 0.01 by built-up area. The rule
beats both benchmarks out of sample, but it explains only about a third of where the land was built. The flood-zone
weight changes sign between the periods (+1.17 and -0.49), so the record says little about a preference for or
against the valley floors.

New land beyond the record takes a unit's cropland and grassland. A unit without enough of them passes the rest
to the other units, in proportion to their new land, so the total stays (`fill_within_room`).

**Settlement boundaries** (law `settlement_boundaries`, strictness `q`). The share `q` of the new building land
follows a strict rule, and the total does not change. The strict rule:

- raises the weight of the existing settlement by `settlement_weight = 1`;
- multiplies each unit's share by `(1 - s100)(1 - z)`, with `s100` the share of its people in the 100-year zone and
  `z` its protection-zone share.

In the record years the law moves the share `q` of each year's built-up growth by the same rule. The land use follows
through the land-cover path: impervious share, runoff, local temperature and moisture feedback.

**Land-take cap** (law `land_take_cap`). The effective strictness `q` (strictness times compliance) caps the land
take at `30 (1 - q)` ha a day, UBA definition; `q = 0.917` is the federal target of 2.5 ha a day. The compliance
counts the municipalities that zone more than the cap allows, so the cap binds only in part:

- at full enforcement the compliance is about 0.92 (corruption), so the strictness of the target gives about 4.7 ha a
  day;
- at the enforcement of the passive player (floor 0.2) it is about 0.55, so the target gives about 14.8 ha a day.

- The country's land take of a year is its new built-up land (CORINE) times the national scale, over
  `corine_per_uba = 0.17`. That is the CORINE growth 2006-2018 of 3.3 ha a day against about 19 ha a day of UBA land
  take in those years.
- Above the cap, all new land of the year is scaled down.
- In the record years a cap removes the part of the record's growth above it.
- The withheld land stays cropland and grassland (the built-up offsets of `Landscape::set_built_offsets`, taken from
  or given back to crop and grass).

The same law keeps the retention areas free of building: floodplain reconnection and polders cost
`1 - 0.3 q_eff` of their price. The 30 % is an estimate of the share of land purchase and compensation.

| Law | Stances | Notes |
|---|---|---|
| Settlement boundaries | environmental groups +12, farmers +6, households +3; rural communities -12, industry -5 | |
| Land-take cap | environmental groups +20, farmers +8; rural communities -12, industry -10, households -6 | 70 % of the mayors reject a binding cap; the construction industry rejects it; housing prices |

All weights are estimates.

## 7. Limits

- **Flood zones.**
  - Only the growth after the law is moved. Relocation of existing buildings (Absiedlung, e.g. Eferding: 47
    buildings for about 24.7 million EUR) is not a project yet.
  - After 2023 the people follow the population projection (`docs/modules/population-path.md`). The main scenario
    grows Austria only to about 2050 and shrinks it after, so a ban passed after the record has little growth to move:
    from 2025 it keeps about 27,000 people out of the HQ100 zone by 2050 and 31,000 by 2100 (validation entry
    2026-12-20-03). The new building land of section 6 does not change the flood-zone people.
  - The maps' shares are those of 2020 in every year.
- **Protection zones.**
  - One groundwater box per unit (section 3).
  - The zones of the record (UBA Wasserschutz- and Schongebiete, CC BY 4.0) are not read. The law starts from no
    zones, and the record's zones are part of the calibrated surplus.
- **New building land.**
  - The fitted rule explains about a third of where the land was built (R2 0.35 out of sample).
  - The CORINE growth per new household differs by a factor of four between 1990-2006 and 2006-2018; the game uses the
    later one.
  - Settlement boundaries move land, not people: the flood-zone people stay as they are. The built-up land in the
    flood zones is not tracked.
  - The cap costs housing only through the approval of the camps. Prices and the population do not respond.
- **Politics.** Governments of the computer do not introduce any of the four laws, and floods do not raise their call
  (`politics.toml` unchanged, so the record years replay).

## Sources

- Rechnungshof Oesterreich (2025). Hochwasserschutz. Bericht 2025/35, tables 3 and 16.
- Fuchs, S., Keiler, M., Zischg, A. (2015). A spatiotemporal multi-hazard exposure assessment based on property data.
  Natural Hazards and Earth System Sciences 15, 2127-2142.
- WRG 1959 sections 34, 35, 38, 42a; WRG-GZPV, BGBl. II 145/2014; Oberoesterreichisches Raumordnungsgesetz 1994 section
  21(1a); Niederoesterreichisches Raumordnungsgesetz 2014 section 15; Steiermaerkisches Raumordnungsgesetz,
  LGBl. 117/2005.
- Land Oberoesterreich (2021). Leitlinie Trinkwasser-Schutzgebiete; OeVGW W72.
- BMLRT (2021). Wasserschatz Oesterreichs.
- BMLRT (2017). Evaluierung OEPUL, Vorbeugender Grundwasserschutz.
- NLWKN. Kooperationsmodell Trinkwasserschutz Niedersachsen.
- OeROK (2021). Oesterreichisches Raumentwicklungskonzept OeREK 2030; OeROK-Empfehlungen Nr. 56 (2017) and 57 (2018);
  Bodenschutzstrategie fuer Oesterreich (2024).
- Umweltbundesamt. Flaecheninanspruchnahme in Oesterreich (yearly series).
- Statistik Austria. Haushaltsprognose (mean household size 2024-2050); census households 1951-2021.
