//! Voter model of the front end (`upstream_game::voters`, `docs/modules/politics-voters.md`): support, elections, seats, the parts of a
//! move and the fan. Everything is empty when the game does not run it. The model is a shadow and it failed its test against the
//! record, so the interface has to say that its support is no poll and that the last result is a better guess.

use godot::prelude::*;

use upstream_game::state::{CountryState, SEASONS_PER_YEAR};
use upstream_game::voters::model::{CAMPS, Effects, Shares};
use upstream_game::voters::rules::Voters;
use upstream_game::voters::{self, Held, Report, State};

use crate::actions_api::UpstreamActions;

/// Names of the causes, in the order of `Cause`.
const CAUSES: [&str; voters::model::CAUSES] = [
    "incumbency",
    "economy",
    "issues",
    "tide",
    "nation",
    "return",
    "chance",
];

fn percent(x: &[f64]) -> PackedFloat64Array {
    PackedFloat64Array::from(x.iter().map(|v| 100.0 * v).collect::<Vec<_>>().as_slice())
}

/// Points by camp for each cause.
fn parts(x: &Effects) -> VarDictionary {
    let mut d = VarDictionary::new();
    for (name, row) in CAUSES.iter().zip(x) {
        d.set(*name, &percent(row));
    }
    d
}

fn election(v: &Voters, h: &Held) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("area", &GString::from(&v.areas[h.area].id));
    d.set("recorded", h.recorded);
    d.set("before", &percent(&h.before));
    d.set("result", &percent(&h.result));
    d.set("parts", &parts(&h.parts));
    d.set("turnout", 100.0 * h.turnout);
    let seats: Vec<i32> = h.seats.iter().map(|s| *s as i32).collect();
    d.set("seats", &PackedInt32Array::from(seats.as_slice()));
    d
}

/// The support in the municipalities of each size.
fn groups(v: &Voters, area: usize, support: &Shares) -> VarDictionary {
    let mut d = VarDictionary::new();
    for (size, p) in v.by_group(area, support) {
        d.set(size, &percent(&p));
    }
    d
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Whether the game runs the voter model.
    #[func]
    fn voters_on(&self) -> bool {
        let c = self.campaign.as_ref();
        c.is_some_and(|c| voters::active(c.config()).is_some())
    }

    /// The last season. `camps`: `id`, `short` and `name` of the real party (empty for the small lists), in the order of all arrays by
    /// camp. `areas` (the nation `AT` first): `id`, `name`, `support` (percent, a value of the model and no poll), `parts` (points by
    /// cause since the last election), `last` and `next` (time of the elections, year plus quarter / 4), `turnout` (last), and `groups`
    /// by size of the municipality (states only). `held`: elections of the season with `area`, `recorded`, `before`, `result`, `parts`,
    /// `turnout`, `seats`.
    #[func]
    fn voters_season(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((v, _, s, r)) = self.voter_model() else {
            return d;
        };
        let camps: Array<VarDictionary> = (0..CAMPS.len())
            .map(|i| {
                let mut x = VarDictionary::new();
                x.set("id", CAMPS[i]);
                let party = v.party(i);
                x.set("short", party.map_or("", |p| p.short.as_str()));
                x.set("name", party.map_or("", |p| p.name.as_str()));
                x
            })
            .collect();
        d.set("camps", &camps);
        let time = |q: i32| f64::from(q) / f64::from(SEASONS_PER_YEAR);
        let areas: Array<VarDictionary> = r
            .support
            .iter()
            .map(|a| {
                let (area, t) = (&v.areas[a.area], &s.tracks[a.area]);
                let mut x = VarDictionary::new();
                x.set("id", &GString::from(&area.id));
                x.set("name", &GString::from(&area.name));
                x.set("support", &percent(&a.shares));
                x.set("parts", &parts(&a.parts));
                x.set("last", time(t.last));
                x.set("next", time(t.next));
                x.set("turnout", 100.0 * t.turnout);
                x.set("groups", &groups(v, a.area, &a.shares));
                x
            })
            .collect();
        d.set("areas", &areas);
        let held: Array<VarDictionary> = r.held.iter().map(|h| election(v, h)).collect();
        d.set("held", &held);
        d
    }

    /// The range at the next regular election of an area (`AT`, `AT-1`, ...): arrays by camp `p10`, `p25`, `p50`, `p75`, `p90` in
    /// percent, and `time` of the election. A spread, not a forecast; it changes nothing of the campaign.
    #[func]
    fn voters_fan(&self, area: GString) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((v, st, s, _)) = self.voter_model() else {
            return d;
        };
        let Some(k) = v.areas.iter().position(|a| a.id == area.to_string()) else {
            return d;
        };
        let per = SEASONS_PER_YEAR as i32;
        let fan = v.fan(s, k, st.start_year * per + st.season as i32);
        d.set("time", f64::from(s.tracks[k].next) / f64::from(per));
        let column = |f: fn(&voters::Range) -> f64| percent(&fan.iter().map(f).collect::<Vec<_>>());
        d.set("p10", &column(|r| r.p10));
        d.set("p25", &column(|r| r.p25));
        d.set("p50", &column(|r| r.p50));
        d.set("p75", &column(|r| r.p75));
        d.set("p90", &column(|r| r.p90));
        d
    }
}

impl UpstreamActions {
    fn voter_model(&self) -> Option<(&Voters, &CountryState, &State, &Report)> {
        let c = self.campaign.as_ref()?;
        let v = voters::active(c.config())?;
        let r = c.last()?.turn.voters.as_ref()?;
        Some((v, c.state(), c.state().voters.as_deref()?, r))
    }
}
