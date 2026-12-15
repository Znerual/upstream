//! Land levers of roadmap item 21 in the game (`docs/modules/land-levers.md`): riparian buffer
//! strips (build action `buffer_strip`), the drained share of the farmland with the drainage ban
//! (law `drainage_ban`), and the peat soils whose rewetting is the wetland restoration of the
//! wetland tool. Every season before the simulation [`Campaign::apply_land_levers`] puts their
//! effects into the basin: the sediment trapping of the strips, the nutrient retention, drained
//! leaching and peat nitrate of the quality chain, the shading of the reaches and the drained
//! share of the land columns.

use upstream_sim::land_levers::PeatUnit;

use super::{Campaign, flood_land::UnitWorks};
use crate::game::Game;

/// Seasons per year.
const SEASON_YEARS: f64 = 0.25;

/// Per unit: the levers in force this season.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UnitLevers {
    /// Share of the field banks with a strip.
    pub buffered: f64,
    /// Retention of the strips: sediment, nitrogen, phosphorus (shares of the field delivery).
    pub retention: [f64; 3],
    /// Cooling of the reach's equilibrium temperature by the shade of the strips, K.
    pub shade_k: f64,
    /// Drained share of the farmland.
    pub drained: f64,
    /// Peat soils: drained under grassland and cropland, rewetted, ha.
    pub peat: PeatUnit,
    /// Emissions of the peat soils, t CO2e a year, and their nitrate, kg N a year.
    pub peat_t_co2e: f64,
    pub peat_n_kg: f64,
    /// Change of the peat emissions by the player's wetland orders against the land of the
    /// start, t CO2e a year (negative: rewetted; positive: mapped wetland on peat drained).
    pub peat_change_t_co2e: f64,
}

impl Campaign {
    /// Area of riparian strips of a unit at the lever width, ha: both banks of the field reaches
    /// of its streams (`sediment` factors of the package; 0 without them).
    pub fn strip_ha(&self, game: &Game, unit: usize) -> f64 {
        let Some(f) = game
            .basin()
            .sediment
            .as_ref()
            .and_then(|s| s.units.get(unit))
        else {
            return 0.0;
        };
        f.stream_km * 1000.0 * 2.0 * f.field_bank_share * self.scape.levers.buffer_width_m / 1.0e4
    }

    /// Peat soils of a unit, ha (`None` without the peat table).
    pub fn peat_ha(&self, game: &Game, unit: usize) -> Option<f64> {
        let share = game.landscape.as_ref()?.wetland_peat(unit)?;
        Some(share * game.package().reaches[unit].area_km2 * 100.0)
    }

    /// The peat of a unit now and the change of its emissions by the player's orders, t CO2e a
    /// year: against the land of the start, where the drained peat stays drained and the mapped
    /// wetland on peat stays wet (emitting like rewetted peat, the IPCC factor of wet nutrient-rich
    /// organic soils).
    fn peat_state(&self, game: &Game, unit: usize) -> (PeatUnit, f64) {
        self.peat_state_at(game, unit, game.basin().wetland_share(unit))
    }

    /// [`Campaign::peat_state`] with the unit's wetland at `wetland_share`.
    fn peat_state_at(&self, game: &Game, unit: usize, wetland_share: f64) -> (PeatUnit, f64) {
        let (Some(peat_ha), Some(ls)) = (self.peat_ha(game, unit), game.landscape.as_ref()) else {
            return (PeatUnit::default(), 0.0);
        };
        let area_ha = game.package().reaches[unit].area_km2 * 100.0;
        let start = ls.wetland_start(unit) * area_ha;
        let now = wetland_share * area_ha;
        // Peat outside the mapped wetland counts as drained where it lies under farmland (the
        // farmland share of the unit); under forest and other land it is taken as undrained.
        let (crop, farm) = game.basin().landcover.as_ref().map_or((0.0, 1.0), |c| {
            let (cr, gr) = (c.group_share(unit, "crop"), c.group_share(unit, "grass"));
            (if cr + gr > 0.0 { cr / (cr + gr) } else { 0.0 }, cr + gr)
        });
        let drained_start = (peat_ha - start).max(0.0) * farm.clamp(0.0, 1.0);
        let restored = (now - start).max(0.0);
        // Mapped wetland on peat the player drained (the wetland of the start overlaps the peat
        // up to the smaller of the two).
        let lost = (start - now).max(0.0).min(start.min(peat_ha));
        let unit_now = PeatUnit::rewet(drained_start + lost, crop, restored);
        let f = &self.scape.levers.peat;
        let reference = PeatUnit::rewet(drained_start, crop, 0.0).emissions_t_co2e(f)
            + lost * f.rewetted_t_co2e;
        (unit_now, unit_now.emissions_t_co2e(f) - reference)
    }

