//! Elections of real parties for the front end (`upstream_game::voters::coupling`, `docs/modules/politics-voters.md`, section 17). All
//! dictionaries are empty when one draw decides the elections.

use std::path::Path;

use godot::prelude::*;

use upstream_game::data::Config;
use upstream_game::voters::Range;
use upstream_game::voters::coupling::{self, Held, LISTS, State};
use upstream_game::voters::founding::Choice;
use upstream_game::voters::persons::{self, Office};
use upstream_game::voters::rules::Voters;

use crate::actions::Campaign;
use crate::actions::elections::{list_id, when};
use crate::actions_api::UpstreamActions;

fn g(s: &str) -> GString {
    GString::from(s)
}

/// The choice of the start screen: "" (the party of the head of government), a camp, `split:CAMP` or `outside`.
pub(crate) fn choice(party: &str, name: &str) -> Choice {
    let name = name.trim().to_string();
    match party.split_once(':') {
        Some((_, origin)) => Choice::Split {
            origin: origin.into(),
            name,
        },
        None if party == "outside" => Choice::Outside { name },
        None if party.is_empty() => Choice::Government,
        None => Choice::Party(party.into()),
    }
}

/// Lists of an election by seats and votes: `id`, `name`, `share` and `before` (percent), `expected`, `seats`, `own`, `causes` (points by
/// `coupling::CAUSES`; empty for a state).
fn lists(v: &Voters, s: &State, h: &Held) -> Array<VarDictionary> {
    coupling::by_size(&h.result, &h.seats)
        .into_iter()
        .filter(|i| h.result[*i] > 0.0 || h.before[*i] > 0.0)
        .map(|i| {
            let mut x = VarDictionary::new();
            x.set("id", list_id(i));
            x.set("name", coupling::name(v, s, i, h.at));
            x.set("share", 100.0 * h.result[i]);
            x.set("before", 100.0 * h.before[i]);
            x.set("expected", 100.0 * h.expected[i]);
            x.set("seats", i64::from(h.seats[i]));
            x.set("own", i == s.party && h.area == 0);
            let causes: PackedFloat64Array = h.causes.iter().map(|c| 100.0 * c[i]).collect();
            x.set("causes", &causes);
            x
        })
        .collect()
}

/// The spread of a list: `id`, `name`, `p10`, `p25`, `p50`, `p75`, `p90` in percent.
fn spread(v: &Voters, s: &State, r: &Range, at: i32) -> VarDictionary {
    let mut x = VarDictionary::new();
    x.set("id", list_id(r.camp));
    x.set("name", coupling::name(v, s, r.camp, at));
    for (k, q) in [
        ("p10", r.p10),
        ("p25", r.p25),
        ("p50", r.p50),
        ("p75", r.p75),
        ("p90", r.p90),
    ] {
        x.set(k, 100.0 * q);
    }
    x
}

fn election(v: &Voters, s: &State, h: &Held) -> VarDictionary {
    let mut d = VarDictionary::new();
    let (year, season) = when(h.at);
    d.set("area", &g(&v.areas[h.area].id));
    d.set("name", &g(&v.areas[h.area].name));
    d.set("year", i64::from(year));
    d.set("season", i64::from(season));
    d.set("lists", &lists(v, s, h));
    d.set("seats", i64::from(h.seats.iter().sum::<u32>()));
    d.set("water", h.water);
    d.set("out_of_office", h.out_of_office);
    d
}

