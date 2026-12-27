//! Who holds a flat-rate ticket: the record, the response to what the player changes, and the range of a new ticket
//! (`docs/research/klimaticket.md`, section 16.2). Used by the national ticket ([`super::tickets`]) and by those of the states.
//!
//! **Record.** The counted holders by time ([`Counts`]), linear between the counts; the last count holds after them. While the law follows the
//! record the holders are the counted ones.
//!
//! **Response.** Two stocks of tickets live under the same law of renewal, one at the price in force and one at the recorded price. The second is
//! set to the count in every season and the first by the same factor, so only the change of the player makes a difference. The share that wants a
//! ticket is `M Phi(Phi^-1(R / M) - ln(P / P_rec) / S)`. A quarter of the tickets runs out in a season; its holders renew as far as as many
//! people want one as when they bought it, and a part of the gap joins.
//!
//! **Range.** A ticket that comes before its record has no count to follow. The model of price and reach gives its holders, and unseen cases
//! scattered around that model by a factor of two, so the seed draws a factor between one half and two ([`drawn`]). A view shows both ends and
//! never the factor.

use serde::{Deserialize, Serialize};
use upstream_sim::weather::numeric::{norm_cdf, norm_inv};

use super::super::csv::Csv;
use crate::rng;

/// Tickets by the season in which they were bought, with the wish of then: the share that wanted one against the holders of the record.
pub type Parts = [[f64; 2]; 4];

pub(super) fn total(parts: &Parts) -> f64 {
    parts.iter().map(|p| p[0]).sum()
}

fn even(share: f64) -> Parts {
    [[share / 4.0, 1.0]; 4]
}

/// Counted holders by time: the year with its fraction, and the share of the adults.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts(Vec<(f64, f64)>);

/// Middle of a season as a year with its fraction; the winter begins in December of the year before.
pub fn middle(year: i32, season: u32) -> f64 {
    f64::from(year) + f64::from(season) / 4.0 + 1.0 / 24.0
}

impl Counts {
    pub fn new(rows: Vec<(f64, f64)>) -> Result<Self, String> {
        let rise = rows.windows(2).all(|w| w[0].0 < w[1].0);
        let shares = rows.iter().all(|r| (0.0..1.0).contains(&r.1));
        if rows.is_empty() || !rise || !shares {
            return Err("passengers/holders.csv: the times must rise and the holders be shares of the adults".into());
        }
        Ok(Self(rows))
    }

    /// Those of an area (0: the country) and category in `holders.csv`.
    pub fn read(table: &Csv, area: u32, category: usize) -> Result<Self, String> {
        let [a, c, time, share] =
            ["area", "category", "time", "share"].map(|name| table.numbers(name));
        let (a, c, time, share) = (a?, c?, time?, share?);
        let own = (0..table.len()).filter(|r| a[*r] as u32 == area && c[*r] as usize == category);
        Self::new(own.map(|r| (time[r], share[r])).collect())
            .map_err(|e| format!("{e} (area {area}, category {category})"))
    }

    pub fn at(&self, time: f64) -> f64 {
        upstream_sim::population::interpolate(&self.0, time).unwrap_or(0.0)
    }

    /// The holders grow from a share at the begin of the law to the first count.
    pub fn from(mut self, time: f64, share: f64) -> Self {
        if self.0[0].0 > time {
            self.0.insert(0, (time, share.min(self.0[0].1)));
        }
        self
    }

    /// Time of the last count.
    pub fn end(&self) -> f64 {
        self.0.last().map_or(f64::NEG_INFINITY, |c| c.0)
    }
}

/// What stands behind a number of holders. A view names it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Basis {
    /// The law follows the record: the holders were counted.
    #[default]
    Record,
    /// After the last count: the last value, moved by the recorded prices since then.
    After,
    /// The player changed the price or the time: the count, moved by the response of the model.
    Response,
    /// No ticket was recorded at this time: drawn from a range of a factor of two around the model.
    Range,
}

impl Basis {
    /// Name for the views.
    pub fn name(self) -> &'static str {
        match self {
            Self::Record => "record",
            Self::After => "after",
            Self::Response => "response",
            Self::Range => "range",
        }
    }
}

