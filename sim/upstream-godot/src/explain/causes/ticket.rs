//! Pages of the flat-rate tickets. That of the national one (`upstream_game::economy2::passengers::tickets`): what it does this season, step by step from its price to
//! the fares that the railways lose, and what is known about each step. Travel gained and avoided stand as ranges, because the record does not
//! prove an effect on travel (`docs/research/klimaticket.md`, section 11). The page of the tickets of the states (section 13) lists their holders.

use upstream_game::economy2::{
    self,
    passengers::{rules::PassengerRules, state_tickets::StateTicketReport, tickets::TicketReport},
};

use super::transport::kind;
use super::{Builder, Link, Page};
use crate::explain::{fog::Source, two_digits};
use crate::ticket_api::{Which, law_of, passed};

/// The page `ticket`; `None` without the switch and without a valid ticket.
pub(super) fn page(b: &Builder) -> Option<Page> {
    let model = economy2::model(b.ctx.campaign.config())?;
    let rules = &model.passengers.as_ref()?.rules;
    let report = b.ctx.outcome.turn.economy2.as_ref()?.passengers.as_ref()?;
    Some(b.ticket(report.tickets.as_ref()?, rules))
}

/// The page `state_tickets`; `None` without the switch and before the first law of a state.
pub(super) fn states(b: &Builder) -> Option<Page> {
    let cfg = b.ctx.campaign.config();
    let rules = &economy2::model(cfg)?.passengers.as_ref()?.rules;
    let report = b.ctx.outcome.turn.economy2.as_ref()?.passengers.as_ref()?;
    let name = |state: u32| {
        let law = law_of(cfg, Which::State(state));
        law.map(|l| l.name.clone()).unwrap_or_default()
    };
    let rows = report.state_tickets.iter().filter(|t| t.price.is_some());
    let rows: Vec<_> = rows.map(|t| (name(t.state), t)).collect();
    // As in `economy_ticket_list`: a recorded price is evidence, whatever it is in prices of 2020.
    let own = |state: u32| {
        let law = law_of(cfg, Which::State(state));
        law.and_then(|l| passed(b.ctx.campaign, &l.id, &[]))
            .is_some()
    };
    let beyond = rows.iter().any(|r| r.1.beyond_evidence && own(r.1.state));
    (!rows.is_empty()).then(|| b.state_tickets(rows, rules, beyond))
}

impl Builder<'_, '_> {
    /// `rows`: the laws in force with their names; `beyond`: the player set a price below all evidence.
    pub(in crate::explain) fn state_tickets(
        &self,
        mut rows: Vec<(String, &StateTicketReport)>,
        rules: &PassengerRules,
        beyond: bool,
    ) -> Page {
        let whole = |x: f64| format!("{x:.0}");
        let evidence_from = whole(rules.tickets.evidence_from.get());
        let limit = [("limit", evidence_from.as_str())];
        let mut page = self.page("state_tickets", &limit, Vec::new());
        if beyond {
            page.text = format!(
                "{} {}",
                page.text,
                self.ctx.text("state_tickets.beyond", &limit)
            );
        }
        let thousand = |x: f64| self.ctx.text("ticket.thousand", &[("n", &whole(x))]);
        let sum = |of: fn(&StateTicketReport) -> f64| rows.iter().map(|r| of(r.1)).sum::<f64>();
        let all = sum(|t| t.holders);
        for (key, x) in [
            ("figure.state_tickets_holders", all),
            ("figure.state_tickets_national", sum(|t| t.national)),
        ] {
            page.figures
                .push(self.figure(key, Some(thousand(x)), Source::Model));
        }
        rows.sort_by(|a, b| b.1.holders.total_cmp(&a.1.holders));
        for (name, t) in rows {
            page.links.push(Link {
                id: String::new(),
                text: name,
                value: thousand(t.holders),
                share: Some(t.holders / all.max(1e-9)),
                source: Source::Model,
                units: Vec::new(),
                open: String::new(),
            });
        }
        let r = &rules.state_tickets;
        page.evidence = [
            ("evidence.state_tickets_spread", kind(&r.spread)),
            ("evidence.travel_state_tickets", kind(&r.effect)),
        ]
        .into_iter()
        .map(|(key, (status, _))| (self.ctx.text(key, &[]), self.ctx.text(status, &[])))
        .collect();
        page.act
            .push(self.act("act.state_ticket_law", "law:transport"));
        page
    }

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