/// Name of the head of government where the game still has the government of the record, else "".
fn chancellor(c: &Campaign, v: &Voters, s: &State) -> String {
    let st = c.state();
    let at = upstream_game::voters::date(coupling::at(st, st.season));
    let head = coupling::government(st, s).head;
    persons::holder(v, Office::Chancellor, at)
        .filter(|_| s.last_national().is_none() && v.government(0, at).head == head)
        .map_or_else(String::new, |p| p.name.clone())
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// What the player can choose at the start of a campaign in the spring of `year` where the voter model holds the elections, else empty.
    /// `parties` by seats: `id`, `name`, `long`, `share` (percent), `seats`, `governs`, `leader` (of the record, may be ""), `split`
    /// (chance that a split from it wins seats at its first election); `outside`: that chance for a party founded outside; `error`.
    #[func]
    fn party_choices(regions: GString, region: GString, year: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let root = regions.to_string();
        let root = Path::new(&root);
        let cfg = match Config::load(&root.join("common"), &root.join(region.to_string())) {
            Ok(c) if coupling::offered(&c) => c,
            Ok(_) => return d,
            Err(e) => {
                d.set("error", &g(&e));
                return d;
            }
        };
        let per = upstream_game::voters::PER;
        let (list, outside) = match coupling::standings(&cfg, year as i32 * per) {
            Ok(x) => x,
            Err(e) => {
                d.set("error", &g(&e));
                return d;
            }
        };
        let v = cfg.voters.as_ref().expect("offered");
        let at = upstream_game::voters::date(year as i32 * per);
        let parties: Array<VarDictionary> = list
            .iter()
            .map(|p| {
                let mut x = VarDictionary::new();
                let (short, long) = v.party_at(p.camp, at);
                x.set("id", list_id(p.camp));
                x.set("name", short);
                x.set("long", long);
                x.set("share", 100.0 * p.share);
                x.set("seats", i64::from(p.seats));
                x.set("governs", p.governs);
                x.set("leader", p.leader.as_deref().unwrap_or(""));
                x.set("split", p.split);
                x
            })
            .collect();
        d.set("parties", &parties);
        d.set("outside", outside);
        d
    }

    /// Why a choice of `party_choices` cannot stand ("" when it can): the name of a new party.
    #[func]
    fn party_refused(regions: GString, region: GString, party: GString, name: GString) -> GString {
        let root = regions.to_string();
        let root = Path::new(&root);
        let c = choice(&party.to_string(), &name.to_string());
        let Ok(cfg) = Config::load(&root.join("common"), &root.join(region.to_string())) else {
            return GString::new();
        };
        let refused = cfg.voters.as_ref().and_then(|v| c.check(v).err());
        refused.map_or_else(GString::new, |e| g(&e))
    }

    /// Proper names (parties, persons of the record, the player's party) that no translation changes, for `Language.add_names`.
    #[func]
    fn election_names(&self) -> PackedStringArray {
        let names = self.campaign.iter().flat_map(Campaign::election_names);
        names.map(|n| g(&n)).collect()
    }

    /// Elections of the campaign. `party`: `id`, `name` and `founded` (a sentence, "" for a party of the record) of the player's; `last`:
    /// the last national election of the campaign (empty before it) with `year`, `season`, `lists` (`id`, `name`, `share`, `before`,
    /// `expected` in percent, `seats`, `own`; the small lists have no name), `seats`, `water` (points that the water policy brought the
    /// player's party); `states`: the last election of each state, the same; `president`: `text` of the last election, `year` of the next,
    /// `name` (in office, "" when the game departed from the record), `rounds` (by candidate: `name` of the party, `first`, `second` percent
    /// or -1, `sitting`); `chancellor`: name of the record or "".
    #[func]
    fn elections(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((c, (v, s))) = self
            .campaign
            .as_ref()
            .and_then(|c| Some((c, c.elections()?)))
        else {
            return d;
        };
        let mut party = VarDictionary::new();
        party.set("id", list_id(s.party));
        party.set("name", coupling::name(v, s, s.party, c.quarter()));
        party.set("founded", &g(&c.founding_text()));
        d.set("party", &party);
        let last = s.last_national();
        d.set(
            "last",
            &last.map_or_else(VarDictionary::new, |h| election(v, s, h)),
        );
        let states: Array<VarDictionary> = (1..v.areas.len())
            .filter_map(|a| s.held.iter().rfind(|h| h.area == a))
            .map(|h| election(v, s, h))
            .collect();
        d.set("states", &states);
        let mut p = VarDictionary::new();
        if let Some(x) = &s.president {
            p.set("year", i64::from(when(x.next).0));
            let name = x.sitting.as_ref().and_then(|x| x.name.as_deref());
            p.set("name", name.unwrap_or(""));
        }
        let held = s.presidents.last();
        p.set(
            "text",
            &g(&held.map_or_else(String::new, |h| c.president_text(h))),
        );
        let rounds: Array<VarDictionary> = held
            .iter()
            .flat_map(|h| &h.entries)
            .map(|e| {
                let mut x = VarDictionary::new();
                let at = held.map_or(0, |h| h.at);
                x.set("name", coupling::name(v, s, e.camp, at));
                x.set("first", 100.0 * e.first);
                x.set("second", e.second.map_or(-1.0, |x| 100.0 * x));
                x.set("sitting", e.sitting);
                x
            })
            .collect();
        p.set("rounds", &rounds);
        d.set("president", &p);
        d.set("chancellor", &g(&chancellor(c, v, s)));
        d
    }

    /// The next national election: `year`, `season`, `lead` (chance that the player's party forms the government, 0 to 1) and `lists`
    /// with `id`, `name`, `p10`, `p25`, `p50`, `p75`, `p90` (percent). A spread of many draws, no poll. Changes nothing.
    #[func]
    fn election_outlook(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((c, (v, s))) = self
            .campaign
            .as_ref()
            .and_then(|c| Some((c, c.elections()?)))
        else {
            return d;
        };
        let Some(o) = coupling::outlook(c.config(), c.state()) else {
            return d;
        };
        let (year, season) = when(o.at);
        d.set("year", i64::from(year));
        d.set("season", i64::from(season));
        d.set("lead", o.lead);
        let lists: Array<VarDictionary> = o
            .lists
            .iter()
            .take(LISTS)
            .filter(|r| r.p90 > 0.0)
            .map(|r| spread(v, s, r, c.quarter()))
            .collect();
        d.set("lists", &lists);
        d
    }

    /// The elections of the states, one entry each: `id`, `name`, `year` and `season` of the last one (of the record before the first of
    /// the campaign), `next_year`, `next_season`, `head` (party that leads the state) and `lists` by votes with `id`, `name`, `share`
    /// (percent), `seats` (-1: not in the tables) and the spread of the next election `p10` to `p90`. Changes nothing.
    #[func]
    fn state_elections(&self) -> Array<VarDictionary> {
        let campaign = self.campaign.as_ref();
        let Some((c, (v, s))) = campaign.and_then(|c| Some((c, c.elections()?))) else {
            return Array::new();
        };
        let all = coupling::state_outlooks(c.config(), c.state());
        all.iter()
            .map(|o| {
                let mut d = VarDictionary::new();
                d.set("id", &g(&v.areas[o.area].id));
                d.set("name", &g(&v.areas[o.area].name));
                let ((year, season), (next_year, next_season)) = (when(o.last), when(o.next));
                d.set("year", i64::from(year));
                d.set("season", i64::from(season));
                d.set("next_year", i64::from(next_year));
                d.set("next_season", i64::from(next_season));
                d.set("head", coupling::name(v, s, o.head, c.quarter()));
                let mut order: Vec<usize> = (0..LISTS)
                    .filter(|i| o.result[*i] > 0.0 || o.lists[*i].p90 > 0.0)
                    .collect();
                order.sort_by(|a, b| o.result[*b].total_cmp(&o.result[*a]));
                let lists: Array<VarDictionary> = order
                    .into_iter()
                    .map(|i| {
                        let mut x = spread(v, s, &o.lists[i], c.quarter());
                        x.set("share", 100.0 * o.result[i]);
                        let seats = o.seats.as_ref().map_or(-1, |n| i64::from(n[i]));
                        x.set("seats", seats);
                        x
                    })
                    .collect();
                d.set("lists", &lists);
                d
            })
            .collect()
    }
}
