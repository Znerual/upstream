//! Page of the national flat-rate ticket (`upstream_game::economy2::passengers::tickets`): what it does this season, step by step from its price to
//! the fares that the railways lose, and what is known about each step. Travel gained and avoided stand as ranges, because the record does not
//! prove an effect on travel (`docs/research/klimaticket.md`, section 11).

use upstream_game::economy2::{
    self,
    passengers::{rules::PassengerRules, tickets::TicketReport},
};

use super::transport::kind;
use super::{Builder, Link, Page};
use crate::explain::{fog::Source, two_digits};

/// The page `ticket`; `None` without the switch and without a valid ticket.
pub(super) fn page(b: &Builder) -> Option<Page> {
    let model = economy2::model(b.ctx.campaign.config())?;
    let rules = &model.passengers.as_ref()?.rules;
    let report = b.ctx.outcome.turn.economy2.as_ref()?.passengers.as_ref()?;
    Some(b.ticket(report.tickets.as_ref()?, rules))
}

impl Builder<'_, '_> {
    pub(in crate::explain) fn ticket(&self, t: &TicketReport, rules: &PassengerRules) -> Page {
        let whole = |x: f64| format!("{x:.0}");
        let evidence_from = whole(rules.tickets.evidence_from.get());
        let mut page = self.page("ticket", &[("limit", &evidence_from)], Vec::new());
        if t.beyond_evidence {
            let more = self.ctx.text("ticket.beyond", &[("limit", &evidence_from)]);
            page.text = format!("{} {more}", page.text);
        }
        let price = match t.price {
            Some(p) => self.ctx.text("ticket.price", &[("n", &whole(p))]),
            None => self.ctx.text("ticket.repealed", &[]),
        };
        let thousand = |x: f64| self.ctx.text("ticket.thousand", &[("n", &whole(x))]);
        for (key, value, source) in [
            ("figure.ticket_price", price, Source::Books),
            ("figure.ticket_full", thousand(t.holders[0]), Source::Model),
            (
                "figure.ticket_reduced",
                thousand(t.holders[1]),
                Source::Model,
            ),
        ] {
            page.figures.push(self.figure(key, Some(value), source));
        }
        // Million person-km, and never one figure for what the record leaves open.
        let km = |x: f64| whole(two_digits(1e3 * x));
        let span = |[low, high]: [f64; 2]| {
            let ends = [("low", km(low.min(high))), ("high", km(low.max(high)))];
            let ends = ends.each_ref().map(|(k, v)| (*k, v.as_str()));
            self.ctx.text("ticket.span", &ends)
        };
        let meur = |x: f64| self.ctx.text("ticket.meur", &[("n", &whole(x))]);
        for (key, value) in [
            (
                "link.ticket_km",
                self.ctx.text("ticket.km", &[("n", &km(t.km[0]))]),
            ),
            ("link.ticket_gained", span(t.rail_gained)),
            ("link.ticket_car", span(t.car_avoided)),
            ("link.ticket_revenue", meur(t.revenue)),
            ("link.ticket_lost", meur(t.lost_fares)),
            ("link.ticket_compensation", meur(t.compensation)),
        ] {
            page.links.push(Link {
                id: String::new(),
                text: self.ctx.text(key, &[]),
                value,
                share: None,
                source: Source::Model,
                units: Vec::new(),
                open: String::new(),
            });
        }
        let r = &rules.tickets;
        page.evidence = [
            ("evidence.ticket_holders", kind(&r.holders)),
            ("evidence.ticket_spread", kind(&r.spread)),
            ("evidence.ticket_effect", kind(&r.effect)),
            ("evidence.ticket_reduced", kind(&r.reduced)),
            ("evidence.ticket_seats", kind(&rules.supply.crowding)),
            ("evidence.ticket_sales", kind(&r.sales_eur)),
        ]
        .into_iter()
        .map(|(key, (status, _))| (self.ctx.text(key, &[]), self.ctx.text(status, &[])))
        .collect();
        page.act.push(self.act("act.ticket_law", "law:transport"));
        page
    }
}
