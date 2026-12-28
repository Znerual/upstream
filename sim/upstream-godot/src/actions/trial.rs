//! What a planned work changes: the next seasons played twice from the state of now, without the work and with the work as if it
//! were finished today, under the same weather and the same chance (`docs/modules/actions.md`, "With and without the work").
//!
//! Both runs are copies ([`Campaign::fork`], `game/fork.rs`): nothing of the campaign changes. They are the whole game, water,
//! society and economy, not only the basin like the ensembles of the preview ghost ([`Campaign::preview`]).
//!
//! The course of the weather is a stretch of the record, never the one the campaign will get, and all draws of chance come from
//! streams of the trial. Every season starts the streams anew, so a draw more in one run cannot shift the chance of the
//! seasons after it: a difference between the runs is an effect of the work.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use upstream_game::{economy2::effect, modes::Prediction, rng};

use super::*;
use crate::game::fork::{Parts, Stretch};
use crate::knowledge_state::StationGain;

/// Seasons of a trial: a year, so that every season of the weather is in it once.
pub const SEASONS: usize = 4;
/// Courses of the weather a trial plays at most.
pub const COURSES: usize = 3;

/// What a quantity belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The unit the work is for.
    Here,
    /// The federal state around it (index into the tables of the economic model).
    State(usize),
    Country,
}

/// A quantity of the trial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    /// Direct damage of floods, million EUR.
    FloodDamage,
    /// People reached by a flood.
    FloodPeople,
    /// Highest and lowest daily flow of the river, m3/s.
    HighFlow,
    LowFlow,
    /// Share of the demand that was delivered, percent, and the water that was not, million m3.
    Delivered,
    Missing,
    /// Cases of waterborne illness; people with safe drinking water, percent.
    Illness,
    SafeWater,
    /// Share of the days on which the tap water met the guidelines, %.
    CleanDays,
    /// Mean nitrate-N and phosphorus of the river, mg/L, and its highest temperature, degrees C.
    Nitrate,
    Phosphorus,
    Warmest,
    /// Suspended sediment, mg/L.
    Silt,
    /// Electricity of the player's plants, GWh.
    Electricity,
    /// Repair of waterworks after ice jams, debris flows and avalanches, million EUR.
    HazardRepair,
    /// What the water fund has at the end of the trial, million EUR.
    Fund,
    /// Ecological status of the river, class 1 (high) to 5 (bad).
    RiverStatus,
    /// Output lost through floods, shortages and outages, million EUR; GDP or value added, million EUR a year.
    LostOutput,
    Gdp,
}

impl Quantity {
    const ALL: [Self; 19] = [
        Self::FloodDamage,
        Self::FloodPeople,
        Self::HighFlow,
        Self::LowFlow,
        Self::Delivered,
        Self::Missing,
        Self::Illness,
        Self::SafeWater,
        Self::CleanDays,
        Self::Nitrate,
        Self::Phosphorus,
        Self::Warmest,
        Self::Silt,
        Self::Electricity,
        Self::HazardRepair,
        Self::Fund,
        Self::RiverStatus,
        Self::LostOutput,
        Self::Gdp,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::FloodDamage => "flood_damage",
            Self::FloodPeople => "flood_people",
            Self::HighFlow => "high_flow",
            Self::LowFlow => "low_flow",
            Self::Delivered => "delivered",
            Self::Missing => "missing",
            Self::Illness => "illness",
            Self::SafeWater => "safe_water",
            Self::CleanDays => "clean_days",
            Self::Nitrate => "nitrate",
            Self::Phosphorus => "phosphorus",
            Self::Warmest => "warmest",
            Self::Silt => "silt",
            Self::Electricity => "electricity",
            Self::HazardRepair => "hazard_repair",
            Self::Fund => "fund",
            Self::RiverStatus => "river_status",
            Self::LostOutput => "lost_output",
            Self::Gdp => "gdp",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.id() == id)
    }

    /// Name and unit as the player reads them.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::FloodDamage => ("Flood damage", "million EUR"),
            Self::FloodPeople => ("People hit by floods", ""),
            Self::HighFlow => ("Highest flow of the river", "m3/s"),
            Self::LowFlow => ("Lowest flow of the river", "m3/s"),
            Self::Delivered => ("Water delivered", "% of the demand"),
            Self::Missing => ("Missing water", "million m3"),
            Self::Illness => ("Illness from the water", "cases"),
            Self::SafeWater => ("Safe drinking water", "% of the people"),
            Self::CleanDays => ("Tap water within the guidelines", "% of the days"),
            Self::Nitrate => ("Nitrate in the river", "mg N/l"),
            Self::Phosphorus => ("Phosphorus in the river", "mg/l"),
            Self::Warmest => ("Warmest river water", "°C"),
            Self::Silt => ("Suspended soil in the river", "mg/l"),
            Self::Electricity => ("Electricity of your plants", "GWh"),
            Self::HazardRepair => ("Repairs after natural hazards", "million EUR"),
            Self::Fund => ("Water fund at the end", "million EUR"),
            Self::RiverStatus => ("Status class of the river (1 best, 5 worst)", ""),
            Self::LostOutput => ("Lost output of the economy", "million EUR"),
            Self::Gdp => ("Economic output a year", "million EUR"),
        }
    }

    /// The map view, and its level, that the player needs to know the values themselves; `None`: they are in the season report.
    pub fn view(self) -> Option<(&'static str, u8)> {
        match self {
            Self::Illness => Some(("health", 2)),
            Self::CleanDays => Some(("quality", 1)),
            Self::Nitrate => Some(("nitrate", 1)),
            Self::Phosphorus => Some(("quality", 1)),
            Self::Warmest => Some(("watertemp", 1)),
            Self::Silt => Some(("sediment", 1)),
            Self::RiverStatus => Some(("ecology", 1)),
            _ => None,
        }
    }
}

