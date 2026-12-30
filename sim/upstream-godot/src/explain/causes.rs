//! The chain of causes: one page per question ([`cause`]), with links to the pages of its causes.
//!
//! A page is named by a short id, `kind` or `kind:unit` (`shortage:12`, `flow:12`), so the front end
//! keeps a trail of ids and asks for the page again after a load. The kinds:
//!
//! | id | question | its parts |
//! |---|---|---|
//! | `approval` | why the approval moved | the contributions of the turn, in points |
//! | `shortage`, `shortage:u` | who went short, and at which source | missing water, m3 |
//! | `river:u`, `reservoir:u`, `wells:u`, `spring:u` | what the source gave, and to whom | |
//! | `flow:u` | why the river carries more or less than usual | the water balance above `u`, m3/s |
//! | `use:u` | who takes water above `u` | withdrawals, m3 |
//! | `rain:u`, `snow:u`, `evap:u`, `ground:u` | one term of that balance | |
//! | `warming:u` | what the warming adds | |
//! | `disease`, `disease:u`, `flood`, `flood:u` | sick people, a flooded town | |
//! | `prices`, `price:k` | why works cost more or less than at the prices of 2020, by kind `k` of `projects.toml` | percent |
//! | `loss`, `loss:c` | output that the economy lost, by cell `c` of the economic model (state and industry) | million EUR |
//!
//! `travel` (why people travel more or less than a year ago) starts no chain of its own: the tab "Travel this season" leads to it,
//! and to `ticket` and `state_tickets` (what the flat-rate tickets do and what is known about them). Without
//! the model of the tickets it leads to `ticket_history`: why the game does not simulate what they do.
//!
//! The parts of `flow` follow from the closed water balance ([`upstream_sim::water_balance`]): the
//! difference of the river's flow to the usual one is the sum of the differences of all other terms.
//! The player sees the terms that are known ([`super::fog`]); what is left of the measured
//! difference is named as not explained, with what would measure it. Nothing else is called a cause:
//! for disease, where the simulation gives no split, the page lists conditions and says so.

pub(super) mod avalanche;
mod outage;
pub(super) mod prices;
pub(super) mod ticket;
pub(super) mod transport;
pub(super) mod travel;

use std::collections::BTreeMap;

use upstream_game::{
    data::Driver,
    economy2::{
        self, Losses,
        shock::{CAUSES, ELECTRICITY, FLOOD, SHORTAGE, TRANSPORT},
    },
    groups,
    state::SEASONS_PER_YEAR,
};
use upstream_sim::{
    observe::stations::Measurand,
    quality::sources::TreatmentLevel as SewageLevel,
    water_balance::{AreaBalance, UnitLedger},
    water_use::Sector,
};

use super::{
    Ctx, against_usual, flow_text,
    fog::Source,
    mm_text, percent, place,
    record::{Place, PlaceKind, Why, sector_word},
    signed, volume_text,
};
use crate::water::TreatmentLevel;

/// Links shown for one kind of cause (the largest first).
const MOST: usize = 6;
/// Part of a difference below which it is not worth a line.
const SMALL: f64 = 0.02;

/// A number of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub label: String,
    pub value: String,
    pub source: Source,
}

/// One cause on a page: a number, and the page that explains it.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    /// Id of the page behind it, empty when the chain ends here.
    pub id: String,
    pub text: String,
    pub value: String,
    /// Part of the whole the page explains (negative: it works against it); `None` for a condition
    /// without a share.
    pub share: Option<f64>,
    pub source: Source,
    /// Units the map shows for it.
    pub units: Vec<usize>,
    /// A window or tool instead of a page (`window:budget`, `tool:wells`, `law:health`,
    /// `climate`), empty for none.
    pub open: String,
}

/// What is not known, and what would measure it.
#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    pub text: String,
    pub open: String,
}

/// A page of the chain of causes.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub id: String,
    pub kicker: String,
    pub title: String,
    pub text: String,
    pub figures: Vec<Figure>,
    pub links: Vec<Link>,
    /// The rules behind the page and what each rests on: name, kind of evidence.
    pub evidence: Vec<(String, String)>,
    /// What remains unexplained, empty when the parts add up.
    pub rest: String,
    pub needs: Vec<Need>,
    pub units: Vec<usize>,
    /// An order or window that acts on it, with its label.
    pub act: Vec<Need>,
}

/// The page `id`, `None` for an unknown id or one without data this season.
pub fn cause(ctx: &Ctx, id: &str) -> Option<Page> {
    if id.starts_with("outage") {
        return outage::page(ctx, id);
    }
    if id == "prices" || id.starts_with("price:") {
        return prices::page(ctx, id);
    }
    let (kind, unit) = match id.split_once(':') {
        Some((k, u)) => (k, Some(u.parse::<usize>().ok()?)),
        None => (id, None),
    };
    if kind != "loss" && unit.is_some_and(|u| u >= ctx.campaign.units()) {
        return None;
    }
    let b = Builder { ctx, id };
    let mut page = match (kind, unit) {
        ("approval", None) => b.approval(),
        ("shortage", None) => b.shortage(),
        ("shortage", Some(u)) => b.shortage_of(u),
        ("river", Some(u)) => b.source(PlaceKind::River, u),
        ("wells", Some(u)) => b.source(PlaceKind::Wells, u),
        ("spring", Some(u)) => b.source(PlaceKind::Spring, u),
        ("reservoir", Some(u)) => b.source(PlaceKind::Reservoir, u),
        ("flow", Some(u)) => b.flow(u),
        ("use", Some(u)) => b.uses(u),
        ("rain", Some(u)) => b.rain(u),
        ("snow", Some(u)) => b.snow(u),
        ("evap", Some(u)) => b.evaporation(u),
        ("ground", Some(u)) => b.ground(u),
        ("warming", Some(u)) => b.warming(u),
        ("disease", None) => b.disease(),
        ("disease", Some(u)) => b.disease_of(u),
        ("flood", None) => b.floods(),
        ("flood", Some(u)) => b.flood_of(u),
        ("loss", None) => b.loss(&LossView::new(ctx)?),
        ("loss", Some(c)) => b.loss_of(&LossView::new(ctx)?, c),
        ("transport", None) => transport::page(&b),
        ("travel", None) => travel::page(&b),
        ("ticket", None) => ticket::page(&b),
        ("state_tickets", None) => ticket::states(&b),
        ("ticket_history", None) => ticket::history(&b),
        ("avalanche", None) => avalanche::page(&b),
        _ => None,
    }?;
    // A law against it that a government without the player gave up.
    let against = match kind {
        "shortage" | "use" => "drought",
        "disease" => "outbreak",
        "flood" => "flood",
        _ => "",
    };
    if let Some(f) = ctx.campaign.fell_against(against) {
        let key = if f.repealed {
            "law_fell"
        } else {
            "law_weakened"
        };
        let values = [("law", f.law), ("camps", f.camps), ("when", f.when)];
        let values: Vec<_> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
        page.text = format!("{} {}", page.text, ctx.text(key, &values));
    }
    Some(page)
}

/// The pages that start a chain this season: shortage, large outages, floods, disease, losses of the economy, closed transport links, avalanche danger, approval.
pub fn roots(ctx: &Ctx) -> Vec<Page> {
    [
        "shortage",
        "outage",
        "flood",
        "disease",
        "loss",
        "transport",
        "avalanche",
        "approval",
    ]
    .iter()
    // Slow lines alone are no question of the season: snow slows some in every winter.
    .filter(|id| **id != "transport" || transport::has_closed(ctx))
    .filter_map(|id| cause(ctx, id))
    .collect()
}

