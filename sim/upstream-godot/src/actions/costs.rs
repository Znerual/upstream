//! Drivers of the water fund's mandatory recurring costs (`upstream_game::mandatory`), taken
//! from the season's simulation and the player's network: connections to the public supply and
//! to sewers, the monitoring network, the owned research nodes, the cases of failing tap water
//! and the flood exposure of every unit.
//!
//! Scale. Persons and cases are country scale (`k = country / catchment people`, as all
//! volumes of the summary). Point stations stand for `country area / package area` stations of
//! the country; wide-area stations (radar, satellites) are national services and count once.
//! A flood of the catchment stands for a regional flood: its people are scaled by
//! `mandatory::flood_scale(k)`.
//!
//! Floods. The annual maximum daily flow of every unit follows a GEV distribution fitted
//! by regional L-moments ([`fit_annual_maxima`]) to the annual maxima of a run of the hydrology
//! (with the hourly step of the small catchments) over the first
//! `[flood] record_years` of the record (`Game::simulated_annual_maxima`): the game's own model,
//! so that its peaks and its return periods agree (the model's daily peaks at the Ybbs gauge are
//! about 0.6 to 0.7 of the observed ones). Without enough simulated years the observed record of
//! the gauge is used, transferred to the unit with the index-flood relation `Q ~ A^b` of the
//! upstream area (`[flood] area_exponent`). The season's peak is the highest simulated daily
//! outflow of the unit's reach (after reservoirs). The protection flow is that of the country's
//! base return period, raised towards the design return period by the share of the unit's
//! flood-zone people that working flood-protection projects cover (condition included).

use upstream_game::mandatory;
use upstream_game::summary::{CostDrivers, FloodFrequency, FloodSite};
use upstream_sim::observe::stations::Location;
use upstream_sim::quality::supply::NodeSeason;

use super::{Action, Campaign};
use crate::explain::normals::{Normals, Period};
use crate::game::{Game, SeasonReport};
use crate::package::Package;
use crate::water::DemandRow;
use upstream_game::state::ProjectPhase;

/// GEV distribution of the annual maximum daily flow of every unit from the package's gauge,
/// fitted by L-moments with the gauge's own shape (`None` for all units when the gauge record is
/// too short). Years with fewer than `min_days_per_year` observed days are skipped; at least
/// `min_record_years` years are needed.
pub fn flood_statistics(
    package: &Package,
    area_exponent: f64,
    min_record_years: usize,
    min_days_per_year: usize,
) -> Vec<Option<FloodFrequency>> {
    let units = package.reaches.len();
    let mut maxima: Vec<f64> = Vec::new();
    let mut year = None;
    let (mut max, mut days) = (f64::NEG_INFINITY, 0usize);
    let close = |max: f64, days: usize, maxima: &mut Vec<f64>| {
        if days >= min_days_per_year && max.is_finite() {
            maxima.push(max);
        }
    };
    for (d, q) in package.dates.iter().zip(&package.observed_m3s) {
        if year != Some(d.year) {
            close(max, days, &mut maxima);
            year = Some(d.year);
            max = f64::NEG_INFINITY;
            days = 0;
        }
        if q.is_finite() {
            max = max.max(*q);
            days += 1;
        }
    }
    close(max, days, &mut maxima);
    let fit = (maxima.len() >= min_record_years)
        .then(|| {
            let (_, _, t3) = upstream_game::summary::l_moments(&maxima)?;
            FloodFrequency::fit_l_moments(&maxima, upstream_game::summary::gev_shape_from_t3(t3))
        })
        .flatten();
    let up = package.upstream_km2();
    let outlet = up[package.outlet].max(1e-9);
    (0..units)
        .map(|u| fit.map(|g| g.scaled((up[u] / outlet).powf(area_exponent))))
        .collect()
}

/// What the flood record depends on beside the package: the hourly layer and the region tables of
/// the load (the water use of `actions.toml` shapes the warm-up state the record starts from).
fn record_model(game: &Game) -> String {
    let mut model = format!("{:?}", game.basin().subdaily);
    if !game.flood_record_tables.is_empty() {
        model.push_str(&format!(" region tables {}", game.flood_record_tables));
    }
    model
}

