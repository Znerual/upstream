//! Large outages of electricity in the season loop (`docs/modules/outage.md`): what the season's weather,
//! rivers and electricity balance hand to the outage model, what the outages take from the public water
//! supply and from the economy, and the works of the player against it.

use std::collections::BTreeMap;

use upstream_game::energy::EnergySummary;
use upstream_game::mandatory::flood_damage;
use upstream_game::outage::consequence::WaterLevers;
use upstream_game::outage::report::{EventReport, SewageReport, Trigger};
use upstream_game::outage::weather::{FloodHit, heat_loss, simulated_outages};
use upstream_game::outage::{SeasonInput, SeasonOutage};
use upstream_game::power_balance::season::LeverRun;
use upstream_game::state::ProjectPhase;
use upstream_sim::lakes::Waterbody;
use upstream_sim::quality::loads::Loads;
use upstream_sim::water_use::allocate::{Cut, ShortageReason};

use super::{Action, Campaign, Message};
use crate::game::{Game, SeasonReport, UnusedWater};
use crate::outages::Outages;
use crate::water::{CLAIMS_PER_NODE, DemandRow};

/// Return periods beyond this are written as this, years (a flood beyond the record has none).
const LONGEST_RETURN_YEARS: f64 = 1.0e4;
/// Mixed into the campaign's seed, so that the outages do not follow the draws of the hazards.
const SEED: u64 = 0x6F75_7461_6765_7331;

/// Mean public supply of the households and services of a unit, m3 an hour.
fn hourly_demand(r: &DemandRow) -> f64 {
    (r.household_public + r.service) / 24.0
}

impl Campaign {
    /// The outage model of the game; `None` unless the region enables it.
    pub fn outages(&self) -> Option<&Outages> {
        self.outages.as_ref()
    }

    /// The hourly electricity balance of the season when the outage model needs it. The turn takes it over
    /// (`resolve_turn_with`), so the season computes it once.
    pub(super) fn balance_ahead(&self, energy: &EnergySummary) -> Option<LeverRun> {
        self.outages.as_ref().zip(self.power.as_ref())?;
        upstream_game::energy::balance_hours(&self.cfg, &self.state, energy)
            .unwrap_or_else(|e| no_outages(&e))
    }

    /// Outages of the season that `report` describes, with what they take from the users of water: the public
    /// supply and the private wells stand still, closed firms ask for less. What is not withdrawn stays in
    /// the rivers and in the groundwater, what is not used does not come back as waste water, and the plants
    /// treat less of what still comes.
    pub(super) fn outage_season(
        &self,
        game: &mut Game,
        report: &mut SeasonReport,
        season_in_year: usize,
        balance: &LeverRun,
        rows: &[DemandRow],
    ) -> Option<SeasonOutage> {
        let o = self.outages.as_ref()?;
        let mut out = match self.compute_outages(o, game, report, season_in_year, balance, rows) {
            Ok(out) => out?,
            Err(e) => return no_outages(&e),
        };
        if out.events.is_empty() {
            return Some(out);
        }
        self.cut_water_use(o, game, report, rows, &out);
        self.untreated_sewage(o, game, report, &mut out);
        Some(out)
    }

