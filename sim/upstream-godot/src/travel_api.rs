//! Accessors of the passenger travel (`upstream_game::economy2::passengers`) for the readings "Load" and "Condition" of the map layer
//! "Transport" and for the tab "Travel this season" of the window "Economy". All of them only read; everything is empty without the coupling
//! `passengers` or without its tables in the package.
//!
//! **What a view must say.** Travellers from abroad are missing: links to the border hold 0 to 20 % of the persons of their counts. The load of
//! a line with `counted` false is filled by a rule and probably too high. The travel of the years before 2024 grows too slowly against the
//! record. Faults on single lines are drawn, not predicted.

use godot::prelude::*;

use upstream_game::economy2::{
    self,
    passengers::{
        self, Passengers, state_tickets::StateTicketReport, tickets::TicketReport, view::Km,
    },
    transport::view::PlaceView,
};

use crate::actions::Campaign;
use crate::actions_api::UpstreamActions;
use crate::transport_api::{CRS, at};

/// Values by car, railway and other public transport.
fn by_mode(km: &Km) -> VarDictionary {
    let mut d = VarDictionary::new();
    for (name, x) in ["car", "rail", "transit"].into_iter().zip(km) {
        d.set(name, *x);
    }
    d
}

/// Why the travel of the last season differs from that of a year before; `None` without the travel and in its first year.
pub(crate) fn change_of(c: &Campaign) -> Option<passengers::view::Change> {
    let next = c.state();
    let p = economy2::model(c.config())?.passengers.as_ref()?;
    let s = next.economy2.as_ref()?.passengers.as_ref()?;
    // The state already stands at the next season.
    let (year, season) = match next.season_of_year() {
        0 => (next.year() - 1, 3),
        n => (next.year(), n - 1),
    };
    p.change(s, year, season)
}

impl UpstreamActions {
    /// The model of the travel, and its state and report of the last season.
    fn travel(&self) -> Option<(&Passengers, &passengers::State, &passengers::Report)> {
        let (c, m, r) = self.economy2()?;
        let state = c.state().economy2.as_ref()?.passengers.as_ref()?;
        Some((m.passengers.as_ref()?, state, r.passengers.as_ref()?))
    }

    /// The reports on the tickets of the last season, with or without the travel: the national one and those of the states.
    pub(crate) fn ticket_reports(&self) -> Option<(Option<&TicketReport>, &[StateTicketReport])> {
        let (_, _, r) = self.economy2()?;
        let travel = r.passengers.as_ref();
        let travel = travel.map(|r| (r.tickets.as_ref(), r.state_tickets.as_slice()));
        let holders = r.holders.as_ref();
        travel.or(holders.map(|r| (r.tickets.as_ref(), r.state_tickets.as_slice())))
    }

    /// Id of the law on the ticket of a state; empty without one.
    fn state_law(&self, state: u32) -> String {
        let laws = self.economy2().map(|(c, _, _)| &c.config().policies);
        let own = laws.into_iter().flatten().find(|p| {
            p.kind == upstream_game::data::PolicyKind::StateTicket && p.state == Some(state)
        });
        own.map(|p| p.id.clone()).unwrap_or_default()
    }
}

