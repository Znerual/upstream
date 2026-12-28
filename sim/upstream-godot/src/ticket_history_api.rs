//! Accessor of the recorded tickets of public transport (`upstream_game::economy2::passengers::ticket_record`) for the part "Tickets of the
//! record" of the tab "Travel this season". It is there in a game that does not run the model of the tickets (the default), only reads, and
//! gives nothing from after the date of the game.
//!
//! **What a view must say:** the game does not simulate an effect of these tickets on travel, and every mark of a figure.

use godot::prelude::*;

use upstream_game::economy2::{
    self,
    passengers::ticket_record::{Count, NATIONAL, Origin, Price, TicketRecord},
};

use crate::actions::Campaign;
use crate::actions_api::UpstreamActions;
use crate::game::Game;

/// The record; `None` without the economic model, without the tables, and in a game that runs the model of the tickets.
pub(crate) fn shown(c: &Campaign) -> Option<&TicketRecord> {
    let m = economy2::model(c.config())?;
    if m.passengers.as_ref().is_some_and(|p| p.tickets.is_some()) {
        return None;
    }
    c.ticket_record()
}

fn origin(o: &Origin) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("source", &GString::from(&o.source));
    let marks: PackedStringArray = o.marks.iter().map(GString::from).collect();
    d.set("marks", &marks);
    d
}

fn price(p: &Price) -> VarDictionary {
    let mut d = origin(&p.origin);
    d.set("year", p.year);
    d.set("since", &GString::from(&p.since));
    d.set("nominal", p.nominal);
    d.set("real", p.real);
    d
}

fn count(c: &Count) -> VarDictionary {
    let mut d = origin(&c.origin);
    d.set("date", &GString::from(&c.date));
    d.set("holders_k", c.holders[0] + c.holders[1]);
    d.set("reduced_k", c.holders[1]);
    d
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// The recorded tickets up to the date of the game. `tickets`: one entry for each that was on sale by then, the national one first: `area`
    /// (0, or the code of the state), `name` (of the state, empty for the national one), `prices` (one for each year and each change: `year`,
    /// `since`, `nominal` as sold and `real` in prices of 2020, EUR a year), `counts` (`date`, `holders_k` and of these `reduced_k` at the
    /// reduced price of the national ticket, thousand persons) and `last_count` (the record has no later one). `expense` of the national
    /// ticket by finished year: `year`, `meur`, `sales_meur`, `budget_meur`. Every price, count and expense has its `source` and `marks`:
    /// "estimated", "press" (only from the press), "mean" (of variants), "split" (one count for two states), "doubtful". `prices_to` is the
    /// last year with a price, `date` that of the game and `year` its year. Dates are "2021-10-26", or "2021-10" where the source names no day.
    /// Empty without the tables and in a game that runs the model of the tickets (`economy_tickets_on`).
    #[func]
    fn economy_ticket_history(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return d;
        };
        // The day on which the coming season begins, as the head of the screen names it; the seasons of the campaign's state count from its start.
        let date = sim.bind().game.as_ref().and_then(Game::current_date);
        let (Some(record), Some(m), Some(date)) = (shown(c), economy2::model(c.config()), date)
        else {
            return d;
        };
        let today = (date.year, date.month, date.day);
        let mut tickets: Array<VarDictionary> = Array::new();
        for k in record.known(today) {
            let state = m.tables.states.iter().find(|s| s.code == k.area);
            if k.area != NATIONAL && state.is_none() {
                continue;
            }
            let mut x = VarDictionary::new();
            x.set("area", i64::from(k.area));
            x.set("name", &GString::from(state.map_or("", |s| &s.name)));
            x.set("prices", &k.prices.iter().map(price).collect::<Array<_>>());
            x.set("counts", &k.counts.iter().map(count).collect::<Array<_>>());
            x.set("last_count", k.last_count);
            tickets.push(&x);
        }
        let expense = record.expense(today).map(|e| {
            let mut x = origin(&e.origin);
            x.set("year", e.year);
            x.set("meur", e.all);
            x.set("sales_meur", e.sales);
            x.set("budget_meur", e.budget);
            x
        });
        d.set("tickets", &tickets);
        d.set("expense", &expense.collect::<Array<_>>());
        d.set("prices_to", record.prices_to);
        d.set("year", today.0);
        d.set("date", &GString::from(&date.to_string()));
        d
    }
}