/// Whether the flood record of the package is shipped with it or in the user cache.
pub(super) fn flood_record_cached(
    game: &Game,
    rules: &crate::water::FloodStatRules,
    dir: &std::path::Path,
) -> bool {
    crate::flood_cache::key(dir, rules.record_years, &record_model(game))
        .and_then(|k| {
            let maxima = crate::flood_cache::load(dir, &k)?;
            let usual = crate::flood_cache::load_normals(dir, &k)?;
            let units = game.package().units();
            Normals::from_rows(&usual, units).filter(|_| maxima.len() == units)
        })
        .is_some()
}

/// The usual water of the units from the shipped file or the user cache, without simulating
/// anything (a save from before it was kept).
pub(super) fn cached_normals(
    game: &Game,
    rules: &crate::water::FloodStatRules,
    dir: &std::path::Path,
) -> Option<Normals> {
    let key = crate::flood_cache::key(dir, rules.record_years, &record_model(game))?;
    Normals::from_rows(
        &crate::flood_cache::load_normals(dir, &key)?,
        game.package().units(),
    )
}

/// Flood statistics of every unit for the game: GEV fits by regional L-moments
/// ([`fit_annual_maxima`]) of the annual maxima of a run of the hydrology alone over the first `record_years` (`Game::simulated_annual_maxima`), the gauge
/// record transferred by upstream area where the run is too short; units whose mean annual
/// maximum is below `min_flood_m3s` have none. With `cache_dir` (the package directory) the
/// simulated maxima are read from its shipped cache or the user cache and written to the user
/// cache (`flood_cache.rs`).
pub fn unit_flood_statistics(
    game: &Game,
    rules: &crate::water::FloodStatRules,
    cache_dir: Option<&std::path::Path>,
    progress: &crate::load_progress::Progress,
) -> Vec<Option<FloodFrequency>> {
    record_statistics(game, rules, Period::default(), cache_dir, progress).0
}

/// [`unit_flood_statistics`] with the usual water of the units over `period`, from the same run over
/// the record or its cache.
pub fn record_statistics(
    game: &Game,
    rules: &crate::water::FloodStatRules,
    period: Period,
    cache_dir: Option<&std::path::Path>,
    progress: &crate::load_progress::Progress,
) -> (Vec<Option<FloodFrequency>>, Normals) {
    let gauge = flood_statistics(
        game.package(),
        rules.area_exponent,
        rules.min_record_years,
        rules.min_days_per_year,
    );
    let model = record_model(game);
    let key = cache_dir.and_then(|d| crate::flood_cache::key(d, rules.record_years, &model));
    let cached = cache_dir.zip(key.as_deref()).and_then(|(d, k)| {
        let maxima = crate::flood_cache::load(d, k)?;
        let usual = crate::flood_cache::load_normals(d, k)?;
        let units = game.package().units();
        let usual = Normals::from_rows(&usual, units)?;
        (maxima.len() == units).then_some((maxima, usual))
    });
    let (maxima, usual) = match cached {
        Some(m) => {
            progress.within(1.0, || {
                "river flow of the record, from the cache of an earlier start".into()
            });
            m
        }
        None => {
            let m = game.simulated_record(rules.record_years, period, progress);
            if let (Some(d), Some(k)) = (cache_dir, key.as_deref()) {
                // The user cache (or the package, for the pipeline); a folder that cannot be
                // written simply has no cache.
                let _ = crate::flood_cache::store(d, k, &m.0);
                let _ = crate::flood_cache::store_normals(d, k, &m.1.to_rows());
            }
            m
        }
    };
    let stats = fit_annual_maxima(
        &maxima,
        rules.min_record_years,
        &game.package().upstream_km2(),
    )
    .into_iter()
    .zip(gauge)
    .map(|(s, g)| s.or(g))
    .map(|g| g.filter(|g| mean_annual_maximum(g) >= rules.min_flood_m3s))
    .collect();
    (stats, usual)
}

/// Mean annual maximum flow of a unit's distribution, m3/s.
pub fn mean_annual_maximum(g: &FloodFrequency) -> f64 {
    g.mean()
}

