//! Voters and elections of the country as a shadow (`docs/modules/politics-voters.md`).
//!
//! **Opt-in, and it moves nothing.** It runs only when `regions/<region>/voters.toml` enables it. It reads the economic model, the
//! news and the output of the country, keeps its state in `CountryState::voters` and draws from a stream of its own. In the years of
//! the record every election has its recorded result; later ones are one path of many ([`Voters::fan`]), not a forecast. The test of
//! the model against the record **failed**: the last result is a better guess (section 8 of the page).

pub mod coupling;
#[cfg(test)]
mod coupling_tests;
pub mod entry;
pub mod fifth;
pub mod fit;
pub mod founding;
pub mod fourth;
pub mod lists;
pub mod model;
pub mod names;
pub mod panel;
pub mod persons;
pub mod president;
pub mod regions;
pub mod rules;
pub mod seventh;
pub mod sixth;
#[cfg(test)]
mod tests;

use crate::data::Config;
use crate::economy2::{self, estimate::quantile};
use crate::rng;
use crate::state::{CountryState, SEASONS_PER_YEAR};
use model::{Cause, Effects, Government, Inputs, N, Shares, chance_deviation};
use rules::{Election, Fitted, Voters};

/// Mixed into the seed of the campaign.
const STREAM: u64 = 0x0E1E_C710_2026_1227;
pub const PER: i32 = SEASONS_PER_YEAR as i32;

/// The support in an area since its last election.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Track {
    /// Quarter of the last election (year x 4 + season) and of the next regular one.
    pub last: i32,
    pub next: i32,
    /// Its result, and the results before it, oldest first (at most four with the last).
    pub base: Shares,
    recent: Vec<Shares>,
    pub turnout: f64,
    pub government: Government,
    /// National result, applications and families abroad at the last election.
    nation: Shares,
    asylum: Option<f64>,
    tide: Shares,
    /// Gathered effects of the news and of chance.
    news: Shares,
    chance: Shares,
}

/// What persists between seasons (`CountryState::voters`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct State {
    rng: u64,
    /// By area, the nation first.
    pub tracks: Vec<Track>,
    /// Logarithm of the asylum applications of a year, and the families abroad.
    asylum: Option<f64>,
    tide: Shares,
    /// Output and unemployment of the last five seasons, oldest first.
    output: Vec<f64>,
    unemployment: Vec<f64>,
    /// Growth, change of unemployment and inflation above the usual one, last twelve months.
    pub economy: [f64; 3],
}

/// Support in an area at the end of a season. A value of the model, not a poll.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Support {
    pub area: usize,
    pub shares: Shares,
    /// Parts of the change since the last election by [`Cause`] and camp; they add up to it.
    pub parts: Effects,
}

/// An election of the season.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Held {
    pub area: usize,
    /// The result is that of the record.
    pub recorded: bool,
    pub before: Shares,
    pub result: Shares,
    pub parts: Effects,
    pub turnout: f64,
    /// By camp; the small lists have none.
    pub seats: Vec<u32>,
}

/// Results of a season.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Report {
    pub support: Vec<Support>,
    pub held: Vec<Held>,
}

/// Quantiles of the share of a camp at the next election of an area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub camp: usize,
    pub p10: f64,
    pub p25: f64,
    pub p50: f64,
    pub p75: f64,
    pub p90: f64,
}

/// Quarter of a date.
pub fn quarter((year, month): (i32, u32)) -> i32 {
    year * PER + (month as i32 - 1) / 3
}

/// Last month of a quarter.
pub fn date(quarter: i32) -> (i32, u32) {
    (
        quarter.div_euclid(PER),
        3 * quarter.rem_euclid(PER) as u32 + 3,
    )
}

/// A normal number.
fn normal(rng: &mut u64) -> f64 {
    let (a, b) = (rng::next_f64(rng), rng::next_f64(rng));
    (-2.0 * (1.0 - a).ln()).sqrt() * (std::f64::consts::TAU * b).cos()
}

fn difference(a: &Shares, b: &Shares) -> Shares {
    std::array::from_fn(|i| model::ln(a[i]) - model::ln(b[i]))
}

/// Whether the game runs the model.
pub fn active(cfg: &Config) -> Option<&Voters> {
    let v = cfg.voters.as_ref()?;
    let c = &v.country;
    (c.enabled && c.nation.is_some() && c.states.is_some() && c.world.is_some()).then_some(v)
}

impl Voters {
    fn fitted(&self, area: usize) -> &Fitted {
        let c = &self.country;
        let f = if area == 0 { &c.nation } else { &c.states };
        &f.as_ref().expect("checked by `active`").value
    }

