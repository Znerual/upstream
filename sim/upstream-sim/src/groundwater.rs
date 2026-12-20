//! Single-layer unconfined aquifer on an unstructured cell network (finite volumes).
//!
//! Every cell is a unit catchment (or any polygon) with a water-table head h (m above sea
//! level). Flow between neighbouring cells follows Darcy's law with the Dupuit assumption:
//! Q_ij = T_ij * w_ij / d_ij * (h_j - h_i), with transmissivity T = K * saturated
//! thickness, shared boundary width w and centroid distance d. This is the control-volume
//! formulation of MODFLOW 6 on unstructured grids (Langevin et al. 2017, USGS Techniques
//! and Methods 6-A55, chapter 4), reduced to one unconfined layer.
//!
//! Each cell drains to a river, spring or the land surface when the head exceeds the drain
//! elevation: Q_d = C_d * (h - z_d) for h > z_d (MODFLOW drain package). Recharge and
//! pumping are source terms.
//!
//! Time stepping is implicit (backward Euler). Transmissivity is taken from the head at
//! the start of the step (lagged non-linearity); the active drain set is found by a few
//! fixed-point iterations. The linear system is symmetric positive definite and solved by
//! conjugate gradients with a Jacobi preconditioner.

/// Static properties of one aquifer cell.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cell {
    /// Plan area, m2.
    pub area_m2: f64,
    /// Land surface elevation, m above sea level.
    pub top_m: f64,
    /// Aquifer base elevation, m above sea level.
    pub bottom_m: f64,
    /// Horizontal hydraulic conductivity, m/s.
    pub conductivity_ms: f64,
    /// Specific yield (drainable porosity), dimensionless.
    pub specific_yield: f64,
    /// Drain elevation (river bed, spring outlet or land surface), m above sea level.
    pub drain_m: f64,
    /// Drain conductance, m2/s.
    pub drain_conductance_m2s: f64,
}

/// Connection between two neighbouring cells.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Link {
    pub a: usize,
    pub b: usize,
    /// Length of the shared boundary, m.
    pub width_m: f64,
    /// Distance between the cell centres, m.
    pub distance_m: f64,
}

/// Volumes of one step, m3, summed over the aquifer unless per cell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepBalance {
    pub recharge: f64,
    pub pumping: f64,
    pub drained: f64,
    pub storage_change: f64,
    /// Drain outflow of every cell, m3 over the step.
    pub drain_per_cell: Vec<f64>,
    /// Flow through every link over the step, m3, positive from cell `a` to cell `b` (the
    /// Darcy flux of the solved heads with the lagged transmissivity; the water quality
    /// carries nitrate and solids with it).
    pub link_flow: Vec<f64>,
    /// Pumping of every cell, m3 over the step.
    pub pumping_per_cell: Vec<f64>,
    /// Water that moved between cells beside `link_flow` because a cell reached its base, m3 over
    /// the step, positive into the cell; empty when no cell did.
    pub shifted_per_cell: Vec<f64>,
}

/// Minimum saturated thickness used for transmissivity, m, so dry cells stay connected.
const MIN_THICKNESS_M: f64 = 0.01;

/// Outcome of [`Aquifer::steady_state`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SteadyState {
    /// Pseudo-time steps taken (accepted and rejected).
    pub steps: usize,
    /// Storage error at the end, mm over the aquifer ([`Aquifer::storage_error_mm`]).
    pub error_mm: f64,
    /// Relative flux imbalance at the end ([`Aquifer::imbalance`]).
    pub imbalance: f64,
    /// Whether the storage error fell below the tolerance.
    pub converged: bool,
}

/// First and largest pseudo-time step of [`Aquifer::steady_state`], days. The largest step is far
/// beyond the slowest drainage time of a basin-scale aquifer (centuries), so the last steps are
/// steady solves.
const STEADY_FIRST_DT_DAYS: f64 = 1.0;
const STEADY_MAX_DT_DAYS: f64 = 1e9;
/// Distance from the drain level at which a Newton update that crosses it stops, m.
const KINK_M: f64 = 1e-6;
/// Largest head change of one pseudo-time step, m.
const STEADY_MAX_DH_M: f64 = 25.0;
/// Shortest pseudo-time step after rejected steps, days.
const STEADY_MIN_DT_DAYS: f64 = 1e-3;

/// Jacobian of the net cell inflows: the diagonal and, per link, the entries (row a, column b)
/// and (row b, column a), m2/s.
struct Jacobian {
    diag: Vec<f64>,
    off: Vec<(f64, f64)>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Aquifer {
    pub cells: Vec<Cell>,
    pub links: Vec<Link>,
    /// Water-table head per cell, m above sea level.
    pub head: Vec<f64>,
    /// Riverbed conductance of the river at every cell's drain level, m2/s (empty: no river
    /// leakage). Where the head lies below the drain level the river loses water to the cell
    /// ([`Aquifer::river_inflow_m3s`], `crate::river_leakage`); the steady state includes it, the
    /// time step does not (the basin delivers the water as recharge).
    pub river_conductance_m2s: Vec<f64>,
    /// Thickness of the riverbed below the river stage, m.
    pub river_bed_thickness_m: f64,
}

impl Aquifer {
    /// Creates an aquifer with the given initial heads, clamped to the cell range.
    pub fn new(cells: Vec<Cell>, links: Vec<Link>, head: Vec<f64>) -> Self {
        assert_eq!(cells.len(), head.len(), "one head per cell");
        for l in &links {
            assert!(
                l.a < cells.len() && l.b < cells.len() && l.a != l.b,
                "bad link {l:?}"
            );
        }
        let head = head
            .iter()
            .zip(&cells)
            .map(|(&h, c)| h.clamp(c.bottom_m, c.top_m))
            .collect();
        Self {
            cells,
            links,
            head,
            river_conductance_m2s: Vec::new(),
            river_bed_thickness_m: 1.0,
        }
    }

    /// Leakage from the river into cell `i` at its current head and its derivative by the head,
    /// m3/s and m2/s: the river package of MODFLOW on the losing side, `C (z - h)` with the stage
    /// `z` at the drain level, `C M` once the head is below the riverbed (thickness `M`), zero
    /// above the stage (the drain acts there) or without a river conductance.
    pub fn river_inflow_m3s(&self, i: usize) -> (f64, f64) {
        let c = self.river_conductance_m2s.get(i).copied().unwrap_or(0.0);
        let (h, z) = (self.head[i], self.cells[i].drain_m);
        if c <= 0.0 || h >= z {
            (0.0, 0.0)
        } else if h > z - self.river_bed_thickness_m {
            (c * (z - h), -c)
        } else {
            (c * self.river_bed_thickness_m, 0.0)
        }
    }

