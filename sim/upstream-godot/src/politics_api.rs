//! The window Politics of the front end (`frontend/scripts/politics.gd`): camps, government,
//! programme, coalition. Data and orders from `actions::politics`; rules in
//! `upstream_game::politics`.

use godot::prelude::*;
use upstream_game::{
    politics::{PoliticsAction, PromiseState, Role, office::Vote},
    state::CountryState,
};

use crate::{
    actions::{
        Campaign,
        government::OfficeView,
        politics::{BillView, Line, Means, OfferView, PromiseView},
    },
    actions_api::UpstreamActions,
};

fn g(s: &str) -> GString {
    GString::from(s)
}

/// Role of the player for the front end; empty with simple elections.
pub(crate) fn role_id(st: &CountryState) -> &'static str {
    if !st.politics.enabled {
        return "";
    }
    match st.politics.role {
        Role::Alone => "alone",
        Role::Coalition => "coalition",
        Role::Minority => "minority",
        Role::Junior => "junior",
        Role::Opposition => "opposition",
    }
}

/// `camps` (`name`, `points`, `governs`), `breaks`, `keeps`, `bill` of a law change, for the law
/// window. Nothing with simple elections.
pub(crate) fn law_hints(
    d: &mut VarDictionary,
    c: &Campaign,
    id: &str,
    level: f64,
    choice: Option<&str>,
) {
    let Some(p) = c.law_politics(id, level, choice) else {
        return;
    };
    let camps: VarArray = p
        .camps
        .iter()
        .map(|(name, points, governs)| {
            let mut e = VarDictionary::new();
            e.set("name", &g(name));
            e.set("points", *points);
            e.set("governs", *governs);
            e.to_variant()
        })
        .collect();
    d.set("camps", &camps);
    d.set("breaks", &g(&p.breaks));
    d.set("keeps", &g(&p.keeps));
    d.set("bill", &g(&p.bill));
}

/// `own_votes`, `petition` and `blocks` (`name`, `seats`, `chance`, `governs`, `veto`) of a proposal in a parliament of real parties.
pub(crate) fn vote(d: &mut VarDictionary, c: &Campaign, v: &Vote) {
    let blocks: VarArray = c
        .block_views(v)
        .iter()
        .map(|b| {
            let mut e = VarDictionary::new();
            e.set("name", &g(&b.name));
            e.set("seats", i64::from(b.seats));
            e.set("chance", b.chance);
            e.set("governs", b.governs);
            e.set("veto", &g(&b.veto));
            e.to_variant()
        })
        .collect();
    d.set("blocks", &blocks);
    d.set("own_votes", i64::from(v.own));
    d.set("petition", v.petition);
}

fn office(o: &OfficeView) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("player", o.player);
    d.set("holder", &g(&o.holder));
    d.set("since", &g(&o.since));
    d.set("handover", &g(&o.handover));
    d.set("when", &g(&o.when));
    d.set("own_seasons", i64::from(o.seasons.0));
    d.set("seasons", i64::from(o.seasons.1));
    let works: VarArray = o
        .works
        .iter()
        .map(|w| {
            let mut e = VarDictionary::new();
            e.set("name", &g(&w.name));
            e.set("count", i64::from(w.count));
            e.set("meur", w.meur);
            e.set("reason", &g(&w.reason));
            e.to_variant()
        })
        .collect();
    d.set("works", &works);
    let mut e = VarDictionary::new();
    e.set("capital", o.campaign.capital);
    e.set("now", o.campaign.now);
    e.set("after", o.campaign.after);
    e.set("votes", o.campaign.votes);
    e.set("planned", o.campaign.planned);
    e.set("refused", &g(&o.campaign.refused));
    d.set("campaign", &e);
    d.set("with_offer", o.with_offer);
    d
}