    fn cut_water_use(
        &self,
        o: &Outages,
        game: &mut Game,
        report: &mut SeasonReport,
        rows: &[DemandRow],
        out: &SeasonOutage,
    ) {
        let Some(water) = &game.basin().water else {
            return;
        };
        let state: BTreeMap<usize, usize> = o.states().collect();
        let mut unused = UnusedWater::new(self.units);
        for (day, a) in report.allocations.iter_mut().enumerate() {
            if day >= out.water.days {
                break;
            }
            for (k, first) in (0..a.claims.len()).step_by(CLAIMS_PER_NODE).enumerate() {
                let Some(s) = state.get(&k) else { continue };
                let (power, closed) = out.economy.on_day(*s, day);
                let public = out.water.factor(*s, day);
                if power >= 1.0 && public >= 1.0 && closed <= 0.0 {
                    continue;
                }
                let r = &rows[k];
                let firms = r.industry_public / (r.service + r.industry_public).max(1e-9);
                // The claims of a node in the order of `WaterModel::demands_of`: (share that is still asked
                // for, share of it that is delivered).
                let parts = [
                    (1.0, public),
                    (1.0, power),
                    (1.0 - closed * firms, public),
                    (1.0, public),
                    (1.0 - closed, 1.0),
                    // Farms with animals have generators at their tractors.
                    (1.0, 1.0),
                ];
                for (i, (asked, delivered)) in parts.into_iter().enumerate() {
                    let short = Cut::Short(ShortageReason::PowerOutage);
                    for (factor, why) in [(asked, Cut::NoDemand), (delivered, short)] {
                        if factor < 1.0 {
                            unused.add(day, &a.cut_use(&water.nodes, first + i, factor, why));
                        }
                    }
                }
            }
        }
        game.book_unused(report, &unused);
    }

    /// Adds what the waste water plants without electricity let through: to the reports of the events, and to the
    /// nutrients of the rivers of the season (carried downstream without loss, so an upper bound).
    fn untreated_sewage(
        &self,
        o: &Outages,
        game: &Game,
        report: &mut SeasonReport,
        out: &mut SeasonOutage,
    ) {
        let Some(quality) = game.landscape.as_ref().and_then(|l| l.quality.as_ref()) else {
            return;
        };
        let kept = o.model.region.sewage_kept.value;
        let river = &game.basin().river;
        let held: Vec<(usize, usize, Loads, f64)> = o
            .states()
            .map(|(u, s)| {
                let (load, people) = quality.held_back(u);
                (u, s, load, people)
            })
            .collect();
        let mut mass = vec![(0.0, 0.0); self.units];
        for e in &mut out.events {
            let first = e.report.hour / 24;
            let mut sewage = SewageReport::default();
            // Days without electricity by state, in all and on the worst day.
            let days: Vec<(f64, f64, usize)> = e
                .course
                .states
                .iter()
                .map(|c| {
                    let mut by_day: BTreeMap<usize, f64> = BTreeMap::new();
                    for h in 0..c.load_mw.len() {
                        let off = (1.0 - c.share(h)).max(0.0) / 24.0;
                        *by_day.entry((e.report.hour + h) / 24).or_default() += off;
                    }
                    let worst = by_day.iter().max_by(|a, b| a.1.total_cmp(b.1));
                    let (day, most) = worst.map_or((first, 0.0), |(d, x)| (*d, *x));
                    (by_day.values().sum(), most, day)
                })
                .collect();
            for (u, s, load, people) in &held {
                let (all, most, day) = days[*s];
                if all <= 0.0 || *people <= 0.0 {
                    continue;
                }
                let bod = load.bod_g * (1.0 - kept.organic);
                let (n, p) = (
                    load.n_g * (1.0 - kept.nitrogen) * all,
                    load.p_g * (1.0 - kept.phosphorus) * all,
                );
                sewage.person_days += people * all;
                sewage.bod_t += bod * all / 1e6;
                sewage.nitrogen_t += n / 1e6;
                sewage.phosphorus_t += p / 1e6;
                mass[*u].0 += n;
                mass[*u].1 += p;
                let flow = report
                    .daily_unit_outflow_m3s
                    .get(day)
                    .map_or(0.0, |d| d[*u]);
                let rise = bod * most / (flow * 86_400.0).max(1.0);
                if rise > sewage.worst_bod_mg_l {
                    (sewage.worst_unit, sewage.worst_bod_mg_l) = (*u, rise);
                }
            }
            if sewage.person_days > 0.0 {
                e.report.sewage = Some(sewage);
            }
        }
        if report.unit_phosphorus_mg_l.is_empty() {
            return;
        }
        for &u in river.order() {
            let (n, p) = mass[u];
            let water = report.unit_outflow_m3s[u] * 86_400.0 * report.days as f64;
            if water > 0.0 {
                report.unit_nitrate_n_mg_l[u] += n / water;
                report.unit_phosphorus_mg_l[u] += p / water;
            }
            if let Some(d) = river.reaches[u].downstream {
                mass[d].0 += n;
                mass[d].1 += p;
            }
        }
    }