/// Upper bounds of the upstream area (km2) of the regions whose units share one GEV shape.
pub const SHAPE_REGION_KM2: [f64; 3] = [300.0, 3000.0, f64::INFINITY];

/// GEV distribution of every unit fitted to the simulated annual maxima (`[unit][year]`) by the
/// regional L-moment method (Hosking and Wallis 1997): the shape k comes from the mean
/// L-skewness of the units of the same size class (upstream area up to 300 km2, 300 to
/// 3000 km2, larger; [`SHAPE_REGION_KM2`]), location and scale from each unit's own first two
/// L-moments. The pooled shape gives the flashy small units the heavy tail that a fit of their
/// own short record cannot estimate; the method of moments with a Gumbel tail had given single
/// hourly floods return periods of 1e12 years. `None` for a unit with fewer than `min_years`
/// maxima or no spread.
pub fn fit_annual_maxima(
    maxima: &[Vec<f64>],
    min_years: usize,
    upstream_km2: &[f64],
) -> Vec<Option<FloodFrequency>> {
    let region = |u: usize| {
        let a = upstream_km2.get(u).copied().unwrap_or(0.0);
        SHAPE_REGION_KM2.iter().position(|&b| a <= b).unwrap_or(2)
    };
    let mut t3_sum = [0.0; 3];
    let mut count = [0usize; 3];
    for (u, m) in maxima.iter().enumerate() {
        if m.len() < min_years {
            continue;
        }
        if let Some((_, _, t3)) = upstream_game::summary::l_moments(m) {
            t3_sum[region(u)] += t3;
            count[region(u)] += 1;
        }
    }
    let shape: Vec<f64> = (0..3)
        .map(|r| {
            if count[r] > 0 {
                upstream_game::summary::gev_shape_from_t3(t3_sum[r] / count[r] as f64)
            } else {
                0.0
            }
        })
        .collect();
    maxima
        .iter()
        .enumerate()
        .map(|(u, m)| {
            (m.len() >= min_years)
                .then(|| FloodFrequency::fit_l_moments(m, shape[region(u)]))
                .flatten()
        })
        .collect()
}

impl Campaign {
    /// Annual maximum distribution of a unit's flow (`None` without a gauge record).
    pub fn flood_statistics(&self, unit: usize) -> Option<FloodFrequency> {
        self.flood_stats.get(unit).copied().flatten()
    }

    /// People of a unit (catchment scale) in the flood zone of the design return period: what a
    /// flood-protection project of the unit protects.
    pub fn flood_zone_people(&self, rows: &[DemandRow], unit: usize) -> f64 {
        let design = self.cfg.rules.flood.design_return_years;
        rows.get(unit).map_or(0.0, |r| r.population) * mandatory::exposure_share(&self.cfg, design)
    }

    /// Share (0 to 1) of the flood-zone people of every unit that working flood-protection
    /// projects cover, condition included.
    pub fn flood_protection_cover(&self, rows: &[DemandRow]) -> Vec<f64> {
        let mut covered = vec![0.0; self.units];
        for p in &self.state.projects {
            let (Some(meta), ProjectPhase::Operating) = (self.meta.get(&p.uid), &p.phase) else {
                continue;
            };
            if let (Action::FloodProtection { unit, .. }, Some(def)) =
                (&meta.action, self.cfg.project(&p.def))
            {
                covered[*unit] += p.units * def.unit_size * p.condition;
            }
        }
        covered
            .iter()
            .enumerate()
            .map(|(u, c)| {
                let zone = self.flood_zone_people(rows, u);
                if zone > 0.0 { (c / zone).min(1.0) } else { 0.0 }
            })
            .collect()
    }

    /// Protection flow of every unit, m3/s (0 without flood statistics).
    pub fn protection_m3s(&self, rows: &[DemandRow]) -> Vec<f64> {
        let base = self.cfg.country.country.flood_protection_years;
        let design = self.cfg.rules.flood.design_return_years;
        let cover = self.flood_protection_cover(rows);
        (0..self.units)
            .map(|u| {
                self.flood_statistics(u).map_or(0.0, |g| {
                    mandatory::protection_m3s(&g, base, design, cover[u])
                })
            })
            .collect()
    }

