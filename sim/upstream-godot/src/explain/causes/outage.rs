//! Pages of the large outages of electricity: what set one off, why load stayed without supply, where it
//! came back from, who bore the damage and what happened to the water. All numbers come from the reports the
//! season left (`upstream_game::outage::report`); the shares of an event page add up to its missing energy.

use upstream_game::outage::Tables;
use upstream_game::outage::report::{EventReport, PlantOutcome, Trigger};
use upstream_game::outage::restore::{LIMITS, Limit, Origin};
use upstream_game::outage::trigger::{Cause, WeatherOutage};
use upstream_game::outage::weather::{FLOOD, STORM, WET_SNOW};

use super::super::{Ctx, percent};
use super::{Builder, Figure, Link, MOST, Page};
use crate::explain::fog::Source;
use crate::outages::Outages;

/// The page `id` (`outage`, `outage:n`, `outage_where:n`, `outage_who:n`, `outage_water:n`,
/// `outage_start:n`; `n` counts the outages of the season).
pub(super) fn page(ctx: &Ctx, id: &str) -> Option<Page> {
    let outages = ctx.campaign.outages()?;
    let events = &ctx.outcome.turn.outages;
    let b = Outage {
        b: Builder { ctx, id },
        outages,
        tables: &outages.model.tables,
    };
    let Some((kind, n)) = id.split_once(':') else {
        return (id == "outage" && !events.is_empty()).then(|| b.season(events));
    };
    let e = events.get(n.parse::<usize>().ok()?)?;
    match kind {
        "outage" => Some(b.event(e, n)),
        "outage_where" => Some(b.places(e)),
        "outage_who" => Some(b.damage(e)),
        "outage_water" => b.water(e),
        "outage_start" => b.start(e),
        _ => None,
    }
}

struct Outage<'a, 'b> {
    b: Builder<'a, 'b>,
    outages: &'a Outages,
    tables: &'a Tables,
}

fn limit_key(l: Limit) -> &'static str {
    match l {
        Limit::Damage => "limit.damage",
        Limit::Preparation => "limit.preparation",
        Limit::NoVoltage => "limit.no_voltage",
        Limit::PickUp => "limit.pick_up",
        Limit::Island => "limit.island",
        Limit::Supply => "limit.supply",
    }
}

impl Outage<'_, '_> {
    fn text(&self, key: &str, values: &[(&str, &str)]) -> String {
        self.b.ctx.text(key, values)
    }

    fn energy(&self, mwh: f64) -> String {
        if mwh >= 1000.0 {
            self.text("outage.gwh", &[("n", &format!("{:.1}", mwh / 1000.0))])
        } else {
            self.text("outage.mwh", &[("n", &format!("{mwh:.0}"))])
        }
    }

    fn hours(&self, h: usize) -> String {
        self.text("outage.hours", &[("n", &h.to_string())])
    }

    fn state(&self, s: usize) -> &str {
        self.tables.states.get(s).map_or("", |s| &s.name)
    }

    fn plant(&self, id: &str) -> String {
        let plant = self.tables.plants.iter().find(|p| p.id == id);
        plant.map_or(id.to_string(), |p| p.name.clone())
    }

    /// Units of the given states, for the map.
    fn units(&self, states: impl Fn(usize) -> bool) -> Vec<usize> {
        let units = self.outages.states();
        units.filter(|(_, s)| states(*s)).map(|(u, _)| u).collect()
    }

    fn event_units(&self, e: &EventReport) -> Vec<usize> {
        self.units(|s| e.states.iter().any(|x| x.state == s))
    }

    fn title(&self, e: &EventReport) -> String {
        match &e.trigger {
            Trigger::Weather(w) => {
                let key = match w.kind.as_str() {
                    STORM => "outage.storm",
                    WET_SNOW => "outage.wet_snow",
                    FLOOD => "outage.flood",
                    _ => "outage.weather",
                };
                self.text(key, &[("place", self.state(w.state))])
            }
            Trigger::Collapse(c) => {
                let n = c.dark.iter().filter(|d| **d).count();
                self.text("outage.collapse", &[("n", &n.to_string())])
            }
        }
    }

