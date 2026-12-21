//! Zoning laws in the season loop (`docs/modules/zoning.md`): the building ban in flood zones
//! and the groundwater protection zones around the public intakes (laws `flood_zone_ban` and
//! `groundwater_protection`, `upstream_game::zoning`).
//!
//! **Flood zones.** The people of a unit follow the demand tables (the census); the record puts
//! the share `s(T)` of them in the flood zone of the return period `T` (the flood maps of the
//! package, else the national shares of the power law), in every year. A ban on the zone of `T_b`
//! keeps the share `c` (its compliance) of the zone's part of the growth out of it from the
//! season it is in force: `kept += c s(T_b) g` with the growth `g` of the record people of the
//! season. The kept growth builds elsewhere in the unit, outside the zone, in proportion to the
//! people there; in a unit with more than `room_share` of its people in the zone the share
//! `(s(T_b) - room) / (1 - room)` of it moves to the neighbouring units on the river network (by
//! their people), whose zones it does not enter. When the record people of a unit fall, the
//! kept people fall in proportion. The people in the zone of a flood of return period `T` are then
//!
//! - `T <= T_b`: `s(T) X - kept s(T) / s(T_b)` (the zone of `T` lies inside the banned zone);
//! - `T > T_b`: `s(T) X - kept + (kept - left) (s(T) - s(T_b)) / (1 - s(T_b))` (the kept growth
//!   that stayed in the unit is spread over the land outside the banned zone and partly lies in
//!   the larger zone of `T`);
//!
//! with `X` the record people. Without a law every factor is 1 and nothing changes.
//!
//! **Protection zones.** The recharge area of the public wells and springs of a unit is their
//! abstraction (a running mean of the seasons' allocations) over the recharge, `recharge_share`
//! times the unit's precipitation surplus of the spin-up; its share `z` of the unit area, at most
//! the whole unit, is protected. The law of effective strictness `q` multiplies the nitrogen
//! surplus of the unit's farmland by `1 - q cut z` (`SupplyQuality::set_protection_multipliers`):
//! the leaching into the unit's aquifer cell and karst store that feed the intakes falls with it.
//! The unit is one mixed box, so the cell concentration falls by the unit's average cut; an intake
//! that draws the protected zone's water sees the zone concentration, `(1 - q cut) / (1 - q cut z)`
//! of the cell's (`SupplyQuality::set_protection_intakes`; per-intake mixing share).

use serde::{Deserialize, Serialize};
use upstream_game::zoning::{ZoningConfig, ZoningInputs};
use upstream_sim::water_use::allocate::{Allocation, Node, SourceKind};

use super::Campaign;
use crate::water::DemandRow;
use upstream_game::land_take::{self, UnitLand};

/// Growth kept out of the flood zone of `years` by a ban, record people.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// Return period of the banned zone, years.
    pub years: f64,
    /// People kept out of the zone (outside it in the unit, or moved to the neighbours).
    pub people: f64,
    /// Of them, the people that moved to the neighbouring units.
    pub left: f64,
}

/// What the zoning laws have done so far (saved with the campaign).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ZoningState {
    /// Record people of every unit at the last season (the base of the growth); empty before
    /// the first season.
    pub stock: Vec<f64>,
    /// Growth kept out of the flood zones, per unit.
    pub kept: Vec<Vec<Kept>>,
    /// People that moved into every unit from neighbours with a banned zone and no room.
    pub received: Vec<f64>,
    /// Running mean of the public abstraction from the wells and springs of every unit, m3/day.
    pub intake_m3d: Vec<f64>,
    /// Last year whose new building land was allocated (0 before the first season).
    #[serde(default)]
    pub land_year: i32,
    /// Built-up area of every unit beyond the record, km2 (negative: less): what the land take
    /// after the record and the laws on new building land have changed; empty without either.
    #[serde(default)]
    pub built_offset_km2: Vec<f64>,
    /// The country's land take of the last year allocated, ha a day (UBA definition), before and
    /// after the cap.
    #[serde(default)]
    pub land_take_ha_day: (f64, f64),
}

