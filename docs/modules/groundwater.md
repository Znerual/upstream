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

## 5. Tests

`groundwater.rs`: the steady state reproduces the analytical mound between two fixed heads (Bear 1979, Hydraulics of
Groundwater, section 5.4) to 3 %; thick upland cells above a deep valley, started at their drain levels, still drift after
50 years, while from the steady state a 10-year run with the same recharge changes its storage by less than 1e-4 of the
recharge and its balance closes (recharge = drains + storage change); a dry cell perched on a high base stays at its base and
no head falls below a base. `basin.rs`: a basin with thick upland aquifers still drains 20 years after a cold start, while
its spin-up converges in at most six cycles with a steady start, and the next cycle closes its water balance and stays
within the tolerance; the spin-up rewinds the boundary inflows. The game's spin-up tests (`game.rs`) pass unchanged.