    /// Stored drainable water above the aquifer base, m3.
    pub fn storage_m3(&self) -> f64 {
        self.cells
            .iter()
            .zip(&self.head)
            .map(|(c, h)| c.specific_yield * c.area_m2 * (h - c.bottom_m).max(0.0))
            .sum()
    }

    /// Darcy flow through every link at the current heads, m3/s, positive from cell `a` to
    /// cell `b` of the link.
    pub fn link_flows_m3s(&self) -> Vec<f64> {
        self.links
            .iter()
            .zip(self.link_conductance())
            .map(|(l, c)| c * (self.head[l.a] - self.head[l.b]))
            .collect()
    }

    /// Darcy conductance of each link, m2/s, from the current heads.
    fn link_conductance(&self) -> Vec<f64> {
        self.links
            .iter()
            .map(|l| {
                let t = |i: usize| {
                    let c = &self.cells[i];
                    c.conductivity_ms * (self.head[i] - c.bottom_m).max(MIN_THICKNESS_M)
                };
                // Harmonic mean of the transmissivities.
                let (ta, tb) = (t(l.a), t(l.b));
                let t_ab = 2.0 * ta * tb / (ta + tb);
                t_ab * l.width_m / l.distance_m
            })
            .collect()
    }

    /// Advances by `dt_s` seconds with recharge (mm over the step, per cell) and pumping
    /// (m3/s, per cell). Pumping is reduced where it would draw a cell below its base.
    pub fn step(&mut self, recharge_mm: &[f64], pumping_m3s: &[f64], dt_s: f64) -> StepBalance {
        let n = self.cells.len();
        assert!(
            recharge_mm.len() == n && pumping_m3s.len() == n,
            "one value per cell"
        );
        let storage_before = self.storage_m3();
        let conductance = self.link_conductance();
        let h0 = self.head.clone();
        let storage_coeff: Vec<f64> = self
            .cells
            .iter()
            .map(|c| c.specific_yield * c.area_m2 / dt_s)
            .collect();
        let recharge: Vec<f64> = self
            .cells
            .iter()
            .zip(recharge_mm)
            .map(|(c, r)| r.max(0.0) / 1000.0 * c.area_m2 / dt_s)
            .collect();
        // Pumping limited by the water available above the base plus recharge.
        let pumping: Vec<f64> = (0..n)
            .map(|i| {
                let available =
                    storage_coeff[i] * (h0[i] - self.cells[i].bottom_m).max(0.0) + recharge[i];
                pumping_m3s[i].max(0.0).min(available)
            })
            .collect();

        let mut active: Vec<bool> = (0..n).map(|i| h0[i] > self.cells[i].drain_m).collect();
        let mut h = h0.clone();
        // Drain set of the last solve: the drained water below is computed with it, so that it
        // matches the heads (when the set does not settle within the iterations, `active` has
        // already moved on).
        let mut used = active.clone();
        for _ in 0..8 {
            let diag: Vec<f64> = (0..n)
                .map(|i| {
                    storage_coeff[i]
                        + if active[i] {
                            self.cells[i].drain_conductance_m2s
                        } else {
                            0.0
                        }
                })
                .collect();
            let rhs: Vec<f64> = (0..n)
                .map(|i| {
                    let drain = if active[i] {
                        self.cells[i].drain_conductance_m2s * self.cells[i].drain_m
                    } else {
                        0.0
                    };
                    storage_coeff[i] * h0[i] + recharge[i] - pumping[i] + drain
                })
                .collect();
            // Solved for the head change: the right-hand side is then of the size of the
            // fluxes, not of the stored volume (storage coefficient times head above sea level),
            // so the relative tolerance of the solver bounds the error of the water balance.
            let base = self.apply(&diag, &conductance, &h0);
            let rhs_change: Vec<f64> = rhs.iter().zip(&base).map(|(r, b)| r - b).collect();
            let guess: Vec<f64> = h.iter().zip(&h0).map(|(a, b)| a - b).collect();
            let change = self.solve(&diag, &conductance, &rhs_change, &guess);
            h = h0.iter().zip(&change).map(|(a, d)| a + d).collect();
            used.clone_from(&active);
            let next: Vec<bool> = (0..n).map(|i| h[i] > self.cells[i].drain_m).collect();
            if next == active {
                break;
            }
            active = next;
        }

        // The drain flux of the solved system, C_d (h - z_d) for the cells drained in the last
        // solve. Where the drain set did not settle (a cell flipping between drained and not), a
        // cell of that set can end slightly below its drain level; its small negative flux is
        // kept, because clamping it at zero would create water (the solve took it from the
        // drain). With a settled set every drained cell lies above its drain level.
        let mut drain_per_cell: Vec<f64> = (0..n)
            .map(|i| {
                if used[i] {
                    self.cells[i].drain_conductance_m2s * (h[i] - self.cells[i].drain_m) * dt_s
                } else {
                    0.0
                }
            })
            .collect();
        let link_flow: Vec<f64> = self
            .links
            .iter()
            .zip(&conductance)
            .map(|(l, c)| c * (h[l.a] - h[l.b]) * dt_s)
            .collect();
        // Heads below the base would mean negative storage: clamp. With the pumping limit
        // above this removes round-off, but a very permeable aquifer can also drain a cell
        // below its base by lateral flow within one step (the transmissivity is lagged). The
        // water the clamp adds went to the neighbours the cell drained into, so their heads are
        // lowered by that volume, in proportion to the flow each received: the balance of the
        // step stays closed. (Drains are left as computed; what a neighbour drained stays drained.)
        let deficit: Vec<f64> = h
            .iter()
            .zip(&self.cells)
            .map(|(hi, c)| (c.specific_yield * c.area_m2 * (c.bottom_m - hi)).max(0.0))
            .collect();
        let mut shifted_per_cell = Vec::new();
        if deficit.iter().any(|d| *d > 0.0) {
            let mut take = vec![0.0; n];
            for (i, &d) in deficit.iter().enumerate().filter(|(_, d)| **d > 0.0) {
                // Flow out of cell i to each linked neighbour over the step, m3.
                let out: Vec<(usize, f64)> = self
                    .links
                    .iter()
                    .zip(&conductance)
                    .filter_map(|(l, c)| {
                        let (j, q) = if l.a == i {
                            (l.b, c * (h[i] - h[l.b]))
                        } else if l.b == i {
                            (l.a, c * (h[i] - h[l.a]))
                        } else {
                            return None;
                        };
                        (q > 0.0).then_some((j, q * dt_s))
                    })
                    .collect();
                let total: f64 = out.iter().map(|o| o.1).sum();
                if total > 0.0 {
                    for (j, q) in out {
                        take[j] += d * q / total;
                    }
                }
            }
            for i in 0..n {
                if deficit[i] > 0.0 {
                    h[i] = self.cells[i].bottom_m;
                }
                if take[i] > 0.0 {
                    let c = &self.cells[i];
                    h[i] = (h[i] - take[i] / (c.specific_yield * c.area_m2)).max(c.bottom_m);
                }
            }
            // What the neighbours could not give back (a neighbour at its own base, a cell that
            // lost its water to the drains only) is taken from the drained water.
            let storage_of = |heads: &[f64]| -> f64 {
                self.cells
                    .iter()
                    .zip(heads)
                    .map(|(c, h)| c.specific_yield * c.area_m2 * (h - c.bottom_m).max(0.0))
                    .sum()
            };
            let inflow: f64 =
                recharge.iter().sum::<f64>() * dt_s - pumping.iter().sum::<f64>() * dt_s;
            let drained: f64 = drain_per_cell.iter().filter(|d| **d > 0.0).sum();
            let excess =
                storage_of(&h) - storage_before - (inflow - drain_per_cell.iter().sum::<f64>());
            if excess > 0.0 && drained > 0.0 {
                let keep = (1.0 - excess / drained).max(0.0);
                for d in drain_per_cell.iter_mut().filter(|d| **d > 0.0) {
                    *d *= keep;
                }
            }
            shifted_per_cell = (0..n)
                .map(|i| {
                    let c = &self.cells[i];
                    let store = |h: f64| c.specific_yield * c.area_m2 * (h - c.bottom_m).max(0.0);
                    store(h[i]) - store(h0[i]) - (recharge[i] - pumping[i]) * dt_s
                        + drain_per_cell[i]
                })
                .collect();
            for (l, q) in self.links.iter().zip(&link_flow) {
                shifted_per_cell[l.a] += q;
                shifted_per_cell[l.b] -= q;
            }
        }
        self.head = h;
        StepBalance {
            recharge: recharge.iter().sum::<f64>() * dt_s,
            pumping: pumping.iter().sum::<f64>() * dt_s,
            drained: drain_per_cell.iter().sum(),
            storage_change: self.storage_m3() - storage_before,
            drain_per_cell,
            link_flow,
            pumping_per_cell: pumping.iter().map(|q| q * dt_s).collect(),
            shifted_per_cell,
        }
    }

