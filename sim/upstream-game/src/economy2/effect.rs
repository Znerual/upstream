//! The difference between the GDP of two runs of the same season by the path it took (`docs/research/work-economy.md`).
//!
//! The GDP of the game is a product, `GDP = series x capital x aftermath x (1 - loss) x rest` (`economy.rs`, `links.rs`,
//! [`super::apply`]). The difference of two products is split without a remainder by the logarithmic mean (LMDI-I; Ang 2005, Energy Policy
//! 33(7), 867-871, additive form): the part of a factor `f` is `L(G1, G0) ln(f1 / f0)` with `L(a, b) = (a - b) / (ln a - ln b)`.

use crate::data::Config;
use crate::state::CountryState;

use super::{Report, replaces_gaps};

/// Factors of the GDP of a season just played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Factors {
    /// GDP, million EUR a year.
    pub gdp: f64,
    /// Public water capital (`economy::step_water_capital`).
    pub capital: f64,
    /// Capital destroyed by floods and the scar of shortages (`links::potential_factor`).
    pub aftermath: f64,
    /// Output left after the losses of the season: missing water, floods, outages, closed lines, and their supply chains.
    pub season: f64,
}

/// A difference of the GDP, million EUR a year, and its parts, which add up to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Parts {
    pub total: f64,
    pub capital: f64,
    pub aftermath: f64,
    pub season: f64,
    /// Everything else: population, firms that fail, sanctions.
    pub other: f64,
}

impl Factors {
    /// `st` after the season and its report.
    pub fn of(cfg: &Config, st: &CountryState, report: &Report) -> Self {
        Self {
            gdp: st.gdp_meur_year,
            capital: st.economy.public_capital_factor,
            aftermath: st.links.potential_factor,
            season: if replaces_gaps(cfg, st) {
                1.0 - report.shock_loss
            } else {
                1.0
            },
        }
    }

    /// What `with` has more than `self`, by path. Exactly zero when nothing differs.
    pub fn parts(&self, with: &Self) -> Parts {
        let total = with.gdp - self.gdp;
        let ratio = (with.gdp / self.gdp).ln();
        let mean = if ratio == 0.0 {
            self.gdp
        } else {
            total / ratio
        };
        let part = |a: f64, b: f64| if a == b { 0.0 } else { mean * (b / a).ln() };
        let capital = part(self.capital, with.capital);
        let aftermath = part(self.aftermath, with.aftermath);
        let season = part(self.season, with.season);
        Parts {
            total,
            capital,
            aftermath,
            season,
            other: total - capital - aftermath - season,
        }
    }
}

impl Parts {
    /// Mean over seasons; zero without any.
    pub fn mean(list: &[Self]) -> Self {
        let n = list.len().max(1) as f64;
        let of = |f: fn(&Self) -> f64| list.iter().map(f).sum::<f64>() / n;
        Self {
            total: of(|p| p.total),
            capital: of(|p| p.capital),
            aftermath: of(|p| p.aftermath),
            season: of(|p| p.season),
            other: of(|p| p.other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Factors = Factors {
        gdp: 400_000.0,
        capital: 1.004,
        aftermath: 0.998,
        season: 0.999,
    };

    #[test]
    fn equal_runs_have_no_parts() {
        assert_eq!(A.parts(&A), Parts::default());
    }

    #[test]
    fn the_parts_are_the_factors_and_add_up() {
        let (capital, aftermath, season, rest) = (1.0002, 1.0005, 1.0001, 0.9999);
        let b = Factors {
            gdp: A.gdp * capital * aftermath * season * rest,
            capital: A.capital * capital,
            aftermath: A.aftermath * aftermath,
            season: A.season * season,
        };
        let p = A.parts(&b);
        let sum = p.capital + p.aftermath + p.season + p.other;
        assert!((sum - p.total).abs() < 1e-9, "{p:?}");
        // Small changes: the part of a factor is its share of the GDP.
        for (part, f) in [
            (p.capital, capital),
            (p.aftermath, aftermath),
            (p.season, season),
            (p.other, rest),
        ] {
            assert!((part / (A.gdp * (f - 1.0)) - 1.0).abs() < 1e-3, "{p:?}");
        }
    }
}