    /// The state at the start of `quarter` from the record; `None` before the first election of an area.
    fn start(&self, quarter: i32, seed: u64) -> Option<State> {
        let mut rng = seed ^ STREAM;
        rng::next_u64(&mut rng);
        let tracks = (0..self.areas.len())
            .map(|a| self.track(a, quarter))
            .collect::<Option<Vec<_>>>()?;
        Some(State {
            rng,
            tracks,
            asylum: self.asylum_at(date(quarter - 1)),
            tide: self.tide_at(date(quarter - 1)),
            output: Vec::new(),
            unemployment: Vec::new(),
            economy: self.economy_at(date(quarter - 1)),
        })
    }

    fn track(&self, area: usize, before: i32) -> Option<Track> {
        let past: Vec<&Election> = self
            .elections
            .iter()
            .filter(|e| e.area == area && quarter(e.date) < before)
            .collect();
        let e = past.last()?;
        let last = quarter(e.date);
        Some(Track {
            last,
            next: last + self.areas[area].years as i32 * PER,
            base: e.shares,
            recent: past[past.len().saturating_sub(4)..]
                .iter()
                .map(|e| e.shares)
                .collect(),
            turnout: past.iter().rev().find_map(|e| e.turnout).unwrap_or(0.8),
            government: self.government(area, date(before - 1)),
            nation: self.nation_before(e.date).unwrap_or(e.shares),
            asylum: self.asylum_at(e.date),
            tide: self.tide_at(e.date),
            news: [0.0; N],
            chance: [0.0; N],
        })
    }

    fn nation_before(&self, date: (i32, u32)) -> Option<Shares> {
        let mut past = self.elections.iter().filter(|e| e.area == 0);
        past.rfind(|e| e.date < date).map(|e| e.shares)
    }

    /// Effects in an area since its last election, at `quarter`.
    fn effects(&self, s: &State, area: usize, quarter: i32) -> Effects {
        let (t, nation) = (&s.tracks[area], &s.tracks[0]);
        let mean: Shares = std::array::from_fn(|i| {
            t.recent.iter().map(|r| r[i]).sum::<f64>() / t.recent.len() as f64
        });
        let inputs = Inputs {
            own: t.government.clone(),
            federal: nation.government.clone(),
            economy: s.economy,
            partner_weight: self.rules.partner_weight.get(),
            asylum: s.asylum.zip(t.asylum).map_or(0.0, |(a, b)| a - b),
            tide: difference(&s.tide, &t.tide),
            nation: if area == 0 {
                [0.0; N]
            } else {
                difference(&nation.base, &t.nation)
            },
            distance: difference(&mean, &t.base),
        };
        let term = f64::from(quarter - t.last) / f64::from((t.next - t.last).max(1));
        let mut x = model::effects(&self.fitted(area).effects, &inputs, term.clamp(0.0, 1.0));
        for (e, news) in x[Cause::Issues as usize].iter_mut().zip(&t.news) {
            *e += news;
        }
        x[Cause::Chance as usize] = t.chance;
        x
    }

    /// Deviation of the chance of a camp in a season, so that a full term reaches that of the estimate.
    fn deviation(&self, t: &Track, area: usize, camp: usize) -> f64 {
        chance_deviation(self.fitted(area).sigma, t.base[camp])
            / f64::from((t.next - t.last).max(1)).sqrt()
    }

    /// Growth, change of unemployment and inflation: of the record, later of the economic model.
    fn economy(&self, s: &State, at: i32, prices: Option<f64>) -> [f64; 3] {
        let (year, _) = date(at);
        if self.drivers.last_key_value().is_some_and(|d| year <= *d.0) {
            return self.economy_at(date(at));
        }
        let change = |v: &[f64]| (v.len() == 5).then(|| (v[0], v[4]));
        [
            change(&s.output).map_or(s.economy[0], |(a, b)| 100.0 * (b / a.max(1e-9) - 1.0)),
            change(&s.unemployment).map_or(0.0, |(a, b)| b - a),
            prices.unwrap_or(0.0),
        ]
    }

    /// Moves the applications and the families abroad by a season: the record, later the processes of the table.
    fn world(&self, s: &mut State, at: i32, rng: &mut u64) {
        let Some(w) = self.country.world.as_ref().map(|w| &w.value) else {
            return;
        };
        let z: [f64; N] = std::array::from_fn(|_| normal(rng));
        if self
            .drivers
            .last_key_value()
            .is_some_and(|d| date(at).0 <= *d.0)
        {
            s.asylum = self.asylum_at(date(at));
        } else if let Some(x) = s.asylum.as_mut() {
            // The yearly process in steps of a season with the same yearly persistence and deviation.
            let keep = w.asylum_persistence.powf(1.0 / f64::from(PER));
            let year: f64 = (0..PER).map(|k| keep.powi(2 * k)).sum();
            *x = w.asylum_mean
                + keep * (*x - w.asylum_mean)
                + w.asylum_deviation / year.sqrt() * z[N - 1];
        }
        if self.tide.last().is_some_and(|t| at <= quarter(t.0)) {
            s.tide = self.tide_at(date(at));
        } else {
            for (i, d) in w.tide_deviation.iter().enumerate() {
                s.tide[i] *= (d / 2f64.sqrt() * z[i]).exp();
            }
        }
    }

