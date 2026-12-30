//! Plays runs of every mode headless, passively or with a scripted strategy, and prints the score
//! components and the objectives: the measurement behind the grades of `regions/common/modes.toml`
//! and the targets of `regions/<region>/scenarios.toml` (`docs/modules/modes.md`).
//!
//! Usage: `modes_run PACKAGE RUN STRATEGY [SEEDS]`
//! - `RUN`: `campaign:END_YEAR`, `scenario:ID`
//! - `STRATEGY`: `passive`, or a comma list of `laws`, `rivers`, `health`, `floods`, `supply`,
//!   `research`, `climate`; `all` for everything, `steady` for the reference strategy of the grades
//!   (`laws`, `rivers`, `health`, `supply`, `climate`)
//! - `SEEDS`: comma list (default 1)
//!
//! Elections are held: after a defeat the strategy tables motions (`upstream_game::opposition`), takes
//! the partner whose demands cost least and compromises for its own laws (`politics::auto`).
//! `UPSTREAM_RUNS_SIMPLE=1` plays without camps, programmes and coalitions.
//! `UPSTREAM_DEV_KEEP_OFFICE=1` takes them out and plays on after a loss.
//! `UPSTREAM_RUNS_LAWS` replaces the laws of the strategy, `UPSTREAM_RUNS_DEBT` the share of the GDP up
//! to which it borrows, `UPSTREAM_RUNS_BUDGET=1` prints budgets. Other numbers of the strategy (fn `tuning`):
//! `UPSTREAM_RUNS_FLOODPLAIN`, `_MAINTENANCE`, `_APPROVAL`, `_CARBON`, `_STEP`, `_CAUTION`;
//! `UPSTREAM_RUNS_WITHOUT=fish_pass,river_restoration,floodplain_restoration` leaves river works out.
//! `UPSTREAM_RUNS_EVERY=N` prints every Nth season, `UPSTREAM_RUNS_DEBRIEF=1` the decisions
//! and the summits, `UPSTREAM_RUNS_NEWS=1` the headlines of the newspaper, `UPSTREAM_RUNS_REACHES=1` what sets the class of every reach at the end.
//! `UPSTREAM_RUNS_SERIES=PATH` writes one CSV line per season to `PATH-SEED.csv`: output, potential output,
//! household water requested and delivered, the household demand multiplier, the electricity consumption and
//! the food price indices of the last harvest year (the record-period comparison of the society links).
//! `UPSTREAM_RUNS_ECONOMY=PATH` writes the water fund, the electricity balance and the results of the economic model of
//! every season to `PATH-SEED.csv` ([`ECONOMY_HEADER`]).
//! `UPSTREAM_RUNS_SEDIMENT=PATH` writes the suspended sediment of the water bodies, the turbid drinking water and the soil of every
//! season to `PATH-SEED.csv` (fn `sediment_lines`).
//! `UPSTREAM_RUNS_REGIONS=DIR` reads the region tables from `DIR` instead of the repository's `regions/`
//! (a frozen copy, so that a long measurement does not see later edits).

use std::path::Path;

use upstream_game::{
    modes::{self, Mode, RunSetup},
    politics::{self, BillKind, auto},
};
use upstream_godot::{
    actions::{Action, Campaign, run::package_id},
    game::Game,
    load_progress::Progress,
    water::TreatmentLevel,
};

/// Share of the GDP up to which the strategy borrows; `UPSTREAM_RUNS_DEBT` for tuning.
const DEBT_LIMIT: f64 = 0.003;

fn debt_limit() -> f64 {
    tuning("DEBT", DEBT_LIMIT)
}

/// A number of the strategy, or `UPSTREAM_RUNS_<name>` in its place.
fn tuning(name: &str, value: f64) -> f64 {
    std::env::var(format!("UPSTREAM_RUNS_{name}"))
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(value)
}

/// Laws the strategy passes in order: level as a share of the range and first year. They pay for
/// themselves (measured, `docs/modules/modes.md`): residual flows below the hydropower plants help
/// the rivers at no cost to the fund, the water charge finances the building, and the carbon price
/// cuts the emissions that the pledges at the summits promise to cut.
const LAWS: [(&str, f64, i32); 4] = [
    ("residual_flow", 1.0, 0),
    ("water_tax", 0.3, 0),
    ("fertiliser_limit", 1.0, 0),
    ("peaking_limit", 1.0, 0),
];

/// Approval above which the strategy passes a law.
const LAW_APPROVAL: f64 = 55.0;

/// Approval above which it raises the water charge while the fund is in debt.
const LEVY_APPROVAL: f64 = 50.0;

/// Raises a law by `step` of its range, up to the share `top`; whether the law was ordered.
fn raise(c: &mut Campaign, law: &str, step: f64, top: f64) -> bool {
    let views = c.policy_views();
    let Some(v) = views.iter().find(|v| v.id == law) else {
        return false;
    };
    let share = (v.level - v.min) / (v.max - v.min);
    let level = v.min + (share + step).min(top) * (v.max - v.min);
    level > v.level + 1e-9
        && v.pending_level.is_none()
        && !auto::vetoed(c.state(), law)
        && c.state().political_capital >= v.capital_cost
        && c.plan_policy(law, level, None).is_ok()
}