/// What a trial is about.
#[derive(Clone, Debug, PartialEq)]
pub enum Subject {
    Work(Action),
    /// A law at a level or choice, as for `Campaign::plan_policy`.
    Law {
        id: String,
        level: f64,
        choice: Option<String>,
    },
}

/// From when on the run with the work has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Timing {
    /// As if it were finished, or the law in force and obeyed, on the first day.
    #[default]
    Finished,
    /// Ordered now, as the player would: with its building time and cost, or the delay of the law.
    Ordered,
}

/// A quantity without and with the work, one value per course of the weather.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub quantity: Quantity,
    pub place: Place,
    /// Whether the work is built for it.
    pub purpose: bool,
    pub without: Vec<f64>,
    pub with: Vec<f64>,
    /// The same season by season, by course and season; only for what the work is built for.
    pub seasons_without: Vec<Vec<f64>>,
    pub seasons_with: Vec<Vec<f64>>,
}

/// The flood of the design return period at the place of the work, computed from the damage rule alone (no run): what
/// protection is built for, which hardly ever comes in the seasons of a trial.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesignFlood {
    pub years: f64,
    pub flow_m3s: f64,
    /// Damage, million EUR, and people reached: `[without, with]`.
    pub damage_meur: [f64; 2],
    pub people: [f64; 2],
}

/// The result of a trial.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// First season played and the number of seasons.
    pub from: (Season, i32),
    pub seasons: usize,
    pub courses: usize,
    /// Construction, million EUR, its seasons, and the running cost, million EUR a year (`Quote`).
    pub capex_meur: f64,
    pub build_seasons: u32,
    pub running_meur_year: f64,
    pub rows: Vec<Row>,
    pub design_flood: Option<DesignFlood>,
    /// What the GDP has more with the work, by path, per course and season; empty without the economic model.
    pub gdp_parts: Vec<Vec<effect::Parts>>,
    /// The state around the place, for its name.
    pub state: Option<usize>,
}

/// Both runs of a trial, ready to be played on another thread.
pub struct Trial {
    plan: Plan,
    campaign: Campaign,
    /// The copies of the game, one per course of the weather.
    games: Vec<Game>,
    quote: (f64, u32, f64),
    /// Courses played at once after the first.
    at_once: usize,
}

/// Memory that two courses at once may take on a country package, and what must be left beside it, bytes.
const AT_ONCE_BYTES: u64 = 4_000_000_000;

/// Gives freed memory back to the system: glibc keeps what the ended threads of a trial had, up to 1 GB on a country package.
fn give_back_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: a function of glibc without conditions, safe to call from any thread.
        unsafe {
            malloc_trim(0);
        }
    }
}

/// What all runs of a trial share.
struct Plan {
    subject: Subject,
    timing: Timing,
    here: usize,
    state: Option<usize>,
    seasons: usize,
    seed: u64,
    /// Moves the chance of the economic model alone, to measure what it does to a difference (0: that of the trial).
    luck: u64,
}

