//! Simulated news of the campaign (`docs/modules/news.md`): what happens in a season becomes items, whose attention falls at the
//! measured rate. The historic events of the newspaper are another module (`world_events.rs`).
//!
//! **Opt-in** (`regions/<region>/news.toml`). An item reports and changes nothing. One coupling, off by default, lets the news of
//! a season move the confidence of the households in the economic model ([`feedback`]). The day of an item comes from a random
//! stream of its own.

pub mod market_view;
pub mod rules;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::data::Config;
use crate::economy2::{self, cycle};
use crate::market;
use crate::rng;
use crate::state::CountryState;
use crate::summary::SeasonSummary;
use crate::turn::Event;
use crate::voters::coupling;
use rules::{AttentionRules, Kind, Rules};
use upstream_sim::water_use::allocate::Sector;

/// Mixed into the seed of the campaign.
const STREAM: u64 = 0x4E45_5753_2026_1225;
/// The kinds of news that the code can write; the table has the texts of each.
pub const KINDS: [&str; 19] = [
    "flood",
    "shortage",
    "shortage_end",
    "drought",
    "outage",
    "failure",
    "entry",
    "election_won",
    "election_lost",
    "election_held",
    "law",
    "repeal",
    "crisis",
    "crisis_end",
    "prices",
    "food",
    "epidemic",
    "crash",
    "high",
];
pub const WEEKS: usize = 13;
const DAYS: f64 = 91.0;

/// One item. The text is put together from the template of its kind ([`story`]).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    pub id: u32,
    pub kind: String,
    /// Season of the campaign, as `CountryState::season`.
    pub season: u32,
    /// Day of the season with the peak of attention.
    pub day: u32,
    /// Attention at the peak, 0 to 1.
    pub peak: f64,
    /// In the unit of the template.
    pub size: f64,
    pub count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Named firm (index in its table) and its generation. The name is looked up when it is shown, so that the switch to
    /// generated names also covers old saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firm: Option<(u32, u16)>,
    /// A failed firm of the firm network that the firm of the item had a link with (`economy2/chain_view.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<Cause>,
    /// Seasons in a row with this event, this one included (kinds with `repeat`).
    #[serde(default)]
    pub run: u32,
    /// Its text in the list of the kind.
    #[serde(default)]
    pub text: u32,
    /// The newspaper printed it.
    pub printed: bool,
}

/// The failed supplier (or customer) of a firm: a named firm and its generation, looked up when it is shown as [`Item::firm`].
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cause {
    pub supplier: bool,
    pub firm: (u32, u16),
}

/// An event that goes on over seasons (kinds with `repeat`).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct Run {
    /// Last season with the event, and the seasons in a row up to it.
    last: u32,
    length: u32,
    /// Season of the last report in print, and the largest size printed in this run.
    printed: u32,
    worst: f64,
}

/// What persists between seasons (`CountryState::news`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct State {
    rng: u64,
    next_id: u32,
    /// Oldest first.
    pub items: Vec<Item>,
    /// Usual index of a season.
    normal: f64,
    /// Season of the last item, for the kinds with a pause.
    last: BTreeMap<String, u32>,
    crisis: bool,
    #[serde(default)]
    runs: BTreeMap<String, Run>,
}

/// Results of a season.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Report {
    /// Attention to bad news less that to good news, mean of the season, -1 to 1.
    pub index: f64,
    /// The index against the usual one, in standard deviations.
    pub unusual: f64,
    /// Items of the season.
    pub items: u32,
}

/// The finished English texts of an item.
#[derive(Clone, Debug, PartialEq)]
pub struct Story {
    pub label: String,
    pub headline: String,
    pub deck: String,
    pub story: String,
    pub weight: u32,
}

/// What a season has to report before the day is drawn.
struct Fact {
    kind: &'static str,
    size: f64,
    count: u32,
    unit: Option<u32>,
    name: Option<String>,
    firm: Option<(u32, u16)>,
    cause: Option<Cause>,
}

fn fact(kind: &'static str, size: f64) -> Fact {
    Fact {
        kind,
        size,
        count: 1,
        unit: None,
        name: None,
        firm: None,
        cause: None,
    }
}

fn named(kind: &'static str, size: f64, count: usize, name: String) -> Fact {
    Fact {
        count: count as u32,
        name: Some(name),
        ..fact(kind, size)
    }
}