/// Lowers a law by `step` of its range, down to the share `floor`; whether the law was ordered.
fn lower(c: &mut Campaign, law: &str, step: f64, floor: f64) -> bool {
    let views = c.policy_views();
    let Some(v) = views.iter().find(|v| v.id == law) else {
        return false;
    };
    let share = (v.level - v.min) / (v.max - v.min);
    let level = v.min + (share - step).max(floor) * (v.max - v.min);
    level < v.level - 1e-9
        && v.pending_level.is_none()
        && c.state().political_capital >= v.capital_cost
        && c.plan_policy(law, level, None).is_ok()
}

/// Highest carbon price of the strategy, share of the range of the law.
const CARBON_TOP: f64 = 1.0;

/// Share of the diked floodplain the strategy reconnects: above the half at which the element no
/// longer keeps a reach from high status.
const FLOODPLAIN_SHARE: f64 = 0.8;

/// Maintenance the strategy pays, share of what keeps the works in full condition.
const MAINTENANCE: f64 = 1.0;

/// Value of a kilometre of river that rises by one class, in people who get clean water.
const RIVER_KM_VALUE: f64 = 1000.0;

struct Strategy {
    parts: Vec<String>,
    /// Law id, level as a share of the range, first year.
    laws: Vec<(String, f64, i32)>,
}

/// Cut of the country's emissions by one step of the carbon price (40 EUR/t) within five years.
const STEP_CUT: f64 = 0.08;

/// Part of the expected cut the strategy promises.
const PLEDGE_CAUTION: f64 = 0.9;

/// Cut the strategy pledges at a summit once it has a law that cuts emissions (a missed pledge
/// costs standing). `UPSTREAM_RUNS_PLEDGE` for tuning: a fixed cut, a negative number to stay away,
/// or `recent`, the cut of the last five years.
fn pledge(climate: &upstream_godot::climate_game::ClimateGame, step: bool) -> Option<f64> {
    let recent = || climate.recent_change(5).map(|c| (-c).max(0.0));
    let cut = match std::env::var("UPSTREAM_RUNS_PLEDGE").ok().as_deref() {
        None => {
            // What the country does without the laws, by the grey line of the Climate window over the
            // last five years, and what the new step of the carbon price cuts.
            let path = climate.last_year().and_then(|y| {
                let mt = |y| climate.record(y).map(|r| r.player_bau_mt);
                Some(mt(y)? / mt(y - 5)?)
            })?;
            let law = if step {
                1.0 - tuning("STEP", STEP_CUT)
            } else {
                1.0
            };
            Some(tuning("CAUTION", PLEDGE_CAUTION) * (1.0 - path * law))
        }
        Some("recent") => recent(),
        Some(v) if v.starts_with("recent") => recent().map(|c| c * v[6..].parse().unwrap_or(1.0)),
        Some(v) => v.parse().ok(),
    };
    cut.filter(|c| *c > 0.0)
}

/// `UPSTREAM_RUNS_LAWS=id=share@year,...` replaces the laws of the strategy (tuning).
fn laws() -> Vec<(String, f64, i32)> {
    let Ok(list) = std::env::var("UPSTREAM_RUNS_LAWS") else {
        return LAWS.map(|(id, l, y)| (id.to_string(), l, y)).to_vec();
    };
    list.split(',')
        .filter_map(|e| {
            let (id, rest) = e.split_once('=')?;
            let (level, year) = rest.split_once('@')?;
            Some((id.to_string(), level.parse().ok()?, year.parse().ok()?))
        })
        .collect()
}

impl Strategy {
    fn has(&self, part: &str) -> bool {
        self.parts.iter().any(|p| {
            p == part
                || p == "all"
                || (p == "steady"
                    && ["laws", "rivers", "health", "supply", "climate"].contains(&part))
        })
    }

    fn passive(&self) -> bool {
        self.parts.iter().any(|p| p == "passive")
    }