/// What the player sees of a trial while it runs.
#[derive(Debug, Default)]
pub struct Watch {
    pub stop: AtomicBool,
    /// Seasons played, of all runs.
    pub played: AtomicUsize,
}

/// Quantities of one run at its end.
type Values = Vec<(Quantity, Place, f64)>;

/// A run at its end: all seasons together, every season, and the factors of its GDP (only with the economic model).
type Played = (Values, Vec<Values>, Vec<effect::Factors>);

/// Sums of one run.
#[derive(Clone, Debug, Default)]
struct Tally {
    seasons: f64,
    /// `[country, here]`.
    damage: [f64; 2],
    people: [f64; 2],
    asked: [f64; 2],
    given: [f64; 2],
    high: f64,
    low: Option<f64>,
    /// `[country, here]`.
    illness: [f64; 2],
    /// Days with and without compliant tap water here.
    days: [f64; 2],
    safe: f64,
    nitrate: f64,
    phosphorus: f64,
    warmest: Option<f64>,
    silt: Option<f64>,
    electricity: f64,
    hazard: f64,
    /// `[country, state]`, only with the economic model.
    lost: Option<[f64; 2]>,
    added: Option<[f64; 2]>,
}

impl Tally {
    fn add(
        &mut self,
        o: &SeasonOutcome,
        g: &Game,
        c: &Campaign,
        here: usize,
        state: Option<usize>,
    ) {
        self.seasons += 1.0;
        for f in &o.turn.floods {
            for k in 0..=usize::from(f.unit == here) {
                self.damage[k] += f.damage_meur;
                self.people[k] += f.people;
            }
        }
        self.asked[0] += o.summary.requested_m3.iter().sum::<f64>();
        self.given[0] += o.summary.delivered_m3.iter().sum::<f64>();
        if let Some(u) = o.supply.unit(here) {
            self.asked[1] += u.requested_m3;
            self.given[1] += u.delivered_m3;
        }
        for q in o
            .report
            .daily_unit_outflow_m3s
            .iter()
            .filter_map(|d| d.get(here))
        {
            self.high = self.high.max(*q);
            self.low = Some(self.low.map_or(*q, |l| l.min(*q)));
        }
        self.illness[0] += o.summary.health.cases;
        let nodes = g.landscape.as_ref().map(|l| &l.last_nodes);
        if let Some(n) = nodes.and_then(|n| n.get(here)) {
            self.illness[1] += n.cases;
            self.days[0] += f64::from(n.days_compliant);
            self.days[1] += f64::from(n.days);
        }
        self.safe += o.summary.health.safe_share;
        let at = |v: &[f64]| v.get(here).copied();
        self.nitrate += at(&o.report.unit_nitrate_n_mg_l).unwrap_or(0.0);
        self.phosphorus += at(&o.report.unit_phosphorus_mg_l).unwrap_or(0.0);
        if let Some(t) = at(&o.report.unit_temp_max_c) {
            self.warmest = Some(self.warmest.map_or(t, |w| w.max(t)));
        }
        if let Some(s) = at(&o.report.unit_ssc_mg_l) {
            self.silt = Some(self.silt.unwrap_or(0.0) + s);
        }
        self.electricity += o.summary.energy.player_plants_gwh;
        self.hazard += o
            .summary
            .costs
            .hazards
            .iter()
            .map(|h| h.repair_meur)
            .sum::<f64>();
        if let Some(r) = &o.turn.economy2 {
            let products = r.cells.len() / r.state_value_added.len().max(1);
            let lost = self.lost.get_or_insert_default();
            if let Some(l) = &r.losses {
                lost[0] += l.total_meur;
                lost[1] += l
                    .cells
                    .iter()
                    .filter(|(cell, _)| Some(cell / products.max(1)) == state)
                    .map(|(_, causes)| causes.iter().sum::<f64>())
                    .sum::<f64>();
            }
            let added = self.added.get_or_insert_default();
            added[0] += c.state.gdp_meur_year;
            added[1] += state
                .and_then(|s| r.state_value_added.get(s))
                .copied()
                .unwrap_or(0.0);
        }
    }

