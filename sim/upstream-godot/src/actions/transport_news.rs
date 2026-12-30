//! The newspaper on closed transport links: a story when the closed links of a season cost the economy much. It needs the transport links of
//! the economic model only, not the simulated news (`upstream_game::news`, off by default), and nothing reads it back.
//!
//! The front page keeps ids (`FrontPage::ids`). The id of such a story holds all that its texts need, because the report behind it lasts
//! one season: `closure:<cause>:<first day>:<days>:<closed links>:<cost>:<link>`. Saves need no new field. A closure that was told may
//! come back in the seasons after: with `closure-on:` when it costs much more than before, and with `closure-end:` when the line is open
//! again, then with the cost of all its seasons.

use upstream_game::economy2::transport::closures::Cause;
use upstream_game::economy2::transport::effect::ClosedLink;
use upstream_game::economy2::transport::graph::Mode;
use upstream_game::economy2::{self, Report};

use super::Campaign;
use super::news::{FrontPage, NewsStory, item_date};
use crate::calendar::Season;

/// The entry of `feature_classes.toml` behind the closure that the story `id` tells of; "" for other stories and causes.
pub(super) fn closure_rule(id: &str) -> &'static str {
    match Closure::parse(id).map(|c| c.cause) {
        Some(Cause::Flood) => "flood_closures",
        Some(Cause::DebrisFlow) => "debris_closures",
        Some(Cause::AvalancheDanger) => "snow_closures",
        _ => "",
    }
}

/// Least cost of the closed links of a season that the newspaper reports, as a share of the output of the country in the season: EUR 5 M of
/// the 105,000 M of a season of 2028 in Austria. How many stories this gives: `docs/modules/events.md`.
const LEAST_SHARE: f64 = 5.0 / 105_000.0;

/// A line that stays closed is told again when its new season costs this many times what was told.
const WORSE: f64 = 2.0;

/// What a story tells of a closed link.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Closed,
    StillClosed,
    OpenAgain,
}

/// Start of the id of a story, by its part.
const PARTS: [(Part, &str); 3] = [
    (Part::Closed, "closure:"),
    (Part::StillClosed, "closure-on:"),
    (Part::OpenAgain, "closure-end:"),
];

/// Place on the page: a story, after the historic events of the same weight.
pub(super) const WEIGHT: u32 = 2;

/// The costliest closed link of a season with what the season lost by all of them.
#[derive(Clone, Debug, PartialEq)]
struct Closure {
    part: Part,
    cause: Cause,
    /// Day of the season on which the line closed, 0 for one that goes on; on which it opened, when it is open again.
    day: u32,
    /// Length in all.
    days: u32,
    lines: usize,
    /// Cost of all closed lines in the season; of all seasons since the first story when the line is open again.
    cost_meur: f64,
    link: String,
}

const CAUSES: [(Cause, &str); 8] = [
    (Cause::Flood, "flood"),
    (Cause::DebrisFlow, "debris"),
    (Cause::Snow, "snow"),
    (Cause::Avalanche, "avalanche"),
    (Cause::AvalancheDanger, "danger"),
    (Cause::Heat, "heat"),
    (Cause::Cold, "cold"),
    (Cause::Wear, "wear"),
];

impl Closure {
    fn id(&self) -> String {
        let cause = CAUSES.iter().find(|c| c.0 == self.cause).expect("cause").1;
        let part = PARTS.iter().find(|p| p.0 == self.part).expect("part").1;
        format!(
            "{part}{cause}:{}:{}:{}:{:.1}:{}",
            self.day, self.days, self.lines, self.cost_meur, self.link
        )
    }

    fn parse(id: &str) -> Option<Self> {
        // The name of the link comes last: it holds a ":" itself.
        let part = |p: &(Part, &str)| Some((p.0, id.strip_prefix(p.1)?));
        let (part, rest) = PARTS.iter().find_map(part)?;
        let mut parts = rest.splitn(6, ':');
        let cause = parts.next()?;
        Some(Self {
            part,
            cause: CAUSES.iter().find(|c| c.1 == cause)?.0,
            day: parts.next()?.parse().ok()?,
            days: parts.next()?.parse().ok()?,
            lines: parts.next()?.parse().ok()?,
            cost_meur: parts.next()?.parse().ok()?,
            link: parts.next()?.to_string(),
        })
    }
}

