//! Accessors of the map layer "Transport" (`frontend/scripts/transport_map.gd`) and of the section "Transport this season" of the tab
//! "Trade" on the transport links of the economic model (`upstream_game::economy2::transport`). All of them only read; everything is
//! empty when the game does not run the model or the package has no folder `transport/`.
//!
//! Tonnes are -1 on links whose tonnes are too uncertain to be shown (`effect.shown_kt` of `transport.toml`).

use godot::prelude::*;

use upstream_game::economy2::{
    self,
    shock::TRANSPORT,
    transport::{
        graph::Mode,
        view::PlaceView,
        works::{Work, WorksRules},
    },
};

use crate::actions::{closure_word, slow_word};
use crate::actions_api::UpstreamActions;

/// Reference system of [`laea`], the one of the packages.
pub(crate) const CRS: &str = "EPSG:3035";

/// Position in ETRS89-LAEA Europe (EPSG:3035), km east and north, of a longitude and latitude in degrees: Lambert azimuthal equal-area
/// on the ellipsoid GRS80, formulas of the EPSG guidance note 7-2.
fn laea(lon: f64, lat: f64) -> (f64, f64) {
    const A: f64 = 6_378.137;
    const F: f64 = 1.0 / 298.257_222_101;
    let e = (F * (2.0 - F)).sqrt();
    let q = |sin: f64| {
        let es = e * sin;
        (1.0 - e * e) * (sin / (1.0 - es * es) - ((1.0 - es) / (1.0 + es)).ln() / (2.0 * e))
    };
    let (lat0, dlon) = (52f64.to_radians(), (lon - 10.0).to_radians());
    let qp = q(1.0);
    let (beta, beta0) = (
        (q(lat.to_radians().sin()) / qp).asin(),
        (q(lat0.sin()) / qp).asin(),
    );
    let rq = A * (qp / 2.0).sqrt();
    let d = A * lat0.cos() / (1.0 - (e * lat0.sin()).powi(2)).sqrt() / (rq * beta0.cos());
    let cos = beta0.sin() * beta.sin() + beta0.cos() * beta.cos() * dlon.cos();
    let b = rq * (2.0 / (1.0 + cos)).sqrt();
    (
        4_321.0 + b * d * beta.cos() * dlon.sin(),
        3_210.0 + b / d * (beta0.cos() * beta.sin() - beta0.sin() * beta.cos() * dlon.cos()),
    )
}