    /// The works that lift the class of a reach at the least cost by what their quotes promise: fish
    /// passes, more than half of the diked floodplain, the restoration of the banks, or several of
    /// them together, because the worst element sets the class.
    fn river_works(
        &self,
        c: &Campaign,
        g: &Game,
        busy: &[String],
        list: &mut Vec<(f64, f64, Action)>,
    ) {
        for (u, f) in g.facts.ecology.iter().enumerate() {
            if !c.ownership().is_own(u) || f.class.is_none_or(|k| k <= 1) {
                continue;
            }
            let (restored, restorable) = c.restoration_km(u);
            let mut works = vec![
                Action::FishPass {
                    unit: u,
                    barriers: 0.0,
                },
                Action::RiverRestoration {
                    unit: u,
                    km: (restorable - restored).max(0.0),
                    units: 0.0,
                },
            ];
            if let Some(ha) = c.floodplain_potential_ha(g, u) {
                works.push(Action::Floodplain {
                    unit: u,
                    // Small ones as a whole: an order has at least 5 ha.
                    hectares: (tuning("FLOODPLAIN", FLOODPLAIN_SHARE) * ha).max(ha.min(5.0)),
                    polder: false,
                });
            }
            let without = std::env::var("UPSTREAM_RUNS_WITHOUT").unwrap_or_default();
            works.retain(|a| !without.split(',').any(|w| w == a.project_id()));
            // Most reaches gain nothing even from all of them: no need to price them.
            if c.class_outlook(g, u, &works)
                .is_none_or(|(now, then)| then >= now)
            {
                continue;
            }
            let priced: Vec<(f64, Action)> = works
                .into_iter()
                .filter_map(|a| {
                    let q = c.quote(g, &a).ok().filter(|q| q.capex_meur > 0.0)?;
                    (!busy.contains(&a.label())).then_some((q.capex_meur, a))
                })
                .collect();
            let km = g.package().reaches[u].length_km;
            let mut best: Option<(f64, Vec<(f64, Action)>)> = None;
            for set in 1..1usize << priced.len() {
                let chosen: Vec<(f64, Action)> = priced
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| set >> i & 1 == 1)
                    .map(|(_, x)| x.clone())
                    .collect();
                let actions: Vec<Action> = chosen.iter().map(|x| x.1.clone()).collect();
                let Some((now, then)) = c.class_outlook(g, u, &actions) else {
                    break;
                };
                let cost: f64 = chosen.iter().map(|x| x.0).sum();
                let value = RIVER_KM_VALUE * km * now.saturating_sub(then) as f64 / cost;
                if value > best.as_ref().map_or(0.0, |b| b.0) {
                    best = Some((value, chosen));
                }
            }
            if let Some((value, chosen)) = best {
                list.extend(chosen.into_iter().map(|(cost, a)| (value, cost, a)));
            }
        }
    }

    fn play(&self, c: &mut Campaign, g: &mut Game) {
        if self.passive() {
            return;
        }
        // Coalition partners, compromises and promised laws (`politics::auto`).
        for a in auto::orders(c.config(), c.state()) {
            let _ = c.plan_politics(a);
        }
        if let Some(p) = auto::promised_law(c.config(), c.state()) {
            let _ = if p.kind == BillKind::Repeal {
                c.plan_repeal(&p.law)
            } else {
                c.plan_policy(&p.law, p.level, p.choice.as_deref())
            };
        }
        let approval = c.state().mean_approval(c.config());
        // A fund in debt builds nothing: the water charge comes before the other laws.
        let limit = debt_limit() * c.state().gdp_meur_year;
        let levied = self.has("laws")
            && approval > tuning("LEVY_APPROVAL", LEVY_APPROVAL)
            && c.state().debt_meur > 0.5 * limit
            && raise(c, "water_tax", 0.3, 1.0);
        // A reserve above the debt limit is money nobody needs: the charge goes back.
        let levied = levied
            || self.has("laws") && c.state().debt_meur < -limit && lower(c, "water_tax", 0.3, 0.3);
        let summit = g.climate.as_ref().is_some_and(|cl| cl.summit_open());
        if self.has("climate") && summit && c.in_office() {
            // Each summit one step of the carbon price, if the country and parliament bear it.
            let governs = c.state().opposition_since.is_none();
            let step = governs
                && approval > tuning("APPROVAL", LAW_APPROVAL)
                && raise(c, "carbon_price", 0.2, tuning("CARBON", CARBON_TOP));
            if let Some(cl) = g.climate.as_mut() {
                let cut = pledge(cl, step);
                cl.set_pledge(cut);
            }
        }
        if self.has("laws") && !levied && approval > tuning("APPROVAL", LAW_APPROVAL) {
            let views = c.policy_views();
            let year = g.current_date().map_or(0, |d| d.year);
            let free = |id: &str| !auto::vetoed(c.state(), id);
            let wanted = self.laws.iter().filter(|l| year >= l.2 && free(&l.0));
            let next = wanted.into_iter().find_map(|l| {
                let v = views.iter().find(|v| v.id == l.0)?;
                let level = v.min + l.1 * (v.max - v.min);
                let done = v.level >= level - 1e-9 || v.pending_level.is_some();
                (!done && c.state().political_capital >= v.capital_cost)
                    .then_some((l.0.clone(), level))
            });
            if let Some((id, level)) = next {
                let _ = c.plan_policy(&id, level, None);
            }
        }
        if !c.in_office() {
            // The government without the player builds and pays.
            return;
        }
        let upkeep = tuning("MAINTENANCE", MAINTENANCE);
        if (c.state().maintenance_level - upkeep).abs() > 1e-9 {
            c.plan_maintenance_level(upkeep);
        }
        let mut room = 0.15 * (limit - c.state().debt_meur);
        if self.has("research") {
            let mut list = c.research_list(g);
            list.retain(|r| r.blocked.is_empty() && !r.owned && !r.in_progress && !r.planned);
            list.sort_by(|a, b| a.cost_meur.total_cmp(&b.cost_meur));
            if let Some(r) = list.first().filter(|r| r.cost_meur < room) {
                room -= r.cost_meur;
                let id = r.id.clone();
                let _ = c.plan_research(g, &id);
            }
        }
        // Candidates with a value per million EUR; the best affordable ones are ordered.
        let rows = c.demand_now(g);
        let treated = c.treatment_levels(&rows);
        let busy: Vec<String> = c
            .projects()
            .iter()
            .filter(|p| p.planned || p.building)
            .map(|p| p.label.clone())
            .collect();
        let year = g.current_date().map_or(0, |d| d.year);
        let mut list: Vec<(f64, f64, Action)> = Vec::new();
        for (u, row) in rows.iter().enumerate().take(c.units()) {
            if !c.ownership().is_own(u) {
                continue;
            }
            let mut add = |value: f64, a: Action| {
                if busy.contains(&a.label()) {
                    return;
                }
                if let Ok(q) = c.quote(g, &a)
                    && q.capex_meur > 0.0
                {
                    list.push((value / q.capex_meur, q.capex_meur, a));
                }
            };
            let people = row.population;
            if self.has("health") && treated[u] == TreatmentLevel::None && people > 500.0 {
                add(
                    people,
                    Action::Treatment {
                        unit: u,
                        capacity_m3d: 1.5 * row.public_withdrawal().max(50.0),
                        train: "slow_sand_uv".into(),
                    },
                );
            }
            if self.has("rivers") {
                let level = if year < 1985 { "secondary" } else { "advanced" };
                add(
                    people + 200.0,
                    Action::Wastewater {
                        unit: u,
                        level: level.into(),
                        units: 0.0,
                    },
                );
                add(
                    300.0,
                    Action::BufferStrip {
                        unit: u,
                        units: 0.0,
                    },
                );
            }
            if self.has("floods") {
                add(
                    0.5 * people,
                    Action::FloodProtection {
                        unit: u,
                        persons: 0.0,
                    },
                );
            }
            if self.has("supply") {
                let rel = c.last().map_or(1.0, |o| {
                    o.supply.unit(u).map_or(1.0, |s| s.works_reliability())
                });
                if rel < 0.97 {
                    let need = row.public_withdrawal().max(200.0);
                    for a in [
                        Action::Wells {
                            unit: u,
                            capacity_m3d: need,
                        },
                        Action::Reservoir {
                            unit: u,
                            capacity_m3: need * 60.0,
                        },
                    ] {
                        add(5.0 * people * (1.0 - rel), a);
                    }
                }
            }
        }
        if self.has("rivers") {
            self.river_works(c, g, &busy, &mut list);
        }
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        // A country works in many places at once.
        let most = (c.units() / 10).max(12);
        let mut orders = 0;
        for (_, cost, a) in list {
            if cost <= room && orders < most && c.plan(g, a).is_ok() {
                room -= cost;
                orders += 1;
            }
        }
    }
}