fn headline(part: Part, mode: Mode, from: &str, to: &str) -> String {
    match (part, mode) {
        (Part::Closed, Mode::Road) => format!("Road closed between {from} and {to}"),
        (Part::Closed, Mode::Rail) => format!("No trains between {from} and {to}"),
        (Part::Closed, Mode::Water) => format!("No ships between {from} and {to}"),
        (Part::StillClosed, Mode::Road) => format!("Road still closed between {from} and {to}"),
        (Part::StillClosed, Mode::Rail) => format!("Still no trains between {from} and {to}"),
        (Part::StillClosed, Mode::Water) => format!("Still no ships between {from} and {to}"),
        (Part::OpenAgain, Mode::Road) => format!("Road open again between {from} and {to}"),
        (Part::OpenAgain, Mode::Rail) => format!("Trains run again between {from} and {to}"),
        (Part::OpenAgain, Mode::Water) => format!("Ships pass again between {from} and {to}"),
    }
}

fn deck(mode: Mode, cause: Cause) -> &'static str {
    match (mode, cause) {
        (Mode::Water, _) => "The water is too high for ships",
        (_, Cause::Flood) => "A flood has closed the line",
        (_, Cause::DebrisFlow) => "A debris flow has closed the line",
        (_, Cause::Snow) => "Heavy snowfall has closed the line",
        (_, Cause::Avalanche) => "An avalanche has closed the line",
        (_, Cause::AvalancheDanger) => "The line is closed because of avalanche danger",
        (_, Cause::Heat) => "The heat has closed the line",
        (_, Cause::Cold) => "The cold has closed the line",
        (_, Cause::Wear) => "The line is in too bad a condition",
    }
}

/// What the closed links of a season cost the economy, million EUR. Without the lines that were only slow: the stories are about closed ones.
fn transport_cost(r: &Report) -> f64 {
    let losses = r.losses.as_ref();
    let all = losses.map_or(0.0, |l| l.causes()[economy2::shock::TRANSPORT]);
    let slow = r.transport.as_ref().map_or(0.0, |t| t.delay_meur);
    (all - slow).max(0.0)
}

impl Campaign {
    /// Ids of the stories of a season with closed links; `output_meur`: output of the country in the season.
    pub(super) fn closure_news(&self, report: Option<&Report>, output_meur: f64) -> Vec<String> {
        self.closures_to_tell(report, output_meur)
            .unwrap_or_default()
            .iter()
            .map(Closure::id)
            .collect()
    }

    fn closures_to_tell(&self, report: Option<&Report>, output_meur: f64) -> Option<Vec<Closure>> {
        // A year of the record: its output holds the closures that really happened, not those of the simulation.
        let r = report.filter(|r| r.active)?;
        let cost_meur = transport_cost(r);
        // Lines that snow blocked for hours only are not closed ones.
        let all = &r.transport.as_ref()?.closed;
        let closed: Vec<&ClosedLink> = all.iter().filter(|c| !c.is_brief()).collect();
        let graph = &economy2::model(&self.cfg)?
            .transport
            .as_ref()?
            .transport
            .graph;
        let mut lines: Vec<u16> = closed.iter().map(|c| c.link).collect();
        lines.sort_unstable();
        lines.dedup();
        let lines = lines.len();
        let closure = |part, c: &ClosedLink, day: f64, cost_meur| {
            Some(Closure {
                part,
                cause: c.cause,
                day: day.max(0.0) as u32,
                days: c.days.ceil() as u32,
                lines,
                cost_meur,
                link: graph.links.get(usize::from(c.link))?.id.clone(),
            })
        };
        let told = |c: &ClosedLink| {
            let link = &graph.links.get(usize::from(c.link))?.id;
            (c.from < 0.0).then(|| self.closure_told(link)).flatten()
        };
        let mut out = Vec::new();
        // Lines that the newspaper told of and that opened in this season.
        for c in closed.iter().copied().filter(|c| c.days_left() <= 0.0) {
            if let Some((_, before)) = told(c) {
                out.extend(closure(
                    Part::OpenAgain,
                    c,
                    c.from + c.days,
                    before + cost_meur,
                ));
            }
        }
        let Some(first) = closed.first().copied() else {
            return Some(out);
        };
        if cost_meur < LEAST_SHARE * output_meur {
            return Some(out);
        }
        match told(first) {
            None => out.extend(closure(Part::Closed, first, first.from, cost_meur)),
            Some((last, _)) if first.days_left() > 0.0 && cost_meur >= WORSE * last => {
                out.extend(closure(Part::StillClosed, first, 0.0, cost_meur));
            }
            Some(_) => {}
        }
        Some(out)
    }