/// Attention `days` after the peak, share of the peak; 0 before it.
pub fn attention(r: &AttentionRules, days: f64) -> f64 {
    if days < 0.0 {
        return 0.0;
    }
    let w = r.fast_weight.get();
    w * 0.5f64.powf(days / r.fast_half_life_days.get())
        + (1.0 - w) * 0.5f64.powf(days / r.slow_half_life_days.get())
}

/// Mean of [`attention`] between two days after the peak (the days before the peak count as 0).
fn mean_attention(r: &AttentionRules, from: f64, to: f64) -> f64 {
    let part = |half: f64| {
        let k = std::f64::consts::LN_2 / half;
        ((-k * from.max(0.0)).exp() - (-k * to.max(0.0)).exp()) / k
    };
    let w = r.fast_weight.get();
    (w * part(r.fast_half_life_days.get()) + (1.0 - w) * part(r.slow_half_life_days.get()))
        / (to - from)
}

impl Rules {
    pub fn kind(&self, id: &str) -> Option<&Kind> {
        self.kind.iter().find(|k| k.id == id)
    }

    /// Attention to `items` in the weeks of `season`: a row per item. The items share the attention of a week when together
    /// they ask for more than all of it.
    pub fn weekly(&self, items: &[Item], season: u32) -> Vec<[f64; WEEKS]> {
        let week = DAYS / WEEKS as f64;
        let mut rows: Vec<[f64; WEEKS]> = items
            .iter()
            .map(|i| {
                let age = f64::from(season) - f64::from(i.season);
                std::array::from_fn(|w| {
                    let from = age * DAYS + w as f64 * week - f64::from(i.day);
                    // Two seasons later nothing is left.
                    if (0.0..=2.0).contains(&age) && from + week > 0.0 {
                        i.peak * mean_attention(&self.attention, from, from + week)
                    } else {
                        0.0
                    }
                })
            })
            .collect();
        for w in 0..WEEKS {
            let all: f64 = rows.iter().map(|r| r[w]).sum();
            if all > 1.0 {
                rows.iter_mut().for_each(|r| r[w] /= all);
            }
        }
        rows
    }
}

/// The texts of an item; `None` for a kind that the table does not have, and for a firm without the economic model. A place
/// stands as `<u12>` for the front end, as in the pages of the chain of causes. A real firm always has the word "(simulated)" behind
/// its name. `industry` gives the name of a product of the economic model.
pub fn story(cfg: &Config, item: &Item, industry: &dyn Fn(&str) -> String) -> Option<Story> {
    let k = cfg.news.as_ref()?.kind(&item.kind)?;
    let t = k.text.get(item.text as usize).or(k.text.first())?;
    let mut name = item.name.clone().unwrap_or_default();
    let (mut next, mut product, mut state) = Default::default();
    if let Some((firm, generation)) = item.firm {
        let m = economy2::model(cfg)?;
        let f = m.tables.firms.get(firm as usize)?;
        let (own, fictional) = m.firm_name(firm as usize, generation);
        name = if fictional {
            own
        } else {
            format!("{own} (simulated)")
        };
        next = m.firm_name(firm as usize, generation + 1).0;
        product = industry(&m.tables.products[f.product]);
        state = m.tables.states[f.state].name.clone();
    }
    let size = if item.size >= 10.0 {
        format!("{:.0}", item.size)
    } else {
        format!("{:.1}", item.size)
    };
    let place = item.unit.map_or(String::new(), |u| format!("<u{u}>"));
    // The failed supplier or customer of the firm, in a sentence behind the story.
    let after = item.cause.and_then(|c| {
        let m = economy2::model(cfg)?;
        m.tables.firms.get(c.firm.0 as usize)?;
        let (own, fictional) = m.firm_name(c.firm.0 as usize, c.firm.1);
        let cause = if fictional {
            own
        } else {
            format!("{own} (simulated)")
        };
        let t = if c.supplier {
            &k.after_supplier
        } else {
            &k.after_customer
        };
        Some(t.as_ref()?.replace("{cause}", &cause))
    });
    let fill = |t: &str| {
        t.replace("{size}", &size)
            .replace("{count}", &item.count.to_string())
            .replace("{place}", &place)
            .replace("{next}", &next)
            .replace("{industry}", &product)
            .replace("{state}", &state)
            .replace("{name}", &name)
    };
    Some(Story {
        label: k.label.clone(),
        headline: fill(&t.headline),
        deck: fill(&t.deck),
        story: match after {
            Some(after) => format!("{} {after}", fill(&t.story)),
            None => fill(&t.story),
        },
        weight: t.weight.unwrap_or(k.weight),
    })
}

