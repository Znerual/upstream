//! Weather of a finer unit network from a generator trained on a coarser network of the same domain.
//!
//! The parallel fit of the generator grows with the square of the units in memory and about the
//! cube in time (`docs/modules/weather-generator.md`, "Fit cost": 9.6 GB and 26 minutes for 1,216
//! units). A finer network of the same country (4,776 units of 5 km) would need about 100 GB. The
//! finer network therefore takes the generator of the coarse one and maps its days onto its own
//! units by the change-factor (delta) method (Fowler, Blenkinsop and Tebaldi 2007, International
//! Journal of Climatology 27, 1547-1578, section 3.1; Hay, Wilby and Leavesley 2000, Journal of the
//! American Water Resources Association 36, 387-397): every fine unit has a parent, the coarse unit
//! that holds most of its cells, and per calendar month a factor that carries the parent's weather
//! to the fine unit's observed climate:
//!
//! - precipitation, vapour pressure, solar radiation and wind: ratio of the fine unit's monthly
//!   mean to the parent's over the training years, `x_fine = f x_parent`;
//! - minimum and maximum temperature: difference of the means, `x_fine = x_parent + f` (the
//!   minimum is kept at or below the maximum).
//!
//! The fine units of one parent then share the parent's day-to-day weather and keep their own
//! monthly means; the variance between them within a parent is the part the method leaves out.
//! The other way, the observed history of the fine units is carried back to the parents (each fine
//! unit's value through its factor, area-weighted over the parent's fine units) to start the
//! generator from the end of the record.
//!
//! Units: as the forcing package (mm, C, kPa, MJ m-2, m/s), days x units x [`VARS`] values.

use super::params::VARS;

/// Variables scaled by a ratio (the others by a difference): precipitation, vapour pressure, solar
/// radiation, wind. Indices of the forcing package order.
pub const RATIO: [bool; VARS] = [true, false, false, true, true, true];

/// Smallest parent mean (in the variable's unit) for which a ratio is formed; below it the factor
/// is 1 (a parent month without rain says nothing about the ratio).
pub const MIN_MEAN: f64 = 1e-3;

/// Map from a coarse unit network to a fine one.
#[derive(Clone, Debug, PartialEq)]
pub struct Downscale {
    /// Units of the coarse network (the generator's).
    pub parents: usize,
    /// Parent of every fine unit.
    pub parent: Vec<usize>,
    /// Weight of every fine unit within its parent (its cells), for the way back.
    pub weight: Vec<f64>,
    /// `factor[unit][month][variable]`: ratio or difference (see [`RATIO`]), months 0 = January.
    pub factor: Vec<[[f64; VARS]; 12]>,
}

/// Parent of every fine unit by cell overlap: the coarse label that covers most of the fine unit's
/// cells (ties to the lower label), and the fine unit's cell count. `fine` and `coarse` are the label
/// grids of the same terrain grid (row by row), `nodata` outside the units. Fails when a fine unit
/// has no cell inside a coarse unit.
pub fn parents_by_overlap(
    fine: &[u32],
    coarse: &[u32],
    fine_units: usize,
    nodata: u32,
) -> Result<(Vec<usize>, Vec<f64>), String> {
    if fine.len() != coarse.len() {
        return Err("the label grids differ in size".into());
    }
    let mut counts: Vec<std::collections::BTreeMap<u32, u64>> =
        vec![Default::default(); fine_units];
    let mut cells = vec![0u64; fine_units];
    for (&f, &c) in fine.iter().zip(coarse) {
        if f == nodata {
            continue;
        }
        let f = f as usize;
        if f >= fine_units {
            return Err(format!("fine label {f} beyond {fine_units} units"));
        }
        cells[f] += 1;
        if c != nodata {
            *counts[f].entry(c).or_insert(0) += 1;
        }
    }
    let mut parent = Vec::with_capacity(fine_units);
    for (u, m) in counts.iter().enumerate() {
        let best = m
            .iter()
            .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
            .map(|(&c, _)| c as usize)
            .ok_or_else(|| format!("fine unit {u} has no cell in a coarse unit"))?;
        parent.push(best);
    }
    Ok((parent, cells.into_iter().map(|c| c as f64).collect()))
}

