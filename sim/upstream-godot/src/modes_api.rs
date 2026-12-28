//! Modes in the front end: the choice on the start screen (`frontend/scripts/mode_screen.gd`),
//! objective and progress (`hud.gd`), sandbox levers and the debrief (`debrief.gd`). Rules in
//! `upstream_game::modes`, texts in `actions::debrief`.

use std::path::Path;

use godot::prelude::*;
use upstream_game::modes::{
    self, EconomyModel, Mode, ModeTables, ObjectiveState, Phase, RunSetup, SandboxLevers,
};
use upstream_sim::amoc::Collapse;

use crate::actions::{debrief, run};
use crate::actions_api::UpstreamActions;
use crate::climate_game::amoc::AmocModel;

fn g(s: &str) -> GString {
    GString::from(s)
}

fn lines(v: &[String]) -> PackedStringArray {
    v.iter().map(|s| g(s)).collect()
}

fn text(d: &VarDictionary, key: &str) -> String {
    d.get(key)
        .and_then(|v| v.try_to::<GString>().ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn number(d: &VarDictionary, key: &str) -> Option<f64> {
    d.get(key).and_then(|v| {
        v.try_to::<f64>()
            .ok()
            .or_else(|| v.try_to::<i64>().ok().map(|i| i as f64))
    })
}

fn flag(d: &VarDictionary, key: &str) -> bool {
    d.get(key)
        .and_then(|v| v.try_to::<bool>().ok())
        .unwrap_or(false)
}

fn levers_of(d: &VarDictionary) -> SandboxLevers {
    SandboxLevers {
        warming_k: number(d, "warming_k").unwrap_or(0.0),
        emissions_path: text(d, "emissions_path"),
        demand_factor: number(d, "demand_factor").unwrap_or(1.0),
        free_money: flag(d, "free_money"),
        free_capital: flag(d, "free_capital"),
        all_knowledge: flag(d, "all_knowledge"),
        // A missing year or strength is zero, which the rules replace by their default.
        amoc: flag(d, "amoc").then(|| Collapse {
            onset_year: number(d, "amoc_year").unwrap_or(0.0) as i32,
            strength: number(d, "amoc_strength").unwrap_or(0.0),
        }),
    }
}

fn levers_dict(l: &SandboxLevers) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("warming_k", l.warming_k);
    d.set("emissions_path", &g(&l.emissions_path));
    d.set("demand_factor", l.demand_factor);
    d.set("free_money", l.free_money);
    d.set("free_capital", l.free_capital);
    d.set("all_knowledge", l.all_knowledge);
    d.set("amoc", l.amoc.is_some());
    if let Some(c) = l.amoc {
        d.set("amoc_year", i64::from(c.onset_year));
        d.set("amoc_strength", c.strength);
    }
    d
}

/// The lever of the Atlantic circulation: `year_default`, `year_last`, `strength_min`,
/// `strength_max`, `strength_default`, `decline_years`, `probability`. Empty for a region without a pattern.
fn amoc_ranges(model: Option<&AmocModel>) -> VarDictionary {
    let mut d = VarDictionary::new();
    if let Some(m) = model {
        let l = &m.rules.lever;
        d.set("year_default", i64::from(l.year_default));
        d.set("year_last", i64::from(l.year_last));
        d.set("strength_min", l.strength_min);
        d.set("strength_max", l.strength_max);
        d.set("strength_default", l.strength_default);
        d.set("decline_years", m.rules.decline_years.value);
        d.set("probability", &g(&l.probability));
    }
    d
}

fn sandbox_ranges(b: &modes::SandboxRules) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("warming_min_k", b.warming_min_k);
    d.set("warming_max_k", b.warming_max_k);
    d.set("demand_min", b.demand_min);
    d.set("demand_max", b.demand_max);
    d
}

fn mode_id(m: Mode) -> &'static str {
    match m {
        Mode::Campaign => "campaign",
        Mode::Scenario => "scenario",
        Mode::Sandbox => "sandbox",
    }
}

fn objective_dicts(list: &[ObjectiveState], tables: &ModeTables, scenario: &str) -> VarArray {
    let quantity = |id: &str| {
        tables
            .scenario(scenario)
            .and_then(|s| s.objective.iter().find(|o| o.id == id))
            .map(|o| o.quantity)
    };
    list.iter()
        .map(|o| {
            let mut d = VarDictionary::new();
            d.set("id", &g(&o.id));
            d.set("text", &g(&o.text));
            d.set("met", o.met);
            d.set("known", o.value.is_some());
            let value = o
                .value
                .zip(quantity(&o.id))
                .map_or("no value yet".to_string(), |(v, q)| {
                    modes::target_text(q, v)
                });
            d.set("value", &g(&value));
            d.to_variant()
        })
        .collect()
}

