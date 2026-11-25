//! GDScript face of the landscape and supply-quality actions: a second `#[godot_api]` block of
//! `UpstreamActions` (the class and its fields live in `actions_api.rs`).
//!
//! The land-use, wastewater and treatment orders themselves use the common `quote` / `plan` /
//! `preview` functions with the kinds `land_use` (`unit`, and the group shares `forest`,
//! `wetland`, `crop`, `built` in 0..1), `wastewater` (`unit`, `level`) and `treatment`
//! (`unit`, `capacity_m3d`, `train`). This block adds what the panels need to fill their
//! controls and to report the season.

use godot::prelude::*;

use crate::{
    actions_api::UpstreamActions,
    landscape::TOOL_GROUPS,
    landscape_actions::{LEVELS_UP, level_name},
    landscape_views::group_label,
    supply_quality::level_rank,
};

fn g(s: &str) -> GString {
    GString::from(s)
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// What the landscape layers of the package offer: `components`, `land_cover`, `quality`,
    /// `glaciers`, `irrigated_ha`, `co2_ppm` (empty dictionary without a landscape).
    #[func]
    fn landscape_info(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(sim), true) = (self.sim.as_ref(), self.campaign.is_some()) else {
            return d;
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return d;
        };
        let Some(ls) = game.landscape.as_ref() else {
            return d;
        };
        let components: PackedStringArray = ls.components().iter().map(|c| g(c)).collect();
        d.set("components", &components);
        d.set("land_cover", ls.has_landcover());
        d.set("quality", ls.quality.is_some());
        d.set("glaciers", ls.has_glaciers());
        d.set("irrigated_ha", ls.irrigated_ha());
        let year = game.current_date().map_or(0, |x| x.year);
        d.set("co2_ppm", ls.co2_ppm(year).unwrap_or(f64::NAN));
        d
    }

    /// Land-use groups of a unit for the sliders: array of `{group, name, share, tool}` where
    /// `tool` is true for the four groups the tool sets directly (forest, wetland, crop,
    /// built); the others are the rest.
    #[func]
    fn land_use_groups(&self, unit: i64) -> VarArray {
        let mut out = VarArray::new();
        let Some(sim) = self.sim.as_ref() else {
            return out;
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return out;
        };
        let Some(ls) = game.landscape.as_ref() else {
            return out;
        };
        if unit < 0 || unit as usize >= game.package().units() {
            return out;
        }
        for (group, share) in ls.unit_groups(game.basin(), unit as usize) {
            let mut e = VarDictionary::new();
            e.set("tool", TOOL_GROUPS.contains(&group.as_str()));
            e.set("name", &g(&group_label(&group)));
            e.set("group", &g(&group));
            e.set("share", share);
            out.push(&e.to_variant());
        }
        out
    }

    /// The wastewater plants of a unit: `{plants, persons, level, upgrades}` with the levels
    /// that are an improvement (none on a neighbour's unit).
    #[func]
    fn wastewater_info(&self, unit: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(sim) = self.sim.as_ref() else {
            return d;
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return d;
        };
        let q = game.landscape.as_ref().and_then(|l| l.quality.as_ref());
        let (Some(q), true) = (q, unit >= 0) else {
            return d;
        };
        let Some((persons, level)) = q.plant_summary(unit as usize) else {
            d.set("plants", 0);
            return d;
        };
        d.set("plants", q.plants[unit as usize].len() as i64);
        d.set("persons", persons);
        d.set("level", &g(level_name(level)));
        // A neighbour's plants are simulated, not governed: no upgrades to order there.
        let own = self
            .campaign
            .as_ref()
            .is_none_or(|c| c.ownership().is_own(unit as usize));
        let upgrades: PackedStringArray = LEVELS_UP
            .iter()
            .filter(|(_, l)| own && level_rank(*l) > level_rank(level))
            .map(|(n, _)| g(n))
            .collect();
        d.set("upgrades", &upgrades);
        d
    }

    /// Treatment trains of the plant action: array of `{id, name, note, cost_factor, rank}`.
    #[func]
    fn treatment_trains(&self) -> VarArray {
        crate::landscape_actions::LandscapeRules::shared()
            .trains
            .iter()
            .map(|t| {
                let mut e = VarDictionary::new();
                e.set("id", &g(&t.id));
                e.set("name", &g(&t.name));
                e.set("note", &g(&t.note));
                e.set("cost_factor", t.cost_factor);
                e.set("rank", i64::from(t.rank));
                e.to_variant()
            })
            .collect()
    }

    /// Drinking water of the last season per demand node: array of `{unit, days, cases, deaths,
    /// nitrate_mean, nitrate_max, bacteria_mean, compliant_days, microbial_fail_days,
    /// nitrate_fail_days, cost_usd}` plus `cholera_cases` and `cholera_deaths` with health
    /// surveillance; empty without the quality chain or before a season.
    #[func]
    fn tap_water(&self) -> VarArray {
        let Some(c) = self.campaign.as_ref() else {
            return VarArray::new();
        };
        // Cholera figures are shown only with health surveillance (fog of knowledge); `cases`
        // and `deaths` are the diarrhoea figures without cholera.
        let surveillance = self.sim.as_ref().is_some_and(|sim| {
            sim.bind().game.as_ref().is_some_and(|game| {
                c.has_feature(game, &c.config().rules.cholera.surveillance_feature)
            })
        });
        c.scape
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.days > 0)
            .map(|(u, n)| {
                let mut e = VarDictionary::new();
                e.set("unit", u as i64);
                e.set("days", i64::from(n.days));
                e.set("cases", (n.cases - n.cholera_cases).max(0.0));
                e.set("deaths", (n.deaths - n.cholera_deaths).max(0.0));
                if surveillance {
                    e.set("cholera_cases", n.cholera_cases);
                    e.set("cholera_deaths", n.cholera_deaths);
                }
                e.set("nitrate_mean", n.nitrate_mean);
                e.set("nitrate_max", n.nitrate_max);
                e.set("bacteria_mean", n.bacteria_mean);
                e.set("compliant_days", i64::from(n.days_compliant));
                e.set("microbial_fail_days", i64::from(n.days_microbial_fail));
                e.set("nitrate_fail_days", i64::from(n.days_nitrate_fail));
                e.set("cost_usd", n.cost_usd);
                e.to_variant()
            })
            .collect()
    }

    /// True river quality at the end of the last season, for tests and screenshots (the player
    /// sees it only through the views): `{nitrate_mg_l, phosphorus_ug_l, faecal_per_100ml,
    /// tds_mg_l, temp_c, bod_mg_l}` as arrays per unit; empty without the quality chain.
    #[func]
    fn river_quality(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(sim) = self.sim.as_ref() else {
            return d;
        };
        let sim = sim.bind();
        let Some(game) = sim.game.as_ref() else {
            return d;
        };
        let c = game.basin().concentrations();
        if c.is_empty() {
            return d;
        }
        let arr = |f: &dyn Fn(&upstream_sim::quality::river::ReachConcentration) -> f64| {
            c.iter()
                .map(|x| f(x) as f32)
                .collect::<PackedFloat32Array>()
        };
        d.set(
            "nitrate_mg_l",
            &arr(&|x| upstream_sim::quality::aquifer::nitrate_n_to_no3(x.n)),
        );
        d.set("phosphorus_ug_l", &arr(&|x| x.p * 1000.0));
        d.set("faecal_per_100ml", &arr(&|x| x.fc_per_100ml));
        d.set("tds_mg_l", &arr(&|x| x.tds));
        d.set("temp_c", &arr(&|x| x.temp_c));
        d.set("bod_mg_l", &arr(&|x| x.bod));
        d
    }
}
