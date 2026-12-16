//! Cholera in the game: introduction, declaration and what the player knows.
//!
//! The transmission model lives in `upstream_sim::quality::epidemic` and runs inside the
//! drinking-water chain; this module is the society side (docs/modules/quality.md, "Severe
//! epidemics", and docs/modules/society.md):
//!
//! * Introduction. Cholera needs an infected person. Each turn the state draws the persons
//!   that enter the country in the next season: a background import from the world (rate
//!   `import_per_season`, growing with travel) and, while a neighbour has an outbreak,
//!   `neighbour_import_persons` from it, reduced by a health-checks treaty with that
//!   neighbour (`TreatyKind::HealthChecks`, threshold = share caught). A neighbour's outbreak
//!   starts with the chance `neighbour_outbreak_prob * health_risk` per season and is public
//!   news. The draw is Poisson with the state's generator, so it is reproducible.
//! * Declaration and fog of knowledge. With the surveillance node the season's case counts are
//!   known and the epidemic is declared at `epidemic_cases_per_100k`; without it only the
//!   deaths are seen and only one season late, declared at `notice_deaths_per_100k`.
//! * The lose condition (`LoseReason::Epidemic`) stays on the true total deaths in
//!   `turn.rs`; it is reachable again only through real failure of the supply.

use crate::data::{Config, TreatyKind};
use crate::rng;
use crate::state::CountryState;
use crate::summary::HealthSummary;

/// What the tracking of a season announces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tracking {
    /// An epidemic was declared: cases per 100,000 (only with surveillance) and deaths per
    /// 100,000 as seen.
    pub started: Option<(Option<f64>, f64)>,
    /// The epidemic is over: seasons it lasted and the deaths per 100,000 seen.
    pub ended: Option<(u32, f64)>,
}

/// Share of imported cases that the border health checks with `neighbour` catch (0 = none).
pub fn screening(cfg: &Config, st: &CountryState, neighbour: &str) -> f64 {
    st.treaties
        .iter()
        .filter(|t| t.neighbour == neighbour)
        .filter(|t| {
            cfg.treaty(&t.def)
                .is_some_and(|d| d.kind == TreatyKind::HealthChecks)
        })
        .map(|t| t.threshold)
        .fold(0.0, f64::max)
        .clamp(0.0, 1.0)
}

/// Expected infected persons entering in the next season, before the Poisson draw.
pub fn expected_imports(cfg: &Config, st: &CountryState) -> f64 {
    let r = &cfg.rules.cholera;
    let years = f64::from(st.season / crate::state::SEASONS_PER_YEAR);
    let mut e = r.import_per_season * (1.0 + r.import_growth_per_year).powf(years);
    for n in st.neighbours.iter().filter(|n| n.outbreak_seasons > 0) {
        e += r.neighbour_import_persons * (1.0 - screening(cfg, st, &n.id));
    }
    // Historic outbreaks abroad (world_events.rs).
    e * crate::world_events::cholera_import_factor(cfg, st)
}

/// Poisson draw by inversion (Knuth); the mean is small here.
fn poisson(state: &mut u64, mean: f64) -> f64 {
    if mean <= 0.0 {
        return 0.0;
    }
    let limit = (-mean.min(50.0)).exp();
    let (mut k, mut p) = (0.0, 1.0);
    loop {
        p *= rng::next_f64(state);
        if p <= limit {
            return k;
        }
        k += 1.0;
    }
}

/// Advances the neighbours' outbreaks by one season and returns the ids of the new ones.
pub fn neighbour_outbreaks(cfg: &Config, st: &mut CountryState) -> Vec<String> {
    let r = &cfg.rules.cholera;
    let mut started = Vec::new();
    for i in 0..st.neighbours.len() {
        let risk = cfg
            .neighbour(&st.neighbours[i].id)
            .map_or(0.0, |n| n.health_risk);
        let n = &mut st.neighbours[i];
        if n.outbreak_seasons > 0 {
            n.outbreak_seasons -= 1;
        } else if risk > 0.0 && rng::next_f64(&mut st.rng) < r.neighbour_outbreak_prob * risk {
            n.outbreak_seasons = r.neighbour_outbreak_seasons;
            started.push(n.id.clone());
        }
    }
    started
}

/// Draws the infected persons that enter the country in the next season and stores them in the
/// state (`imports_next`, an input of the simulation).
pub fn draw_imports(cfg: &Config, st: &mut CountryState) {
    let mean = expected_imports(cfg, st);
    st.epidemic.imports_next = poisson(&mut st.rng, mean);
}