/// The text for an item of `size`: of those that fit, the one that the newspaper used longest ago.
fn choose(k: &Kind, items: &[Item], size: f64, goes_on: bool) -> u32 {
    let used = |i: usize| {
        let mine = |x: &Item| x.printed && x.kind == k.id && x.text as usize == i;
        items.iter().rposition(mine).map_or(0, |at| at + 1)
    };
    let fitting = (0..k.text.len()).filter(|i| k.text[*i].fits(size, goes_on));
    fitting.min_by_key(|i| used(*i)).unwrap_or(0) as u32
}

/// The party that forms the government after the last national election, with its percent of the votes.
fn leading(cfg: &Config, st: &CountryState) -> Option<Fact> {
    let s = st.elections.as_ref()?;
    let h = s.last_national()?;
    let party = coupling::name(cfg.voters.as_ref()?, s, h.head, h.at);
    Some(named(
        "election_held",
        100.0 * h.result[h.head],
        1,
        party.to_string(),
    ))
}

/// The facts of the season.
fn facts(
    cfg: &Config,
    st: &CountryState,
    summary: &SeasonSummary,
    events: &[Event],
    economy: Option<&economy2::Report>,
    market: Option<&market::Report>,
    (before, season): (&State, u32),
) -> Vec<Fact> {
    let mut out = Vec::new();
    let mut flood: Option<(f64, usize, f64, u32)> = None;
    let (mut laws, mut repeals) = (Vec::new(), Vec::new());
    let law = |id: &String| cfg.policy(id).map_or(id.clone(), |p| p.name.clone());
    for e in events {
        match e {
            Event::Flood {
                unit, damage_meur, ..
            } => {
                let f = flood.get_or_insert((0.0, *unit, 0.0, 0));
                if *damage_meur > f.2 {
                    (f.1, f.2) = (*unit, *damage_meur);
                }
                f.0 += damage_meur;
                f.3 += 1;
            }
            Event::UseRestrictions { saving } => out.push(fact("drought", 100.0 * saving)),
            Event::PolicyInForce { id } => laws.push(law(id)),
            Event::PolicyRepealed { id, .. } => repeals.push(law(id)),
            // With real parties the news name who forms the government: whether the player's party does is no news of the country.
            Event::Election { .. } if st.elections.is_some() => out.extend(leading(cfg, st)),
            Event::Election { won, approval, .. } => {
                let kind = if *won {
                    "election_won"
                } else {
                    "election_lost"
                };
                out.push(fact(kind, *approval));
            }
            Event::FoodPriceSpike { price_index, .. } => {
                out.push(fact("food", 100.0 * (price_index - 1.0)));
            }
            Event::EpidemicStart {
                deaths_per_100k, ..
            } => out.push(fact("epidemic", *deaths_per_100k)),
            _ => {}
        }
    }
    if let Some((damage, unit, _, count)) = flood {
        out.push(Fact {
            count,
            unit: Some(unit as u32),
            ..fact("flood", damage)
        });
    }
    for (kind, list) in [("law", laws), ("repeal", repeals)] {
        if let Some(name) = list.first() {
            out.push(named(kind, list.len() as f64, list.len(), name.clone()));
        }
    }
    let short = 100.0 * summary.shortage_frac(Sector::Household);
    out.push(fact("shortage", short));
    let news = |kind: &str, size: f64| {
        let k = cfg.news.as_ref().and_then(|r| r.kind(kind));
        k.is_some_and(|k| size >= k.threshold)
    };
    let run = before.runs.get("shortage").filter(|r| r.last + 1 == season);
    if let Some(r) = run.filter(|_| !news("shortage", short)) {
        out.push(Fact {
            count: r.length,
            ..fact("shortage_end", f64::from(r.length))
        });
    }
    if let Some(m) = economy2::model(cfg) {
        let closed = summary.power_closed.iter().zip(&m.weight);
        out.push(fact(
            "outage",
            100.0 * closed.map(|(c, w)| c * w).sum::<f64>(),
        ));
        // In the years of the record the model is a shadow, no news of the game.
        if let Some(r) = economy.filter(|r| r.active) {
            if r.crisis && !before.crisis {
                out.push(fact("crisis", (-r.gap).max(0.0)));
            } else if before.crisis && !r.crisis {
                out.push(fact("crisis_end", 1.0));
            }
            if let Some(p) = &r.prices {
                out.push(fact("prices", p.inflation));
            }
            let largest = r.failed.iter().max_by(|a, b| a.share.total_cmp(&b.share));
            if let Some((f, (i, next))) =
                largest.and_then(|f| Some((f, successor(m, st, &f.name)?)))
            {
                for (kind, generation) in [("failure", next - 1), ("entry", next)] {
                    out.push(Fact {
                        count: r.failed.len() as u32,
                        firm: Some((i as u32, generation)),
                        cause: (kind == "failure")
                            .then(|| counterpart(m, st, r, i))
                            .flatten(),
                        ..fact(kind, 100.0 * f.share)
                    });
                }
            }
        }
    }
    if let (Some(r), Some(m)) = (market.filter(|r| r.simulated), &cfg.market) {
        let percent = 100.0 * ((r.change.total / 100.0).exp() - 1.0);
        if r.change.total <= m.rules.display.crash.get() {
            out.push(fact("crash", -percent));
        } else if r.high {
            out.push(fact("high", percent));
        }
    }
    out
}