impl Downscale {
    /// Fits the monthly factors on the days of `months` (calendar month 0-11 of every day) for which
    /// `train` is true: `fine` is `days x fine units x VARS`, `coarse` the same days of the parents'
    /// forcing (`days x parents x VARS`).
    pub fn fit(
        fine: &[f32],
        coarse: &[f32],
        months: &[u8],
        train: &[bool],
        parents: usize,
        parent: Vec<usize>,
        weight: Vec<f64>,
    ) -> Result<Self, String> {
        let n = parent.len();
        let days = months.len();
        if fine.len() != days * n * VARS || coarse.len() != days * parents * VARS {
            return Err("forcing sizes do not match the days and units".into());
        }
        if train.len() != days || weight.len() != n {
            return Err("training mask or weights do not match".into());
        }
        if let Some(&p) = parent.iter().find(|&&p| p >= parents) {
            return Err(format!("parent {p} beyond {parents} coarse units"));
        }
        let mut sum_f = vec![[[0.0f64; VARS]; 12]; n];
        let mut sum_c = vec![[[0.0f64; VARS]; 12]; parents];
        let mut count = [0u64; 12];
        for d in 0..days {
            if !train[d] {
                continue;
            }
            let m = months[d] as usize;
            count[m] += 1;
            let fd = &fine[d * n * VARS..(d + 1) * n * VARS];
            for u in 0..n {
                for v in 0..VARS {
                    sum_f[u][m][v] += f64::from(fd[u * VARS + v]);
                }
            }
            let cd = &coarse[d * parents * VARS..(d + 1) * parents * VARS];
            for p in 0..parents {
                for v in 0..VARS {
                    sum_c[p][m][v] += f64::from(cd[p * VARS + v]);
                }
            }
        }
        if count.contains(&0) {
            return Err("the training days do not cover every calendar month".into());
        }
        let factor = (0..n)
            .map(|u| {
                let mut f = [[0.0; VARS]; 12];
                for m in 0..12 {
                    let k = count[m] as f64;
                    for v in 0..VARS {
                        let (a, b) = (sum_f[u][m][v] / k, sum_c[parent[u]][m][v] / k);
                        f[m][v] = if RATIO[v] {
                            if b.abs() < MIN_MEAN { 1.0 } else { a / b }
                        } else {
                            a - b
                        };
                    }
                }
                f
            })
            .collect();
        Ok(Self {
            parents,
            parent,
            weight,
            factor,
        })
    }

    /// Units of the fine network.
    pub fn units(&self) -> usize {
        self.parent.len()
    }

    /// One day of the parents (`parents x VARS`) carried to the fine units (`units x VARS`) for the
    /// calendar month `month` (0 = January).
    pub fn to_fine(&self, coarse: &[f32], month: usize, out: &mut [f32]) {
        for (u, &p) in self.parent.iter().enumerate() {
            let f = &self.factor[u][month];
            let c = &coarse[p * VARS..(p + 1) * VARS];
            let o = &mut out[u * VARS..(u + 1) * VARS];
            for v in 0..VARS {
                o[v] = if RATIO[v] {
                    (f64::from(c[v]) * f[v]).max(0.0) as f32
                } else {
                    (f64::from(c[v]) + f[v]) as f32
                };
            }
            // Minimum temperature at or below the maximum (indices 1 and 2).
            if o[1] > o[2] {
                let mid = 0.5 * (o[1] + o[2]);
                o[1] = mid;
                o[2] = mid;
            }
        }
    }

    /// One day of the fine units carried back to the parents: every fine unit's value through its
    /// factor, the weighted mean over the parent's fine units.
    pub fn to_coarse(&self, fine: &[f32], month: usize, out: &mut [f32]) {
        let mut sum = vec![[0.0f64; VARS]; self.parents];
        let mut w = vec![0.0f64; self.parents];
        for (u, &p) in self.parent.iter().enumerate() {
            let f = &self.factor[u][month];
            for v in 0..VARS {
                let x = f64::from(fine[u * VARS + v]);
                sum[p][v] += self.weight[u]
                    * if RATIO[v] {
                        if f[v] > 0.0 { x / f[v] } else { x }
                    } else {
                        x - f[v]
                    };
            }
            w[p] += self.weight[u];
        }
        for p in 0..self.parents {
            for v in 0..VARS {
                out[p * VARS + v] = if w[p] > 0.0 {
                    (sum[p][v] / w[p]) as f32
                } else {
                    0.0
                };
            }
        }
    }