    /// Stations of the player's network by type at country scale.
    pub fn station_counts(&self, game: &Game) -> Vec<(String, f64)> {
        let area: f64 = game
            .package()
            .reaches
            .iter()
            .enumerate()
            .filter(|(u, _)| self.owners.is_own(*u))
            .map(|(_, r)| r.area_km2)
            .sum();
        let point_scale = if area > 0.0 {
            (self.cfg.country.country.area_km2 / area).max(1.0)
        } else {
            1.0
        };
        let mut out: Vec<(String, f64)> = Vec::new();
        for s in game.knowledge.network.open().filter(|s| !s.shared) {
            let wide = matches!(s.location, Location::Basin)
                || game
                    .knowledge
                    .network
                    .types
                    .get(&s.type_id)
                    .is_some_and(|t| t.wide_area);
            let n = if wide { 1.0 } else { point_scale };
            match out.iter_mut().find(|(id, _)| *id == s.type_id) {
                Some(e) => e.1 += n,
                None => out.push((s.type_id.clone(), n)),
            }
        }
        out
    }

    /// Owned knowledge nodes with their tier.
    pub fn research_nodes(game: &Game) -> Vec<(String, u32)> {
        game.knowledge
            .owned()
            .iter()
            .filter_map(|id| game.knowledge.tree.node(id).map(|n| (id.clone(), n.tier)))
            .collect()
    }

    /// Running cost of an owned or planned knowledge node, million EUR per year.
    pub fn research_running_meur_year(&self, game: &Game, id: &str) -> f64 {
        game.knowledge.tree.node(id).map_or(0.0, |n| {
            mandatory::research_node_meur_year(&self.cfg, id, n.tier)
        })
    }

