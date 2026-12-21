# Groundwater (aquifer cells) and the steady-state spin-up

Code: `sim/upstream-sim/src/groundwater.rs` (the aquifer), `Basin::spin_up` in `sim/upstream-sim/src/basin.rs`, the game's
spin-up in `sim/upstream-godot/src/game.rs`, the country runs in `sim/upstream-cli/src/country_model.rs` (`--spinup-years`).
Units: m, m3/s, mm, days.

## 1. Aquifer

One unconfined aquifer cell per unit. Flow between neighbouring cells follows Darcy's law with the Dupuit assumption,
`Q_ab = T_ab w / d (h_b - h_a)`, with the harmonic mean `T_ab` of the cells' transmissivities `T = K (h - z_base)`, the
shared boundary width `w` and the centroid distance `d`: the control-volume formulation of MODFLOW 6 on unstructured grids
(Langevin et al. 2017, USGS Techniques and Methods 6-A55, chapter 4), reduced to one layer. A cell drains to its river when
its head exceeds the drain level, `Q_d = C_d (h - z_d)` (MODFLOW drain package), with `C_d = Sy A / tau` from the calibrated
drain time `tau`. Recharge (percolation of the land columns) and pumping are sources. The time step is backward Euler with
the transmissivity of the start of the step (lagged) and a few fixed-point iterations on the drain set; conjugate gradients
solve the symmetric system. `build_aquifer` places the drain at the unit outlet, the base `thickness_m` below it, and fills
every cell to its drain level. `StepBalance::link_flow` reports the flow of every link over the step (the water quality
carries nitrate and solids with it, `docs/modules/quality.md`). Managed recharge (`docs/modules/managed-recharge.md`)
adds the water of basins, injection wells and bank filtration to the recharge of the cell the day after it was taken.

The aquifer is the game's only groundwater model. The MODFLOW 6 valley model (`docs/modules/modflow.md`) is an offline
reference tool and does not correct it: a yearly correction from MODFLOW, measured on the game's schedule (2026-12-19), left
the held-out heads at the eHYD wells (anomaly correlation 0.22 alone, 0.20 to 0.23 corrected) and the low flows (Q95, MAM7)
of Greimpersdorf unchanged or worse, while adding water without a physical flux.

### 1.1 Groundwater divides (country model, 2026-12-16)

One head per unit hides the ridge between two valleys: the water table rises under it, and the groundwater divides where
the surface water does (Toth 1963, Journal of Geophysical Research 68, 4795-4812: under pronounced relief local flow systems
drain to the nearest valley). With a link across the ridge a headwater whose river lies higher loses water through the
mountain. The donor sets do not know such losses, because their catchments are calibrated without neighbours: with the same
forcing and the same set the Gurk at Gnesau carried 1.01 of the observed water in its calibration and 0.76 in the country
model, the Liesing at Kammern 1.02 and 0.78.

Rule (`upstream_sim::divides`, `upstream-cli country links --divide-m`, `[groundwater] divide_m` of the country table): a link
is closed when the lowest point of the shared boundary lies more than `divide_m` above the higher of the two unit outlets and
neither unit drains into the other. Links along rivers have their lowest boundary point in the river (about 0 m above the
higher outlet), the others a median of 182 m on the 10 km and 137 m on the 5 km network. With 25 m (Austria) 1,364 of 3,283
links of the 10 km and 5,733 of 13,478 of the 5 km network stay open: valleys, terraces and plains. The rule writes
`links.csv` of the units folder, which the country runs, the zone calibrations and the game package read alike. The threshold
was chosen on 1963-1992; 5 to 50 m give the same scores (`docs/validation/`, entry of 2026-12-16 on divides and peaks).

Limits: karst, where groundwater does cross surface divides, is treated alike; catchment packages keep all links, since they
are calibrated with them.

### 1.2 Bounded storage (2026-12-20)

The drain empties a cell with the time constant `tau` alone (`C_d = Sy A / tau`, so the head falls by `(h - z_d) / tau`
per day whatever the specific yield), and the water below the drain level leaves only by lateral flow and pumping.
Discharge therefore hardly identifies the specific yield and the thickness, and the calibrations moved them freely:
before the flood-peak round the crystalline donors carried 0.19 to 0.25 of specific yield (Grosse Rodl 194 m thick,
37 m of water below the drain level), after it the Goellersbach 39 m at 0.024 (0.9 m), and the set step moved some forty
foreland units from the one to the other. The nitrate of the groundwater is a mixed box over that volume
(`docs/modules/quality.md`), so its denitrification and its response follow the free storage: on the branch of the
flood-peak round the foreland groundwater rose to 54 to 90 mg NO3/L.