/// The law of renewal of a kind of ticket.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Renewal {
    /// Part of those who want one that moves over at once from another pass, where nobody holds a ticket.
    pub first: f64,
    /// Part of the gap that joins in a season.
    pub join: f64,
}

/// A ticket in a season.
pub struct Case<'a> {
    /// Counts the seasons of the calendar.
    pub number: i32,
    pub time: f64,
    /// Price in force and recorded price, EUR a year in prices of 2020; `None` without the law and before the recorded one.
    pub price: Option<f64>,
    pub recorded: Option<f64>,
    /// Recorded price at the last count: against it the holders respond after the record.
    pub counted_at: f64,
    /// Share of the adults with a pass of before the law, and of those whom public transport reaches.
    pub old: f64,
    pub reached: f64,
    pub counts: &'a Counts,
    /// Spread of the logarithm of the price in the response, above and below the recorded price.
    pub spread: [f64; 2],
    pub response: Renewal,
    /// The model without a record: the share that wants a ticket at a price, and its build-up.
    pub model: &'a dyn Fn(f64) -> f64,
    pub build_up: Renewal,
    /// What another ticket leaves over, now and in the record.
    pub left: [f64; 2],
    /// Factor of a ticket without a record, if it begins now.
    pub factor: f64,
}

/// A ticket without a record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Drawn {
    /// Factor on the model, and the holders at both ends of the range.
    factor: f64,
    ends: [Parts; 2],
}

/// Holders of a ticket, in shares of the adults.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stock {
    held: Parts,
    record: Parts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drawn: Option<Drawn>,
    #[serde(default)]
    basis: Basis,
}

