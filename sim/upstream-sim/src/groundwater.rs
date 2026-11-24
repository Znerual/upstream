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
#[derive(Clone, Debug, PartialEq)]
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
#[derive(Clone, Debug, PartialEq)]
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
}

/// Minimum saturated thickness used for transmissivity, m, so dry cells stay connected.
const MIN_THICKNESS_M: f64 = 0.01;

#[derive(Clone, Debug)]
pub struct Aquifer {
    pub cells: Vec<Cell>,
    pub links: Vec<Link>,
    /// Water-table head per cell, m above sea level.
    pub head: Vec<f64>,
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
        Self { cells, links, head }
    }

    /// Stored drainable water above the aquifer base, m3.
    pub fn storage_m3(&self) -> f64 {
        self.cells
            .iter()
            .zip(&self.head)
            .map(|(c, h)| c.specific_yield * c.area_m2 * (h - c.bottom_m).max(0.0))
            .sum()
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
        }
        self.head = h;
        StepBalance {
            recharge: recharge.iter().sum::<f64>() * dt_s,
            pumping: pumping.iter().sum::<f64>() * dt_s,
            drained: drain_per_cell.iter().sum(),
            storage_change: self.storage_m3() - storage_before,
            drain_per_cell,
        }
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
/// row named `default` applies to classes not listed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AquiferClassTable {
    rows: std::collections::BTreeMap<String, (f64, f64)>,
}

impl AquiferClassTable {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut rows = std::collections::BTreeMap::new();
        let mut header_seen = false;
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let f = split_csv_line(line);
            if !header_seen {
                header_seen = true;
                if f.first().is_some_and(|c| c == "class") {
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
            rows.insert(f[0].clone(), (log_k, sy));
        }
        Ok(Self { rows })
    }

    /// (log10 conductivity in m/s, specific yield) of a class, or of `default`.
    pub fn get(&self, class: &str) -> Option<(f64, f64)> {
        self.rows
            .get(class.trim())
            .or_else(|| self.rows.get("default"))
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
        assert!(AquiferClassTable::parse("x,-3,0.9\n").is_err());
    }
}