/// What sets the class of the player's reaches now: length, class, the elements at the worst class
/// and the shares of the pressures in the combined index; then the length of every class by the
/// element that limits it.
fn print_reaches(c: &Campaign, g: &Game) {
    let mut by = std::collections::BTreeMap::<(u8, String), f64>::new();
    let mut total = 0.0;
    for (u, f) in g.facts.ecology.iter().enumerate() {
        let (Some(class), true) = (f.class, c.ownership().is_own(u)) else {
            continue;
        };
        let km = g.package().reaches[u].length_km;
        total += km;
        let at: Vec<String> = f
            .elements
            .iter()
            .filter(|e| e.2 == class)
            .map(|e| format!("{} {:.2}", e.0, e.1))
            .collect();
        let only = if at.len() == 1 { "only " } else { "" };
        let first = f.elements.first().map_or("", |e| e.0.as_str());
        *by.entry((class, format!("{only}{first}"))).or_insert(0.0) += km;
        if g.facts.ecology.len() < 100 {
            let parts: Vec<String> = f
                .pressures
                .iter()
                .map(|(n, s)| format!("{n} {:.0}%", 100.0 * s))
                .collect();
            let rest: Vec<String> = f
                .elements
                .iter()
                .filter(|e| e.2 != class)
                .map(|e| format!("{}:{}", e.0, e.2))
                .collect();
            println!(
                "    reach {u} {km:.1} km class {class} by [{}] terms [{}] barriers {} passes {} others [{}]",
                at.join("; "),
                parts.join(", "),
                f.barriers,
                f.fish_passes,
                rest.join(" ")
            );
        }
    }
    for ((class, element), km) in &by {
        println!(
            "    class {class} by {element}: {:.1} % of the length",
            100.0 * km / total
        );
    }
}

/// Columns of `UPSTREAM_RUNS_SERIES`.
const SERIES_HEADER: &str = "year,season,gdp_meur_year,potential_meur_year,household_requested_m3,household_delivered_m3,household_multiplier,electricity_demand_gwh,food_year,food_price_index,consumer_food_index,farm_income_index,temp_anomaly_k,heat_factor,restriction_saving,potential_factor,lost_capital_meur,shortage_scar,hdd_anomaly,cdd_anomaly,yield_anomaly,domestic_price_change";