impl ZoningState {
    /// People of unit `u` that moved to the neighbours.
    pub fn left(&self, u: usize) -> f64 {
        self.kept
            .get(u)
            .map_or(0.0, |k| k.iter().map(|e| e.left).sum())
    }

    /// People of unit `u` after the moves: the record people `record`, less those who left, plus
    /// those received.
    pub fn people(&self, u: usize, record: f64) -> f64 {
        (record - self.left(u) + self.received.get(u).copied().unwrap_or(0.0)).max(0.0)
    }

    /// Whether a ban has moved or kept anyone (nothing to adjust otherwise).
    pub fn active(&self) -> bool {
        self.kept.iter().any(|k| !k.is_empty())
    }

    /// One season of the building ban. `record` are the record people of every unit in the
    /// season, `share(u, T)` the record share of a unit's people in the zone of `T`,
    /// `neighbours[u]` the units next to `u` on the river network and `own(u)` whether the
    /// player governs `u` (the law acts there only).
    pub fn step_ban(
        &mut self,
        rules: &ZoningConfig,
        z: &ZoningInputs,
        record: &[f64],
        share: impl Fn(usize, f64) -> f64,
        neighbours: &[Vec<usize>],
        own: impl Fn(usize) -> bool,
    ) {
        let n = record.len();
        if self.stock.len() != n {
            self.stock = record.to_vec();
            self.kept = vec![Vec::new(); n];
            self.received = vec![0.0; n];
            return;
        }
        let ban = z.flood_ban_years > 0.0 && z.flood_ban_share > 0.0;
        let room = rules.flood_ban.room_share.clamp(0.0, 0.999);
        let mut moved = vec![0.0; n];
        for u in 0..n {
            let (before, now) = (self.stock[u], record[u]);
            if now < before && before > 0.0 {
                // Fewer people: the kept, the moved and the received fall in proportion.
                let f = now / before;
                for k in &mut self.kept[u] {
                    k.people *= f;
                    k.left *= f;
                }
                self.received[u] *= f;
            } else if ban && now > before && own(u) {
                let s_b = share(u, z.flood_ban_years).clamp(0.0, 1.0);
                let kept = z.flood_ban_share * s_b * (now - before);
                if kept > 0.0 {
                    let spill = ((s_b - room) / (1.0 - room)).clamp(0.0, 1.0);
                    let weights: Vec<(usize, f64)> = neighbours
                        .get(u)
                        .map(|v| {
                            v.iter()
                                .filter(|&&w| w != u && own(w))
                                .map(|&w| (w, record[w].max(0.0)))
                                .filter(|(_, p)| *p > 0.0)
                                .collect()
                        })
                        .unwrap_or_default();
                    let total: f64 = weights.iter().map(|(_, p)| p).sum();
                    let left = if total > 0.0 { spill * kept } else { 0.0 };
                    for (w, p) in &weights {
                        moved[*w] += left * p / total;
                    }
                    let years = z.flood_ban_years;
                    match self.kept[u]
                        .iter_mut()
                        .find(|k| (k.years - years).abs() < 1e-9)
                    {
                        Some(k) => {
                            k.people += kept;
                            k.left += left;
                        }
                        None => self.kept[u].push(Kept {
                            years,
                            people: kept,
                            left,
                        }),
                    }
                }
            }
            self.stock[u] = now;
        }
        for (r, m) in self.received.iter_mut().zip(&moved) {
            *r += m;
        }
    }