    /// Sets the heads to the steady state under constant recharge (mm per day, per cell) and
    /// pumping (m3/s, per cell): the heads at which drains, lateral flow and pumping carry away
    /// the recharge, so that a run whose mean input is this one does not drift. Stops when the
    /// storage error ([`Aquifer::storage_error_mm`]) is below `tolerance_mm` or after `max_steps`
    /// pseudo-time steps.
    ///
    /// Method: pseudo-transient continuation (Kelley and Keyes 1998, SIAM Journal on Numerical
    /// Analysis 35, 508-523, equation 1.3): with `F(h)` the net inflow of every cell (recharge -
    /// pumping - drain + lateral inflow, m3/s) and `J` its Jacobian, each step solves
    /// `(Sy A / dt - J) dh = F(h)` and moves the heads by `dh` (not below the base; a cell whose
    /// update crosses its drain level stops at it, so that the next Jacobian is taken on the side
    /// of that kink it moves to). Short steps behave like implicit time steps, long ones like
    /// Newton steps on `F(h) = 0`. The step length follows switched evolution relaxation (Mulder
    /// and van Leer 1985, AIAA paper 85-1519), `dt_k+1 = dt_k e_k-1 / e_k` with `e` the storage
    /// error, but at least doubled after a step that lowered the error (the slow drainage of thick
    /// aquifers lowers it only a little per step) and at most ten times; a step that raised the
    /// error is followed by one of half its length, and one whose error grows more than tenfold
    /// is undone and retried with a tenth of its length. Each update is tried in full, else at a
    /// half or a quarter, whichever first lowers the error (backtracking line search). The heads
    /// end at the lowest error reached. The Jacobian is exact for the
    /// Darcy links with the harmonic mean of the transmissivities and for the drains: the
    /// fixed-point (Picard) iteration on the transmissivity that the time step uses diverges for a
    /// cell perched above a much lower neighbour, whose outflow grows with its own saturated
    /// thickness. A cell at its base that loses more than it receives stays there (it is dry; the
    /// time step keeps it at its base too).
    pub fn steady_state(
        &mut self,
        recharge_mm_day: &[f64],
        pumping_m3s: &[f64],
        tolerance_mm: f64,
        max_steps: usize,
    ) -> SteadyState {
        let n = self.cells.len();
        assert!(
            recharge_mm_day.len() == n && pumping_m3s.len() == n,
            "one value per cell"
        );
        let source = self.source_m3s(recharge_mm_day, pumping_m3s);
        let mut dt_s = STEADY_FIRST_DT_DAYS * 86_400.0;
        let mut out = SteadyState {
            error_mm: self.storage_error_mm(&source),
            ..SteadyState::default()
        };
        // The heads with the lowest error so far: kinks (drain levels, dry cells) can keep the
        // last steps oscillating around the steady state.
        let mut best = (out.error_mm, self.head.clone());
        while out.error_mm > tolerance_mm && out.steps < max_steps {
            out.steps += 1;
            let before = self.head.clone();
            let (f, jacobian) = self.newton_system(&source);
            // (Sy A / dt - J) dh = F, with the rows of dry cells held at their base.
            let held: Vec<bool> = (0..n).map(|i| self.is_dry_loser(i, f[i])).collect();
            let diag: Vec<f64> = (0..n)
                .map(|i| {
                    if held[i] {
                        1.0
                    } else {
                        self.cells[i].specific_yield * self.cells[i].area_m2 / dt_s
                            - jacobian.diag[i]
                    }
                })
                .collect();
            let rhs: Vec<f64> = (0..n).map(|i| if held[i] { 0.0 } else { f[i] }).collect();
            let off: Vec<(f64, f64)> = jacobian
                .off
                .iter()
                .zip(&self.links)
                .map(|(&(ab, ba), l)| {
                    (
                        if held[l.a] { 0.0 } else { -ab },
                        if held[l.b] { 0.0 } else { -ba },
                    )
                })
                .collect();
            // A step moves no head by more than `STEADY_MAX_DH_M`: a cell resting on its base that
            // gets a constant inflow (a river above it, `river_inflow_m3s`) has almost no
            // dependence on its own head there, and the full Newton update would throw it far
            // past its drain level.
            let dh: Vec<f64> = self
                .bicgstab(&diag, &off, &rhs)
                .into_iter()
                .map(|d| d.clamp(-STEADY_MAX_DH_M, STEADY_MAX_DH_M))
                .collect();
            // Backtracking line search: the full update, else a half or a quarter of it, whichever
            // first lowers the storage error.
            let mut error = f64::INFINITY;
            for fraction in [1.0, 0.5, 0.25] {
                for i in 0..n {
                    let (h, z) = (before[i], self.cells[i].drain_m);
                    let next = h + fraction * dh[i];
                    let next = if (h - z) * (next - z) < 0.0 && (h - z).abs() > KINK_M {
                        z + KINK_M * (next - z).signum()
                    } else {
                        next
                    };
                    self.head[i] = next.max(self.cells[i].bottom_m);
                }
                error = self.storage_error_mm(&source);
                if error < out.error_mm {
                    break;
                }
            }
            if !error.is_finite() || error > 10.0 * out.error_mm {
                self.head = before;
                dt_s = (dt_s / 10.0).max(STEADY_MIN_DT_DAYS * 86_400.0);
                continue;
            }
            let ratio = out.error_mm / error.max(f64::MIN_POSITIVE);
            let growth = if ratio >= 1.0 {
                ratio.clamp(2.0, 10.0)
            } else {
                0.5
            };
            dt_s =
                (dt_s * growth).clamp(STEADY_MIN_DT_DAYS * 86_400.0, STEADY_MAX_DT_DAYS * 86_400.0);
            out.error_mm = error;
            if error < best.0 {
                best = (error, self.head.clone());
            }
        }
        if best.0 < out.error_mm {
            out.error_mm = best.0;
            self.head = best.1;
        }
        out.converged = out.error_mm <= tolerance_mm;
        out.imbalance = self.imbalance(recharge_mm_day, pumping_m3s);
        out
    }

