//! Page of the travel of persons (`upstream_game::economy2::passengers`): why people travelled more or less than in the same season of the year
//! before. The parts come from the model, which sets one cause after the other back to its value of a year ago (`Passengers::change`), and add
//! up to the change. The page says what the rules rest on and which tests of the model failed.

use upstream_game::economy2::{
    self,
    passengers::{rules::PassengerRules, view::Change},
};

use super::transport::kind;
use super::{Builder, Link, Page};
use crate::explain::{fog::Source, signed};
use crate::travel_api::change_of;

/// The page `travel`; `None` without the travel in the game and in its first year.
pub(super) fn page(b: &Builder) -> Option<Page> {
    let campaign = b.ctx.campaign;
    let rules = &economy2::model(campaign.config())?
        .passengers
        .as_ref()?
        .rules;
    Some(b.travel(&change_of(campaign)?, rules))
}

impl Builder<'_, '_> {
    pub(in crate::explain) fn travel(&self, c: &Change, rules: &PassengerRules) -> Page {
        let sum = |km: &[f64; 3]| km.iter().sum::<f64>();
        let (now, before) = (sum(&c.now), sum(&c.before));
        let share = signed(100.0 * (now / before.max(1e-9) - 1.0), |x| {
            format!("{x:.1}")
        });
        let values = [("n", format!("{now:.1}")), ("share", share)];
        let values: Vec<_> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let mut page = self.page("travel", &values, Vec::new());
        // Million person-km: the parts of a quiet year are small.
        let million = |x: f64| signed(1e3 * x, |x| format!("{x:.0}"));
        for (key, m) in [
            ("figure.travel_car", 0),
            ("figure.travel_rail", 1),
            ("figure.travel_transit", 2),
        ] {
            let text = self.ctx.text(
                "travel.against",
                &[
                    ("n", &format!("{:.2}", c.now[m])),
                    ("before", &format!("{:.2}", c.before[m])),
                ],
            );
            page.figures
                .push(self.figure(key, Some(text), Source::Estimated));
        }
        let mut parts = vec![
            ("link.travel_people", &c.people_and_jobs),
            ("link.travel_income", &c.income),
            ("link.travel_prices", &c.prices),
            ("link.travel_trains", &c.trains),
            ("link.travel_lines", &c.lines),
        ];
        if rules.tickets.enabled {
            parts.push(("link.travel_tickets", &c.tickets));
        }
        if rules.state_tickets.enabled {
            parts.push(("link.travel_state_tickets", &c.state_tickets));
        }
        parts.sort_by(|a, b| sum(b.1).abs().total_cmp(&sum(a.1).abs()));
        // The largest part has a full bar: against the whole change, parts of both signs would pass 100 %.
        let most = sum(parts[0].1).abs().max(1e-9);
        for (key, km) in parts {
            let values = [km[0], km[1], km[2], sum(km)].map(million);
            page.links.push(Link {
                id: String::new(),
                text: self.ctx.text(
                    "travel.modes",
                    &[
                        ("cause", &self.ctx.text(key, &[])),
                        ("car", &values[0]),
                        ("rail", &values[1]),
                        ("other", &values[2]),
                    ],
                ),
                value: self.ctx.text("travel.part", &[("n", &values[3])]),
                share: Some(sum(km) / most),
                source: Source::Estimated,
                units: Vec::new(),
                open: String::new(),
            });
        }
        let (d, s) = (&rules.demand, &rules.supply);
        page.evidence = [
            ("evidence.travel_income", kind(&d.income)),
            ("evidence.travel_cost", kind(&d.elasticity)),
            ("evidence.travel_trains", kind(&d.service)),
            ("evidence.travel_habit", kind(&d.adjust_per_year)),
            ("evidence.travel_roads", kind(&s.bpr)),
            ("evidence.travel_rail", kind(&s.rail_delay)),
        ]
        .into_iter()
        .chain(
            rules
                .tickets
                .enabled
                .then(|| ("evidence.travel_tickets", kind(&rules.tickets.effect))),
        )
        .chain(rules.state_tickets.enabled.then(|| {
            (
                "evidence.travel_state_tickets",
                kind(&rules.state_tickets.effect),
            )
        }))
        .map(|(key, (status, _))| (self.ctx.text(key, &[]), self.ctx.text(status, &[])))
        .collect();
        page
    }
}
