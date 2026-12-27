//! Elections of real parties in a campaign (`upstream_game::voters::coupling`): the start, the messages and the view for
//! `elections_api.rs`. Rule on persons: section 14 of `docs/modules/politics-voters.md`.

use upstream_game::politics::{PLAYER, PoliticsTables, text};
use upstream_game::voters::coupling::{self, OWN, Report, State};
use upstream_game::voters::model::CAMPS;
use upstream_game::voters::persons::{self, Part};
use upstream_game::voters::rules::Voters;
use upstream_game::voters::{PER, president};

use super::{Campaign, Message};

impl Campaign {
    /// Puts the elections of a new run on the voter model when the region has it switched on and the run has camps.
    pub(super) fn begin_elections(&mut self) -> Result<(), String> {
        if !self.state.politics.enabled || !coupling::offered(&self.cfg) {
            return Ok(());
        }
        let seed = self.state.rng;
        let choice = self.run.state.setup.party.clone();
        coupling::begin(&self.cfg, &mut self.state, seed, &choice)?;
        self.sync_party_names();
        Ok(())
    }

    /// The voter model with the state of the campaign; `None` when one draw decides the elections.
    pub fn elections(&self) -> Option<(&Voters, &State)> {
        Some((self.cfg.voters.as_ref()?, self.state.elections.as_deref()?))
    }

    /// Proper names in the texts of the elections, which no translation changes.
    pub fn election_names(&self) -> Vec<String> {
        let Some((v, s)) = self.elections() else {
            return Vec::new();
        };
        let parties = v.coupling.iter().flat_map(|t| &t.names);
        let persons = v.coupling.iter().flat_map(|t| &t.persons);
        parties
            .flat_map(|p| [p.short.clone(), p.name.clone()])
            .chain(persons.map(|p| p.name.clone()))
            .chain(v.areas.iter().skip(1).map(|a| a.name.clone()))
            .chain(s.presidents.iter().filter_map(|h| h.name.clone()))
            .chain(
                s.president
                    .iter()
                    .filter_map(|p| p.sitting.as_ref()?.name.clone()),
            )
            .chain(s.own.iter().map(|o| o.name.clone()))
            .collect()
    }

    /// The present quarter of the voter model.
    pub fn quarter(&self) -> i32 {
        coupling::at(&self.state, self.state.season)
    }

    /// Gives the parties in the texts the names of the present season. Call it whenever the season or the state changes.
    pub(crate) fn sync_party_names(&mut self) {
        let at = upstream_game::voters::date(self.quarter());
        if self.state.elections.is_none() {
            return;
        }
        if let (Some(t), Some(v)) = (self.cfg.politics.as_mut(), &self.cfg.voters) {
            for (camp, id) in CAMPS.iter().enumerate() {
                if let Some(p) = t.parties.iter_mut().find(|p| p.id == *id) {
                    let (short, long) = v.party_at(camp, at);
                    p.name = short.into();
                    p.about = long.into();
                }
            }
        }
    }

    /// Names of camps or parties at a past season of the campaign.
    pub(super) fn camps_at(&self, t: &PoliticsTables, ids: &[String], season: u32) -> String {
        let Some((v, s)) = self.elections() else {
            return text::camps(t, ids);
        };
        let at = coupling::at(&self.state, season);
        let known = |id: &String| CAMPS.iter().position(|c| c == id);
        text::list(
            t,
            &ids.iter()
                .map(|id| match known(id) {
                    Some(camp) => coupling::name(v, s, camp, at).to_string(),
                    None => text::camp(t, id),
                })
                .collect::<Vec<_>>(),
        )
    }

    /// Name of a camp or party in the window Politics; the player's own with its real name.
    pub(super) fn party_name(&self, t: &PoliticsTables, id: &str) -> String {
        match self.elections() {
            Some((v, s)) if id == PLAYER => {
                format!(
                    "{} (your party)",
                    coupling::name(v, s, s.party, self.quarter())
                )
            }
            _ => text::camp(t, id),
        }
    }

    pub(super) fn about_party(&self, t: &PoliticsTables, id: &str) -> String {
        let own = self.elections().filter(|_| id == PLAYER);
        let id = own.map_or(Some(id), |(_, s)| s.party_id());
        id.and_then(|id| t.camp(id))
            .map_or_else(String::new, |c| c.about.clone())
    }

    /// Who won an election of the President: the name where the result continues the record, else the party.
    pub fn president_text(&self, h: &president::Held) -> String {
        let Some((v, s)) = self.elections() else {
            return String::new();
        };
        let w = &h.entries[0];
        let party = coupling::name(v, s, w.camp, h.at);
        let percent = 100.0 * w.second.unwrap_or(w.first);
        let round = if w.second.is_some() {
            "second"
        } else {
            "first"
        };
        match (&h.name, w.sitting, party) {
            (Some(name), _, _) => format!(
                "Election of the Federal President: {name} wins the {round} round with {percent:.1} percent."
            ),
            (None, true, _) => format!(
                "Election of the Federal President: the President in office wins the {round} round with {percent:.1} percent."
            ),
            (None, false, "") => format!(
                "Election of the Federal President: an independent candidate wins the {round} round with {percent:.1} percent."
            ),
            (None, false, _) => format!(
                "Election of the Federal President: the candidate of {party} wins the {round} round with {percent:.1} percent."
            ),
        }
    }

    /// Messages of the elections of a season.
    pub(super) fn election_messages(&self, r: Option<&Report>) -> Vec<Message> {
        let (Some(r), Some((v, s))) = (r, self.elections()) else {
            return Vec::new();
        };
        let mut out: Vec<String> = Vec::new();
        for h in &r.held {
            let first = coupling::by_size(&h.result, &h.seats)[0];
            let party = coupling::name(v, s, first, h.at);
            let (percent, seats) = (100.0 * h.result[first], h.seats[first]);
            let all: u32 = h.seats.iter().sum();
            out.push(if h.area == 0 {
                format!(
                    "National Council election: {party} is the largest party with {percent:.1} percent and {seats} of {all} seats."
                )
            } else {
                let area = &v.areas[h.area].name;
                format!(
                    "State election in {area}: {party} is the largest party with {percent:.1} percent."
                )
            });
        }
        out.extend(r.president.as_ref().map(|h| self.president_text(h)));
        out.into_iter()
            .map(|text| Message {
                kind: "politics".into(),
                text,
            })
            .collect()
    }

    /// The sentence on the founding of the player's party, an invented event; empty for a party of the record.
    pub fn founding_text(&self) -> String {
        let Some((v, s)) = self.elections() else {
            return String::new();
        };
        let Some(own) = &s.own else {
            return String::new();
        };
        let list = ("list", Part::Party(&own.name));
        match own.origin {
            Some(from) => {
                let first = self.state.politics.history.first();
                let count = ("count", Part::Count(first.map_or(0, |h| h.own_seats)));
                let start = first.map_or(0, |h| h.from);
                let start = coupling::at(&self.state, start);
                let party = ("party", Part::Party(coupling::name(v, s, from, start)));
                persons::invented("split", &[count, party, list])
            }
            None => persons::invented("founded", &[list]),
        }
    }
}

/// Year and season index (0 spring) of a quarter of the model.
pub fn when(quarter: i32) -> (i32, i32) {
    (quarter.div_euclid(PER), quarter.rem_euclid(PER))
}

/// Id of a list for the front end; `own` for a new party.
pub fn list_id(list: usize) -> &'static str {
    if list == OWN {
        "own"
    } else {
        upstream_game::voters::model::CAMPS[list]
    }
}