    fn weather(&self, w: &WeatherOutage) -> String {
        match w.kind.as_str() {
            STORM => {
                let n = format!("{:.0}", 100.0 * (w.measure - 1.0));
                self.text("outage.storm_text", &[("n", &n)])
            }
            WET_SNOW => {
                let n = format!("{:.0}", w.measure);
                self.text("outage.wet_snow_text", &[("n", &n)])
            }
            FLOOD => {
                let most = self
                    .b
                    .ctx
                    .campaign
                    .config()
                    .rules
                    .flood
                    .max_shown_return_years;
                let years = if w.measure <= most {
                    self.text("years", &[("n", &format!("{:.0}", w.measure))])
                } else {
                    self.text("years_beyond", &[("n", &format!("{most:.0}"))])
                };
                self.text("outage.flood_text", &[("years", &years)])
            }
            _ => self.text("outage.weather_text", &[]),
        }
    }

    /// What set the outage off, in words.
    fn why(&self, e: &EventReport) -> String {
        let c = match &e.trigger {
            Trigger::Weather(w) => return self.weather(w),
            Trigger::Collapse(c) => c,
        };
        let place = self.state(c.first);
        let mut text = match &c.cause {
            Cause::External => self.text("outage.external", &[("place", place)]),
            Cause::ImportLimit { hours } => self.text(
                "outage.import_limit",
                &[("n", &hours.to_string()), ("place", place)],
            ),
            Cause::Shortage { hours } => self.text(
                "outage.shortage",
                &[("n", &hours.to_string()), ("place", place)],
            ),
            Cause::Weather(w) => format!(
                "{} {}",
                self.text("outage.grew", &[("place", place)]),
                self.weather(w)
            ),
        };
        if !c.neighbours_dark.is_empty() {
            let names = c.neighbours_dark.join(", ");
            text.push(' ');
            text += &self.text("outage.dark_abroad", &[("names", &names)]);
        }
        text
    }

    fn link(&self, text: String, value: String, share: Option<f64>, units: Vec<usize>) -> Link {
        Link {
            id: String::new(),
            text,
            value,
            share,
            source: Source::Books,
            units,
            open: String::new(),
        }
    }

    fn season(&self, events: &[EventReport]) -> Page {
        let total: f64 = events.iter().map(|e| e.unserved_mwh).sum();
        let damage: f64 = events.iter().map(|e| e.cost_meur).sum();
        let mut page = self.b.page(
            "outage",
            &[
                ("n", &events.len().to_string()),
                ("energy", &self.energy(total)),
                ("damage", &format!("{damage:.0}")),
            ],
            self.units(|s| events.iter().any(|e| e.states.iter().any(|x| x.state == s))),
        );
        let mut order: Vec<usize> = (0..events.len()).collect();
        order.sort_by(|a, b| events[*b].unserved_mwh.total_cmp(&events[*a].unserved_mwh));
        for k in order.iter().take(MOST) {
            let e = &events[*k];
            let text = self.text(
                "outage.event",
                &[
                    ("cause", &self.title(e)),
                    ("day", &(e.hour / 24 + 1).to_string()),
                ],
            );
            page.links.push(Link {
                id: format!("outage:{k}"),
                ..self.link(
                    text,
                    self.energy(e.unserved_mwh),
                    Some(e.unserved_mwh / total.max(1e-9)),
                    self.event_units(e),
                )
            });
        }
        if events.len() > MOST {
            let rest = order[MOST..].iter().map(|k| events[*k].unserved_mwh).sum();
            page.rest = self.text(
                "outage.others",
                &[
                    ("n", &(events.len() - MOST).to_string()),
                    ("energy", &self.energy(rest)),
                ],
            );
        }
        self.acts(&mut page);
        page
    }

    fn acts(&self, page: &mut Page) {
        for (key, open) in [
            ("act.emergency_power", "tool:emergency_power"),
            ("act.elevated_storage", "tool:elevated_storage"),
        ] {
            page.act.push(self.b.act(key, open));
        }
    }