/// One season of `UPSTREAM_RUNS_SERIES`.
fn series_line(o: &upstream_godot::actions::SeasonOutcome, g: &Game) -> String {
    use upstream_sim::water_use::allocate::Sector;
    let h = Sector::Household as usize;
    let st = &o.turn.state;
    let food = st.food.last();
    let heat = g.last_heat.unwrap_or_default();
    let l = &st.links;
    format!(
        "{},{},{:.3},{:.3},{:.0},{:.0},{:.6},{:.3},{},{:.6},{:.6},{:.6},{:.4},{:.6},{:.6},{:.6},{:.3},{:.6},{:.3},{:.3},{:.6},{:.6}",
        o.year,
        o.season.index(),
        o.turn.economy.gdp_meur_year,
        o.turn.economy.potential_meur_year,
        o.summary.requested_m3[h],
        o.summary.delivered_m3[h],
        o.turn.sim_inputs.demand_multiplier[h],
        st.energy.last().map_or(f64::NAN, |m| m.demand_gwh),
        food.map_or(0, |y| y.year),
        food.map_or(f64::NAN, |y| y.price_index),
        food.map_or(f64::NAN, |y| y.consumer_index),
        food.map_or(f64::NAN, |y| y.farm_income_index),
        heat.anomaly_k,
        heat.factor,
        upstream_game::links::conservation(st),
        l.potential_factor,
        l.lost_capital_meur,
        l.shortage_scar,
        o.summary.energy.hdd_anomaly,
        o.summary.energy.cdd_anomaly,
        food.map_or(f64::NAN, |y| y.yield_anomaly),
        food.map_or(f64::NAN, |y| y.domestic_price_change),
    )
}

/// Columns of `UPSTREAM_RUNS_ECONOMY`: money in million EUR, energy in GWh, prices in EUR/MWh; the figures from `active` on belong to the
/// economic model and are empty without it. `failed` counts named firms, `insolvency` and `births` are the means over the sections in percent a year; the `transport` figures are the lost value added,
/// the closures, the thousand t with a detour and without a way, the closures by cause, the snowfalls behind those for avalanche danger, the days of slow lines (all, by heat, by cold), and their cost in million EUR.
const ECONOMY_HEADER: &str = "year,season,gdp,potential,people,levy,tariff,sales,disaster_fund,mandatory,construction,maintenance,project_opex,other_cost,interest,debt,demand,price_index,price,thermal,net_import,unserved,network,network_energy,works,grants,outbreak,administration,research_staff,flood_repair,drought,supply_people,sewer_people,billed_m3,active,gap,gdp_factor,potential_factor,shock_direct,shock_loss,firm_effect,water_factor,electricity_factor,crisis,failed,insolvency,births,transport_loss,transport_closures,transport_detour_kt,transport_stopped_kt,transport_flood,transport_debris,transport_snow,transport_danger,transport_snowfalls,transport_slow_days,transport_heat_days,transport_cold_days,transport_delay,followed,followed_closed,followed_output,input_loss,named_loss,customer_most,turn_ms";

/// The firm network of a season (`economy2/chains.rs`): failed firms followed, the sum of their closed shares, their closed output
/// over that of the country, the loss by missing deliveries and the part of it named to a failed firm (both over the value added of
/// a season), and the largest share of a season that a customer with a link loses.
fn chain_cells(
    cfg: &upstream_game::data::Config,
    o: &upstream_godot::actions::SeasonOutcome,
) -> [f64; 6] {
    let (Some(model), Some(state), Some(report)) = (
        upstream_game::economy2::model(cfg),
        o.turn.state.economy2.as_ref(),
        o.turn.economy2.as_ref(),
    ) else {
        return [0.0; 6];
    };
    let followed = model.followed(state);
    let season = o.turn.economy.gdp_meur_year / 4.0;
    let losses = report.losses.as_ref();
    [
        followed.len() as f64,
        followed.iter().map(|x| x.1).sum(),
        followed.iter().map(|x| x.1 * x.2).sum(),
        losses.map_or(0.0, |l| l.causes()[upstream_game::economy2::shock::INPUT]) / season,
        losses.map_or(0.0, |l| l.firms.iter().map(|x| x.2).sum::<f64>()) / season,
        losses.map_or(0.0, |l| l.customers.iter().fold(0.0, |m, x| m.max(x.1))),
    ]
}

/// One season of `UPSTREAM_RUNS_SEDIMENT`, one line for each quantity and unit: `year,season,quantity,unit,value`. `ssc` is the mean of
/// the reach in mg/l, of the lake where there is one, `capacity` what a reservoir has left; the country (unit -1) has the mean of all units, the
/// messages on turbid water, the units with turbid days, these days and the cases of disease by drinking water.
fn sediment_lines(c: &Campaign, g: &Game, o: &upstream_godot::actions::SeasonOutcome) -> String {
    let mut out = String::new();
    let mut line = |quantity: &str, unit: i64, x: f64| {
        out.push_str(&format!(
            "{},{},{quantity},{unit},{x:.6}\n",
            o.year,
            o.season.index()
        ));
    };
    if let Some(r) = g.landscape.as_ref().and_then(|l| l.sediment_history.last()) {
        let n = r.ssc_mean_mg_l.len().max(1) as f64;
        line("ssc_all", -1, r.ssc_mean_mg_l.iter().sum::<f64>() / n);
        for (u, ssc) in r.ssc_mean_mg_l.iter().enumerate() {
            line("ssc", u as i64, *ssc);
            if let Some(x) = r.capacity_share[u] {
                line("capacity", u as i64, x);
            }
        }
    }
    let nodes = &c.scape.nodes;
    let turbid = o.messages.iter().filter(|m| m.kind == "turbidity").count();
    line("messages", -1, turbid as f64);
    let units = nodes.iter().filter(|n| n.days_turbid > 0).count();
    line("turbid_units", -1, units as f64);
    let days: f64 = nodes.iter().map(|n| f64::from(n.days_turbid)).sum();
    line("turbid_days", -1, days);
    line("cases", -1, nodes.iter().map(|n| n.cases).sum());
    let fails: f64 = nodes.iter().map(|n| f64::from(n.days_microbial_fail)).sum();
    line("microbial_days", -1, fails);
    out
}