/// The id of the page behind a driver or event of the approval, with the window that shows it when
/// it has no page.
fn approval_target(cause: &groups::Cause) -> (&'static str, &'static str) {
    use groups::Cause;
    match cause {
        Cause::Driver(d) => match d {
            Driver::ShortageHousehold
            | Driver::ShortageRural
            | Driver::ShortageFarm
            | Driver::ShortageIndustry => ("shortage", ""),
            Driver::Health => ("disease", ""),
            Driver::Debt | Driver::Condition => ("", "window:budget"),
            Driver::EnergyPrice | Driver::RiverStress | Driver::HydroLoss | Driver::ImportShare => {
                ("", "window:energy")
            }
            Driver::FoodPrice | Driver::FarmIncome => ("", "window:food"),
            Driver::Ecology => ("", "view:ecology"),
            Driver::Prosperity => ("", ""),
        },
        Cause::Policy(_) => ("", "window:law"),
        Cause::Event(e) if e == "flood damage" => ("flood", ""),
        Cause::Event(e) if e == "Day Zero countdown" => ("shortage", ""),
        Cause::Event(_) | Cause::Reversion | Cause::Clamp => ("", ""),
    }
}

fn cause_exists(ctx: &Ctx, id: &str) -> bool {
    cause(ctx, id).is_some()
}

/// Million EUR of a loss: one decimal below ten.
fn meur(x: f64) -> String {
    if x.abs() < 10.0 {
        format!("{:.1}", x + 0.0)
    } else {
        format!("{x:.0}")
    }
}

fn kind_word(kind: PlaceKind) -> &'static str {
    match kind {
        PlaceKind::River => "river",
        PlaceKind::Wells => "wells",
        PlaceKind::Spring => "spring",
        PlaceKind::Reservoir => "reservoir",
        PlaceKind::Outside => "outside",
    }
}

fn why_key(why: Why) -> &'static str {
    match why {
        Why::Permit => "why.permit",
        Why::NoSupply => "why.no_supply",
        Why::Dry => "why.dry",
        Why::MinimumFlow => "why.minimum_flow",
        Why::Intake => "why.intake",
        Why::Shared => "why.shared",
        Why::Outranked => "why.outranked",
        Why::Pipe => "why.pipe",
        Why::Treatment => "why.treatment",
        Why::Power => "why.power",
        Why::OwnSupply => "why.own_supply",
    }
}

/// A term of the balance of a catchment against the usual season.
struct Term {
    key: &'static str,
    page: &'static str,
    m3: f64,
    source: Source,
}

/// Terms of the water balance of `now` against `usual` above a river station, m3: how much more
/// (positive) or less the river carries because of each. Their sum is the difference of the outflow.
fn flow_terms(now: &AreaBalance, usual: &AreaBalance) -> [(&'static str, &'static str, f64); 7] {
    let d = |f: fn(&AreaBalance) -> f64| f(now) - f(usual);
    [
        ("rain", "rain", d(|b| b.flows.precipitation())),
        ("snow", "snow", -d(|b| b.change.snow + b.change.ice)),
        ("evaporation", "evap", -d(|b| b.flows.to_air())),
        (
            "ground",
            "ground",
            -d(|b| b.change.soil + b.change.groundwater - b.groundwater_in + b.groundwater_out),
        ),
        (
            "lakes",
            "",
            -d(|b| b.change.lakes + b.change.rivers - b.flows.added),
        ),
        ("abroad", "", d(|b| b.flows.boundary + b.river_in)),
        (
            "use",
            "use",
            -d(|b| b.flows.withdrawn() - b.flows.returned - b.tunnel_in + b.tunnel_out),
        ),
    ]
}

/// Least loss of output with a page, million EUR in a season.
const LEAST_LOSS_MEUR: f64 = 1.0;

/// The losses of the last season with the names of the economic model.
pub(super) struct LossView<'a> {
    pub products: &'a [String],
    pub states: Vec<&'a str>,
    pub losses: &'a Losses,
    /// False: a year of the record, whose output does not change.
    pub active: bool,
    /// Missing deliveries of a failed firm: `(cell, name of the firm, million EUR)`.
    pub firms: Vec<(usize, String, f64)>,
}

/// The season lies in the years of the table of the industries; earlier industries are in no table.
fn has_structure(ctx: &Ctx) -> Option<bool> {
    let quarter = &ctx.outcome.turn.economy2.as_ref()?.quarter;
    let year = economy2::cycle::quarter_index(quarter)?.div_euclid(SEASONS_PER_YEAR as i32);
    Some(ctx.campaign.economy_structure_year()? <= year)
}

impl<'a> LossView<'a> {
    fn new(ctx: &Ctx<'a>) -> Option<Self> {
        let model = economy2::model(ctx.campaign.config())?;
        if !has_structure(ctx)? {
            return None;
        }
        let report = ctx.outcome.turn.economy2.as_ref()?;
        let losses = report.losses.as_ref()?;
        let size = losses.total_meur.abs().max(losses.direct_meur);
        // The firm that failed is the one before the successor of today.
        let generation = ctx.campaign.state().economy2.as_deref();
        let firms = losses
            .firms
            .iter()
            .filter(|f| f.1 < model.tables.firms.len())
            .map(|(cell, firm, x)| {
                let now = generation.and_then(|s| s.firms.generation.get(*firm).copied());
                let before = now.unwrap_or(0).saturating_sub(1);
                (*cell, model.firm_name(*firm, before).0, *x)
            })
            .collect();
        (size >= LEAST_LOSS_MEUR).then(|| Self {
            firms,
            products: &model.tables.products,
            states: model
                .tables
                .states
                .iter()
                .map(|s| s.name.as_str())
                .collect(),
            losses,
            active: report.active,
        })
    }

    fn named(&self, cell: usize) -> bool {
        self.losses.cells.iter().any(|c| c.0 == cell)
    }
}

/// Labels of the causes, in the order of `economy2::shock`.
const LOSS_FIGURES: [&str; CAUSES] = [
    "figure.loss_flood",
    "figure.loss_shortage",
    "figure.loss_electricity",
    "figure.loss_water",
    "figure.loss_input",
    "figure.loss_orders",
    "figure.loss_foreign",
    "figure.loss_firm",
    "figure.loss_transport",
];

pub(super) struct Builder<'a, 'b> {
    pub(super) ctx: &'b Ctx<'a>,
    pub(super) id: &'b str,
}

impl Builder<'_, '_> {
    fn page(&self, kind: &str, values: &[(&str, &str)], units: Vec<usize>) -> Page {
        let t = |part: &str| self.ctx.text(&format!("{kind}.{part}"), values);
        Page {
            id: self.id.to_string(),
            kicker: t("kicker"),
            title: t("title"),
            text: t("text"),
            figures: Vec::new(),
            links: Vec::new(),
            evidence: Vec::new(),
            rest: String::new(),
            needs: Vec::new(),
            units,
            act: Vec::new(),
        }
    }

    fn figure(&self, key: &str, value: Option<String>, source: Source) -> Figure {
        let known = value.is_some() && source.known();
        Figure {
            label: self.ctx.text(key, &[]),
            value: match value {
                Some(v) if known => v,
                _ => self.ctx.text("not_known", &[]),
            },
            source: if known { source } else { Source::Unknown },
        }
    }

    fn need(&self, key: &str) -> Need {
        let open = match key {
            "need.model" | "need.downscaling" | "need.surveillance" | "need.treaty" => {
                "window:research"
            }
            _ => "tool:station",
        };
        Need {
            text: self.ctx.text(key, &[]),
            open: open.to_string(),
        }
    }

    fn act(&self, key: &str, open: &str) -> Need {
        Need {
            text: self.ctx.text(key, &[]),
            open: open.to_string(),
        }
    }

    fn list(&self, mask: &[bool]) -> Vec<usize> {
        (0..mask.len()).filter(|u| mask[*u]).collect()
    }

    fn balance(&self, ledger: &UnitLedger, mask: &[bool]) -> AreaBalance {
        ledger.area(&self.ctx.game.package().reaches, mask)
    }

    /// The season and the usual season in the catchment above `unit`.
    fn above(&self, unit: usize) -> (Vec<bool>, AreaBalance, Option<AreaBalance>) {
        let mask = self.ctx.above(unit);
        let now = self.balance(&self.ctx.water.ledger, &mask);
        let usual = self.ctx.usual.as_ref().map(|n| self.balance(n, &mask));
        (mask, now, usual)
    }