Rule since 2026-12-20:

- **Specific yield per lithology.** `regions/austria/lithology_aquifer.csv` gives every class the published range of its
  field specific yield (`specific_yield_min`, `specific_yield_max`; Johnson 1967, USGS Water-Supply Paper 1662-D; Morris
  and Johnson 1967, Water-Supply Paper 1839-D; Cook 2003, CSIRO guide to fractured rock aquifers, section 5; de Graaf et
  al. 2015, HESS 19, table 1): Quaternary 0.05 to 0.30, Tertiary molasse 0.02 to 0.15, consolidated molasse 0.01 to 0.10,
  Flysch 0.005 to 0.04, carbonate and marble 0.002 to 0.05, granitoid and paragneiss 0.002 to 0.03, other rock 0.005 to
  0.05. Every unit carries the area mean of its cells' ranges (`AquiferPattern::specific_yield_range`; in packages the
  columns `specific_yield_min` and `specific_yield_max` of `unit_geology.csv`), and its specific yield, the set's level
  moved by the map pattern, is held within that range whatever set the unit takes (`AquiferPattern::unit_values`). A
  catchment calibration (`upstream-cli basin`) searches the level within the mean range of the catchment, a zone
  (`country calibrate`) within that of its units; zones abroad, which the map does not cover, take the range of their
  rock in the region table's `bounds`. Units abroad take the set's value.
- **Thickness 5 to 200 m** below the unit outlet in every calibration (`AQUIFER_BOUNDS` of `upstream-cli`). A bound of 5
  to 40 m was tested (variant "bounded", 2026-12-20): the saturated thickness of Austrian Quaternary groundwater bodies averages
  4.5 to 10 m with ranges up to 22 m and channels up to 30 m (BML, Grundwasseralter 2019-2021, 2021, sections 10.1 to 10.4:
  Aichfeld-Murboden, Heideboden, Linzer Becken, Pinkatal; channels of 20 to 30 m in Upper Austria, Vohryzka 1973), and the
  weathered and fissured layers of hard rock reach about 35 m (Dewandel et al. 2006, Journal of Hydrology 330, 260-284). With
  it the flows grew too variable (median alpha 1.06 / 1.02, KGE below main), because the one store of a unit also stands for
  deeper and slower storage than these bodies. The bound returned to 5 to 200 m (decided by the user on 2026-12-20); the
  specific-yield clamp alone keeps the storage within the range of each unit's lithology. The thickness stays one value per set.

With both, a unit stores at most 12 m of water below its drain in gravel, 6 m in molasse, 1.6 m in Flysch and 1.2 m in
crystalline rock. Mean residence times of shallow Austrian groundwater (BMNT, Grundwasseralter in Oesterreich 2010-2017:
Traun-Enns-Platte mostly 11 to 15 years, Welser Heide and Machland mostly below 5 years, Flysch below 5 to 10 years)
agree with storages of a few metres at recharges of a few hundred millimetres a year. The game catchments keep their
stored sets (thickness included); their specific yield is held within the ranges once their packages carry them.

Results (validation entry 2026-12-20-01): with the 5 to 40 m bound the donor sets store 0.15 to 2 m below the drain at
their level and the groundwater nitrate of the foreland and the Bohemian Massif is back near the GZUEV means (Boehmische
Masse [MAR] 35.5 against 29.7 mg NO3/L, flood-peak sets 123.8), but the south-eastern hills rise (Huegelland zwischen
Mur und Raab 32.3 against 7.7) and the country discharge loses the gain of the flood-peak round. With the clamp alone
(thickness 5 to 200 m) the foreland stays near the means (Boehmische Masse [MAR] 31.5, Welser Heide 26.1 against 26.9),
the hills stay as on main (19.9), the error of half 0 is 0.48 against main's 0.46. Neither met the decision rule; the
maps run main's sets with the clamp (nitrate error 0.49 / 0.50 against 0.46 / 0.50). The held-out KGE of the stored
game sets does not change with the ranges.

### 1.3 Mixing volume of the quality (2026-12-21, opt-in, off)