    /// The levers of every unit for the working projects `works` and the drained shares now.
    pub fn unit_levers(&self, game: &Game, works: &[UnitWorks]) -> Vec<UnitLevers> {
        let p = &self.scape.levers;
        (0..self.units)
            .map(|u| {
                let buffered = works.get(u).map_or(0.0, |w| w.buffer).clamp(0.0, 1.0);
                let (s, n, ph) = p.buffer_retention(buffered);
                let bank = game
                    .basin()
                    .sediment
                    .as_ref()
                    .and_then(|x| x.units.get(u))
                    .map_or(0.0, |f| f.field_bank_share);
                let (peat, peat_change) = self.peat_state(game, u);
                UnitLevers {
                    buffered,
                    retention: [s, n, ph],
                    shade_k: p.shade_cooling_k * buffered * bank,
                    drained: self.drained.get(u).copied().unwrap_or(0.0),
                    peat_t_co2e: peat.emissions_t_co2e(&p.peat),
                    peat_n_kg: peat.nitrogen_kg(&p.peat),
                    peat_change_t_co2e: peat_change,
                    peat,
                }
            })
            .collect()
    }

    /// Farmland share of a unit's land (crop and grass of the land cover; 0 without it).
    fn farm_share(game: &Game, unit: usize) -> f64 {
        game.basin().landcover.as_ref().map_or(0.0, |c| {
            c.group_share(unit, "crop") + c.group_share(unit, "grass")
        })
    }

    /// Target drained share of the farmland of every unit: the path of the year, times the
    /// drainage ban in the player's units.
    fn drainage_targets(&self, game: &Game, multiplier: f64) -> Vec<f64> {
        let year = f64::from(self.game_year(game)) + 0.5;
        let base = self.scape.rules.drainage.at(year);
        (0..self.units)
            .map(|u| {
                if self.owners.is_own(u) {
                    base * multiplier
                } else {
                    base
                }
            })
            .collect()
    }

    /// Start of the campaign: the drained share of the path.
    pub(super) fn init_land_levers(&mut self, game: &mut Game) {
        let targets = self.drainage_targets(game, 1.0);
        self.drained = targets;
        let works = self.works(None);
        self.apply_land_levers(game, &works);
    }

    /// Restarts the drained shares from the rules (tests that change the drainage path).
    #[cfg(test)]
    pub(super) fn init_land_levers_for_tests(&mut self, game: &Game) {
        self.drained = self.drainage_targets(game, 1.0);
    }

    /// Every season before the simulation: the drained share one season towards its target
    /// (build-up or failure over the service life), then all levers into the basin.
    pub(super) fn step_land_levers(&mut self, game: &mut Game, works: &[UnitWorks]) {
        let targets = self.drainage_targets(game, self.inputs.drainage_multiplier);
        let rules = &self.scape.rules.drainage;
        if self.drained.len() != self.units {
            self.drained = targets.clone();
        }
        for (d, t) in self.drained.iter_mut().zip(&targets) {
            let tau = if *t > *d {
                rules.build_up_years
            } else {
                rules.lifetime_years
            };
            *d += (t - *d) * (1.0 - (-SEASON_YEARS / tau.max(1e-3)).exp());
        }
        self.apply_land_levers(game, works);
    }