    /// Cost drivers of the season. `k` is the country scale of the catchment.
    pub(super) fn cost_drivers(
        &self,
        game: &Game,
        rows: &[DemandRow],
        report: &SeasonReport,
        nodes: &[NodeSeason],
        k: f64,
    ) -> CostDrivers {
        // Foreign units (simulated, not governed) cost the player nothing.
        let connected: f64 = self
            .own_rows(rows)
            .map(|(_, r)| r.connected_population.min(r.population))
            .sum();
        let people: f64 = self.own_rows(rows).map(|(_, r)| r.population).sum();
        let sewer = game
            .landscape
            .as_ref()
            .and_then(|l| l.quality.as_ref())
            .map_or(0.0, |q| q.sewer_share_now());
        let waterborne: f64 = nodes
            .iter()
            .enumerate()
            .filter(|(u, _)| self.owners.is_own(*u))
            .map(|(_, n)| {
                let fail = f64::from(n.days_microbial_fail) / f64::from(n.days.max(1));
                (n.cases - n.cholera_cases).max(0.0) * fail
            })
            .sum();
        let mut peaks = vec![0.0f64; self.units];
        for day in &report.daily_unit_outflow_m3s {
            for (p, q) in peaks.iter_mut().zip(day) {
                *p = p.max(*q);
            }
        }
        let protection = self.protection_m3s(rows);
        let fk = mandatory::flood_scale(&self.cfg, k);
        let floods = (0..self.units)
            .filter(|&u| self.owners.is_own(u))
            .filter_map(|u| {
                let g = self.flood_statistics(u)?;
                Some(FloodSite {
                    unit: u,
                    peak_m3s: peaks[u],
                    annual_max: g,
                    protection_m3s: protection[u],
                    people: rows[u].population * fk,
                })
            })
            .collect();
        let own_works = |v: &[f64]| -> f64 {
            v.iter()
                .enumerate()
                .filter(|(u, _)| self.owners.is_own(*u))
                .map(|(_, x)| x)
                .sum::<f64>()
                * k
        };
        CostDrivers {
            works_added_m3d: own_works(&self.works_added_m3d),
            works_grown_m3d: own_works(&self.model.works_grown_m3d),
            supply_connected: connected * k,
            sewer_connected: people * sewer * k,
            stations: self.station_counts(game),
            research_nodes: Self::research_nodes(game),
            waterborne_cases: waterborne * k,
            floods,
            // Filled after the summary (`actions/hazards.rs`).
            hazards: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::tests::{campaign_with, package};

    /// Plays `seasons` seasons with flood statistics set so that the synthetic river floods
    /// (the distribution of `unit` is placed below its first-season peak), after `setup` queued the
    /// player's orders; returns the flood repair paid and the highest daily flow of `unit`.
    fn flood_run(unit: usize, seasons: usize, setup: impl Fn(&mut Campaign, &Game)) -> (f64, f64) {
        let (mut c, mut g) = campaign_with(1.0, true);
        // The same first season in every run: it measures the river.
        let first = c.advance(&mut g).unwrap().clone();
        let peak = first
            .report
            .daily_unit_outflow_m3s
            .iter()
            .map(|d| d[unit])
            .fold(0.0, f64::max);
        assert!(peak > 0.0);
        c.flood_stats[unit] = Some(FloodFrequency {
            loc: 0.3 * peak,
            scale: 0.1 * peak,
            shape: 0.0,
        });
        setup(&mut c, &g);
        let (mut repair, mut highest) = (0.0, 0.0f64);
        for _ in 0..seasons {
            let out = c.advance(&mut g).unwrap();
            repair += out.turn.budget.flood_repair;
            for d in &out.report.daily_unit_outflow_m3s {
                highest = highest.max(d[unit]);
            }
        }
        (repair, highest)
    }

    /// Same hydrology with and without levees at the outlet: the protection flow rises to the
    /// design return period and the fund repairs less.
    #[test]
    fn flood_protection_lowers_flood_repair_with_the_same_hydrology() {
        let (open, q_open) = flood_run(3, 12, |_, _| {});
        let (levees, q_levees) = flood_run(3, 12, |c, g| {
            let a = Action::FloodProtection {
                unit: 3,
                persons: 0.0,
            };
            let q = c.quote(g, &a).unwrap();
            assert!(q.capex_meur > 0.0 && q.effect.contains("100-year"), "{q:?}");
            c.plan(g, a).unwrap();
        });
        assert!(
            (q_open - q_levees).abs() < 1e-9,
            "levees do not change the river"
        );
        assert!(open > 0.0, "the synthetic river must flood");
        assert!(levees < open, "{levees} vs {open}");
    }

    /// Same weather with and without a reservoir on the headwater: the reservoir catches the
    /// peaks of its unit and the fund repairs less.
    #[test]
    fn reservoir_lowers_peaks_and_flood_repair() {
        let (open, q_open) = flood_run(0, 12, |_, _| {});
        let (dam, q_dam) = flood_run(0, 12, |c, g| {
            c.plan(
                g,
                Action::Reservoir {
                    unit: 0,
                    capacity_m3: 2.0e6,
                },
            )
            .unwrap();
        });
        assert!(open > 0.0, "the synthetic river must flood");
        assert!(q_dam < q_open, "{q_dam} vs {q_open}");
        assert!(dam < open, "{dam} vs {open}");
    }

    #[test]
    fn flood_statistics_follow_the_gauge_and_scale_with_area() {
        let mut p = package(8);
        // One peak per year, growing from year to year.
        for (i, d) in p.dates.clone().iter().enumerate() {
            if d.month == 6 && d.day == 1 {
                p.observed_m3s[i] = 10.0 + 3.0 * f64::from(d.year - 2000);
            }
        }
        let stats = flood_statistics(&p, 0.75, 5, 300);
        let outlet = stats[p.outlet].expect("the test package has a gauge record");
        let up = p.upstream_km2();
        for (u, s) in stats.iter().enumerate() {
            let s = s.unwrap();
            let f = (up[u] / up[p.outlet]).powf(0.75);
            assert!((s.loc - outlet.loc * f).abs() < 1e-9);
            assert!((s.scale - outlet.scale * f).abs() < 1e-9);
        }
        // Too short a record gives no statistics.
        assert!(
            flood_statistics(&p, 0.75, 50, 300)
                .iter()
                .all(Option::is_none)
        );
    }
}
