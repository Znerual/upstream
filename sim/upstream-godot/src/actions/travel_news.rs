//! The travel of persons (`upstream_game::economy2::passengers`) in the season report and in the newspaper: one line when closed and slow lines
//! cost the travellers much time, and a story when a line of the building plans opens. Without the coupling `passengers` nothing here does
//! anything, and nothing reads it back.
//!
//! The id of a story is `opening:<name>`, the name of the work in `transport/passengers/openings.csv` (`rail:BRU-WRN:semmering` has the name
//! `semmering`). Lines of the same work that open together share a story.

use upstream_game::economy2::passengers::{Passengers, network::Line};
use upstream_game::economy2::{self, Report};

use super::news::{FrontPage, NewsStory, item_date};
use super::transport_news::WEIGHT;
use super::{Campaign, Message};
use crate::calendar::Date;

/// Least time that closed, slow and faulty lines cost the travellers of a season that the report tells, million hours
/// (docs/modules/events.md: how often a campaign reaches it).
const LEAST_HOURS_M: f64 = 3.0;

const OPENING: &str = "opening:";
/// Openings come with the change of the timetable in the middle of December, the first month of the winter.
const DAY: u32 = 13;

fn work(line: &Line) -> &str {
    line.id.rsplit(':').next().unwrap_or(&line.id)
}

/// The largest cause of the lost hours.
fn cause(hours: [f64; 3]) -> &'static str {
    let [closures, slow, faults] = hours;
    if slow >= closures && slow >= faults {
        "slow lines"
    } else if closures >= faults {
        "closed lines"
    } else {
        "broken rails"
    }
}

impl Campaign {
    fn passengers(&self) -> Option<&Passengers> {
        economy2::model(&self.cfg)?.passengers.as_ref()
    }

    /// Names of the ends of a line of the travel.
    fn line_ends(&self, line: &Line) -> Option<(&str, &str)> {
        let nodes = &economy2::model(&self.cfg)?
            .transport
            .as_ref()?
            .transport
            .graph
            .nodes;
        Some((&nodes.get(line.a)?.name, &nodes.get(line.b)?.name))
    }

    /// One line of the season report on the time that travellers lost.
    pub(super) fn travel_message(&self, report: Option<&Report>) -> Option<Message> {
        let r = report?.passengers.as_ref()?;
        let hours = [r.closure_hours, r.slow_hours, r.fault_hours];
        let all: f64 = hours.iter().sum();
        if all < LEAST_HOURS_M {
            return None;
        }
        let first = r.trouble.first()?;
        let (from, to) = self.line_ends(self.passengers()?.line(&first.line)?)?;
        Some(Message {
            kind: "transport".into(),
            text: format!(
                "Travellers lost about {all:.1} million hours in the simulation this season, most of them through {}. The largest loss: {from} – {to}.",
                cause(hours)
            ),
        })
    }

    /// Ids of the stories on the lines that open with the season that starts on `date`.
    pub(super) fn opening_news(&self, report: Option<&Report>, date: Date) -> Vec<String> {
        let (Some(p), Some(_)) = (
            self.passengers(),
            report.and_then(|r| r.passengers.as_ref()),
        ) else {
            return Vec::new();
        };
        let season = date.season().index() as u32;
        let mut ids: Vec<String> = p
            .opened_in(date.season_year(), season)
            .iter()
            .map(|l| format!("{OPENING}{}", work(l)))
            .collect();
        ids.dedup();
        ids
    }

    /// The lines of the work behind the id of a story.
    fn opened(&self, id: &str) -> Option<Vec<&Line>> {
        let name = id.strip_prefix(OPENING)?;
        let lines = &self.passengers()?.network.lines;
        let of: Vec<&Line> = lines
            .iter()
            .filter(|l| l.opens.is_some() && work(l) == name)
            .collect();
        (!of.is_empty()).then_some(of)
    }

    /// The ends of the work: those of its lines that only one of them has.
    fn work_ends(&self, lines: &[&Line]) -> Option<(&str, &str)> {
        let mut ends: Vec<(&str, usize)> = Vec::new();
        for l in lines {
            let (a, b) = self.line_ends(l)?;
            for name in [a, b] {
                match ends.iter_mut().find(|e| e.0 == name) {
                    Some(e) => e.1 += 1,
                    None => ends.push((name, 1)),
                }
            }
        }
        let mut outer = ends.iter().filter(|e| e.1 == 1).map(|e| e.0);
        Some((outer.next()?, outer.next()?))
    }

    pub(super) fn opening_headline(&self, id: &str) -> Option<String> {
        let (from, to) = self.work_ends(&self.opened(id)?)?;
        Some(format!("New railway line between {from} and {to}"))
    }

    pub(super) fn opening_story(
        &self,
        id: &str,
        page: &FrontPage,
        latest: bool,
    ) -> Option<NewsStory> {
        let lines = self.opened(id)?;
        let minutes = 60.0 * lines.iter().map(|l| l.hours).sum::<f64>();
        let km: f64 = lines.iter().map(|l| l.km).sum();
        Some(NewsStory {
            id: id.into(),
            label: "Transport".into(),
            headline: self.opening_headline(id)?,
            deck: "The first trains run on the new line".into(),
            story: format!(
                "The line is about {km:.0} km long, and the fastest trains need about {minutes:.0} minutes. How many people will use it is uncertain: in one of two tests on new lines the simulation was far too high. The map therefore shows a range."
            ),
            date: item_date(page.year, page.season, DAY),
            weight: WEIGHT,
            effects: vec![
                "People may choose the railway more often between places on this line.".into(),
            ],
            source: "building plans of the railway; the travel is simulated".into(),
            link: if latest {
                format!("travel:{}", lines[0].id)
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
    fn the_largest_cause_is_named() {
        assert_eq!(cause([0.1, 3.0, 0.2]), "slow lines");
        assert_eq!(cause([1.1, 0.3, 0.2]), "closed lines");
        assert_eq!(cause([0.1, 0.0, 0.2]), "broken rails");
    }
}