fn lines(v: &[Line]) -> VarArray {
    v.iter()
        .map(|l| {
            let mut e = VarDictionary::new();
            e.set("when", &g(&l.when));
            e.set("text", &g(&l.text));
            e.to_variant()
        })
        .collect()
}

/// `governments` and `fallen` (lines of `when` and `text`) for the debrief.
pub(crate) fn history(d: &mut VarDictionary, c: &Campaign) {
    let view = c.politics_view();
    let (governments, fallen) = view.map_or_else(Default::default, |v| (v.governments, v.fallen));
    d.set("governments", &lines(&governments));
    d.set("fallen", &lines(&fallen));
}

fn means(m: &Means) -> VarDictionary {
    let mut e = VarDictionary::new();
    e.set("id", &g(&m.id));
    e.set("text", &g(&m.text));
    e.set("loss", m.loss);
    e.set("capital", m.capital);
    e.set("chance", m.chance);
    e.set("planned", m.planned);
    e.set("done", m.done);
    e
}

fn means_list(v: &[Means]) -> VarArray {
    v.iter().map(|m| means(m).to_variant()).collect()
}

fn bill(b: &BillView) -> VarDictionary {
    let mut e = VarDictionary::new();
    e.set("id", i64::from(b.id));
    e.set("law", &g(&b.law));
    e.set("text", &g(&b.text));
    e.set("when", &g(&b.when));
    e.set("seasons", i64::from(b.seasons));
    e.set("reason", &g(&b.reason));
    e.set("chance", b.chance);
    e.set("yours", b.yours);
    e.set("agreed", b.agreed);
    e.set("refused", b.refused);
    e.set(
        "counter",
        &b.counter.as_ref().map_or_else(VarDictionary::new, means),
    );
    e.set("campaigns", &means_list(&b.campaigns));
    e.set("compromises", &means_list(&b.compromises));
    let camps: VarArray = b
        .camps
        .iter()
        .map(|(name, points)| {
            let mut c = VarDictionary::new();
            c.set("name", &g(name));
            c.set("points", *points);
            c.to_variant()
        })
        .collect();
    e.set("camps", &camps);
    e
}

fn promises(v: &[PromiseView]) -> VarArray {
    v.iter()
        .map(|p| {
            let mut e = VarDictionary::new();
            e.set("text", &g(&p.text));
            e.set("law", &g(&p.law));
            e.set("veto", p.veto);
            e.set(
                "state",
                match p.state {
                    PromiseState::Open => "open",
                    PromiseState::Kept => "kept",
                    PromiseState::Broken => "broken",
                },
            );
            e.set("when", &g(&p.when));
            e.set("seasons", i64::from(p.seasons));
            e.set("capital", p.capital);
            e.to_variant()
        })
        .collect()
}

fn offer(o: &OfferView) -> VarDictionary {
    let mut e = VarDictionary::new();
    e.set("camp", &g(&o.camp));
    e.set("name", &g(&o.name));
    e.set("junior", o.junior);
    e.set("seats", i64::from(o.seats));
    e.set("promises", &promises(&o.promises));
    e.set("planned", o.planned);
    e
}

fn text(d: &VarDictionary, key: &str) -> String {
    d.get(key)
        .and_then(|v| v.try_to::<GString>().ok())
        .map_or_else(String::new, |s| s.to_string())
}