#[godot_api(secondary)]
impl UpstreamActions {
    /// What the start screen offers for the package in `dir`: `campaigns` (`end_year`, `name`,
    /// `note`), `scenarios` (`id`, `title`, `start_year`, `end_year`, `briefing`, `task`,
    /// `objectives`, `sources` with `text` and `url`, `blocked`: empty or why not), `sandbox`
    /// (ranges, `paths`, `note`), `economy` (`offered`: the region has the economic model; `missing`: empty or why this
    /// package cannot run it), `first_year` and `available` (false for a
    /// landscape package without people). `error` is set when the tables cannot be read.
    #[func]
    fn modes_info(&self, dir: GString, regions_dir: GString, region: GString) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (dir, regions) = (dir.to_string(), regions_dir.to_string());
        let regions = Path::new(&regions);
        let tables =
            match ModeTables::load(&regions.join("common"), &regions.join(region.to_string())) {
                Ok(t) => t,
                Err(e) => {
                    d.set("error", &g(&e));
                    return d;
                }
            };
        let dir = Path::new(&dir);
        // A landscape package has no people and no water demand.
        d.set("available", dir.join("demand").is_dir());
        let package = run::package_id(dir);
        let first_year = std::fs::read_to_string(dir.join("basin.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v["first_date"].as_str()?.get(..4)?.parse::<i64>().ok())
            .unwrap_or(0);
        d.set("first_year", first_year);
        let campaigns: VarArray = tables
            .rules
            .campaign
            .iter()
            .filter(|c| i64::from(c.end_year) > first_year)
            .map(|c| {
                let mut e = VarDictionary::new();
                e.set("end_year", i64::from(c.end_year));
                e.set("name", &g(&c.name));
                e.set("note", &g(&c.note));
                e.to_variant()
            })
            .collect();
        d.set("campaigns", &campaigns);
        let scenarios: VarArray = tables
            .scenarios
            .iter()
            .map(|s| {
                let mut e = VarDictionary::new();
                e.set("id", &g(&s.id));
                e.set("title", &g(&s.title));
                e.set("start_year", i64::from(s.start_year));
                e.set("end_year", i64::from(s.end_year));
                e.set("briefing", &g(s.briefing.trim()));
                e.set("task", &g(&s.task));
                e.set("blocked", &g(&run::scenario_blocked(s, dir)));
                let goals: Vec<String> = s
                    .objective
                    .iter()
                    .filter_map(|o| {
                        let p = s
                            .package
                            .iter()
                            .find(|p| p.id == package)
                            .or_else(|| s.package.first())?;
                        Some(o.evaluate(&[], *p.target.get(&o.id)?).text)
                    })
                    .collect();
                e.set("objectives", &lines(&goals));
                let sources: VarArray = s
                    .source
                    .iter()
                    .map(|x| {
                        let mut y = VarDictionary::new();
                        y.set("text", &g(&x.text));
                        y.set("url", &g(&x.url));
                        y.to_variant()
                    })
                    .collect();
                e.set("sources", &sources);
                e.to_variant()
            })
            .collect();
        d.set("scenarios", &scenarios);
        let b = &tables.rules.sandbox;
        let mut s = sandbox_ranges(b);
        s.set("note", &g(&b.note));
        match AmocModel::load(regions, &region.to_string()) {
            Ok(m) => s.set("amoc", &amoc_ranges(m.as_ref())),
            Err(e) => {
                d.set("error", &g(&e));
                return d;
            }
        }
        s.set("last_year", i64::from(tables.rules.free_play.last_year));
        let paths: VarArray = b
            .path
            .iter()
            .filter(|p| {
                dir.join("climate")
                    .join(crate::climate_game::scenario_file(&p.id))
                    .exists()
            })
            .map(|p| {
                let mut y = VarDictionary::new();
                y.set("id", &g(&p.id));
                y.set("name", &g(&p.name));
                y.to_variant()
            })
            .collect();
        s.set("paths", &paths);
        d.set("sandbox", &s);
        match run::economy_offer(regions, &region.to_string(), dir) {
            Ok((offered, missing)) => {
                let mut e = VarDictionary::new();
                e.set("offered", offered);
                e.set("missing", &g(missing));
                d.set("economy", &e);
            }
            Err(e) => d.set("error", &g(&e)),
        }
        d
    }

    /// Chooses the mode of the next load: `mode` (`campaign`, `scenario`, `sandbox`),
    /// `end_year` (campaign, 0: the longest), `scenario` (id), and for the sandbox `warming_k`,
    /// `emissions_path`, `demand_factor`, `free_money`, `free_capital`, `all_knowledge`, `amoc`
    /// (a collapse of the Atlantic circulation), `amoc_year`, `amoc_strength` (share lost, 0 to 1).
    /// `simple_elections`: no camps, programmes and coalitions. `economy`: the economic model, on when missing.
    /// `party` with elections of real parties: "" (the party of the head of government), a camp (`soc`), `split:CAMP` or `outside`, the
    /// last two with `party_name`.
    /// Returns "" or why the choice is not valid; the load checks it against the package.
    #[func]
    fn configure_run(&mut self, d: VarDictionary) -> GString {
        let mode = match text(&d, "mode").as_str() {
            "" | "campaign" => Mode::Campaign,
            "scenario" => Mode::Scenario,
            "sandbox" => Mode::Sandbox,
            other => return g(&format!("unknown mode {other}")),
        };
        self.setup = RunSetup {
            mode,
            scenario: text(&d, "scenario"),
            start_year: None,
            end_year: number(&d, "end_year").unwrap_or(0.0) as i32,
            seed: 0,
            levers: levers_of(&d),
            simple_elections: flag(&d, "simple_elections"),
            party: crate::elections_api::choice(&text(&d, "party"), &text(&d, "party_name")),
            economy: EconomyModel::from_on(!d.contains_key("economy") || flag(&d, "economy")),
        };
        GString::new()
    }

    /// Mode and progress for the HUD: `mode`, `title`, `task`, `phase` (`playing`, `ended`,
    /// `free_play`), `start_year`, `end_year`, `progress` (0 to 1), `seasons_left`, `scored`,
    /// `points`, `in_opposition`, `next_election_year` (0: none), `objectives` (`text`, `value`,
    /// `met`, `known`), `levers` and `sandbox` (their ranges). Empty
    /// without a campaign.
    #[func]
    fn run_status(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(c) = self.campaign.as_ref() else {
            return d;
        };
        let r = c.run();
        let s = &r.state;
        d.set("mode", mode_id(s.setup.mode));
        let sc = r.scenario();
        d.set("title", &g(sc.map_or("", |s| s.title.as_str())));
        d.set("task", &g(sc.map_or("", |s| s.task.as_str())));
        d.set(
            "phase",
            match s.phase {
                Phase::Playing => "playing",
                Phase::Ended => "ended",
                Phase::FreePlay => "free_play",
            },
        );
        let start = c.config().country.country.start_year;
        d.set("start_year", i64::from(start));
        d.set("end_year", i64::from(s.setup.end_year));
        let total = ((s.setup.end_year - start + 1) * 4 - 1).max(1);
        let played = s.samples.len() as f64;
        d.set("progress", (played / f64::from(total)).clamp(0.0, 1.0));
        d.set("seasons_left", i64::from(total) - s.samples.len() as i64);
        d.set("scored", s.scored());
        d.set("no_loss", s.no_loss());
        d.set("in_opposition", c.state().in_opposition());
        d.set("role", crate::politics_api::role_id(c.state()));
        // With real parties the player runs the water administration only while the own party governs.
        d.set("administers", c.in_office());
        d.set("simple_elections", s.setup.simple_elections);
        d.set(
            "next_election_year",
            i64::from(c.next_election_year().unwrap_or(0)),
        );
        d.set(
            "points",
            modes::score(&r.tables.rules.scoring, &s.samples).points,
        );
        let list = s.objectives(&r.tables, &r.package);
        d.set(
            "objectives",
            &objective_dicts(&list, &r.tables, &s.setup.scenario),
        );
        d.set("levers", &levers_dict(&s.setup.levers));
        let mut ranges = sandbox_ranges(&r.tables.rules.sandbox);
        let sim = self.sim.as_ref().map(|s| s.bind());
        let game = sim.as_ref().and_then(|s| s.game.as_ref());
        let climate = game.and_then(|g| g.climate.as_ref());
        ranges.set("amoc", &amoc_ranges(climate.and_then(|c| c.amoc_model())));
        let coming = game.and_then(|g| g.current_date());
        ranges.set(
            "coming_year",
            i64::from(coming.map_or(s.setup.end_year, |d| d.season_year())),
        );
        ranges.set("amoc_begun", climate.is_some_and(|c| c.collapse_begun()));
        d.set("sandbox", &ranges);
        d
    }

    /// Changes the sandbox levers from the next season on (keys as in `configure_run`; the
    /// emissions path and the knowledge stay). False outside the sandbox.
    #[func]
    fn set_sandbox_levers(&mut self, d: VarDictionary) -> bool {
        self.with(|c, game| c.set_levers(game, &levers_of(&d)))
            .unwrap_or(false)
    }

    /// Goes on after a completed run: no loss and no score. Returns "" or why not.
    #[func]
    fn continue_free_play(&mut self) -> GString {
        match self.with(|c, game| c.continue_free_play(game)) {
            Some(Ok(())) => GString::new(),
            Some(Err(e)) => g(&e),
            None => g("not loaded"),
        }
    }

    /// The debrief of a run, also while it goes on: `ended`, `lost` (cause id or ""), `won`,
    /// `headline`, `opposition_seasons`, with real parties `office` (`yours`, `seasons` and the means `safe_percent`, `ecology`,
    /// `debt_percent` of the seasons with and without the water administration), `causes` (lines), `events` (`when`, `kind`, `text`), `points`, `grade`,
    /// `grade_text`, `passive_points` and `played_points` (the measured runs of the grade, only
    /// for campaigns), `components` (`name`, `value` 0 to 1, `weight`, `points`, `detail`),
    /// `series` (per season: `t`, `safe_percent`, `ecology`, `debt_percent`, `standing`,
    /// `approval`), `decisions` (`when`, `kind`, `text`, `cost_meur`, `in_effect`, `previewed`,
    /// `outcomes` with `label`, `unit`, `when`, `p05`, `p50`, `p95`, `without`, `actual`,
    /// `inside`: per quantity the season in which the most was expected), `violations` (lines), `objectives`.
    #[func]
    fn debrief(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(c) = self.campaign.as_ref() else {
            return d;
        };
        let r = c.run();
        let s = &r.state;
        d.set("mode", mode_id(s.setup.mode));
        d.set("ended", s.end.is_some());
        d.set("title", &g(r.scenario().map_or("", |x| x.title.as_str())));
        d.set("headline", &g(&debrief::headline(s)));
        d.set("causes", &lines(&debrief::cause_chain(s, &r.tables)));
        let end = s.end.as_ref();
        d.set("lost", &g(end.map_or("", |e| e.lost.as_str())));
        d.set("won", end.is_some_and(|e| e.won));
        let rules = &r.tables.rules;
        let score = end.map_or_else(|| modes::score(&rules.scoring, &s.samples), |e| e.score);
        d.set("points", score.points);
        let out = s.samples.iter().filter(|x| x.in_opposition).count();
        d.set("opposition_seasons", out as i64);
        if c.state().elections.is_some() {
            let parts: VarArray = [false, true]
                .iter()
                .filter_map(|away| {
                    let list = s.samples.iter().filter(|x| x.in_opposition == *away);
                    let n = list.clone().count();
                    let mean = |f: &dyn Fn(&modes::ScoreSample) -> f64| {
                        list.clone().map(f).sum::<f64>() / n.max(1) as f64
                    };
                    (n > 0).then(|| {
                        let mut e = VarDictionary::new();
                        e.set("yours", !away);
                        e.set("seasons", n as i64);
                        e.set("safe_percent", 100.0 * mean(&|x| x.safe_share));
                        e.set("ecology", mean(&|x| x.ecology));
                        e.set(
                            "debt_percent",
                            100.0 * mean(&|x| x.debt_meur / x.gdp_meur_year),
                        );
                        e.to_variant()
                    })
                })
                .collect();
            d.set("office", &parts);
        }
        crate::politics_api::history(&mut d, c);
        if let Some(gr) = end.and_then(|e| rules.grade.iter().find(|x| x.id == e.grade)) {
            d.set("grade", &g(&gr.name));
            d.set("grade_text", &g(&gr.text));
        }
        if s.setup.mode == Mode::Campaign {
            let f = r.tables.reference(&r.package, s.setup.end_year);
            d.set("passive_points", f.passive);
            d.set("played_points", f.played);
        }
        let events: VarArray = debrief::key_events(s, 14)
            .iter()
            .map(|l| {
                let mut e = VarDictionary::new();
                e.set("when", &g(&debrief::when(&l.season, l.year)));
                e.set("kind", &g(&l.kind));
                e.set("text", &g(&l.text));
                e.to_variant()
            })
            .collect();
        d.set("events", &events);
        let w = &rules.scoring;
        let n = s.samples.len().max(1) as f64;
        let mean =
            |f: &dyn Fn(&modes::ScoreSample) -> f64| s.samples.iter().map(f).sum::<f64>() / n;
        let last = s.samples.last().cloned().unwrap_or_default();
        let components: VarArray = [
            (
                "Safe drinking water",
                score.safe_water,
                w.weight_safe_water,
                format!(
                    "{:.1} million person-years; {:.1} % of the people on average",
                    s.safe_person_years() / 1.0e6,
                    100.0 * mean(&|x| x.safe_share)
                ),
            ),
            (
                "Living rivers",
                score.ecology,
                w.weight_ecology,
                format!("ecology index {:.2} on average", mean(&|x| x.ecology)),
            ),
            (
                "Sound finances",
                score.debt,
                w.weight_debt,
                if last.debt_meur > 0.0 {
                    format!("{:.0} million EUR of debt at the end", last.debt_meur)
                } else {
                    format!("{:.0} million EUR in reserve at the end", -last.debt_meur)
                },
            ),
            (
                "Standing abroad",
                score.standing,
                w.weight_standing,
                format!("{:.0} of 100 on average", mean(&|x| x.standing)),
            ),
        ]
        .into_iter()
        .map(|(name, value, weight, detail)| {
            let mut e = VarDictionary::new();
            e.set("name", name);
            e.set("value", value);
            e.set("weight", weight);
            e.set("points", value * weight);
            e.set("detail", &g(&detail));
            e.to_variant()
        })
        .collect();
        d.set("components", &components);
        let column = |f: &dyn Fn(&modes::ScoreSample) -> f64| -> PackedFloat32Array {
            s.samples.iter().map(|x| f(x) as f32).collect()
        };
        let mut series = VarDictionary::new();
        series.set(
            "t",
            &column(&|x| {
                f64::from(x.year)
                    + match x.season.as_str() {
                        "MAM" => 0.25,
                        "JJA" => 0.5,
                        "SON" => 0.75,
                        _ => 0.0,
                    }
            }),
        );
        series.set("safe_percent", &column(&|x| 100.0 * x.safe_share));
        series.set("ecology", &column(&|x| x.ecology));
        series.set(
            "debt_percent",
            &column(&|x| 100.0 * x.debt_meur / x.gdp_meur_year.max(1.0)),
        );
        series.set("standing", &column(&|x| x.standing));
        series.set("approval", &column(&|x| x.approval));
        d.set("series", &series);
        let decisions: VarArray = s
            .decisions
            .iter()
            .map(|x| {
                let mut e = VarDictionary::new();
                e.set("when", &g(&debrief::when(&x.season, x.year)));
                e.set("kind", &g(&x.kind));
                e.set("text", &g(&x.text));
                e.set("cost_meur", x.cost_meur);
                let effect = x
                    .in_effect
                    .split_once(' ')
                    .and_then(|(c, y)| Some(debrief::when(c, y.parse().ok()?)))
                    .unwrap_or_default();
                e.set("in_effect", &g(&effect));
                e.set("previewed", !x.predictions.is_empty());
                let outcomes: VarArray = x
                    .telling_outcomes()
                    .into_iter()
                    .map(|o| {
                        let mut y = VarDictionary::new();
                        y.set("label", &g(&o.label));
                        y.set("unit", &g(&o.unit));
                        y.set("when", &g(&debrief::when(&o.season, o.year)));
                        y.set("p05", o.p05);
                        y.set("p50", o.p50);
                        y.set("p95", o.p95);
                        y.set("without", o.without_p50);
                        y.set("actual", o.actual);
                        y.set("inside", o.actual >= o.p05 && o.actual <= o.p95);
                        y.to_variant()
                    })
                    .collect();
                e.set("outcomes", &outcomes);
                e.to_variant()
            })
            .collect();
        d.set("decisions", &decisions);
        d.set("violations", &lines(&c.violation_lines()));
        let list = match end {
            Some(e) => e.objectives.clone(),
            None => s.objectives(&r.tables, &r.package),
        };
        d.set(
            "objectives",
            &objective_dicts(&list, &r.tables, &s.setup.scenario),
        );
        d
    }
}