    fn values(&self, c: &Campaign, here: usize, state: Option<usize>, quality: bool) -> Values {
        use Place::{Country, Here, State};
        use Quantity as Q;
        let n = self.seasons.max(1.0);
        let share = |k: usize| {
            if self.asked[k] > 0.0 {
                100.0 * self.given[k] / self.asked[k]
            } else {
                100.0
            }
        };
        let mut v = vec![
            (Q::FloodDamage, Here, self.damage[1]),
            (Q::FloodDamage, Country, self.damage[0]),
            (Q::FloodPeople, Here, self.people[1]),
            (Q::FloodPeople, Country, self.people[0]),
            (Q::HighFlow, Here, self.high),
            (Q::LowFlow, Here, self.low.unwrap_or(0.0)),
            (Q::Delivered, Here, share(1)),
            (Q::Delivered, Country, share(0)),
            (Q::Missing, Here, (self.asked[1] - self.given[1]) / 1.0e6),
            (Q::Missing, Country, (self.asked[0] - self.given[0]) / 1.0e6),
        ];
        if quality {
            v.extend([
                (Q::Illness, Here, self.illness[1]),
                (Q::Illness, Country, self.illness[0]),
                (Q::SafeWater, Country, 100.0 * self.safe / n),
                (Q::Nitrate, Here, self.nitrate / n),
                (Q::Phosphorus, Here, self.phosphorus / n),
            ]);
            if self.days[1] > 0.0 {
                v.push((Q::CleanDays, Here, 100.0 * self.days[0] / self.days[1]));
            }
            v.extend(self.warmest.map(|t| (Q::Warmest, Here, t)));
        }
        v.extend(self.silt.map(|s| (Q::Silt, Here, s / n)));
        if let Some(class) = c.reach_class(here) {
            v.push((Q::RiverStatus, Here, f64::from(class)));
        }
        v.push((Q::Electricity, Country, self.electricity));
        v.push((Q::HazardRepair, Country, self.hazard));
        v.push((Q::Fund, Country, -c.state.debt_meur));
        if let Some(lost) = self.lost {
            v.extend(state.map(|s| (Q::LostOutput, State(s), lost[1])));
            v.push((Q::LostOutput, Country, lost[0]));
        }
        if let Some(added) = self.added {
            v.extend(state.map(|s| (Q::Gdp, State(s), added[1] / n)));
            v.push((Q::Gdp, Country, added[0] / n));
        }
        v
    }
}

fn find(v: &Values, quantity: Quantity, place: Place) -> Option<f64> {
    v.iter()
        .find(|(q, p, _)| (*q, *p) == (quantity, place))
        .map(|x| x.2)
}

/// Start of the targets of the predictions that come from a trial: "trial delivered here".
const TARGET: &str = "trial";

impl Outcome {
    /// What the trial expects of the quantities that the work is built for, season by season, for the debrief: the least, the
    /// middle and the largest value over the courses. `known` says whether the player can check a quantity.
    pub(crate) fn predictions(
        &self,
        here: usize,
        known: impl Fn(Quantity) -> bool,
    ) -> Vec<Prediction> {
        let codes = ["DJF", "MAM", "JJA", "SON"];
        let first = codes
            .iter()
            .position(|c| *c == self.from.0.code())
            .unwrap_or(0);
        self.rows
            .iter()
            .filter(|r| r.purpose && known(r.quantity))
            .map(|r| {
                let over = |list: &[Vec<f64>], pick: fn(&[f64]) -> f64| -> Vec<f64> {
                    let seasons = list.iter().map(Vec::len).min().unwrap_or(0);
                    (0..seasons)
                        .map(|k| {
                            let mut v: Vec<f64> = list.iter().map(|c| c[k]).collect();
                            v.sort_by(f64::total_cmp);
                            pick(&v)
                        })
                        .collect()
                };
                let (name, unit) = r.quantity.words();
                let country = r.place == Place::Country;
                let p50 = over(&r.seasons_with, |v| v[v.len() / 2]);
                Prediction {
                    label: if country {
                        format!("{name}, whole country")
                    } else {
                        name.into()
                    },
                    unit: unit.into(),
                    target: format!(
                        "{TARGET} {} {}",
                        r.quantity.id(),
                        if country { "country" } else { "here" }
                    ),
                    index: here,
                    factor: 1.0,
                    seasons: (0..p50.len())
                        .map(|k| codes[(first + k) % 4].to_string())
                        .collect(),
                    p05: over(&r.seasons_with, |v| v[0]),
                    p95: over(&r.seasons_with, |v| v[v.len() - 1]),
                    without_p50: over(&r.seasons_without, |v| v[v.len() / 2]),
                    p50,
                }
            })
            .collect()
    }
}