/// Factor between one half and two, even in its logarithm: one for each ticket of a campaign, so a repeal does not draw again.
pub fn drawn(seed: u64, area: u32) -> f64 {
    let mut state = seed ^ (u64::from(area) + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (2.0 * rng::next_f64(&mut state) - 1.0).exp2()
}

/// Share that wants a ticket when `share` holds it at the price `from`.
pub fn wanted(share: f64, reached: f64, (from, to): (f64, f64), spread: [f64; 2]) -> f64 {
    if share <= 0.0 || from == to {
        return share;
    }
    // A free ticket is one of a euro: the logarithm needs a price.
    let step = (to.max(1.0) / from.max(1.0)).ln();
    let s = spread[usize::from(step < 0.0)];
    let level = norm_inv((share / reached).min(1.0 - 1e-6));
    reached * norm_cdf(level - step / s)
}

/// A season of the response: who bought a year ago decides again. The wants are kept against the holders `unit` of the record, so a count that
/// moves by itself lets nobody leave.
fn respond(parts: &mut Parts, wanted: f64, unit: f64, r: Renewal, number: i32) {
    let now = number.rem_euclid(4) as usize;
    let [old, then] = parts[now];
    let wish = if unit > 0.0 { wanted / unit } else { wanted };
    let kept = if then > 0.0 {
        old * (wish / then).min(1.0)
    } else {
        0.0
    };
    parts[now] = [kept, wish];
    join(parts, wanted, wish, r, now);
}

/// A season of the model without a record: while more people want a ticket than hold one, the old holders renew.
pub(super) fn build_up(parts: &mut Parts, wanted: f64, r: Renewal, number: i32) {
    let now = number.rem_euclid(4) as usize;
    let (old, before) = (parts[now][0], total(parts));
    let kept = if before > wanted {
        old * wanted / before
    } else {
        old
    };
    parts[now] = [kept, 1.0];
    join(parts, wanted, 1.0, r, now);
}

fn join(parts: &mut Parts, wanted: f64, wish: f64, r: Renewal, now: usize) {
    let have = total(parts);
    if have <= 0.0 && wanted > 0.0 {
        // A new ticket: these run out over the next year.
        *parts = [[r.first * wanted / 4.0, wish]; 4];
    } else {
        parts[now][0] += r.join * (wanted - have).max(0.0);
    }
}

fn scale(parts: &mut Parts, factor: f64) {
    parts.iter_mut().for_each(|p| p[0] *= factor);
}

impl Stock {
    /// A stock that stands still.
    pub fn settled(share: f64) -> Self {
        Self {
            held: even(share),
            record: even(share),
            ..Self::default()
        }
    }

    /// Share of the adults.
    pub fn share(&self) -> f64 {
        total(&self.held)
    }

    pub fn basis(&self) -> Basis {
        self.basis
    }

    /// Holders of the recorded ticket at the recorded prices, whatever the player does; none before its record.
    pub fn recorded(&self) -> f64 {
        total(&self.record)
    }

    /// Holders at both ends of the range of a ticket without a record.
    pub fn range(&self) -> Option<[f64; 2]> {
        let d = self.drawn.as_ref()?;
        Some(d.ends.each_ref().map(total))
    }

    /// Takes tickets away, because nobody holds two.
    pub fn reduce(&mut self, factor: f64) {
        scale(&mut self.held, factor);
    }

    pub fn season(&mut self, c: &Case) {
        let old = c.left.map(|l| l * c.old);
        let target = match c.recorded {
            Some(_) => c.counts.at(c.time),
            None => old[1],
        };
        // The count sets the holders until its end; after it the recorded prices move them like any other price.
        let ended = c.recorded.is_some() && c.time > c.counts.end();
        let from = c.recorded.map(|p| if ended { c.counted_at } else { p });
        let follows = self.held == self.record && self.drawn.is_none() && c.left[0] == c.left[1];
        let set = |stock: &mut Self| {
            let have = total(&stock.record);
            let factor = if have > 0.0 { target / have } else { 1.0 };
            scale(&mut stock.record, factor);
            factor
        };
        let mut factor = 1.0;
        if ended && c.time - 0.25 <= c.counts.end() {
            factor = set(self);
        }
        let on_record = match from.zip(c.recorded) {
            Some(prices) => wanted(target, c.reached, prices, c.spread),
            None => target,
        };
        respond(&mut self.record, on_record, target, c.response, c.number);
        if !ended {
            factor = set(self);
        }
        self.basis = match (follows && c.price == c.recorded, ended) {
            (true, false) => Basis::Record,
            (true, true) => Basis::After,
            _ => Basis::Response,
        };
        if follows && c.price == c.recorded {
            self.held = self.record;
            return;
        }
        let Some(price) = c.price else {
            self.drawn = None;
            respond(&mut self.held, old[0], target, c.response, c.number);
            return;
        };
        if c.recorded.is_none() && self.drawn.is_none() {
            self.drawn = Some(Drawn {
                factor: c.factor,
                ends: [self.held; 2],
            });
        }
        if let Some(d) = &mut self.drawn {
            self.basis = Basis::Range;
            let most = c.reached.max(c.old);
            let wanted = |f: f64| (f * (c.model)(price)).clamp(c.old, most) * c.left[0];
            build_up(&mut self.held, wanted(d.factor), c.build_up, c.number);
            for (end, f) in d.ends.iter_mut().zip([0.5, 2.0]) {
                build_up(end, wanted(f), c.build_up, c.number);
            }
        } else {
            let left = c.left[0] / c.left[1].max(1e-9);
            let prices = (from.unwrap_or(price), price);
            let wanted = (wanted(target, c.reached, prices, c.spread) * left).min(c.reached);
            scale(&mut self.held, factor);
            respond(&mut self.held, wanted, target, c.response, c.number);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RENEWAL: Renewal = Renewal {
        first: 0.49,
        join: 0.4,
    };

    fn counts() -> Counts {
        Counts::new(vec![(2022.0, 0.02), (2024.0, 0.04), (2026.0, 0.03)]).unwrap()
    }

    fn case<'a>(n: i32, price: Option<f64>, counts: &'a Counts) -> Case<'a> {
        let (year, season) = (2020 + n / 4, n as u32 % 4);
        Case {
            number: 4 * year + season as i32,
            time: middle(year, season),
            price,
            recorded: (year >= 2022).then_some(900.0),
            counted_at: 900.0,
            old: 0.0,
            reached: 0.5,
            counts,
            spread: [3.0, 0.6],
            response: RENEWAL,
            model: &|_| 0.05,
            build_up: RENEWAL,
            left: [1.0; 2],
            factor: 1.5,
        }
    }

    /// Without the law the holders of before the record are none.
    fn play(seasons: i32, price: &dyn Fn(i32) -> Option<f64>) -> Vec<Stock> {
        let (mut s, counts) = (Stock::default(), counts());
        let one = |n: i32| {
            s.season(&case(n, price(n), &counts));
            s.clone()
        };
        (0..seasons).map(one).collect()
    }

    fn record(n: i32) -> Option<f64> {
        (n >= 8).then_some(900.0)
    }

    #[test]
    fn without_a_change_the_holders_are_the_counted_ones_and_the_last_count_stays() {
        let x = play(60, &record);
        for (n, s) in (0..).zip(&x) {
            let time = middle(2020 + n / 4, n as u32 % 4);
            let wanted = if n >= 8 { counts().at(time) } else { 0.0 };
            assert!((s.share() - wanted).abs() < 1e-12, "{n}");
            let basis = if time > 2026.0 {
                Basis::After
            } else {
                Basis::Record
            };
            assert_eq!(s.basis(), basis, "{n}");
            assert_eq!(s.range(), None);
        }
        assert!((x[59].share() - 0.03).abs() < 1e-12);
    }

    #[test]
    fn a_price_moves_the_count_by_the_response_and_comes_back() {
        let dear = play(60, &|n| {
            record(n).map(|p| if n >= 12 { 1.1 * p } else { p })
        });
        let same = play(60, &record);
        assert_eq!(dear[11], same[11]);
        assert_eq!(dear[12].basis(), Basis::Response);
        let ratio = |n: usize| dear[n].share() / same[n].share();
        assert!(ratio(12) < 1.0 && ratio(15) < ratio(12));
        let end = wanted(0.03, 0.5, (900.0, 990.0), [3.0, 0.6]) / 0.03;
        assert!((ratio(59) - end).abs() < 1e-3, "{} {end}", ratio(59));
        // A cut moves more than a rise of the same size.
        let cut = wanted(0.03, 0.5, (990.0, 900.0), [3.0, 0.6]) / 0.03;
        assert!(cut - 1.0 > 3.0 * (1.0 - end));
        let back = play(80, &|n| {
            record(n).map(|p| if (12..30).contains(&n) { 2.0 * p } else { p })
        });
        assert!((back[79].share() / 0.03 - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_repeal_and_a_later_start_are_responses() {
        let gone = play(40, &|n| record(n).filter(|_| n < 16));
        assert!(gone[18].share() > 0.0 && gone[19].share() == 0.0);
        assert_eq!(gone[19].basis(), Basis::Response);
        let late = play(60, &|n| record(n).filter(|_| n >= 16));
        let now = counts().at(middle(2024, 0));
        assert!((late[16].share() / now - 0.49).abs() < 0.03, "{late:?}");
        assert!(late[59].drawn.is_none() && (late[59].share() / 0.03 - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_ticket_before_its_record_is_drawn_from_a_range_and_keeps_its_factor() {
        let early = play(60, &|_| Some(900.0));
        assert!(early.iter().all(|s| s.basis() == Basis::Range));
        let [low, high] = early[59].range().unwrap();
        assert!((early[59].share() - 0.075).abs() < 1e-4);
        assert!((low - 0.025).abs() < 1e-4 && (high - 0.1).abs() < 1e-4);
        // Only a new start after the record began is a response.
        let again = play(60, &|n| Some(900.0).filter(|_| !(4..20).contains(&n)));
        assert_eq!(again[3].basis(), Basis::Range);
        assert_eq!(again[30].basis(), Basis::Response);
        assert!((again[59].share() / 0.03 - 1.0).abs() < 1e-3);
    }

    #[test]
    fn the_factor_lies_between_a_half_and_two_and_belongs_to_the_seed() {
        let all: Vec<f64> = (0..2000).map(|seed| drawn(seed, 3)).collect();
        assert!(all.iter().all(|f| (0.5..=2.0).contains(f)));
        let mean = all.iter().map(|f| f.log2()).sum::<f64>() / 2000.0;
        assert!(mean.abs() < 0.05, "{mean}");
        assert!(drawn(7, 1) == drawn(7, 1) && drawn(7, 1) != drawn(7, 2));
    }

    #[test]
    fn a_table_that_is_no_record_is_refused() {
        assert!(Counts::new(vec![]).is_err());
        assert!(Counts::new(vec![(2022.0, 0.1), (2022.0, 0.2)]).is_err());
        assert!(Counts::new(vec![(2022.0, 1.2)]).is_err());
    }
}