    /// Consecutive days (`days x parents x VARS`) starting on epoch day `first_day` carried to the
    /// fine units.
    pub fn days_to_fine(&self, coarse: &[f32], first_day: i64) -> Vec<f32> {
        let per = self.parents * VARS;
        let days = coarse.len() / per.max(1);
        let mut out = vec![0.0f32; days * self.units() * VARS];
        for (d, (c, o)) in coarse
            .chunks(per)
            .zip(out.chunks_mut(self.units() * VARS))
            .enumerate()
        {
            self.to_fine(c, month_of(first_day + d as i64), o);
        }
        out
    }

    /// Consecutive fine days (`days x units x VARS`) starting on epoch day `first_day` carried back
    /// to the parents.
    pub fn days_to_coarse(&self, fine: &[f32], first_day: i64) -> Vec<f32> {
        let per = self.units() * VARS;
        let days = fine.len() / per.max(1);
        let mut out = vec![0.0f32; days * self.parents * VARS];
        for (d, (f, o)) in fine
            .chunks(per)
            .zip(out.chunks_mut(self.parents * VARS))
            .enumerate()
        {
            self.to_coarse(f, month_of(first_day + d as i64), o);
        }
        out
    }

    /// CSV form: `unit,parent,weight` and the 72 factors `m<month>_v<variable>` (month 1-12,
    /// variable index of the forcing package), one row per fine unit; the first line is a comment
    /// `# parents=<n>`.
    pub fn to_csv(&self) -> String {
        let mut s = format!("# parents={}\nunit,parent,weight", self.parents);
        for m in 1..=12 {
            for v in 0..VARS {
                s.push_str(&format!(",m{m}_v{v}"));
            }
        }
        s.push('\n');
        for u in 0..self.units() {
            s.push_str(&format!("{u},{},{}", self.parent[u], self.weight[u]));
            for m in 0..12 {
                for v in 0..VARS {
                    s.push_str(&format!(",{:.9e}", self.factor[u][m][v]));
                }
            }
            s.push('\n');
        }
        s
    }

    /// Reads [`Downscale::to_csv`].
    pub fn from_csv(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let parents = lines
            .next()
            .and_then(|l| l.strip_prefix("# parents="))
            .ok_or("downscale table: first line must be `# parents=<n>`")?
            .trim()
            .parse::<usize>()
            .map_err(|e| format!("downscale table: parents: {e}"))?;
        lines.next().ok_or("downscale table: no header")?;
        let (mut parent, mut weight, mut factor) = (Vec::new(), Vec::new(), Vec::new());
        for (i, line) in lines.filter(|l| !l.trim().is_empty()).enumerate() {
            let cols: Vec<&str> = line.split(',').collect();
            if cols.len() != 3 + 12 * VARS {
                return Err(format!(
                    "downscale table: row {i} has {} columns",
                    cols.len()
                ));
            }
            let num = |s: &str| {
                s.trim()
                    .parse::<f64>()
                    .map_err(|e| format!("downscale table: row {i}: {e}"))
            };
            if num(cols[0])? as usize != i {
                return Err(format!("downscale table: row {i} is not unit {i}"));
            }
            let p = num(cols[1])? as usize;
            if p >= parents {
                return Err(format!("downscale table: parent {p} beyond {parents}"));
            }
            parent.push(p);
            weight.push(num(cols[2])?);
            let mut f = [[0.0; VARS]; 12];
            for m in 0..12 {
                for v in 0..VARS {
                    f[m][v] = num(cols[3 + m * VARS + v])?;
                }
            }
            factor.push(f);
        }
        Ok(Self {
            parents,
            parent,
            weight,
            factor,
        })
    }
}

