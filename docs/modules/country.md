# Whole-country model (Austria as one connected model)

Roadmap item 11 (`docs/design.md`, section 9). Code: `sim/upstream-sim/src/assembly.rs` (assembly of member
models), per-unit parameters in `basin.rs` (`Basin::unit_land`, `Karst::unit_params`, `build_aquifer_zoned`) and
`river.rs` (`RiverNetwork::reach_velocity_ms`), `sim/upstream-sim/src/country.rs` (domain, river snapping,
regionalisation), CLI `upstream-cli assemble` (`assemble_cmd.rs`) and `upstream-cli country network|boundaries|
regionalise|run` (`country_cmd.rs`, `country_model.rs`), pipeline `pipeline/build_country.py` with the region table
`regions/austria/country.toml`, game package zones in `sim/upstream-godot/src/package.rs`. Units: m3/s, mm, km2,
days.

So far every game package is one catchment above one gauge (Ybbs, Traun, Oetztaler Ache). The player leads a
country, so the model has to cover the country: every river, every town, one budget and one set of laws. This
page is the design and the stage plan; the validation numbers are in `docs/validation.md`.

## 1. Design

### 1.1 Domain and partition

- **Terrain.** One country grid: Copernicus DEM GLO-90 (free licence with attribution, commercial use to be checked: `docs/verification.md` 12;
  `pipeline/dem_copernicus.py`), averaged to 200 m cells in EPSG:3035 over 46.15 to 49.25 N, 9.3 to 17.4 E
  (3128 x 1858 cells). The national BEV model (25 m, the catchment packages) ends at the border; the country
  model needs the foreign headwaters of rivers that enter Austria, and 25 m over the country (134 million
  cells) is far beyond what a coarse country model needs. Terrain analysis (depression filling, D8,
  accumulation, units) is the existing Rust code (`terrain.rs`), run once on the country grid.
- **Country mask and owners.** The country's territory rasterised on the grid (Natural Earth admin-0, public domain,
  selected by the ISO code of `region.toml`), and an owner grid with the country of every cell
  (`pipeline/country_mask.py`). The mask decides which foreign cells belong to the domain; the owner grid gives each
  unit the country that holds most of its cells (`country::unit_owners`), mapped to the neighbour ids of the society
  module by `[owners]` of the region table (`owners.csv` of the units folder and the game package). It decides who
  governs a unit, not the hydrology (1.5).
- **Domain.** All cells in the country plus every foreign cell whose water reaches a country cell, minus
  everything that drains through a **cut point**. A foreign river that carries the country's water and comes back
  (or joins a river that comes back) therefore stays in the model down to where it returns, with all its tributaries
  that are not cut. Cut points sit only on foreign rivers above the place where they meet the country's water
  (decision of 2026-11-24: player actions on every river must reach the rivers downstream). They are listed in the
  region table (`regions/austria/country.toml`); at each one the river leaves the model and its water re-enters as a
  boundary inflow (`docs/modules/boundaries.md`) with the neighbour id of the society module, so the
  diplomacy factor `border_flow_factor` acts on it:

  | Cut point | Why | Inflow series | Neighbour |
  |---|---|---|---|
  | Danube at Neu-Ulm, above the Iller | the Danube from the Black Forest and the Swabian Jura (the box holds 3,405 km2 of it) | GKD Neu-Ulm (7,578 km2) minus the Iller at Wiblingen from November 1970; before, Neu-Ulm (from November 1953) and Guenzburg, scaled | germany |
  | Woernitz at Harburg | Franconian Jura, no Austrian water | GKD Harburg from 1939 | germany |
  | Altmuehl at Beilngries | Franconian Jura | GKD Beilngries from November 1984; Eichstaett scaled before | germany |
  | Naab at Heitzenhofen | Upper Palatinate, 5,426 km2 | GKD Heitzenhofen from 1920 | germany |
  | Regen at Marienthal | Bavarian Forest, 2,621 km2 | GKD Marienthal from 1900 | germany |
  | Amper at Inkofen | Ammer, Ammersee, Wuerm above the Isar, 2,753 km2 | GKD Inkofen from 1925 | germany |
  | Mindel at Offingen, Guenz at Nattenhausen, Zusam at Pfaffenhofen | Swabian molasse | GKD from 1940, 1974 (before: Mindel scaled), 1931 | germany |
  | Schwarze Laber at Deuerling, Grosse Laber at Schoenach, Vils at Grafenmuehle, Ilz at Kalteneck | Jura, Lower Bavarian hills, Bavarian Forest | GKD from 1954, 1953, 1939, 1900 | germany |
  | Inn at Kajetansbruecke (Martina) | Engadin, 2,160 km2 | eHYD Kajetansbruecke, 1951-2023 | switzerland |
  | Alpenrhein at Bangs, above the Ill | Swiss and Liechtenstein Rhine, 4,650 km2 | eHYD Bangs from 1996; Lustenau minus Gisingen (Ill) 1951-1995 | switzerland |
  | March (Morava) above the Thaya | Moravia, 11,500 km2 (the box holds 7,782 km2) | eHYD Hohenau minus Bernhardsthal (Thaya) from 1999; Hohenau scaled 1986-1998; Angern scaled 1977-1985 | czechia |

  GKD is the Gewaesserkundlicher Dienst Bayern (Bayerisches Landesamt fuer Umwelt, CC BY 4.0,
  `pipeline/gkd_download.py`). A scaled fallback is the fallback gauge's series times the ratio of the means over
  the days both have (`boundary::fit_scale`): Hohenau times 0.47 for the March above the Thaya, for example. Days
  without any series (the March before 1977) get the mean of the same day of year (`docs/modules/boundaries.md`).

  **How the GKD records are obtained (2026-12-28).** By hand. `https://www.gkd.bayern.de/robots.txt` (state of April 2026) closes
  `/de/downloadcenter/enqueue_download` and `/de/downloadcenter/download` to every program, and there is no other way to a full record.
  `gkd_download.py` used these paths until 2026-12-28 with the header of a browser; it now sends no request, converts zips downloaded by hand and
  names the steps when one is missing. The site refused a later request with a plain client name, so its terms of use were not read again; the licence is
  the one noted when the records were fetched. The records on disk came through the closed paths. What rests on them:

  | Where | What | Committed or shipped |
  |---|---|---|
  | `data/raw/gkd-bayern` (67 gauges), `gkd-bayern-munich-virtual` (1) | the records | no |
  | `data/processed/austria/boundaries`, `gauges.csv`, `gauges-derived`, and their copies at 5 km | inflow series of 13 Bavarian cuts (part of the Neu-Ulm series is a difference with a second gauge); 25 validation gauges | no |
  | `data/export/austria/landscape/boundaries`, `austria-5km` | the same inflow series | **in the package**, not in git |
  | `regions/austria/params/zone-calibration/bavarian-molasse`, `inn-molasse` | parameter sets calibrated on 5 and 2 of the gauges | **committed**, and in the package as zones |
  | `regions/austria/params/regional/sets-*.csv`, `precipitation-*.csv` | choice of sets and precipitation factors; the validation gauges, the Bavarian ones among them, have a vote | **committed**, and in the package |
  | `docs/validation` | scores | committed (figures only) |

  Without them the 13 cuts would need another inflow (the mean of the day of year, or the simulated foreign land), the two zones another donor set, the step `sets` a new fit, and
  the packages, the references and the scenario targets a new measurement. Records downloaded by hand give the same files, so nothing derived would change.
  The gauge Neu-Ulm lies below the mouth of the Iller, which the model simulates. Until 2026-12-16 its whole record entered
  the model, and the Iller (54 m3/s) twice; the records show it: daily changes correlate at 0.95 with those at Wiblingen,
  Neu-Ulm is never below Wiblingen, and Neu-Ulm (122 m3/s) with the Guenz, Mindel, Zusam, Brenz and Woernitz (43 m3/s) leaves 27 m3/s
  for the ungauged 2,000 km2 above Donauwoerth (192 m3/s), while with the Iller added the sum exceeds the gauge.
- **Foreign stretches in the domain.** The Bavarian Danube from Neu-Ulm to Passau with the Iller (Breitach water of
  the Kleinwalsertal), the Lech with the Wertach (Tyrolean Lech and Vils), the Isar without the Amper (Scharnitz,
  Leutasch, Loisach from Ehrwald, the Karwendel valleys) and the tributaries without a usable gauge near the mouth
  (Brenz, Kammel, Schmutter, Paar, Ilm, Abens, Kleine Laber and the smaller streams). The smaller gauged tributaries
  are cut as well (table above): the regionalised parameters do poorly on the Bavarian molasse and Jura (validation),
  and observed water there improves the Danube; the Czech Thaya (Dyje) from the Austrian border through the Vranov and Nove Mlyny reservoirs with the
  Jihlava, Svratka and Svitava to the March; as before the Bavarian Inn between Kufstein and Passau (Mangfall, Alz
  with the Chiemsee, Rott), the Saalach and the Berchtesgaden Ache, the upper Drau in Italy and small Swiss,
  Slovenian and Hungarian border areas. The 200 m terrain joins the Thaya and the March in their floodplain about
  12 km above the real confluence; the March cut sits above that junction. In the flat Lechfeld the terrain routes
  the Wertach to the Danube beside the Lech instead of into it at Augsburg; both reach the Danube within 15 km.
- **Domain rule.** Country cells are always in the domain; a foreign cell is in it when its water reaches a country
  cell and passes no cut. Country cells above a cut (a border river above the cut point: 19 km2 above Bangs, 4 km2
  above Martina) drain into the reach that receives the cut's inflow; the observed series holds their water too, a
  double count of 23 km2 accepted so that actions there reach the river below.
- **Exits.** Rivers that leave the domain for good end in outlet units: the Danube at Wolfsthal with the March, the
  Rhine into Lake Constance, the Lainsitz (to the Vltava), the Leitha, Raab, Lafnitz and the Rabnitz (to the
  Hungarian Danube), the Mur and the Drau (Slovenia), and small border streams. Result: 130,784 km2 (the 83,995 km2
  of the country and 46,789 km2 abroad), 1,216 units, 36 outlets; owners 789 units Austria, 285 Germany, 104 Czechia,
  19 Slovakia, 9 Hungary, 5 Italy, 3 Switzerland, 2 Slovenia. The network is a forest with several
  outlets; the main outlet (the Danube exit) is the package's gauge unit. No exit carries water that comes back.
