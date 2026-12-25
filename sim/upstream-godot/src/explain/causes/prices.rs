//! Pages of the prices of the player's works: why an order costs more or less than at the prices of 2020
//! (`upstream_game::economy2::work_costs`). `price:k` is the kind of work `k` of `projects.toml`, `prices` the wages and prices
//! behind all of them. There is no page without the economic model and in the years of the record.

use upstream_game::data::ProjectDef;
use upstream_game::economy2::costs::CostYear;
use upstream_game::economy2::work_costs::WorkPrices;

use super::super::{Ctx, percent, signed};
use super::{Builder, Figure, Link, Page};
use crate::explain::fog::Source;

/// Years between the building prices listed on the page `prices`.
const STEP_YEARS: i32 = 10;

pub(in crate::explain) struct PriceView<'a> {
    pub prices: WorkPrices<'a>,
    /// Kinds of work with their index: those of the player.
    pub works: Vec<(usize, &'a ProjectDef)>,
    /// Level of the building price from the output per person alone.
    pub trend: f64,
    pub years: &'a [CostYear],
}

impl<'a> PriceView<'a> {
    pub fn new(ctx: &Ctx<'a>) -> Option<Self> {
        let (cfg, st) = (ctx.campaign.config(), ctx.campaign.state());
        let costs = &st.economy2.as_ref()?.costs;
        let rules = &cfg.economy2.as_ref()?.rules.water_costs;
        let works = cfg.projects.iter().enumerate();
        Some(Self {
            prices: WorkPrices::new(cfg, st)?,
            works: works
                .filter(|(_, d)| st.projects.iter().any(|p| p.def == d.id))
                .collect(),
            trend: costs.building_trend(rules),
            years: &costs.history,
        })
    }
}

/// A level against the prices of 2020: "+12 %".
fn change(level: f64) -> String {
    let p = percent((level - 1.0).abs());
    if p == "0 %" {
        p
    } else {
        signed(level - 1.0, |_| p.clone())
    }
}

/// The page `prices` or `price:k`.
pub(super) fn page(ctx: &Ctx, id: &str) -> Option<Page> {
    let v = PriceView::new(ctx)?;
    let b = Builder { ctx, id };
    match id.split_once(':') {
        None => Some(b.prices(&v)),
        Some((_, k)) => {
            let def = ctx
                .campaign
                .config()
                .projects
                .get(k.parse::<usize>().ok()?)?;
            Some(b.price_of(&v, def))
        }
    }
}

impl Builder<'_, '_> {
    fn level(&self, key: &str, level: f64) -> Figure {
        self.figure(key, Some(change(level)), Source::Estimated)
    }

    fn part(&self, key: &str, level: f64, share: Option<f64>) -> Link {
        Link {
            id: String::new(),
            text: self.ctx.text(key, &[]),
            value: change(level),
            share,
            source: Source::Estimated,
            units: Vec::new(),
            open: String::new(),
        }
    }

    /// Wages and prices against 2020, how the building price moved over the years, and what moved it.
    pub(in crate::explain) fn prices(&self, v: &PriceView) -> Page {
        let n = &v.prices.now;
        let mut page = self.page("prices", &[], Vec::new());
        for (key, x) in [
            ("figure.price_wages", n.labour),
            ("figure.price_building", n.construction),
            ("figure.price_materials", n.materials),
            ("figure.price_electricity", v.prices.electricity),
            ("figure.price_running", n.operation),
        ] {
            page.figures.push(self.level(key, x));
        }
        for y in v.years.iter().filter(|y| y.year % STEP_YEARS == 0) {
            page.figures.push(Figure {
                label: self
                    .ctx
                    .text("figure.price_year", &[("year", &y.year.to_string())]),
                value: change(y.building),
                source: Source::Estimated,
            });
        }
        // Building prices are the trend of the wages times the swings of the prices.
        let swing = n.construction / v.trend;
        let (a, b) = (v.trend.ln(), swing.ln());
        let all = (a.abs() + b.abs()).max(1e-9);
        page.links = vec![
            self.part("link.price_productivity", v.trend, Some(a / all)),
            self.part("link.price_swing", swing, Some(b / all)),
        ];
        for (k, def) in &v.works {
            page.links.push(Link {
                id: format!("price:{k}"),
                text: def.name.clone(),
                value: change(v.prices.of(&def.id).building),
                share: None,
                source: Source::Estimated,
                units: Vec::new(),
                open: String::new(),
            });
        }
        page.act.push(self.act("act.budget", "window:budget"));
        page
    }

    /// Why a kind of work costs more or less: building work and equipment, staff and electricity.
    pub(in crate::explain) fn price_of(&self, v: &PriceView, def: &ProjectDef) -> Page {
        let (n, price) = (&v.prices.now, v.prices.of(&def.id));
        let [equipment, electricity] = v.prices.shares(&def.id);
        let mut page = self.page("price", &[("work", &def.name)], Vec::new());
        page.figures
            .push(self.level("figure.price_order", price.building));
        let base = def.opex_frac_year + def.upkeep_frac_year;
        if base > 0.0 {
            let run =
                def.opex_frac_year * price.operation + def.upkeep_frac_year * price.maintenance;
            page.figures
                .push(self.level("figure.price_run", run / base));
        }
        // Points that each part adds to the change of the cost of building.
        let parts = [
            ("link.price_works", 1.0 - equipment, n.construction),
            ("link.price_equipment", equipment, n.materials),
        ];
        let all: f64 = parts.iter().map(|(_, s, x)| s * (x - 1.0).abs()).sum();
        let mut add = |key: &str, share: f64, level: f64, points: Option<f64>, open: &str| {
            if share <= 0.0 {
                return;
            }
            page.links.push(Link {
                id: if open.is_empty() { "prices" } else { "" }.into(),
                text: self.ctx.text(key, &[("share", &percent(share))]),
                value: change(level),
                share: points,
                source: Source::Estimated,
                units: Vec::new(),
                open: open.into(),
            });
        };
        for (key, share, x) in parts {
            add(key, share, x, Some(share * (x - 1.0) / all.max(1e-9)), "");
        }
        if base > 0.0 {
            let k = electricity * def.opex_frac_year / base;
            add("link.price_staff", 1.0 - k, n.operation, None, "");
            let level = v.prices.electricity;
            add("link.price_power", k, level, None, "window:energy");
        }
        page
    }
}
