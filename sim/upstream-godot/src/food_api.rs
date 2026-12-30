//! Food and virtual water of the front end (`frontend/scripts/food.gd`): the harvest years of the
//! food system (`upstream_game::food`) for the Food and water window, the season report and the
//! charts.

use godot::prelude::*;

use crate::actions_api::UpstreamActions;

fn packed(v: impl Iterator<Item = f64>) -> PackedFloat64Array {
    PackedFloat64Array::from(v.collect::<Vec<f64>>().as_slice())
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// The food system: `available`; `last` harvest year (`year`, Mt of `production`,
    /// `imports`, `exports`, km3 of `wf_production`, `vw_import`, `vw_export` and their `blue`
    /// parts, `dependence`, `price_index`, `consumer_index`, `farm_income`, `self_sufficiency`,
    /// `spike`, `irrigation_mm3` and `irrigated_ha` of the fields, `programme_meur_year`);
    /// `groups` of the last year (array of dictionaries: `name`, Mt of `production`, `trend`,
    /// `imports`, `exports`, `anomaly`, m3/t of `footprint` and its `blue` part); `history` of the
    /// years played as arrays (`year`, Mt of `production`, `imports`, `exports`, km3 of
    /// `wf_production`, `vw_import`, `vw_export`, `dependence`, `price_index`, `self_sufficiency`)
    /// with the FAOSTAT record of the same years (`record_production`, `record_imports`,
    /// `record_exports`, `record_vw_import`, `record_vw_export`; NaN outside the record).
    #[func]
    fn food_status(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(c) = self.campaign.as_ref() else {
            d.set("available", false);
            return d;
        };
        let Some(f) = c.config().food.as_ref() else {
            d.set("available", false);
            return d;
        };
        d.set("available", true);
        let st = c.state();
        // The scenario card of the price spikes after the record (`food/card.rs`): range and recorded cases.
        if st.food.card.is_some() {
            let mut x = VarDictionary::new();
            let (low, high) = f.chance_range();
            let sizes = || f.episodes.iter().map(|e| e.size);
            x.set("chance_low", low);
            x.set("chance_high", high);
            x.set("size_low", sizes().fold(f64::INFINITY, f64::min));
            x.set("size_high", sizes().fold(0.0, f64::max));
            x.set("years", f.price_record.len() as i64);
            x.set("last_year", i64::from(f.last_record_year()));
            let years = |v: &[i32]| v.iter().copied().collect::<PackedInt32Array>();
            x.set("not_seen", &years(&f.region.crises_not_seen));
            let mut cases = VarArray::new();
            for e in &f.episodes {
                let mut r = VarDictionary::new();
                r.set("years", &years(&e.years));
                r.set("size", e.size);
                cases.push(&r.to_variant());
            }
            x.set("cases", &cases);
            d.set("spikes", &x);
        }
        let mt = |t: f64| t / 1e6;
        let km3 = |m: f64| m / 1e9;
        // Totals over the food groups that carry water (animal products have no footprint here).
        let food = |id: &str| id != "animal";
        if let Some(y) = st.food.last() {
            let mut x = VarDictionary::new();
            x.set("year", y.year as i64);
            let sum = |k: fn(&upstream_game::food::GroupYear) -> f64| {
                y.groups.iter().filter(|g| food(&g.id)).map(k).sum::<f64>()
            };
            x.set("production", mt(sum(|g| g.production_t)));
            x.set("imports", mt(sum(|g| g.import_t)));
            x.set("exports", mt(sum(|g| g.export_t)));
            x.set("wf_production", km3(y.wf_production_total()));
            x.set("vw_import", km3(y.vw_import_total()));
            x.set("vw_export", km3(y.vw_export_total()));
            x.set("wf_production_blue", km3(y.wf_production_m3[1]));
            x.set("vw_import_blue", km3(y.vw_import_m3[1]));
            x.set("dependence", y.dependence);
            x.set("price_index", y.price_index);
            x.set("consumer_index", y.consumer_index);
            x.set("farm_income", y.farm_income_index);
            x.set("self_sufficiency", y.self_sufficiency);
            x.set("spike", y.spike);
            x.set("drawn", y.year > f.last_record_year());
            x.set("irrigation_mm3", y.irrigation_m3 / 1e6);
            x.set("irrigated_ha", y.irrigated_ha);
            x.set("programme_meur_year", y.programme_meur_year);
            d.set("last", &x);
            let mut groups = VarArray::new();
            for (g, def) in y.groups.iter().zip(&f.params.groups) {
                let mut r = VarDictionary::new();
                r.set("name", def.name.as_str());
                r.set("production", mt(g.production_t));
                r.set("trend", mt(g.trend_t));
                r.set("imports", mt(g.import_t));
                r.set("exports", mt(g.export_t));
                r.set("anomaly", g.yield_anomaly);
                r.set("footprint", g.footprint_m3_t.iter().sum::<f64>());
                r.set("blue", g.footprint_m3_t[1]);
                r.set("water", food(&g.id));
                groups.push(&r.to_variant());
            }
            d.set("groups", &groups);
        }
        let ys = &st.food.years;
        let mut h = VarDictionary::new();
        h.set("year", &packed(ys.iter().map(|y| f64::from(y.year))));
        let total = |y: &upstream_game::food::FoodYear,
                     k: fn(&upstream_game::food::GroupYear) -> f64| {
            y.groups.iter().filter(|g| food(&g.id)).map(k).sum::<f64>()
        };
        h.set(
            "production",
            &packed(ys.iter().map(|y| mt(total(y, |g| g.production_t)))),
        );
        h.set(
            "imports",
            &packed(ys.iter().map(|y| mt(total(y, |g| g.import_t)))),
        );
        h.set(
            "exports",
            &packed(ys.iter().map(|y| mt(total(y, |g| g.export_t)))),
        );
        h.set(
            "wf_production",
            &packed(ys.iter().map(|y| km3(y.wf_production_total()))),
        );
        h.set(
            "vw_import",
            &packed(ys.iter().map(|y| km3(y.vw_import_total()))),
        );
        h.set(
            "vw_export",
            &packed(ys.iter().map(|y| km3(y.vw_export_total()))),
        );
        h.set("dependence", &packed(ys.iter().map(|y| y.dependence)));
        h.set("price_index", &packed(ys.iter().map(|y| y.price_index)));
        h.set(
            "self_sufficiency",
            &packed(ys.iter().map(|y| y.self_sufficiency)),
        );
        // The record of the same years (FAOSTAT), for the comparison in the charts.
        let record = |y: i32, k: fn(&upstream_game::food::Row) -> f64| -> f64 {
            f.history.get(&y).map_or(f64::NAN, |rows| {
                rows.iter()
                    .zip(&f.params.groups)
                    .filter(|(_, g)| food(&g.id))
                    .map(|(r, _)| k(r))
                    .sum()
            })
        };
        h.set(
            "record_production",
            &packed(ys.iter().map(|y| mt(record(y.year, |r| r.production_t)))),
        );
        h.set(
            "record_imports",
            &packed(ys.iter().map(|y| mt(record(y.year, |r| r.import_t)))),
        );
        h.set(
            "record_exports",
            &packed(ys.iter().map(|y| mt(record(y.year, |r| r.export_t)))),
        );
        h.set(
            "record_vw_import",
            &packed(
                ys.iter()
                    .map(|y| km3(record(y.year, |r| r.vw_import.iter().sum()))),
            ),
        );
        h.set(
            "record_vw_export",
            &packed(
                ys.iter()
                    .map(|y| km3(record(y.year, |r| r.vw_export.iter().sum()))),
            ),
        );
        d.set("history", &h);
        d
    }
}