/// Tracks the season's cholera figures against the declaration thresholds (fog of knowledge).
pub fn track(
    cfg: &Config,
    st: &mut CountryState,
    health: &HealthSummary,
    population: f64,
) -> Tracking {
    let r = &cfg.rules.cholera;
    let per = |x: f64| {
        if population > 0.0 {
            x / population * 1.0e5
        } else {
            0.0
        }
    };
    let (cases, deaths) = (per(health.cholera_cases), per(health.cholera_deaths));
    let e = &mut st.epidemic;
    let seen_deaths = if health.surveillance {
        deaths
    } else {
        e.prev_deaths_per_100k
    };
    let (signal, start, end) = if health.surveillance {
        (cases, r.epidemic_cases_per_100k, r.end_cases_per_100k)
    } else {
        (
            seen_deaths,
            r.notice_deaths_per_100k,
            0.1 * r.notice_deaths_per_100k,
        )
    };
    let mut out = Tracking::default();
    if !e.declared {
        if signal >= start {
            e.declared = true;
            e.seasons = 0;
            e.deaths_seen_per_100k = seen_deaths;
            out.started = Some((health.surveillance.then_some(cases), seen_deaths));
        }
    } else {
        e.seasons += 1;
        e.deaths_seen_per_100k += seen_deaths;
        if signal < end {
            e.declared = false;
            out.ended = Some((e.seasons, e.deaths_seen_per_100k));
        }
    }
    e.prev_deaths_per_100k = deaths;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::test_config;

    fn health(cases: f64, deaths: f64, surveillance: bool) -> HealthSummary {
        HealthSummary {
            cholera_cases: cases,
            cholera_deaths: deaths,
            surveillance,
            ..HealthSummary::default()
        }
    }

    #[test]
    fn imports_are_a_reproducible_poisson_draw() {
        let cfg = test_config();
        let mut a = CountryState::new(&cfg, 11);
        let mut b = CountryState::new(&cfg, 11);
        draw_imports(&cfg, &mut a);
        draw_imports(&cfg, &mut b);
        assert_eq!(a.epidemic.imports_next, b.epidemic.imports_next);
        // Mean of many draws near the expectation (0.05 persons per season at the start).
        let mut s = CountryState::new(&cfg, 5);
        let n = 20_000;
        let sum: f64 = (0..n)
            .map(|_| {
                draw_imports(&cfg, &mut s);
                s.epidemic.imports_next
            })
            .sum();
        let e = expected_imports(&cfg, &s);
        assert!(
            (sum / f64::from(n) - e).abs() < 0.01,
            "{} {e}",
            sum / f64::from(n)
        );
    }

    #[test]
    fn neighbour_outbreaks_add_imports_and_health_checks_cut_them() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        let base = expected_imports(&cfg, &st);
        st.neighbours[0].outbreak_seasons = 2;
        let with = expected_imports(&cfg, &st);
        assert!((with - base - cfg.rules.cholera.neighbour_import_persons).abs() < 1e-12);
        let id = st.neighbours[0].id.clone();
        st.treaties.push(crate::state::TreatyInstance {
            def: "health_checks".into(),
            neighbour: id,
            signed_season: 0,
            expires_season: 100,
            threshold: 0.8,
            neighbour_violating: false,
            neighbour_known: false,
        });
        let checked = expected_imports(&cfg, &st);
        assert!((checked - base - 0.2 * cfg.rules.cholera.neighbour_import_persons).abs() < 1e-12);
    }

    #[test]
    fn outbreaks_in_neighbours_start_and_end() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 3);
        let mut started = 0;
        for _ in 0..4000 {
            started += neighbour_outbreaks(&cfg, &mut st).len();
        }
        assert!(started > 50 && started < 2000, "{started}");
    }

    /// With surveillance the case count declares the epidemic in the season it happens; without
    /// it only the deaths are seen, one season late.
    #[test]
    fn surveillance_lifts_the_fog() {
        let cfg = test_config();
        let pop = 1.0e6;
        // 200 cases and 20 deaths per 100,000 in the first season, then it fades.
        let seasons = [(2.0e3, 2.0e2), (1.0e2, 5.0), (0.0, 0.0), (0.0, 0.0)];
        let run = |surv: bool| {
            let mut st = CountryState::new(&cfg, 1);
            let mut start = None;
            let mut end = None;
            for (k, (c, d)) in seasons.iter().enumerate() {
                let t = track(&cfg, &mut st, &health(*c, *d, surv), pop);
                if let Some(s) = t.started
                    && start.is_none()
                {
                    start = Some((k, s));
                }
                if t.ended.is_some() && end.is_none() {
                    end = Some(k);
                }
            }
            (start.unwrap(), end)
        };
        let (s_with, _) = run(true);
        let (s_without, _) = run(false);
        assert_eq!(s_with.0, 0);
        assert!(s_with.1.0.is_some());
        assert_eq!(s_without.0, 1);
        assert!(s_without.1.0.is_none());
        // The deaths seen without surveillance are those of the season before.
        assert!((s_without.1.1 - 20.0).abs() < 1e-9);
    }

    #[test]
    fn small_imports_do_not_declare_an_epidemic() {
        let cfg = test_config();
        let mut st = CountryState::new(&cfg, 1);
        for _ in 0..50 {
            let t = track(&cfg, &mut st, &health(1.0, 0.0, true), 8.0e6);
            assert!(t.started.is_none());
        }
    }
}