/// The quantities a work is built for, the first the most important.
fn purpose(subject: &Subject) -> &'static [(Quantity, bool)] {
    use Quantity as Q;
    let Subject::Work(action) = subject else {
        return &[];
    };
    // `true`: at the place of the work, `false`: in the country.
    match action {
        Action::Reservoir { .. }
        | Action::Wells { .. }
        | Action::Pipeline { .. }
        | Action::Desalination { .. }
        | Action::Recharge { .. }
        | Action::EmergencyPower { .. }
        | Action::ElevatedStorage { .. } => &[
            (Q::Delivered, true),
            (Q::Missing, true),
            (Q::Missing, false),
        ],
        Action::FloodProtection { .. } => &[(Q::FloodDamage, true), (Q::FloodPeople, true)],
        Action::Floodplain { .. } | Action::StormWater { .. } | Action::Wetland { .. } => &[
            (Q::FloodDamage, false),
            (Q::HighFlow, true),
            (Q::LowFlow, true),
        ],
        Action::SoilCare { .. } => &[(Q::HighFlow, true), (Q::Silt, true)],
        Action::Treatment { .. } => &[(Q::CleanDays, true), (Q::Illness, true)],
        Action::LandUse { .. } => &[(Q::HighFlow, true), (Q::LowFlow, true), (Q::Nitrate, true)],
        Action::Wastewater { .. } | Action::BufferStrip { .. } => {
            &[(Q::Phosphorus, true), (Q::Nitrate, true)]
        }
        Action::Hydropower { .. } | Action::PowerPark { .. } | Action::PumpedStorage { .. } => {
            &[(Q::Electricity, false)]
        }
        Action::HazardProtection { .. } => &[(Q::HazardRepair, false)],
        Action::FishPass { .. } | Action::RiverRestoration { .. } => &[(Q::RiverStatus, true)],
        Action::Station { .. } => &[],
    }
}

/// The parts of the game a work acts on beside the water balance.
fn parts(subject: &Subject) -> Parts {
    let Subject::Work(action) = subject else {
        return Parts {
            quality: false,
            natural: false,
        };
    };
    let river = matches!(
        action,
        Action::FishPass { .. } | Action::RiverRestoration { .. }
    );
    Parts {
        quality: river
            || matches!(
                action,
                Action::Treatment { .. }
                    | Action::Wastewater { .. }
                    | Action::BufferStrip { .. }
                    | Action::LandUse { .. }
            ),
        natural: river,
    }
}

impl Campaign {
    /// A copy for a trial run: no orders of the open plan, no explanations.
    fn fork(&self) -> Self {
        let mut c = self.clone();
        c.trial = true;
        c.plan_builds.clear();
        c.plan_policies.clear();
        c.plan_politics.clear();
        c.plan_research.clear();
        c.plan_maintenance = None;
        c.plan_diplomacy.clear();
        c.plan_removals.clear();
        c.history = None;
        c.preview_base = PreviewBase::default();
        c
    }

    /// Puts the work into the country as if its construction had just ended.
    fn finish_now(&mut self, game: &Game, action: &Action) -> Result<(), String> {
        self.plan(game, action.clone())?;
        let action = self.plan_builds.pop().expect("just planned");
        let length = match &action {
            Action::Pipeline { from, to, .. } => self.pipeline_length_km(*from, *to),
            _ => 0.0,
        };
        let mut order = action.build_order(&self.cfg, &self.params, length)?;
        order.units = self.retention_priced(&action, order.units);
        let uid = projects::start(&self.cfg, &mut self.state, &order)?;
        for p in self.state.projects.iter_mut().filter(|p| p.uid == uid) {
            p.phase = ProjectPhase::Operating;
        }
        // What is built counts as public water capital, as it does in the seasons of its construction (`turn.rs`).
        if let Some(def) = self.cfg.project(&order.project) {
            self.state.economy.water_capital_meur +=
                projects::capex_meur(def, order.units, order.length_km);
        }
        let ordered_season = self.state.season;
        self.meta.insert(
            uid,
            ProjectMeta {
                action,
                ordered_season,
            },
        );
        Ok(())
    }

    /// Puts the law into force, obeyed in full, without the delay of its passage.
    fn enforce_now(&mut self, id: &str, level: f64, choice: Option<&str>) -> Result<(), String> {
        self.state.policies = self.with_law(id, level, choice)?.policies;
        self.inputs = policy::sim_inputs(&self.cfg, &self.state);
        Ok(())
    }