    fn compute_outages(
        &self,
        o: &Outages,
        game: &Game,
        report: &SeasonReport,
        season_in_year: usize,
        LeverRun {
            input,
            result: balance,
        }: &LeverRun,
        rows: &[DemandRow],
    ) -> Result<Option<SeasonOutage>, String> {
        let Some(power) = &self.power else {
            return Ok(None);
        };
        let p = &o.model.params;
        let mut season = SeasonInput::from_balance(season_in_year, p, input, balance)?;
        let lost = self.heat_losses(o, report);
        season.stop_thermal(p, input, balance, &lost);
        season.reservoir_level = self.reservoir_levels(o, game);
        season.levers = self.water_levers(o, rows);

        let mut seed = SEED
            ^ self.state.rng
            ^ u64::from(self.state.season).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let package = game.package();
        let from = package.dates.partition_point(|d| *d < report.start);
        let weather = o.weather_days(power, package, (from, from + report.days), |u| {
            rows[u].population
        })?;
        let floods = self.flood_hits(o, game, report, rows);
        season.weather = Some(simulated_outages(p, &weather, &floods, &mut seed));
        Ok(Some(o.model.season(&season, &mut seed)))
    }

    /// Share of the national thermal power that stands still by day: a state's plants follow its largest
    /// river, with the highest temperature of the season (no plant is placed on a river of its own).
    fn heat_losses(&self, o: &Outages, report: &SeasonReport) -> Vec<f64> {
        let mut river: Vec<Option<usize>> = vec![None; o.model.tables.states.len()];
        for (u, s) in o.states() {
            let best = river[s].map_or(0.0, |b| self.mean_outflow_m3s[b]);
            if self.mean_outflow_m3s[u] > best {
                river[s] = Some(u);
            }
        }
        report
            .daily_unit_outflow_m3s
            .iter()
            .map(|flow| {
                river
                    .iter()
                    .zip(&o.model.tables.states)
                    .filter_map(|(u, s)| {
                        let u = (*u)?;
                        // Without the quality chain there is no water temperature.
                        let t = *report.unit_temp_max_c.get(u)?;
                        let share = flow[u] / self.mean_outflow_m3s[u];
                        Some(s.thermal_share * heat_loss(&o.model.params, t, share))
                    })
                    .sum()
            })
            .collect()
    }

    /// Filling of the reservoirs of the black-start plants that the water simulation holds, at the end of
    /// the season.
    fn reservoir_levels(&self, o: &Outages, game: &Game) -> BTreeMap<String, f64> {
        let Some(landscape) = &game.landscape else {
            return BTreeMap::new();
        };
        o.model
            .tables
            .plants
            .iter()
            .filter(|b| !b.reservoir.is_empty())
            .filter_map(|b| {
                let r = landscape
                    .water_body_records()
                    .find(|r| r.id == b.reservoir)?;
                let body = game.basin().river.waterbodies.get(r.unit)?.as_ref()?;
                let full = matches!(body, Waterbody::Reservoir(_)) && r.volume_m3 > 0.0;
                full.then(|| {
                    (
                        b.reservoir.clone(),
                        (body.storage_m3() / r.volume_m3).clamp(0.0, 1.0),
                    )
                })
            })
            .collect()
    }