/// Least share of the output of a firm, lost over the link to a failed counterpart, that the story of its insolvency names.
const CAUSE_SHARE: f64 = 0.01;

/// A supplier or customer of the named firm `firm` that failed in an earlier season and is still closed in the firm network
/// (`chains.enabled`): what the story of an insolvency names as "after its supplier failed". Only when the firm lost at least
/// [`CAUSE_SHARE`] of its output over the link: in this season by deliveries of the supplier that did not arrive
/// (`Losses::customers`), or by the orders of the closed part of the customer. The firm layer does not say why a firm fails.
fn counterpart(
    m: &economy2::Model,
    st: &CountryState,
    r: &economy2::Report,
    firm: usize,
) -> Option<Cause> {
    let eco = st.economy2.as_ref()?;
    let (node, supplier) = m.failed_counterpart(eco, firm)?;
    let generation = eco.firms.generation.get(node)?.checked_sub(1)?;
    let name = m.firm_name(node, generation).0;
    // One that failed in this very season is no cause.
    if r.failed.iter().any(|f| f.name == name) {
        return None;
    }
    let lost = if supplier {
        let losses = r.losses.as_ref();
        losses
            .and_then(|l| l.customers.iter().find(|c| c.0 == firm))
            .map_or(0.0, |c| c.1)
    } else {
        m.lost_orders(eco, firm, node)
    };
    if lost < CAUSE_SHARE {
        return None;
    }
    Some(Cause {
        supplier,
        firm: (node as u32, generation),
    })
}

/// Index of the failed firm `name` in the table of the named firms, and the generation that took its place.
fn successor(m: &economy2::Model, st: &CountryState, name: &str) -> Option<(usize, u16)> {
    let generation = &st.economy2.as_ref()?.firms.generation;
    let i = (0..generation.len())
        .find(|&i| generation[i] > 0 && m.firm_name(i, generation[i] - 1).0 == name)?;
    Some((i, generation[i]))
}

