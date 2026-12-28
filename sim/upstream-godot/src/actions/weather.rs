//! The weather of the season for the links of the society layer (`crate::weather_links`,
//! `upstream_game::links`): the heat response of the household demand ordered before the season,
//! the degree days of the electricity demand measured after it.

use std::sync::Arc;

use super::Campaign;
use crate::game::{Game, SeasonReport};
use crate::weather_links::{HeatOrder, WeatherNormals};

/// Normal period when the rules have no `[water_weather]` (WMO standard normal).
const NORMAL_YEARS: (i32, i32) = (1991, 2020);

impl Campaign {
    /// The normals of the package's record, built once when the campaign is made, before a loaded
    /// save writes the sandbox offsets into the record days (so a loaded game goes on as the one
    /// that was saved): the days up to the end of the record, the units weighted by their
    /// household demand at the start.
    pub(super) fn weather_normals(&mut self, game: &Game) -> Arc<WeatherNormals> {
        if let Some(n) = &self.weather_normals {
            return n.clone();
        }
        let p = game.package();
        let record_days = game.climate.as_ref().map_or(p.dates.len(), |c| {
            let end = c.record_end();
            p.dates.iter().take_while(|d| **d <= end).count()
        });
        let weights: Vec<f64> = self
            .start_demand
            .iter()
            .map(|r| r.household_public + r.household_self)
            .collect();
        let (first, last) = self
            .cfg
            .rules
            .water_weather
            .as_ref()
            .map_or(NORMAL_YEARS, |r| (r.normal_first_year, r.normal_last_year));
        let n = WeatherNormals::new(p, record_days, &weights, first, last).with_home(
            p,
            |u| self.owners.is_own(u),
            (first, last),
        );
        let n = Arc::new(n);
        self.weather_normals = Some(n.clone());
        n
    }

    /// Orders the heat response of the household demand for the coming season (off without
    /// `[water_weather]` in the rules).
    pub(super) fn order_heat(&mut self, game: &mut Game) {
        let Some(rules) = self.cfg.rules.water_weather.clone() else {
            game.household_heat = None;
            return;
        };
        let normals = self.weather_normals(game);
        game.household_heat = Some(HeatOrder { normals, rules });
    }

    /// Writes the degree days of the season just played against their reference into the energy
    /// summary.
    pub(super) fn degree_days(
        &mut self,
        game: &Game,
        report: &SeasonReport,
        energy: &mut upstream_game::energy::EnergySummary,
    ) {
        let normals = self.weather_normals(game);
        let p = game.package();
        let from = p.dates.partition_point(|d| *d < report.start);
        let a = normals.season(p, from, from + report.days);
        energy.hdd_anomaly = a.hdd;
        energy.cdd_anomaly = a.cdd;
        energy.hdd_normal_year = normals.hdd_year;
        energy.cdd_normal_year = normals.cdd_year;
        if let Some(tables) = &self.cfg.energy {
            energy.heat_pump_gwh = self.state.energy.heat_pump_gwh(tables, report.year);
            let home = normals.home();
            let at_home = home.season(p, from, from + report.days);
            energy.cdd_season = at_home.cdd_sum;
            energy.cdd_home_anomaly = at_home.cdd;
            let record = |y| home.record_cdd(p, y);
            energy.cooling_climate =
                (self.state.energy).cooling_climate(tables, report.year, record);
        }
    }

    /// Writes the hourly wind and solar generation and the daily hydropower of the season into the
    /// energy summary (only with the hourly electricity balance).
    pub(super) fn power_hours(
        &mut self,
        game: &Game,
        report: &SeasonReport,
        energy: &mut upstream_game::energy::EnergySummary,
    ) {
        if self.power.is_none() {
            return;
        }
        let normals = self.weather_normals(game);
        let (Some(power), Some(hydro), Some(tables)) = (&self.power, &self.hydro, &self.cfg.energy)
        else {
            return;
        };
        let p = game.package();
        let from = p.dates.partition_point(|d| *d < report.start);
        let days = (from, from + report.days);
        match power.season(tables, p, &normals, days, &hydro.daily, &self.parks()) {
            Ok(hours) => energy.hours = Some(hours),
            Err(e) => eprintln!("energy: {e}; the season keeps the seasonal balance"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{WATER_USE, demand, package, regions};
    use super::*;
    use crate::water::ActionParams;
    use upstream_game::Config;
    use upstream_sim::water_use::allocate::Sector;

    fn campaign(heat: bool) -> (Campaign, Game) {
        let mut cfg = Config::load(&regions().join("common"), &regions().join("austria")).unwrap();
        if !heat {
            cfg.rules.water_weather = None;
        }
        let params =
            ActionParams::from_toml(include_str!("../../../../regions/common/actions.toml"))
                .unwrap();
        let centroids = vec![(0.0, 0.0), (6.0, 0.0), (0.0, 8.0), (3.0, 4.0)];
        Campaign::new(
            package(8),
            cfg,
            params,
            demand(1.0),
            WATER_USE,
            centroids,
            11,
        )
        .unwrap()
    }

    /// Every season gets the heat factor of its own weather on the household demand: the
    /// requested household water against the run without the link is that factor, the other
    /// sectors are unchanged; the degree days of the record seasons are zero against the record.
    #[test]
    fn the_household_demand_answers_the_seasons_temperature() {
        let (mut a, mut ga) = campaign(true);
        let (mut b, mut gb) = campaign(false);
        let h = Sector::Household as usize;
        let i = Sector::Industry as usize;
        let mut moved = 0;
        for _ in 0..8 {
            let oa = a.advance(&mut ga).unwrap().clone();
            let ob = b.advance(&mut gb).unwrap().clone();
            let heat = ga.last_heat.expect("ordered");
            assert!(gb.last_heat.is_none());
            let rules = a.cfg.rules.water_weather.as_ref().unwrap();
            let k = oa.season.index();
            assert!(
                (heat.factor - upstream_game::links::heat_factor_with(rules, k, heat.anomaly_k))
                    .abs()
                    < 1e-12
            );
            let ratio = oa.summary.requested_m3[h] / ob.summary.requested_m3[h];
            assert!(
                (ratio - heat.factor).abs() < 1e-6,
                "{ratio} {}",
                heat.factor
            );
            assert!((oa.summary.requested_m3[i] / ob.summary.requested_m3[i] - 1.0).abs() < 1e-9);
            assert_eq!(oa.summary.energy.hdd_anomaly, 0.0);
            if (heat.factor - 1.0).abs() > 1e-4 {
                moved += 1;
            }
        }
        assert!(moved >= 2, "{moved}");
    }
}
