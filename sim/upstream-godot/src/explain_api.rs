//! Explanations of the front end (`frontend/scripts/explain.gd`, `water_balance.gd`, `advisors.gd`):
//! the pages of the chain of causes, the water balance and the advisors. Data and texts from
//! [`crate::explain`]; a place in a text stands as `<u12>` and gets its name in the front end.

use godot::prelude::*;

use crate::{
    actions_api::UpstreamActions,
    explain::{
        Ctx, Words, advisors,
        balance::{self, Picture, Scope},
        causes::{self, Need, Page},
        fog::Source,
    },
};

fn g(s: &str) -> GString {
    GString::from(s)
}

fn units(v: &[usize]) -> PackedInt32Array {
    v.iter().map(|u| *u as i32).collect()
}

fn source(d: &mut VarDictionary, s: Source) {
    d.set("source", &g(&Words::table().text(s.key(), &[])));
    d.set("known", s.known());
    d.set("measured", s == Source::Measured);
}

fn needs(v: &[Need]) -> VarArray {
    v.iter()
        .map(|n| {
            let mut e = VarDictionary::new();
            e.set("text", &g(&n.text));
            e.set("open", &g(&n.open));
            e.to_variant()
        })
        .collect()
}

fn page_dict(p: &Page) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("id", &g(&p.id));
    d.set("kicker", &g(&p.kicker));
    d.set("title", &g(&p.title));
    d.set("text", &g(&p.text));
    d.set("rest", &g(&p.rest));
    d.set("units", &units(&p.units));
    let figures: VarArray = p
        .figures
        .iter()
        .map(|f| {
            let mut e = VarDictionary::new();
            e.set("label", &g(&f.label));
            e.set("value", &g(&f.value));
            source(&mut e, f.source);
            e.to_variant()
        })
        .collect();
    d.set("figures", &figures);
    let links: VarArray = p
        .links
        .iter()
        .map(|l| {
            let mut e = VarDictionary::new();
            e.set("id", &g(&l.id));
            e.set("text", &g(&l.text));
            e.set("value", &g(&l.value));
            // NaN: a condition without a share.
            e.set("share", l.share.unwrap_or(f64::NAN));
            source(&mut e, l.source);
            e.set("units", &units(&l.units));
            e.set("open", &g(&l.open));
            e.to_variant()
        })
        .collect();
    d.set("links", &links);
    let evidence: VarArray = p
        .evidence
        .iter()
        .map(|(label, value)| {
            let mut e = VarDictionary::new();
            e.set("label", &g(label));
            e.set("value", &g(value));
            e.to_variant()
        })
        .collect();
    d.set("evidence", &evidence);
    d.set("needs", &needs(&p.needs));
    d.set("act", &needs(&p.act));
    d
}

fn picture_dict(p: &Picture) -> VarDictionary {
    let mut d = VarDictionary::new();
    let nodes: VarArray = p
        .nodes
        .iter()
        .map(|n| {
            let mut e = VarDictionary::new();
            e.set("id", &g(&n.id));
            e.set("label", &g(&n.label));
            e.set("column", i64::from(n.column));
            e.to_variant()
        })
        .collect();
    d.set("nodes", &nodes);
    let streams: VarArray = p
        .streams
        .iter()
        .map(|s| {
            let mut e = VarDictionary::new();
            e.set("from", &g(&s.from));
            e.set("to", &g(&s.to));
            e.set("m3", s.m3);
            // NaN: no long-term mean.
            e.set("usual_m3", s.usual_m3.unwrap_or(f64::NAN));
            source(&mut e, s.source);
            e.to_variant()
        })
        .collect();
    d.set("streams", &streams);
    d
}

