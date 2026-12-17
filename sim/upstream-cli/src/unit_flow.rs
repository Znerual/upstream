//! Water of every unit over a country run (`country run --unit-flow-out CSV`): the mean outflow, the share of
//! days on which the reach is dry, the mean karst spring flow of every calendar month, and the groundwater
//! balance (recharge of the cell and its drainage to the river, mm per year: the difference is the water that
//! leaves the unit through the aquifer, by the groundwater or by pumping). Two networks of one
//! domain must agree on where streams run and on what the springs of a supply line yield; a difference points
//! to a rule that depends on the unit size (`docs/modules/country.md`, section 7).

/// Specific discharge below which a reach counts as dry, m3/s per km2 of upstream area: 0.1 l/s/km2, 3 mm
/// per year, far below the low flow of perennial streams of the domain (a few l/s/km2).
const DRY_M3S_PER_KM2: f64 = 1e-4;

pub struct UnitFlow {
    upstream_km2: Vec<f64>,
    sum: Vec<f64>,
    dry_days: Vec<usize>,
    days: usize,
    /// Sum of the daily spring flow per calendar month, m3/day, and the days of each month.
    spring: Vec<[f64; 12]>,
    month_days: [usize; 12],
    /// Sums of the recharge of every aquifer cell and of its drainage to the river, mm.
    recharge_mm: Vec<f64>,
    drain_mm: Vec<f64>,
}

impl UnitFlow {
    pub fn new(upstream_km2: &[f64]) -> Self {
        let units = upstream_km2.len();
        Self {
            upstream_km2: upstream_km2.to_vec(),
            sum: vec![0.0; units],
            dry_days: vec![0; units],
            days: 0,
            spring: vec![[0.0; 12]; units],
            month_days: [0; 12],
            recharge_mm: vec![0.0; units],
            drain_mm: vec![0.0; units],
        }
    }

    /// Adds the groundwater of a day: recharge (mm) and drainage to the river (m3) of every cell, empty
    /// without an aquifer, and the area of the units.
    pub fn groundwater(
        &mut self,
        recharge_mm: &[f64],
        drain_m3: &[f64],
        area_km2: impl Fn(usize) -> f64,
    ) {
        for (u, (r, d)) in recharge_mm.iter().zip(drain_m3).enumerate() {
            self.recharge_mm[u] += r;
            self.drain_mm[u] += d / (area_km2(u) * 1000.0);
        }
    }

    /// Adds a day: calendar month (0 to 11), outflow (m3/s) and spring flow (m3/day) per unit.
    pub fn day(&mut self, month: usize, outflow: &[f64], spring_m3d: &[f64]) {
        self.days += 1;
        self.month_days[month] += 1;
        for (u, q) in outflow.iter().enumerate() {
            self.sum[u] += q;
            self.dry_days[u] += usize::from(*q < DRY_M3S_PER_KM2 * self.upstream_km2[u]);
        }
        for (sum, q) in self.spring.iter_mut().zip(spring_m3d) {
            sum[month] += q;
        }
    }

    /// `unit,upstream_km2,mean_m3s,dry_share,spring_m3d_01,...,spring_m3d_12,recharge_mm_a,drain_mm_a`.
    pub fn table(&self) -> String {
        let n = self.days.max(1) as f64;
        let mut csv = String::from("unit,upstream_km2,mean_m3s,dry_share");
        for m in 1..=12 {
            csv.push_str(&format!(",spring_m3d_{m:02}"));
        }
        csv.push_str(",recharge_mm_a,drain_mm_a\n");
        for u in 0..self.sum.len() {
            csv.push_str(&format!(
                "{u},{:.2},{:.5},{:.4}",
                self.upstream_km2[u],
                self.sum[u] / n,
                self.dry_days[u] as f64 / n
            ));
            for (sum, days) in self.spring[u].iter().zip(self.month_days) {
                csv.push_str(&format!(",{:.0}", sum / days.max(1) as f64));
            }
            let per_year = 365.25 / n;
            csv.push_str(&format!(
                ",{:.1},{:.1}\n",
                self.recharge_mm[u] * per_year,
                self.drain_mm[u] * per_year
            ));
        }
        csv
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_dry_days_by_specific_discharge_and_averages_springs_by_month() {
        let mut f = UnitFlow::new(&[10.0, 1000.0]);
        f.day(0, &[0.01, 0.01], &[100.0, 0.0]);
        f.day(0, &[0.01, 0.01], &[300.0, 0.0]);
        f.day(1, &[0.0, 1.0], &[500.0, 0.0]);
        f.day(1, &[0.0, 1.0], &[500.0, 0.0]);
        // 1 mm of recharge a day on 10 km2, half of it drained to the river.
        for _ in 0..4 {
            f.groundwater(&[1.0, 0.0], &[5_000.0, 0.0], |_| 10.0);
        }
        let table = f.table();
        let rows: Vec<&str> = table.lines().skip(1).collect();
        assert!(rows[0].starts_with("0,10.00,0.00500,0.5000,200,500,0,"));
        assert!(rows[1].starts_with("1,1000.00,0.50500,0.5000,0,0,"));
        assert!(rows[0].ends_with(",365.2,182.6"));
        assert_eq!(rows[0].split(',').count(), 18);
    }
}