    /// The chance of a season of a trial: the same in both runs, whatever happened before.
    pub(super) fn reseed(&mut self, seed: u64) {
        let mut s = seed ^ u64::from(self.state.season).rotate_left(32);
        self.state.rng = rng::next_u64(&mut s);
        self.state.politics.rng = rng::next_u64(&mut s);
        if let Some(e) = self.state.economy2.as_mut() {
            e.reseed(rng::next_u64(&mut s));
        }
        if let Some(card) = self.state.food.card.as_mut() {
            card.hide();
        }
    }

    /// Status class of the reach of a unit in the last season (1 high to 5 bad).
    fn reach_class(&self, unit: usize) -> Option<u8> {
        self.ecology
            .as_ref()?
            .classes
            .get(unit)?
            .map(|c| c.number())
    }

    /// The flood of the design return period at `unit` in the state of now, by the damage rule.
    fn design_flood(&self, game: &Game, unit: usize) -> Option<(f64, f64, f64, f64)> {
        let years = self.cfg.rules.flood.design_return_years;
        // A hair below, so that levees built for it hold.
        let flow = self.flood_statistics(unit)?.quantile(years * 0.999);
        let rows = self.demand_now(game);
        let mut peaks = vec![0.0; self.units];
        peaks[unit] = flow;
        let sites = self.flood_sites(&rows, &peaks, self.scale(&rows), self.game_year(game));
        let site = sites.iter().find(|s| s.unit == unit)?;
        let d = upstream_game::mandatory::flood_damage(&self.cfg, site, self.state.gdp_meur_year);
        Some((years, flow, d.damage_meur, d.people))
    }

    /// What a planned station would tell about the season just played.
    pub fn station_gain(&self, game: &Game, action: &Action) -> Result<Vec<StationGain>, String> {
        let Action::Station { type_id, unit } = action else {
            return Err("not a station".into());
        };
        self.quote(game, action)?;
        let truth = game
            .last_truth()
            .ok_or("play a season first: the station is compared with what was measured in it")?;
        let place = unit.map_or(Location::Basin, Location::Unit);
        let reference = unit.map(|u| self.mean_outflow_m3s[u]);
        game.knowledge
            .station_gain(truth, type_id, place, reference)
    }

    /// What the season just played (`last`) made of a prediction of a trial; `None` for another target.
    pub(super) fn trial_target(&self, game: &Game, target: &str, here: usize) -> Option<f64> {
        let mut words = target.split(' ');
        if words.next() != Some(TARGET) {
            return None;
        }
        let quantity = Quantity::from_id(words.next()?)?;
        let place = if words.next()? == "here" {
            Place::Here
        } else {
            Place::Country
        };
        let mut one = Tally::default();
        one.add(self.last.as_ref()?, game, self, here, None);
        find(&one.values(self, here, None, true), quantity, place)
    }

    /// Prepares the trial of `action` with up to `courses` courses of the weather. Reads the campaign and the game only.
    pub fn trial(&self, game: &Game, action: &Action, courses: usize) -> Result<Trial, String> {
        self.trial_of(game, &Subject::Work(action.clone()), courses)
    }