pub(crate) fn at(p: &PlaceView) -> Vector2 {
    let (x, y) = laea(p.lon, p.lat);
    Vector2::new(x as f32, y as f32)
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// Whether the game moves freight over the links of its package (the layer and its entry exist only then).
    #[func]
    fn economy_transport_on(&self) -> bool {
        let model = self
            .campaign
            .as_ref()
            .and_then(|c| economy2::model(c.config()));
        model.is_some_and(|m| m.transport.is_some())
    }

    /// The links of the graph of corridors and their closures in the last season. `crs` of the positions; `active` (false: a year of the
    /// record, whose output does not change); `links`: `id`, `mode` ("road", "rail", "water"), `from`, `to` (names), `a`, `b` (km east and
    /// north), `km`, `abroad`, `snow` (avalanche danger can close it), `kt_year` (thousand t a year without closures), `closed` (at the end of the season) and `closures`:
    /// `cause`, `days` in all, `days_now` in the season, `days_left` after it, `kt` (thousand t that took another way or did not
    /// arrive), `meur` (part of the extra cost); `blocked`: closed for hours by snow, not among the `closures`: `cause`, `hours`, `meur`; `slowed`: open but slower, `cause`, `days` in the season, `speed` and `capacity` (shares of the
    /// usual ones), `meur` (cost of the longer time). For the season: `extra_meur` (cost of the detours and delays), `delay_meur` (the part of the slow lines) and `transit_meur` (that of the transit,
    /// not part of any loss), `detour_kt` and `stopped_kt` (thousand t with a longer way and without one, without the transit), `lost_meur`
    /// (lost value added by closed and slow links), `works` (renewal works on the main roads that ran in the season, the largest first, shown only: `link`, its place in `links`, `value_meur`,
    /// `days`, `days_left` after the season, `new`) and `works_payer`, `snow_lines` and `snowfalls` (lines closed for avalanche danger, and the snowfalls that did it).
    #[func]
    fn economy_transport(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some((_, m, r)) = self.economy2() else {
            return d;
        };
        let all = m.transport_links(r);
        if all.is_empty() {
            return d;
        }
        let mut links: Array<VarDictionary> = Array::new();
        for l in &all {
            let mut x = VarDictionary::new();
            x.set("id", l.id);
            x.set(
                "mode",
                match l.mode {
                    Mode::Road => "road",
                    Mode::Rail => "rail",
                    Mode::Water => "water",
                },
            );
            x.set("from", l.from.name);
            x.set("to", l.to.name);
            x.set("a", at(&l.from));
            x.set("b", at(&l.to));
            x.set("km", l.km);
            x.set("abroad", l.abroad);
            x.set("snow", l.snow);
            x.set("kt_year", l.kt_year.unwrap_or(-1.0));
            x.set("closed", l.is_closed());
            let mut closures: Array<VarDictionary> = Array::new();
            for c in &l.closures {
                let mut y = VarDictionary::new();
                y.set("cause", closure_word(c.cause));
                y.set("days", c.days);
                y.set("days_now", c.days_now);
                y.set("days_left", c.days_left);
                y.set("kt", c.kt.unwrap_or(-1.0));
                y.set("meur", c.extra_meur);
                closures.push(&y);
            }
            x.set("closures", &closures);
            let mut blocked: Array<VarDictionary> = Array::new();
            for c in &l.blocked {
                let mut y = VarDictionary::new();
                y.set("cause", closure_word(c.cause));
                y.set("hours", c.days * 24.0);
                y.set("meur", c.extra_meur);
                blocked.push(&y);
            }
            x.set("blocked", &blocked);
            let mut slowed: Array<VarDictionary> = Array::new();
            for s in &l.slowed {
                let mut y = VarDictionary::new();
                y.set("cause", slow_word(s.cause));
                y.set("days", s.days);
                y.set("speed", s.speed);
                y.set("capacity", s.capacity);
                y.set("meur", s.extra_meur);
                slowed.push(&y);
            }
            x.set("slowed", &slowed);
            links.push(&x);
        }
        d.set("crs", CRS);
        d.set("active", r.active);
        d.set("links", &links);
        let t = r.transport.clone().unwrap_or_default();
        let (lines, storms) = t.snowfalls();
        let mut works: Array<VarDictionary> = Array::new();
        let (rules, running) = self.works().unzip();
        for w in running.unwrap_or_default() {
            let mut y = VarDictionary::new();
            y.set("link", w.link as i64);
            y.set("value_meur", w.meur);
            y.set("days", w.days);
            y.set("days_left", w.days_left);
            y.set("new", w.new);
            works.push(&y);
        }
        d.set("works", &works);
        let payer = rules.map_or("", |r| r.payer.value.as_str());
        d.set("works_payer", payer);
        d.set("snow_lines", lines as i64);
        d.set("snowfalls", storms as i64);
        d.set("delay_meur", t.delay_meur);
        d.set("extra_meur", t.extra_meur);
        d.set("transit_meur", t.transit_meur);
        d.set("detour_kt", t.detour_kt);
        d.set("stopped_kt", t.stopped_kt);
        let lost = r.losses.as_ref().map_or(0.0, |l| l.causes()[TRANSPORT]);
        d.set("lost_meur", lost);
        d
    }

    /// Whether the avalanches of the snow model close transport links (switch `release`), in place of the rule of three days of snowfall.
    #[func]
    fn avalanches_close_lines(&self) -> bool {
        let Some(sim) = self.sim.as_ref() else {
            return false;
        };
        let sim = sim.bind();
        sim.game.as_ref().is_some_and(|g| g.has_avalanche_release())
    }

    /// Whether avalanches damage works by a law of the snow model (switch `damage`), in place of the rule of the hazards.
    #[func]
    fn avalanches_damage_works(&self) -> bool {
        let Some(sim) = self.sim.as_ref() else {
            return false;
        };
        let sim = sim.bind();
        sim.game.as_ref().is_some_and(|g| g.has_avalanche_damage())
    }

    /// Detours of the last season: place in `links` of `economy_transport` to the thousand t that the link carried more than without
    /// the closures, -1 where its tonnes are not shown. Slower than `economy_transport`: the routes are followed again.
    #[func]
    fn economy_transport_detours(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        if let Some((_, m, r)) = self.economy2() {
            for x in m.transport_detours(r) {
                d.set(x.link as i64, x.kt.unwrap_or(-1.0));
            }
        }
        d
    }
}

impl UpstreamActions {
    /// The renewal works on the main roads in the last season, with their rules; `None` before the first year of their record and without them.
    fn works(&self) -> Option<(&WorksRules, Vec<Work>)> {
        let (c, m, _) = self.economy2()?;
        let rules = c.config().economy2.as_ref()?.works.as_ref()?;
        let t = &m.transport.as_ref()?.transport;
        // The state holds the next season to simulate.
        let next = &c.last()?.turn.state;
        let number = next.season.checked_sub(1)?;
        let year = next.start_year + (number / 4) as i32;
        let seed = next.economy2.as_ref()?.works_seed();
        (year >= rules.from_year).then(|| {
            let main = t.rules.protection.main_years.value;
            let of_year = (number % 4) as usize;
            let list = rules.running(&t.graph, main, seed, number as i32, of_year);
            (rules, list)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::laea;

    /// Example of the EPSG guidance note 7-2 for the method 9820, and the centre of the projection.
    #[test]
    fn places_lie_where_the_reference_system_says() {
        for ((lon, lat), (x, y)) in [
            ((5.0, 50.0), (3_962.799_45, 2_999.718_85)),
            ((10.0, 52.0), (4_321.0, 3_210.0)),
        ] {
            let p = laea(lon, lat);
            assert!((p.0 - x).abs() < 1e-4 && (p.1 - y).abs() < 1e-4, "{p:?}");
        }
    }
}