/// Calendar month (0 = January) of an epoch day.
fn month_of(day: i64) -> usize {
    (super::calendar::civil_from_days(day).1 - 1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two parents, three fine units: the factors reproduce the fine monthly means and the way back
    /// returns the parent's day.
    fn example() -> (Downscale, Vec<f32>, Vec<f32>, Vec<u8>) {
        let days = 24;
        let months: Vec<u8> = (0..days).map(|d| (d % 12) as u8).collect();
        let mut coarse = vec![0.0f32; days * 2 * VARS];
        let mut fine = vec![0.0f32; days * 3 * VARS];
        for d in 0..days {
            for p in 0..2 {
                let base = [2.0 + d as f32, 1.0 + p as f32, 9.0, 1.0, 10.0, 2.0];
                coarse[(d * 2 + p) * VARS..(d * 2 + p + 1) * VARS].copy_from_slice(&base);
            }
            // Units 0 and 1 in parent 0, unit 2 in parent 1.
            for (u, (p, ratio, shift)) in [(0, 1.5f32, -2.0f32), (0, 0.5, 1.0), (1, 1.0, 0.0)]
                .into_iter()
                .enumerate()
            {
                let c = &coarse[(d * 2 + p) * VARS..(d * 2 + p + 1) * VARS].to_vec();
                let f = &mut fine[(d * 3 + u) * VARS..(d * 3 + u + 1) * VARS];
                for v in 0..VARS {
                    f[v] = if RATIO[v] { c[v] * ratio } else { c[v] + shift };
                }
            }
        }
        let ds = Downscale::fit(
            &fine,
            &coarse,
            &months,
            &vec![true; days],
            2,
            vec![0, 0, 1],
            vec![1.0, 3.0, 2.0],
        )
        .unwrap();
        (ds, fine, coarse, months)
    }

    #[test]
    fn factors_carry_the_parent_to_the_fine_means() {
        let (ds, fine, coarse, months) = example();
        assert!((ds.factor[0][3][0] - 1.5).abs() < 1e-9);
        assert!((ds.factor[1][3][1] - 1.0).abs() < 1e-9);
        assert!((ds.factor[0][3][2] + 2.0).abs() < 1e-9);
        for d in 0..months.len() {
            let mut out = vec![0.0f32; 3 * VARS];
            ds.to_fine(
                &coarse[d * 2 * VARS..(d + 1) * 2 * VARS],
                months[d] as usize,
                &mut out,
            );
            for (a, b) in out.iter().zip(&fine[d * 3 * VARS..(d + 1) * 3 * VARS]) {
                assert!((a - b).abs() < 1e-4, "{a} {b}");
            }
        }
    }

    #[test]
    fn the_way_back_returns_the_parent_day() {
        let (ds, fine, coarse, months) = example();
        for d in 0..months.len() {
            let mut back = vec![0.0f32; 2 * VARS];
            ds.to_coarse(
                &fine[d * 3 * VARS..(d + 1) * 3 * VARS],
                months[d] as usize,
                &mut back,
            );
            for (a, b) in back.iter().zip(&coarse[d * 2 * VARS..(d + 1) * 2 * VARS]) {
                assert!((a - b).abs() < 1e-4, "{a} {b}");
            }
        }
    }

    #[test]
    fn precipitation_stays_non_negative_and_tmin_below_tmax() {
        let ds = Downscale {
            parents: 1,
            parent: vec![0],
            weight: vec![1.0],
            factor: vec![[[1.2, 3.0, -3.0, 1.0, 1.0, 1.0]; 12]],
        };
        let mut out = vec![0.0f32; VARS];
        ds.to_fine(&[0.0, 5.0, 6.0, 1.0, 10.0, 2.0], 0, &mut out);
        assert!(out[0] >= 0.0);
        assert!(out[1] <= out[2]);
        // The mean of the day's two temperatures is kept.
        assert!((out[1] + out[2] - (8.0 + 3.0)).abs() < 1e-5);
    }

    #[test]
    fn parents_follow_the_largest_overlap() {
        let nd = u32::MAX;
        // Fine unit 0 has 2 cells in coarse 1 and 1 in coarse 0; fine unit 1 has one cell each
        // (tie to the lower label).
        let fine = [0, 0, 0, 1, 1, nd];
        let coarse = [0, 1, 1, 3, 2, 0];
        let (parent, cells) = parents_by_overlap(&fine, &coarse, 2, nd).unwrap();
        assert_eq!(parent, vec![1, 2]);
        assert_eq!(cells, vec![3.0, 2.0]);
    }

    #[test]
    fn the_table_reads_back() {
        let (ds, ..) = example();
        let back = Downscale::from_csv(&ds.to_csv()).unwrap();
        assert_eq!(back.parent, ds.parent);
        assert_eq!(back.parents, ds.parents);
        for u in 0..ds.units() {
            for m in 0..12 {
                for v in 0..VARS {
                    assert!((back.factor[u][m][v] - ds.factor[u][m][v]).abs() < 1e-8);
                }
            }
        }
    }
}