    fn event(&self, e: &EventReport, n: &str) -> Page {
        let values = [("cause", self.title(e)), ("why", self.why(e))];
        let values: Vec<_> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let mut page = self.b.page("outage_of", &values, self.event_units(e));
        let damage = self.text("meur", &[("n", &format!("{:.1}", e.cost_meur))]);
        for (key, value) in [
            ("figure.missing_power", self.energy(e.unserved_mwh)),
            ("figure.outage_hours", self.hours(e.hours)),
            ("figure.outage_damage", damage),
        ] {
            page.figures
                .push(self.b.figure(key, Some(value), Source::Books));
        }
        if !e.complete {
            page.rest = self.text("figure.outage_cap", &[]);
        }
        for (k, limit) in LIMITS.into_iter().enumerate() {
            let mwh: f64 = e.states.iter().map(|s| s.unserved_by[k].1).sum();
            // A part that rounds to nothing is not worth a line.
            if mwh >= 0.005 * e.unserved_mwh && mwh > 0.0 {
                page.links.push(self.link(
                    self.text(limit_key(limit), &[]),
                    self.energy(mwh),
                    Some(mwh / e.unserved_mwh.max(1e-9)),
                    Vec::new(),
                ));
            }
        }
        let started = matches!(e.trigger, Trigger::Collapse(_)) && !e.plants.is_empty();
        for (key, id, there) in [
            ("outage.where", "outage_where", true),
            ("outage.who", "outage_who", true),
            (
                "outage.water",
                "outage_water",
                !e.water.is_empty() || e.sewage.is_some(),
            ),
            ("outage.start", "outage_start", started),
        ] {
            if there {
                page.links.push(Link {
                    id: format!("{id}:{n}"),
                    ..self.link(self.text(key, &[]), String::new(), None, Vec::new())
                });
            }
        }
        page
    }

    fn places(&self, e: &EventReport) -> Page {
        let mut page = self.b.page("outage_where", &[], self.event_units(e));
        let mut states: Vec<_> = e.states.iter().collect();
        states.sort_by(|a, b| b.unserved_mwh.total_cmp(&a.unserved_mwh));
        for s in states {
            let how = match &s.voltage {
                None => self.text("origin.never_dark", &[]),
                Some((hour, origin, _)) => {
                    let (key, name) = match origin {
                        Origin::Plant(k) => (
                            "origin.plant",
                            e.plants
                                .get(*k)
                                .map_or(String::new(), |p| self.plant(&p.id)),
                        ),
                        Origin::Border(b) => ("origin.border", b.clone()),
                        Origin::LiveState(s) => ("origin.live", self.state(*s).to_string()),
                    };
                    self.text(key, &[("n", &hour.to_string()), ("name", &name)])
                }
            };
            let place = ("place", self.state(s.state));
            let text = match s.restored_h {
                Some(h) => self.text(
                    "outage.state",
                    &[place, ("how", &how), ("n", &h.to_string())],
                ),
                None => self.text("outage.state_open", &[place, ("how", &how)]),
            };
            page.links.push(self.link(
                text,
                self.energy(s.unserved_mwh),
                Some(s.unserved_mwh / e.unserved_mwh.max(1e-9)),
                self.units(|x| x == s.state),
            ));
        }
        page
    }

    fn damage(&self, e: &EventReport) -> Page {
        let mut page = self.b.page("outage_who", &[], self.event_units(e));
        for (k, service) in self.tables.services.iter().enumerate() {
            let places = e.services.iter().filter(|s| s.service == k).count();
            if places > 0 {
                let name = self.text(&format!("service.{}", service.id), &[]);
                let after = format!("{:.0}", service.fails_after_h);
                page.figures.push(Figure {
                    label: self.text("outage.service", &[("name", &name), ("n", &after)]),
                    value: self.text("outage.service_places", &[("n", &places.to_string())]),
                    source: Source::Books,
                });
            }
        }
        let mut sectors: Vec<_> = e.sectors.iter().filter(|s| s.cost_meur > 0.0).collect();
        sectors.sort_by(|a, b| b.cost_meur.total_cmp(&a.cost_meur));
        if sectors.len() > MOST {
            let rest: f64 = sectors[MOST..].iter().map(|s| s.cost_meur).sum();
            page.rest = self.text(
                "outage.branches",
                &[
                    ("n", &(sectors.len() - MOST).to_string()),
                    ("damage", &format!("{rest:.1}")),
                ],
            );
        }
        for s in sectors.into_iter().take(MOST) {
            let id = &self.tables.sectors[s.sector].id;
            page.links.push(self.link(
                self.text(&format!("sector.{id}"), &[]),
                self.text("meur", &[("n", &format!("{:.1}", s.cost_meur))]),
                Some(s.cost_meur / e.cost_meur.max(1e-9)),
                Vec::new(),
            ));
        }
        page
    }