- **Units.** 50 x 50 cells of 200 m (10 km, about 100 km2) with slivers merged, about 1,000 units. The design
  draft sized the player country at 5 km cells (3,400); 10 km keeps the forcing package of the game below
  1 GB (units x 27,027 days x 6 float32) and a season step well below a second. The per-catchment packages
  (25 m terrain, 5 km units) stay for detailed play and calibration.

### 1.2 Members and coupling

The country is partitioned into **members**: the calibrated catchments (Ybbs above Opponitz, Ybbs between
Opponitz and Greimpersdorf, Traun above Steeg, Oetztaler Ache above Tumpen) and the regionalisation zones of
the rest. A member is a set of units with one parameter set.

Two couplings were considered:

1. **Lock step** of separate basins, each member's outlet feeding the next member's boundary inflow live
   every day (`BoundaryInflows::set_live`, exists since the boundary module).
2. **One network** with per-unit parameters: the members' units are concatenated, the outlet reach of an
   upstream member gets the receiving reach as its downstream reach, and every unit keeps its member's
   land parameters, flow velocity, karst parameters and aquifer cell.

Decision: one network (`upstream_sim::assembly::assemble`). Both give the same discharge (test
`assembled_equals_lock_step`, to 1e-9), but one network is one `Basin`: one game package, one water system
with sources and demand nodes anywhere in the country, river calls of senior rights along the whole river,
one quality network, one season step. Members on different terrain grids (the catchment packages) are
assembled by joining their networks (stage 2); the country model builds its units on one grid and assigns
the member parameters per unit (stage 3), which uses the same per-unit parameter paths.

Basin-wide stays basin-wide: the frozen-ground switch, the snow layer's and the land-cover layer's own
parameters, and the glacier layer's melt parameters (one set, from the Oetztal donor). Assembly of members
with these layers is refused for now; the country model attaches them once to the whole network.

### 1.3 Parameters for uncalibrated units (regionalisation)

Donors are the calibrated sets: Ybbs above Opponitz (limestone Alps, karst), Ybbs between Opponitz and
Greimpersdorf (flysch, molasse, valley gravels; the Greimpersdorf set), Traun above Steeg (Dachstein
karst, lakes), Oetztaler Ache above Tumpen (high Alpine, glaciers; Hargreaves PET in calibration), and since
2026-11-24 seven donors for the regions that had none: Lafnitz at Rohrbach (Wechsel crystalline), Gurk at
Maitratten-Gnesau (Gurktal Alps), Liesing at Kammern and Kainach at Voitsberg (Mur tributaries), Grosse Rodl at
Rottenegg (Muehlviertel), Kamp at Zwettl (Waldviertel) and Goellersbach at Obermallebarn (Weinviertel), and the
Bregenzerach at Au for the western flysch (Bregenzerwald). All carry the layered soil (`docs/modules/soil.md`); validation
in `docs/validation.md`, "layered soil and new donors" and "steady-state spin-up, twelve donors and parameter zones".

