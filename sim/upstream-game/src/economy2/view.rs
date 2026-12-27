//! Read-only views of a season for the Economy window (`sim/upstream-godot/src/economy2_view_api.rs`): the cells of the
//! regional table in million EUR and persons, the state of a unit, the industrial water by cell, and what a missing percent of the
//! water demand costs directly. Nothing here changes a state or draws a random number.

use super::shock::{CAUSES, WEEKS};
use super::{Model, Report, Sector, State, water, water_sector};
use crate::data::{Config, PerSector};
use crate::state::{CountryState, SEASONS_PER_YEAR};

/// Part of a year that a season of the loss model has.
const SEASON: f64 = WEEKS as f64 / 52.0;

/// A cell (`state * products + product`) in a season.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CellView {
    /// Output against its trend, factor.
    pub output: f64,
    /// Million EUR a year.
    pub value_added: f64,
    /// Employed persons.
    pub jobs: f64,
    /// Lost output of the season by cause (`shock::FLOOD` and following), million EUR; zero for a cell whose loss is too small for a
    /// name (`Losses::rest`).
    pub loss: [f64; CAUSES],
}

impl CellView {
    pub fn lost(&self) -> f64 {
        self.loss.iter().sum()
    }

    /// Adds another cell; the output is the mean by value added.
    pub fn add(&mut self, c: &CellView) {
        // Value added at the trend is value added over output.
        let normal = |v: &CellView| {
            if v.output > 0.0 {
                v.value_added / v.output
            } else {
                0.0
            }
        };
        let trend = normal(self) + normal(c);
        self.value_added += c.value_added;
        self.output = if trend > 0.0 {
            self.value_added / trend
        } else {
            1.0
        };
        self.jobs += c.jobs;
        self.loss.iter_mut().zip(c.loss).for_each(|(a, b)| *a += b);
    }

    /// The sum of many cells.
    pub fn sum<'a>(cells: impl Iterator<Item = &'a CellView>) -> CellView {
        let mut out = CellView::default();
        cells.for_each(|c| out.add(c));
        out
    }
}

impl Model {
    /// Share of the output of a water sector that a state loses when none of its water arrives. The water of farming is that of
    /// irrigation: only the irrigated part of the farming stops without it, rain-fed fields go on.
    pub(super) fn water_share(&self, sensitivity: &PerSector, state: usize, sector: Sector) -> f64 {
        let part = match sector {
            Sector::Agriculture => self.irrigated[state],
            _ => 1.0,
        };
        sensitivity[sector as usize] * part
    }

    /// All cells of the season of `r`.
    pub fn cells_of(&self, s: &State, r: &Report) -> Vec<CellView> {
        let total: f64 = r.cells.iter().zip(&self.weight).map(|(x, w)| x * w).sum();
        let level = r.state_value_added.iter().sum::<f64>() / total.max(1e-12);
        let mut out: Vec<CellView> = (0..self.weight.len())
            .map(|c| {
                let output = r.cells.get(c).copied().unwrap_or(1.0);
                CellView {
                    output,
                    value_added: output * self.weight[c] * level,
                    jobs: self.tables.persons[c] * (1.0 + s.jobs.get(c).unwrap_or(&0.0)),
                    loss: [0.0; CAUSES],
                }
            })
            .collect();
        for (cell, parts) in r.losses.iter().flat_map(|l| &l.cells) {
            if let Some(c) = out.get_mut(*cell) {
                c.loss = *parts;
            }
        }
        out
    }

    /// The state with most of the workplaces of every unit; `None` for a unit without any (abroad).
    pub fn unit_states(&self, units: usize) -> Vec<Option<usize>> {
        let mut best: Vec<Option<(usize, f64)>> = vec![None; units];
        for (unit, state, places) in &self.tables.units {
            if let Some(b) = best.get_mut(*unit)
                && b.is_none_or(|b| *places > b.1)
            {
                *b = Some((*state, *places));
            }
        }
        best.into_iter().map(|b| b.map(|b| b.0)).collect()
    }

    /// Share of every cell in the industrial water use of the season: output times water per output.
    pub fn water_shares(&self, cfg: &Config, st: &CountryState, s: &State, r: &Report) -> Vec<f64> {
        let start = cfg
            .gdp
            .as_ref()
            .map_or(st.start_year, |g| g.projection_start_year());
        let years = if s.active {
            f64::from(st.year() - start)
                + f64::from(st.season_of_year()) / f64::from(SEASONS_PER_YEAR)
        } else {
            0.0
        };
        let n = self.tables.products.len();
        let intensity: Vec<f64> = self
            .tables
            .products
            .iter()
            .map(|p| water::intensity(&self.rules.water, p, years.max(0.0), s.water_luck))
            .collect();
        let mut out: Vec<f64> = (0..self.water.len())
            .map(|c| self.water[c] * r.cells.get(c).unwrap_or(&1.0) * intensity[c % n])
            .collect();
        let sum: f64 = out.iter().sum();
        out.iter_mut().for_each(|x| *x /= sum.max(1e-12));
        out
    }