    fn water(&self, e: &EventReport) -> Option<Page> {
        if e.water.is_empty() && e.sewage.is_none() {
            return None;
        }
        let units = self.units(|s| e.water.iter().any(|w| w.state == s));
        let mut page = self.b.page("outage_water", &[], units);
        if let Some(s) = &e.sewage {
            let people = format!("{:.0}", s.person_days);
            let rise = format!("{:.1}", s.worst_bod_mg_l);
            for (key, value) in [
                (
                    "figure.sewage",
                    self.text("outage.sewage_people", &[("n", &people)]),
                ),
                (
                    "figure.sewage_river",
                    self.text("outage.sewage_rise", &[("n", &rise)]),
                ),
            ] {
                page.figures
                    .push(self.b.figure(key, Some(value), Source::Books));
            }
        }
        let mut list: Vec<_> = e.water.iter().collect();
        list.sort_by(|a, b| b.worst_share.total_cmp(&a.worst_share));
        for w in list {
            page.links.push(self.link(
                self.text(
                    "outage.water_state",
                    &[
                        ("place", self.state(w.state)),
                        ("n", &w.after_h.to_string()),
                        ("back", &w.back_h.to_string()),
                    ],
                ),
                self.text("outage.water_share", &[("share", &percent(w.worst_share))]),
                None,
                self.units(|s| s == w.state),
            ));
        }
        self.acts(&mut page);
        Some(page)
    }

    fn start(&self, e: &EventReport) -> Option<Page> {
        if e.plants.is_empty() || !matches!(e.trigger, Trigger::Collapse(_)) {
            return None;
        }
        let mut page = self.b.page("outage_start", &[], self.event_units(e));
        let mut idle = 0;
        for p in &e.plants {
            let name = self.plant(&p.id);
            let text = match p.outcome {
                PlantOutcome::Started { hour } => self.text(
                    "outage.started",
                    &[
                        ("name", &name),
                        ("n", &hour.to_string()),
                        ("tries", &p.failed_starts.to_string()),
                    ],
                ),
                PlantOutcome::EmptyReservoir => self.text("outage.empty", &[("name", &name)]),
                PlantOutcome::Failed => self.text("outage.failed", &[("name", &name)]),
                PlantOutcome::Idle => {
                    idle += 1;
                    continue;
                }
            };
            let value = self.energy(p.generated_mwh);
            page.links
                .push(self.link(text, value, None, self.units(|s| s == p.state)));
        }
        if idle > 0 {
            page.rest = self.text("outage.idle", &[("n", &idle.to_string())]);
        }
        Some(page)
    }
}

#[cfg(test)]
mod tests {
    use crate::explain::Words;

    /// Every sector and service of the shipped tables has a name.
    #[test]
    fn sectors_and_services_have_names() {
        let keys: Vec<&String> = Words::table().keys().collect();
        for (table, group) in [
            (
                include_str!("../../../../../regions/common/outage_sectors.csv"),
                "sector",
            ),
            (
                include_str!("../../../../../regions/common/outage_services.csv"),
                "service",
            ),
        ] {
            let rows = table.lines().filter(|l| !l.starts_with('#')).skip(1);
            for id in rows.map(|l| l.split(',').next().unwrap()) {
                let key = format!("{group}.{id}");
                assert!(keys.contains(&&key), "{key}");
            }
        }
    }
}