**Parameter zones** cover regions without a calibrated catchment: abroad, the catchment pipeline has neither the national
terrain model nor the gridded climate. A zone (`[[zone]]` of the region table) takes the units owned by given countries,
optionally only those upstream of a gauge and within an elevation range, and overrides the similarity for them. It is
calibrated where it is used: inside the country model (`upstream-cli country calibrate`, `country_zone.rs`), on the part of
the domain upstream of its calibration gauges, every other unit with its donor, the zone's units with the calibrated vector
(the donor vector with the layered soil), the country forcing and the steady-state spin-up; the objective is the mean over
the gauges of the donors' objective, with the donors' years, DDS runs and seeds (on several cores:
`docs/modules/calibration.md`). Two zones (2026-11-24): the Bavarian
molasse (German units of the Danube above Hofkirchen below 800 m mean elevation, 182 units) and the north-east (Czech and
Slovak units above the March at Angern, 114 units). The part leaves out the aquifer links across its edge, so the zones'
conductivity is bounded at 1e-4 m/s, where those links carry a negligible flux (a first Bavarian calibration up to 1e-2
m/s passed groundwater into the Inn foreland in the whole model). The precipitation corrections of the zones may go down
to 0.6 (the donors' lower bounds of 0.9 and 1.0 stand for gauge undercatch); since 2026-11-24 the German units run on
HYRAS-DE (1.4), the Czech and Slovak ones still on scaled ERA5-Land. The Bavarian set is a candidate only: since the
sets are chosen by the gauges (below) no unit takes it, and its 182 units run on other sets, 163 of them on the two sets of the Inn
molasse. Its set was calibrated again on 2026-12-27 (seed 3; score 0.93, before 0.85), which acts on the
country and the game only when the step `sets` is run again: 40 units would then take one of its seeds (validation entry 2026-12-26-15).

Two zones lie in Austria (2026-12-16): the upper Mur above Zeltweg (26 units, 3,348 km2) and the upper Enns above Admont
(20 units, 2,405 km2), north and south of the Niedere Tauern. There the grid's precipitation less the observed runoff
leaves only 150 to 400 mm a year for evapotranspiration at 1,400 to 1,850 m, and every gauge ran 20 to 40 % too dry with the
sets of the Gurk, Kainach and Liesing, whose precipitation corrections were fitted where the grid misses less. Both zones
keep the donors' bounds of the corrections (gauge undercatch). A part of the model may hold units with at most 1 % of
ice, which then run without it (`MAX_PART_ICE`). The gauges of the Enns lie 9 to 15 % in area off the unit outlets;
`scale_observed = true` of a zone (`--scale-observed 1`) scales the observed flow to the outlets, so that the corrections do
not fit that difference. The validation scores stay unscaled.

**Seed choice (round 4, 2026-11-24).** Every donor and zone is calibrated with three DDS seeds. Until round 3 the seed
with the best calibration objective was kept; since round 4 the country model decides (`build_country.py`, step
`seeds`, after `zones`): every seed runs in the country model with the other sets as they are and scores
`0.5 * (calibration objective + median 1963-1992 KGE of the country gauges the set serves)`, gauges with ten years or
more in that period; a set without such gauges would keep its objective. The calibration period only: no
validation-period data enters the choice. The objective measures a set on its own gauge, the second term on the units it
is transferred to, where a seed that fits its gauge equally well can fail (the Kamp seed 3 with the best objective,
0.883, gave the Krems at Imbach -0.24 in 1963-1992, seed 1 with 0.871 gives 0.25). In round 4 seven of fourteen sets
changed seed (`params-source.txt` of each set lists the terms); the north-east zone serves only one gauge with ten
years in 1963-1992, so its choice rests on that gauge.

**Aquifer of transferred parameter sets.** Every set's calibrated aquifer values hold at the level of the lithology
pattern (the region's table of log10 conductivity and specific yield per class, `regions/austria/lithology_aquifer.csv`) of
the catchment it was calibrated on: the calibrations move the map pattern to their values by the mean over their units
(`build_aquifer_spatial`). The country model moves each set's pattern to its values by the area mean over the units the
set serves (`--aquifer-level units`, the default; `build_aquifer_zoned` without a level). Units without mapped lithology
(abroad; the GeoSphere map ends at the border) take their set's calibrated values and do not enter the mean; until
2026-11-24 they entered it with a false pattern value of 0, which gave them conductivities about 10^5 times the calibrated
level and a specific yield of 0.001. History of the rule (`docs/validation/`, rounds 2 and 3 of the country calibration):
in round 2 the level was taken from the donor's own gauge catchment (`--aquifer-level catchment`, `donor_levels`, held
within the range of the catchment's 5 km block means), decided to stop a coupling seen at the Krems at Imbach, where a
zone that took Czech units from the Kamp set moved the Kamp set's Austrian units. That coupling came from the units without
mapped lithology (the Czech units had entered the Kamp set's mean with the value 0), not from the rule; the own-catchment
level carried calibrations made on crystalline rock into sediments (Lafnitz set in Burgenland: Burgenland 0.53 -> 0.26) and
was reverted in round 3 (decision of 2026-11-24). It stays selectable. The game builds the aquifer the same way
(`zones.csv` carries a level only under the catchment rule, `unit_geology.csv` the pattern), also for catchment packages,
whose calibrations used the pattern.

**Flow velocity of large rivers.** A donor's velocity is calibrated on the reaches of its catchment; the Danube, the Inn
and the Mur run through units of donors calibrated to 0.13 to 2.5 m/s on small streams. Reaches larger than the set's
reference area take the downstream hydraulic geometry. Since round 3 (2026-11-24) the donors are calibrated with the rule
in their own catchments, from a reference of 25 km2 (the units of the donor calibrations; `velocity_reference_km2` in the
parameter file, `upstream-cli basin --velocity-reference-km2`), so the calibrated velocity and the rule hold from the
smallest reach to the Danube; the zones use 25 km2 as well. Before, the reference was the donor's gauge catchment (the
rule then acted only beyond it) and 100 km2 for the zones. The rule is the downstream hydraulic
geometry, `v = v_set (A / A_ref)^0.1` with mean discharge in proportion to the upstream area `A` (Leopold and Maddock 1953,
The hydraulic geometry of stream channels and some physiographic implications, USGS Professional Paper 252: velocity grows
with discharge as `Q^0.1` downstream, width as `Q^0.5`, depth as `Q^0.4`; `river::downstream_velocity`). Reaches up to the
reference keep the calibrated velocity, so each donor's own catchment runs as calibrated. The upstream area is the area in
the domain (the area above a cut is not counted; at `A^0.1` a factor of 2 in area changes the velocity by 7 %).
**Routing of large rivers (Muskingum-Cunge, round 4, 2026-11-24).** The donors' velocities are effective values for
catchments of a few hundred km2, where they also stand for hillslope and small-channel storage: 0.16 to 0.64 m/s at
25 km2 for ten of the twelve donors, about 0.7 m/s on the Danube at Linz after the rule above. The flood waves of the
large rivers then arrived two to three days late: in 1963-1992 the Inn at Innsbruck and Schaerding, the Danube from
Aschach to Hainburg, the Mur and the Drau correlated best with the simulated flow shifted back by two or three days
(Hainburg: r 0.83, shifted 0.89), while the Bavarian Danube, the Enns and the Salzach, with faster sets, showed no
shift. Reaches with at least 2500 km2 upstream (`--channel-routing-km2`, `channel_routing_km2` in the basin-wide
parameter file; 0 for none) therefore route by Muskingum-Cunge with the travel time and the diffusion of their channel
geometry instead of a linear reservoir with the set's velocity (`upstream_sim::channel`): width `7.2 Q^0.5` and depth
`0.27 Q^0.39` at the mean discharge (Moody and Troutman 2002, Earth Surface Processes and Landforms 27, 1251-1266),
kinematic celerity `(5/3) v`, travel time `K = L / c` and weighting `X = (1 - q / (S0 c L)) / 2` with the unit-width
discharge `q` and the bed slope `S0` of the outlet elevations over 20 km (Cunge 1969, Journal of Hydraulic Research 7,
205-230; Ponce and Yevjevich 1978, Journal of the Hydraulics Division 104, 1663-1667). The day is cut into 24 steps
whose hydrographs pass from reach to reach; the reference discharge is the mean outflow of the spin-up cycle. The game
applies the same threshold. The threshold was chosen by the median 1963-1992 KGE over all gauges (1000, 2500 and
5000 km2 against none: 0.638, 0.644, 0.644 and 0.644; ties went to the higher r of the gauges above 5000 km2, 0.895
at 2500 against 0.888 at 5000). A natural floodplain store on the same reaches (`docs/modules/floodplains.md`) was
tried and not adopted: with a threshold near the bankfull flow it hardly acts on daily flows, and with a threshold of
twice the mean flow it lowered alpha only as a seasonal store, at the cost of the timing (Hainburg r 0.88 to 0.71).
The alpha excess of the Inn, the Drau, the Salzach and the Austrian Danube (1.2 to 1.4 in 1963-1992) sits in the
30-day means, not in the flood peaks (annual maxima 0.94 of the observed at Hainburg before this change); it points to
seasonal storage the country model leaves out, the Alpine storage reservoirs and the lakes.

**Routing at channel speed with local stores (flood-peak round, 2026-12-18 and 2026-12-19).** With the threshold of
2500 km2 the medium rivers (150 to 1,000 km2) passed their flood waves through a chain of linear reservoirs with the
donors' effective velocities, which spread the waves: their mean annual hourly maxima reached 0.77 to 0.83 of the eHYD
values in 1993-2023. Since this round every reach routes by Muskingum-Cunge (`channel_routing_km2 = 1` in
`regions/austria/country.toml` and `country-5km.toml`), and with `local_store = true` the runoff of each unit's own
catchment first passes a linear reservoir with the set's velocity (`RiverNetwork::set_local_store`): the calibrated
velocity then stands for the hillslope and the small channels of one unit, the channel carries the water from upstream
at its own celerity. The store is part of the water balance. Runs without a spin-up (catchment calibrations) take the
channel's reference discharge from the mean outflow of their first days (`set_reference_after`). Together with the
07:00 rain day (section 1.4) all twelve donors and the five zones were calibrated again with the peak objective
(`docs/modules/calibration.md`, "Flood-peak round"), and the seeds, sets and precipitation factors of section 1.3 fitted
again on 1963-1992. Country validation on the 10 km map, hourly step, same gauges, before and after: median KGE
1963-1992 0.776 to 0.794 and 1993-2023 0.742 to 0.759; mean annual hourly maximum against eHYD in 1993-2023 by
catchment size 0.89 (0-150 km2, before 1.02), 0.94 (150-400, before 0.77), 0.83 (400-1,000, before 0.83), 0.88
(1,000-10,000, before 0.79) and 0.96 (larger, before 0.99); daily maxima 0.87 to 0.91 below 1,000 km2 (before 0.83
and 0.84). The ratio of hourly to daily maximum is now too low on 400-1,000 km2 (1.38 against an observed 1.48),
too high before on the small catchments (2.11 against 1.71, now 1.77). On the 5 km map (sets and precipitation factors fitted again from the 10 km runs) the
median KGE of the same gauges rose from 0.765 / 0.737 to 0.796 / 0.760. Validation entry of 2026-12-19, "Flood peaks:
channel routing with local stores, 07:00 rain day and the peak objective".

**Flood form (2026-12-29, on for the 10 km map).** The model found 4 of 10 floods above the ten-year flood at gauges it had not seen, and 6 of 10 of its own were false. The third round of
`docs/research/flood-peaks.md` changed four things together, tested once on 109 gauges never used before: hits 0.37 to 0.50, false alarms 0.64 to 0.52, median low flow error no worse.
`[peaks]` in `country.toml` switches them (`pipeline/country_peaks.py`); `enabled = false` gives the country as before.

| Part | What | Where |
|---|---|---|
| Rain | the residuals of 873 eHYD rain gauges against the grid, interpolated (25 km) and added; the monthly mean of a unit stays | `rain_from_gauges.py`; the forcing without them stays in `units-50/forcing-grid` |
| Height bands | five bands of equal area in every unit for snow and rain, 6 K and 20 % of the rain per km; one soil column below | `height_bands.py`, `land::HeightBand`, `height_bands.csv` of the package, `country run --height-bands` |
| Local stores | the velocity follows the flow to the power 0.34 (`river::local_store_day`, Leopold and Maddock 1953) | `local_store_exponent` of `params.txt`, `country run --local-store-exponent` |
| Sets | every calibrated set in two faster versions (`<set>+fast`, `<set>+deep`), changed by the rules `[peaks.version]` | `peaks/params/` of the country folder |
| Choice | KGE, annual maximum, floods and low flow of 360 gauges (`regions/austria/flood_gauges.csv`) in 1963-1992 | `flood_sets.py`; tables `sets-peaks-austria.csv`, `precipitation-peaks-austria.csv` |

- The weight on low flow and the votes of all 360 gauges matter most for dry rivers: without them the Q95 error below 600 m grew by 0.13.
- The set of the glacier layer stays as calibrated. The calibration steps `zones` and `seeds` run only with the form off, because its versions start from their results.
- The 5 km map keeps its form: the bands and versions were not fitted there.
- The rain gauges need the bundle `data/raw/ehyd/nlv.zip` (540 MB); the step `homogenise` downloads it from eHYD when it is missing.
- Rebuild `target/release/upstream-cli` before the steps: the pipeline calls the program as it is and does not build it. The step `weather` keeps a generator that exists, so the old one must be moved away before the generator is fitted on the corrected rain.
- `export_flood_cache` comes last. A later export of any table changes the key of the flood record, and the game then simulates the record again at its first start.
- A package without `height_bands.csv` and `local_store_exponent` runs as before.
- **Late ground, tried and not adopted** (2026-12-30, `flood-peaks.md`, sections 28 to 34): the share of a unit above a height can get a store that spills late (`land::LateGround`, table of `late_ground.py`, `country run --late-ground`). It mends the storm response and the season of the high units but loses the flood of August 2005 on the upper Inn, so no package carries it. Without the table the runs are the same bit for bit.

**Bounded aquifer storage and the choice of sets (2026-12-20).** The flood-peak sets above left the aquifer storage
free; with it the groundwater nitrate of the foreland and the safe water of the passive campaign moved off. Two
recalibrations with the specific yield held within each unit's lithology range (thickness 5 to 40 m and 5 to 200 m) and
a decision rule fixed beforehand (`docs/modules/calibration.md`, "Bounded aquifer storage and the choice of sets") left
none of the three new set families qualified, so the maps run main's donor, zone and regional sets (`regions/austria/params/`)
with this section's routing and local stores, the 07:00 rain day and the specific-yield clamp. Same gauges, median KGE
1963-1992 / 1993-2023: 10 km 0.773 / 0.751 (main 0.776 / 0.742, flood-peak sets 0.794 / 0.759), 5 km 0.780 / 0.752
(main 0.765 / 0.737, flood-peak sets 0.796 / 0.760). The peak gain of the flood-peak sets is not kept: mean annual hourly
maximum over eHYD in 1993-2023 by catchment size 0.88, 0.77, 0.82, 0.84 and 1.06 (main 1.02, 0.77, 0.83, 0.79, 0.99).
Groundwater nitrate error 0.49 / 0.50 on the two halves (main 0.46 / 0.50), safe water of the passive campaign 0.912 in
1951 and 0.923 in 1960 (main 0.904 / 0.914). Validation entry 2026-12-20-01.

**Lakes and reservoirs in the country runs (round 5, 2026-11-24).** The country runs place the region table of the
`waterbodies` step (HydroLAKES, GDW, GLOBathy and the national volumes of `regions/austria/reservoirs.csv`; parameters in
`docs/modules/lakes.md`) as the game does: the bodies that exist in the first forcing year before the spin-up, the later
dams empty in their construction year (`--waterbodies`, `WaterbodySchedule`; the pipeline passes the table to the
`validate` and `seeds` steps, and the step now runs before them). On the domain of 1,216 units: 189 bodies, among them
the Salzkammergut lakes (Attersee, Traunsee, Mondsee, Hallstaetter See, Grundlsee, Irrsee; the Wolfgangsee on a side
stream share), the Carinthian lakes, Neusiedl (a lake with its weir, as in the game), the Bavarian lakes in the domain
(Chiemsee, Tegernsee, Walchensee, Waginger See; the Ammersee and Starnberger See lie above the Amper cut, whose observed
inflow carries them), the Forggensee (Rosshaupten) and Sylvenstein, the Alpine storage reservoirs (Koelnbrein,
Gepatsch, Schlegeis, Zillergruendl, Mooserboden, Durlassboden, Finstertal, Tauernmoos) and the run-of-river chains of
the Lech, the Danube and the Drau. Operation by purpose (`regions/common/waterbodies.toml`): hydropower storage follows
the seasonal rule curve that fills with the melt (25 % of the live storage in March and April, full in August and
September) and draws down in winter; flood control, supply and run-of-river keep their curves. The hydropower agent
(not yet merged) can replace the curves. Bodies on a side stream of their unit take the share of their catchment
(`docs/modules/lakes.md`, "Share"). Open then (solved in rounds 6 and 10): the transfer tunnels of the storage plants (Kaunertal, Kaprun, Malta and
Zillertal collect from neighbouring valleys) are not modelled, so the storage reservoirs see only their own catchment
share; one body per unit drops the Wasserfallboden beside the Mooserboden; the zone calibrations and the seed choice of
round 4 ran without water bodies.

**Reservoir operation, transfer tunnels and recalibration with the water bodies (round 6, 2026-11-25).** Reservoirs
whose purpose curve did not fit take their own rule from `regions/austria/reservoir_operation.csv` (the Kamp chain,
Vranov, Nove Mlyny, Dalesice, Brno, Vir I, Sylvenstein, the Forggensee), and three transfer tunnels with a published
capacity feed the Gepatsch, the Mooserboden (with the Wasserfallboden as one storage of 166 hm3) and the Koelnbrein
from neighbouring valleys (`[[diversion]]` of `regions/austria/supply.toml`; `docs/modules/lakes.md`, "Operation of
single reservoirs and transfer tunnels"). The two zones were calibrated again and the seed of every set chosen again
with the water bodies and tunnels in the runs (the zone calibration places those of its part). The Bavarian zone now
takes a rain correction at its lower bound (0.61) and a thick, slow aquifer (200 m, drain time 995 days); with it
the steady start of the spin-up stops at 400 steps with a storage error of 35 mm instead of 0.2 mm, and the
transient cycles settle it (3 cycles, last change 2.3 mm).

**Sets and precipitation chosen by the gauges (2026-12-17).** Similarity of climate and elevation is a guess about a unit;
the gauges around it are evidence. The step `sets` of `build_country.py` uses them in two fits, both on 1963-1992 alone, and
writes one committed table per map (`regions/austria/params/regional/`), which `regionalise` (`--assigned`), `country run` and
the game package (`--precipitation-factors`) read.

1. *The set of every unit* (`pipeline/parameter_sets.py`). Every set and every further seed of it (53 in all, `<set>@<seed>`)
   runs once on all units of the country. Each gauge scores each run by the modified KGE (half the weight), the KGE of the logarithms and
   the height of the annual maxima of the daily flow. A unit takes the set with the best mean over the
   gauges, weighted by distance (40 km), elevation (600 m), karst share (0.25) and catchment area; a gauge on a small river counts
   for its whole catchment. Without the maxima the choice damps the rivers: the medians of KGE rise as much, but the annual
   maxima of 150 to 1,000 km2 fall from 0.91 to 0.78 of the observed. A unit far from every gauge keeps its set by similarity.
2. *A factor on the precipitation of every unit* (`pipeline/precipitation_factors.py`). Over decades the runoff is the
   precipitation less the evapotranspiration, so the mean flow of a gauge shows what the grids miss and what a transferred
   correction adds. The logarithm of the factor is a Gaussian process over the units (a part shared by the units of a set, a part
   that fades with distance), conditioned on the gauges through the marginal runoff of Fu's curve; its four numbers are chosen by
   leaving out one gauge at a time. The factor multiplies the rain and the snow correction of the land column; the glaciers
   keep their own factor. A second round changes nothing.

Gauges whose water passes beside them (storage schemes, canals, rivers that lose water to gravel) are left out by a list with
reasons in `country.toml`. The sets lose their meaning as regions: a unit in the Alps may run with a set calibrated in the
lowland when the rivers around it behave that way. The 5 km map takes the scores from the runs of the 10 km map and fits the choice and
the factors on its own units. Where no gauge is, the fits are worth less: in river systems left out of both, the median KGE of 1993-2023 goes from 0.627 to
0.654 and that of the logarithms from 0.634 to 0.694, against 0.659 to 0.735 at the gauges that take part (validation entry of
2026-12-17, Rivers).

Regionalisation in Austria was compared by Parajka, Merz and Bloeschl (2005, Hydrology and Earth System
Sciences 9, 157-171): spatial proximity (kriging, nearest neighbour) and physical similarity of catchment
attributes performed best and similarly, regression of parameters on attributes worst; Oudin et al. (2008,
Water Resources Research 44, W03413) found the same for 913 French catchments. With four donors, the
method is **similarity by attributes with proximity as tie-break**: every unit takes the parameter set of the
donor whose attribute vector is closest (standardised distance over mean elevation, karst share, mean annual
precipitation and aridity index PET/P of the unit), with the centroid distance as a small additional term so
neighbouring units with similar attributes share a donor. The glacier layer is basin-wide and takes the melt
parameters and the glacier model (temperature index or radiation, `GlacierConfig`, `docs/modules/snow-glacier.md`) of the only glacier calibration (Oetztal). The donor of each unit is written to the unit table; the validation (stage 3) scores every gauge with the regionalised
sets and reports the donor mix.

The donors' land parameters include the precipitation corrections (`snow_correction`, `rain_correction`),
which partly compensate the gauge undercatch of the forcing in their region; transferring them is part of
the regionalisation and shows in the water balance of the validation gauges.

### 1.4 Forcing

- SPARTACUS (GeoSphere Austria, CC BY 4.0) covers Austria only (83,891 valid 1 km cells). The national
  yearly files of the data hub are downloaded once (`spartacus_download.py --full`, 5.4 GB for 1961-2023)
  instead of about 1,400 box requests (the API refuses requests over 10 million values).
- ERA5-Land point series (`era5land_points.py`) on a coarse lattice (0.2 degrees latitude by 0.3 degrees
  longitude, 337 nodes over the domain since the extension of 2026-11-24, 242 before) supply humidity, radiation and wind for Penman-Monteith and the years
  1950 to 1960; each cell takes the nearest lattice node. A full 0.1 degree set would need about 1,300 nodes at
  2.5 minutes each.
- German units: DWD HYRAS-DE (Deutscher Wetterdienst, gridded daily observations over Germany and the catchments of its
  rivers, 1 km; CC BY 4.0, quoted in `data/raw/dwd-hyras/SOURCE.txt`): precipitation and daily minimum and maximum
  temperature from 1951 (v6-0), relative humidity (v6-0, converted to vapour pressure by FAO-56 equation 19) and global
  radiation (5 km, v3-1, to 2020). `hyras_download.py` streams the yearly German files and keeps cut-outs of the box (about
  8 GB for 1950-2023), `export_hyras.py` writes them in the per-year format of the SPARTACUS export for the cells under
  units, and `upstream-cli forcing --gridded-2` takes them for every unit that SPARTACUS covers less than
  `min_gridded_coverage` and HYRAS at least that much; the reanalysis is scaled to HYRAS for 1950 and gives the wind.
  Before 2026-11-24 the German units ran on scaled ERA5-Land.
  Since round 3 (2026-11-24) HYRAS is matched to SPARTACUS, on which the donors' precipitation corrections were
  calibrated: the two datasets never cover the same cells, but the 33 units on the border have a mean over each; every
  HYRAS unit takes the monthly linear scaling (precipitation ratio, temperature shift) fitted on the pooled border units
  within 50 km over 1961-1990 (`--gridded-2-match-km`, `climate::border_scaling`). Mean factor 1.045 (0.88 to 1.15 per
  unit), maximum temperature +0.04 C (-0.49 C until 2026-12-26, when the two sides of a border unit were compared at
  different heights). Humidity, radiation and wind of the German units come from ERA5-Land, as for the
  Austrian units and the donor calibrations (`second_gridded_humidity_radiation = false`; HYRAS humidity and radiation
  are available with `--gridded-2-humidity-radiation 1`).
- The remaining units with less than half their area covered by gridded data (Czech, Slovak, Hungarian, Slovenian,
  Italian and Swiss units) use the reanalysis for the whole period, with the monthly linear scaling of the nearest unit
  that has gridded coverage (ERA5-Land overestimates Alpine precipitation; the neighbour's correction is the best local
  estimate). The nearest gridded unit can lie far away (the Svratka); the scaling there is a known weakness.
- Height of the covered part (2026-12-26, `--elevation-raster`, entry 2026-12-26-11): temperatures of units that a gridded
  source covers in part are moved from the mean height of the covered cells to that of the unit, by the monthly gradient
  of the complete units within 75 km; the border units of the matching and the shift of the units on reanalysis likewise.
  `forcing.json` lists `covered_elevation_m`; the step `climate` rebuilds a package without it.
- Precipitation day (2026-12-18, `[climate] rain_day_start = 7` in region.toml, `upstream-cli forcing --rain-day-start`).
  SPARTACUS sums the precipitation from 07:00 CET to 07:00 CET of the next day and dates the sum with the first day
  (`cell_methods`: "time: sum (7:00 CET to 7:00 CET day+1)"); HYRAS-DE does the same (06 to 06 UTC). The gauges' daily
  means run from midnight to midnight, so the evening and night rain of a day entered the model a day early. The forcing
  now moves the share of each gridded day that fell after midnight CET to the next day; the share comes from the hourly
  ERA5-Land precipitation of the unit's nodes (`climate::split_rain_days`; an even split by the hours when ERA5-Land has
  less than 0.1 mm), 24 % of the precipitation on the 10 km map, 21 to 27 % in the donor catchments. Temperature and the
  reanalysis days are unchanged. With the parameter sets of the time and no recalibration, the median KGE went from
  0.776 / 0.742 to 0.775 / 0.752 (1963-1992 / 1993-2023, 10 km map), and the simulated daily changes of the rivers below
  1000 km2 had correlated better with the observed ones of the next day (0.36, 0.28 and 0.25 for below 150, 150-400 and
  400-1000 km2) than they do now (0.11, 0.07, 0.08); same day 0.45 to 0.54, 0.49 to 0.55, 0.53 to 0.55.
- The country grid is too large for the full SPARTACUS cube in memory (191,000 cells x 23,000 days x 3
  variables = 53 GB). The forcing is aggregated per year in Rust (unit means per day, streamed year by
  year), then merged with the reanalysis as for the catchments.

### 1.5 Game side

- **One package** `data/export/austria/` with the country units (one `Basin`, parameter zones `zones.csv` and
  `unit_zones.csv` beside the basin-wide `params.txt`, boundary inflows with neighbour ids, several outlets).
- **Map.** Display grid of 1 km (about 600 x 330 cells) instead of 250 m; elevation bands, rivers and
  units as in the catchment packages. Settlements from the population grids aggregated to the larger cells.
- **Performance budget.** A season (about 90 days) of 1,000 units must step in under 0.5 s on the desktop;
  the catchment model with aquifer and karst needs about 0.1 microseconds per unit-day (the 38-unit
  Greimpersdorf model runs 27,027 days in 0.1 s), so the hydrology of a country season is about 10 ms; measured
  with glaciers and the sixteen boundary inflows: 40 ms per season of 1,216 units (`country run`).
- **Foreign units.** The package carries `owners.csv` (`unit,owner,neighbour`; owner = ISO 3166 alpha-3 code of the
  country holding most of the unit's cells in the owner grid of `pipeline/country_mask.py`; neighbour = `[[neighbour]]
  id` of `regions/<region>/society.toml` for a unit abroad, empty for the player's own units). `export_package` copies
  it, the loader reads it optionally (without it every unit is the player's), and the game rejects a neighbour id the
  society configuration lacks. Foreign units are simulated, not governed (`sim/upstream-godot/src/ownership.rs`):
  hydrology, demand, towns and water quality run, but every player action on them is refused with the owner's name
  ("unit N belongs to Germany: foreign units are simulated, not governed"), the player's demand multipliers and
  permit scale do not act on them, and the national figures (country scale for revenue and debt, capital, supply by
  sector, served and safe-water share, population, health, ecology index, wetland approval balance) count only the
  player's units; their units, area, people and demand are attributed to the neighbour (`Campaign::neighbour_shares`,
  shown in the Supply window). The map draws them greyed out and hatched, with the neighbour's name in the inspector,
  the status line and the labels of foreign towns. Laws, permits, quotas and every other rule of the player skip
  them, while physical effects (pollution and water carried by the rivers, climate) cross the border: the list per
  lever is in `docs/modules/society.md` ("Rules stop at the border, physics does not"). The neighbour figures do not
  yet feed the diplomacy AI or the border observations.
- **National versus per unit.** Budget, laws, approval, diplomacy, research and the climate state are
  national already (society module). Demand, settlements, wells, health, wetlands, glaciers, land cover and
  water quality stay per unit. Climate patterns (the CMIP6 and EURO-CORDEX scaling) are fitted per catchment
  so far; the country package takes the patterns of one catchment (the Ybbs at Greimpersdorf) as a stand-in
  until patterns are fitted over the country's box.

## 2. Stages

1. **Design** (this page). Done.
2. **Assembly mechanism with a strict test.** Done: per-unit parameters in the basin, `assembly::assemble`,
   `upstream-cli assemble`; the Ybbs at Greimpersdorf assembled from Ybbs above Opponitz and Ybbs between
   Opponitz and Greimpersdorf against the monolithic Greimpersdorf model (`docs/validation.md`,
   "Ybbs at Greimpersdorf assembled from two catchment models"): the join reproduces the monolithic model
   to NSE 0.999 with one parameter set; the donor parameter sets move the series more than the partition.
3. **Austria-wide network and units**, forcing for all units, regionalised parameters, boundary inflows;
   KGE per eHYD gauge in `docs/validation.md` ("Austria as one model"). Done: median KGE 0.25 (1963-1992) and
   0.22 (1993-2023) over 167 and 219 gauges; good where a donor fits (Inn, Danube, the Ybbs and Traun regions),
   poor on the crystalline south and east and the northern molasse, for which no donor existed. With seven new
   donors and the layered soil (2026-11-24): 0.61 and 0.56, 68 % and 61 % of the gauges above 0.5. On the extended domain
   of 1,216 units with twelve donors and the two parameter zones (2026-11-24): 0.65 and 0.62, 72 % and 68 % above 0.5;
   the Austrian Danube 0.61 to 0.81, the Bavarian Danube 0.79 to 0.90. With HYRAS-DE for the German units, the donor
   catchment's aquifer level, the downstream velocity and the recalibrated zones (round 2, 2026-11-24): 0.63 and 0.60;
   the Austrian Danube 0.70 to 0.81 with r 0.84 (0.77 before), the Bavarian Danube 0.84 to 0.90; Burgenland lower under
   the decided aquifer rule (`docs/validation/`, "HYRAS-DE forcing abroad, aquifer levels of the donors"). Round 3
   (served-units aquifer rule, donors recalibrated with the velocity rule, HYRAS matched to SPARTACUS, zones without the
   snow sink): 0.644 and 0.608; Burgenland 0.57 / 0.47, the Austrian Danube 0.67 to 0.79, the Bavarian Danube 0.82 to 0.87.
   Round 4 (seed choice by calibration-period skill, Muskingum-Cunge routing of the reaches above 2500 km2): 0.645 and
   0.602; the Austrian Danube r 0.88 (0.82), its KGE 0.63 to 0.73 because alpha rose to 1.23 to 1.33; the Krems at
   Imbach 0.29 (-0.12), the Mur 0.81 to 0.82 (0.76). Round 5 (lakes and reservoirs in the country runs): 0.662 and
   0.609; the Austrian Danube 0.71 to 0.80 (alpha 1.15 to 1.25), the Inn at Schaerding 0.70, the Traun at Ebensee 0.70.
   Round 6 (reservoir operation, transfer tunnels, zones and seeds again with the water bodies): 0.662 and 0.624; the
   Thaya at Hardegg 0.71 (0.49), the Kamp at Stiefern 0.79 (0.73), the Drau at Amlach 0.73 (0.69), all in 1993-2023.
   Round 10 (2026-12-17; gauges below cuts at their place, storage schemes, sets and precipitation by the gauges, 1.3): 0.776
   and 0.742 at 10 km; the Danube at Aschach 0.88, the Inn at Schaerding 0.88, the March at Angern 0.92 in 1993-2023.
4. **Country game package** and loading in the game. Done: `data/export/austria` plays from 1950 with budget,
   laws, demand, towns, glaciers, wetlands, health and the cut inflows; the country package passes
   `frontend/scripts/smoke.gd`, and `frontend/check.sh` passes with the default package unchanged. Since 2026-11-24 the
   spin-up starts the aquifer from a steady state (`docs/modules/groundwater.md`); the package with the twelve donors and
   the zones converges in 4 cycles, after round 2 in 9 (the same as the country run).

## 3. Implementation (stage 3)

Pipeline: `uv run --project pipeline python -I pipeline/build_country.py regions/austria/country.toml` with the steps

1. **terrain**: GLO-90 tiles (`data/raw/copernicus-dem/glo90/`, 66 tiles) averaged to 200 m (3128 x 1858 cells),
   the country mask (Natural Earth, 83,995 km2 of Austria on the grid) and the lithology of the GeoSphere map.
2. **network** (`upstream-cli country network`): depression filling, D8 and accumulation of the 5.8 million cells in
   0.9 s; the cut points snapped (`country::snap_to_river`: the nearest cell with at least the given upstream area,
   for rivers whose catchment the box does not hold; otherwise the area match); the domain
   (`country::domain`); the units (`terrain::unit_catchments`). Rivers that leave the domain inside a block whose
   largest river is another one get their own outlet unit, and slivers that drain out of the domain through no
   outlet join a neighbouring unit (both new in `unit_catchments`; a single catchment has neither, its unit
   networks are unchanged, checked bit for bit on ybbs-opponitz). Units whose outlet drains into a cut join the reach
   that receives the cut's inflow. Result (extended domain of 2026-11-24): 130,784 km2 (the 83,995 km2 of the country
   and 46,789 km2 abroad), 1,216 units, 36 outlets; 789 units belong to Austria (`owners.csv`). Before the extension:
   96,184 km2, 909 units, 59 outlets (the Lech, Isar, Breitach and Thaya left the domain at the border).
3. **glaciers**: the Austrian Glacier Inventory 1969 (GI 1, 803 outlines, 544 km2) on the grid and the band tables
   per unit (`upstream-cli glaciers`), the start geometry of the 1950 game as for the Oetztal. The geometry is held
   until the survey of 1969 (`[glaciers] hold_until_survey`), and the step **glacier_balance** (after regionalise) fits a
   precipitation factor per glacier to the inventory of 1998 (`docs/modules/snow-glacier.md`, "Start geometry"). The ice
   thickness comes from `[glaciers] volume_scaling` and `thickness_profile` (same page, "Geometry that keeps its tongues").
4. **gauges**: every eHYD discharge gauge with a daily series and at least 100 km2 (372 gauges), plus the GKD gauges of
   `[[validation.gauge]]` on the foreign rivers (Danube at Donauwoerth, Kelheim, Schwabelweis and Hofkirchen, Isar at
   Munich and Plattling), with their upstream area on the terrain grid.
5. **climate**: the national SPARTACUS files (`spartacus_download.py --full`), exported per year with only the
   83,891 cells that hold data (`export_spartacus.py --national`, 22 GB as float32), the ERA5-Land nodes of the
   0.2 x 0.3 degree lattice (337 nodes in `[climate] reanalysis_cache`, `era5land_points.py --lattice 0.2,0.3
   --workers 8`; the 95 nodes of the extension took 90 minutes), and the forcing package
   (`upstream-cli forcing` reads the years one after the other; `--reanalysis-below 0.5`: 441 units with less than
   half their area in SPARTACUS take the scaled reanalysis on every day, with the monthly scaling of the nearest
   unit that has SPARTACUS). About a minute for 1,216 units and 27,027 days.
6. **boundaries** (`upstream-cli country boundaries`): the cut series as gauge sums and differences with fallback
   pairs (`boundary::combine_series`) and the standard boundary table, so the catchment tools and the game package
   read the cuts like any other boundary inflow.
7. **regionalise** (`upstream-cli country regionalise`): attributes per unit, donor footprints on the grid (the
   gauge snapped by area, units with at least half their cells upstream of it), the assignment, the units of the
   parameter zones (1.3), and the parameter zones (`zones.csv`, `unit_zones.csv`, `zones/<donor>.txt`,
   `params-basin-karst.txt`) that the game package copies. They are written beside the table `--out`: the build passes the
   units folder, a trial with another `--out` leaves the units folder as it is.
   **zones** (`upstream-cli country calibrate`, one run per zone and seed, `--zone` and `--seed` to run them in
   parallel): the calibration of the parameter zones against the current regionalisation, in
   `zone-calibration/<zone>/seed-<n>/`; the best calibration objective becomes the zone's `params`. Then regionalise and
   validate again. About 0.6 s (north-east, 141 units) and 1.4 s (Bavaria, 226 units) per evaluation.
8. **validate** (`upstream-cli country run`): the model spun up like the game package (cycles of the first year, the
   aquifer heads started from a steady state, `docs/modules/groundwater.md`), with every unit's donor land, velocity,
   aquifer and karst parameters (`build_aquifer_zoned`: each set's aquifer values at the pattern level of its calibration
   catchment, 1.3), the reach velocities of the downstream hydraulic geometry (1.3), the
   reference evapotranspiration each donor was calibrated with, the glaciers with the Oetztal melt parameters, and
   the cut inflows; gauges are placed on the unit outlet whose upstream area is closest to the published one
   (within 20 %, and on the gauge's own flow path); KGE per gauge for 1963-1992 and 1993-2023.
9. **population**, **display**: the population rasters and demand tables per unit, and the game package (stage 4).
   With `regions/<country>/population_abroad.toml` the population step also puts the municipalities abroad on the grid
   (`population_abroad.py`: BKG VG250 for Bavaria with GENESIS 12411-002 and the 1950 and 1987 censuses of Heft 451 read by
   `bavaria_heft451.py`, CUZK RUIAN for Czechia with the CZSO censuses 1950-2021, one zone per country part scaled with
   a population index for Baden-Wuerttemberg and the small parts), so the GHS-POP pattern abroad is scaled to municipal
   totals as at home, and the demand tables of foreign units take the connection rates of their owner
   (`supply.connection_rate_by_owner` of the water-use table). Details: `docs/research/foreign-population.md`,
   Implementation.

## 4. Game package (stage 4)

`build_country.py --steps population,wetlands,climate_patterns,weather,display` writes `data/export/austria/`:

- the display terrain at 1 km (608 x 403 cells since the extension, 594 x 322 before; `terrain_export.py --block 5`, rivers from 150 km2), the units
  with their parameter zones (`zones.csv`, `unit_zones.csv`, `zones/<donor>.txt`; `params.txt` holds the glacier
  donor's set, which the basin-wide glacier layer and the frozen-ground switch read), the forcing package (788 MB:
  1,216 units x 27,027 days x 6 float32), `owners.csv` (1.5), the observed Danube at Thebnerstrassl as the outlet record;
- the landscape components the country has data for: the sixteen cut inflows (`landscape/boundaries`, with their
  neighbour ids), the glaciers of the 1969 inventory, the wetlands (present CORINE 1990 extent, GLWD v2 potential);
- the demand tables of 1951, 1971, 1991, 2011 and 2023 from the population rasters (GHS-POP tiles R4_C19 and
  R4_C20, scaled to the municipal censuses at home and, since the census abroad of 2026-11-24, in Bavaria and Czechia
  too, with population indices for the other foreign parts; 9.3 million people in Austrian units, 6.7 million in German
  and 1.5 million in Czech units in 2023, 7.1, 4.1 and 1.3 million in 1951; foreign units with the connection rates of
  their owner), and the settlements and industry (`export_sites`: 795 settlements since the census abroad, before 782, and 1,071
  industrial sites; 356 towns from the Austrian municipal data, 426 named after GeoNames places, 411 of them in
  units abroad, and 160 industrial estates abroad from the GHSL non-residential built-up surface,
  `docs/modules/sites.md`, Sites abroad);
- the climate files (`export_climate`): the patterns of the Ybbs at Greimpersdorf as a stand-in
  (`[climate] patterns_from`), the heavy-day shares and land parameters per unit from the package, and the
  weather generator trained on the country forcing (for the extended package of 2026-11-24 the fit was still running
  at the export: the package has no generator until the steps `weather` and `display` are rerun).

The landscape layers the catchment packages have came into the country package on 2026-11-24 (section 6).

Game changes: parameter zones in `package.rs` and `game.rs` (land, velocity, aquifer, karst, initial soil, PET
method per zone; a test checks that zones with the package's own parameters change nothing and that other zones
keep the balance closed), several outlets (the package outlet is the largest river; the season balance counts the
water leaving through the others, `SeasonReport::other_outlets_mm`), and a camera that zooms out to fit the
country map (`main.gd`).

## 6. Landscape layers and supply of the country package (2026-11-24)

### 6.1 Audit: Ybbs package against the country package

Every layer and view of the Ybbs package (`data/export/ybbs-opponitz`) against the country package as merged on
2026-11-24, and what closes the gap. Views whose layer is missing show as unavailable (`Runtime::has_layer`) or
draw nothing.

| Layer or view | Ybbs | Country before | Now | How |
|---|---|---|---|---|
| Land cover (view, land-use tool, CO2 per class, tile hydrology) | yes | no | yes | step `landcover`: WorldCover 2021 sampled at the 200 m cell centres, CORINE 1990-2018 (Austria only; units abroad keep their present mix through the survey years), HILDA+ 1950-1990; shares per unit 1950-2023 |
| Moisture recycling (item 13) | links only offline | no | yes | step `moisture` (UTrack, 26 one-degree cells); the package keeps the links between unit cells (`moisture` component) |
| Lakes and reservoirs (Lakes view, storage, rule curves, lake quality boxes) | Lunzer See | no | 78 lakes, 29 reservoirs | step `waterbodies` (HydroLAKES, GDW, GLOBathy) with national volumes for five Upper Austrian lakes (`reservoirs.csv`) |
| Water quality (Quality, Nitrate, Faecal bacteria, River temperature views; lab stations; tap water; sites coloured by quality) | yes | no | yes | step `loads`: HydroWASTE plants of Austria and the neighbours in the domain (764 plants), land use from the WorldCover raster, Eurostat surplus, OSM roads, 300 eHYD temperature gauges; E-PRTR industry: `loads-eprtr/industry.csv` of branch `infra/data-sources` (53 facilities, 2026-11-25), not yet in the package |
| Health view (cholera, death registry, surveillance) | yes | unavailable | yes | needs the drinking-water chain of the quality layer (`has_layer`: `quality.supply`) |
| Irrigation (FAO-56 fields, agricultural demand) | yes | no | yes | step `irrigation`: INVEKOS parcels of 2024 for the whole country (fiboa GeoParquet copy), rasterised, irrigated area by district, weighted inside it by groundwater body (`irrigation_districts.py`), `irrigation units` run; step `display` adds the limit levels of the wells (`export_well_limits`) |
| Wetlands | yes | yes | yes, potential without lakes | the potential was computed before the lakes existed; rerun with the lake mask (2,584 instead of 2,680 km2) |
| Glaciers, boundary inflows | no (Ybbs) | yes | yes | unchanged |
| Climate patterns | Ybbs CMIP6 + EURO-CORDEX | copied from the Ybbs | fitted over the country box when the downloads finish (step `climate_patterns`) | see 6.3 |
| Weather generator | yes | fit running in main | as main | `weather` is symlinked once the fit exists |
| Supply lines (Vienna's spring water mains) | none | none | yes | step `supply`, region table `supply.toml` (6.2) |
| Groundwater, karst, springs, geology, soil-frost diagnostic, observation network and stations | yes | yes | yes | come from the basin and the knowledge tables; no package component |

Not in either package: eHYD spring and groundwater-well series (calibration only), the MODFLOW valley aquifer
(offline tool). E-PRTR industrial releases: the table exists since 2026-11-25 (`data/processed/eprtr/at-water.csv`,
from the Zenodo copy of the EEA v16 tables); the country package gets them with the steps `loads`, `display`.

### 6.2 Supply of the towns

The passive player of the first country package ran into about 15 bn EUR of debt by 2020: only a third of the
public demand was delivered (2001-2010: 221 of 655 Mm3 per year in the domain), because the existing intakes of a
unit were sized once on the 1951 demand while the connection rate of the demand tables rises from 35 to 93 %.
Two changes (`sim/upstream-godot/src/water.rs`):

- **Municipal works follow the demand** (`[supply.municipal_works] follow_demand` of `regions/austria/water_use.toml`):
  each season the existing wells, spring catchment and river intake of every unit are raised to the baseline factors
  of `regions/common/actions.toml` times the demand of the year, never lowered; the player's projects add to them.
  Public supply is a municipal duty in Austria and the fund pays the connection grants already (society module).
  The growth has a price: the added capacity is eligible investment (300 EUR per m3/day) and its operation costs
  9 EUR per m3/day and year (budget line "Municipal waterworks", `docs/modules/society.md`).
- **Supply lines of the record** (`Transfer`): `regions/<country>/supply.toml` lists long-distance lines (source
  point and kind, town point and radius, year, capacity); step `supply` places them on the units, `export_demand`
  carries `supply/transfers.csv`, and from its year a line adds its capacity to the source and links every town unit
  to it. Austria: the I. (1873, 220,000 m3/day, Rax and Schneeberg springs) and II. (1910, 217,000 m3/day,
  Hochschwab springs) Wiener Hochquellenleitung and the groundwater works Lobau (1966, 80,000 m3/day, unit
  432) and Moosbrunn (2006, 62,000 m3/day, unit 521, both `source = "aquifer"`) to the Vienna units 389, 392, 430,
  431 and 432 (units where at least half of the residents live in Vienna, `to = { zones, min_people_share }`; unit numbers
  of the 1,216-unit network). Until 2026-12-22 the area within 12 km of the Stephansplatz chose the units and missed 392,
  the Marchfeld unit with 263,000 Viennese (validation entry 2026-12-22-06); its other residents, 23 %, are served too.
  A line is the first link of its town units (the town's main source, before the own wells and the river intake). A spring line names the area of the spring catchments it collects (`catchment_km2`) and draws on every unit
  of it: the karst cells of the lithology map nearest to the spring points, until their karst area reaches the
  catchment; each unit carries its part of the capacity (`pipeline/supply_springs.py`, 2026-12-16). Vienna's two lines
  share the 675 km2 of protected spring areas by capacity (340 and 335 km2; Wiener Wasser, "Der Weg des Wiener
  Wassers"). Before, a line drew on the units under its points, so its water depended on the unit size:

  | Deliverable, 1,000 m3/day, January / mean of the year 1950-2023 | 10 km | 5 km |
  |---|---|---|
  | I. line (220), units under three points | 122 / 147 | 68 / 83 |
  | I. line, spring catchment | 217 / 216 | 213 / 213 |
  | II. line (217), unit under the Klaefferquelle | 217 / 217 | 102 / 171 |
  | II. line, spring catchment | 217 / 217 | 217 / 217 |

  (Monthly mean spring flow of each unit, at most its part of the capacity; `country run --unit-flow-out`.)

Delivered public water (2001-2010, domain): household 482 of 485 Mm3 per year, industry 169 of 170; Vienna's units
0.96 to 0.97 of their demand. The domain's public withdrawal (0.73 bn m3 per year in 2011, of it about 1.5 million
people abroad) puts Austria at about 0.63 bn m3 per year, inside the 0.6 to 0.7 bn of the statistics. The irrigated farms get their own wells (`farm_wells_mm_day`, 10 mm per day
over the irrigated area). Passive player 1950-2020: 6.1 bn EUR debt at the end of 2020 instead of 15.1 bn (8.6 bn with the cost of the municipal works, `docs/validation.md`); without the
sewer connection grants that the quality layer brings in (its sewer share), a reserve of 2.1 bn (`docs/validation.md`).

### 6.3 Climate patterns of the country

`climate_patterns` without `patterns_from` fits the CMIP6 daily (6 models, box widened by 1.5 degrees), the monthly
15-model ensemble and the EURO-CORDEX total precipitation over the country box (46.15-49.25 N, 9.3-17.4 E), as for a
catchment; the regional cut-outs go to `data/raw/euro-cordex-<name>`. One pattern for the whole country (open: per-unit
patterns for the Alpine west and the Pannonian east). Status 2026-11-24: the CMIP6 daily and monthly downloads of the
country box are complete; the EURO-CORDEX cut-outs were still downloading at the end of the session (27 of the run
files done), so the package kept the Ybbs patterns as the stand-in. Since 2026-11-25 the package takes the patterns
fitted over the country box (`patterns_from` removed): CMIP6 daily (6 models) and monthly (15 models), and the
EURO-CORDEX precipitation of the 8 complete runs (5 driving models: CNRM-CM5 with HIRHAM5, RACMO22E and REMO2015,
IPSL-CM5A-MR, HadGEM2-ES, MPI-ESM-LR and NorESM1-M with HIRHAM5, NorESM1-M with RACMO22E). Missing, because the ESGF
index (esgf-data.dkrz.de) did not answer on 2026-11-25: CNRM-CM5 and MPI-ESM-LR with CCLM4-8-17 (rcp85), HadGEM2-ES with
CCLM4-8-17, HadREM3-GA7-05 and RACMO22E, MPI-ESM-LR with RACMO22E (historical) and REMO2015, NorESM1-M with REMO2015.
The temperature of NorESM1-M with HIRHAM5 is left out (its rcp85 file of 2051-2055 holds 0 and up to 1e17 K,
`cordex_convert.py`). A later `climate_patterns` step completes the runs when the index answers (`cordex_download.py`
now fails fast on a dead index and the fit goes on with the runs on disk).

Completed on 2026-11-25 (branch `infra/data-sources`): `cordex_download.py` tries the ESGF indexes of DKRZ, LIU, NCI
and CEDA in turn; through LIU all 16 runs were fetched into `data/raw/euro-cordex-austria-r2` (`[climate] cordex_raw`).
The fit takes 15 (HadGEM2-ES with CCLM4-8-17 is broken at the source). The pattern changes little: annual mean
+1.9 -> +2.0 % per K, May and June 0 -> +1 % per K, February +5.2 -> +4.3 % per K, smaller spread between the members
(`docs/validation/`, "Country climate patterns with all EURO-CORDEX runs"). The package is rebuilt by deleting
`climate/patterns-monthly-cordex.csv`, `climate/patterns-cordex-regional.csv` and `cordex/` and running the steps
`climate_patterns,display`.

### 6.4 Speed

A campaign turn of the country package (season, 909 units, with water use, quality and health chain and society):
151 ms before the layers, 1,255 ms with them before tuning (and about 1 s more from the irrigation fields), about
300 ms after (`real_campaign_season_time`; 280 to 470 ms on a machine under load): the drinking-water chain keeps the
volumes per node sparse, the cholera mixing runs row by row, land tiles without area are skipped, the irrigation
efficiency per unit is computed once instead of scanning all field groups every day, and the game steps the irrigated
fields only (rainfed fields ask for no water). Loading and spin-up take 25 to 30 s (lakes and tiles slow the convergence of the spin-up; 9 s without the
layers).

### 6.5 The complete package on the 1,216-unit network (2026-11-25)

`build_country.py regions/austria/country.toml` with the steps population (the municipalities abroad copied from the
population worktree), landcover, moisture, waterbodies, supply (Vienna mains and transfer tunnels), hydropower, loads,
irrigation, wetlands (with the GLWD peat soils), sediment, ecology (the NGP 2021 survey), climate_patterns, weather
(`--threads 7`: 1,216 units in 11 minutes, 9.4 GB peak, `generator.bin` 224 MB at residual rank 400) and display.
Package `data/export/austria`: 1.0 GB (forcing 753 MB, climate 214 MB, landscape 34 MB, flood-record cache 0.7 MB);
`check_package.gd`, `smoke.gd` and `smoke_climate.gd` pass. Loading: 73 s without the flood-record cache, 6 s with
it (`load_timing.gd`); a passive campaign 1950-2025 runs 304 seasons in about 7 minutes.

A passive campaign (`real_campaign_report_of_a_passive_player`, `docs/validation/`, "Complete country package")
showed what the larger package exposed and what was changed:

- National figures were scaled to the 1951 population (6.9 million in every decade); a package whose own units cover
  the country takes `k = 1` (`Campaign::scale`).
- Day Zero counted every lake and Alpine storage reservoir upstream of Vienna as its reserve and every shortfall,
  also of intake capacity, as its deficit; now the supply sources of the capital and only water that was not there,
  from 10 % of the capital's demand (`[day_zero] warn_shortage`).
- The flood statistics were fitted on the daily model while the game ran the hourly step of the small catchments,
  so the flash floods of the dry east had return periods of 1e12 years and inf and about 1 bn EUR of repairs a
  year; the hourly step is now attached before the fit.
- Nitrate reached grams per litre where water and nitrogen parted: Alpine aquifers with little recharge, reaches that
  end the day almost empty, units whose runoff a wetland holds back. Recharge and local inflow then carried at most
  50 mg/L nitrate-N (the rest waited for later water), reaches report the water that left them and units with a lake
  the lake's water. Haag (unit 509) fell from 112 to below 50 mg/L. The 50 mg/L bound was replaced in round 7 (6.6).
- A lake placed on a unit with glaciers or wetlands created water (the Mooserboden in 1955), now fixed in
  `Basin::set_waterbody`; foreign units no longer offer wastewater upgrades.

### 6.6 Plausibility round (round 7, 2026-11-25)

Passive campaign 1950-2025 on the re-exported package (`docs/validation/`, "Plausibility round on the country
package"):

- Fund: the flood and hazard repair that the water fund books is paid by the Katastrophenfonds from 1966 (revenue line
  "Disaster fund", `docs/modules/society.md`); passive debt 3.65 bn EUR in 2025 instead of 12.5 bn. The remaining
  deficit is the levy against the grants of the 1970s to 1990s (the pre-1993 loans of the Wasserwirtschaftsfonds and
  their repayments are not modelled).
- Floods: GEV by regional L-moments instead of Gumbel by moments; floods rarer than 300 years are named "beyond the
  record". HQ100 of twelve gauges at 0.6 to 1.3 of the eHYD daily-mean statistics (median 0.85).
- Vienna: the I. Hochquellenleitung from three spring areas, the groundwater works Lobau and Moosbrunn; no water
  shortage of the capital in 304 seasons (one Day Zero season before).
- Nitrate: the 50 mg/L bound replaced by transport with the water (seepage water, wetland retention, local water of
  the reach); reach maxima 35 to 43 mg/L nitrate-N from 1970. Groundwater of the dry east is 2 to 9 times the
  GZUEV bodies (constant leaching share 0.30), the south and west agree within about 2.

### 6.7 Round 8 (2026-11-25): leaching by water, homogenised Oetztal

- The leached share of the nitrogen surplus follows the unit's precipitation surplus (MITERRA-Europe factor, Velthof
  et al. 2009; `docs/modules/quality.md`), chosen on half of the GZUEV groundwater bodies; the catchment packages
  carry it too (`regions/austria/quality.toml`).
- The Oetztal above Tumpen is homogenised against Obergurgl in the country forcing (step `homogenise`, `[[homogenise]]`
  of the country table); the glacier donor `oetztaler-ache-tumpen` is recalibrated on the homogenised catchment forcing
  (DDS batch 4, three seeds, seed chosen by the recorded rule: seed 1). Country validation `validation-r8-final`: KGE
  median 0.663 (1963-1992) and 0.631 (1993-2023).

### 6.8 Isar and Danube volumes (2026-11-25)

The Isar at Munich is validated against the GKD summation gauge with the Stadtbäche (16005703, MQ 91.8 m3/s): the channel
gauge 16005701 misses the 27 m3/s of the Stadtbäche that return below it. The Achensee drains to the Inn at Jenbach since
1927 (diversion line of `supply.toml`). Munich beta 1.67 -> 1.06 (1993-2023), KGE -0.03 -> 0.33; the timing error (alpha
1.6) comes from the Traun donor's precipitation corrections on the Karwendel units (sensitivity in the validation entry
2026-11-25-16). Published reservoir catchments for the Schlegeis, Finstertal and Gepatsch (`reservoir_operation.csv`);
the Danube's seasonal excess is mostly snowmelt timing (Hainburg alpha 1.146 -> 1.143). Median KGE 0.666 / 0.631.

### 6.9 Round 2 of the water accuracy (2026-11-25)

- **Percolation of sand and gravel.** The units of the Pannonian gravel plains carry the parameters of a loess-hill
  donor (Goellersbach, percolation at most 0.17 mm/day), which sent 40 to 60 % of their seepage to interflow. With
  `[lithology_settings] percolation_table` (`regions/austria/lithology_percolation.csv`) a unit's share of the listed
  lithology classes percolates at the table's value when it is larger than the donor's (`land::blended_percolation`;
  `country run --percolation-table`, `export_package --percolation-table` with two columns of `unit_attributes.csv`).
  Austria: the Quaternary alluvium at 1 mm/day, chosen on half of the GZUEV bodies and gauges; Marchfeld and Parndorf
  recharge 54 and 56 mm/yr (published 48 and 55), discharge of the decision half unchanged.
- **River leakage on** (`docs/modules/groundwater.md`, section 5): no leakage below lakes and reservoirs, cells more
  than 5 m below their river disconnected; `build_country.py` passes `regions/common/groundwater.toml` to every
  country run.
- **Leaching surplus** follows a running mean of the units' surplus (`docs/modules/quality.md`, section 8).
- **Glaciers** start from the 1969 bands on the 1969 surface (`[glaciers] start_surface = true`); the glacier donor is
  unchanged. `country run --glacier-out CSV` writes the ice volume, area and specific balance at every hydrological
  year end. The country glaciers lost area too fast (252 against 329 km2 in 2015); since
  2026-12-15 the held geometry and the precipitation factor per glacier give 339 km2. `upstream-cli country glaciers` runs
  the glaciers alone in seconds, with the same numbers.

Validation: docs/validation, "Round 2 of the water accuracy". GZUEV bodies 0.48 / 0.41 (round 8 0.59 / 0.52), KGE median
0.666 / 0.631.

## 7. Unit size: the 5 km network (2026-11-25)

Decision of 2026-11-25: a finer map for machines that carry it, the 10 km package kept for weaker ones. The 5 km network
is a second country table, `regions/austria/country-5km.toml`, that varies `country.toml` (`base = "country.toml"`:
`name = "austria-5km"`, `[grid] unit_blocks = 25`); everything else (domain, cuts, donors, zones, forcing sources,
layers, validation gauges) is inherited. It is built by the same `build_country.py` into `data/processed/austria-5km/`
and exported to `data/export/austria-5km/`; the game offers both as variants of one map (`frontend/README.md`, "Map
detail").

### 7.1 Build

- **Shared inputs.** `[grid] shared_from = "austria"` links the unit-independent inputs of the 10 km folder file by file
  into real folders (`build_country.py`, `SHARED`): the 200 m grid and country mask, the lithology, the glacier grid, the
  population, land-cover, wetland, SoilGrids and crop rasters, the nutrient surplus and the gauge series; the climate
  patterns of the box are copied. Folders named `units-*` and files that steps rewrite are never linked, so no step of
  the 5 km network writes into the 10 km folder. The exports indexed by the domain's cells are shared only when every
  file resolves and both networks cover the same cells: the ERA5-Land nodes are shared; SPARTACUS was exported again
  (the year folders of the 10 km folder are self-referencing links, see open points), HYRAS-DE as well (no export in
  the 10 km folder). The two exports (22 GB and 15 GB) are deleted after the forcing step; `spartacus.json` and
  `hyras.json` stay.
- **Network.** 4,776 units of 25 x 25 cells (5.0 km, mean 27 km2) on the same domain of 130,784 km2 (83,995 km2 of the
  country), 73 outlets; owners 3,085 units Austria, 1,112 Germany, 424 Czechia, 76 Slovakia, 43 Hungary, 17 Italy,
  10 Switzerland, 7 Slovenia, 2 Liechtenstein. The sliver threshold (`factor^2 / 4` cells) scales with the unit size.
- **Forcing.** 608 units on the scaled reanalysis (12.7 %; 10 km: 153, 12.6 %), 1,110 on HYRAS-DE (mean matching factor
  1.035; 10 km 1.045); the Oetztal homogenisation acts on the 5 km units above Tumpen. The forcing is 3.1 GB (4,776 units x 27,027 days x 6
  float32; the units folder holds it twice, adjusted and before the homogenisation).
- **Water bodies.** 288 bodies on the network (10 km: 189; one body per unit dropped 53 at 5 km), of which 235 enter
  the country runs.
- **Wastewater plants.** HydroWASTE outfalls are snapped to their receiving river on the network
  (`loads_plants_hydrowaste.py --upstream`): where the outfall cell drains less than `RIVER_DIS / 0.05 m3/s per km2`,
  the outfall moves to the nearest cell within 5 km that drains that much. The 200 m routing of the flat valleys had put
  the Neu-Ulm, Munich East and Landau plants into small side units, which at 5 km gave 2,384 mg/L nitrate-N in a 15 km2
  headwater; 149 of 1,119 plants change unit at 5 km (88 at 10 km when the 10 km folder is rebuilt).
  Since 2026-12-16 the limit of 0.05 follows the region (`--gauges`: twice the median specific runoff of the five
  nearest gauges, 0.05 at most): the plant of Jaromerice moves from a 30 km2 unit to the Rokytna (479 km2).
- **Regionalisation.** The donor and zone parameter sets are reused, not recalibrated. The unit-level rules carry over:
  donor footprints (units with half their cells upstream of the donor gauge), the similarity with the proximity term,
  the zones by owner, upstream point and mean elevation, and the aquifer pattern of each set moved to its level by the
  area mean of the units it serves. Area per set at 10 / 5 km (per cent of the domain): Bavarian molasse 14.6 / 14.6,
  Grosse Rodl 10.8 / 11.9, Gurk 9.5 / 9.7, north-east 9.6 / 9.8, Goellersbach 9.0 / 9.1, Lafnitz 7.8 / 6.8, Traun
  7.2 / 6.7, Kainach 6.0 / 6.1, Kamp 5.8 / 5.6, Oetztal 5.3 / 5.0, Liesing 4.4 / 4.4, Bregenzerach 4.0 / 4.9, Ybbs
  above Opponitz 3.4 / 3.7, Ybbs below Opponitz 2.6 / 1.8. The flow velocity reference of 25 km2 is the mean unit area
  of the 5 km network: the donors were calibrated on 5 km units, so their velocities, the hydraulic-geometry rule and
  the aquifer links now act on units of the size they were calibrated on.
- **Weather generator.** Not fitted on the 4,776 units (about 100 GB of memory): the 10 km generator (rank 800 as
  chosen by its storage validation) with monthly change factors per 5 km unit (`docs/modules/weather-generator.md`,
  "Finer networks"; `[weather] downscale_from = "austria"`).

### 7.2 Validation

Validation entry 2026-11-25-17. KGE medians over the gauges with ten years or more, the same code and inputs for both
networks:

| Period | 10 km (gauges) | 5 km (gauges) | Common gauges 10 / 5 km |
|---|---|---|---|
| 1963-1992 | 0.663 (170) | 0.684 (240) | 0.665 / 0.704 (168) |
| 1993-2023 | 0.631 (219) | 0.653 (296) | 0.633 / 0.658 (214) |

More gauges are scored at 5 km because more unit outlets lie within 20 % of a gauge's area. The small catchments gain
most (100-250 km2: 0.51 -> 0.64 and 0.52 -> 0.57), with lower alpha (closer to 1) and higher log-flow KGE in every size
class; the Danube and the main rivers gain 0.01 to 0.05. No structural loss from the unit size was found, so no
scaling rule was changed.
Lower at 5 km were the Danube at Donauwoerth and the Mur at Zeltweg. Both are differences of the place where the gauge is
scored, not of the model (measured again on 2026-12-16): on the 10 km network Donauwoerth lies above the mouth of the
Woernitz, and with the Woernitz added both maps have the same KGE (0.74 / 0.77) and the same surplus of about 19 %; Zeltweg has
an outlet 13 % too large at 10 km and 7 % too small at 5 km, with the same flow per area (0.77 of the observed). The other
gauges of the upper Mur are better at 5 km. On 2026-12-15, over the gauges whose outlet lies within 5 % of the gauge's area on
both maps: 0.682 / 0.672 at 10 km and 0.721 / 0.714 at 5 km (94 and 123 gauges).

Since 2026-12-17 (sets and precipitation by the gauges, 1.3), on the gauges scored before and after: 0.758 / 0.731 at 5 km (239 and
295 gauges, before 0.686 / 0.665), 0.752 / 0.735 at 10 km.

### 7.3 Game

Package `data/export/austria-5km`, 3.4 GB (forcing 2.9 GB). CPU path, 6 threads: load 80 s with the flood-record cache
(412 s without), season 4.5 s, preview of a reservoir 67 s, peak memory 11.5 GB (10 km: 1.0 s, 17 s, 3.5 GB).
On 2026-12-16 with 3 threads: season 4.4 s (10 km: 0.94 s), peak memory 11.6 GB with a preview and 5.9 GB without one. The
passive campaign runs to 2025 (304 seasons) without a Day Zero season and with 99.5 to 99.7 % of the public demand served in
every decade, as on the 10 km map. The 10 km package stays the default; the 5 km map is chosen with `UPSTREAM_MAP_DETAIL=fine`, the remembered choice or the About
window, "Map detail" (`frontend/README.md`).

### 7.4 Limits and open points

Measured again on 2026-12-16 (validation entry "5 km map measured again").

- **Rules that must not depend on the unit size.** No parameter has a value for the 5 km map. A quantity that belongs to a place
  (a spring catchment, a town, an outfall) is given as an area or a position and shared among the units it covers; the spring
  lines follow this rule since 2026-12-16 (6.2).
- **Limit: headwaters.** On small units more headwater reaches fall dry (Bavarian molasse: 24 % of the area on more than a tenth
  of the days, 10 % at 10 km), and the litres that remain carry high concentrations. A single 5 km headwater is not a gauge.
- Open on both maps: the Bavarian zone is calibrated against Donauwoerth without the water of the Woernitz (surplus of 19 %);
  the upper Mur is too dry (0.62 to 0.81 of the observed flow above Zeltweg).
- Season time and memory are far above the budget of weak machines: GPU core and hardware choice of the package.
- SPARTACUS year folders are temporary (22 GB): the `climate` step exports them again when `spartacus-raw/spartacus.json`
  is missing.

## 5. Tests

`assembly.rs`: the assembled model equals two members in lock step with a live boundary coupling (500 days,
different land, velocity, aquifer and karst parameters per member, to 1e-9 relative); the water balance of
an assembled model with an aquifer link across members closes; one member assembled alone gives its own
result bit for bit; outlets, boundary names and cycles are checked.