    /// Output that every cell loses directly in a season when one percent of the water demand of its sector is not served, million
    /// EUR: the same rule as [`Model::closed_capacity`], which is linear in the missing share. Lost deliveries and orders come on top.
    pub fn loss_per_missing_percent(&self, cfg: &Config, cells: &[CellView]) -> Vec<f64> {
        let sensitivity = cfg.sector_sensitivity();
        let n = self.tables.products.len();
        cells
            .iter()
            .enumerate()
            .map(|(c, v)| {
                let share = water_sector(&self.tables.products[c % n])
                    .map_or(0.0, |s| self.water_share(&sensitivity, c / n, s));
                0.01 * share * v.value_added * SEASON
            })
            .collect()
    }
}

/// Output that stands still in the season of a flood for every million EUR of its damage, million EUR
/// ([`Model::closed_capacity`]).
pub fn loss_per_damage(cfg: &Config) -> f64 {
    cfg.rules.flood.output_loss_per_damage * SEASON
}

#[cfg(test)]
mod tests {
    use super::super::shock::{FLOOD, SHORTAGE};
    use super::super::tests::config;
    use super::super::{Losses, model, step};
    use super::*;
    use crate::mandatory::FloodDamage;
    use crate::summary::{SeasonSummary, UnitWater};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6 * a.abs().max(b.abs()).max(1.0)
    }

    #[test]
    fn the_cells_add_up_to_the_states() {
        let cfg = config(|_| ());
        let m = model(&cfg).unwrap().clone();
        let mut st = CountryState::new(&cfg, 1);
        let mut r = step(&cfg, &mut st, &SeasonSummary::calm(8.0e6), &[], 1.0).unwrap();
        r.state_value_added = (0..3)
            .map(|k| {
                (k * 5..(k + 1) * 5)
                    .map(|c| 1e3 * r.cells[c] * m.weight[c])
                    .sum()
            })
            .collect();
        let s = st.economy2.as_deref().unwrap();
        let cells = m.cells_of(s, &r);
        for k in 0..3 {
            let sum = CellView::sum(cells[k * 5..(k + 1) * 5].iter());
            assert!(close(sum.value_added, r.state_value_added[k]));
            assert!(close(sum.jobs, r.state_jobs[k]));
        }
        // The output of a sum is the mean of its cells by their size at the trend.
        let all = CellView::sum(cells.iter());
        let mean: f64 = r.cells.iter().zip(&m.weight).map(|(x, w)| x * w).sum();
        assert!(close(all.output, mean));
        let water = m.water_shares(&cfg, &st, s, &r);
        assert!(close(water.iter().sum(), 1.0) && water.iter().all(|x| *x >= 0.0));
        // Unit 0 has more workplaces in the first state, unit 2 none at all.
        assert_eq!(m.unit_states(3), vec![Some(0), Some(2), None]);
    }

    /// The figures of the preview are those of the loss model.
    #[test]
    fn a_missing_percent_costs_what_the_loss_model_says() {
        let cfg = config(|_| ());
        let m = model(&cfg).unwrap();
        let gdp = 1e5;
        let cells: Vec<CellView> = m
            .weight
            .iter()
            .map(|w| CellView {
                output: 1.0,
                value_added: w * gdp,
                ..CellView::default()
            })
            .collect();
        let per = m.loss_per_missing_percent(&cfg, &cells);
        let summary = SeasonSummary {
            unit_supply: vec![UnitWater {
                unit: 1,
                requested_m3: [100.0; 5],
                delivered_m3: [95.0; 5],
            }],
            ..SeasonSummary::calm(8.0e6)
        };
        let scale = gdp * SEASON / m.baseline.season_value_added();
        let run = |s: &SeasonSummary, f: &[FloodDamage]| {
            let d = m.closed_capacity(&cfg, s, f, gdp);
            let loss = m.baseline.season(&mut None, &d, &m.rules.shocks);
            Losses::new(&loss, scale).unwrap()
        };
        let l = run(&summary, &[]);
        let east: f64 = per[10..15].iter().sum();
        assert!(east > 0.0 && close(l.direct_meur, 5.0 * east));
        assert!(close(l.causes()[SHORTAGE], l.direct_meur));
        let flood = FloodDamage {
            unit: 1,
            damage_meur: 200.0,
            ..FloodDamage::default()
        };
        let l = run(&SeasonSummary::calm(8.0e6), &[flood]);
        assert!(close(l.direct_meur, 200.0 * loss_per_damage(&cfg)));
        assert!(close(l.causes()[FLOOD], l.direct_meur));
    }
}