    /// Puts the levers of `works` and the drained shares into the basin and the quality chain,
    /// and records the peat emissions of the season.
    pub(super) fn apply_land_levers(&mut self, game: &mut Game, works: &[UnitWorks]) {
        let levers = self.unit_levers(game, works);
        let capture = self.scape.levers.drain_capture;
        let farm: Vec<f64> = (0..self.units).map(|u| Self::farm_share(game, u)).collect();
        let quality: Vec<[f64; 4]> = levers
            .iter()
            .map(|l| {
                [
                    l.retention[1],
                    l.retention[2],
                    l.drained * capture,
                    l.peat_n_kg,
                ]
            })
            .collect();
        let date = game.current_date();
        if let Some(q) = game.landscape.as_mut().and_then(|l| l.quality.as_mut()) {
            q.set_land_levers(&quality);
        }
        if let (Some(ls), Some(d)) = (game.landscape.as_mut(), date)
            && ls.has_peat()
        {
            let year = f64::from(d.year) + f64::from(d.day_of_year()) / 365.25;
            ls.peat_history
                .push((year, levers.iter().map(|l| l.peat_t_co2e).collect()));
        }
        let basin = game.basin_mut();
        if let Some(s) = basin.sediment.as_mut() {
            s.buffer_trap = levers.iter().map(|l| l.retention[0]).collect();
        }
        if let Some(q) = basin.quality.as_mut() {
            q.shade_k = levers.iter().map(|l| l.shade_k).collect();
        }
        basin.drainage = levers
            .iter()
            .zip(&farm)
            .map(|(l, f)| l.drained * f)
            .collect();
        basin.drain_capture = capture;
        self.levers_now = levers;
    }

    /// The levers of a unit in force (for the inspector), if any.
    pub fn levers_of(&self, unit: usize) -> Option<&UnitLevers> {
        self.levers_now.get(unit)
    }

    /// Sentence for a wetland order on peat soils: restoring wetland on drained peat rewets it, with
    /// the change of its emissions and nitrate (empty where the unit has no drained peat).
    pub fn peat_note(&self, game: &Game, unit: usize, share: f64) -> String {
        let (now, now_change) = self.peat_state(game, unit);
        let (after, after_change) = self.peat_state_at(game, unit, share);
        let drained = now.drained_grassland_ha + now.drained_cropland_ha;
        let drained_after = after.drained_grassland_ha + after.drained_cropland_ha;
        if drained + now.rewetted_ha < 1.0 && drained_after + after.rewetted_ha < 1.0 {
            return String::new();
        }
        let f = &self.scape.levers.peat;
        let d_co2 = after_change - now_change;
        let d_n = after.nitrogen_kg(f) - now.nitrogen_kg(f);
        if d_co2.abs() < 1.0 {
            return format!(
                " The unit has {drained:.0} ha of drained peat soil; this order does not change how much of it is wet."
            );
        }
        format!(
            " On peat soil: {:.0} ha of the unit's peat are then drained and {:.0} ha rewetted, which changes the emissions of the peat by {d_co2:+.0} t CO2 equivalent a year (IPCC 2013 Wetlands Supplement; they count in the country's emissions) and its nitrate by {d_n:+.0} kg N a year.",
            drained_after, after.rewetted_ha
        )
    }

    /// Whether the drainage ban in force refuses wetland drainage orders.
    pub fn drainage_ban_refuses(&self) -> bool {
        1.0 - self.inputs.drainage_multiplier
            >= self.scape.rules.drainage.ban_refuses_wetland_drainage_from
    }

    /// Change of the country's emissions by the player's wetland orders on peat soils, t CO2e a
    /// year (the climate layer adds it to the country's path, `ClimateGame::set_land_change_mt`).
    pub fn peat_change_t(&self) -> f64 {
        self.levers_now
            .iter()
            .enumerate()
            .filter(|(u, _)| self.owners.is_own(*u))
            .map(|(_, l)| l.peat_change_t_co2e)
            .sum()
    }

    /// National emissions of the peat soils of the player's units, t CO2e a year.
    pub fn peat_emissions_t(&self) -> f64 {
        self.levers_now
            .iter()
            .enumerate()
            .filter(|(u, _)| self.owners.is_own(*u))
            .map(|(_, l)| l.peat_t_co2e)
            .sum()
    }
}