    /// Recharge minus pumping of every cell, m3/s.
    fn source_m3s(&self, recharge_mm_day: &[f64], pumping_m3s: &[f64]) -> Vec<f64> {
        self.cells
            .iter()
            .zip(recharge_mm_day.iter().zip(pumping_m3s))
            .map(|(c, (r, p))| r.max(0.0) / 1000.0 / 86_400.0 * c.area_m2 - p.max(0.0))
            .collect()
    }

    /// Storage error of the current heads against the steady state, mm over the aquifer: the
    /// Newton estimate of every cell's head error, `|F_i / (dF_i/dh_i)|`, times its specific yield
    /// and area, summed and divided by the aquifer area (`source`: recharge minus pumping, m3/s).
    /// Unlike the flux imbalance it weighs a cell by how far it is from its steady head, so the
    /// small head errors of very permeable cells, which carry large fluxes, do not dominate; it is
    /// the amount of water the aquifer would still gain or lose. A dry cell counts as steady (see
    /// [`Aquifer::steady_state`]); a cell without any dependence on its head counts with a time
    /// constant of 1e4 days.
    pub fn storage_error_mm(&self, source: &[f64]) -> f64 {
        let (f, jacobian) = self.newton_system(source);
        let mut volume = 0.0;
        let mut area = 0.0;
        for (i, c) in self.cells.iter().enumerate() {
            area += c.area_m2;
            if self.is_dry_loser(i, f[i]) {
                continue;
            }
            let storage = c.specific_yield * c.area_m2;
            let slope = jacobian.diag[i].abs().max(storage / (1e4 * 86_400.0));
            volume += storage * (f[i] / slope).abs();
        }
        volume / area.max(1e-9) * 1000.0
    }

    /// Whether cell `i` sits at its base and loses more than it receives (`net` inflow, m3/s).
    fn is_dry_loser(&self, i: usize, net: f64) -> bool {
        self.head[i] <= self.cells[i].bottom_m + MIN_THICKNESS_M && net < 0.0
    }

    /// Net inflow `F` of every cell at the current heads (m3/s; `source` is recharge minus
    /// pumping) and its Jacobian `dF/dh` (m2/s).
    fn newton_system(&self, source: &[f64]) -> (Vec<f64>, Jacobian) {
        let n = self.cells.len();
        let mut f = source.to_vec();
        let mut jac = Jacobian {
            diag: vec![0.0; n],
            off: Vec::with_capacity(self.links.len()),
        };
        for (i, c) in self.cells.iter().enumerate() {
            if self.head[i] > c.drain_m {
                f[i] -= c.drain_conductance_m2s * (self.head[i] - c.drain_m);
                jac.diag[i] -= c.drain_conductance_m2s;
            }
            let (q, dq) = self.river_inflow_m3s(i);
            f[i] += q;
            jac.diag[i] += dq;
        }
        // Transmissivity and its derivative by the head, m2/s and m/s.
        let t = |i: usize| {
            let c = &self.cells[i];
            let s = self.head[i] - c.bottom_m;
            if s > MIN_THICKNESS_M {
                (c.conductivity_ms * s, c.conductivity_ms)
            } else {
                (c.conductivity_ms * MIN_THICKNESS_M, 0.0)
            }
        };
        for l in &self.links {
            let g = l.width_m / l.distance_m;
            let ((ta, da), (tb, db)) = (t(l.a), t(l.b));
            let sum = ta + tb;
            let c = 2.0 * ta * tb / sum * g;
            let dc_a = 2.0 * tb * tb / (sum * sum) * g * da;
            let dc_b = 2.0 * ta * ta / (sum * sum) * g * db;
            let dh = self.head[l.b] - self.head[l.a];
            // Inflow of a through the link: q = c (h_b - h_a); b receives -q.
            let q = c * dh;
            f[l.a] += q;
            f[l.b] -= q;
            let dq_da = -c + dh * dc_a;
            let dq_db = c + dh * dc_b;
            jac.diag[l.a] += dq_da;
            jac.diag[l.b] -= dq_db;
            // Row a, column b: dq/dh_b; row b, column a: -dq/dh_a.
            jac.off.push((dq_db, -dq_da));
        }
        (f, jac)
    }

