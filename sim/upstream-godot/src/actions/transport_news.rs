//! The newspaper on closed transport links: a story when the closed links of a season cost the economy much. It needs the transport links of
//! the economic model only, not the simulated news (`upstream_game::news`, off by default), and nothing reads it back.
//!
//! The front page keeps ids (`FrontPage::ids`). The id of such a story holds all that its texts need, because the report behind it lasts
//! one season: `closure:<cause>:<first day>:<days>:<closed links>:<cost>:<link>`. Saves need no new field.

use upstream_game::economy2::transport::closures::Cause;
use upstream_game::economy2::transport::graph::Mode;
use upstream_game::economy2::{self, Report};

use super::Campaign;
use super::news::{FrontPage, NewsStory, item_date};

/// Least cost of the closed links of a season that the newspaper reports, million EUR. This gives about two stories in ten simulated
/// years (`docs/modules/events.md`).
const LEAST_COST_MEUR: f64 = 5.0;

/// Start of the id of a story on a closed link.
const CLOSURE: &str = "closure:";

/// Place on the page: a story, after the historic events of the same weight.
pub(super) const WEIGHT: u32 = 2;

/// The costliest closed link of a season with what the season lost by all of them.
#[derive(Clone, Debug, PartialEq)]
struct Closure {
    cause: Cause,
    /// Day of the season; 0 for a closure of an earlier season that goes on.
    day: u32,
    /// Length in all.
    days: u32,
    lines: usize,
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
        format!(
            "{CLOSURE}{cause}:{}:{}:{}:{:.1}:{}",
            self.day, self.days, self.lines, self.cost_meur, self.link
        )
    }

    fn parse(id: &str) -> Option<Self> {
        // The name of the link comes last: it holds a ":" itself.
        let mut parts = id.strip_prefix(CLOSURE)?.splitn(6, ':');
        let cause = parts.next()?;
        Some(Self {
            cause: CAUSES.iter().find(|c| c.1 == cause)?.0,
            day: parts.next()?.parse().ok()?,
            days: parts.next()?.parse().ok()?,
            lines: parts.next()?.parse().ok()?,
            cost_meur: parts.next()?.parse().ok()?,
            link: parts.next()?.to_string(),
        })
    }
}

fn headline(mode: Mode, from: &str, to: &str) -> String {
    match mode {
        Mode::Road => format!("Road closed between {from} and {to}"),
        Mode::Rail => format!("No trains between {from} and {to}"),
        Mode::Water => format!("No ships between {from} and {to}"),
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

impl Campaign {
    /// Id of the story of a season with costly closures. A closure that the page of the season before told is not told again.
    pub(super) fn closure_news(&self, report: Option<&Report>) -> Option<String> {
        // A year of the record: its output holds the closures that really happened, not those of the simulation.
        let r = report.filter(|r| r.active)?;
        let transport = r.transport.as_ref()?;
        // Without the slow lines: the story is about closed ones.
        let cost_meur =
            r.losses.as_ref()?.causes()[economy2::shock::TRANSPORT] - transport.delay_meur;
        let closed = &transport.closed;
        let first = closed.first()?;
        if cost_meur < LEAST_COST_MEUR {
            return None;
        }
        let graph = &economy2::model(&self.cfg)?
            .transport
            .as_ref()?
            .transport
            .graph;
        let link = graph.links.get(usize::from(first.link))?.id.clone();
        let told = |id: &String| Closure::parse(id).is_some_and(|c| c.link == link);
        if first.from < 0.0
            && self
                .news_pages()
                .last()
                .is_some_and(|p| p.ids.iter().any(told))
        {
            return None;
        }
        let mut lines: Vec<u16> = closed.iter().map(|c| c.link).collect();
        lines.sort_unstable();
        lines.dedup();
        let closure = Closure {
            cause: first.cause,
            day: first.from.max(0.0) as u32,
            days: first.days.ceil() as u32,
            lines: lines.len(),
            cost_meur,
            link,
        };
        Some(closure.id())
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
        let (mode, from, to) = self.closed_line(&Closure::parse(id)?.link)?;
        Some(headline(mode, from, to))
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
        let story = format!(
            "The line stays closed (days: {}). Goods take other routes or wait. Closed lines in the country this season: {}. All of them cost the economy about {:.0} million EUR.",
            c.days, c.lines, c.cost_meur
        );
        Some(NewsStory {
            id: id.into(),
            label: "Transport".into(),
            headline: headline(mode, from, to),
            deck: deck(mode, c.cause).into(),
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
        for (cause, _) in CAUSES {
            let c = Closure {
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
