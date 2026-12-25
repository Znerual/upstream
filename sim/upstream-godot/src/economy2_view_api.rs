//! Accessors of the Economy window (`frontend/scripts/economy.gd`) on the economic model, next to those of `economy2_api.rs`: the
//! season with its prices and demand, the states and industries with their losses, the state of every unit, and what missing
//! water would cost around a planned work. All of them only read; everything is empty when the game does not run the model.

use godot::prelude::*;

use upstream_game::economy2::view::{self, CellView};
use upstream_game::economy2::{self, Model, Report, State, cycle};
use upstream_game::state::SEASONS_PER_YEAR;
use upstream_sim::water_use::allocate::Sector;

use crate::actions::Campaign;
use crate::actions_api::UpstreamActions;
use crate::explain::Words;

fn packed(v: impl Iterator<Item = f64>) -> PackedFloat64Array {
    PackedFloat64Array::from(v.collect::<Vec<f64>>().as_slice())
}

fn name(product: &str) -> GString {
    GString::from(
        Words::table()
            .text(&format!("industry.{product}"), &[])
            .as_str(),
    )
}

/// Size, loss and causes of a cell or a sum of cells; `cell` names the largest loss with a page of the chain of causes
/// (`loss:<cell>`), -1 without one.
fn describe(d: &mut VarDictionary, sum: &CellView, cells: &[(usize, CellView)]) {
    d.set("output", sum.output);
    d.set("value_added", sum.value_added);
    d.set("jobs", sum.jobs);
    d.set("loss", sum.lost());
    d.set("causes", &packed(sum.loss.iter().copied()));
    let most = cells
        .iter()
        .filter(|c| c.1.lost() > 0.0)
        .max_by(|a, b| a.1.lost().total_cmp(&b.1.lost()));
    d.set("cell", most.map_or(-1, |c| c.0 as i64));
}

/// The cells of the season with everything that names them.
struct Season<'a> {
    c: &'a Campaign,
    m: &'a Model,
    r: &'a Report,
    s: &'a State,
}