    /// For a link that was closed before the season began: the cost that the newspaper told last, and the cost of the seasons since its first
    /// story. Nothing when no story of the last two seasons is on this closure (none lasts longer).
    fn closure_told(&self, link: &str) -> Option<(f64, f64)> {
        let number = |year: i32, season: Season| year * 4 + season.index() as i32;
        let last = self.last()?;
        let before = number(last.year, last.season);
        let mut told: Option<(f64, f64, i32)> = None;
        for page in self.news_pages().iter().rev() {
            let at = number(page.year, page.season);
            if at < before - 1 {
                break;
            }
            let mut stories = page.ids.iter().filter_map(|id| Closure::parse(id));
            let Some(c) = stories.find(|c| c.link == link) else {
                continue;
            };
            if c.part == Part::OpenAgain {
                break;
            }
            told = Some(match told {
                None => (c.cost_meur, c.cost_meur, at),
                Some((latest, sum, _)) => (latest, sum + c.cost_meur, at),
            });
        }
        let (latest, mut sum, first) = told?;
        // The season in between had no story of its own: its report is still there.
        let in_between = first < before
            && !self.news_pages().iter().any(|p| {
                let mut stories = p.ids.iter().filter_map(|id| Closure::parse(id));
                number(p.year, p.season) == before && stories.any(|c| c.link == link)
            });
        if in_between && let Some(r) = last.turn.economy2.as_ref() {
            sum += transport_cost(r);
        }
        Some((latest, sum))
    }

    /// Kind of the link and the names of its ends; nothing when the game has no such link (a save of another package).
    fn closed_line(&self, link: &str) -> Option<(Mode, &str, &str)> {
        let effect = economy2::model(&self.cfg)?.transport.as_ref()?;
        let links = &effect.transport.graph.links;
        let i = links.iter().position(|l| l.id == link)?;
        let (from, to) = effect.ends(i)?;
        Some((links[i].mode, from.name, to.name))
    }

    pub(super) fn closure_headline(&self, id: &str) -> Option<String> {
        let c = Closure::parse(id)?;
        let (mode, from, to) = self.closed_line(&c.link)?;
        Some(headline(c.part, mode, from, to))
    }

    /// The story `id` of `page`. Its link leads to the line on the map while the report of the season is there.
    pub(super) fn closure_story(
        &self,
        id: &str,
        page: &FrontPage,
        latest: bool,
    ) -> Option<NewsStory> {
        let c = Closure::parse(id)?;
        let (mode, from, to) = self.closed_line(&c.link)?;
        let (days, lines, cost) = (c.days, c.lines, c.cost_meur);
        let story = match c.part {
            Part::Closed => format!(
                "The line stays closed (days: {days}). Goods take other routes or wait. Closed lines in the country this season: {lines}. All of them cost the economy about {cost:.0} million EUR; lines that were only slow are not counted."
            ),
            Part::StillClosed => format!(
                "The line stays closed (days in all: {days}). Closed lines in the country this season: {lines}. All of them cost the economy about {cost:.0} million EUR, at least twice as much as told before. Lines that were only slow are not counted."
            ),
            Part::OpenAgain => format!(
                "The line was closed over more than one season (days in all: {days}). In these seasons all closed lines together cost the economy about {cost:.0} million EUR."
            ),
        };
        let deck = match c.part {
            Part::OpenAgain => "The long closure is over",
            _ => deck(mode, c.cause),
        };
        Some(NewsStory {
            id: id.into(),
            label: "Transport".into(),
            headline: headline(c.part, mode, from, to),
            deck: deck.into(),
            story,
            date: item_date(page.year, page.season, c.day),
            weight: WEIGHT,
            effects: vec![
                "The report itself changes nothing; what happened is already counted.".into(),
            ],
            source: "events of this campaign, simulated".into(),
            link: if latest {
                format!("transport:{}", c.link)
            } else {
                String::new()
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_id_of_a_story_holds_the_closure() {
        for ((cause, _), (part, _)) in CAUSES.into_iter().zip(PARTS.into_iter().cycle()) {
            let c = Closure {
                part,
                cause,
                day: 41,
                days: 12,
                lines: 3,
                cost_meur: 17.2,
                link: "rail:A-B".into(),
            };
            assert_eq!(Closure::parse(&c.id()), Some(c));
        }
        assert_eq!(Closure::parse("closure:flood:1:2"), None);
        assert_eq!(Closure::parse("grace"), None);
    }
}
