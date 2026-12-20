# 2026-12-20: Zoning laws: building ban in flood zones, groundwater protection zones, new building land

Task: four zoning laws the player can pass (`docs/modules/zoning.md`). This entry covers:

- phase A: the building ban in flood zones and the groundwater protection zones;
- phase B: new building land, settlement boundaries, the land-take cap and retention areas (section B).

Branch `game/zoning-1` off main a30ae73. Packages: `data/export/austria`, `ybbs-greimpersdorf` and `ybbs-opponitz` of
main, with the flood step rerun on the base binaries (the flood exposure table, which main's packages lack).

### A1. Flood-zone people without a ban against the Rechnungshof

Austria package, passive campaign, seed 1, no law (`zoning_run data/export/austria none 0 1950 2030`). People of the
Austrian units in the flood zones:

- source of the shares: the flood maps, or the national shares where a unit has no map;
- the shares are those of 2020 in every year.

| | Game 2023 | Rechnungshof 2025/35, table 3 |
|---|---|---|
| HQ30 zone | 819,000 | 270,996 |
| HQ100 zone | 1,191,000 | 957,258 |
| HQ300 zone | 1,433,000 | 1,419,473 |
| people | 9,346,000 | |

- **HQ100.** The game's zone is 24 % above the Court of Audit's count. Part of the gap is the game's population of
  2023, 9.35 million against 9.10 million (the demand tables). The rest is the national share of 10.6 % on units
  without a map.
- **HQ30.** The JRC maps are undefended, so their 30-year zone (interpolated between 20 and 50 years) is three times the
  Austrian HQ30 zone, which counts the protection works. The HQ30 zone of the game therefore overstates the people that
  a ban on the 30-year zone affects.
- **HQ300.** It matches within 1 %.

**Growth without a ban.** The model keeps each unit's zone shares constant, so the zone grows with the people of its
unit. Over the country, the zone grows faster than the people, because the units with large zones (the Danube towns)
grew faster:

| Period | People | HQ100 zone |
|---|---|---|
| 1951-2023 | +32.5 % | +43.7 % |
| 2011-2023 | +8.7 % | +10.4 % |
| 2020-2023 | +2.0 % | +2.4 % |

The Court of Audit counted 3.7 % more properties with buildings in the flood zones of the torrent service from
December 2020 to July 2024 (table 16). Over those 3.5 years the population grew by about 2.6 %. Fuchs, Keiler and
Zischg (2015) found that the buildings exposed to river floods grew by 650 % from 1919 to 2012, and all buildings by
643 %. Both records show the zones growing at least as fast as the country. The model has the same direction, with
the HQ100 zone 1.2 times as fast as the people (the record: 1.0 to 1.4).

### A2. Building ban in flood zones

Scripted check: `zoning_run PACKAGE flood_zone_ban 100 1960 2023 1`. The law is ordered in 1960 and is in force from
1963 (delay eight seasons). The compliance comes from the enforcement the passive player pays.

Austria, 2023 (people of the Austrian units; expected annual damage of the power law from the flood statistics of every
unit; flood damage summed over the seasons 1959-2023):

| | Without | With the ban | Change |
|---|---|---|---|
| HQ30 zone | 819,000 | 674,000 | -17.7 % |
| HQ100 zone | 1,191,000 | 980,000 | -17.7 % |
| HQ300 zone | 1,433,000 | 1,234,000 | -13.9 % |
| expected annual damage | 226 MEUR | 196 MEUR | -13.3 % |
| people flooded, 1959-2023 | 2,030,000 | 1,898,000 | -6.5 % |
| flood damage, 1959-2023 | 18.0 bn EUR | 17.1 bn EUR | -5.2 % |

- **Zone size.** The HQ100 zone grows by 13 % instead of 37 % from 1959 (867,000) to 2023. The ban keeps out the
  compliance share of the zone's part of the growth, and the growth before 1963 stays in the zone.
- **Damage.** The realised damage falls by less than the zone. The ban acts on the growth, and most of the people of
  2023 lived in the zone before the ban.
- **Approval** (2023, without, then with):
  - rural communities 45.7, then 30.7;
  - farmers 14.7, then 11.7;
  - industry 35.1, then 29.1;
  - environmental groups 28.9, then 38.9;
  - households 70.0, then 75.0.

Ybbs at Greimpersdorf (a catchment package, people scaled to the country), 2023:

| | Without | With the ban | Change |
|---|---|---|---|
| HQ100 zone | 1,192,000 | 1,076,000 | -9.7 % |
| expected annual damage | 39.3 MEUR | 35.8 MEUR | -8.8 % |

With the law `none`, every column of both runs is equal in every year: Austria 1950-2030 and Ybbs 1950-2040.

### A3. Groundwater protection zones

Scripted check: `zoning_run PACKAGE groundwater_protection 1 1990 2060 1`, strict zones from 1990.

| Ybbs at Greimpersdorf | 1999 | 2029 | 2060 |
|---|---|---|---|
| nitrogen leaching, t N a year (without, with) | 1,161, 1,144 (-1.5 %) | 824, 812 (-1.4 %) | 898, 885 (-1.5 %) |
| nitrate at the taps, mg/L (without, with) | 16.16, 16.14 | 17.20, 17.02 | 15.62, 15.38 (-1.5 %) |

The recharge area of the public intakes is small: Austria-wide, about 3.6 % of the area. The law therefore cuts the
leaching of a unit by `0.4 q z`, about 1 to 2 %. Because one groundwater box mixes the unit, the tap nitrate falls by
the same small share. A real well field draws mainly from its own zone; there the Lower Saxony cooperations lowered
the nitrate by about 18 %.

This is a negative result of the lumped model: the law costs the farmers' approval (-12 at full strictness) and 20
million EUR a year, for a tap effect of about 1.5 %. Open: a per-intake mixing share in the supply chain (the zone's
water at the intake), so that the law acts on the water that the intake draws.

Austria package, strict zones from 1990 (in force 1993):

| Austria | 2000 | 2030 | 2060 |
|---|---|---|---|
| nitrogen leaching, t N a year (without, with) | 139,700, 138,700 (-0.7 %) | 104,900, 104,100 (-0.8 %) | 100,300, 99,500 (-0.8 %) |
| nitrate at the taps, mg/L (without, with) | 32.37, 32.32 | 28.26, 28.15 | 26.39, 26.18 (-0.8 %) |
| approval of the farmers (without, with) | 29.8, 19.4 | 27.9, 18.0 | 23.6, 17.2 |
| approval of the utilities (without, with) | 53.1, 78.1 | 53.0, 78.0 | 52.8, 77.8 |

Over the country the effect is half that on the Ybbs, because most units draw their public water from few intakes.
The flood columns are equal in every year.

### A4. Tests

`zoning_tests.rs`: twelve tests of the bookkeeping, the recharge areas, the season loop, and no change without a law.
`zoning.rs` (upstream-game): two tests of the inputs. The scripted runs are above.

### B1. Allocation rule of new building land

`land_take_fit data/export/austria`: the CORINE growth of the built-up area of the 789 Austrian units, fit on one
period and check on the other. The features are those of the first year of each period (section 6 of
`docs/modules/zoning.md`).

| Period | Growth | Per day | New households | Per new household |
|---|---|---|---|---|
| 1990-2006 | 662.6 km2 | 11.3 ha | about 510,000 | about 1,300 m2 |
| 2006-2018 | 144.2 km2 | 3.3 ha | about 426,000 | 340 m2 |

| Rule | Checked on | R2 of the unit shares | Correlation | Growth in the top tenth |
|---|---|---|---|---|
| fitted 1990-2006 (the game's rule) | 2006-2018 | 0.35 | 0.62 | 43.0 % |
| by area | 2006-2018 | 0.25 | 0.55 | 37.7 % |
| by built-up area | 2006-2018 | 0.25 | 0.57 | 42.1 % |
| fitted 2006-2018 | 1990-2006 | 0.51 | | |
| by area | 1990-2006 | 0.34 | | |
| by built-up area | 1990-2006 | 0.01 | | |

The fitted rule beats both benchmarks out of sample in both directions, but explains only a third to a half of the
pattern. The two fits agree on the signs of the density (+0.87 and +1.11) and the relief (-14.0 and -3.5), and
disagree on the flood-zone share (+1.17 and -0.49). The game uses the rule of 1990-2006 and the land per household
of 2006-2018.

The two periods give per-household areas a factor of four apart. Three causes overlap: the land take slowed (UBA:
above 20 ha a day in the 2000s, 11.3 ha a day in 2021); CORINE 1990 and 2000 map changes in larger units than
CORINE 2006 to 2018; and part of the early growth is reclassification. The game's 340 m2 gives 3.5 ha a day in 2024 and
7.1 ha a day in 2030 in the UBA definition for Austria (UBA 2022-2025: 6.5 ha a day by the new method).

### B2. Laws of new building land, scripted

`zoning_run data/export/austria LAW LEVEL 1990 2030 1`. The laws are ordered in 1990 and in force from 1993. The
passive player's enforcement gives a compliance of about 0.55, so the target strictness 0.917 caps the land take at
14.8 ha a day.

| Austria, 2023 | Without | Cap at the target | Settlement boundaries (1) |
|---|---|---|---|
| built-up area (1990: 1,706 km2) | 2,516 km2 | 1,959 km2 | 2,528 km2 |
| flood damage, summed since 1950 | 18,008 MEUR | 17,921 MEUR (-0.5 %) | 18,036 MEUR (+0.2 %) |
| approval: rural communities | 45.7 | 34.2 | 33.7 |
| approval: industry | 35.1 | 25.5 | 30.1 |
| approval: households | 70.0 | 64.2 | 73.0 |
| approval: environmental groups | 28.9 | 48.2 | 40.9 |
| approval: farmers | 14.7 | 17.0 | 16.5 |

- **Cap.** The cap keeps 69 % of the record's built-up growth from 1990 to 2023 off the land (254 instead of 811 km2).
  The record's growth, in the UBA definition, is above 14.8 ha a day in every year from 1993 to 2012. From 2013
  to 2018 it is 6.6 to 6.8 ha a day, below the cap. CORINE holds 2018 to 2023, so those years have no growth. The lower
  sealing lowers the flood damage by 0.5 %. After 2023 the land take of the new households is 3.5 ha a day in 2024
  and 7.1 ha a day in 2030, below this cap, so the cap does not bind then. At full enforcement the cap is about
  4.7 ha a day.
- **Settlement boundaries.** The law moves the land between the units. The built-up total grows by 0.45 %,
  because the offsets are shares of the unit area and the land cover holds shares of the land without water and
  ice. The flood damage rises by 0.2 %: the land moves to the dense units, where more sealing meets more people.
  The flood-zone people do not change, because the land moves, not the people. Settlement boundaries are therefore
  a land-use law in the game, with no flood benefit; the flood benefit comes from the building ban (A2).
- **Ybbs at Greimpersdorf** (1990-2060): the cap lowers the built-up area of 2023 from 26.2 to 19.9 km2 and the
  flood damage by 0.7 %; settlement boundaries keep the total at 26.2 km2. With the law `none`, all columns of both
  runs are equal in every year, 1950-2060.

### Measurement: reference campaigns and scenarios

The measurement of main (`data/logs/meas/r9.sh`): the reference campaigns to 2100 and the scenarios of the three
packages, seeds 1 to 3, 96 runs. `scenarios.toml` and the references of `modes.toml` are unchanged. "Before" is the
measurement of main a30ae73 (the flood-damage merge); the runs of this branch use the same packages.

- **Land take after the record off** (`[land_take] after_record = false`, no law): all 96 logs are equal to those of
  main, except the timings. The zoning code changes nothing while no law is passed.
- **Land take after the record on** (the default, no law): the record years are unchanged in every run. The first
  differing season is 2029 or later. Only the runs on the Austria package that reach beyond 2023 move:

| Run (mean of 3 seeds) | Flood damage to the end, before | After | Other measures |
|---|---|---|---|
| campaign austria passive | 35,930 MEUR | 36,140 MEUR (+0.6 %) | unchanged |
| campaign austria steady | 33,270 MEUR | 33,470 MEUR (+0.6 %) | debt/GDP 0.00097 to 0.00098 |
| scenario austria last-ice passive | 29,900 MEUR | 30,110 MEUR (+0.7 %) | unchanged |
| scenario austria last-ice with laws and climate | 27,170 MEUR | 27,380 MEUR (+0.8 %) | points 58.10 to 58.13 |

The new built-up land seals soil, so a little more rain runs off and the floods cost a little more. After the room
limit of new land (`fill_within_room`), the Austria runs past 2023 were measured again; they are equal to those
above. The Ybbs
campaigns have no flood damage after 2023 in these runs, so their measures do not move. The other scenarios end
before 2024.