    /// Emergency power and elevated tanks in operation, by state.
    fn water_levers(&self, o: &Outages, rows: &[DemandRow]) -> WaterLevers {
        let (mut covered, mut tank) = (vec![0.0; self.units], vec![0.0; self.units]);
        for p in &self.state.projects {
            if p.phase != ProjectPhase::Operating {
                continue;
            }
            match self.meta.get(&p.uid).map(|m| &m.action) {
                Some(Action::EmergencyPower { unit, persons }) => {
                    covered[*unit] += persons * p.condition;
                }
                Some(Action::ElevatedStorage { unit, capacity_m3 }) => {
                    let hours = capacity_m3 * p.condition / hourly_demand(&rows[*unit]).max(1e-9);
                    tank[*unit] += hours;
                }
                _ => {}
            }
        }
        let most = o.model.params.tank_most_h.value;
        let people = o.by_state(|u| rows[u].connected_population);
        let share = |v: Vec<f64>| -> Vec<f64> {
            v.iter()
                .zip(&people)
                .map(|(x, n)| if *n > 0.0 { x / n } else { 0.0 })
                .collect()
        };
        WaterLevers {
            emergency_power: share(o.by_state(|u| covered[u].min(rows[u].connected_population))),
            extra_tank_h: share(o.by_state(|u| tank[u].min(most) * rows[u].connected_population)),
        }
    }

    /// Floods over the protection by state, with the share of its people behind stations in the water.
    fn flood_hits(
        &self,
        o: &Outages,
        game: &Game,
        report: &SeasonReport,
        rows: &[DemandRow],
    ) -> Vec<FloodHit> {
        let days = &report.daily_unit_outflow_m3s;
        // Highest daily flow of every unit and its day.
        let mut peaks = vec![0.0f64; self.units];
        let mut day_of = vec![0; self.units];
        for (d, flows) in days.iter().enumerate() {
            for (u, q) in flows.iter().enumerate().take(self.units) {
                if *q > peaks[u] {
                    (peaks[u], day_of[u]) = (*q, d);
                }
            }
        }
        let people = o.by_state(|u| rows[u].population);
        let state: BTreeMap<usize, usize> = o.states().collect();
        let deep = o.model.params.flood_depth_m.value;
        // Per state: share, share and day of the worst unit, return period.
        let mut hits: BTreeMap<usize, (f64, (f64, usize), f64)> = BTreeMap::new();
        for site in self.flood_sites(rows, &peaks, self.scale(rows), self.game_year(game)) {
            let d = flood_damage(&self.cfg, &site, self.state.gdp_meur_year);
            let Some(s) = state.get(&site.unit) else {
                continue;
            };
            if d.people <= 0.0 || d.depth_m <= 0.0 {
                continue;
            }
            let hit = d.people / site.scale.max(1e-9) * (d.depth_m / deep).min(1.0);
            let share = hit / people[*s].max(1e-9);
            let e = hits.entry(*s).or_default();
            e.0 += share;
            if share > e.1.0 {
                e.1 = (share, day_of[site.unit]);
            }
            e.2 = e.2.max(d.return_years.min(LONGEST_RETURN_YEARS));
        }
        hits.into_iter()
            .map(|(state, (share, (_, day), return_years))| FloodHit {
                state,
                day,
                share: share.min(1.0),
                return_years,
            })
            .collect()
    }

    /// What the outages close in the cells of the economic model, and the electricity served by state and week; empty without it.
    pub(super) fn power_closed(&self, o: &SeasonOutage) -> (Vec<f64>, Vec<f64>) {
        let (Some(outages), Some(model)) = (
            self.outages.as_ref(),
            upstream_game::economy2::model(&self.cfg),
        ) else {
            return Default::default();
        };
        let states: Vec<String> = model
            .tables
            .states
            .iter()
            .map(|s| s.code.to_string())
            .collect();
        let closed = o
            .economy
            .closed_cells(&outages.model.tables, &states, &model.tables.products);
        if closed.iter().all(|c| *c <= 0.0) {
            return Default::default();
        }
        let served = states.iter().flat_map(|code| {
            let row = o.economy.states.iter().position(|s| s == code);
            let weeks = row.map_or(Vec::new(), |s| o.economy.weekly(s));
            // A season of more than 91 days has a short last week, which the solver does not know.
            (0..upstream_game::economy2::shock::WEEKS)
                .map(move |w| weeks.get(w).copied().unwrap_or(1.0))
        });
        (closed, served.collect())
    }