    /// [`Self::trial`] of a work or a law.
    pub fn trial_of(
        &self,
        game: &Game,
        subject: &Subject,
        courses: usize,
    ) -> Result<Trial, String> {
        let quote = match subject {
            Subject::Work(Action::Station { .. }) => {
                return Err(
                    "a station changes what you know about the water, not the water itself".into(),
                );
            }
            Subject::Work(action) => {
                let q = self.quote(game, action)?;
                (q.capex_meur, q.build_seasons, q.running_meur_year)
            }
            Subject::Law { id, level, choice } => {
                let (_, delay, _) = self.quote_policy(id, *level, choice.as_deref())?;
                (0.0, delay, 0.0)
            }
        };
        let last = game.climate.as_ref().map(|c| c.last_playable_year());
        let now = game.current_date().ok_or("the forcing series has ended")?;
        let seasons = (1..=SEASONS)
            .rev()
            .find(|n| {
                let d = crate::game::fork::seasons_after(now, n - 1);
                last.is_none_or(|y| d.season_year() <= y)
            })
            .ok_or("the simulated climate ends here")?;
        let mut seed = self.params.preview.seed ^ self.state.rng ^ TRIAL_STREAM;
        let mut free = game.stretches(seasons);
        let mut chosen: Vec<Stretch> = Vec::new();
        while chosen.len() < courses && !free.is_empty() {
            let k = (rng::next_f64(&mut seed) * free.len() as f64) as usize;
            chosen.push(free.swap_remove(k.min(free.len() - 1)));
        }
        if chosen.is_empty() {
            return Err("the weather record is too short for a preview".into());
        }
        let games = chosen
            .into_iter()
            .map(|s| game.fork(s, seasons, parts(subject)))
            .collect::<Result<Vec<_>, _>>()?;
        // A law has no place: its trial has the rows of the country only.
        let (here, placed) = match subject {
            Subject::Work(Action::Pipeline { to, .. }) => (*to, true),
            Subject::Work(a) => (a.site_unit().ok_or("the work has no place")?, true),
            Subject::Law { .. } => (0, false),
        };
        let state = upstream_game::economy2::model(&self.cfg)
            .filter(|_| placed)
            .and_then(|m| m.unit_states(self.units).get(here).copied().flatten());
        Ok(Trial {
            plan: Plan {
                subject: subject.clone(),
                timing: Timing::default(),
                here,
                state,
                seasons,
                seed,
                luck: 0,
            },
            campaign: {
                let mut c = self.fork();
                // Without its reference the status of the rivers cannot be scored.
                c.ecology = c.ecology.filter(|_| parts(subject).natural);
                c
            },
            games,
            quote,
            at_once: std::thread::available_parallelism().map_or(1, |n| (n.get() / 4).max(1)),
        })
    }
}

/// Stream of the random numbers of the trials.
const TRIAL_STREAM: u64 = 0x7472_6961_6C00_0001;

impl Trial {
    /// With `free` bytes of memory left in the machine: one course after the other when they are few. The result is the same.
    pub fn with_memory(mut self, free: u64) -> Self {
        if free < AT_ONCE_BYTES {
            self.at_once = 1;
        }
        self
    }

    /// The work ordered now instead of finished.
    pub fn as_ordered(mut self) -> Self {
        self.plan.timing = Timing::Ordered;
        self
    }

    /// Another chance for the economic model in both runs; water, floods and politics keep theirs.
    pub fn with_luck(mut self, luck: u64) -> Self {
        self.plan.luck = luck;
        self
    }

    /// The unit the work is for.
    pub fn here(&self) -> usize {
        self.plan.here
    }

    /// Runs and seasons in all, for the progress.
    pub fn steps(&self) -> usize {
        2 * self.games.len() * self.plan.seasons
    }

    /// Plays both runs of every course, each on a thread of its own, and hands every new state of the result to `show`: after the
    /// first course, which has the machine for itself, and after the others.
    pub fn play(
        mut self,
        watch: &Watch,
        mut show: impl FnMut(&Outcome),
    ) -> Result<Outcome, String> {
        let first = self.games[0].current_date().ok_or("no weather")?;
        let courses = self.games.len();
        let wanted = purpose(&self.plan.subject);
        let law = matches!(self.plan.subject, Subject::Law { .. });
        let rank = |r: &Row| {
            wanted
                .iter()
                .position(|w| *w == (r.quantity, r.place == Place::Here))
                .unwrap_or(wanted.len())
        };
        let mut out = Outcome {
            from: (first.season(), first.season_year()),
            seasons: self.plan.seasons,
            courses,
            capex_meur: self.quote.0,
            build_seasons: self.quote.1,
            running_meur_year: self.quote.2,
            rows: Vec::new(),
            design_flood: self.design_floods()?,
            gdp_parts: Vec::new(),
            state: self.plan.state,
        };
        let mut next = 0;
        while next < courses {
            let batch = if next == 0 { 1 } else { self.at_once };
            let end = (next + batch).min(courses);
            let games: Vec<Game> = self.games.drain(..batch.min(courses - next)).collect();
            let results: Vec<Result<Played, String>> = std::thread::scope(|s| {
                let mut hands = Vec::new();
                for (k, g) in (next..end).zip(games) {
                    let (plan, copy) = (&self.plan, g.copy());
                    let (a, b) = (self.campaign.clone(), self.campaign.clone());
                    hands.push(s.spawn(move || plan.run(copy, a, k, false, watch)));
                    hands.push(s.spawn(move || plan.run(g, b, k, true, watch)));
                }
                let stopped = |_| Err("the preview stopped with an internal error".to_string());
                hands
                    .into_iter()
                    .map(|h| h.join().unwrap_or_else(stopped))
                    .collect()
            });
            let results = results.into_iter().collect::<Result<Vec<_>, _>>()?;
            for pair in results.chunks(2) {
                if !pair[0].2.is_empty() {
                    let both = pair[0].2.iter().zip(&pair[1].2);
                    out.gdp_parts.push(both.map(|(a, b)| a.parts(b)).collect());
                }
                for (i, (quantity, place, value)) in pair[0].0.iter().enumerate() {
                    if out.rows.len() == i {
                        out.rows.push(Row {
                            quantity: *quantity,
                            place: *place,
                            purpose: wanted.contains(&(*quantity, *place == Place::Here)),
                            without: Vec::new(),
                            with: Vec::new(),
                            seasons_without: Vec::new(),
                            seasons_with: Vec::new(),
                        });
                    }
                    let row = &mut out.rows[i];
                    row.without.push(*value);
                    row.with.push(pair[1].0[i].2);
                    if row.purpose {
                        let of = |seasons: &[Values]| {
                            seasons
                                .iter()
                                .filter_map(|v| find(v, *quantity, *place))
                                .collect()
                        };
                        row.seasons_without.push(of(&pair[0].1));
                        row.seasons_with.push(of(&pair[1].1));
                    }
                }
            }
            next = end;
            let mut shown = out.clone();
            shown.rows.retain(|r| !law || r.place == Place::Country);
            shown.rows.sort_by_key(rank);
            show(&shown);
        }
        out.rows.retain(|r| !law || r.place == Place::Country);
        out.rows.sort_by_key(rank);
        drop(self);
        give_back_memory();
        Ok(out)
    }