    /// A depth of the season beside the usual one.
    fn depth(
        &self,
        key: &str,
        (now, usual): (&AreaBalance, Option<&AreaBalance>),
        of: fn(&AreaBalance) -> f64,
        source: Source,
    ) -> Figure {
        let mut value = mm_text(now.mm(of(now)));
        if let Some(n) = usual {
            value = self.ctx.text(
                "with_usual",
                &[("now", &value), ("usual", &mm_text(n.mm(of(n))))],
            );
        }
        self.figure(key, Some(value), source)
    }

    fn own(&self, u: usize) -> bool {
        self.ctx.campaign.ownership().is_own(u)
    }

    // ----- approval -------------------------------------------------------------------------

    fn approval(&self) -> Option<Page> {
        let why = &self.ctx.outcome.turn.why;
        let delta = why.mean_after - why.mean_before;
        let mut page = self.page(
            "approval",
            &[
                (
                    "moved",
                    &self.ctx.text(
                        if delta < -0.5 {
                            "approval.fell"
                        } else if delta > 0.5 {
                            "approval.rose"
                        } else {
                            "approval.stayed"
                        },
                        &[],
                    ),
                ),
                ("before", &format!("{:.0}", why.mean_before)),
                ("after", &format!("{:.0}", why.mean_after)),
            ],
            Vec::new(),
        );
        let mut parts: Vec<_> = why.country.iter().collect();
        parts.sort_by(|a, b| b.points.abs().total_cmp(&a.points.abs()));
        let whole: f64 = parts.iter().map(|c| c.points.abs()).sum();
        let mut named = 0.0;
        for c in parts.into_iter().filter(|c| c.points.abs() >= 0.05) {
            named += c.points;
            let (id, open) = approval_target(&c.cause);
            let mut text = crate::actions_api::cause_text(&c.cause, self.ctx.campaign.config());
            if let Some(f) = text.get(..1).map(str::to_uppercase) {
                text.replace_range(..1, &f);
            }
            // A page that does not exist this season (no unit short, no flood) is no link.
            let id = if id.is_empty() || cause(self.ctx, id).is_none() {
                ""
            } else {
                id
            };
            page.links.push(Link {
                id: id.into(),
                text,
                value: self
                    .ctx
                    .text("points", &[("n", &signed(c.points, |p| format!("{p:.1}")))]),
                share: Some(c.points / whole.max(1e-9)),
                source: Source::Books,
                units: Vec::new(),
                open: open.into(),
            });
        }
        if (delta - named).abs() >= 0.1 {
            page.rest = self.ctx.text(
                "approval.rest",
                &[("n", &signed(delta - named, |p| format!("{p:.1}")))],
            );
        }
        page.act.push(self.act("act.budget", "window:budget"));
        Some(page)
    }

    // ----- losses of the economy --------------------------------------------------------------

