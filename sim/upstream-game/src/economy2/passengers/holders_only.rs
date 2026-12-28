//! The flat-rate tickets without the travel of persons: who holds them and what they pay (`docs/research/klimaticket.md`, section 20).
//!
//! The rule for the holders passed its test on unseen passes, the rule for their travel did not. This is the first without the second: the same
//! record, response and laws as in [`super::tickets`] and [`super::state_tickets`], but no fare, no train and no road reacts. Fares lost,
//! compensation and travel gained are not known here, so the reports leave them at zero and a view must not show them.
//!
//! On with `holders.enabled` of `passengers.toml`, only where the coupling `passengers` is off.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::super::csv::Csv;
use super::rules::PassengerRules;
use super::state_tickets::{self, StateTicketReport, StateTickets};
use super::tickets::{self, Holders, TicketReport, Tickets};
use super::{holders, read};
use crate::data::Config;
use crate::state::CountryState;

/// The record and the rules of the tickets.
#[derive(Debug)]
pub struct HoldersOnly {
    pub rules: PassengerRules,
    pub tickets: Tickets,
    /// `None` for a package without the tables of the states.
    pub states: Option<StateTickets>,
}

/// What persists between seasons.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    national: Option<Holders>,
    states: Vec<holders::Stock>,
}

/// Results of a season. In both kinds of report the travel, the fares lost and the compensation are zero.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Report {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tickets: Option<TicketReport>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub state_tickets: Vec<StateTicketReport>,
}

/// What the game gives a season.
#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub year: i32,
    /// 0 winter to 3 autumn.
    pub season: u32,
    /// People of the country, and by code of a state against the base year.
    pub nation: f64,
    pub people: &'a dyn Fn(u32) -> f64,
    /// Prices in force, EUR a year in prices of 2020.
    pub ticket: Option<f64>,
    pub state_ticket: &'a dyn Fn(u32) -> Option<f64>,
}

impl HoldersOnly {
    /// Reads `transport/passengers/` of a package; `dir` is the folder `transport/`. `None` for a package without the record of the tickets.
    pub fn load(dir: &Path, rules: &PassengerRules) -> Result<Option<Self>, String> {
        let own = dir.join("passengers");
        if !own.join("tickets.csv").is_file() || !own.join("holders.csv").is_file() {
            return Ok(None);
        }
        let mut rules = rules.clone();
        rules.tickets.enabled = true;
        rules.state_tickets.enabled = own.join("state_passes.csv").is_file();
        // Ordinary fares matter to the travel alone.
        let history = Csv::parse("passengers/history.csv", "year,ordinary\n2024,1\n")?;
        let file = |name: &str| read(&own, name);
        let Some(tickets) = Tickets::parse(&rules.tickets, file, &history)? else {
            return Ok(None);
        };
        let states = StateTickets::parse(&rules, Some(&tickets), file)?;
        Ok(Some(Self {
            rules,
            tickets,
            states,
        }))
    }

    /// One season; changes `s`.
    pub fn season(&self, s: &mut State, x: &Input) -> Report {
        let time = (x.year, x.season);
        // Every start lies in the record, so nothing is drawn and the seed does not matter.
        let first = s.national.is_none();
        let t = &self.tickets;
        t.advance(&mut s.national, x.ticket, time, 0, first);
        let mut out = Report {
            tickets: s
                .national
                .as_ref()
                .and_then(|h| t.holders_report(h, x.ticket, x.nation)),
            state_tickets: Vec::new(),
        };
        if let Some(states) = &self.states {
            let n = s.national.as_ref().map_or([0.0; 2], |h| h.mean(&t.rules));
            states.advance(&mut s.states, t, n, time, 0, x.state_ticket);
            let rows = states.areas.iter().zip(&s.states);
            out.state_tickets = rows
                .map(|(a, stock)| {
                    let price = (x.state_ticket)(a.state);
                    states.holders_report(a, stock, &t.rules, n[0], price, (x.people)(a.state))
                })
                .collect();
        }
        out
    }
}

/// Prices of the laws in force for a season of the campaign.
pub fn play(m: &HoldersOnly, cfg: &Config, st: &CountryState, s: &mut State) -> Report {
    let d = &m.rules.demand;
    let nation = st.population / d.base_people.get();
    let base = f64::from(d.base_year.get()) + 0.5;
    let now = f64::from(st.year()) + (f64::from(st.season_of_year()) + 0.5) / 4.0;
    let people = |code: u32| {
        let path = cfg.population.as_ref();
        nation * path.map_or(1.0, |x| x.share_index(code, base, now))
    };
    m.season(
        s,
        &Input {
            year: st.year(),
            season: st.season_of_year(),
            nation: st.population,
            people: &people,
            ticket: tickets::in_force(cfg, st),
            state_ticket: &|code| state_tickets::in_force(cfg, st, code),
        },
    )
}