    /// News of the outages: every blackout, and the largest of the outages by weather when it is felt in
    /// the whole state.
    pub(super) fn outage_messages(&self, events: &[EventReport]) -> Vec<Message> {
        let Some(o) = &self.outages else {
            return Vec::new();
        };
        let message = |text: String| Message {
            kind: "blackout".into(),
            text,
        };
        let name = |s: usize| o.model.tables.states[s].name.as_str();
        let mut out = Vec::new();
        let mut weather: Vec<(f64, usize)> = Vec::new();
        for e in events {
            match &e.trigger {
                Trigger::Collapse(c) => {
                    let gwh = e.unserved_mwh / 1000.0;
                    out.push(message(format!(
                        "Blackout in {} federal states, first in {}. All had electricity again after {} hours; {gwh:.1} GWh were missing and the damage is about {:.0} million EUR.",
                        c.dark.iter().filter(|d| **d).count(),
                        name(c.first),
                        e.hours,
                        e.cost_meur,
                    )));
                }
                Trigger::Weather(w) => weather.push((w.share, w.state)),
            }
        }
        let felt = o.model.params.report_share.value;
        weather.retain(|w| w.0 >= felt);
        if let Some((share, state)) = weather.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0)) {
            out.push(message(format!(
                "The weather cut the electricity: {:.0} % of the demand in {} was without supply in the worst outage.",
                100.0 * share,
                name(state),
            )));
        }
        out
    }

    /// People on the public supply and the text of the quote for emergency power.
    pub(super) fn quote_emergency_power(
        &self,
        rows: &[DemandRow],
        unit: usize,
        committed: &[Action],
    ) -> Result<(f64, String), String> {
        self.outages
            .as_ref()
            .ok_or("this game has no large outages")?;
        if committed
            .iter()
            .any(|a| matches!(a, Action::EmergencyPower { unit: u, .. } if *u == unit))
        {
            return Err("the waterworks of this unit have emergency power already".into());
        }
        let persons = rows.get(unit).map_or(0.0, |r| r.connected_population);
        if persons < 1.0 {
            return Err("nobody in this unit is on the public supply".into());
        }
        Ok((
            persons,
            format!(
                "Generating sets and fuel for three days: the water of {persons:.0} people keeps running when the electricity fails"
            ),
        ))
    }

    /// Text of the quote for elevated tanks.
    pub(super) fn quote_elevated_storage(
        &self,
        rows: &[DemandRow],
        unit: usize,
        capacity_m3: f64,
        committed: &[Action],
    ) -> Result<String, String> {
        let o = self
            .outages
            .as_ref()
            .ok_or("this game has no large outages")?;
        let hourly = rows.get(unit).map_or(0.0, hourly_demand);
        if hourly <= 0.0 {
            return Err("nobody in this unit is on the public supply".into());
        }
        if capacity_m3 <= 0.0 {
            return Err("capacity must be above 0".into());
        }
        let standing: f64 = committed
            .iter()
            .filter_map(|a| match a {
                Action::ElevatedStorage {
                    unit: u,
                    capacity_m3,
                } if *u == unit => Some(*capacity_m3),
                _ => None,
            })
            .sum();
        let most = o.model.params.tank_most_h.value;
        if (standing + capacity_m3) / hourly > most {
            return Err(format!(
                "the tanks of this unit would hold more than {most:.0} hours of its demand: water should not stand that long ({:.0} m3 more fit)",
                (most * hourly - standing).max(0.0)
            ));
        }
        Ok(format!(
            "Tanks above the towns: water for {:.0} hours more flows without pumps when the electricity fails",
            capacity_m3 / hourly
        ))
    }
}