/// One season of `UPSTREAM_RUNS_ECONOMY`.
fn economy_line(o: &upstream_godot::actions::SeasonOutcome) -> String {
    let (b, st) = (&o.turn.budget, &o.turn.state);
    let named = b.mandatory() + b.construction + b.maintenance + b.project_opex + b.interest;
    let m = st.energy.last();
    let h = m.and_then(|m| m.hourly.as_ref());
    let mut x = vec![
        o.turn.economy.gdp_meur_year,
        o.turn.economy.potential_meur_year,
        o.summary.population,
        b.tax_revenue,
        b.tariff_revenue,
        b.electricity_sales,
        b.disaster_fund,
        b.mandatory(),
        b.construction,
        b.maintenance,
        b.project_opex,
        b.cost() - named,
        b.interest,
        b.debt_after,
        m.map_or(f64::NAN, |m| m.demand_gwh),
        m.map_or(f64::NAN, |m| m.price_index),
        h.map_or(f64::NAN, |h| h.price_eur_mwh),
        m.map_or(f64::NAN, |m| m.thermal_gwh),
        m.map_or(f64::NAN, |m| m.net_imports_gwh),
        h.map_or(f64::NAN, |h| h.unserved_gwh),
        b.network_opex,
        b.network_energy,
        b.works_opex,
        b.grants,
        b.outbreak_response,
        b.administration,
        b.research_staff,
        b.flood_repair,
        b.drought_response,
        o.summary.costs.supply_connected,
        o.summary.costs.sewer_connected,
        o.summary.billed_m3(),
    ];
    if let Some(r) = &o.turn.economy2 {
        let mean = |v: &[(char, f64)]| v.iter().map(|x| x.1).sum::<f64>() / v.len().max(1) as f64;
        x.extend([
            f64::from(u8::from(r.active)),
            r.gap,
            r.gdp_factor,
            r.potential_factor,
            r.shock_direct,
            r.shock_loss,
            r.firm_effect,
            r.water_factor,
            r.electricity_factor,
            f64::from(u8::from(r.crisis)),
            r.failed.len() as f64,
            mean(&r.insolvencies),
            mean(&r.births),
            r.losses.as_ref().map_or(0.0, |l| {
                l.causes()[upstream_game::economy2::shock::TRANSPORT]
            }),
        ]);
        let t = r.transport.as_ref();
        x.extend([
            t.map_or(0.0, |t| t.closed.len() as f64),
            t.map_or(0.0, |t| t.detour_kt),
            t.map_or(0.0, |t| t.stopped_kt),
        ]);
        use upstream_game::economy2::transport::{closures::Cause, effect::TransportReport};
        for cause in [
            Cause::Flood,
            Cause::DebrisFlow,
            Cause::Snow,
            Cause::AvalancheDanger,
        ] {
            let of = |t: &TransportReport| t.closed.iter().filter(|c| c.cause == cause).count();
            x.push(t.map_or(0.0, |t| of(t) as f64));
        }
        x.push(t.map_or(0.0, |t| t.snowfalls().1 as f64));
        x.push(t.map_or(0.0, |t| t.slowed.iter().map(|s| s.days).sum()));
        for cause in [Cause::Heat, Cause::Cold] {
            let days = |t: &TransportReport| {
                let slow = t.slowed.iter().filter(|s| s.cause == cause);
                slow.map(|s| s.days).sum()
            };
            x.push(t.map_or(0.0, days));
        }
        x.push(t.map_or(0.0, |t| t.delay_meur));
    }
    let cells: Vec<String> = x.iter().map(|v| format!("{v:.6}")).collect();
    format!("{},{},{}", o.year, o.season.index(), cells.join(","))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = Path::new(&args[1]);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (kind, value) = args[2].split_once(':').expect("RUN is kind:value");
    let setup = match kind {
        "campaign" => RunSetup {
            end_year: value.parse().expect("end year"),
            ..RunSetup::default()
        },
        _ => RunSetup {
            mode: Mode::Scenario,
            scenario: value.to_string(),
            ..RunSetup::default()
        },
    };
    let setup = RunSetup {
        simple_elections: std::env::var_os("UPSTREAM_RUNS_SIMPLE").is_some(),
        ..setup
    };
    let strategy = Strategy {
        parts: args[3].split(',').map(str::to_string).collect(),
        laws: laws(),
    };
    let every: usize = std::env::var("UPSTREAM_RUNS_EVERY")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let seeds = args.get(4).cloned().unwrap_or_else(|| "1".into());
    for seed in seeds.split(',').map(|s| s.parse::<u64>().expect("seed")) {
        let t = std::time::Instant::now();
        let regions = std::env::var_os("UPSTREAM_RUNS_REGIONS")
            .map_or_else(|| root.join("regions"), std::path::PathBuf::from);
        let (mut c, mut g) =
            Campaign::load_run(dir, &regions, "austria", seed, &setup, &Progress::none())
                .expect("loads");
        let load = t.elapsed().as_secs_f64();
        let mut n = 0;
        let mut spent = 0.0;
        let mut series = std::env::var("UPSTREAM_RUNS_SERIES").ok().map(|p| {
            let mut out = String::from(SERIES_HEADER);
            out.push('\n');
            (format!("{p}-{seed}.csv"), out)
        });
        let mut economy = std::env::var("UPSTREAM_RUNS_ECONOMY")
            .ok()
            .map(|p| (format!("{p}-{seed}.csv"), format!("{ECONOMY_HEADER}\n")));
        let mut sediment = std::env::var("UPSTREAM_RUNS_SEDIMENT").ok().map(|p| {
            let header = String::from("year,season,quantity,unit,value\n");
            (format!("{p}-{seed}.csv"), header)
        });
        loop {
            strategy.play(&mut c, &mut g);
            let turn = std::time::Instant::now();
            if c.advance(&mut g).is_err() {
                break;
            }
            let turn_ms = turn.elapsed().as_secs_f64() * 1e3;
            n += 1;
            let o = c.last().expect("played");
            spent += o.turn.budget.construction;
            if let Some((_, out)) = series.as_mut() {
                out.push_str(&series_line(o, &g));
                out.push('\n');
            }
            if let Some((_, out)) = sediment.as_mut() {
                out.push_str(&sediment_lines(&c, &g, o));
            }
            if let Some((_, out)) = economy.as_mut() {
                out.push_str(&economy_line(o));
                if o.turn.economy2.is_some() {
                    for x in chain_cells(c.config(), o) {
                        out.push_str(&format!(",{x:.6}"));
                    }
                    out.push_str(&format!(",{turn_ms:.3}"));
                }
                out.push('\n');
            }
            if every > 0 && n % every == 0 {
                let s = c.run().state.samples.last().expect("recorded");
                println!(
                    "  {} {}: safe {:.3} served {:.3} delivered {:.3} ecology {:.3} debt {:.0} standing {:.0} approval {:.0} capital {:.0} deaths {:.2} floods {:.0} ice {:.0}",
                    s.season,
                    s.year,
                    s.safe_share,
                    s.served_share,
                    s.delivered_share,
                    s.ecology,
                    s.debt_meur,
                    s.standing,
                    s.approval,
                    c.state().political_capital,
                    s.deaths_per_100k,
                    s.flood_damage_meur,
                    s.glacier_km2
                );
                if std::env::var_os("UPSTREAM_RUNS_BUDGET").is_some() {
                    println!("    {:?}", c.last().expect("played").turn.budget);
                }
            }
        }
        if let Some((path, out)) = &economy {
            std::fs::write(path, out).expect("writes the economy series");
        }
        if let Some((path, out)) = &sediment {
            std::fs::write(path, out).expect("writes the sediment series");
        }
        if let Some((path, out)) = &series {
            std::fs::write(path, out).expect("writes the series");
        }
        if std::env::var_os("UPSTREAM_RUNS_NEWS").is_some() {
            for p in c.news_pages() {
                for h in p.ids.iter().filter_map(|id| c.news_headline(id)) {
                    println!("  {} {}: {h}", p.year, p.season.name());
                }
            }
        }
        if std::env::var_os("UPSTREAM_RUNS_REACHES").is_some() {
            print_reaches(&c, &g);
        }
        let run = c.run();
        let s = &run.state;
        let sc = modes::score(&run.tables.rules.scoring, &s.samples);
        let mean = |f: &dyn Fn(&modes::ScoreSample) -> f64| {
            s.samples.iter().map(f).sum::<f64>() / s.samples.len().max(1) as f64
        };
        let end = s.end.as_ref();
        println!(
            "{} {} {} seed {seed}: {} seasons to {} {:?} points {:.1} (safe {:.2} eco {:.2} debt {:.2} standing {:.2}) means safe {:.4} eco {:.3} debt/gdp {:.5} standing {:.1} approval {:.1} spent {:.0} laws {} [load {load:.0} s, play {:.0} s]",
            package_id(dir),
            args[2],
            args[3],
            n,
            s.samples.last().map_or(0, |x| x.year),
            end.map(|e| (e.lost.clone(), e.grade.clone(), e.won)),
            sc.points,
            sc.safe_water,
            sc.ecology,
            sc.debt,
            sc.standing,
            mean(&|x| x.safe_share),
            mean(&|x| x.ecology),
            mean(&|x| x.debt_meur / x.gdp_meur_year),
            mean(&|x| x.standing),
            mean(&|x| x.approval),
            spent,
            s.decisions.iter().filter(|d| d.kind == "law").count(),
            t.elapsed().as_secs_f64() - load
        );
        if setup.mode == Mode::Campaign {
            for c in &run.tables.rules.campaign {
                let k = s.samples.iter().filter(|x| x.year <= c.end_year).count();
                let x = modes::score(&run.tables.rules.scoring, &s.samples[..k]);
                println!("    to {}: {:.1} points", c.end_year, x.points);
            }
        }
        // Orders by kind: number and cost at the prices of the order, million EUR.
        for (from, to) in [(1950, 2027), (2028, 2050), (2051, 2075), (2076, 2100)] {
            let mut by = std::collections::BTreeMap::<&str, (usize, f64)>::new();
            for d in s.decisions.iter().filter(|d| d.kind == "build") {
                if (from..=to).contains(&d.year) {
                    let e = by.entry(d.id.as_str()).or_default();
                    *e = (e.0 + 1, e.1 + d.cost_meur);
                }
            }
            if !by.is_empty() {
                let v: Vec<_> = by
                    .iter()
                    .map(|(k, (n, x))| format!("{k} {n} {x:.0}"))
                    .collect();
                println!("    works {from}-{to}: {}", v.join(", "));
            }
        }
        if let Some(e) = c.state().elections.as_ref() {
            let own = s.samples.iter().filter(|x| !x.in_opposition).count();
            println!(
                "    water administration: {own} of {n} seasons, changes {}",
                e.office.changes.len().saturating_sub(1)
            );
            for away in [false, true] {
                let part: Vec<_> = s
                    .samples
                    .iter()
                    .filter(|x| x.in_opposition == away)
                    .collect();
                let of = |f: &dyn Fn(&modes::ScoreSample) -> f64| {
                    part.iter().map(|x| f(x)).sum::<f64>() / part.len().max(1) as f64
                };
                println!(
                    "    {}: {} seasons, safe {:.4} eco {:.3} debt/gdp {:.5}",
                    if away { "without" } else { "with" },
                    part.len(),
                    of(&|x| x.safe_share),
                    of(&|x| x.ecology),
                    of(&|x| x.debt_meur / x.gdp_meur_year)
                );
            }
        }
        let defeats: Vec<i32> = s
            .log
            .iter()
            .filter(|l| l.text.contains("Election lost"))
            .map(|l| l.year)
            .collect();
        let out = s.samples.iter().filter(|x| x.in_opposition).count();
        println!("    elections lost: {defeats:?}, {out} seasons in opposition");
        if let Some((_, e)) = c.elections() {
            let list = e.held.iter().filter(|h| h.area == 0);
            let v: Vec<String> = list
                .map(|h| {
                    let moved = 100.0 * (h.result[e.party] - h.before[e.party]);
                    format!("{} {moved:+.1} ({:+.1})", h.at.div_euclid(4), h.water)
                })
                .collect();
            println!(
                "    last elections, points of the player (of them water): {}",
                v.join(", ")
            );
        }
        if let Some((_, e)) = c.elections() {
            println!("    votes: soc chr nat eco lib com other new");
            for h in e.held.iter().filter(|h| h.area == 0) {
                let v: Vec<String> = h
                    .result
                    .iter()
                    .map(|x| format!("{:.1}", 100.0 * x))
                    .collect();
                println!("    votes {}: {}", h.at.div_euclid(4), v.join(" "));
            }
        }
        let p = &c.state().politics;
        if p.enabled {
            let mut seasons = std::collections::BTreeMap::new();
            for (i, t) in p.history.iter().enumerate() {
                let end = p.history.get(i + 1).map_or(c.state().season, |n| n.from);
                *seasons.entry(format!("{:?}", t.role)).or_insert(0) += end - t.from;
            }
            let count =
                |f: &dyn Fn(&politics::Fallen) -> bool| p.fallen.iter().filter(|x| f(x)).count();
            println!(
                "    seasons by role: {seasons:?}; laws repealed {} (yours {}), weakened {} (yours {}); bills passed by others still in force {:?}",
                count(&|x| x.repealed),
                count(&|x| x.repealed && x.yours),
                count(&|x| !x.repealed),
                count(&|x| !x.repealed && x.yours),
                p.government_laws
            );
            if std::env::var_os("UPSTREAM_RUNS_DEBRIEF").is_some() {
                let v = c.politics_view().expect("enabled");
                for l in v.governments.iter().chain(&v.fallen) {
                    println!("    {}: {}", l.when, l.text);
                }
                for l in s.log.iter().filter(|l| l.kind == "politics") {
                    println!("    {} {}: {}", l.season, l.year, l.text);
                }
            }
        }
        for o in end.map_or_else(
            || s.objectives(&run.tables, &run.package),
            |e| e.objectives.clone(),
        ) {
            println!(
                "    {} = {:?} target {} met {}",
                o.id, o.value, o.target, o.met
            );
        }
        if std::env::var_os("UPSTREAM_RUNS_DEBRIEF").is_some() {
            for d in &s.decisions {
                println!(
                    "    {} {} {} {:.1} MEUR {} in effect {} {:?}",
                    d.season, d.year, d.kind, d.cost_meur, d.text, d.in_effect, d.outcomes
                );
            }
            for x in g.climate.iter().flat_map(|c| c.summits()) {
                println!(
                    "    summit {}: pledge {:?} achieved {:?} standing {:.1} change {:?}",
                    x.year, x.pledge, x.achieved, x.reputation, x.standing_change
                );
            }
        }
    }
}