    /// Industry and state of a cell of the economic model.
    fn cell_names<'v>(&self, v: &'v LossView, cell: usize) -> Option<(String, &'v str)> {
        let product = v.products.get(cell % v.products.len().max(1))?;
        let state = v.states.get(cell / v.products.len().max(1))?;
        Some((self.ctx.text(&format!("industry.{product}"), &[]), state))
    }

    fn loss_figures(&self, causes: &[f64; CAUSES], page: &mut Page) {
        for (key, x) in LOSS_FIGURES.iter().zip(causes) {
            if x.abs() >= 0.05 {
                let value = self.ctx.text("meur", &[("n", &meur(*x))]);
                page.figures
                    .push(self.figure(key, Some(value), Source::Estimated));
            }
        }
    }

    fn cell_link(&self, v: &LossView, key: &str, cell: usize, x: f64, all: f64) -> Option<Link> {
        let (industry, state) = self.cell_names(v, cell)?;
        Some(Link {
            id: if v.named(cell) {
                format!("loss:{cell}")
            } else {
                String::new()
            },
            text: self
                .ctx
                .text(key, &[("industry", &industry), ("state", state)]),
            value: self.ctx.text("meur", &[("n", &meur(x))]),
            share: (all > 0.0).then(|| x / all),
            source: Source::Estimated,
            units: Vec::new(),
            open: String::new(),
        })
    }

    /// What floods, shortages and outages cost the economy, and which industries.
    pub(super) fn loss(&self, v: &LossView) -> Option<Page> {
        let l = v.losses;
        let (total, direct) = (meur(l.total_meur), meur(l.direct_meur));
        let values = [("total", total.as_str()), ("direct", direct.as_str())];
        let mut page = self.page("loss", &values, Vec::new());
        if l.direct_meur < 0.05 {
            page.text = self.ctx.text("loss.after", &values);
        }
        if l.total_meur < 0.0 {
            let n = meur(-l.total_meur);
            page.text = self.ctx.text("loss.gain", &[("n", &n)]);
        }
        if !v.active {
            page.text = format!("{} {}", page.text, self.ctx.text("loss.shadow", &[]));
        }
        self.loss_figures(&l.causes(), &mut page);
        let sum = |p: &[f64; CAUSES]| p.iter().sum::<f64>();
        let mut rest = l.total_meur;
        for (cell, parts) in l.cells.iter().filter(|c| sum(&c.1) > 0.0).take(MOST) {
            rest -= sum(parts);
            page.links
                .extend(self.cell_link(v, "loss.cell", *cell, sum(parts), l.total_meur));
        }
        if rest.abs() >= 0.05 {
            page.rest = self.ctx.text("loss.others", &[("n", &meur(rest))]);
        }
        Some(page)
    }

    /// Why one industry of a state lost output: its own closures, the suppliers that failed, missing orders.
    pub(super) fn loss_of(&self, v: &LossView, cell: usize) -> Option<Page> {
        let (_, parts) = v.losses.cells.iter().find(|c| c.0 == cell)?;
        let (industry, state) = self.cell_names(v, cell)?;
        let total: f64 = parts.iter().sum();
        let n = meur(total.abs());
        let values = [
            ("industry", industry.as_str()),
            ("state", state),
            ("n", n.as_str()),
        ];
        let mut page = self.page("loss_of", &values, Vec::new());
        if total < 0.0 {
            page.text = self.ctx.text("loss_of.gain", &values);
        }
        self.loss_figures(parts, &mut page);
        let all: f64 = parts.iter().map(|x| x.abs()).sum();
        for (cause, id, key) in [
            (FLOOD, "flood", "link.loss_flood"),
            (SHORTAGE, "shortage", "link.loss_shortage"),
            (ELECTRICITY, "outage", "link.loss_outage"),
            (TRANSPORT, "transport", "link.loss_transport"),
        ] {
            if parts[cause] >= 0.05 && cause_exists(self.ctx, id) {
                page.links.push(Link {
                    id: id.into(),
                    text: self.ctx.text(key, &[]),
                    value: self.ctx.text("meur", &[("n", &meur(parts[cause]))]),
                    share: Some(parts[cause] / all),
                    source: Source::Estimated,
                    units: Vec::new(),
                    open: String::new(),
                });
            }
        }
        let (suppliers, mut rest) = v.losses.suppliers(cell);
        for (k, (supplier, x)) in suppliers.iter().enumerate() {
            if k < MOST {
                page.links
                    .extend(self.cell_link(v, "link.supplier", *supplier, *x, all));
            } else {
                rest += x;
            }
        }
        for (_, firm, x) in v.firms.iter().filter(|f| f.0 == cell).take(MOST) {
            page.links.push(Link {
                id: String::new(),
                text: self.ctx.text("link.supplier_firm", &[("firm", firm)]),
                value: self.ctx.text("meur", &[("n", &meur(*x))]),
                share: Some(x / all.max(1e-9)),
                source: Source::Estimated,
                units: Vec::new(),
                open: String::new(),
            });
        }
        // The products whose imports did not arrive (`foreign.rs`).
        let imports = v.losses.imports.iter().filter(|i| i.0 == cell);
        for (_, product, x) in imports.take(MOST) {
            let Some(code) = v.products.get(*product) else {
                continue;
            };
            let industry = self.ctx.text(&format!("industry.{code}"), &[]);
            page.links.push(Link {
                id: String::new(),
                text: self.ctx.text("link.import", &[("industry", &industry)]),
                value: self.ctx.text("meur", &[("n", &meur(*x))]),
                share: Some(x / all.max(1e-9)),
                source: Source::Estimated,
                units: Vec::new(),
                open: String::new(),
            });
        }
        if rest >= 0.05 {
            page.rest = self.ctx.text("loss_of.others", &[("n", &meur(rest))]);
        }
        Some(page)
    }

    // ----- water supply ---------------------------------------------------------------------

    /// Missing water by unit, the largest first (the player's units).
    fn short_units(&self) -> Vec<(usize, f64, f64)> {
        let mut by: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for c in &self.ctx.water.uses.claims {
            let e = by.entry(c.unit).or_default();
            e.0 += c.requested_m3;
            e.1 += c.short_m3();
        }
        let mut v: Vec<_> = by
            .into_iter()
            .filter(|(u, (asked, short))| self.own(*u) && *short > 0.001 * asked)
            .map(|(u, (asked, short))| (u, asked, short))
            .collect();
        v.sort_by(|a, b| b.2.total_cmp(&a.2));
        v
    }

    fn shortage(&self) -> Option<Page> {
        let list = self.short_units();
        let missing: f64 = list.iter().map(|x| x.2).sum();
        if list.is_empty() {
            return None;
        }
        let asked = self.ctx.outcome.supply.requested_m3();
        let mut page = self.page(
            "shortage",
            &[
                ("volume", &volume_text(missing)),
                ("share", &percent(missing / asked.max(1e-9))),
                ("n", &list.len().to_string()),
            ],
            list.iter().map(|x| x.0).collect(),
        );
        for (u, asked, short) in list.iter().take(MOST) {
            page.links.push(Link {
                id: format!("shortage:{u}"),
                text: self.ctx.text(
                    "shortage.unit",
                    &[
                        ("place", &place(*u)),
                        ("share", &percent(1.0 - short / asked)),
                    ],
                ),
                value: volume_text(*short),
                share: Some(short / missing),
                source: Source::Books,
                units: vec![*u],
                open: String::new(),
            });
        }
        if list.len() > MOST {
            let rest: f64 = list[MOST..].iter().map(|x| x.2).sum();
            page.rest = self.ctx.text(
                "shortage.others",
                &[
                    ("n", &(list.len() - MOST).to_string()),
                    ("volume", &volume_text(rest)),
                ],
            );
        }
        page.act.push(self.act("act.supply", "window:supply"));
        Some(page)
    }

    fn shortage_of(&self, unit: usize) -> Option<Page> {
        let claims: Vec<_> = self
            .ctx
            .water
            .uses
            .claims
            .iter()
            .filter(|c| c.unit == unit && self.own(unit))
            .collect();
        let missing: f64 = claims.iter().map(|c| c.short_m3()).sum();
        let asked: f64 = claims.iter().map(|c| c.requested_m3).sum();
        if missing <= 0.0 {
            return None;
        }
        let mut page = self.page(
            "shortage_of",
            &[
                ("place", &place(unit)),
                ("volume", &volume_text(missing)),
                ("asked", &volume_text(asked)),
                ("share", &percent(1.0 - missing / asked.max(1e-9))),
            ],
            vec![unit],
        );
        let mut reasons: BTreeMap<(Why, Option<Place>), f64> = BTreeMap::new();
        for c in &claims {
            if c.short_m3() > 0.0 {
                page.figures.push(Figure {
                    label: {
                        let w = sector_word(c.sector);
                        w[..1].to_uppercase() + &w[1..]
                    },
                    value: self.ctx.text(
                        "delivered",
                        &[("share", &percent(c.delivered_m3 / c.requested_m3))],
                    ),
                    source: Source::Books,
                });
            }
            for (w, p, m3) in &c.reasons {
                *reasons.entry((*w, *p)).or_default() += m3;
            }
        }
        // Works of the town do not help the people with a supply of their own.
        let own = reasons.keys().all(|(why, _)| *why == Why::OwnSupply);
        let mut reasons: Vec<_> = reasons.into_iter().collect();
        reasons.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut named = 0.0;
        for ((why, from), m3) in reasons.into_iter().take(MOST) {
            named += m3;
            let source_word = from.map_or(String::new(), |p| {
                self.ctx.text(
                    &format!("source.{}", kind_word(p.kind)),
                    &[("place", &place(p.unit))],
                )
            });
            let (id, units) = match from {
                Some(p) if p.inside() => {
                    (format!("{}:{}", kind_word(p.kind), p.unit), vec![p.unit])
                }
                _ if why == Why::Power => ("outage".into(), vec![unit]),
                _ => (String::new(), vec![unit]),
            };
            let open = match why {
                Why::Permit | Why::MinimumFlow | Why::Outranked => "window:law",
                Why::NoSupply | Why::Intake => "tool:wells",
                Why::Pipe => "tool:pipeline",
                Why::Treatment => "tool:treatment",
                Why::Power => "tool:emergency_power",
                Why::Dry | Why::Shared | Why::OwnSupply => "",
            };
            page.links.push(Link {
                id,
                text: self.ctx.text(why_key(why), &[("source", &source_word)]),
                value: volume_text(m3),
                share: Some(m3 / missing),
                source: Source::Books,
                units,
                open: open.into(),
            });
        }
        if missing - named > SMALL * missing {
            page.rest = self
                .ctx
                .text("rest.volume", &[("volume", &volume_text(missing - named))]);
        }
        if !own {
            page.act.push(self.act("act.wells", "tool:wells"));
            page.act.push(self.act("act.pipeline", "tool:pipeline"));
        }
        Some(page)
    }

    /// What a source gave this season and to whom, and the water behind it.
    fn source(&self, kind: PlaceKind, unit: usize) -> Option<Page> {
        let word = kind_word(kind);
        let mut users: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for d in &self.ctx.water.uses.draws {
            if d.from.unit == unit && d.from.kind == kind {
                *users.entry((d.unit, d.sector as usize)).or_default() += d.m3;
            }
        }
        let taken: f64 = users.values().sum();
        let mut page = self.page(
            word,
            &[("place", &place(unit)), ("volume", &volume_text(taken))],
            vec![unit],
        );
        page.figures
            .push(self.figure("figure.taken", Some(volume_text(taken)), Source::Books));
        let here: Vec<bool> = (0..self.ctx.campaign.units()).map(|u| u == unit).collect();
        let now = self.balance(&self.ctx.water.ledger, &here);
        let usual = self.ctx.usual.as_ref().map(|n| self.balance(n, &here));
        match kind {
            PlaceKind::River | PlaceKind::Reservoir => {
                if kind == PlaceKind::Reservoir {
                    let source = self.ctx.fog.area(Measurand::WaterbodyStorage, &here);
                    page.figures.push(self.figure(
                        "figure.stored",
                        Some(signed(now.change.lakes, volume_text)),
                        source,
                    ));
                    if !source.known() {
                        page.needs.push(self.need("need.lake"));
                    }
                }
                self.push_flow_link(&mut page, unit);
            }
            PlaceKind::Wells | PlaceKind::Spring => {
                let source = self.ctx.fog.modelled();
                page.figures.push(self.depth(
                    "figure.recharge",
                    (&now, usual.as_ref()),
                    |b| b.flows.recharge,
                    source,
                ));
                page.links.push(Link {
                    id: format!("ground:{unit}"),
                    text: self.ctx.text("link.ground", &[("place", &place(unit))]),
                    value: if source.known() {
                        signed(now.change.groundwater, volume_text)
                    } else {
                        self.ctx.text("not_known", &[])
                    },
                    share: None,
                    source,
                    units: vec![unit],
                    open: String::new(),
                });
            }
            PlaceKind::Outside => {}
        }
        let mut users: Vec<_> = users.into_iter().collect();
        users.sort_by(|a, b| b.1.total_cmp(&a.1));
        let shown = users.len().min(4);
        for ((to, sector), m3) in &users[..shown] {
            page.links.push(Link {
                id: String::new(),
                text: self.ctx.text(
                    "link.user",
                    &[
                        ("sector", &sector_word(Sector::ALL[*sector])),
                        ("place", &place(*to)),
                    ],
                ),
                value: volume_text(*m3),
                share: Some(m3 / taken),
                source: Source::Books,
                units: vec![*to],
                open: String::new(),
            });
        }
        if users.len() > shown {
            let rest: f64 = users[shown..].iter().map(|x| x.1).sum();
            page.rest = self.ctx.text(
                "use.others",
                &[
                    ("n", &(users.len() - shown).to_string()),
                    ("volume", &volume_text(rest)),
                ],
            );
        }
        match kind {
            PlaceKind::Wells => page.act.push(self.act("act.wells", "tool:wells")),
            PlaceKind::River => page.act.push(self.act("act.law", "window:law")),
            _ => {}
        }
        Some(page)
    }

    fn push_flow_link(&self, page: &mut Page, unit: usize) {
        let (_, _, usual) = self.above(unit);
        let (q, source) = self.ctx.fog.flow(unit);
        let usual_q = usual.map(|n| n.m3s(n.river_out));
        page.figures.push(self.figure(
            "figure.flow",
            q.map(|q| match usual_q {
                Some(n) => self.ctx.text(
                    "with_usual",
                    &[("now", &flow_text(q)), ("usual", &flow_text(n))],
                ),
                None => flow_text(q),
            }),
            source,
        ));
        page.links.push(Link {
            id: format!("flow:{unit}"),
            text: self.ctx.text("link.flow", &[("place", &place(unit))]),
            value: match (q, usual_q) {
                (Some(q), Some(n)) => against_usual(self.ctx.words, q, n),
                (Some(q), None) => flow_text(q),
                (None, _) => self.ctx.text("not_known", &[]),
            },
            share: None,
            source,
            units: vec![unit],
            open: String::new(),
        });
    }

    // ----- the water above a place ----------------------------------------------------------

    /// How the player knows a term of the balance above a river station, and what would measure it.
    fn term_source(&self, key: &str, mask: &[bool]) -> (Source, &'static str) {
        let fog = &self.ctx.fog;
        match key {
            "rain" => (fog.area(Measurand::Precipitation, mask), "need.rain"),
            "snow" => (fog.area(Measurand::SnowWaterEquivalent, mask), "need.model"),
            "lakes" => (fog.area(Measurand::WaterbodyStorage, mask), "need.lake"),
            "use" => (Source::Books, ""),
            _ => (fog.modelled(), "need.model"),
        }
    }

    fn flow(&self, unit: usize) -> Option<Page> {
        let (mask, now, usual) = self.above(unit);
        let (q, source) = self.ctx.fog.flow(unit);
        let usual_q = usual.as_ref().map(|n| n.m3s(n.river_out));
        let text_key = match (q, usual_q) {
            (Some(_), Some(_)) => "flow",
            (None, _) => "flow_unknown",
            (_, None) => "flow_no_usual",
        };
        let compared = match (q, usual_q) {
            (Some(q), Some(n)) => against_usual(self.ctx.words, q, n),
            _ => String::new(),
        };
        let period = self.ctx.campaign.explain.normals.period.unwrap_or_default();
        let mut page = self.page(
            text_key,
            &[
                ("place", &place(unit)),
                ("compared", &compared),
                ("area", &format!("{:.0}", now.area_km2)),
                ("first", &period.first_year.to_string()),
                ("last", &period.last_year.to_string()),
            ],
            self.list(&mask),
        );
        page.figures
            .push(self.figure("figure.flow_now", q.map(flow_text), source));
        if let Some(n) = usual_q {
            page.figures
                .push(self.figure("figure.flow_usual", Some(flow_text(n)), Source::Model));
        }
        if q.is_none() {
            page.needs.push(self.need("need.gauge"));
        }
        let Some(usual) = usual else {
            return Some(page);
        };
        let mut terms: Vec<Term> = flow_terms(&now, &usual)
            .into_iter()
            .map(|(key, page, m3)| Term {
                key,
                page,
                m3,
                source: self.term_source(key, &mask).0,
            })
            .collect();
        // Withdrawals of neighbours upstream are not in the player's books.
        self.split_foreign_use(&mut terms, &mask);
        let usual_m3 = usual.river_out.abs().max(1e-9);
        let seconds = now.days.max(1) as f64 * 86_400.0;
        let mut named = 0.0;
        let mut unknown: Vec<String> = Vec::new();
        terms.sort_by(|a, b| b.m3.abs().total_cmp(&a.m3.abs()));
        let largest: f64 = terms
            .iter()
            .filter(|t| t.source.known())
            .map(|t| t.m3.abs())
            .fold(0.0, f64::max)
            .max(1e-9);
        for t in &terms {
            if !t.source.known() {
                // Named whatever its size: the size is what the player does not know.
                let (_, need) = self.term_source(t.key, &mask);
                unknown.push(self.ctx.text(&format!("term.{}", t.key), &[]));
                let need = if t.key == "use_abroad" {
                    "need.treaty"
                } else {
                    need
                };
                let need = self.need(need);
                if !page.needs.contains(&need) {
                    page.needs.push(need);
                }
                continue;
            }
            named += t.m3;
            if t.m3.abs() < 0.005 * usual_m3 {
                continue;
            }
            let direction = if t.m3 < 0.0 { "less" } else { "more" };
            page.links.push(Link {
                id: if t.page.is_empty() {
                    String::new()
                } else {
                    format!("{}:{unit}", t.page)
                },
                text: self.ctx.text(&format!("term.{}.{direction}", t.key), &[]),
                value: signed(t.m3 / seconds, flow_text),
                share: Some(t.m3 / largest),
                source: t.source,
                units: self.list(&mask),
                open: String::new(),
            });
        }
        if let Some(q) = q {
            let rest = (q - usual.m3s(usual.river_out)) - named / seconds;
            let noticeable = rest.abs() > SMALL * usual.m3s(usual.river_out).max(q);
            if !unknown.is_empty() {
                page.rest = self.ctx.text(
                    "flow.rest_unknown",
                    &[
                        ("flow", &signed(rest, flow_text)),
                        ("terms", &unknown.join(", ")),
                    ],
                );
            } else if noticeable {
                page.rest = self
                    .ctx
                    .text("flow.rest", &[("flow", &signed(rest, flow_text))]);
            }
        } else if !unknown.is_empty() {
            page.rest = self
                .ctx
                .text("flow.unknown_terms", &[("terms", &unknown.join(", "))]);
        }
        page.act
            .push(self.act("act.diagram", &format!("diagram:{unit}")));
        Some(page)
    }

    fn split_foreign_use(&self, terms: &mut Vec<Term>, mask: &[bool]) {
        let owners = self.ctx.campaign.ownership();
        if !owners.has_foreign() {
            return;
        }
        let abroad: f64 = self
            .ctx
            .water
            .ledger
            .flows
            .iter()
            .enumerate()
            .filter(|(u, _)| mask[*u] && !owners.is_own(*u))
            .map(|(_, f)| f.returned - f.withdrawn())
            .sum();
        if abroad == 0.0 {
            return;
        }
        if let Some(t) = terms.iter_mut().find(|t| t.key == "use") {
            t.m3 -= abroad;
        }
        let known = self.ctx.game.knowledge.owns("data_treaty");
        terms.push(Term {
            key: "use_abroad",
            page: "",
            m3: abroad,
            source: if known {
                Source::Books
            } else {
                Source::Unknown
            },
        });
    }

    fn uses(&self, unit: usize) -> Option<Page> {
        let (mask, now, _) = self.above(unit);
        let mut by: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for d in &self.ctx.water.uses.draws {
            if d.from.inside() && mask[d.from.unit] && self.own(d.unit) {
                *by.entry((d.unit, d.sector as usize)).or_default() += d.m3;
            }
        }
        let total: f64 = by.values().sum();
        let returned: f64 = (0..mask.len())
            .filter(|u| mask[*u] && self.own(*u))
            .map(|u| self.ctx.water.ledger.flows[u].returned)
            .sum();
        let mut page = self.page(
            "use",
            &[
                ("place", &place(unit)),
                ("volume", &volume_text(total)),
                ("flow", &flow_text(now.m3s(total))),
            ],
            self.list(&mask),
        );
        page.figures.push(self.figure(
            "figure.withdrawn",
            Some(self.ctx.text(
                "volume_flow",
                &[
                    ("volume", &volume_text(total)),
                    ("flow", &flow_text(now.m3s(total))),
                ],
            )),
            Source::Books,
        ));
        page.figures.push(self.figure(
            "figure.returned",
            Some(volume_text(returned)),
            Source::Books,
        ));
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by(|a, b| b.1.total_cmp(&a.1));
        let shown = by.len().min(MOST);
        for ((u, s), m3) in &by[..shown] {
            page.links.push(Link {
                id: String::new(),
                text: self.ctx.text(
                    "link.user",
                    &[
                        ("sector", &sector_word(Sector::ALL[*s])),
                        ("place", &place(*u)),
                    ],
                ),
                value: volume_text(*m3),
                share: Some(m3 / total),
                source: Source::Books,
                units: vec![*u],
                open: String::new(),
            });
        }
        if by.len() > shown {
            let rest: f64 = by[shown..].iter().map(|x| x.1).sum();
            page.rest = self.ctx.text(
                "use.others",
                &[
                    ("n", &(by.len() - shown).to_string()),
                    ("volume", &volume_text(rest)),
                ],
            );
        }
        page.act.push(self.act("act.law", "window:law"));
        Some(page)
    }

    /// Link to the page of the warming, with the temperature of the season above `unit`.
    fn warming_link(
        &self,
        unit: usize,
        mask: &[bool],
        now: &AreaBalance,
        usual: Option<&AreaBalance>,
    ) -> Option<Link> {
        self.ctx.game.climate.as_ref()?;
        let source = self.ctx.fog.area(Measurand::Temperature, mask);
        Some(Link {
            id: format!("warming:{unit}"),
            text: self.ctx.text("link.temperature", &[]),
            value: match usual {
                Some(n) if source.known() => self.ctx.text(
                    "degrees",
                    &[(
                        "n",
                        &signed(now.temperature_c - n.temperature_c, |t| format!("{t:.1}")),
                    )],
                ),
                _ => self.ctx.text("not_known", &[]),
            },
            share: None,
            source,
            units: self.list(mask),
            open: String::new(),
        })
    }

    fn rain(&self, unit: usize) -> Option<Page> {
        let (mask, now, usual) = self.above(unit);
        let source = self.ctx.fog.area(Measurand::Precipitation, &mask);
        let of = |b: &AreaBalance| b.mm(b.flows.precipitation());
        let compared = match &usual {
            Some(n) if source.known() => against_usual(self.ctx.words, of(&now), of(n)),
            _ => self.ctx.text("not_known", &[]),
        };
        let mut page = self.page(
            "rain",
            &[("place", &place(unit)), ("compared", &compared)],
            self.list(&mask),
        );
        let pair = (&now, usual.as_ref());
        page.figures.push(self.depth(
            "figure.precipitation",
            pair,
            |b| b.flows.precipitation(),
            source,
        ));
        page.figures
            .push(self.depth("figure.snowfall", pair, |b| b.flows.snowfall, source));
        if !source.known() {
            page.needs.push(self.need("need.rain"));
        }
        if let Some((dt, expected)) = self.warming_of_rain() {
            let known = self.ctx.game.knowledge.owns("climate_downscaling");
            page.links.push(Link {
                id: format!("warming:{unit}"),
                text: self
                    .ctx
                    .text("link.warming_rain", &[("k", &format!("{dt:.1}"))]),
                value: if known {
                    signed(expected, |x| format!("{:.1} %", 100.0 * x))
                } else {
                    self.ctx.text("not_known", &[])
                },
                share: None,
                source: if known {
                    Source::Model
                } else {
                    Source::Unknown
                },
                units: self.list(&mask),
                open: String::new(),
            });
            if !known {
                page.needs.push(self.need("need.downscaling"));
            }
        }
        page.rest = self.ctx.text("rain.rest", &[]);
        Some(page)
    }

    /// Global warming since the reference period, K.
    fn warming_k(&self) -> Option<f64> {
        let c = self.ctx.game.climate.as_ref()?;
        let p = self.ctx.campaign.explain.normals.period.unwrap_or_default();
        c.warming()
            .warming_vs_reference(self.ctx.water.year, (p.first_year, p.last_year))
    }

    /// The warming and the relative change of the season's precipitation that the climate pattern
    /// of the region gives for it.
    fn warming_of_rain(&self) -> Option<(f64, f64)> {
        let dt = self.warming_k()?;
        let months = self.months();
        let units = self.ctx.game.climate.as_ref()?.perturbation();
        let per_k = mean(
            units
                .iter()
                .flat_map(|u| months.map(|m| u.pattern.precipitation_total_per_k[m])),
        )?;
        Some((dt, per_k * dt))
    }

    fn months(&self) -> [usize; 3] {
        let first = self.ctx.water.season.first_month() as usize - 1;
        [0, 1, 2].map(|k| (first + k) % 12)
    }

    fn snow(&self, unit: usize) -> Option<Page> {
        let (mask, now, usual) = self.above(unit);
        let source = self.ctx.fog.area(Measurand::SnowWaterEquivalent, &mask);
        let store = |b: &AreaBalance| b.change.snow + b.change.ice;
        let key = match &usual {
            Some(n) if source.known() => {
                if store(&now) > store(n) {
                    "snow_held"
                } else {
                    "snow_gave"
                }
            }
            _ => "snow",
        };
        let mut page = self.page(key, &[("place", &place(unit))], self.list(&mask));
        let pair = (&now, usual.as_ref());
        page.figures
            .push(self.depth("figure.snowfall", pair, |b| b.flows.snowfall, source));
        page.figures
            .push(self.depth("figure.melt", pair, |b| b.flows.snow_melt, source));
        if now.flows.ice_melt > 0.0 {
            page.figures
                .push(self.depth("figure.ice_melt", pair, |b| b.flows.ice_melt, source));
        }
        page.figures.push(self.depth(
            "figure.snow_change",
            pair,
            |b| b.change.snow + b.change.ice,
            source,
        ));
        if !source.known() {
            page.needs.push(self.need("need.model"));
        }
        page.links
            .extend(self.warming_link(unit, &mask, &now, usual.as_ref()));
        Some(page)
    }

    fn evaporation(&self, unit: usize) -> Option<Page> {
        let (mask, now, usual) = self.above(unit);
        let source = self.ctx.fog.modelled();
        let of = |b: &AreaBalance| b.mm(b.flows.to_air());
        let compared = match &usual {
            Some(n) if source.known() => against_usual(self.ctx.words, of(&now), of(n)),
            _ => self.ctx.text("not_known", &[]),
        };
        let mut page = self.page(
            "evap",
            &[("place", &place(unit)), ("compared", &compared)],
            self.list(&mask),
        );
        page.figures.push(self.depth(
            "figure.evaporation",
            (&now, usual.as_ref()),
            |b| b.flows.to_air(),
            source,
        ));
        if !source.known() {
            page.needs.push(self.need("need.model"));
        }
        page.links
            .extend(self.warming_link(unit, &mask, &now, usual.as_ref()));
        Some(page)
    }

    fn ground(&self, unit: usize) -> Option<Page> {
        let (mask, now, usual) = self.above(unit);
        let source = self.ctx.fog.modelled();
        let mut page = self.page("ground", &[("place", &place(unit))], self.list(&mask));
        let pair = (&now, usual.as_ref());
        page.figures
            .push(self.depth("figure.recharge", pair, |b| b.flows.recharge, source));
        page.figures
            .push(self.depth("figure.baseflow", pair, |b| b.flows.baseflow, source));
        page.figures.push(self.depth(
            "figure.ground_change",
            pair,
            |b| b.change.soil + b.change.groundwater,
            source,
        ));
        if !source.known() {
            page.needs.push(self.need("need.model"));
        }
        let rain = self.ctx.fog.area(Measurand::Precipitation, &mask);
        let of = |b: &AreaBalance| b.mm(b.flows.precipitation());
        page.links.push(Link {
            id: format!("rain:{unit}"),
            text: self.ctx.text("link.rain", &[]),
            value: match &usual {
                Some(n) if rain.known() => against_usual(self.ctx.words, of(&now), of(n)),
                _ => self.ctx.text("not_known", &[]),
            },
            share: None,
            source: rain,
            units: self.list(&mask),
            open: String::new(),
        });
        let wells: f64 = now.flows.from_wells + now.flows.from_springs;
        if wells > 0.0 {
            page.links.push(Link {
                id: format!("use:{unit}"),
                text: self.ctx.text("link.wells", &[]),
                value: volume_text(wells),
                share: None,
                source: Source::Books,
                units: self.list(&mask),
                open: String::new(),
            });
        }
        Some(page)
    }

    fn warming(&self, unit: usize) -> Option<Page> {
        let (mask, now, usual) = self.above(unit);
        let dt = self.warming_k()?;
        let p = self.ctx.campaign.explain.normals.period.unwrap_or_default();
        let months = self.months();
        let local = mean(
            self.ctx
                .game
                .climate
                .as_ref()?
                .perturbation()
                .iter()
                .flat_map(|u| {
                    let g = &u.pattern.pgw;
                    months.map(|m| 0.5 * (g.t_min_per_k[m] + g.t_max_per_k[m]))
                }),
        )? * dt;
        let mut page = self.page(
            "warming",
            &[
                ("place", &place(unit)),
                ("k", &format!("{:.1}", dt + 0.0)),
                ("first", &p.first_year.to_string()),
                ("last", &p.last_year.to_string()),
            ],
            self.list(&mask),
        );
        let degrees = |x: f64| {
            self.ctx
                .text("degrees", &[("n", &signed(x, |t| format!("{t:.1}")))])
        };
        page.figures
            .push(self.figure("figure.global", Some(degrees(dt)), Source::Books));
        let source = self.ctx.fog.area(Measurand::Temperature, &mask);
        let season = usual.as_ref().map(|n| now.temperature_c - n.temperature_c);
        page.figures
            .push(self.figure("figure.season_temperature", season.map(degrees), source));
        let known = self.ctx.game.knowledge.owns("climate_downscaling");
        page.figures.push(self.figure(
            "figure.local_warming",
            Some(degrees(local)),
            if known {
                Source::Model
            } else {
                Source::Unknown
            },
        ));
        if !source.known() {
            page.needs.push(self.need("need.temperature"));
        }
        if !known {
            page.needs.push(self.need("need.downscaling"));
        }
        if let (true, true, Some(s)) = (source.known(), known, season) {
            page.rest = self.ctx.text("warming.rest", &[("n", &degrees(s - local))]);
        }
        page.act.push(self.act("act.climate", "climate"));
        Some(page)
    }

    // ----- disease and floods ---------------------------------------------------------------

    /// People of the unit the player's books count.
    fn people(&self, unit: usize) -> f64 {
        self.ctx
            .game
            .basin()
            .quality
            .as_ref()
            .and_then(|q| q.supply.as_ref())
            .and_then(|s| s.people.get(unit))
            .map_or(0.0, |p| p.public + p.private)
    }

    /// Whether the public supply of the unit is not treated.
    fn untreated(&self, unit: usize) -> bool {
        self.ctx.outcome.treatment.get(unit) == Some(&TreatmentLevel::None)
    }

    fn disease(&self) -> Option<Page> {
        let status = self.ctx.campaign.health_status(self.ctx.game);
        let nodes = &self.ctx.campaign.scape.nodes;
        let mut list: Vec<(usize, f64)> = (0..self.ctx.campaign.units())
            .filter(|u| self.own(*u) && self.people(*u) > 0.0)
            .filter_map(|u| {
                // With surveillance by sick people, else by the people without treated water.
                if status.surveillance {
                    nodes.get(u).map(|n| (u, n.cases))
                } else {
                    self.untreated(u).then(|| (u, self.people(u)))
                }
            })
            .filter(|(_, x)| *x > 0.0)
            .collect();
        if list.is_empty() {
            return None;
        }
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        let total: f64 = list.iter().map(|x| x.1).sum();
        let mut page = self.page(
            if status.surveillance {
                "disease"
            } else {
                "disease_untreated"
            },
            &[("unsafe", &percent(1.0 - self.ctx.outcome.safe_share))],
            list.iter().take(MOST).map(|x| x.0).collect(),
        );
        page.figures.push(self.figure(
            "figure.safe",
            Some(percent(self.ctx.outcome.safe_share)),
            Source::Books,
        ));
        page.figures.push(
            self.figure(
                "figure.cases",
                status
                    .surveillance
                    .then(|| self.ctx.text("people", &[("n", &count_text(total))])),
                Source::Books,
            ),
        );
        for (u, x) in list.iter().take(MOST) {
            page.links.push(Link {
                id: format!("disease:{u}"),
                text: place(*u),
                value: self.ctx.text(
                    if status.surveillance {
                        "disease.sick"
                    } else {
                        "disease.untreated"
                    },
                    &[("n", &count_text(*x))],
                ),
                share: Some(x / total),
                source: Source::Books,
                units: vec![*u],
                open: String::new(),
            });
        }
        if list.len() > MOST {
            let rest: f64 = list[MOST..].iter().map(|x| x.1).sum();
            page.rest = self.ctx.text(
                "disease.others",
                &[
                    ("n", &(list.len() - MOST).to_string()),
                    ("people", &count_text(rest)),
                ],
            );
        }
        if !status.surveillance {
            page.needs.push(self.need("need.surveillance"));
        }
        page.act.push(self.act("act.treatment", "tool:treatment"));
        page.act.push(self.act("act.health_law", "law:health"));
        Some(page)
    }

    fn disease_of(&self, unit: usize) -> Option<Page> {
        let node = self.ctx.campaign.scape.nodes.get(unit)?;
        let people = self.people(unit);
        if people <= 0.0 || node.days == 0 || !self.own(unit) {
            return None;
        }
        let surveillance = self.ctx.campaign.health_status(self.ctx.game).surveillance;
        let mask = self.ctx.above(unit);
        let here: Vec<bool> = (0..mask.len()).map(|u| u == unit).collect();
        let mut page = self.page("disease_of", &[("place", &place(unit))], vec![unit]);
        page.figures.push(self.figure(
            "figure.cases",
            surveillance.then(|| {
                self.ctx.text(
                    "per_thousand",
                    &[("n", &format!("{:.1}", 1000.0 * node.cases / people))],
                )
            }),
            Source::Books,
        ));
        // Part of the cases the model ties to the tap water: the excess of the relative risk.
        let excess = 1.0 - 1.0 / node.relative_risk_mean.max(1.0);
        page.figures.push(self.figure(
            "figure.tap_share",
            surveillance.then(|| percent(excess)),
            self.ctx.fog.modelled(),
        ));
        let lab = self.ctx.fog.area(Measurand::FaecalColiform, &here);
        page.figures.push(self.figure(
            "figure.bacteria_days",
            Some(self.ctx.text(
                "days_of",
                &[
                    ("n", &node.days_microbial_fail.to_string()),
                    ("all", &node.days.to_string()),
                ],
            )),
            if lab == Source::Measured {
                lab
            } else {
                Source::Unknown
            },
        ));
        if !surveillance {
            page.needs.push(self.need("need.surveillance"));
        }
        if lab != Source::Measured {
            page.needs.push(self.need("need.lab"));
        }
        let level = self.ctx.outcome.treatment.get(unit).copied();
        let condition =
            |id: String, key: &str, value: String, units: Vec<usize>, open: &str| Link {
                id,
                text: self.ctx.text(key, &[]),
                value,
                share: None,
                source: Source::Books,
                units,
                open: open.into(),
            };
        page.links.push(condition(
            String::new(),
            if level == Some(TreatmentLevel::None) {
                "disease.no_treatment"
            } else {
                "disease.treatment"
            },
            self.ctx.text(
                &format!("level.{}", level.map_or("none", |l| l.name())),
                &[],
            ),
            vec![unit],
            "tool:treatment",
        ));
        // Sewage that reaches the river above the town untreated.
        if let Some(q) = self
            .ctx
            .game
            .landscape
            .as_ref()
            .and_then(|l| l.quality.as_ref())
        {
            let raw: Vec<(usize, f64)> = (0..mask.len())
                .filter(|u| mask[*u])
                .filter_map(|u| q.plant_summary(u).map(|(p, l)| (u, p, l)))
                .filter(|(_, p, l)| *l == SewageLevel::None && *p > 0.0)
                .map(|(u, p, _)| (u, p))
                .collect();
            if !raw.is_empty() {
                let persons: f64 = raw.iter().map(|x| x.1).sum();
                page.links.push(condition(
                    String::new(),
                    "disease.sewage",
                    self.ctx.text("people", &[("n", &count_text(persons))]),
                    raw.iter().map(|x| x.0).collect(),
                    "tool:wastewater",
                ));
            }
        }
        if self.flood_site(unit).is_some_and(|f| f.1) {
            page.links.push(condition(
                format!("flood:{unit}"),
                "disease.flood",
                String::new(),
                vec![unit],
                "",
            ));
        }
        page.rest = self.ctx.text("disease_of.rest", &[]);
        page.act.push(self.act("act.treatment", "tool:treatment"));
        Some(page)
    }

    /// The flood record of a unit and whether the water overtopped its protection.
    fn flood_site(&self, unit: usize) -> Option<(&upstream_game::summary::FloodSite, bool)> {
        self.ctx
            .outcome
            .summary
            .costs
            .floods
            .iter()
            .find(|f| f.unit == unit)
            .map(|f| (f, f.peak_m3s > f.protection_m3s))
    }

    /// Damage of the floods of the season, million EUR, by unit, largest first.
    fn flooded(&self) -> Vec<(usize, f64)> {
        let mut v: Vec<(usize, f64)> = self
            .ctx
            .outcome
            .turn
            .events
            .iter()
            .filter_map(|e| match e {
                upstream_game::turn::Event::Flood {
                    unit, damage_meur, ..
                } => Some((*unit, *damage_meur)),
                _ => None,
            })
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }

    fn floods(&self) -> Option<Page> {
        let list = self.flooded();
        if list.is_empty() {
            return None;
        }
        let total: f64 = list.iter().map(|x| x.1).sum();
        let mut page = self.page(
            "flood",
            &[
                ("n", &list.len().to_string()),
                ("damage", &format!("{total:.0}")),
            ],
            list.iter().map(|x| x.0).collect(),
        );
        for (u, d) in list.iter().take(MOST) {
            page.links.push(Link {
                id: format!("flood:{u}"),
                text: place(*u),
                value: self.ctx.text("meur", &[("n", &format!("{d:.0}"))]),
                share: Some(d / total.max(1e-9)),
                source: Source::Books,
                units: vec![*u],
                open: String::new(),
            });
        }
        if list.len() > MOST {
            let rest: f64 = list[MOST..].iter().map(|x| x.1).sum();
            page.rest = self.ctx.text(
                "flood.others",
                &[
                    ("n", &(list.len() - MOST).to_string()),
                    ("damage", &format!("{rest:.0}")),
                ],
            );
        }
        page.act
            .push(self.act("act.levees", "tool:flood_protection"));
        Some(page)
    }

    fn flood_of(&self, unit: usize) -> Option<Page> {
        let (site, over) = self.flood_site(unit)?;
        let peak = self.ctx.water.peaks.get(unit)?;
        let (mask, _, _) = self.above(unit);
        let years = site.annual_max.return_period(site.peak_m3s);
        let cap = self
            .ctx
            .campaign
            .config()
            .rules
            .flood
            .max_shown_return_years;
        let years = if years.is_finite() && years <= cap {
            self.ctx.text("years", &[("n", &format!("{years:.0}"))])
        } else {
            self.ctx
                .text("years_beyond", &[("n", &format!("{cap:.0}"))])
        };
        let mut page = self.page(
            if over { "flood_of" } else { "flood_held" },
            &[("place", &place(unit)), ("years", &years)],
            vec![unit],
        );
        // The high-water mark on the walls is seen; the flow belongs to a gauge.
        let here: Vec<bool> = (0..mask.len()).map(|u| u == unit).collect();
        let gauge = self.ctx.fog.area(Measurand::Discharge, &here);
        page.figures
            .push(self.figure("figure.peak", Some(flow_text(site.peak_m3s)), gauge));
        page.figures.push(self.figure(
            "figure.protection",
            Some(flow_text(site.protection_m3s)),
            Source::Books,
        ));
        page.figures
            .push(self.figure("figure.return", Some(years), Source::Seen));
        if !gauge.known() {
            page.needs.push(self.need("need.gauge"));
        }
        let area: f64 = self
            .ctx
            .game
            .package()
            .reaches
            .iter()
            .zip(&mask)
            .filter(|(_, m)| **m)
            .map(|(r, _)| r.area_km2)
            .sum();
        let water = (peak.rain_m3 + peak.melt_m3).max(1e-9);
        for (key, id, m3, m, need) in [
            (
                "flood.rain",
                format!("rain:{unit}"),
                peak.rain_m3,
                Measurand::Precipitation,
                "need.rain",
            ),
            (
                "flood.melt",
                format!("snow:{unit}"),
                peak.melt_m3,
                Measurand::SnowWaterEquivalent,
                "need.model",
            ),
        ] {
            let source = self.ctx.fog.area(m, &mask);
            if !source.known() {
                page.needs.push(self.need(need));
            } else if m3 < 0.01 * water {
                continue;
            }
            page.links.push(Link {
                id,
                text: self
                    .ctx
                    .text(key, &[("days", &super::record::PEAK_DAYS.to_string())]),
                value: if source.known() {
                    mm_text(m3 / (area.max(1e-9) * 1000.0))
                } else {
                    self.ctx.text("not_known", &[])
                },
                share: source.known().then_some(m3 / water),
                source,
                units: self.list(&mask),
                open: String::new(),
            });
        }
        page.rest = self.ctx.text("flood_of.rest", &[]);
        page.act
            .push(self.act("act.levees", "tool:flood_protection"));
        page.act.push(self.act("act.floodplain", "tool:floodplain"));
        Some(page)
    }
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (n, sum) = values.fold((0usize, 0.0), |(n, s), x| (n + 1, s + x));
    (n > 0).then(|| sum / n as f64)
}

/// A number of people: two significant digits from a hundred on.
pub(crate) fn count_text(n: f64) -> String {
    let n = if n >= 100.0 {
        super::two_digits(n)
    } else {
        n.ceil()
    };
    if n >= 1e6 {
        format!("{:.1} million", n / 1e6)
    } else {
        format!("{n:.0}")
    }
}

#[cfg(test)]
pub(super) fn terms_for_test(
    now: &AreaBalance,
    usual: &AreaBalance,
) -> [(&'static str, &'static str, f64); 7] {
    flow_terms(now, usual)
}