    /// The design flood without and with the work, only for works that protect a place.
    fn design_floods(&self) -> Result<Option<DesignFlood>, String> {
        let Subject::Work(action @ Action::FloodProtection { .. }) = &self.plan.subject else {
            return Ok(None);
        };
        let g = &self.games[0];
        let mut with = self.campaign.clone();
        with.finish_now(g, action)?;
        Ok(self
            .campaign
            .design_flood(g, self.plan.here)
            .zip(with.design_flood(g, self.plan.here))
            .map(|((years, flow_m3s, d0, p0), (_, _, d1, p1))| DesignFlood {
                years,
                flow_m3s,
                damage_meur: [d0, d1],
                people: [p0, p1],
            }))
    }
}

impl Plan {
    /// The seasons of course `k`, with the work or without it.
    fn run(
        &self,
        mut g: Game,
        mut c: Campaign,
        k: usize,
        work: bool,
        watch: &Watch,
    ) -> Result<Played, String> {
        if work {
            match (&self.subject, self.timing) {
                (Subject::Work(a), Timing::Finished) => c.finish_now(&g, a)?,
                (Subject::Work(a), Timing::Ordered) => {
                    c.plan(&g, a.clone())?;
                }
                (Subject::Law { id, level, choice }, Timing::Finished) => {
                    c.enforce_now(id, *level, choice.as_deref())?;
                }
                (Subject::Law { id, level, choice }, Timing::Ordered) => {
                    c.plan_policy(id, *level, choice.as_deref())?;
                }
            }
        }
        let quality = parts(&self.subject).quality;
        let mut t = Tally::default();
        let mut seasons = Vec::new();
        let mut factors = Vec::new();
        for _ in 0..self.seasons {
            if watch.stop.load(Ordering::Relaxed) {
                return Err("stopped".into());
            }
            let seed = self.seed ^ (k as u64).rotate_left(48);
            c.reseed(seed);
            if let Some(e) = c.state.economy2.as_mut().filter(|_| self.luck != 0) {
                let mut s = seed ^ self.luck ^ u64::from(c.state.season).rotate_left(32);
                e.reseed(rng::next_u64(&mut s));
            }
            c.advance(&mut g)?;
            let o = c.last.take().expect("a season was played");
            t.add(&o, &g, &c, self.here, self.state);
            let mut one = Tally::default();
            one.add(&o, &g, &c, self.here, self.state);
            seasons.push(one.values(&c, self.here, self.state, quality));
            if let Some(r) = &o.turn.economy2 {
                factors.push(effect::Factors::of(&c.cfg, &c.state, r));
            }
            c.last = Some(o);
            watch.played.fetch_add(1, Ordering::Relaxed);
        }
        let all = t.values(&c, self.here, self.state, quality);
        Ok((all, seasons, factors))
    }
}