fn no_outages<T>(error: &str) -> Option<T> {
    eprintln!("outage: {error}; the season has no outages");
    None
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use upstream_game::modes::RunSetup;
    use upstream_game::state::GameStatus;

    use super::*;
    use crate::load_progress::Progress;

    /// Without the switch the game has no outages, and the works against them cannot be ordered.
    #[test]
    fn nothing_without_the_switch() {
        let (mut c, mut g) = crate::actions::tests::campaign();
        assert!(c.outages().is_none());
        for a in [
            Action::EmergencyPower {
                unit: 0,
                persons: 0.0,
            },
            Action::ElevatedStorage {
                unit: 0,
                capacity_m3: 500.0,
            },
        ] {
            let e = c.quote(&g, &a).unwrap_err();
            assert!(e.contains("no large outages"), "{e}");
        }
        let o = c.advance(&mut g).unwrap();
        assert!(o.turn.outages.is_empty() && o.summary.power_closed.is_empty());
        // Neither field is written into a save.
        let turn = serde_json::to_string(&o.turn).unwrap();
        let summary = serde_json::to_string(&o.summary).unwrap();
        assert!(!turn.contains("outages") && !summary.contains("power_closed"));
    }

    /// A country package with `energy/` (`UPSTREAM_DATA`) and a copy of `regions/` with the hourly balance and the
    /// outages enabled (`UPSTREAM_REGIONS`): the grid is made to collapse every season. The households lose
    /// water for want of electricity, the same campaign gives the same outages, and works in every town keep the
    /// public water running.
    /// `cargo test --release -p upstream-godot real_blackout -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a country package with energy tables"]
    fn real_blackout_takes_water_and_the_works_give_it_back() {
        let path = |k: &str| PathBuf::from(std::env::var(k).expect(k));
        let setup = RunSetup {
            start_year: Some(2016),
            end_year: 2030,
            ..RunSetup::default()
        };
        let run = |works: bool| {
            let (mut c, mut g) = Campaign::load_run(
                Path::new(&path("UPSTREAM_DATA")),
                &path("UPSTREAM_REGIONS"),
                "austria",
                1,
                &setup,
                &Progress::none(),
            )
            .unwrap();
            let rate = &mut c.outages.as_mut().unwrap().model.params;
            rate.external_rate_per_year.value = 1e6;
            if works {
                let rows = c.demand_now(&g);
                for (unit, row) in rows.iter().enumerate() {
                    let order = Action::EmergencyPower { unit, persons: 0.0 };
                    if row.connected_population >= 1.0 && c.owners.is_own(unit) {
                        let q = c.quote(&g, &order).unwrap();
                        assert!(q.capex_meur > 0.0);
                        c.plan(&g, order).unwrap();
                    }
                }
            }
            let mut short = 0.0;
            for _ in 0..4 {
                c.state.status = GameStatus::Running;
                let o = c.advance(&mut g).unwrap();
                assert!(!o.turn.outages.is_empty());
                assert!(o.messages.iter().any(|m| m.text.starts_with("Blackout")));
                // The water that nobody pumped is in the balance, and the plants let sewage through.
                let balance = o.report.balance_error_mm();
                assert!(balance.abs() < 1e-6, "{balance}");
                let largest = o.turn.outages.iter().filter_map(|e| e.sewage.as_ref());
                let bod: f64 = largest.map(|s| s.bod_t).sum();
                println!(
                    "withdrawn {:.0} m3, untreated {bod:.0} t BOD",
                    o.report.withdrawn_m3
                );
                assert!(bod > 0.0);
                short = o
                    .summary
                    .reasons
                    .iter()
                    .filter(|r| r.kind == upstream_game::summary::ReasonKind::PowerOutage)
                    .map(|r| r.shortage_m3)
                    .sum();
            }
            (short, c.last().unwrap().turn.outages.clone())
        };
        let (without, events) = run(false);
        let again = run(false);
        assert_eq!((without, &events), (again.0, &again.1));
        let (with, _) = run(true);
        println!("household water lost: {without:.0} m3, with emergency power {with:.0} m3");
        // What is left are the private wells: the sets stand at the waterworks.
        assert!(without > 0.0 && with < 0.6 * without);
    }
}