An opt-in tool lets the nitrate and dissolved solids of a cell mix in a volume of their own instead of this storage
(area outside karst times mixing depth times effective porosity, by rock type; switch `[groundwater.mixing_volume]` in
the region's `quality.toml`, default off; `docs/modules/quality.md`, section 9). Only the fluxes (recharge, drain,
pumping, lateral flow) then come from the hydrology, and the discharge is unchanged either way (test
`basin::mixing_volume_leaves_the_hydrology_unchanged`). It is a negative result for Austria (validation entry
2026-12-21-01): with the Molasse depth fitted at 16 m the GZUEV error falls to 0.465 / 0.459 and the 1960 safe water is
0.913, but the Ybbs Molasse taps rise to 35.6 against 27.0 mg NO3/L, and a refit of the reduced shares could not
reconcile them with the country bodies. It does not rescue the flood-peak sets either: their foreland recharge is too
low (a fifth of main's on the Bohemian Massif), so their nitrate stays high whatever the volume. Austria keeps the
storage of section 1.2 as the mixing volume.

## 2. Why a steady state (country model, 2026-11-24)

The country model joins units of 10 km whose drain levels lie hundreds of metres apart, and several donor sets carry thick
and permeable aquifers (Traun 173 m with specific yield 0.21, Opponitz 157 m, Liesing 108 m). Started at their drain levels,
the upland cells drain laterally into the valleys below them with time constants `Sy A / (T w / d)` of decades to millennia.
The repeated-cycle spin-up of the game then never converged (the active storage still fell by 10 mm per cycle after 40
cycles), and the country runs, which start in 1950, carried the same transient into the scored periods.

Decision (2026-11-24): start the heads from a steady state; neither cap the aquifers nor relax the spin-up criterion.

## 3. Steady state (`Aquifer::steady_state`)

The steady heads satisfy `F(h) = 0` for every cell, `F = recharge - pumping - drain + lateral inflow`. The solver is
pseudo-transient continuation (Kelley and Keyes 1998, SIAM Journal on Numerical Analysis 35, 508-523, equation 1.3): each
step solves `(Sy A / dt - J) dh = F(h)` with the exact Jacobian `J = dF/dh` of the Darcy links (harmonic mean included) and
the drains, by BiCGSTAB with a Jacobi preconditioner (van der Vorst 1992, SIAM Journal on Scientific and Statistical
Computing 13, 631-644). Short pseudo-time steps behave like implicit time steps, long ones (up to 1e9 days) like Newton
steps. Details that the country aquifer needs:

- **Newton, not Picard.** The time step's fixed-point iteration on the transmissivity diverges for a cell perched above a
  much lower neighbour: its outflow grows with its own saturated thickness `s`, and the Picard map `s -> C / s - D` has a
  slope of magnitude `(s + D) / s > 1` at the fixed point. Under-relaxation (also per cell, delta-bar-delta) did not cure
  it on the country aquifer; the Jacobian does.
- **Step length.** Switched evolution relaxation (Mulder and van Leer 1985, AIAA paper 85-1519), `dt_k+1 = dt_k e_k-1 / e_k`,
  but at least doubled after a step that lowered the error and at most ten times; halved after a step that raised it; a
  step that raised it more than tenfold is undone and retried with a tenth of its length. Every update is tried in full,
  at a half and at a quarter (backtracking line search). A cell whose update crosses its drain level stops at it, so the
  next Jacobian is taken on the side of that kink it moves to. A cell at its base that loses more than it receives stays
  there (dry; the time step keeps such a cell at its base too).
- **Error measure.** The flux imbalance is dominated by the few cells whose map pattern makes them extremely permeable
  (the zoned build moves the lithology pattern to each zone's level, which gives gravel cells conductivities of 1 to 12
  m/s in the country model): a millimetre of head is a large flux there. The solver therefore measures the *storage error*:
  the Newton estimate `|F_i / (dF_i/dh_i)|` of every cell's head error times its specific yield and area, summed in mm over
  the aquifer, i.e. the water the aquifer would still gain or lose. It stops at 0.5 mm (`STEADY_TOLERANCE_MM`, two orders
  of magnitude below what the 1 % spin-up criterion resolves) and keeps the lowest error reached. On the 1,216-unit country
  aquifer it reaches 0.2 to 0.3 mm in 60 to 320 steps and about a second; below that, the kinks make the steps oscillate.

## 4. Spin-up (`Basin::spin_up`, game and country runs)

The spin-up runs the forcing cycle (the game: the first forcing year; `country run`: `--spinup-years`, default 1, the same)
until the active storage changes by less than 1 % between two cycles, at most 40 cycles. With an aquifer:

1. After a cycle whose mean aquifer recharge differs from the one the heads were last set for by more than the tolerance
   (relative, summed over the cells), the heads are set to the steady state of that cycle's mean recharge and pumping, and
   the cycle does not count as converged. The first cycle always ends so, and the second usually, while the soil leaves its
   initial state.
2. The following cycles only settle the seasonal state around the steady heads.
3. The active storage is the basin storage minus the aquifer water below the reference heads: the steady heads once set
   (before, the drain levels, which were the reference until now). That water is a constant part of the state; without the
   steady start the two references coincide.

Other stores of the spin-up: the layered soil (`docs/modules/soil.md`) has no spin-up of its own; it runs in the same cycles,
and its percolation is the aquifer recharge whose cycle mean the steady state takes, so the steady start is repeated until
that recharge has settled (usually after the first two cycles, while the soil leaves its initial filling). Floodplain water
seeps to the aquifer cell below it as recharge before the aquifer step, so it would enter the mean recharge of the steady
state too; in the game the floodplains are made by the player's actions after the spin-up, so none exists during it. The
loading screen (`Basin::spin_up_observed`) gets no storage change for a cycle that ends with a steady start.

The steady state of the mean recharge is the cyclic mean of a linear aquifer; the drains and the transmissivity make the
real one differ slightly, which the cycles after the steady start remove. The calendar day and the boundary-inflow series
are rewound to their start before every cycle (until now the boundary series ran on through the spin-up, so the cut inflows
of a package were shifted by the spin-up length; fixed with the steady start).

Result: the country package converges in 3 to 4 cycles (2 to 3 steady starts; with the parameter zones of 2026-11-24 the last
change is 1.1 mm of 594 mm active storage); before, it failed after 40 cycles. The country run of 1,216 units converges in 3
to 5 cycles in a few seconds; after round 2 of the zones (2026-11-24: slowly draining molasse zone, foreign units on their
calibrated aquifer values) both converge in 9 cycles with the same last change (3.85 mm of 655 mm). The start barely moves the scores of the country validation (median KGE unchanged, single
gauges by at most 0.03 in 1963-1992), whose periods begin 13 years after the start (`docs/validation.md`).

## 5. River leakage (`river_leakage.rs`)

A cell drains to its river only while its head is above the drain level. Where the head lies below, a river with a
permeable bed loses water to the aquifer: the gravel aquifers along the Danube, the March, the Leitha and the Mur take
river water through their banks (bank filtration). `crate::river_leakage` adds the losing side of the river package of
MODFLOW (Harbaugh 2005, USGS Techniques and Methods 6-A16; the same form in MODFLOW 6): `Q = C (H_riv - h)` for a head
above the riverbed bottom `H_riv - M`, `C M` below it (a disconnected river), zero above the stage, with the stage at the
cell's drain level and the riverbed conductance `C = K_b L W / M` from the bed conductivity `K_b`, the reach length `L`
and the channel width `W = 7.2 Q^0.5` at the reach's mean flow (Moody and Troutman 2002, as in `channel.rs`).

Coupling (`Basin::step`, the pattern of the managed recharge): every day each cell asks its reach for `Q` at the head of
the start of the day, as a withdrawal that is not a water use; the routing gives what the reach can; the water enters
the cell as recharge the next day with the nitrate and solids of the river water (`GroundwaterQuality::inject`,
`UnitGroundwater::cell_leak`, `cell_leak_n_g`). A request is at most half of the water that lifts the cell to the stage
(no overshoot of the lagged coupling) and at most `max_share_of_flow` of the reach's outflow of the day before (a reach
keeps water for the loads of its sources); reaches below `min_mean_flow_m3s` do not leak, nor units with a lake or
reservoir at their outlet (the routing takes a withdrawal of such a unit from the water body, whose bed is sealed by its
deposits). Cells whose steady head without leakage (judged once, on the first spin-up cycle's recharge) lies more than
`max_head_below_m` below their river are disconnected: a plateau or terrace above an incised valley, not the gravel floor
beside a river (`RiverLeakage::disconnected`). The steady start of the heads
(`Aquifer::steady_state`) takes the flux as a head-dependent term with the conductance capped so that `C M` stays within
the same share of the mean flow, and the spin-up takes the river water out of the mean recharge it hands to the steady
state; `Basin::spin_up` sets the conductance from every cycle's mean outflow. A pseudo-time step of the steady state
moves no head by more than 25 m (`STEADY_MAX_DH_M`): a cell resting on its base that gets a constant river inflow has
almost no dependence on its own head there, and the full Newton update threw it far past its drain level. The
precipitation surplus of the leaching rule (`docs/modules/quality.md`) leaves out the river water that leaked into the
unit's cell.

Settings: `[river_leakage]` of `regions/common/groundwater.toml` (the game, `Game::with_spinup_landscape`, every package with an aquifer) and
`upstream-cli country run --river-leakage TABLE` (`build_country.py` passes the table to every country run). **On** since
round 2 of the water accuracy (2026-11-25, docs/validation, "Round 2 of the water accuracy"), with cells more than 5 m
below their river disconnected: on the decision half of the GZUEV groundwater bodies 0.48 against 0.51 without leakage
(mean absolute log ratio; with every cell leaking 0.60, 10 m 0.49), reported half 0.41 against 0.44; country discharge
unchanged (KGE median 0.666 / 0.631). Round 1 had left it off: the unit-sized cells lie far below small rivers of terrace
plateaus (the Traun-Enns-Platte cell 28 m below its drain level), which poured river water into groundwater whose nitrate
the model already met, and the season nitrate of several hundred mg/L that some reaches reported (unit 747) came from
reservoirs: the request of a unit with a water body was taken from the body, a small reservoir was drained within days,
and its nitrate stood in a few cubic metres (9,400 mg/L on 26 April 1950 in unit 747). Both are fixed: units with a water
body do not leak, and cells far below their river take none.

Tests: the flux of the river package on both sides of the riverbed and above the stage; the conductance from the
riverbed and the hydraulic geometry, the size threshold and the table; units with a water body and disconnected cells take no river water; the request never lifts a cell more than half
way to the stage and never takes more than the share of the flow; the taken water and mass wait a day and are
conserved (`river_leakage.rs`); the steady state takes river water where the head lies below the river and drains
recharge plus leakage (`groundwater.rs`); a basin whose outlet cell lies 45 m below its river takes water and nitrate
through the bed, the water balance with the water in transit closes and the leakage is not a water use (`basin.rs`).

## 6. Exchanges between surface stores and groundwater

`regions/common/groundwater.toml` (`[exchanges]`) and `sim/upstream-sim/src/exchanges.rs` hold the exchanges with
the aquifer cells. All are opt-in (0 off, the model before the exchange) and tested in validation entries
2026-12-21-08 and 2026-12-21-09:

- `glacier_runoff_aquifer_share` (0..1): share of glacier runoff that recharges the aquifer cell of its unit instead
  of the reach; remainder enters the reach. Negative on the Oetztal (low flows rise, overall KGE falls); stays 0.
- `karst_spring_aquifer_share` (0..1): share of karst spring discharge that recharges the aquifer cell instead of the
  reach. Negative on the Ybbs at Greimpersdorf (calibration KGE falls); stays 0.
- `wetland_bottom_conductivity_ms` (m/s, 0 off) and `wetland_bottom_thickness_m` (m): wetland-groundwater exchange by
  head, `Q = K A / M (h_wet - h_aq)`, with the wetland stage at the unit outlet level plus the stored depth over the
  wetland area and the aquifer head of the cell. Positive flux leaves the wetland (recharge), negative flux is a sink
  on the aquifer that is not a water use (it enters the wetland store). Tested on the Ybbs at Greimpersdorf (one
  wetland unit): marginal (KGE 0.844 to 0.845 calibration, 0.854 to 0.856 validation at 1e-5 m/s); stays 0.

All exchanges stay inside the day's balance (the basin water balance closes) and need an aquifer. The karst exchange
and the wetland exchange have no nitrate/solids transfer to the wetland store in this first tool: the groundwater
quality sees the water leaving the cell as pumping; the wetland store is not a quality box.

## 7. Tests

`groundwater.rs`: the steady state reproduces the analytical mound between two fixed heads (Bear 1979, Hydraulics of
Groundwater, section 5.4) to 3 %; thick upland cells above a deep valley, started at their drain levels, still drift after
50 years, while from the steady state a 10-year run with the same recharge changes its storage by less than 1e-4 of the
recharge and its balance closes (recharge = drains + storage change); a dry cell perched on a high base stays at its base and
no head falls below a base. `basin.rs`: a basin with thick upland aquifers still drains 20 years after a cold start, while
its spin-up converges in at most six cycles with a steady start, and the next cycle closes its water balance and stays
within the tolerance; the spin-up rewinds the boundary inflows. The game's spin-up tests (`game.rs`) pass unchanged.