    /// Seats of the camps; the small lists stand apart and win none.
    pub fn seats(&self, area: usize, shares: &Shares) -> Vec<u32> {
        let a = &self.areas[area];
        let mut votes = *shares;
        // Their votes count for the threshold only.
        votes[N - 1] = 0.0;
        let threshold = a.threshold / 100.0 / votes.iter().sum::<f64>().max(1e-9);
        model::seats(&votes, a.seats, threshold)
    }

    /// National support by state: the last recorded National Council election moved like the nation and scaled to it.
    pub fn by_state(&self, nation: &Shares) -> Vec<(usize, Shares)> {
        let rows: Vec<(f64, Shares)> = self.by_state.iter().map(|r| (r.1, r.2)).collect();
        let moved = scale(&rows, nation);
        self.by_state.iter().map(|r| r.0).zip(moved).collect()
    }

    /// Support in the municipalities of each size of a state, scaled to the support in the state.
    pub fn by_group(&self, area: usize, support: &Shares) -> Vec<(&str, Shares)> {
        let mine: Vec<&rules::Group> = self.groups.iter().filter(|g| g.area == area).collect();
        let rows: Vec<(f64, Shares)> = mine.iter().map(|g| (g.votes, g.shares)).collect();
        let moved = scale(&rows, support);
        mine.iter().map(|g| g.size.as_str()).zip(moved).collect()
    }

    /// The fan at the next regular election of an area from the state of the campaign. It draws nothing from the campaign.
    pub fn fan(&self, s: &State, area: usize, now: i32) -> Vec<Range> {
        let due = s.tracks[area].next.max(now);
        let mut draws = vec![Vec::new(); N];
        for k in 0..self.rules.fan_paths.get() {
            let mut rng = s.rng ^ STREAM.rotate_left(17) ^ ((k as u64) << 9) ^ area as u64;
            rng::next_u64(&mut rng);
            let mut path = s.clone();
            for at in now..=due {
                self.world(&mut path, at, &mut rng);
                for i in 0..N {
                    let d = self.deviation(&path.tracks[area], area, i);
                    path.tracks[area].chance[i] += d * normal(&mut rng);
                }
            }
            let p = model::apply(&s.tracks[area].base, &self.effects(&path, area, due));
            (0..N).for_each(|i| draws[i].push(p[i]));
        }
        draws
            .iter_mut()
            .enumerate()
            .map(|(camp, d)| {
                d.sort_by(f64::total_cmp);
                Range {
                    camp,
                    p10: quantile(d, 0.1),
                    p25: quantile(d, 0.25),
                    p50: quantile(d, 0.5),
                    p75: quantile(d, 0.75),
                    p90: quantile(d, 0.9),
                }
            })
            .collect()
    }
}

/// Rows of votes and shares scaled by camp until their sum has the shares `total` (iterative proportional fitting).
fn scale(rows: &[(f64, Shares)], total: &Shares) -> Vec<Shares> {
    let votes: f64 = rows.iter().map(|r| r.0).sum();
    let mut p: Vec<Shares> = rows.iter().map(|r| r.1).collect();
    for _ in 0..30 {
        for i in 0..N {
            let now: f64 = rows.iter().zip(&p).map(|(r, p)| r.0 * p[i]).sum::<f64>() / votes;
            if now > 0.0 {
                p.iter_mut().for_each(|p| p[i] *= total[i] / now);
            }
        }
        for p in &mut p {
            let all: f64 = p.iter().sum();
            p.iter_mut().for_each(|x| *x /= all);
        }
    }
    p
}

/// The government after a simulated election: the largest camp, and in the nation the next largest ones up to a majority of the
/// seats. A placeholder for the rules of `politics::coalition`.
fn government(seats: &[u32], alone: bool) -> Government {
    let mut order: Vec<usize> = (0..seats.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(seats[*i]));
    let all: u32 = seats.iter().sum();
    let mut sum = seats[order[0]];
    let mut partners = Vec::new();
    for k in &order[1..] {
        if alone || 2 * sum > all {
            break;
        }
        partners.push(*k);
        sum += seats[*k];
    }
    Government {
        head: order[0],
        partners,
    }
}

