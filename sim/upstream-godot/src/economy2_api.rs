//! Economic model of the front end (`upstream_game::economy2`): the figures of the last season, the states and industries, the
//! firms and the fan of possible futures. Everything is empty when the game does not run the model.

use godot::prelude::*;

use upstream_game::economy2::{self, Report};
use upstream_game::state::SEASONS_PER_YEAR;

use crate::actions::Campaign;
use crate::actions_api::UpstreamActions;

/// The figures of a season for `treasury()`: `active` (false: a shadow of the record), `quarter`, `gap`, `growth` and
/// `record_growth` in percent, `crisis`, confidence of `industry` and `consumers` (tens of points against the mean), `interest` and
/// `unemployment` in points against normal, `gdp_factor`, `potential_factor`, losses `shock_direct` and `shock_loss` and
/// `firm_effect` as shares of output, `water_factor`, `electricity_gwh`, `area_factor`, `jobs` in persons. `water_costs` (after the
/// record): levels of the cost of the water fund against the prices of 2020, in percent above it: `labour`, `construction`, `materials`,
/// `operation`, `offices`; `electricity` where the works of the player follow the prices;
/// `renewal_supply` and `renewal_sewers` in percent of the network a year.
pub(crate) fn report(c: &Campaign, r: &Report) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("active", r.active);
    d.set("quarter", &GString::from(r.quarter.as_str()));
    d.set("gap", r.gap);
    d.set("growth", r.growth);
    if let Some(g) = r.record_growth {
        d.set("record_growth", g);
    }
    d.set("crisis", r.crisis);
    d.set("industry", r.industry_confidence);
    d.set("consumers", r.consumer_confidence);
    d.set("interest", r.interest);
    d.set("unemployment", r.unemployment);
    d.set("gdp_factor", r.gdp_factor);
    d.set("potential_factor", r.potential_factor);
    d.set("shock_direct", r.shock_direct);
    d.set("shock_loss", r.shock_loss);
    d.set("firm_effect", r.firm_effect);
    d.set("water_factor", r.water_factor);
    d.set("electricity_gwh", r.electricity_gwh);
    d.set("area_factor", r.area_factor);
    d.set("jobs", r.state_jobs.iter().sum::<f64>());
    if let Some(w) = &r.water_costs {
        let mut x = VarDictionary::new();
        for (name, level) in [
            ("labour", w.labour),
            ("construction", w.construction),
            ("materials", w.materials),
            ("operation", w.operation),
            ("offices", w.offices),
        ] {
            x.set(name, 100.0 * (level - 1.0));
        }
        let due = economy2::costs::renewal_share(c.config(), c.state().year());
        x.set("renewal_supply", 100.0 * due[0]);
        x.set("renewal_sewers", 100.0 * due[1]);
        if let Some(p) = economy2::work_costs::WorkPrices::new(c.config(), c.state()) {
            x.set("electricity", 100.0 * (p.electricity - 1.0));
        }
        d.set("water_costs", &x);
    }
    d.set("failed_firms", r.failed.len() as i64);
    d.set(
        "crisis_possible",
        economy2::model(c.config()).is_some_and(|m| m.cycle.crisis_chance > 0.0),
    );
    d
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// States and industries of the last season: `states` (`name`, `value_added_meur` a year, `jobs`), `industries` (`product`
    /// code, `output` against its trend, share), `insolvencies` and `births` by section letter (percent of the firms a year).
    #[func]
    fn economy_detail(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((_, m, r)) = self.economy2() else {
            return d;
        };
        let n = m.tables.products.len();
        let mut states: Array<VarDictionary> = Array::new();
        for (k, s) in m.tables.states.iter().enumerate() {
            let mut x = VarDictionary::new();
            x.set("name", &GString::from(s.name.as_str()));
            x.set(
                "value_added_meur",
                r.state_value_added.get(k).copied().unwrap_or(0.0),
            );
            x.set("jobs", r.state_jobs.get(k).copied().unwrap_or(0.0));
            states.push(&x);
        }
        d.set("states", &states);
        let mut industries: Array<VarDictionary> = Array::new();
        for (i, p) in m.tables.products.iter().enumerate() {
            let cells = (0..m.tables.states.len()).map(|s| s * n + i);
            let (sum, weight) = cells.fold((0.0, 0.0), |(a, b), c| {
                (a + r.cells[c] * m.weight[c], b + m.weight[c])
            });
            let mut x = VarDictionary::new();
            x.set("product", &GString::from(p.as_str()));
            x.set("output", if weight > 0.0 { sum / weight } else { 1.0 });
            industries.push(&x);
        }
        d.set("industries", &industries);
        for (name, list) in [("insolvencies", &r.insolvencies), ("births", &r.births)] {
            let mut x = VarDictionary::new();
            for (section, rate) in list {
                x.set(&GString::from(section.to_string().as_str()), *rate);
            }
            d.set(name, &x);
        }
        d
    }

    /// The named firms: `name`, `fictional` (a generated name), `product`, `state`, `share` of its cell, `equity` and `cash` in percent
    /// of the balance sheet (generated firms only: that of a real firm is not known), `source` and `flag` of its size; and `failed` of the last season. The
    /// interface has to say that the future of a real name is simulated: `simulated_from`, the first year of it.
    #[func]
    fn economy_firms(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((c, m, r)) = self.economy2() else {
            return d;
        };
        let Some(s) = c.state().economy2.as_deref() else {
            return d;
        };
        let mut firms: Array<VarDictionary> = Array::new();
        for (i, f) in m.tables.firms.iter().enumerate() {
            let (name, fictional) = m.firm_name(i, s.firms.generation[i]);
            let mut x = VarDictionary::new();
            x.set("name", &GString::from(name.as_str()));
            x.set("fictional", fictional);
            x.set(
                "product",
                &GString::from(m.tables.products[f.product].as_str()),
            );
            x.set(
                "state",
                &GString::from(m.tables.states[f.state].name.as_str()),
            );
            x.set("share", m.firms.named_share[i]);
            // The balance sheet of a real firm is not known: only that of a generated one is shown.
            if fictional && m.firms.named_group[i].is_some() {
                x.set("equity", s.firms.equity[i]);
                x.set("cash", s.firms.cash[i]);
            }
            x.set("source", &GString::from(f.source.as_str()));
            x.set("flag", &GString::from(f.flag.as_str()));
            firms.push(&x);
        }
        d.set("firms", &firms);
        let mut failed: Array<VarDictionary> = Array::new();
        for f in &r.failed {
            let mut x = VarDictionary::new();
            x.set("name", &GString::from(f.name.as_str()));
            x.set("fictional", f.fictional);
            x.set("product", &GString::from(f.product.as_str()));
            x.set("state", &GString::from(f.state.as_str()));
            x.set("share", f.share);
            failed.push(&x);
        }
        d.set("failed", &failed);
        if let Some(g) = c.config().gdp.as_ref() {
            d.set("simulated_from", i64::from(g.projection_start_year()));
        }
        d
    }

    /// Economy abroad: `partners` (`group`, `output` over its trend) and the `count` largest `companies` (`name`, `country`,
    /// `product`, `revenue_meur` of `year`, `output` of its home region over the trend). The size of a company is published, what
    /// happens to it is simulated.
    #[func]
    fn economy_world(&self, count: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((_, m, r)) = self.economy2() else {
            return d;
        };
        let mut partners: Array<VarDictionary> = Array::new();
        let names = m.tables.partners.names.iter().map(String::as_str);
        for group in std::iter::once(economy2::partners::HOME).chain(names) {
            let mut x = VarDictionary::new();
            x.set("group", &GString::from(group));
            x.set("output", m.partner_factor(r, Some(group)));
            partners.push(&x);
        }
        d.set("partners", &partners);
        let mut companies: Array<VarDictionary> = Array::new();
        for w in m.tables.world.iter().take(count.max(0) as usize) {
            let mut x = VarDictionary::new();
            x.set("name", &GString::from(w.name.as_str()));
            x.set("country", &GString::from(w.country.as_str()));
            x.set("product", &GString::from(w.product.as_str()));
            x.set("revenue_meur", w.revenue_meur);
            x.set("year", i64::from(w.year));
            x.set("output", m.partner_factor(r, w.group.as_deref()));
            companies.push(&x);
        }
        d.set("companies", &companies);
        d
    }

    /// The fan of possible futures for `years`: arrays `year` and the quantiles `p05`, `p25`, `p50`, `p75`, `p95` of the yearly
    /// GDP over its trend. A spread, not a forecast; it changes nothing of the campaign.
    #[func]
    fn economy_fan(&self, years: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((c, m, _)) = self.economy2() else {
            return d;
        };
        let st = c.state();
        let Some(s) = st.economy2.as_deref() else {
            return d;
        };
        let per = SEASONS_PER_YEAR as i32;
        let next = st.year() * per + st.season_of_year() as i32;
        let start = c
            .config()
            .gdp
            .as_ref()
            .map_or(next, |g| g.projection_start_year() * per);
        let fan = m.fan(s, next, start, years.clamp(1, 100) as usize);
        let column = |f: fn(&economy2::FanYear) -> f64| {
            PackedFloat64Array::from(fan.iter().map(f).collect::<Vec<f64>>().as_slice())
        };
        d.set("year", &column(|y| f64::from(y.year)));
        d.set("p05", &column(|y| y.p05));
        d.set("p25", &column(|y| y.p25));
        d.set("p50", &column(|y| y.p50));
        d.set("p75", &column(|y| y.p75));
        d.set("p95", &column(|y| y.p95));
        d
    }
}

impl UpstreamActions {
    pub(crate) fn economy2(&self) -> Option<(&Campaign, &economy2::Model, &Report)> {
        let c = self.campaign.as_ref()?;
        let m = economy2::model(c.config())?;
        let r = c.last()?.turn.economy2.as_ref()?;
        Some((c, m, r))
    }
}