/// Writes the news of `season`, at the end of its turn: changes only `st.news`. `None` when the game does not run the news.
pub fn step(
    cfg: &Config,
    st: &mut CountryState,
    season: u32,
    summary: &SeasonSummary,
    events: &[Event],
    economy: Option<&economy2::Report>,
    market: Option<&market::Report>,
) -> Option<Report> {
    let Some(rules) = &cfg.news else {
        st.news = None;
        return None;
    };
    let mut s = st.news.take().unwrap_or_else(|| {
        let mut seed = st.rng ^ STREAM;
        Box::new(State {
            rng: rng::next_u64(&mut seed),
            next_id: 0,
            items: Vec::new(),
            normal: 0.0,
            last: BTreeMap::new(),
            crisis: false,
            runs: BTreeMap::new(),
        })
    });
    let keep = rules.display.keep_seasons.get();
    s.items.retain(|i| i.printed || i.season + keep > season);
    let first = s.items.len();
    for f in facts(cfg, st, summary, events, economy, market, (&s, season)) {
        let Some(k) = rules.kind(f.kind) else {
            continue;
        };
        let early = s.last.get(f.kind).is_some_and(|l| l + k.pause >= season);
        if f.size < k.threshold || f.size.is_nan() || (k.threshold > 0.0 && f.size <= 0.0) {
            continue;
        }
        if k.pause > 0 {
            if early {
                continue;
            }
            s.last.insert(f.kind.into(), season);
        }
        let mut run = Run {
            length: 1,
            ..Run::default()
        };
        let mut prints = k.prints && f.size >= k.print_from;
        if k.repeat > 0 {
            let old = s.runs.get(f.kind).copied().unwrap_or_default();
            if old.length > 0 && old.last + 1 == season {
                run = old;
                run.length += 1;
                // More of the same is news when it is worse than all that was printed, or after a while.
                let worse = f.size >= run.worst * rules.display.worse.get();
                prints &= run.worst == 0.0 || worse || season >= run.printed + k.repeat;
            }
            run.last = season;
            if prints {
                (run.printed, run.worst) = (season, run.worst.max(f.size));
            }
            s.runs.insert(f.kind.into(), run);
        }
        // The root lets small events be seen beside large ones.
        let peak = (f.size.max(0.0) / k.full).min(1.0).sqrt() * f64::from(k.weight) / 3.0;
        let text = choose(k, &s.items, f.size, run.length > 1);
        let item = Item {
            id: s.next_id,
            kind: f.kind.into(),
            season,
            day: (rng::next_f64(&mut s.rng) * DAYS) as u32,
            peak,
            size: f.size,
            count: f.count,
            unit: f.unit,
            name: f.name,
            firm: f.firm,
            cause: f.cause,
            run: run.length,
            text,
            // For now: whether it may be printed.
            printed: prints,
        };
        s.next_id += 1;
        s.items.push(item);
    }
    // The strongest items go to print.
    let new = first..s.items.len();
    let mut order: Vec<usize> = new.filter(|i| s.items[*i].printed).collect();
    order.sort_by(|a, b| s.items[*b].peak.total_cmp(&s.items[*a].peak));
    for i in order.into_iter().skip(rules.display.front_page_items.get()) {
        s.items[i].printed = false;
    }
    s.crisis = economy.is_some_and(|r| r.active && r.crisis);
    let recent = s.items.partition_point(|i| i.season + 2 < season);
    let recent = &s.items[recent..];
    let index = rules
        .weekly(recent, season)
        .iter()
        .zip(recent)
        .map(|(w, i)| {
            let tone = rules.kind(&i.kind).map_or(0.0, |k| k.tone);
            -tone * w.iter().sum::<f64>() / WEEKS as f64
        })
        .sum::<f64>();
    let report = Report {
        index,
        unusual: ((index - s.normal) / rules.effect.index_deviation.get()).clamp(-3.0, 3.0),
        items: (s.items.len() - first) as u32,
    };
    let memory = rules.effect.normal_memory.get();
    s.normal = memory * s.normal + (1.0 - memory) * index;
    st.news = Some(s);
    Some(report)
}

/// The effect of the news on the confidence of the households, from where the cycle goes on in the next season; nothing with the
/// coupling off, and nothing in the years of the record.
pub fn feedback(cfg: &Config, st: &mut CountryState, report: Option<&Report>) {
    let (Some(rules), Some(r)) = (&cfg.news, report) else {
        return;
    };
    let on = rules.couplings.confidence.get();
    if let Some(e) = st.economy2.as_mut().filter(|e| on && e.active) {
        e.cycle.now[cycle::CONSUMERS] += rules.effect.confidence_on_news.get() * r.unusual;
    }
}

/// Cell of the economic model (industry and state) of the firm of an item.
pub fn cell(cfg: &Config, item: &Item) -> Option<usize> {
    let m = economy2::model(cfg)?;
    let f = m.tables.firms.get(item.firm?.0 as usize)?;
    Some(f.state * m.tables.products.len() + f.product)
}