/// Mean attention of the season to the stories that count against a government, 0 to 1.
fn bad_news(cfg: &Config, st: &CountryState, v: &Voters, season: u32) -> f64 {
    let (Some(rules), Some(s)) = (&cfg.news, &st.news) else {
        return 0.0;
    };
    let kinds = &v.rules.news.value.kinds;
    let rows = rules.weekly(&s.items, season);
    s.items
        .iter()
        .zip(&rows)
        .filter(|(i, _)| kinds.contains(&i.kind))
        .map(|(_, r)| r.iter().sum::<f64>() / r.len() as f64)
        .sum::<f64>()
        .min(1.0)
}

/// One season, after the economic model and the news: changes `st.voters` only and gives the report. `season` is the simulated one;
/// the clock is already at the next. `None` when the game does not run the model, and before the record.
pub fn step(
    cfg: &Config,
    st: &mut CountryState,
    season: u32,
    economy: Option<&economy2::Report>,
) -> Option<Report> {
    let Some(v) = active(cfg) else {
        st.voters = None;
        return None;
    };
    let at = st.start_year * PER + season as i32;
    let mut s = match st.voters.take() {
        Some(s) => *s,
        None => v.start(at, st.rng)?,
    };
    let mut rng = s.rng;
    v.world(&mut s, at, &mut rng);
    let keep = |list: &mut Vec<f64>, x: f64| {
        list.push(x);
        if list.len() > 5 {
            list.remove(0);
        }
    };
    keep(&mut s.output, st.gdp_meur_year);
    if let Some(e) = economy {
        keep(&mut s.unemployment, e.unemployment);
    }
    let prices = economy.and_then(|e| e.prices.as_ref()).map(|p| p.inflation);
    s.economy = v.economy(&s, at, prices);

    let n = &v.rules.news.value;
    let loss = (n.loss * bad_news(cfg, st, v, season)).min(n.limit);
    let federal = s.tracks[0].government.clone();
    let mut report = Report::default();
    for area in 0..v.areas.len() {
        let known = v
            .elections
            .iter()
            .find(|e| e.area == area && quarter(e.date) == at);
        for i in 0..N {
            let z = normal(&mut rng);
            let t = &s.tracks[area];
            let d = v.deviation(t, area, i);
            let governs = federal.head == i || federal.partners.contains(&i);
            let t = &mut s.tracks[area];
            t.chance[i] += d * z;
            t.news[i] -= if governs { loss } else { 0.0 };
        }
        let z = normal(&mut rng);
        let mut x = v.effects(&s, area, at);
        let last = v.elections.iter().rfind(|e| e.area == area);
        // After the last recorded election the next one comes on its regular date.
        let due = at >= s.tracks[area].next && last.is_none_or(|e| quarter(e.date) < at);
        if known.is_some() || due {
            let base = s.tracks[area].base;
            let f = v.fitted(area);
            let result = match known {
                Some(e) => {
                    let chance = Cause::Chance as usize;
                    x[chance] = [0.0; N];
                    x[chance] = model::residual(&base, &x, &e.shares);
                    e.shares
                }
                None => model::apply(&base, &x),
            };
            let turnout = known.and_then(|e| e.turnout).unwrap_or_else(|| {
                let y =
                    fit::logit(s.tracks[area].turnout) + f.turnout_change + f.turnout_deviation * z;
                1.0 / (1.0 + (-y).exp())
            });
            let seats = v.seats(area, &result);
            let mut parts = model::parts(&base, &x);
            // A list that enters is explained by nothing: the rest counts as chance.
            let explained = model::apply(&base, &x);
            for i in 0..N {
                parts[Cause::Chance as usize][i] += result[i] - explained[i];
            }
            report.held.push(Held {
                area,
                recorded: known.is_some(),
                before: base,
                result,
                parts,
                turnout,
                seats: seats.clone(),
            });
            let nation = s.tracks[0].base;
            let (asylum, tide) = (s.asylum, s.tide);
            let t = &mut s.tracks[area];
            t.last = at;
            t.next = at + v.areas[area].years as i32 * PER;
            t.base = result;
            t.recent.push(result);
            if t.recent.len() > 4 {
                t.recent.remove(0);
            }
            t.turnout = turnout;
            t.nation = nation;
            (t.asylum, t.tide) = (asylum, tide);
            (t.news, t.chance) = ([0.0; N], [0.0; N]);
            if known.is_none() {
                t.government = government(&seats, area != 0);
            }
            x = [[0.0; N]; model::CAUSES];
        }
        // Governments of the record change on their own dates.
        if last.is_some_and(|e| at <= quarter(e.date) + 2) {
            s.tracks[area].government = v.government(area, date(at));
        }
        let t = &s.tracks[area];
        report.support.push(Support {
            area,
            shares: model::apply(&t.base, &x),
            parts: model::parts(&t.base, &x),
        });
    }
    s.rng = rng;
    st.voters = Some(Box::new(s));
    Some(report)
}