    /// Factor (0 to 1) on the record people of unit `u` in the zone of `years`: what the kept
    /// growth leaves of them (1 without a ban). `record` is the unit's record people, `share` the
    /// record zone share of a return period.
    pub fn zone_factor(
        &self,
        u: usize,
        years: f64,
        record: f64,
        share: impl Fn(f64) -> f64,
    ) -> f64 {
        let Some(kept) = self.kept.get(u).filter(|k| !k.is_empty()) else {
            return 1.0;
        };
        let s = share(years).clamp(0.0, 1.0);
        let zone = s * record.max(0.0);
        if zone <= 0.0 {
            return 1.0;
        }
        let mut out = 0.0;
        for k in kept {
            let s_b = share(k.years).clamp(0.0, 1.0);
            if years <= k.years + 1e-9 {
                if s_b > 0.0 {
                    out += k.people * (s / s_b).min(1.0);
                }
            } else {
                let ring = if s_b < 1.0 {
                    ((s - s_b) / (1.0 - s_b)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                out += k.people - (k.people - k.left).max(0.0) * ring;
            }
        }
        ((zone - out) / zone).clamp(0.0, 1.0)
    }

    /// The demand rows with the people that moved between units: the household, service and
    /// network water of a unit follows its people (per person as in the table).
    pub fn adjust_rows(&self, rows: &mut [DemandRow]) {
        if !self.active() {
            return;
        }
        for (u, r) in rows.iter_mut().enumerate() {
            if r.population <= 0.0 {
                continue;
            }
            let people = self.people(u, r.population);
            if (people - r.population).abs() > 1e-9 {
                *r = with_people(r, people / r.population);
            }
        }
    }

    /// One season of the intakes: the running mean of the public abstraction from the wells and
    /// springs of every unit (`intake` of the season, m3/day) over `seasons` seasons.
    pub fn step_intakes(&mut self, intake: &[f64], seasons: f64) {
        if self.intake_m3d.len() != intake.len() {
            self.intake_m3d = intake.to_vec();
            return;
        }
        let a = 1.0 / seasons.max(1.0);
        for (m, x) in self.intake_m3d.iter_mut().zip(intake) {
            *m += a * (x - *m);
        }
    }
}

/// The row with its people times `f`: people, connected people and the water used per person
/// (households, services, network losses) scale; industry, farms and livestock stay.
pub fn with_people(r: &DemandRow, f: f64) -> DemandRow {
    let f = f.max(0.0);
    DemandRow {
        population: r.population * f,
        connected_population: r.connected_population * f,
        household_public: r.household_public * f,
        household_peak: r.household_peak * f,
        household_self: r.household_self * f,
        service: r.service * f,
        network_loss: r.network_loss * f,
        ..*r
    }
}

/// Mean public abstraction of a season from the wells and springs of every unit, m3/day: the
/// withdrawals of the public claims (`NodeDemand::public`) from aquifer cells and springs, by
/// the unit of the source (a town supplied from the springs of another unit counts there).
pub fn public_intakes_m3d(allocations: &[Allocation], nodes: &[Node], units: usize) -> Vec<f64> {
    let mut out = vec![0.0; units];
    if allocations.is_empty() {
        return out;
    }
    let public: Vec<bool> = nodes
        .iter()
        .flat_map(|n| n.demands.iter().map(|d| d.public))
        .collect();
    for a in allocations {
        for (c, claim) in a.claims.iter().enumerate() {
            if !public.get(c).copied().unwrap_or(false) {
                continue;
            }
            for &(s, m3d) in &claim.withdrawals {
                let unit = match a.source_kind.get(s) {
                    Some(SourceKind::Aquifer { cell }) => *cell,
                    Some(SourceKind::Spring(u)) => *u,
                    _ => continue,
                };
                if let Some(o) = out.get_mut(unit) {
                    *o += m3d;
                }
            }
        }
    }
    let days = allocations.len() as f64;
    out.iter_mut().for_each(|x| *x /= days);
    out
}

/// Share (0 to 1) of a unit's area in the recharge area of its public intakes: abstraction
/// `intake_m3d` (m3/day) over the recharge (`recharge_share` times the precipitation surplus
/// `surplus_mm`, mm a year, at least `min_recharge_mm`) on `area_km2`.
pub fn recharge_area_share(
    rules: &ZoningConfig,
    intake_m3d: f64,
    surplus_mm: f64,
    area_km2: f64,
) -> f64 {
    if intake_m3d <= 0.0 || area_km2 <= 0.0 {
        return 0.0;
    }
    let p = &rules.protection;
    let recharge_m = (p.recharge_share * surplus_mm.max(0.0)).max(p.min_recharge_mm) / 1000.0;
    let area_m2 = intake_m3d * 365.25 / recharge_m;
    (area_m2 / (area_km2 * 1.0e6)).clamp(0.0, 1.0)
}

impl Campaign {
    /// The parameters of the zoning laws (`None` without `regions/common/zoning.toml`).
    fn zoning_rules(&self) -> Option<&ZoningConfig> {
        self.cfg.zoning.as_ref()
    }

    /// Record share of the people of `unit` in the flood zone of `years` (the flood maps where
    /// they cover the unit, else the national shares of the power law).
    pub fn record_zone_share(&self, unit: usize, years: f64) -> f64 {
        match self.flood_maps().filter(|m| m.covers(unit)) {
            Some(m) => m.people_share(unit, years, self.cfg.rules.flood.map_onset_years),
            None => upstream_game::mandatory::exposure_share(&self.cfg, years),
        }
    }

    /// Factor on the record people of `unit` in the zone of `years` after the building bans (1
    /// without one).
    pub fn zone_factor(&self, unit: usize, years: f64) -> f64 {
        let record = self.zoning.stock.get(unit).copied().unwrap_or(0.0);
        self.zoning
            .zone_factor(unit, years, record, |t| self.record_zone_share(unit, t))
    }

    /// Factor on the people of the demand rows of `unit` (after the moves) in the zone of
    /// `years`: the zone people of the record times [`Self::zone_factor`], over the people now.
    pub fn zone_people_factor(&self, unit: usize, years: f64) -> f64 {
        if !self.zoning.active() {
            return 1.0;
        }
        let record = self.zoning.stock.get(unit).copied().unwrap_or(0.0);
        let now = self.zoning.people(unit, record);
        if now <= 0.0 {
            return 1.0;
        }
        self.zone_factor(unit, years) * record / now
    }

    /// The units next to every unit on the river network (its downstream unit and the units
    /// draining into it).
    fn network_neighbours(&self, game: &crate::game::Game) -> Vec<Vec<usize>> {
        let reaches = &game.package().reaches;
        let mut out = vec![Vec::new(); self.units];
        for (u, r) in reaches.iter().enumerate().take(self.units) {
            if let Some(d) = r.downstream.filter(|d| *d < self.units) {
                out[u].push(d);
                out[d].push(u);
            }
        }
        out
    }

    /// The building ban of the coming season: the growth of the record people since the last
    /// season (`docs/modules/zoning.md`).
    pub(super) fn step_zoning(&mut self, game: &crate::game::Game) {
        let Some(rules) = self.cfg.zoning.clone() else {
            return;
        };
        let year = f64::from(self.game_year(game));
        let record: Vec<f64> = self.demand.at(year).iter().map(|r| r.population).collect();
        let neighbours = self.network_neighbours(game);
        let z = self.inputs.zoning;
        let mut state = std::mem::take(&mut self.zoning);
        state.step_ban(
            &rules,
            &z,
            &record,
            |u, t| self.record_zone_share(u, t),
            &neighbours,
            |u| self.owners.is_own(u),
        );
        self.zoning = state;
    }

    /// The abstraction of the public intakes of the season just played (`report.allocations`).
    pub(super) fn step_intakes(&mut self, game: &crate::game::Game, allocations: &[Allocation]) {
        let Some(rules) = self.zoning_rules() else {
            return;
        };
        let seasons = rules.protection.abstraction_seasons;
        let Some(water) = game.basin().water.as_ref() else {
            return;
        };
        let intake = public_intakes_m3d(allocations, &water.nodes, self.units);
        self.zoning.step_intakes(&intake, seasons);
    }

    /// Share (0 to 1) of the area of every unit in protection zones under the law: the recharge
    /// area of its public intakes. Empty without the zoning table or the quality layer.
    pub fn protection_zone_shares(&self, game: &crate::game::Game) -> Vec<f64> {
        let Some(rules) = self.zoning_rules() else {
            return Vec::new();
        };
        let Some(q) = game.landscape.as_ref().and_then(|l| l.quality.as_ref()) else {
            return Vec::new();
        };
        let water = q.water_mm();
        let reaches = &game.package().reaches;
        (0..self.units)
            .map(|u| {
                let intake = self.zoning.intake_m3d.get(u).copied().unwrap_or(0.0);
                let surplus = water.get(u).map_or(0.0, |w| w[2]);
                let area = reaches.get(u).map_or(0.0, |r| r.area_km2);
                recharge_area_share(rules, intake, surplus, area)
            })
            .collect()
    }

    /// Factor on the nitrogen surplus of the farmland of every unit from the protection zones
    /// (empty without the law: the quality chain is unchanged).
    pub(super) fn protection_multipliers(&self, game: &crate::game::Game) -> Vec<f64> {
        let z = self.inputs.zoning;
        let cut = z.protection_level * z.protection_cut;
        if cut <= 0.0 {
            return Vec::new();
        }
        self.protection_zone_shares(game)
            .iter()
            .enumerate()
            .map(|(u, s)| {
                if self.owners.is_own(u) {
                    (1.0 - cut * s).clamp(0.0, 1.0)
                } else {
                    1.0
                }
            })
            .collect()
    }

    /// Factor on the nitrate of the groundwater source of every unit: the protected zone's
    /// concentration relative to the unit's mixed cell, `(1 - cut) / (1 - cut z)` (empty without
    /// the law). The law cuts the surplus of the zone's farmland by `cut`; the mixed cell sees
    /// the average cut `1 - cut z`, the intake drawing the zone's water sees `1 - cut`.
    pub(super) fn protection_intake_multipliers(&self, game: &crate::game::Game) -> Vec<f64> {
        let z = self.inputs.zoning;
        let cut = z.protection_level * z.protection_cut;
        if cut <= 0.0 {
            return Vec::new();
        }
        self.protection_zone_shares(game)
            .iter()
            .enumerate()
            .map(|(u, s)| {
                if self.owners.is_own(u) && *s > 0.0 {
                    let mixed = (1.0 - cut * s).max(1e-9);
                    ((1.0 - cut) / mixed).clamp(0.0, 1.0)
                } else {
                    1.0
                }
            })
            .collect()
    }

    /// Retention areas kept free of building (land-take cap): factor on the price of floodplain
    /// reconnection and polders (1 without the law).
    pub fn retention_cost_factor(&self) -> f64 {
        let Some(rules) = self.zoning_rules() else {
            return 1.0;
        };
        1.0 - rules.retention.cost_cut * self.inputs.zoning.retention_level
    }

    /// Priced project units of an order: floodplain reconnection and polders cost less while the
    /// retention areas are kept free of building (`retention_cost_factor`).
    pub(super) fn retention_priced(&self, action: &super::Action, units: f64) -> f64 {
        match action {
            super::Action::Floodplain { .. } => {
                let f = self.retention_cost_factor();
                if f < 1.0 { units * f } else { units }
            }
            _ => units,
        }
    }

    /// New building land of the years since the last call (`docs/modules/zoning.md`, section
    /// 6): the record's growth of the built-up area, moved by the settlement boundaries and cut by
    /// the land-take cap, and after the record the land take of the new households allocated by
    /// the fitted rule. Hands the built-up offsets to the land cover, which applies them at the
    /// start of the year.
    pub(super) fn step_land_take(&mut self, game: &mut crate::game::Game) {
        let Some(rules) = self.cfg.zoning.as_ref().map(|z| z.land_take.clone()) else {
            return;
        };
        let year = self.game_year(game);
        if self.zoning.land_year == 0 || year < self.zoning.land_year {
            self.zoning.land_year = year;
            return;
        }
        let Some(ls) = game.landscape.as_ref() else {
            return;
        };
        let Some(last) = ls.record_last_year() else {
            return;
        };
        let z = self.inputs.zoning;
        let laws = z.settlement_level > 0.0 || z.land_take_cap_ha_day > 0.0;
        while self.zoning.land_year < year {
            let y = self.zoning.land_year + 1;
            self.zoning.land_year = y;
            let modelled = rules.after_record && y > last;
            if !laws && !modelled {
                continue;
            }
            self.land_take_year(game, &rules, y, last);
        }
        if self.zoning.built_offset_km2.is_empty() {
            return;
        }
        let reaches = &game.package().reaches;
        let shares: Vec<f64> = self
            .zoning
            .built_offset_km2
            .iter()
            .enumerate()
            .map(|(u, km2)| km2 / reaches.get(u).map_or(1.0, |r| r.area_km2.max(1e-9)))
            .collect();
        if let Some(ls) = game.landscape.as_mut() {
            ls.set_built_offsets(&shares);
        }
    }

    /// The new building land of year `y` (module docs, section 6).
    pub(super) fn land_take_year(
        &mut self,
        game: &crate::game::Game,
        rules: &upstream_game::zoning::LandTakeRules,
        y: i32,
        last: i32,
    ) {
        let Some(ls) = game.landscape.as_ref() else {
            return;
        };
        let (Some(now), Some(before)) = (ls.record_built_shares(y), ls.record_built_shares(y - 1))
        else {
            return;
        };
        let n = self.units;
        let reaches = &game.package().reaches;
        let area = |u: usize| reaches.get(u).map_or(0.0, |r| r.area_km2);
        let own: Vec<bool> = (0..n).map(|u| self.owners.is_own(u)).collect();
        // The record's growth of the year, km2 (none after the record).
        let record: Vec<f64> = (0..n)
            .map(|u| {
                if own[u] && y <= last {
                    (now[u] - before[u]) * area(u)
                } else {
                    0.0
                }
            })
            .collect();
        let rec_growth: f64 = record.iter().map(|g| g.max(0.0)).sum();
        // After the record: the new households of the year (people of the table, sizes of the
        // rules), CORINE built-up area per household.
        let rows = self.demand.at(f64::from(y));
        let rows_before = self.demand.at(f64::from(y - 1));
        let sizes = rules.sizes();
        let people =
            |r: &[DemandRow]| -> f64 { (0..n).filter(|u| own[*u]).map(|u| r[u].population).sum() };
        let modelled_km2 = if rules.after_record && y > last {
            let h1 = land_take::households(people(&rows), f64::from(y), &sizes);
            let h0 = land_take::households(people(&rows_before), f64::from(y - 1), &sizes);
            (h1 - h0).max(0.0) * rules.built_per_household_m2 / 1.0e6
        } else {
            0.0
        };
        if rec_growth <= 0.0 && modelled_km2 <= 0.0 {
            self.zoning.land_take_ha_day = (0.0, 0.0);
            return;
        }
        // The units as they are now.
        let built_now: Vec<f64> = match (
            game.basin().landcover.as_ref(),
            ls.class_names.iter().position(|c| c == "built"),
        ) {
            (Some(lc), Some(b)) => (0..n)
                .map(|u| lc.shares(u).get(b).copied().unwrap_or(0.0))
                .collect(),
            _ => now.clone(),
        };
        let geometry = &game.package().geometry;
        let units: Vec<UnitLand> = (0..n)
            .map(|u| {
                let a = area(u);
                let relief = geometry.get(u).map_or(0.0, |g| {
                    (g.mean_elevation_m - g.outlet_elevation_m).max(0.0)
                        / 1000.0
                        / a.max(1e-9).sqrt()
                });
                UnitLand {
                    area_km2: a,
                    built_km2: built_now[u] * a,
                    people: rows[u].population,
                    relief,
                    flood_share: self.record_zone_share(u, 100.0),
                }
            })
            .collect();
        let fitted = land_take::shares(&units, &rules.rule, &own);
        let q = self.inputs.zoning.settlement_level;
        let strict = if q > 0.0 {
            let mut beta = rules.rule;
            beta[0] += rules.settlement_weight;
            let protection = self.protection_zone_shares(game);
            let mut w = land_take::shares(&units, &beta, &own);
            for (u, x) in w.iter_mut().enumerate() {
                let zone = protection.get(u).copied().unwrap_or(0.0);
                *x *= (1.0 - units[u].flood_share) * (1.0 - zone);
            }
            let sum: f64 = w.iter().sum();
            if sum > 0.0 {
                w.iter_mut().for_each(|x| *x /= sum);
                w
            } else {
                fitted.clone()
            }
        } else {
            fitted.clone()
        };
        let mut new: Vec<f64> = (0..n)
            .map(|u| {
                if !own[u] {
                    return 0.0;
                }
                let rec = (1.0 - q) * record[u].max(0.0) + q * rec_growth * strict[u];
                let model = modelled_km2 * ((1.0 - q) * fitted[u] + q * strict[u]);
                rec + model
            })
            .collect();
        // The cap, in the UBA definition for the whole country.
        let total: f64 = new.iter().sum();
        let k = self.scale(&rows);
        let uba = total * k * 100.0 / 365.25 / rules.corine_per_uba;
        let cap = self.inputs.zoning.land_take_cap_ha_day;
        let f = if cap > 0.0 && uba > cap {
            cap / uba
        } else {
            1.0
        };
        if f < 1.0 {
            new.iter_mut().for_each(|x| *x *= f);
        }
        self.zoning.land_take_ha_day = (uba, uba * f);
        if self.zoning.built_offset_km2.len() != n {
            self.zoning.built_offset_km2 = vec![0.0; n];
        }
        // New land beyond the record can only take a unit's cropland and grassland: what a unit
        // has no room for goes to the other units in proportion to their new land, so that the
        // total stays.
        if let Some(open) = ls.record_open_shares(y) {
            let room: Vec<f64> = (0..n)
                .map(|u| {
                    let prior = self.zoning.built_offset_km2[u];
                    (open[u] * area(u) - prior + record[u].max(0.0)).max(0.0)
                })
                .collect();
            fill_within_room(&mut new, &room);
        }
        for u in 0..n {
            if own[u] {
                self.zoning.built_offset_km2[u] += new[u] - record[u].max(0.0);
            }
        }
    }

    /// The zoning state of the campaign (tests, views).
    pub fn zoning_state(&self) -> &ZoningState {
        &self.zoning
    }

    /// What the zoning laws do per unit, for the inspector (`game.facts.zoning`).
    pub(super) fn zoning_facts(&self, game: &crate::game::Game) -> crate::game::ZoningFacts {
        let z = self.inputs.zoning;
        let banned = z.flood_ban_years > 0.0;
        let land = self.zoning.land_take_ha_day;
        if self.cfg.zoning.is_none()
            || (!banned
                && !self.zoning.active()
                && z.protection_level <= 0.0
                && land.0 <= 0.0
                && z.retention_level <= 0.0)
        {
            return crate::game::ZoningFacts::default();
        }
        let n = self.units;
        let record = |u: usize| self.zoning.stock.get(u).copied().unwrap_or(0.0);
        let years = if banned {
            z.flood_ban_years
        } else {
            self.zoning
                .kept
                .iter()
                .flatten()
                .map(|k| k.years)
                .fold(0.0, f64::max)
        };
        let zone_record: Vec<f64> = (0..n)
            .map(|u| record(u) * self.record_zone_share(u, years))
            .collect();
        crate::game::ZoningFacts {
            ban_years: z.flood_ban_years,
            ban_compliance: z.flood_ban_share,
            kept: (0..n)
                .map(|u| {
                    self.zoning
                        .kept
                        .get(u)
                        .map_or(0.0, |k| k.iter().map(|e| e.people).sum())
                })
                .collect(),
            left: (0..n).map(|u| self.zoning.left(u)).collect(),
            received: (0..n)
                .map(|u| self.zoning.received.get(u).copied().unwrap_or(0.0))
                .collect(),
            zone_now: (0..n)
                .map(|u| zone_record[u] * self.zone_factor(u, years))
                .collect(),
            zone_record,
            protection_share: if z.protection_level > 0.0 {
                self.protection_zone_shares(game)
            } else {
                Vec::new()
            },
            protection_cut: z.protection_level * z.protection_cut,
            land_take_ha_day: land,
            retention_cost_factor: self.retention_cost_factor(),
        }
    }
}

/// Limits every entry of `new` to its `room` and hands the excess to the entries with room left,
/// in proportion to their value, until the excess is placed or no room is left.
pub(super) fn fill_within_room(new: &mut [f64], room: &[f64]) {
    for _ in 0..50 {
        let mut excess = 0.0;
        for (x, r) in new.iter_mut().zip(room) {
            if *x > *r {
                excess += *x - *r;
                *x = *r;
            }
        }
        let weight: f64 = new
            .iter()
            .zip(room)
            .filter(|(x, r)| **x < **r)
            .map(|(x, _)| *x)
            .sum();
        if excess <= 1e-12 || weight <= 0.0 {
            return;
        }
        for (x, r) in new.iter_mut().zip(room) {
            if *x < *r {
                *x += excess * *x / weight;
            }
        }
    }
}
