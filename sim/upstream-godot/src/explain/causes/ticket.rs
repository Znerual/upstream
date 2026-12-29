//! Pages of the flat-rate tickets. That of the national one (`upstream_game::economy2::passengers::tickets`): what it does this season, step by step from its price to
//! the fares that the railways lose, and what is known about each step. Travel gained and avoided stand as ranges, because the record does not
//! prove an effect on travel (`docs/research/klimaticket.md`, section 11). The page of the tickets of the states (section 13) lists their holders.
//! In a game without the travel of persons both pages hold the holders and what they pay, and say why nothing stands there about travel (section 20).
//! Without the model a page says why the game does not simulate the tickets (section 18.7).

use upstream_game::economy2::{
    self,
    passengers::{
        holders::Basis, rules::PassengerRules, state_tickets::StateTicketReport,
        tickets::TicketReport,
    },
};

use super::transport::kind;
use super::{Builder, Link, Page};
use crate::explain::{fog::Source, two_digits};
use crate::ticket_api::{Which, law_of};
use crate::ticket_history_api::shown;

/// The page `ticket`; `None` without the switch and without a valid ticket.
pub(super) fn page(b: &Builder) -> Option<Page> {
    let m = economy2::model(b.ctx.campaign.config())?.tickets()?;
    let r = b.ctx.outcome.turn.economy2.as_ref()?;
    let from = m.tickets.evidence_from();
    if let Some(r) = &r.holders {
        return Some(b.ticket_holders(r.tickets.as_ref()?, m.rules, from));
    }
    Some(b.ticket(r.passengers.as_ref()?.tickets.as_ref()?, m.rules, from))
}

/// The page `state_tickets`; `None` without the switch and before the first law of a state.
pub(super) fn states(b: &Builder) -> Option<Page> {
    let cfg = b.ctx.campaign.config();
    let m = economy2::model(cfg)?.tickets()?;
    let from = m.states?.evidence_from();
    let r = b.ctx.outcome.turn.economy2.as_ref()?;
    let (reports, travel) = match (&r.holders, &r.passengers) {
        (Some(r), _) => (&r.state_tickets, false),
        (None, r) => (&r.as_ref()?.state_tickets, true),
    };
    let name = |state: u32| {
        let law = law_of(cfg, Which::State(state));
        law.map(|l| l.name.clone()).unwrap_or_default()
    };
    let rows = reports.iter().filter(|t| t.price.is_some());
    let rows: Vec<_> = rows.map(|t| (name(t.state), t)).collect();
    if rows.is_empty() {
        return None;
    }
    let mut page = b.state_tickets(rows, m.rules, from);
    if !travel {
        b.only_holders(
            &mut page,
            "state_tickets",
            from,
            &["evidence.travel_state_tickets"],
        );
    }
    Some(page)
}

/// The page `ticket_history`: why a game without the model of the tickets shows them only as a record; `None` in one with it.
pub(super) fn history(b: &Builder) -> Option<Page> {
    shown(b.ctx.campaign)?;
    Some(b.page("ticket_history", &[], Vec::new()))
}

/// How sure a number of holders is.
fn source(basis: Basis) -> Source {
    match basis {
        Basis::Record => Source::Measured,
        Basis::After => Source::Estimated,
        Basis::Response | Basis::Range => Source::Model,
    }
}

impl Builder<'_, '_> {
    /// Takes the travel out of a page: another text, and no line about it. `without`: the keys of its evidence that belong to the travel.
    fn only_holders(&self, page: &mut Page, id: &str, evidence_from: f64, without: &[&str]) {
        let more = self.ctx.text(
            &format!("{id}.beyond"),
            &[("limit", &format!("{evidence_from:.0}"))],
        );
        let beyond = page.text.ends_with(&more);
        page.title = self.ctx.text(&format!("{id}_holders.title"), &[]);
        page.text = self.ctx.text(&format!("{id}_holders.text"), &[]);
        if beyond {
            page.text = format!("{} {more}", page.text);
        }
        let without: Vec<_> = without.iter().map(|k| self.ctx.text(k, &[])).collect();
        page.evidence.retain(|e| !without.contains(&e.0));
    }

    /// The page of the national ticket in a game without the travel of persons.
    pub(in crate::explain) fn ticket_holders(
        &self,
        t: &TicketReport,
        rules: &PassengerRules,
        evidence_from: f64,
    ) -> Page {
        let mut page = self.ticket(t, rules, evidence_from);
        let paid = self.ctx.text("link.ticket_revenue", &[]);
        page.links.retain(|l| l.text == paid);
        let travel = ["evidence.ticket_effect", "evidence.ticket_seats"];
        self.only_holders(&mut page, "ticket", evidence_from, &travel);
        page
    }

    /// What stands behind a number of holders, in words.
    fn basis(&self, basis: Basis, range: Option<[f64; 2]>) -> String {
        let [low, high] = range.unwrap_or_default().map(|x| format!("{x:.0}"));
        let key = format!("basis.{}", basis.name());
        self.ctx.text(&key, &[("low", &low), ("high", &high)])
    }

    /// `rows`: the laws in force with their names; `evidence_from`: the lowest recorded price of a ticket of a state.
    pub(in crate::explain) fn state_tickets(
        &self,
        mut rows: Vec<(String, &StateTicketReport)>,
        rules: &PassengerRules,
        evidence_from: f64,
    ) -> Page {
        let whole = |x: f64| format!("{x:.0}");
        let beyond = rows.iter().any(|r| r.1.beyond_evidence);
        let evidence_from = whole(evidence_from);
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
        if rows.iter().any(|r| r.1.basis != Basis::Record) {
            let recorded = thousand(sum(|t| t.recorded));
            page.figures.push(self.figure(
                "figure.ticket_recorded",
                Some(recorded),
                Source::Estimated,
            ));
        }
        rows.sort_by(|a, b| b.1.holders.total_cmp(&a.1.holders));
        for (name, t) in rows {
            page.links.push(Link {
                id: String::new(),
                text: name,
                value: thousand(t.holders),
                share: Some(t.holders / all.max(1e-9)),
                source: source(t.basis),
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

    pub(in crate::explain) fn ticket(
        &self,
        t: &TicketReport,
        rules: &PassengerRules,
        evidence_from: f64,
    ) -> Page {
        let whole = |x: f64| format!("{x:.0}");
        let evidence_from = whole(evidence_from);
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
            (
                "figure.ticket_full",
                thousand(t.holders[0]),
                source(t.basis),
            ),
            (
                "figure.ticket_reduced",
                thousand(t.holders[1]),
                source(t.basis),
            ),
            (
                "figure.ticket_basis",
                self.basis(t.basis, t.range),
                source(t.basis),
            ),
        ] {
            page.figures.push(self.figure(key, Some(value), source));
        }
        if t.basis == Basis::Response && t.recorded > 0.0 {
            let recorded = thousand(t.recorded);
            page.figures.push(self.figure(
                "figure.ticket_recorded",
                Some(recorded),
                Source::Estimated,
            ));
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