/// What stands behind the holders of a ticket: `basis` ("record": counted; "after": the last count, moved by recorded prices; "response": the
/// count moved by the model for a price or a time of the player; "range": no ticket was recorded then, drawn from a range), `recorded_k`
/// (thousand persons at the recorded prices and times) and, only for "range", `holders_range` (`low` and `high`, thousand persons).
fn known(d: &mut VarDictionary, basis: &str, recorded: f64, range: Option<[f64; 2]>) {
    d.set("basis", basis);
    d.set("recorded_k", recorded);
    if let Some([low, high]) = range {
        let mut r = VarDictionary::new();
        r.set("low", low);
        r.set("high", high);
        d.set("holders_range", &r);
    }
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Whether the game simulates the travel of persons (the readings and the tab exist only then).
    #[func]
    fn economy_travel_on(&self) -> bool {
        self.travel().is_some()
    }

    /// The lines of the passenger travel in the last season. `crs` of the positions; `lines`: `id`, `mode` ("road", "rail"), `link` (place in
    /// `links` of `economy_transport`, -1 for a line that the freight does not use), `from`, `to` (names), `a`, `b` (km east and north),
    /// `km`, `abroad`, `open`, `new` (opened after the base year: show a range, no single number of persons), `counted` (false: load of the base year filled by a rule), `persons` (a day, both directions, without
    /// travellers from abroad), `light` (cars a day in both directions, or passenger trains a day and direction), `heavy` (lorries, or goods
    /// trains), `share` (of the capacity in use), `hours` and `usual_hours` (time on the line now and in the base year), `condition` (1 new,
    /// 0 worn out), `days_closed`, `days_slow`, `lost_kh` (thousand person-hours lost by closures, slow days and faults).
    #[func]
    fn economy_travel_lines(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some((p, s, _)), Some((_, m, _))) = (self.travel(), self.economy2()) else {
            return d;
        };
        let Some(t) = &m.transport else {
            return d;
        };
        let nodes = &t.transport.graph.nodes;
        let mut lines: Array<VarDictionary> = Array::new();
        for l in p.lines_view(s) {
            let [a, b] = [l.ends.0, l.ends.1].map(|n| PlaceView {
                id: &nodes[n].id,
                name: &nodes[n].name,
                lon: nodes[n].lon,
                lat: nodes[n].lat,
            });
            let mut x = VarDictionary::new();
            x.set("id", l.id);
            x.set(
                "mode",
                match l.rail {
                    true => "rail",
                    false => "road",
                },
            );
            x.set("link", l.link.map_or(-1, |l| l as i64));
            x.set("from", a.name);
            x.set("to", b.name);
            x.set("a", at(&a));
            x.set("b", at(&b));
            x.set("km", l.km);
            x.set("abroad", l.abroad);
            x.set("open", l.open);
            x.set("new", l.new);
            x.set("counted", l.counted);
            x.set("persons", l.persons);
            x.set("light", l.light);
            x.set("heavy", l.heavy);
            x.set("share", l.share);
            x.set("hours", l.hours);
            x.set("usual_hours", l.usual_hours);
            x.set("condition", l.condition);
            x.set("days_closed", l.days_closed);
            x.set("days_slow", l.days_slow);
            x.set("lost_kh", l.lost_kh);
            lines.push(&x);
        }
        d.set("crs", CRS);
        d.set("lines", &lines);
        d
    }

    /// Travel of the last season: `trips` (million) and `km` (bn person-km), each by `car`, `rail` and `transit`; `congestion_mh`,
    /// `closure_mh`, `slow_mh`, `fault_mh` (million person-hours lost), `lost_k` and `switched_k` (thousand trips that closures prevented, and
    /// that took another mode), `cost_meur` (value of the time and trips lost by closures, slow lines and faults; dense traffic is not in it),
    /// `without_path` (goods trains a day that find no path, all lines together; the freight does not react to it).
    #[func]
    fn economy_travel(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((_, _, r)) = self.travel() else {
            return d;
        };
        d.set("trips", &by_mode(&r.trips));
        d.set("km", &by_mode(&r.km));
        d.set("congestion_mh", r.congestion_hours);
        d.set("closure_mh", r.closure_hours);
        d.set("slow_mh", r.slow_hours);
        d.set("fault_mh", r.fault_hours);
        d.set("lost_k", r.lost);
        d.set("switched_k", r.switched);
        d.set("cost_meur", r.cost_meur);
        d.set("without_path", r.freight_without_path);
        d
    }

    /// Why the travel differs from the same season of the year before; empty in the first year. `trips_now`, `trips_before` (million),
    /// `now`, `before` (bn person-km) and the parts of the change of the person-km, which add up to it: `people` (people and jobs), `income`,
    /// `prices`, `trains` (offered in the country), `lines` (new lines, and other times by the traffic) and, only with `tickets.enabled`,
    /// `tickets` (the national ticket) and, only with `state_tickets.enabled`, `state_tickets`. Each by `car`, `rail` and `transit`. It runs a part of the model again: ask only when the page is open, once a season.
    #[func]
    fn economy_travel_change(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(x) = self.economy2().and_then(|(c, _, _)| change_of(c)) else {
            return d;
        };
        for (name, km) in [
            ("trips_now", &x.trips_now),
            ("trips_before", &x.trips_before),
            ("now", &x.now),
            ("before", &x.before),
            ("people", &x.people_and_jobs),
            ("income", &x.income),
            ("prices", &x.prices),
            ("trains", &x.trains),
            ("lines", &x.lines),
        ] {
            d.set(name, &by_mode(km));
        }
        if self.travel().is_some_and(|(p, _, _)| p.tickets.is_some()) {
            d.set("tickets", &by_mode(&x.tickets));
        }
        if self
            .travel()
            .is_some_and(|(p, _, _)| p.state_tickets.is_some())
        {
            d.set("state_tickets", &by_mode(&x.state_tickets));
        }
        d
    }

    /// The flat-rate ticket for the whole country in the last season; empty without `tickets.enabled` and without a valid ticket. `price` (EUR a
    /// year at full price, -1 after a repeal), `holders_k` and `reduced_k` (thousand persons at the full and at the reduced price), `rail_km` and
    /// `transit_km` (bn person-km of the holders); million EUR of the season: `revenue_meur`, `lost_fares_meur` (fares that the holders would have
    /// paid for the travel they would have made anyway), `compensation_meur` (paid for all their travel), `sales_meur`; `rail_gained` and
    /// `car_avoided` (bn person-km, each `low` and `high`); `crowded` and `full` (railway lines with more than 60 % and with all of their seats
    /// taken), what stands behind the holders ([`known`]), `beyond_evidence` (cheaper than the national ticket ever was in the record). Money at prices of 2020; it is reported and not booked.
    /// **A view must say:** the record does not prove an effect on travel, so it shows both ends and no single figure.
    /// In a game without the travel of persons (`travel` false) only the price, the holders with their basis, `revenue_meur`, `sales_meur` and
    /// `beyond_evidence` are there: the rest is not simulated.
    #[func]
    pub(crate) fn economy_tickets(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(t) = self.ticket_reports().and_then(|(t, _)| t) else {
            return d;
        };
        let travel = self.travel().is_some();
        d.set("travel", travel);
        d.set("price", t.price.unwrap_or(-1.0));
        d.set("holders_k", t.holders[0]);
        d.set("reduced_k", t.holders[1]);
        known(&mut d, t.basis.name(), t.recorded, t.range);
        d.set("revenue_meur", t.revenue);
        d.set("sales_meur", t.sales);
        d.set("beyond_evidence", t.beyond_evidence);
        if !travel {
            return d;
        }
        d.set("rail_km", t.km[0]);
        d.set("transit_km", t.km[1]);
        d.set("lost_fares_meur", t.lost_fares);
        d.set("compensation_meur", t.compensation);
        for (name, [low, high]) in [
            ("rail_gained", t.rail_gained),
            ("car_avoided", t.car_avoided),
        ] {
            let mut range = VarDictionary::new();
            range.set("low", low);
            range.set("high", high);
            d.set(name, &range);
        }
        d.set("crowded", i64::from(t.crowded));
        d.set("full", i64::from(t.full));
        d
    }

    /// The tickets of the states in the last season, one row by state; empty without `state_tickets.enabled`. `state` (code), `law` (id of the law
    /// in `policies`), `price` (EUR a year at full price, -1 without the law), `before` (price of the old yearly pass that is sold without the law,
    /// -1 where there was none), `holders_k` (thousand persons with the ticket or the old pass), `national_k` (those with the national ticket in
    /// its place; nobody has both), `rail_km` and `transit_km` (bn person-km of the holders inside the state); million EUR of the season at prices
    /// of 2020, reported and not booked: `revenue_meur`, `lost_fares_meur`, `compensation_meur`; `public_gained` and `car_avoided` (bn person-km
    /// against the old pass, each `low` and `high`), what stands behind the holders ([`known`]), `beyond_evidence` (cheaper than any ticket of a state ever was in the record).
    /// **A view must say:** the record does not prove an effect on travel, and which holders were counted.
    /// Without the travel of persons as `economy_tickets`.
    #[func]
    pub(crate) fn economy_state_tickets(&self) -> VarArray {
        let mut out = VarArray::new();
        let Some((_, rows)) = self.ticket_reports() else {
            return out;
        };
        let travel = self.travel().is_some();
        for t in rows {
            let mut d = VarDictionary::new();
            d.set("state", i64::from(t.state));
            d.set("law", &GString::from(&self.state_law(t.state)));
            d.set("price", t.price.unwrap_or(-1.0));
            d.set("before", t.before.unwrap_or(-1.0));
            d.set("holders_k", t.holders);
            d.set("national_k", t.national);
            known(&mut d, t.basis.name(), t.recorded, t.range);
            d.set("travel", travel);
            d.set("revenue_meur", t.revenue);
            d.set("beyond_evidence", t.beyond_evidence);
            if !travel {
                out.push(&d.to_variant());
                continue;
            }
            d.set("rail_km", t.km[0]);
            d.set("transit_km", t.km[1]);
            d.set("lost_fares_meur", t.lost_fares);
            d.set("compensation_meur", t.compensation);
            for (name, [low, high]) in [
                ("public_gained", t.public_gained),
                ("car_avoided", t.car_avoided),
            ] {
                let mut range = VarDictionary::new();
                range.set("low", low);
                range.set("high", high);
                d.set(name, &range);
            }
            out.push(&d.to_variant());
        }
        out
    }
}