impl Season<'_> {
    fn cells(&self) -> Vec<CellView> {
        self.m.cells_of(self.s, self.r)
    }
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Whether the game runs the economic model (the window and its entry exist only then).
    #[func]
    fn economy_on(&self) -> bool {
        self.campaign
            .as_ref()
            .is_some_and(|c| economy2::model(c.config()).is_some())
    }

    /// Why the running game goes without the economic model that it asked for; empty when it has it or did not want it.
    #[func]
    fn economy_note(&self) -> GString {
        GString::from(self.campaign.as_ref().map_or("", |c| c.economy_note()))
    }

    /// The season in single figures, for the overview and the history of the window (`economy.gd` keeps one entry a season): `time`
    /// (year plus quarter / 4), `quarter`, `active` (false: a shadow of the record), `cycle` (false: before the quarterly accounts
    /// begin, `cycle_from`), `structure_from` (first year with figures by industry, state and firm), `simulated_from`, `crisis`, `gdp` in million EUR a year at the prices of 2020, `gap` and quarterly `growth`
    /// in percent, `jobs`; `industry` and `consumers` (survey points against the mean), `consumption`, `investment`,
    /// `government`, `exports` in percent against their trends, `interest` and `unemployment` in points against normal; `inflation`
    /// (points above normal), `wage`, `real_wage`, `import_energy` in percent against normal, where the package has prices;
    /// `loss` and `loss_direct` in million EUR, `causes` (flood, shortage, electricity, water, input, orders).
    #[func]
    fn economy_season(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(v) = self.economy_view() else {
            return d;
        };
        let (r, s) = (v.r, v.s);
        let Some(quarter) = cycle::quarter_index(&r.quarter) else {
            return d;
        };
        let per = SEASONS_PER_YEAR as i32;
        d.set("time", f64::from(quarter) / f64::from(per));
        d.set("quarter", &GString::from(r.quarter.as_str()));
        d.set("active", r.active);
        let first = v.m.tables.record.first().map_or(i32::MIN, |q| q.0);
        d.set("cycle", quarter >= first);
        d.set("cycle_from", i64::from(first.div_euclid(per)));
        if let Some(year) = self
            .campaign
            .as_ref()
            .and_then(|c| c.economy_structure_year())
        {
            d.set("structure_from", i64::from(year));
        }
        if let Some(g) = v.c.config().gdp.as_ref() {
            d.set("simulated_from", i64::from(g.projection_start_year()));
        }
        d.set("crisis", r.crisis);
        d.set("gdp", v.c.state().gdp_meur_year);
        d.set("gap", r.gap);
        d.set("growth", r.growth);
        d.set("jobs", r.state_jobs.iter().sum::<f64>());
        // The surveys are kept in tens of points.
        d.set("industry", 10.0 * r.industry_confidence);
        d.set("consumers", 10.0 * r.consumer_confidence);
        for (key, level) in ["consumption", "investment", "government", "exports"]
            .iter()
            .zip(s.levels)
        {
            d.set(*key, 100.0 * ((level / 100.0).exp() - 1.0));
        }
        d.set("interest", r.interest);
        d.set("unemployment", r.unemployment);
        if let Some(p) = &r.prices {
            d.set("inflation", p.inflation);
            d.set("wage", p.wage);
            d.set("real_wage", p.real_wage);
            d.set("import_energy", p.import_energy);
        }
        let l = r.losses.as_ref();
        d.set("loss", l.map_or(0.0, |l| l.total_meur));
        d.set("loss_direct", l.map_or(0.0, |l| l.direct_meur));
        let causes = l.map_or([0.0; economy2::shock::CAUSES], |l| l.causes());
        d.set("causes", &packed(causes.into_iter()));
        d
    }

    /// States and industries of the last season. `states`: `name`, `output` against its trend, `value_added` in million EUR a year,
    /// `jobs`, `loss` of the season in million EUR, `causes` as in `economy_season`, `cell` (page `loss:<cell>` of the largest loss, -1:
    /// none). `industries`: the same with `product`, `name`, `section` (letter) and `water` (share of the industrial water use).
    /// `cells`: arrays `output`, `value_added`, `jobs`, `loss` in the order `state * industries + industry`, and `water`.
    /// `industrial_water_m3`: water asked by industry in the season.
    #[func]
    fn economy_places(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(v) = self.economy_view() else {
            return d;
        };
        let t = &v.m.tables;
        let (n, m) = (t.products.len(), t.states.len());
        let cells = v.cells();
        let water = v.m.water_shares(v.c.config(), v.c.state(), v.s, v.r);
        let pick = |list: Vec<usize>| -> Vec<(usize, CellView)> {
            list.into_iter().map(|c| (c, cells[c])).collect()
        };
        let mut states: Array<VarDictionary> = Array::new();
        for (k, s) in t.states.iter().enumerate() {
            let list = pick((k * n..(k + 1) * n).collect());
            let mut x = VarDictionary::new();
            x.set("name", &GString::from(s.name.as_str()));
            describe(&mut x, &CellView::sum(list.iter().map(|c| &c.1)), &list);
            x.set("water", water[k * n..(k + 1) * n].iter().sum::<f64>());
            states.push(&x);
        }
        d.set("states", &states);
        let mut industries: Array<VarDictionary> = Array::new();
        for (i, p) in t.products.iter().enumerate() {
            let list = pick((0..m).map(|k| k * n + i).collect());
            let mut x = VarDictionary::new();
            x.set("product", &GString::from(p.as_str()));
            x.set("name", &name(p));
            x.set("section", &GString::from(&p[..1]));
            describe(&mut x, &CellView::sum(list.iter().map(|c| &c.1)), &list);
            x.set("water", (0..m).map(|k| water[k * n + i]).sum::<f64>());
            industries.push(&x);
        }
        d.set("industries", &industries);
        let mut x = VarDictionary::new();
        x.set("output", &packed(cells.iter().map(|c| c.output)));
        x.set("value_added", &packed(cells.iter().map(|c| c.value_added)));
        x.set("jobs", &packed(cells.iter().map(|c| c.jobs)));
        x.set("loss", &packed(cells.iter().map(CellView::lost)));
        x.set("water", &packed(water.iter().copied()));
        d.set("cells", &x);
        let asked: f64 =
            v.c.last()
                .into_iter()
                .flat_map(|o| &o.supply.sectors)
                .filter(|s| s.sector == Sector::Industry)
                .map(|s| s.requested_m3)
                .sum();
        d.set("industrial_water_m3", asked);
        d
    }

    /// The state (index into `states`) with most workplaces of every unit of the map, -1 abroad; empty without the model.
    #[func]
    fn economy_unit_states(&self) -> PackedInt32Array {
        let Some(c) = self.campaign.as_ref() else {
            return PackedInt32Array::new();
        };
        let Some(m) = economy2::model(c.config()) else {
            return PackedInt32Array::new();
        };
        m.unit_states(c.units())
            .into_iter()
            .map(|s| s.map_or(-1, |s| s as i32))
            .collect()
    }

    /// What missing water and floods cost the economy around `units` (the places of a planned work), for the states they lie in: `states`
    /// with `name`, `lost_water` and `lost_flood` (last season, million EUR, by closed works), `per_percent` (output that stands still in a
    /// season when one percent of the water demand of the state is not served, million EUR) and `most` (the names of the three industries that
    /// carry most of it); `per_damage`: output that stands still for every million EUR of flood damage. It is the rule of the loss model, not a
    /// second run of the season: what the work itself changes is not in it.
    #[func]
    fn economy_exposure(&self, units: PackedInt32Array) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(v) = self.economy_view() else {
            return d;
        };
        let t = &v.m.tables;
        let n = t.products.len();
        let of_unit = v.m.unit_states(v.c.units());
        let mut list: Vec<usize> = units
            .as_slice()
            .iter()
            .filter_map(|u| of_unit.get(usize::try_from(*u).ok()?).copied().flatten())
            .collect();
        list.sort_unstable();
        list.dedup();
        let cells = v.cells();
        let per = v.m.loss_per_missing_percent(v.c.config(), &cells);
        let mut states: Array<VarDictionary> = Array::new();
        for k in list {
            let range = k * n..(k + 1) * n;
            let sum = CellView::sum(cells[range.clone()].iter());
            let mut most: Vec<usize> = range.clone().collect();
            most.sort_by(|a, b| per[*b].total_cmp(&per[*a]));
            let mut x = VarDictionary::new();
            x.set("name", &GString::from(t.states[k].name.as_str()));
            use economy2::shock::{FLOOD, SHORTAGE, WATER};
            x.set("lost_water", sum.loss[SHORTAGE] + sum.loss[WATER]);
            x.set("lost_flood", sum.loss[FLOOD]);
            x.set("per_percent", per[range].iter().sum::<f64>());
            let names: PackedStringArray = most
                .iter()
                .take(3)
                .filter(|c| per[**c] > 0.0)
                .map(|c| name(&t.products[c % n]))
                .collect();
            x.set("most", &names);
            states.push(&x);
        }
        d.set("states", &states);
        d.set("per_damage", view::loss_per_damage(v.c.config()));
        d
    }
}

impl UpstreamActions {
    fn economy_view(&self) -> Option<Season<'_>> {
        let (c, m, r) = self.economy2()?;
        let s = c.state().economy2.as_deref()?;
        Some(Season { c, m, r, s })
    }
}