    /// Solves `M x = rhs` for the matrix with diagonal `diag` and, per link, the entries
    /// (row a, column b) and (row b, column a) in `off`, by BiCGSTAB (van der Vorst 1992, SIAM
    /// Journal on Scientific and Statistical Computing 13, 631-644) with a Jacobi preconditioner.
    fn bicgstab(&self, diag: &[f64], off: &[(f64, f64)], rhs: &[f64]) -> Vec<f64> {
        let n = diag.len();
        let apply = |x: &[f64]| {
            let mut y: Vec<f64> = diag.iter().zip(x).map(|(d, v)| d * v).collect();
            for (l, &(ab, ba)) in self.links.iter().zip(off) {
                y[l.a] += ab * x[l.b];
                y[l.b] += ba * x[l.a];
            }
            y
        };
        let precondition = |v: &[f64]| -> Vec<f64> {
            v.iter()
                .zip(diag)
                .map(|(x, d)| if *d != 0.0 { x / d } else { *x })
                .collect()
        };
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let mut x = vec![0.0; n];
        let mut r = rhs.to_vec();
        let r0 = r.clone();
        let tolerance = 1e-24 * dot(rhs, rhs).max(1e-300);
        let (mut rho, mut alpha, mut omega) = (1.0, 1.0, 1.0);
        let (mut v, mut p) = (vec![0.0; n], vec![0.0; n]);
        for _ in 0..(10 * n).max(100) {
            if dot(&r, &r) <= tolerance {
                break;
            }
            let rho_next = dot(&r0, &r);
            if rho_next == 0.0 || omega == 0.0 {
                break;
            }
            let beta = rho_next / rho * alpha / omega;
            rho = rho_next;
            for i in 0..n {
                p[i] = r[i] + beta * (p[i] - omega * v[i]);
            }
            let y = precondition(&p);
            v = apply(&y);
            alpha = rho / dot(&r0, &v);
            let s: Vec<f64> = r.iter().zip(&v).map(|(ri, vi)| ri - alpha * vi).collect();
            let z = precondition(&s);
            let t = apply(&z);
            let tt = dot(&t, &t);
            omega = if tt > 0.0 { dot(&t, &s) / tt } else { 0.0 };
            for i in 0..n {
                x[i] += alpha * y[i] + omega * z[i];
                r[i] = s[i] - omega * t[i];
            }
            if !x.iter().all(|v| v.is_finite()) {
                break;
            }
        }
        x
    }

    /// Flux imbalance of the steady-state equations at the current heads under constant recharge
    /// (mm per day, per cell) and pumping (m3/s, per cell): the sum over the cells of |recharge -
    /// pumping - drain + lateral inflow|, over the total recharge and pumping (at least 0.001 mm
    /// per day over the aquifer). 0 at the steady state. A cell at its base that loses more than
    /// it gains counts as steady: it is dry, and the time step keeps it at its base.
    pub fn imbalance(&self, recharge_mm_day: &[f64], pumping_m3s: &[f64]) -> f64 {
        let conductance = self.link_conductance();
        let mut lateral = vec![0.0; self.cells.len()];
        for (l, c) in self.links.iter().zip(&conductance) {
            let q = c * (self.head[l.b] - self.head[l.a]);
            lateral[l.a] += q;
            lateral[l.b] -= q;
        }
        let (mut total, mut error, mut area) = (0.0, 0.0, 0.0);
        for (i, c) in self.cells.iter().enumerate() {
            let recharge = recharge_mm_day[i].max(0.0) / 1000.0 / 86_400.0 * c.area_m2;
            let pumping = pumping_m3s[i].max(0.0);
            let drain = c.drain_conductance_m2s * (self.head[i] - c.drain_m).max(0.0);
            let net = recharge - pumping - drain + lateral[i] + self.river_inflow_m3s(i).0;
            total += recharge + pumping;
            area += c.area_m2;
            let dry = self.head[i] <= c.bottom_m + MIN_THICKNESS_M;
            if !(dry && net < 0.0) {
                error += net.abs();
            }
        }
        error / total.max(1e-6 / 86_400.0 * area)
    }

    /// (diag + L) x, where L is the link Laplacian.
    fn apply(&self, diag: &[f64], conductance: &[f64], x: &[f64]) -> Vec<f64> {
        let mut y: Vec<f64> = diag.iter().zip(x).map(|(d, v)| d * v).collect();
        for (l, c) in self.links.iter().zip(conductance) {
            y[l.a] += c * (x[l.a] - x[l.b]);
            y[l.b] += c * (x[l.b] - x[l.a]);
        }
        y
    }

    /// Solves (diag + L) h = rhs, where L is the link Laplacian, by preconditioned
    /// conjugate gradients starting from `guess`.
    fn solve(&self, diag: &[f64], conductance: &[f64], rhs: &[f64], guess: &[f64]) -> Vec<f64> {
        let n = diag.len();
        let mut full_diag = diag.to_vec();
        for (l, c) in self.links.iter().zip(conductance) {
            full_diag[l.a] += c;
            full_diag[l.b] += c;
        }
        let apply = |x: &[f64]| self.apply(diag, conductance, x);
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let mut x = guess.to_vec();
        let ax = apply(&x);
        let mut r: Vec<f64> = rhs.iter().zip(&ax).map(|(b, a)| b - a).collect();
        let mut z: Vec<f64> = r.iter().zip(&full_diag).map(|(ri, d)| ri / d).collect();
        let mut p = z.clone();
        let mut rz = dot(&r, &z);
        let tolerance = 1e-24 * dot(rhs, rhs).max(1e-30);
        for _ in 0..(10 * n).max(100) {
            if dot(&r, &r) <= tolerance {
                break;
            }
            let ap = apply(&p);
            let alpha = rz / dot(&p, &ap);
            for i in 0..n {
                x[i] += alpha * p[i];
                r[i] -= alpha * ap[i];
            }
            z = r.iter().zip(&full_diag).map(|(ri, d)| ri / d).collect();
            let rz_next = dot(&r, &z);
            let beta = rz_next / rz;
            rz = rz_next;
            for i in 0..n {
                p[i] = z[i] + beta * p[i];
            }
        }
        x
    }
}

/// Hydraulic conductivity in m/s from intrinsic permeability in m2: K = k rho g / mu, with
/// water density 1000 kg/m3, gravity 9.81 m/s2 and dynamic viscosity at
/// `temperature_c` (Vogel equation, mu = A 10^(B / (T - C)) with A = 2.414e-5 Pa s,
/// B = 247.8 K, C = 140 K; e.g. Al-Shemmeri 2012, Engineering Fluid Mechanics, table 1.2
/// form). GLHYMPS gives log10 permeability (Gleeson et al. 2014, Huscroft et al. 2018).
pub fn conductivity_from_permeability(permeability_m2: f64, temperature_c: f64) -> f64 {
    let t_k = temperature_c + 273.15;
    let viscosity = 2.414e-5 * 10f64.powf(247.8 / (t_k - 140.0));
    permeability_m2 * 1000.0 * 9.81 / viscosity
}

/// Splits one CSV line into fields, honouring double quotes around fields with commas.
pub fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    for ch in line.chars() {
        match ch {
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(std::mem::take(&mut field)),
            _ => field.push(ch),
        }
    }
    fields.push(field);
    fields.into_iter().map(|f| f.trim().to_string()).collect()
}