fn advice_list(v: &[advisors::Advice]) -> VarArray {
    v.iter()
        .map(|a| {
            let mut e = VarDictionary::new();
            e.set("rule", &g(&a.rule));
            e.set("who", &g(&a.who));
            e.set("name", &g(&a.name));
            e.set("topic", &g(&a.topic));
            e.set("text", &g(&a.text));
            e.set("units", &units(&a.units));
            e.set("open", &g(&a.open));
            e.to_variant()
        })
        .collect()
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Page `id` of the chain of causes of the last season (`explain/causes.rs` lists the ids):
    /// `id`, `kicker`, `title`, `text`, `rest` (what remains unexplained, or ""), `units` (map
    /// focus), `figures` (`label`, `value`, `source`, `known`, `measured`), `links` (the same with
    /// `id` of the page behind it or "", `text`, `share` of the whole or NaN, `units`, `open`),
    /// `needs` and `act` (`text`, `open`). Empty when there is nothing to explain.
    #[func]
    fn explain_cause(&self, id: GString) -> VarDictionary {
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return VarDictionary::new();
        };
        let sim = sim.bind();
        sim.game
            .as_ref()
            .and_then(|game| Ctx::new(c, game))
            .and_then(|ctx| causes::cause(&ctx, &id.to_string()))
            .map_or_else(VarDictionary::new, |p| page_dict(&p))
    }

    /// The questions of the last season that have an answer: `id` and `title` of their pages.
    #[func]
    fn explain_roots(&self) -> VarArray {
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return VarArray::new();
        };
        let sim = sim.bind();
        let Some(ctx) = sim.game.as_ref().and_then(|game| Ctx::new(c, game)) else {
            return VarArray::new();
        };
        causes::roots(&ctx)
            .iter()
            .map(|p| {
                let mut e = VarDictionary::new();
                e.set("id", &g(&p.id));
                e.set("kicker", &g(&p.kicker));
                e.set("title", &g(&p.title));
                e.to_variant()
            })
            .collect()
    }

    /// Water balance of the last season (`year` false) or of the last four: `title`, `text`,
    /// `area_km2`, `days`, `seasons`, `complete` (every term known), `water` and `uses` (pictures:
    /// `nodes` with `id`, `label`, `column`, and `streams` with `from`, `to`, `m3`, `usual_m3` or
    /// NaN, `source`, `known`, `measured`), `residual_m3`, `closed`, `missing`, `needs`, `units`.
    /// `scope` is `country`, `above:<unit>` or `unit:<unit>`. Empty before the first season.
    #[func]
    fn explain_balance(&self, scope: GString, year: bool) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return d;
        };
        let sim = sim.bind();
        let text = scope.to_string();
        let scope = match text.split_once(':') {
            None => Some(Scope::Country),
            Some((kind, u)) => u.parse().ok().and_then(|u| match kind {
                "above" => Some(Scope::Above(u)),
                "unit" => Some(Scope::Unit(u)),
                _ => None,
            }),
        };
        let found = scope
            .zip(sim.game.as_ref())
            .and_then(|(s, game)| balance::diagram(c, game, s, year));
        let Some(b) = found else {
            return d;
        };
        d.set("title", &g(&b.title));
        d.set("text", &g(&b.text));
        d.set("area_km2", b.area_km2);
        d.set("days", b.days as i64);
        d.set("seasons", b.seasons as i64);
        d.set("complete", b.complete);
        d.set("water", &picture_dict(&b.water));
        d.set("uses", &picture_dict(&b.uses));
        d.set("residual_m3", b.residual_m3);
        d.set("closed", b.closed);
        d.set("missing", &g(&b.missing));
        d.set("needs", &needs(&b.needs));
        d.set("units", &units(&b.units));
        d
    }

    /// What the advisors said about the last season without being asked (none to two): `rule`,
    /// `who`, `name`, `topic`, `text`, `units`, `open`.
    #[func]
    fn advisors_said(&self) -> VarArray {
        self.campaign
            .as_ref()
            .map_or_else(VarArray::new, |c| advice_list(&c.explain.advisors.said))
    }

    /// What all advisors think now, one entry each (`rule` "": nothing to say).
    #[func]
    fn advisors_council(&self) -> VarArray {
        let (Some(c), Some(sim)) = (self.campaign.as_ref(), self.sim.as_ref()) else {
            return VarArray::new();
        };
        let sim = sim.bind();
        sim.game.as_ref().map_or_else(VarArray::new, |game| {
            advice_list(&advisors::council(c, game))
        })
    }

    /// Whether the advisors speak without being asked.
    #[func]
    fn advisors_enabled(&self) -> bool {
        self.campaign
            .as_ref()
            .is_none_or(|c| c.explain.advisors.enabled)
    }

    #[func]
    fn set_advisors_enabled(&mut self, on: bool) {
        if let Some(c) = self.campaign.as_mut() {
            c.explain.advisors.enabled = on;
            if !on {
                c.explain.advisors.said.clear();
            }
        }
    }
}
