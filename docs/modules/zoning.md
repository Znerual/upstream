# Zoning laws: flood zones, groundwater protection zones, new building land

Status (2026-12-20): phase A built. The building ban in flood zones keeps the growth of the towns out of the flood zone
of 30 or 100 years and lowers the flood-zone people of the levee quote, the analysis measure and the flood damage;
groundwater protection zones cap the nitrogen surplus over the recharge area of the public wells and springs. Phase B
(allocation of new building land, land-take cap and retention areas) follows in section 6.

Code: `sim/upstream-game/src/zoning.rs` (the laws' inputs and the parameters), `sim/upstream-godot/src/actions/zoning.rs`
(the bookkeeping of the ban, the recharge areas, the hooks), `SupplyQuality::set_protection_multipliers`
(`sim/upstream-godot/src/supply_quality.rs`), inspector rows in `floodplain_views::flood_ban_rows` and
`landscape_views::protection_row`. Tables: `regions/common/zoning.toml`, the policies `flood_zone_ban` and
`groundwater_protection` of `regions/common/policies.toml`. Tests: `sim/upstream-godot/src/actions/zoning_tests.rs`,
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

## 2. Building ban in flood zones

The people of a unit follow the census (the demand tables). In every year the record puts the share `s(T)` of them in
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
public taps follows over the travel time of the vadose zone and the aquifer.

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

**Lumped limit.** A unit is one mixed groundwater box, so the cut is spread over the unit's whole recharge. A real
well field draws mainly from its own zone, so its water improves more than the unit's mean.

## 4. Without a law

Without a zoning law, every factor is 1:

- the zoning state stays empty;
- the protection vector of the quality chain stays empty;
- the demand rows are those of the table.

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
- protection zones lower the leaching of the units with public intakes by their factor, and the nitrate view names
  them;
- nothing changes without a law.

**Scripted check** (`zoning_run PACKAGE LAW LEVEL FROM TO`). It plays the campaign without and with the law and prints
one line a year: zone people at 30, 100 and 300 years, the expected annual damage, the flooded people and damage of
the seasons, the leaching and the tap nitrate, and the approval of the camps. The results are in the validation
entry of 2026-12-20.

## 6. Phase B: new building land (to come)

Phase B adds the yearly land take after the record, its allocation to the units, the land-take cap and the retention
areas.

## 7. Limits

- **Flood zones.**
  - Only the growth after the law is moved. Relocation of existing buildings (Absiedlung, e.g. Eferding: 47
    buildings for about 24.7 million EUR) is not a project yet.
  - After 2023 the people of the demand tables stay constant, so a ban passed then has no growth to move until phase
    B.
  - The maps' shares are those of 2020 in every year.
- **Protection zones.**
  - One groundwater box per unit (section 3).
  - The zones of the record (UBA Wasserschutz- and Schongebiete, CC BY 4.0) are not read. The law starts from no
    zones, and the record's zones are part of the calibrated surplus.
- **Politics.** Governments of the computer do not introduce either law, and floods do not raise their call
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