/// Aquifer properties per lithology class, read from a region's table (CSV with the columns
/// `class,log10_conductivity_ms,specific_yield`, further columns ignored; `#` comments). A
/// row named `default` applies to classes not listed. Optional columns `specific_yield_min` and
/// `specific_yield_max` (found by the header) give the published range of the class's specific
/// yield: a unit's calibrated value is held within the range of its own lithology
/// ([`crate::basin::AquiferPattern::specific_yield_range`], `docs/modules/groundwater.md`, 1.2).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AquiferClassTable {
    rows: std::collections::BTreeMap<String, (f64, f64)>,
    ranges: std::collections::BTreeMap<String, (f64, f64)>,
}

impl AquiferClassTable {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut rows = std::collections::BTreeMap::new();
        let mut ranges = std::collections::BTreeMap::new();
        let mut header_seen = false;
        let mut range_columns: Option<(usize, usize)> = None;
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let f = split_csv_line(line);
            if !header_seen {
                header_seen = true;
                if f.first().is_some_and(|c| c == "class") {
                    let at = |name: &str| f.iter().position(|c| c == name);
                    range_columns = match (at("specific_yield_min"), at("specific_yield_max")) {
                        (Some(a), Some(b)) => Some((a, b)),
                        (None, None) => None,
                        _ => {
                            return Err(
                                "specific_yield_min and specific_yield_max go together".into()
                            );
                        }
                    };
                    continue;
                }
            }
            if f.len() < 3 {
                return Err(format!(
                    "line {}: expected class,log10_conductivity_ms,specific_yield",
                    n + 1
                ));
            }
            let num = |s: &str| s.parse::<f64>().map_err(|e| format!("line {}: {e}", n + 1));
            let (log_k, sy) = (num(&f[1])?, num(&f[2])?);
            if !(0.0..=0.6).contains(&sy) {
                return Err(format!(
                    "line {}: specific yield {sy} outside 0..0.6",
                    n + 1
                ));
            }
            if let Some((a, b)) = range_columns {
                let cell = |i: usize| f.get(i).map_or("", String::as_str);
                let (lo, hi) = (num(cell(a))?, num(cell(b))?);
                if !(0.0 < lo && lo <= sy && sy <= hi && hi <= 0.6) {
                    return Err(format!(
                        "line {}: specific yield range {lo} to {hi} must hold {sy} within 0..0.6",
                        n + 1
                    ));
                }
                ranges.insert(f[0].clone(), (lo, hi));
            }
            rows.insert(f[0].clone(), (log_k, sy));
        }
        Ok(Self { rows, ranges })
    }

    /// (log10 conductivity in m/s, specific yield) of a class, or of `default`.
    pub fn get(&self, class: &str) -> Option<(f64, f64)> {
        self.rows
            .get(class.trim())
            .or_else(|| self.rows.get("default"))
            .copied()
    }

    /// Published range (lowest, highest) of the specific yield of a class, or of `default`;
    /// `None` when the table has no range columns.
    pub fn specific_yield_range(&self, class: &str) -> Option<(f64, f64)> {
        self.ranges
            .get(class.trim())
            .or_else(|| self.ranges.get("default"))
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: f64 = 86_400.0;

    /// A row of `n` square cells of width `dx`, aquifer base far below so the
    /// transmissivity is nearly constant.
    fn strip(n: usize, dx: f64, k: f64, drains_at_ends: bool) -> Aquifer {
        let cells = (0..n)
            .map(|i| Cell {
                area_m2: dx * dx,
                top_m: 1000.0,
                bottom_m: -1000.0,
                conductivity_ms: k,
                specific_yield: 0.1,
                drain_m: if drains_at_ends && (i == 0 || i == n - 1) {
                    0.0
                } else {
                    1000.0
                },
                drain_conductance_m2s: if drains_at_ends && (i == 0 || i == n - 1) {
                    10.0
                } else {
                    0.0
                },
            })
            .collect();
        let links = (0..n - 1)
            .map(|i| Link {
                a: i,
                b: i + 1,
                width_m: dx,
                distance_m: dx,
            })
            .collect();
        Aquifer::new(cells, links, vec![0.0; n])
    }

    #[test]
    fn closed_aquifer_conserves_water_and_levels_out() {
        let mut aq = strip(5, 100.0, 1e-4, false);
        aq.head = vec![-100.0, -50.0, 0.0, 50.0, 100.0];
        let before = aq.storage_m3();
        for _ in 0..2000 {
            let b = aq.step(&[0.0; 5], &[0.0; 5], DAY);
            assert!(b.drained == 0.0 && b.pumping == 0.0);
        }
        assert!((aq.storage_m3() - before).abs() < 1e-6 * before);
        let spread = aq.head.iter().cloned().fold(f64::MIN, f64::max)
            - aq.head.iter().cloned().fold(f64::MAX, f64::min);
        assert!(spread < 0.01, "heads did not level out: {:?}", aq.head);
    }

    #[test]
    fn balance_closes_with_recharge_pumping_and_drains() {
        let mut aq = strip(8, 500.0, 5e-5, true);
        let pumping = [0.0, 0.0, 0.0, 0.002, 0.0, 0.0, 0.0, 0.0];
        for day in 0..400 {
            let r = if day % 10 < 3 { 5.0 } else { 0.0 };
            let b = aq.step(&[r; 8], &pumping, DAY);
            let error = b.recharge - b.pumping - b.drained - b.storage_change;
            assert!(
                error.abs() < 1e-6 * b.recharge.max(1.0),
                "day {day}: error {error} m3"
            );
        }
    }

    /// A very permeable aquifer drains a perched cell below its base within one step (the
    /// transmissivity is lagged); the clamp at the base must not create water.
    #[test]
    fn a_cell_drained_below_its_base_keeps_the_balance() {
        let cell = |bottom: f64, drain: f64| Cell {
            area_m2: 1e6,
            top_m: 600.0,
            bottom_m: bottom,
            conductivity_ms: 5e-2,
            specific_yield: 0.2,
            drain_m: drain,
            drain_conductance_m2s: 0.2 * 1e6 / (20.0 * DAY),
        };
        let link = Link {
            a: 0,
            b: 1,
            width_m: 3000.0,
            distance_m: 3000.0,
        };
        // Cell 0 sits on a high base, cell 1 drains far lower.
        let mut aq = Aquifer::new(
            vec![cell(500.0, 520.0), cell(300.0, 320.0)],
            vec![link],
            vec![505.0, 320.0],
        );
        let mut clamped = false;
        for day in 0..60 {
            let b = aq.step(&[if day % 7 == 0 { 30.0 } else { 0.0 }; 2], &[0.0; 2], DAY);
            clamped |= aq.head[0] <= 500.0;
            let error = b.recharge - b.pumping - b.drained - b.storage_change;
            assert!(error.abs() < 1e-6, "day {day}: error {error} m3");
            assert!(b.drain_per_cell.iter().all(|d| *d >= 0.0));
        }
        assert!(clamped, "the test must reach the base of cell 0");
    }

    /// A losing river: the upper cell lies below its river (its own drain level) because it
    /// drains laterally into a much lower valley. With a riverbed conductance the steady state
    /// takes river water into it, and what the river gives leaves through the valley's drain.
    #[test]
    fn steady_state_takes_river_water_where_the_head_is_below_the_river() {
        let cell = |drain: f64, c_d: f64| Cell {
            area_m2: 1e8,
            top_m: drain + 30.0,
            bottom_m: drain - 60.0,
            conductivity_ms: 2e-3,
            specific_yield: 0.15,
            drain_m: drain,
            drain_conductance_m2s: c_d,
        };
        let link = Link {
            a: 0,
            b: 1,
            width_m: 10_000.0,
            distance_m: 10_000.0,
        };
        let build = |river: f64| {
            let mut aq = Aquifer::new(
                vec![cell(150.0, 0.5), cell(130.0, 50.0)],
                vec![link.clone()],
                vec![150.0, 130.0],
            );
            if river > 0.0 {
                aq.river_conductance_m2s = vec![river, 0.0];
                aq.river_bed_thickness_m = 1.0;
            }
            aq
        };
        let recharge = [0.1, 0.1];
        let mut dry = build(0.0);
        dry.steady_state(&recharge, &[0.0; 2], 0.01, 500);
        assert!(
            dry.head[0] < 150.0,
            "the upper cell must lie below its river: {:?}",
            dry.head
        );
        let mut wet = build(5.0);
        let s = wet.steady_state(&recharge, &[0.0; 2], 0.01, 500);
        assert!(s.converged && s.imbalance < 1e-3, "{s:?}");
        let (leak, _) = wet.river_inflow_m3s(0);
        assert!(leak > 0.0 && wet.head[0] > dry.head[0]);
        // Recharge plus leakage leaves through the drains.
        let recharge_m3s: f64 = 2.0 * 0.1 / 1000.0 / 86_400.0 * 1e8;
        let drained: f64 = wet
            .cells
            .iter()
            .zip(&wet.head)
            .map(|(c, h)| c.drain_conductance_m2s * (h - c.drain_m).max(0.0))
            .sum();
        assert!(
            (drained - recharge_m3s - leak).abs() < 1e-3 * drained,
            "drained {drained}, recharge {recharge_m3s}, leak {leak}"
        );
    }

    /// Steady state between two fixed heads with uniform recharge R and constant
    /// transmissivity T: h(x) = R / (2 T) * x * (L - x) (Dupuit-Forchheimer mound for a
    /// confined approximation; e.g. Bear 1979, Hydraulics of Groundwater, section 5.4).
    #[test]
    fn steady_mound_matches_the_analytical_solution() {
        let (n, dx, k) = (41usize, 100.0, 1e-5);
        let mut aq = strip(n, dx, k, true);
        for c in [0, n - 1] {
            aq.cells[c].drain_conductance_m2s = 1e6; // effectively fixed head 0
        }
        let recharge_mm_day = 1.0;
        for _ in 0..3000 {
            aq.step(&vec![recharge_mm_day * 30.0; n], &vec![0.0; n], 30.0 * DAY);
        }
        let r = recharge_mm_day / 1000.0 / DAY;
        let t = k * 1000.0; // saturated thickness ~1000 m around h = 0
        let length = (n - 1) as f64 * dx;
        let mid = n / 2;
        let x = mid as f64 * dx;
        let expected = r / (2.0 * t) * x * (length - x);
        let rel = (aq.head[mid] - expected).abs() / expected;
        assert!(rel < 0.03, "head {} vs analytical {expected}", aq.head[mid]);
    }

    /// The steady solve reproduces the analytical mound between two fixed heads (same set-up as
    /// the transient test above, which needs 3000 steps of 30 days for it).
    #[test]
    fn steady_state_matches_the_analytical_mound() {
        let (n, dx, k) = (41usize, 100.0, 1e-5);
        let mut aq = strip(n, dx, k, true);
        for c in [0, n - 1] {
            aq.cells[c].drain_conductance_m2s = 1e6;
        }
        let recharge_mm_day = 1.0;
        let s = aq.steady_state(&vec![recharge_mm_day; n], &vec![0.0; n], 1e-9, 400);
        assert!(s.converged, "{s:?}");
        assert!(s.imbalance < 1e-6, "{s:?}");
        let r = recharge_mm_day / 1000.0 / DAY;
        let t = k * 1000.0;
        let length = (n - 1) as f64 * dx;
        let x = (n / 2) as f64 * dx;
        let expected = r / (2.0 * t) * x * (length - x);
        let rel = (aq.head[n / 2] - expected).abs() / expected;
        assert!(
            rel < 0.03,
            "head {} vs analytical {expected}",
            aq.head[n / 2]
        );
    }

    /// Thick, permeable upland cells above a deep valley (the country model's Traun and Opponitz
    /// zones on 10 km units): started at their drain levels they drain into the valley for
    /// centuries; started from the steady state, a run with the same mean recharge does not drift,
    /// the drains carry away the recharge, and the balance of the run closes. The upland cells sit
    /// above the valley's water table, where the fixed-point iteration on the transmissivity
    /// diverges.
    #[test]
    fn steady_state_of_thick_upland_aquifers_does_not_drift() {
        let cell = |drain: f64| Cell {
            area_m2: 1e8,
            top_m: drain + 200.0,
            bottom_m: drain - 170.0,
            conductivity_ms: 3e-5,
            specific_yield: 0.2,
            drain_m: drain,
            drain_conductance_m2s: 0.2 * 1e8 / (30.0 * DAY),
        };
        let link = |a: usize, b: usize| Link {
            a,
            b,
            width_m: 1e4,
            distance_m: 1e4,
        };
        let build = || {
            Aquifer::new(
                vec![cell(1400.0), cell(1100.0), cell(500.0), cell(1000.0)],
                vec![link(0, 1), link(1, 2), link(3, 2)],
                vec![1400.0, 1100.0, 500.0, 1000.0],
            )
        };
        let recharge = [1.2, 1.0, 0.6, 0.9];
        let run = |aq: &mut Aquifer, years: usize| {
            let (mut inflow, mut drained, before) = (0.0, 0.0, aq.storage_m3());
            for _ in 0..years * 365 {
                let b = aq.step(&recharge, &[0.0; 4], DAY);
                inflow += b.recharge;
                drained += b.drained;
            }
            (aq.storage_m3() - before, inflow, drained)
        };
        // From the drain levels: the uplands drain into the valley, decades after the start.
        let mut cold = build();
        run(&mut cold, 50);
        let (change, inflow, _) = run(&mut cold, 10);
        assert!(
            change < -0.05 * inflow,
            "cold start still drifts: {change} of {inflow} m3"
        );

        let mut aq = build();
        let s = aq.steady_state(&recharge, &[0.0; 4], 1e-6, 400);
        assert!(s.converged && s.imbalance < 1e-6, "{s:?}");
        assert!(aq.head[0] < 1400.0 - 10.0, "upland head {}", aq.head[0]);
        let (change, inflow, drained) = run(&mut aq, 10);
        assert!(
            change.abs() < 1e-4 * inflow,
            "drift {change} of {inflow} m3"
        );
        assert!((inflow - drained - change).abs() < 1e-6 * inflow);
    }

    /// A dry cell perched on a high base next to a deep neighbour stays at its base, and a cell
    /// without recharge in a closed aquifer levels out with its neighbours.
    #[test]
    fn steady_state_keeps_dry_cells_dry_and_stores_non_negative() {
        let cell = |bottom: f64, drain: f64, k: f64| Cell {
            area_m2: 1e6,
            top_m: 600.0,
            bottom_m: bottom,
            conductivity_ms: k,
            specific_yield: 0.2,
            drain_m: drain,
            drain_conductance_m2s: 0.2 * 1e6 / (20.0 * DAY),
        };
        let link = Link {
            a: 0,
            b: 1,
            width_m: 1000.0,
            distance_m: 1000.0,
        };
        let mut aq = Aquifer::new(
            vec![cell(500.0, 520.0, 1e-1), cell(300.0, 320.0, 1e-3)],
            vec![link],
            vec![510.0, 320.0],
        );
        let s = aq.steady_state(&[0.0, 1.0], &[0.0; 2], 1e-6, 400);
        assert!(s.converged, "{s:?}");
        assert!((aq.head[0] - 500.0).abs() < 0.02, "head {}", aq.head[0]);
        assert!(aq.head.iter().zip(&aq.cells).all(|(h, c)| *h >= c.bottom_m));
    }

    #[test]
    fn pumping_lowers_the_head_most_at_the_well_and_never_below_the_base() {
        let mut aq = strip(9, 200.0, 2e-5, true);
        for c in &mut aq.cells {
            c.bottom_m = -5.0;
        }
        aq.head = vec![0.0; 9];
        let mut pumping = vec![0.0; 9];
        pumping[4] = 1.0; // far more than the aquifer can deliver
        for _ in 0..50 {
            aq.step(&[0.0; 9], &pumping, DAY);
        }
        assert!(aq.head[4] <= aq.head[3] && aq.head[4] <= aq.head[5]);
        assert!(aq.head.iter().zip(&aq.cells).all(|(h, c)| *h >= c.bottom_m));
    }

    #[test]
    fn conductivity_from_permeability_matches_textbook_conversion() {
        // At 20 C, 1 m2 of permeability is about 9.8e6 m/s of conductivity (mu = 1.0 mPa s);
        // a typical sand of 1e-11 m2 gives about 1e-4 m/s.
        let k = conductivity_from_permeability(1e-11, 20.0);
        assert!((k / 9.75e-5 - 1.0).abs() < 0.02, "K = {k}");
        assert!(
            conductivity_from_permeability(1e-11, 5.0) < k,
            "colder water is more viscous"
        );
    }

    #[test]
    fn aquifer_class_table_reads_quoted_classes_and_default() {
        let table = AquiferClassTable::parse(
            "# comment\nclass,log10_conductivity_ms,specific_yield,status,source\ndefault,-6,0.03,estimated,x\n\"Quaternary: alluvium, moraines\",-3,0.2,estimated,\"a, b\"\n",
        )
        .unwrap();
        assert_eq!(
            table.get("Quaternary: alluvium, moraines"),
            Some((-3.0, 0.2))
        );
        assert_eq!(table.get("unknown"), Some((-6.0, 0.03)));
        assert_eq!(table.specific_yield_range("unknown"), None);
        assert!(AquiferClassTable::parse("x,-3,0.9\n").is_err());
    }

    /// The range columns are found by the header, in any position, and must hold the class value.
    #[test]
    fn aquifer_class_table_reads_the_specific_yield_range() {
        let table = AquiferClassTable::parse(
            "class,log10_conductivity_ms,specific_yield,specific_yield_min,specific_yield_max,source\ndefault,-6,0.03,0.005,0.05,x\ngravel,-3,0.2,0.1,0.3,\"a, b\"\n",
        )
        .unwrap();
        assert_eq!(table.specific_yield_range("gravel"), Some((0.1, 0.3)));
        assert_eq!(table.specific_yield_range("granite"), Some((0.005, 0.05)));
        assert!(
            AquiferClassTable::parse(
                "class,log10_conductivity_ms,specific_yield,specific_yield_min,specific_yield_max\ngravel,-3,0.2,0.25,0.3\n"
            )
            .is_err(),
            "the range must hold the class value"
        );
        assert!(
            AquiferClassTable::parse(
                "class,log10_conductivity_ms,specific_yield,specific_yield_min\ngravel,-3,0.2,0.1\n"
            )
            .is_err()
        );
    }
}