/// The order `kind` of the window: `accept` (`camp`), `counter` (`bill`), `campaign` (`bill`,
/// `group`), `compromise` (`bill` to drop, `support`), `election` (the campaign of the own party).
fn order(d: &VarDictionary) -> Result<PoliticsAction, String> {
    let id = |key: &str| {
        d.get(key)
            .and_then(|v| v.try_to::<i64>().ok())
            .and_then(|v| u32::try_from(v).ok())
            .ok_or_else(|| format!("order without {key}"))
    };
    Ok(match text(d, "kind").as_str() {
        "accept" => PoliticsAction::Accept {
            camp: text(d, "camp"),
        },
        "counter" => PoliticsAction::Counter { bill: id("bill")? },
        "campaign" => PoliticsAction::Campaign {
            bill: id("bill")?,
            group: text(d, "group"),
        },
        "compromise" => PoliticsAction::Compromise {
            drop: id("bill")?,
            support: id("support")?,
        },
        "election" => PoliticsAction::ElectionCampaign,
        other => return Err(format!("unknown order {other}")),
    })
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// The window Politics: `role` (`alone`, `coalition`, `minority`, `junior`, `opposition`),
    /// `camps` (`id`, `name`, `about`, `seats`, `governs`; the government first), `seats`,
    /// `majority`, `government` (a sentence), `bills` (`id`, `law`, `text`, `when`, `seasons`,
    /// `reason`, `chance` with the open orders, `yours`, `agreed`, `refused`, `counter`,
    /// `campaigns`, `compromises`, each with `id`, `text`, `loss`, `capital`, `chance`, `planned`,
    /// `done`; `camps` with `name` and `points`), `offers` (`camp`, `name`, `junior`, `seats`,
    /// `promises`, `planned`), `promises` (`text`, `law`, `veto`, `state`, `when`, `seasons`,
    /// `capital`), `governments` and `fallen` (`when`, `text`). With real parties also `office`: `player` (runs the water
    /// administration), `holder`, `since`, `handover`, `own_seasons`, `seasons`, `works` of the government at `when` (`name`, `count`, `meur`,
    /// `reason`), `campaign` (`capital`, `now`, `after`, `votes`, `planned`, `refused`), `with_offer` (an offer to join
    /// the government comes with the water portfolio). Empty with simple elections.
    #[func]
    fn politics(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((c, v)) = self
            .campaign
            .as_ref()
            .and_then(|c| Some((c, c.politics_view()?)))
        else {
            return d;
        };
        d.set("role", role_id(c.state()));
        let camps: VarArray = v
            .camps
            .iter()
            .map(|x| {
                let mut e = VarDictionary::new();
                e.set("id", &g(&x.id));
                e.set("name", &g(&x.name));
                e.set("about", &g(&x.about));
                e.set("seats", i64::from(x.seats));
                e.set("governs", x.governs);
                e.to_variant()
            })
            .collect();
        d.set("camps", &camps);
        d.set("seats", i64::from(v.seats));
        d.set("majority", i64::from(v.majority));
        d.set("government", &g(&v.government));
        let bills: VarArray = v.bills.iter().map(|b| bill(b).to_variant()).collect();
        d.set("bills", &bills);
        let offers: VarArray = v.offers.iter().map(|o| offer(o).to_variant()).collect();
        d.set("offers", &offers);
        d.set("promises", &promises(&v.promises));
        d.set("governments", &lines(&v.governments));
        d.set("fallen", &lines(&v.fallen));
        d.set(
            "next_election_year",
            i64::from(c.next_election_year().unwrap_or(0)),
        );
        d.set("capital", c.state().political_capital);
        if let Some(o) = c.office_view() {
            d.set("office", &office(&o));
        }
        d
    }

    /// Queues an order of the window Politics: `kind` `accept` with `camp`, `counter` with
    /// `bill`, `campaign` with `bill` and `group`, `compromise` with `bill` (given up) and
    /// `support`. Returns "" or why it is not possible.
    #[func]
    fn plan_politics(&mut self, d: VarDictionary) -> GString {
        let Some(c) = self.campaign.as_mut() else {
            return g("not loaded");
        };
        match order(&d).and_then(|a| c.plan_politics(a)) {
            Ok(()) => GString::new(),
            Err(e) => g(&e),
        }
    }

    /// Takes such an order back.
    #[func]
    fn unplan_politics(&mut self, d: VarDictionary) -> bool {
        let Ok(a) = order(&d) else {
            return false;
        };
        self.campaign
            .as_mut()
            .is_some_and(|c| c.unplan_politics(&a))
    }
}
