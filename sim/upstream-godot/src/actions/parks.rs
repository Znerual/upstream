//! Wind and solar parks of the player: where they may stand, what a site is expected to give, and
//! the parks that run (`crate::power_parks`, `docs/modules/hydropower.md`).

use upstream_game::state::ProjectPhase;

use super::{Action, Campaign};
use crate::game::{Game, PlantFact};
use crate::power_parks::{Park, ParkKind};

impl Campaign {
    /// Whether the game offers wind and solar parks: the hourly electricity balance runs.
    pub fn parks_available(&self) -> bool {
        self.power.is_some()
    }

    /// The parks in operation.
    pub fn parks(&self) -> Vec<Park> {
        self.standing_parks()
            .filter(|(_, running)| *running)
            .map(|(p, _)| p)
            .collect()
    }

    /// Every park of the project list and whether it runs.
    fn standing_parks(&self) -> impl Iterator<Item = (Park, bool)> + '_ {
        self.state.projects.iter().filter_map(|p| {
            let Action::PowerPark {
                unit,
                kind,
                capacity_mw,
            } = self.meta.get(&p.uid)?.action
            else {
                return None;
            };
            let running = p.phase == ProjectPhase::Operating;
            let mw = capacity_mw * if running { p.condition } else { 1.0 };
            Some((Park { unit, kind, mw }, running))
        })
    }

    /// Greatest capacity of the parks of `kind` in `unit`, MW, before what stands there.
    pub(super) fn park_room_mw(&self, game: &Game, unit: usize, kind: ParkKind) -> Option<f64> {
        let l = self.power.as_ref()?.parks.of(kind);
        let open_km2 = if game.basin().landcover.is_some() {
            self.farmland_ha(game, unit) / 100.0
        } else {
            game.package().reaches[unit].area_km2
        };
        Some(l.density_mw_km2 * l.area_share * open_km2)
    }

    /// Placement and expected generation of a park.
    pub(super) fn quote_park(
        &self,
        game: &Game,
        (unit, kind, capacity_mw): (usize, ParkKind, f64),
        committed: &[Action],
        warnings: &mut Vec<String>,
    ) -> Result<String, String> {
        let first = self
            .cfg
            .energy
            .as_ref()
            .and_then(|e| e.hourly.as_ref())
            .map(|h| h.first_year() as i32);
        let (Some(power), Some(first)) = (&self.power, first) else {
            return Err("this game has no hourly electricity balance".into());
        };
        if self.game_year(game) < first {
            return Err(format!(
                "wind and solar parks can be ordered from {first} on"
            ));
        }
        let l = power.parks.of(kind);
        if !(l.min_mw..=l.max_mw).contains(&capacity_mw) {
            return Err(format!(
                "capacity must be between {:.0} and {:.0} MW",
                l.min_mw, l.max_mw
            ));
        }
        let elevation = game
            .package()
            .geometry
            .get(unit)
            .map_or(0.0, |g| g.mean_elevation_m);
        if elevation > l.max_elevation_m {
            return Err(format!(
                "the unit lies at {elevation:.0} m on average; parks stand below {:.0} m",
                l.max_elevation_m
            ));
        }
        let hours = power
            .full_load_hours(unit)
            .ok_or("no wind and sun data for this unit")?;
        let hours = match kind {
            ParkKind::Wind => hours.0,
            ParkKind::Solar => hours.1,
        };
        let country = power.fleet_mw(f64::from(self.game_year(game)), unit, kind);
        let own: f64 = committed
            .iter()
            .filter_map(|a| match a {
                Action::PowerPark {
                    unit: u,
                    kind: k,
                    capacity_mw,
                } if *u == unit && *k == kind => Some(capacity_mw),
                _ => None,
            })
            .sum();
        let limit = self.park_room_mw(game, unit, kind).unwrap_or(0.0);
        let room = (limit - country - own).max(0.0);
        if capacity_mw > room + 1e-9 {
            return Err(format!(
                "the open land of this unit has room for {limit:.0} MW; {:.0} MW stand or are ordered there",
                country + own
            ));
        }
        warnings.push(format!(
            "room for {:.0} MW more in this unit",
            room - capacity_mw
        ));
        let gwh = capacity_mw * hours / 1000.0;
        Ok(match kind {
            ParkKind::Wind => format!(
                "A wind park of {capacity_mw:.0} MW: about {gwh:.0} GWh in an average year at this site ({hours:.0} full-load hours), most of it in the winter half-year; its power is sold, half of the sales go to the fund"
            ),
            ParkKind::Solar => format!(
                "A solar park of {capacity_mw:.0} MW: about {gwh:.0} GWh in an average year at this site ({hours:.0} full-load hours), most of it around noon in the summer half-year; its power is sold, half of the sales go to the fund"
            ),
        })
    }

    /// The parks as the Hydropower view shows them.
    pub(super) fn park_facts(&self) -> Vec<PlantFact> {
        let Some(power) = &self.power else {
            return Vec::new();
        };
        self.standing_parks()
            .map(|(p, running)| {
                let hours = power.full_load_hours(p.unit);
                let hours = hours.map_or(0.0, |(wind, sun)| match p.kind {
                    ParkKind::Wind => wind,
                    ParkKind::Solar => sun,
                });
                PlantFact {
                    name: p.kind.name().into(),
                    kind: p.kind.id().into(),
                    unit: p.unit,
                    operating: running,
                    player: true,
                    capacity_mw: p.mw,
                    year_gwh: p.mw * hours / 1000.0,
                    ..PlantFact::default()
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use upstream_game::modes::RunSetup;
    use upstream_game::state::GameStatus;

    use super::*;
    use crate::load_progress::Progress;

    fn park(unit: usize, kind: ParkKind, capacity_mw: f64) -> Action {
        Action::PowerPark {
            unit,
            kind,
            capacity_mw,
        }
    }

    /// Without the hourly balance the game offers no parks.
    #[test]
    fn no_parks_without_the_hourly_balance() {
        let (c, g) = crate::actions::tests::campaign();
        assert!(!c.parks_available());
        assert!(c.park_facts().is_empty());
        let e = c.quote(&g, &park(0, ParkKind::Wind, 10.0)).unwrap_err();
        assert!(e.contains("hourly electricity balance"), "{e}");
    }

    /// Orders a wind and a solar park at the best sites of a country package with `energy/` and
    /// plays until they run: the generation of a year is close to the quote, enters the mix, displaces
    /// thermal plants and imports and earns sales. `UPSTREAM_DATA` is the package,
    /// `UPSTREAM_REGIONS` a copy of `regions/` with the balance enabled:
    /// `cargo test --release -p upstream-godot real_parks -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a country package with energy tables"]
    fn real_parks_generate_what_the_quote_promises() {
        let path = |k: &str| PathBuf::from(std::env::var(k).expect(k));
        let setup = RunSetup {
            start_year: Some(2015),
            end_year: 2040,
            ..RunSetup::default()
        };
        let (mut c, mut g) = Campaign::load_run(
            Path::new(&path("UPSTREAM_DATA")),
            &path("UPSTREAM_REGIONS"),
            "austria",
            1,
            &setup,
            &Progress::none(),
        )
        .unwrap();
        assert!(c.parks_available());
        c.advance(&mut g).unwrap();
        let power = c.power.as_ref().unwrap();
        let mut spread = Vec::new();
        let mut best = [(0usize, 0.0f64); 2];
        for u in 0..c.units() {
            let Some((wind, sun)) = power.full_load_hours(u) else {
                continue;
            };
            spread.push((wind, sun));
            for (k, kind, h) in [(0, ParkKind::Wind, wind), (1, ParkKind::Solar, sun)] {
                if h > best[k].1 && c.quote(&g, &park(u, kind, 100.0)).is_ok() {
                    best[k] = (u, h);
                }
            }
        }
        let quantiles = |mut v: Vec<f64>| {
            v.sort_by(f64::total_cmp);
            [0.05, 0.5, 0.95].map(|q| v[(q * (v.len() - 1) as f64) as usize].round())
        };
        println!(
            "full-load hours 5/50/95 %: wind {:?}, solar {:?}; best sites {best:?}",
            quantiles(spread.iter().map(|s| s.0).collect()),
            quantiles(spread.iter().map(|s| s.1).collect())
        );
        for (k, kind) in [(0, ParkKind::Wind), (1, ParkKind::Solar)] {
            let order = park(best[k].0, kind, 100.0);
            let q = c.quote(&g, &order).unwrap();
            println!(
                "{} | {:.0} MEUR, {} seasons, {:?}",
                q.effect, q.capex_meur, q.build_seasons, q.warnings
            );
            c.plan(&g, order).unwrap();
        }
        let tables = c.cfg.energy.as_ref().unwrap().hourly.as_ref().unwrap();
        let loss = tables.country.pumping_loss_share.value;
        let mut year = (0.0, 0.0, 0.0);
        let mut full = 0;
        while full < 4 {
            c.advance(&mut g).unwrap();
            c.state.status = GameStatus::Running;
            let m = c.state.energy.last().cloned().unwrap();
            let h = m.hourly.clone().unwrap();
            let supply = m.hydro_gwh
                + m.wind_solar_gwh
                + m.biomass_gwh
                + m.thermal_gwh
                + m.net_imports_gwh
                + h.other_gwh
                + h.unserved_gwh
                - h.curtailed_gwh;
            // The consumption holds the losses of the country's pumped storage; the balance computes them.
            let load = m.demand_gwh * (1.0 - loss) + m.pumped_loss_gwh;
            assert!(
                (supply / load - 1.0).abs() < 0.003,
                "{supply} GWh for {load}"
            );
            if h.park_wind_gwh > 0.0 {
                full += 1;
                year.0 += h.park_wind_gwh;
                year.1 += h.park_pv_gwh;
                year.2 += m.sales_meur;
                assert!(
                    m.power_mt < m.power_base_mt,
                    "the parks displace thermal plants"
                );
                println!(
                    "{} {}: wind {:.1} GWh, solar {:.1} GWh, sales {:.2} MEUR, price ratio {:.2}, power {:.3} against {:.3} Mt",
                    m.year,
                    m.season_in_year,
                    h.park_wind_gwh,
                    h.park_pv_gwh,
                    m.sales_meur,
                    h.park_price_ratio,
                    m.power_mt,
                    m.power_base_mt
                );
            }
            assert!(m.year < 2030, "the parks never ran");
        }
        for (got, (_, hours)) in [year.0, year.1].into_iter().zip(best) {
            let want = 100.0 * hours / 1000.0;
            assert!(
                (got / want - 1.0).abs() < 0.25,
                "{got} GWh, expected {want}"
            );
        }
        assert!(year.2 > 0.0);
        assert_eq!(c.park_facts().len(), 2);
    }
}
